#!/usr/bin/env python3
"""Math Motif's release gate: every check a release requires, on one tree.

Maintainers run it as the heavy `gate` lane, `qk run gate`, through Queuekeeper, beside other
work on the machine. It runs its own tests, the
documentation check and a check that no two tracked paths differ only in letter case,
then its independent suites side by side, as queuekeeper.json's gate-suites lane group inside the
gate's own admission: the full Swift suite in a macOS debug build followed by the validation-tool
tests; the suite in an optimized build; the Rust core's own tests;
the suite on a member of the
project's iOS simulator pool; and deterministic regeneration of the bundled corpus. Each lane runs
`gate.py --suite NAME` with its own log and outcome. `--serial` runs the lanes one after another:
the reference a failure seen only side by side is checked against.

The merge queue selects lanes by the paths in queuekeeper.json. The gate-checks lane runs the
three checks alone (`--checks`) for every change except documentation alone. For a change to what
the suites build or test, gate-queued runs the suites (`--queued-suites`) on the same tree.
The gate-platform lane, scripts/platform_gate.py, runs for a change to what the Android and Windows
bindings build or test. scripts/tests/test_lanes.py checks each lane against the tracked files and
the steps here.

It passes only when every step passed: each Swift suite with at least one test and none skipped
or failed; the validation-tool tests, the native-renderer integration
included, with none skipped; the corpus matching its pinned regeneration; the documentation,
and path-case checks; and the gate's own tests. No test holds a wall-clock limit that a
busy host can break, and a step that gives no result within its hang bound is unmeasured, as is one
whose prerequisite is missing, such as a pinned corpus source, or whose simulator does not finish
booting within its limit; the gate then exits 3, never 0. `--setup` prepares those prerequisites and
is the only part that downloads anything. It fills gaps only, and is queuekeeper.json's provision
lane, which runs in the checkout before every other lane.
"""
import contextlib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[1]
# Queuekeeper runs the gate as a lane, with its own package and its Apple plugin on the import path.
from queuekeeper import docs  # noqa: E402
from queuekeeper.lane_results import counted  # noqa: E402
from queuekeeper_apple.simulators import lifecycle, matrix, pool  # noqa: E402

# Admission counts the gate as one job whatever its width, so the gate states its width and bounds
# each part with one setting. Its width is
# nine workers: the five lanes of the GROUP at once, queuekeeper.json's "jobs": 5, four of them
# building with JOBS jobs each and the fifth regenerating the corpus in one process; each suite
# then runs its tests in one process, one at a time (`--no-parallel`, since Swift Testing otherwise runs
# a suite's tests concurrently), the iOS suite with parallel testing off. Beyond it, briefly:
# the long thread-safety test's four threads, seven thread-safety tests that use a thread per core
# for under half a second each, and an optimized build's whole-module code generation, a thread
# per core for a few seconds. The measurement each bound was chosen from is in doc/developer-guide.md#gate-bounds.
JOBS = "2"
# Each iOS test has a time limit, so that a hung test fails by itself, named, with a spindump, and
# the rest of the suite goes on: XCTest's own default allowance, 600 s, which qk apple
# simulator-tests passes too. The whole gate, one lane at a time, took 848 s (doc/developer-guide.md#gate-bounds),
# so no test comes near it. Every Swift Testing suite sets the same limit, `.timeLimit(.minutes(10))`, on every platform:
# scripts/tests/test_swift_tests.py holds them to it.
# Method: https://github.com/vocaro/queuekeeper/blob/main/doc/user_guide.md#time-limits-and-the-gates-budget
TEST_ALLOWANCE = ["-test-timeouts-enabled", "YES", "-default-test-execution-time-allowance", "600"]
GROUP = "gate-suites"
# The group's hang bound, the gate lane's own timeout in queuekeeper.json.
GROUP_TIMEOUT = 14400
# A Rust test whose font is missing returns early unless MATHML_REQUIRE_FONTS names the font: then it
# fails. SETUP fetches the ones that macOS lacks. The hosted workflows require the same fonts.
TEST_ENVIRONMENT = {"MATHML_MEASURE_WORKER_DEPTH": "1", "MATHML_REQUIRE_FONT_ORACLE": "1",
                    "MATHML_REQUIRE_FONTS": "STIXTwoMath.otf STIXTwoText.ttf LiberationSans-Regular.ttf "
                                            "NotoSansArabic-Regular.ttf NotoSansHebrew-Regular.ttf latinmodern-math.otf",
                    "MATHML_STRICT_EXTERNAL": "1"}
DEVICE = "iPhone 17 Pro"
# The pool queuekeeper.json names: its members are `MathMotif iPhone 17 Pro N`.
POOL = pool.configured(ROOT)
BOOT_TIMEOUT = 600
CACHE = Path(os.environ.get("MATHML_GATE_CACHE", Path.home() / "Library/Caches/MathMotif/gate"))
TOOLS = CACHE / "tools-venv-py314"
CORPUS, SOURCES = CACHE / "corpus-venv", CACHE / "corpus-sources"
VALIDATION = ROOT / "tools/externalvalidation"
BUILD = ROOT / ".build/gate"
# Where each lane writes its steps' results for the gate, and where `qk run` writes its log.
RESULTS = BUILD / "results"
LANES = ROOT / ".build/queuekeeper" / GROUP / "lanes"
SETUP = "python3 scripts/gate.py --setup"
RUST_CORE = ROOT / "scripts/build-rust-core.sh"
# The panic tests' own library, which has the hook that makes it panic, and the check that no shipped one has it.
PANIC_TESTS = ROOT / "scripts/build-panic-tests.sh"
HOOK_CHECK = ROOT / "scripts/check_test_hooks.py"
XCFRAMEWORK = ROOT / "src/bindings/apple/generated/CMathMotif.xcframework"
# Cargo takes the crates that SETUP fetched and downloads nothing. A warning fails the build, as in the
# hosted workflows.
CARGO_ENVIRONMENT = {"CARGO_BUILD_JOBS": JOBS, "CARGO_NET_OFFLINE": "true", "RUSTFLAGS": "-D warnings"}


class Failed(Exception):
    """The step ran and did not meet its expectations."""


class Unmeasured(Exception):
    """The step produced no valid result; the message gives the cause."""


class Stopped(BaseException):
    """The lane was told to stop."""


def run(command, *, timeout, env=None, cwd=ROOT, pass_fds=()):
    """Run a command, streaming its output, and return its status and output.

    A stop or a timeout ends the command's whole process group: TERM, then KILL."""
    print("$ " + " ".join(str(part) for part in command), flush=True)
    process = subprocess.Popen([str(part) for part in command], cwd=cwd, env={**os.environ, **(env or {})},
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
                               start_new_session=True, pass_fds=pass_fds)
    lines = []
    def read():
        for line in process.stdout:
            sys.stdout.write(line)
            lines.append(line)
        sys.stdout.flush()
    reader = threading.Thread(target=read, daemon=True)
    reader.start()
    try:
        status = process.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        stop(process)
        raise Unmeasured(f"`{command[0]}` gave no result within {timeout} s")
    except BaseException:
        stop(process)
        raise
    reader.join()
    return status, "".join(lines)


def stop(process):
    for sent in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(process.pid, sent)
            process.wait(timeout=10)
            return
        except ProcessLookupError:
            return
        except subprocess.TimeoutExpired:
            continue


XCTEST = re.compile(r"^Test Suite '(?:All tests|Selected tests)' (passed|failed) at [^\n]*\n\s*Executed (\d+) "
                    r"tests?, with (?:(\d+) tests? skipped and )?(\d+) failures?", re.M)
# Swift Testing's last line: ✘ Test run with 814 tests in 69 suites failed after 9.1 seconds with 2 issues.
SWIFT_TESTING = re.compile(r"Test run with (\d+) tests?(?: in \d+ suites?)? (passed|failed)[^\n]*?(?: with (\d+) issues?)?\.?$",
                           re.M)
UNITTEST = re.compile(r"^Ran (\d+) tests? in [^\n]*\n+(OK|FAILED)(?: \(([^)]*)\))?", re.M)


def swift_tests(status, output, counts=None):
    """Judge a Swift test run by its totals, XCTest's and Swift Testing's together.

    The counts are Queuekeeper's reading of the log (lane_results.counted), which counts a canceled
    Swift Testing test as skipped, or `counts` when the caller read them from a result bundle."""
    totals, runs = XCTEST.findall(output), SWIFT_TESTING.findall(output)
    found = counts or counted(output)
    executed = found[0] if found else 0
    failures = sum(int(total[3]) for total in totals) + sum(int(run[2] or 1) for run in runs if run[1] == "failed")
    if failures or any(total[0] == "failed" for total in totals):
        raise Failed(f"{failures} of {executed} tests failed")
    if status:
        raise Failed(f"exited {status}" + ("" if totals or runs else " before reporting any test totals"))
    if not found:
        raise Unmeasured("reported no test totals")
    skipped = found[1]
    if skipped:
        raise Failed(f"{skipped} of {executed} tests skipped")
    if not executed:
        raise Failed("ran no tests")
    result = f"{executed} tests passed, none skipped"
    for notice in re.findall(r"^W3C MathML test suite .*no formula was measured$", output, re.M):
        result += f", {notice}"
    return result


def unittest_result(status, output):
    """Judge a unittest run by its summary."""
    summary = UNITTEST.findall(output)
    if not summary:
        raise Failed(f"exited {status} with no test summary") if status else Unmeasured("reported no test summary")
    executed = int(summary[-1][0])
    details = dict(item.split("=") for item in summary[-1][2].split(", ") if "=" in item)
    if summary[-1][1] == "FAILED" or status:
        raise Failed(f"{summary[-1][2] or f'exited {status}'} in {executed} tests")
    if int(details.get("skipped", 0)):
        raise Failed(f"{details['skipped']} of {executed} tests skipped")
    if not executed:
        raise Failed("ran no tests")
    return f"{executed} tests passed, none skipped"


def checked(command, timeout=600):
    status, _ = run(command, timeout=timeout)
    if status:
        raise Failed(f"exited {status}")
    return "passed"


def quarantined(environment):
    """Whether macOS quarantines any of an environment's interpreters or native libraries, which then do
    not load; read without importing them."""
    if sys.platform != "darwin":
        return False
    paths = sorted(str(path) for path in environment.rglob("*")
                   if path.is_file() and (path.suffix in (".so", ".dylib") or path.parent == environment / "bin"))
    for offset in range(0, len(paths), 200):
        # xattr prints only the values it finds; an absent attribute goes to its error output.
        found = subprocess.run(["/usr/bin/xattr", "-p", "com.apple.quarantine", *paths[offset:offset + 200]],
                               capture_output=True, text=True, timeout=300).stdout
        if found.strip():
            print("Quarantined native files; nothing was imported:\n" + found, file=sys.stderr)
            return True
    return False


def inspected(environment):
    """Refuse an environment holding a quarantined native file before anything imports from it."""
    if not (environment / "bin/python").exists():
        raise Unmeasured(f"no Python environment at {environment}; run `{SETUP}`")
    if quarantined(environment):
        raise Unmeasured(f"{environment} has a quarantined native file or could not be inspected; "
                         f"run `{SETUP}` to reinstall it")
    return environment / "bin/python"


def own_tests():
    return unittest_result(*run([sys.executable, "-m", "unittest", "discover", "-s", "scripts/tests", "-v"],
                                timeout=300))


def rust_core(*arguments):
    """Run the Rust core's build script, with the one Rust version it names."""
    if not shutil.which("rustup"):
        raise Unmeasured("the Rust core needs rustup (https://rustup.rs)")
    status, output = run([RUST_CORE, *arguments], timeout=1800, env={**CARGO_ENVIRONMENT, **TEST_ENVIRONMENT})
    if status and ("is not installed" in output or "--offline" in output or "offline mode" in output):
        raise Unmeasured(f"the Rust core's toolchain or crates are missing; run `{SETUP}`")
    return status, output


def build_core():
    """Build the Rust core that the package links, unless it is built from these sources. Every suite
    asks for the same platforms, so side by side one builds it and the others wait for it."""
    status, _ = rust_core("macos", "ios-simulator")
    if status:
        raise Failed(f"the Rust core's build exited {status}")


def swift_suite(name, *configuration):
    build_core()
    return swift_tests(*run(["swift", "test", "--jobs", JOBS, "--no-parallel", "--scratch-path", BUILD / name, *configuration],
                       timeout=5400, env=TEST_ENVIRONMENT))


PANICS = re.compile(r"^(\d+) of (\d+) Swift panic tests passed$", re.M)


def swift_panic_tests():
    """The Swift package on a core that panics on request, and a check that the core it ships, which the
    suite before this step built, cannot."""
    checked([sys.executable, HOOK_CHECK, XCFRAMEWORK])
    if not shutil.which("rustup"):
        raise Unmeasured("the panic tests need rustup (https://rustup.rs)")
    if run([PANIC_TESTS, "swift"], timeout=1800, env=CARGO_ENVIRONMENT)[0]:
        raise Failed("the panic tests did not build")
    status, output = run([ROOT / "src/target/panics/swift/panic-tests"], timeout=600)
    found = PANICS.search(output)
    if status or not found or found[1] != found[2] or not int(found[1]):
        raise Failed(f"the panic tests exited {status}")
    return f"{found[1]} tests passed; the core that is shipped has no test hook"


CARGO_TEST = re.compile(r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;", re.M)


def counted_rust_tests(status, output, minimum=1):
    runs = CARGO_TEST.findall(output)
    passed, failed, ignored = (sum(int(run[index]) for run in runs) for index in (1, 2, 3))
    if status or failed:
        raise Failed(f"{failed} of {passed + failed} tests failed" if failed else f"exited {status}")
    if ignored or passed < minimum:
        raise Failed(f"{passed} tests passed, {ignored} ignored (at least {minimum} must pass)")
    return passed


def rust_tests():
    """The core's own tests, also from its crate as packaged for crates.io, and the C interface's format tests
    with each input format alone: every test binary's summary, with at least one test, none failed or ignored."""
    modes = ("--test", "--test-package", "--test-mathml-only", "--test-latex-only")
    total = sum(counted_rust_tests(*rust_core(mode)) for mode in modes)
    return f"{total} tests passed, none ignored"


def ios_rust_tests(device):
    """The two stack-limit tests exercise stacker's iOS-specific fallback on a real simulator thread."""
    passed = counted_rust_tests(*rust_core("--test-ios-limits", device.udid), minimum=2)
    return f"{passed} Rust tests passed, none ignored"


def simulator_identities():
    """The exact runtime/build deliberately assigned by queuekeeper.json's gate-ios command."""
    identifier, build = (os.environ.get(name, "") for name in ("MATHML_GATE_IOS_RUNTIME", "MATHML_GATE_IOS_BUILD"))
    if not re.fullmatch(r"com\.apple\.CoreSimulator\.SimRuntime\.iOS-[0-9]+(?:-[0-9]+)*(?:-[A-Za-z0-9-]+)?", identifier) \
            or not re.fullmatch(r"[0-9]+[A-Za-z][0-9]+[A-Za-z]?", build):
        raise Unmeasured("set both MATHML_GATE_IOS_RUNTIME and MATHML_GATE_IOS_BUILD to exact identities; "
                         "run `qk run gate-ios` for the pins in queuekeeper.json")
    try:
        listed = json.loads(lifecycle.command("list", "runtimes", "--json"))["runtimes"]
    except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired, ValueError, KeyError) as error:
        raise Unmeasured(f"cannot list installed iOS runtimes: {error}") from error
    matches = [runtime for runtime in listed
               if runtime.get("identifier") == identifier and runtime.get("buildversion") == build]
    if len(matches) != 1:
        raise Unmeasured(f"pinned iOS runtime {identifier} ({build}) is "
                         + ("not installed" if not matches else "ambiguous: more than one exact match is installed"))
    runtime = matches[0]
    if not isinstance(runtime.get("version"), str) or not re.fullmatch(r"[0-9]+(?:\.[0-9]+)*", runtime["version"]):
        raise Unmeasured(f"pinned iOS runtime {identifier} ({build}) has no valid version metadata")
    if runtime.get("platform") != "iOS" or not runtime.get("isAvailable"):
        raise Unmeasured(f"pinned iOS runtime {identifier} ({build}) is unavailable")
    for device_type in runtime.get("supportedDeviceTypes", []):
        if device_type.get("name") == DEVICE and device_type.get("identifier"):
            return runtime, device_type
    raise Unmeasured(f"pinned iOS runtime {identifier} ({build}) does not offer an {DEVICE} simulator")


def verify_runtime(device, runtime):
    """CoreSimulator may list several builds under one identifier: verify the one actually booted."""
    try:
        root = Path(lifecycle.command("getenv", device.udid, "SIMULATOR_ROOT"))
        if not root.is_absolute():
            raise ValueError("SIMULATOR_ROOT is not an absolute path")
        identity = plistlib.loads((root / "System/Library/CoreServices/SystemVersion.plist").read_bytes())
        version, build = identity["ProductVersion"], identity["ProductBuildVersion"]
    except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired,
            ValueError, KeyError, TypeError, plistlib.InvalidFileException) as error:
        raise Unmeasured(f"cannot verify the booted runtime of simulator {device.udid}: {error}") from error
    if (version, build) != (runtime["version"], runtime["buildversion"]):
        raise Unmeasured(f"simulator {device.udid} booted iOS {version} ({build}), "
                         f"not pinned iOS {runtime['version']} ({runtime['buildversion']})")
    print(f"Verified booted iOS {version} ({build}) at {root}", flush=True)


def released(held, result):
    """Shut the member down and release it now. One that cannot be confirmed shut down keeps its
    reservation for recovery, and leaves the step unmeasured."""
    try:
        held.close()
    except RuntimeError as error:
        raise Unmeasured(f"{result}, but {error}")


def ios_suite():
    runtime, device_type = simulator_identities()
    build_core()
    print(f"iOS {runtime['version']} ({runtime['buildversion']}), {DEVICE}", flush=True)
    results = BUILD / "ios.xcresult"
    shutil.rmtree(results, ignore_errors=True)
    environment = {f"TEST_RUNNER_{key}": value for key, value in TEST_ENVIRONMENT.items()}
    with contextlib.ExitStack() as held:
        # Take a shut-down member under a reservation, or create the next; it is erased and booted,
        # then shut down and released however the step ends.
        try:
            device = held.enter_context(pool.member(POOL, device_type["identifier"], runtime["identifier"],
                                                    purpose="MathMotif release gate", boot_timeout=BOOT_TIMEOUT,
                                                    log=lambda message: print(message, flush=True)))
        except pool.BootTimedOut as error:
            raise Unmeasured(str(error))
        except (RuntimeError, OSError, ValueError) as error:
            # simctl could not list, erase, create or boot a member, or the device record refused.
            raise Unmeasured(f"no booted member of the {POOL} simulator pool: {error}")
        print(f"Simulator {device.udid}", flush=True)
        verify_runtime(device, runtime)
        status, output = run(["xcodebuild", "test", "-scheme", "MathMotif",
                              "-destination", f"platform=iOS Simulator,id={device.udid}", "-destination-timeout", "600",
                              "-jobs", JOBS, "-parallel-testing-enabled", "NO", "-collect-test-diagnostics", "never",
                              *TEST_ALLOWANCE,
                              "-derivedDataPath", BUILD / "ios-derived-data", "-resultBundlePath", results],
                             timeout=7200, env=environment)
        # The result bundle counts XCTest's and Swift Testing's tests alike, as qk apple simulator-tests reads it.
        bundle = matrix.bundle_results(results, "iOS") if results.exists() else None
        result = swift_tests(status, output, counts=bundle and (bundle[0] + bundle[1], bundle[1]))
        result = f"{result}; {ios_rust_tests(device)}"
        released(held, result)
    return result


def public_api(package):
    """The package's public API against the recorded one."""
    status, output = run([sys.executable, ROOT / "tools/publicapi/public_api.py", "check", package], timeout=600)
    if status == 1:
        raise Failed("the public API differs from the recorded one")
    if status:
        raise Unmeasured(f"the public API could not be read; run `{SETUP}`")
    return output.splitlines()[-1]


def tool_tests():
    """The validation tools' tests, which start no browser: browser_reference_test.py, which drives
    one, runs on request."""
    python = inspected(TOOLS)
    # The renderer is a package of its own, which depends on this checkout's.
    package = ["--package-path", VALIDATION / "renderer", "--scratch-path", BUILD / "renderer"]
    if run(["swift", "build", "--jobs", JOBS, *package], timeout=3600)[0]:
        raise Failed("the native renderer did not build")
    binaries = subprocess.run(["swift", "build", "--show-bin-path", *package],
                              cwd=ROOT, capture_output=True, text=True, timeout=300, check=True).stdout.strip()
    return unittest_result(*run([python, "-m", "unittest", "discover", "-s", VALIDATION, "-p", "test_*.py", "-v"],
                                timeout=1800, env={"MATHML_NATIVE_RENDERER": f"{binaries}/MathMLExternalRender"}))


def corpus():
    python = inspected(CORPUS)
    missing = [path for path, _ in pinned_sources() if not path.is_file()]
    if missing:
        raise Unmeasured(f"{len(missing)} pinned corpus sources are not in {SOURCES}; run `{SETUP}`")
    status, _ = run([python, VALIDATION / "bundle_corpora.py", "--cache", SOURCES, "--verify"], timeout=1800)
    if status:
        raise Failed("the bundled corpus differs from its pinned regeneration")
    return "both datasets match their pinned regeneration"


def tree():
    """The checkout's tracked and untracked state, which no step may change."""
    return subprocess.run(["git", "status", "--porcelain=v1", "-z", "--untracked-files=all"], cwd=ROOT,
                          capture_output=True, check=True, timeout=60).stdout + \
        subprocess.run(["git", "diff", "HEAD", "--binary"], cwd=ROOT, capture_output=True, check=True, timeout=60).stdout


def case_clashes(paths):
    """Each set of spellings, sorted, that name one file or directory on a case-insensitive volume."""
    spellings = {}
    for path in paths:
        parts = path.split("/")
        for end in range(1, len(parts) + 1):
            prefix = "/".join(parts[:end])
            spellings.setdefault(prefix.casefold(), set()).add(prefix)
    return sorted(sorted(names) for names in spellings.values() if len(names) > 1)


def path_case():
    """Fails when two tracked paths, or their directories, differ only in letter case (issue #126).

    A case-insensitive checkout has one directory for both, and `git add` then records a new file
    under whichever spelling the index already holds."""
    listing = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True,
                             timeout=60).stdout.decode()
    clashes = case_clashes(path for path in listing.split("\0") if path)
    if clashes:
        raise Failed("tracked paths differ only in letter case: "
                     + "; ".join(" and ".join(names) for names in clashes))
    return "no two tracked paths differ only in letter case"


def documentation():
    failures = docs.check(ROOT)
    if failures:
        raise Failed("; ".join(failures))
    return "passed"


# The checks that run first, in this process, in a few seconds together: also alone, as the gate-checks lane.
CHECKS = [
    ("gate tests", own_tests),
    ("documentation", documentation),
    ("path case", path_case),
]
# The suites that run side by side, each the lane gate-NAME of the GROUP, which runs its steps in
# turn. The validation tools follow the debug suite in its lane, which builds the core that both link.
SUITES = {
    "macos-debug": [("macOS debug", lambda: swift_suite("debug")), ("Swift panic tests", swift_panic_tests),
                    ("validation tools", tool_tests),
                    ("Swift public API", lambda: public_api("swift"))],
    "macos-optimized": [("macOS optimized",
                         lambda: swift_suite("release", "-c", "release", "-Xswiftc", "-enable-testing"))],
    "rust-core": [("Rust core tests", rust_tests), ("Rust public API", lambda: public_api("rust"))],
    "ios": [("iOS simulator", ios_suite)],
    "corpus": [("bundled corpus", corpus)],
}


def lane(suite):
    return f"gate-{suite}"


def outcomes(steps):
    """Run each step in turn and return its (name, outcome, detail)."""
    results = []
    for name, step in steps:
        print(f"\n=== {name}", flush=True)
        try:
            results.append((name, "passed", step()))
        except Failed as error:
            results.append((name, "failed", str(error)))
        except Unmeasured as error:
            results.append((name, "unmeasured", str(error)))
        except subprocess.TimeoutExpired as error:
            # A hang bound expired, which a busy host can also do: no result, not a failure.
            command = error.cmd[0] if isinstance(error.cmd, (list, tuple)) else error.cmd
            results.append((name, "unmeasured", f"`{command}` gave no result within {error.timeout:g} s"))
    return results


def status(results):
    """The exit status: 1 if any step failed, else 3 if any is unmeasured, else 0."""
    found = {outcome for _, outcome, _ in results}
    return 1 if "failed" in found else 3 if "unmeasured" in found else 0


def admission():
    """The open descriptors of the admission this gate runs in, which the nested `qk run` inherits to
    run inside it rather than take a slot of its own (Queuekeeper's doc/user_guide.md, "Admission").
    None outside an admission; the nested run then takes its own."""
    try:
        locks = json.loads(os.environ.get("QUEUEKEEPER_RESOURCE_TOKEN") or "{}").get("locks", [])
        descriptors = [item["fd"] for item in locks]
    except (ValueError, AttributeError, TypeError, KeyError):
        return ()
    held = []
    for descriptor in descriptors:
        # One that is not open is left out; the nested run then reports the admission invalid.
        with contextlib.suppress(OSError, TypeError):
            os.fstat(descriptor)
            held.append(descriptor)
    return tuple(held)


def queuekeeper():
    """The qk command the nested group runs with. The project keeps no copy of Queuekeeper's launcher
    (vocaro/queuekeeper#20): under the merge queue's worker, or any run that pins a Queuekeeper
    revision, QUEUEKEEPER_ROOT names it, and its bin/qk runs the lanes; elsewhere the installed qk."""
    named = os.environ.get("QUEUEKEEPER_ROOT")
    if named and (ROOT / named / "bin/qk").is_file():
        return [sys.executable, str((ROOT / named / "bin/qk").resolve())]
    return ["qk"]


def suites(serial=False):
    """Run SUITES as the GROUP inside this gate's admission, side by side or, with serial, one after
    another. Print each lane's log whole, from which the gate lane counts the tests, and return
    each step's result as its lane wrote it: unmeasured when its lane wrote none.

    The GROUP is a heavy lane, which qk run may send to another machine, so the nested run says
    --here: the lanes run where the gate runs, whose checkout their logs and results are read
    from, even when no admission is inherited."""
    for name in SUITES:
        # An earlier run's log or result must not be read as this one's.
        for stale in (LANES / f"{lane(name)}.log", RESULTS / f"{name}.json"):
            with contextlib.suppress(FileNotFoundError):
                stale.unlink()
    print(f"\n=== {GROUP}" + (", one lane at a time" if serial else ""), flush=True)
    cause = None
    try:
        group, _ = run([*queuekeeper(), "run", "--here", *(["--serial"] if serial else []), GROUP],
                       timeout=GROUP_TIMEOUT, pass_fds=admission())
    except (Unmeasured, OSError) as error:
        group, cause = 3, str(error)
    results = []
    for name, steps in SUITES.items():
        log = LANES / f"{lane(name)}.log"
        if log.is_file():
            print(f"\n=== {lane(name)}: {log}", log.read_text(errors="replace").rstrip("\n"), sep="\n",
                  flush=True)
        try:
            results += [(step, outcome, detail) for step, outcome, detail in
                        json.loads((RESULTS / f"{name}.json").read_text())]
        except (OSError, ValueError, TypeError):
            missing = cause or f"its lane, {lane(name)}, wrote no result"
            results += [(step, "unmeasured", missing) for step, _ in steps]
    if group and group != status(results):
        # The group judged a lane, or failed to run, in a way its steps' own results do not show.
        results.append((GROUP, "failed" if group == 1 else "unmeasured",
                        cause or f"`qk run {GROUP}` exited {group}"))
    return results


def head():
    return subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True,
                          check=True, timeout=60).stdout.strip()


def report(title, results):
    print(f"\n=== {title}")
    for name, outcome, detail in results:
        print(f"{outcome:>10}  {name}: {detail}")


def gate(*, serial=False, checks=CHECKS, alone=False):
    """Judge the selected checks and suites together, including any change to the checkout."""
    commit = head()
    before = tree()
    results = outcomes(checks) + ([] if alone else suites(serial))
    if tree() != before:
        results.append(("checkout", "failed", "a step changed the checkout"))
    title = "Checks" if alone else "Gate" if checks else "Queued suites"
    report(title + f" for {commit}" + ("" if before == b"" else ", with local changes")
           + (", its suites one at a time" if serial else ""), results)
    return status(results)


def suite(name):
    """One lane of the GROUP: the suite's steps in turn, their results written for the gate to read."""
    commit = head()
    results = outcomes(SUITES[name])
    RESULTS.mkdir(parents=True, exist_ok=True)
    (RESULTS / f"{name}.json").write_text(json.dumps(results) + "\n")
    report(f"Suite {name} for {commit}", results)
    return status(results)


class SetupStopped(Exception):
    """A setup step failed; the message names it."""


BREW_CA = Path("/opt/homebrew/etc/ca-certificates/cert.pem")


def prepare(command, *, pinned_download=False):
    """Run one setup step, streaming its output. A failure stops setup, naming the step."""
    command = [str(part) for part in command]
    print("$ " + " ".join(command), flush=True)
    # uv's Python reads a static OpenSSL bundle that can lack the network's trusted
    # issuer. Homebrew incorporates the Mac's trusted roots into its CA bundle.
    env = None
    if (pinned_download and sys.platform == "darwin" and "SSL_CERT_FILE" not in os.environ
            and "SSL_CERT_DIR" not in os.environ and BREW_CA.is_file()):
        env = {**os.environ, "SSL_CERT_FILE": str(BREW_CA)}
    status = subprocess.run(command, cwd=ROOT, env=env).returncode
    if status:
        raise SetupStopped(f"`{' '.join(command)}` exited {status}")


def pinned_sources():
    """Each pinned corpus source's place in SOURCES and its SHA-256."""
    pins = json.loads((VALIDATION / "bundled-corpus-pins.json").read_text())
    return [(SOURCES / dataset["id"] / entry["path"], entry["sha256"]) for dataset in pins["datasets"]
            for entry in dataset["files"]]


@contextlib.contextmanager
def setup_lock():
    """One setup at a time on a machine: every checkout there shares CACHE."""
    CACHE.mkdir(parents=True, exist_ok=True)
    with open(CACHE / "setup.lock", "a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print(f"Waiting for another checkout's setup of {CACHE}", flush=True)
            fcntl.flock(lock, fcntl.LOCK_EX)
        yield


def setup():
    """Prepare what the gate reads but never fetches: two Python environments, the corpus sources,
    the MathML Core tables that the generators in tools/rust read,
    and the Rust core's toolchain and crates. Pinned versions come from the repository; this is the only step that downloads.

    It is queuekeeper.json's provision lane, which runs in the checkout before every
    other lane, so it fills gaps only and changes nothing that is already prepared: it creates
    an environment that has no Python, installs only what differs from the pins, and fetches only missing
    corpus sources. A present source whose bytes differ
    from its pin stops setup and is kept as it is. A step that fails stops setup, which names it and
    exits nonzero."""
    uv = shutil.which("uv")
    if not uv:
        print("Setup needs uv (https://docs.astral.sh/uv/) to create the pinned Python environments.")
        return 2
    try:
        with setup_lock():
            environments = [
                (TOOLS, "3.14", ["-r", VALIDATION / "requirements.txt"]),
                (CORPUS, "3.12", ["lxml==6.0.2"]),
            ]
            for environment, version, packages in environments:
                if not (environment / "bin/python").exists():
                    prepare([uv, "venv", "--python", version, "--allow-existing", environment])
                install = [uv, "pip", "install", "--python", environment / "bin/python", *packages]
                prepare(install)
                try:
                    inspected(environment)
                except Unmeasured:
                    # Reinstall the exact pins from fresh downloads once; never remove a quarantine attribute.
                    prepare([*install, "--reinstall", "--no-cache"])
                    try:
                        inspected(environment)
                    except Unmeasured as error:
                        print(f"Setup stopped: {error}")
                        return 2
            sources = pinned_sources()
            drifted = [str(path) for path, sha256 in sources
                       if path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() != sha256]
            if drifted:
                raise SetupStopped(f"{len(drifted)} corpus sources differ from their pins and are kept for "
                                   f"inspection; remove them to fetch them again: {', '.join(drifted)}")
            if any(not path.is_file() for path, _ in sources):
                # The bundler fetches only missing sources and checks each against its pin. Its
                # regeneration goes to a scratch directory: the gate judges the bundle, not setup.
                with tempfile.TemporaryDirectory() as scratch:
                    prepare([CORPUS / "bin/python", VALIDATION / "bundle_corpora.py", "--cache", SOURCES,
                             "--download", "--output", scratch], pinned_download=True)
            # The tables that scripts/tests/test_generated_files.py regenerates from. This fetches the
            # missing ones and checks every one against its pin; one that differs stops setup and is kept.
            prepare([sys.executable, ROOT / "tools/rust/mathml_core.py", "fetch"], pinned_download=True)
            if not shutil.which("rustup"):
                print("Install rustup (https://rustup.rs), then run setup again for the Rust core.")
                return 3
            prepare([RUST_CORE, "--setup"])
            # The Rust tests read the fonts that macOS lacks, as Noto Sans Arabic, from here.
            prepare([ROOT / "scripts/fetch-test-fonts.sh", ROOT / "src/target/test-fonts"])
    except SetupStopped as error:
        print(f"Setup stopped: {error}", flush=True)
        return 1
    return 0


def main(arguments):
    if arguments == ["--setup"]:
        return setup()
    if arguments in ([], ["--serial"]):
        what, work = "gate", lambda: gate(serial=arguments == ["--serial"])
    elif arguments == ["--checks"]:
        # The checks alone, as queuekeeper.json's gate-checks lane runs them: not the gate.
        what, work = "checks", lambda: gate(alone=True)
    elif arguments == ["--queued-suites"]:
        # The queue requires gate-checks on this same tree. Keep the gate's checkout and suite checks here.
        what, work = "queued suites", lambda: gate(checks=())
    elif len(arguments) == 2 and arguments[0] == "--suite" and arguments[1] in SUITES:
        # One lane of the GROUP, as queuekeeper.json's gate-NAME lane runs it: not the gate.
        what, work = f"{arguments[1]} suite", lambda: suite(arguments[1])
    else:
        # The gate is whole: a filter passed through `qk run gate -- …` would select part of it.
        print("gate.py takes no arguments but --serial, --setup, --checks, --queued-suites or --suite with one of "
              f"{', '.join(SUITES)}; filter `swift test` directly instead", file=sys.stderr)
        return 2
    def stopped(*_):
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        signal.signal(signal.SIGINT, signal.SIG_IGN)
        raise Stopped()
    signal.signal(signal.SIGTERM, stopped)
    signal.signal(signal.SIGINT, stopped)
    try:
        return work()
    except Stopped:
        print(f"\nThe {what} was stopped: what it started has ended, and its result is unmeasured.", flush=True)
        return 3


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
