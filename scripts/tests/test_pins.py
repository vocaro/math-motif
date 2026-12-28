"""The tool versions and the Cargo feature lists that more than one file states, against each other.

A build script, the platform gate and a hosted workflow each name the Rust, the NDK and the Gradle they
build with, and each writes out the Cargo features it builds. One that names another version than the
rest builds its platform with another tool, and is found only after landing, where that workflow runs.

The files are found by what they say, not by their names: every tracked workflow, action, script and
manifest is read, so a version that moves from one of them to another is still compared. Of the documents,
those in DOCUMENTS are read. A landing of documents alone skips this test, but for those that
queue.unread.exclude in queuekeeper.json names, so each of them is there.

A hosted workflow runs this file and test_generated_files.py too, so neither imports Queuekeeper.
"""
from pathlib import Path
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from typing import NamedTuple
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pins

ROOT = pins.ROOT
sys.path.insert(0, str(ROOT / "tools/rust"))
import crate_licenses

TOOLCHAIN_FILE = "src/rust-toolchain.toml"
VERSION = r"(\d+\.\d+\.\d+)"
# How a file names the Rust it uses.
RUST = [
    # A toolchain file, here or in another folder: channel = "1.95.0"
    re.compile(rf"""(?m)^channel\s*=\s*["']{VERSION}["']"""),
    # TOOLCHAIN: 1.95.0, toolchain=1.95.0, rust-version: "1.95.0", RUST = '1.95.0', MATHML_TOOLCHAIN=1.95.0
    re.compile(rf"""(?i)(?<![\w.-])(?:\w+_)?(?:rust(?!up)[\w-]*|toolchain)["']?\s*[:=]\s*["']?{VERSION}(?![\w.])"""),
    # rustup toolchain install 1.95.0, rustup default 1.95.0, rustup run 1.95.0
    re.compile(rf"""\brustup\s+(?:toolchain\s+install|default|run)\s+["']?{VERSION}(?![\w.])"""),
    # rustup which --toolchain 1.95.0 cargo
    re.compile(rf"""--toolchain[ =]["']?{VERSION}(?![\w.])"""),
    # uses: dtolnay/rust-toolchain@1.95.0
    re.compile(rf"\brust-toolchain@v?{VERSION}(?![\w.])"),
    # An action's input, whose default is on a later line:  toolchain:\n    default: 1.95.0
    re.compile(rf"""(?im)^[ \t]*["']?(?:rust(?!up)[\w-]*|toolchain)["']?:[ \t]*\n(?:[ \t]+(?!default:)\S[^\n]*\n)*?"""
               rf"""[ \t]+default:[ \t]*["']?{VERSION}(?![\w.])"""),
]
# A number shaped as a Rust release, however a workflow or an action writes it down. Another tool's version
# follows its name, as in playwright@1.62.1.
RUST_SHAPED = re.compile(r"(?<![\w.@=/-])(1\.\d{2,3}\.\d+)(?![\w.-])")
# The version a manifest states as the least Rust it builds with: rust-version = "1.95"
LEAST_RUST = re.compile(r"""(?m)^rust-version\s*=\s*"(\d+\.\d+)(?:\.\d+)?"$""")
# A number shaped as an NDK release, 29.0.14206865: no other version here has a part that long.
NDK_SHAPED = re.compile(r"(?<![\w.])(\d{2}\.\d+\.\d{7,})(?![\w.])")
# How a file names the Gradle it uses.
GRADLE = [
    # GRADLE_VERSION: 9.9.1, gradle-version: 9.9.1, gradle: "9.9.1", ANDROID_GRADLE=9.9.1. Not a library that
    # has gradle in its name, as com.android.tools.build:gradle:9.5.3.
    re.compile(r"""(?i)(?<![\w:./-])(?:\w+_)?gradle(?:[-_]?version)?["']?\s*[:=]\s*["']?(\d+\.\d+(?:\.\d+)?)(?![\w.])"""),
    # A wrapper's distribution: gradle-9.9.1-bin.zip
    re.compile(r"(?i)\bgradle-(\d+\.\d+(?:\.\d+)?)-(?:bin|all)\b"),
    # An action's input, whose default is on a later line.
    re.compile(r"""(?im)^[ \t]*["']?gradle(?:[-_]?version)?["']?:[ \t]*\n(?:[ \t]+(?!default:)\S[^\n]*\n)*?"""
               r"""[ \t]+default:[ \t]*["']?(\d+\.\d+(?:\.\d+)?)(?![\w.])"""),
]
# A list of Cargo features after --features, in a shell command and in a Python list of arguments.
FEATURES = re.compile(r"""--features(?:=|[ \t]+)["']?([^\s"'`)]+)""")
PYTHON_FEATURES = re.compile(r"""--features["'][ \t]*,[ \t]*["']([^"']+)["']""")
PACKAGE = re.compile(r"""(?:-p|--package)[ =]["']?(math-motif[\w-]*)""")
# The documents that say what to install or run. One that records a measurement names the versions it was made
# with, which stay.
DOCUMENTS = ("README.md", "doc/developer-guide.md", "doc/user-guide.md", "doc/examples/native/README.md")
# How a document names the Rust and the Gradle in a sentence. It may leave out the last parts: Rust 1.95.
RUST_IN_PROSE = [*RUST, re.compile(r"\bRust (\d+\.\d+(?:\.\d+)?)")]
GRADLE_IN_PROSE = [*GRADLE, re.compile(r"\bGradle (\d+(?:\.\d+)*)")]


class Tool(NamedTuple):
    """A tool whose version one file decides: that file, what finds the version there, and what finds it in the
    other files and in the documents."""
    source: str
    decides: str
    named: tuple
    prose: str


ANDROID_BUILD = "src/bindings/android/build.gradle.kts"
TOOLS = {
    "Android platform": Tool(ANDROID_BUILD, r"compileSdk = (\d+)",
                             (r"platforms[;/]android-(\d+)", r"\bPLATFORM: android-(\d+)"),
                             r"platforms;android-(\d+)|Android SDK (\d+)"),
    "Android build tools": Tool(ANDROID_BUILD, r'buildToolsVersion = "([\d.]+)"',
                                (r"build-tools[;/](\d+(?:\.\d+)*)", r"\bBUILD_TOOLS: ([\d.]+)"),
                                r"build-tools;(\d+(?:\.\d+)*)|[Bb]uild tools (\d+(?:\.\d+)*)"),
    ".NET": Tool("src/bindings/windows/dotnet/MathMotif/MathMotif.csproj", r"<TargetFramework>net(\d+)\.",
                 (r"dotnet-version: (\d+)", r"dotnet@(\d+)"), r"\.NET (\d+)"),
    "CMake": Tool("src/bindings/windows/cpp/CMakeLists.txt", r"cmake_minimum_required\(VERSION ([\d.]+)", (),
                  r"\bCMake (\d+(?:\.\d+)*)"),
    "Swift": Tool("Package.swift", r"swift-tools-version: ([\d.]+)", (), r"\bSwift (\d+(?:\.\d+)*)"),
    "Python of the gate's tools": Tool("scripts/gate.py", r'\(TOOLS, "([\d.]+)"', (r'python-version: "?([\d.]+)',),
                                       r"\bPython (\d+(?:\.\d+)*)"),
    "Playwright": Tool("tools/externalvalidation/package.json", r'"playwright": "([\d.]+)"', (),
                       r"\bPlaywright \**(\d+(?:\.\d+)*)"),
}


def tracked():
    """Every file of the checkout that Git tracks or would add."""
    listing = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT,
                             capture_output=True, check=True, timeout=60).stdout.decode()
    return [path for path in listing.split("\0") if path and (ROOT / path).is_file()]


def is_workflow(path):
    """A hosted workflow or an action of one."""
    return path.startswith(".github/") and path.endswith((".yml", ".yaml"))


def sources():
    """The text of each file that builds or tests: workflows and actions, scripts, manifests and toolchain
    files. The tests are left out, which hold examples, and so are lockfiles."""
    found = {}
    for path in tracked():
        name = Path(path).name
        if path.startswith(("scripts/tests/", "tests/")) or name.startswith("test_"):
            continue
        if is_workflow(path) or name in ("rust-toolchain.toml", "rust-toolchain", "queuekeeper.json", "Package.swift",
                                         "CMakeLists.txt", "package.json") \
                or (path.endswith((".sh", ".py", ".toml", ".kts", ".properties", ".csproj"))
                    and path.startswith(("scripts/", "tools/", "src/", "doc/examples/"))):
            found[path] = (ROOT / path).read_text(encoding="utf-8")
    return found


def documents():
    return {path: (ROOT / path).read_text(encoding="utf-8") for path in DOCUMENTS}


def stated(texts, patterns, only=lambda path: True):
    """Each version that a pattern finds, once however many patterns find it: (path, line, version), in order."""
    found = {}
    for path, text in texts.items():
        if only(path):
            for pattern in patterns:
                for match in pattern.finditer(text):
                    # The group that matched, where a pattern has alternatives.
                    group = match.lastindex
                    found[path, match.start(group)] = (path, text.count("\n", 0, match.start(group)) + 1, match[group])
    return [found[place] for place in sorted(found)]


def rust_stated(texts):
    return sorted(set(stated(texts, [RUST_SHAPED], is_workflow) + stated(texts, RUST)))


def named(found):
    return [f"{path}:{number} names {version}" for path, number, version in found]


def differing(found, expected, shorter=False):
    """The statements of another version. With shorter, one may leave out the last parts of the expected one."""
    return named(statement for statement in found if statement[2] != expected
                 and not (shorter and expected.startswith(f"{statement[2]}.")))


class Comparison(unittest.TestCase):
    maxDiff = None

    def assert_all_name(self, found, expected, source, shorter=False):
        """Fails with each place that names another version than the source's."""
        wrong = differing(found, expected, shorter)
        if wrong:
            self.fail(f"{source} names {expected}, and these name another:\n" + "\n".join(wrong))


def commands(text):
    """A script's lines, each with the lines it continues on."""
    return re.sub(r"\\\n[ \t]*", " ", text).split("\n")


def feature_lists(texts):
    """Each list of features that a file writes after --features: (path, the packages its command names, the
    features). One that is a variable is left out."""
    found = []
    for path, text in texts.items():
        for command in commands(text):
            lists = (PYTHON_FEATURES if path.endswith(".py") else FEATURES).findall(command)
            for written in lists:
                features = [item for item in written.split(",") if "$" not in item]
                if features:
                    found.append((path, tuple(PACKAGE.findall(command)), features))
    return found


def packages():
    """Each package of the Cargo workspace with its features, as its manifest declares them."""
    members = tomllib.loads((ROOT / "src/Cargo.toml").read_text(encoding="utf-8"))["workspace"]["members"]
    manifests = [tomllib.loads((ROOT / "src" / member / "Cargo.toml").read_text(encoding="utf-8")) for member in members]
    return {manifest["package"]["name"]: manifest["features"] for manifest in manifests}


class FindingTests(unittest.TestCase):
    """The patterns find what they are for, so that a comparison below is of every statement."""

    def test_each_way_of_naming_the_rust_version_is_found(self):
        workflow = ("env:\n  TOOLCHAIN: 1.2.3\n  RUST_VERSION: '1.2.4'\nsteps:\n  - uses: dtolnay/rust-toolchain@1.2.5\n"
                    "  - run: |\n      rustup toolchain install 1.2.6 --profile minimal\n      rustup default \"1.2.7\"\n"
                    "      rustup toolchain install \"$TOOLCHAIN\"\n      echo rustup: 9.9.9\n")
        action = ("inputs:\n  toolchain:\n    description: The Rust to install\n    default: 1.2.8\n"
                  "  other:\n    default: 7.7.7\n")
        script = ("toolchain=1.2.9\nrustup run 1.2.10 cargo build\n"
                  "CARGO=$(rustup which --toolchain 1.2.11 cargo) RUSTC=$(rustup which --toolchain 1.2.13 rustc)\n"
                  "lxml==6.0.2\nexport MATHML_TOOLCHAIN=1.2.15\nrustup=1.2.16\n")
        found = rust_stated({".github/workflows/a.yml": workflow, ".github/actions/rust/action.yml": action,
                             "scripts/a.sh": script, "scripts/a.py": "RUST = '1.2.12'\nOTHER = '3.4.5'\n",
                             "rust-toolchain.toml": '[toolchain]\nchannel = "1.2.14"\n'})
        self.assertEqual(found, [(".github/actions/rust/action.yml", 4, "1.2.8"),
                                 (".github/workflows/a.yml", 2, "1.2.3"), (".github/workflows/a.yml", 3, "1.2.4"),
                                 (".github/workflows/a.yml", 5, "1.2.5"), (".github/workflows/a.yml", 7, "1.2.6"),
                                 (".github/workflows/a.yml", 8, "1.2.7"),
                                 ("rust-toolchain.toml", 2, "1.2.14"), ("scripts/a.py", 1, "1.2.12"),
                                 ("scripts/a.sh", 1, "1.2.9"), ("scripts/a.sh", 2, "1.2.10"),
                                 ("scripts/a.sh", 3, "1.2.11"), ("scripts/a.sh", 3, "1.2.13"),
                                 ("scripts/a.sh", 5, "1.2.15")])

    def test_a_number_shaped_as_a_rust_release_is_found_in_a_workflow_however_it_is_written(self):
        found = rust_stated({".github/actions/a/action.yml": "with:\n  version: 1.95.1\n  args: [1.96.0, x]\n"
                                                             "  tool: playwright@1.62.1 lxml==1.10.2 v1.2.3\n",
                             "tools/a/pnpm-lock.yaml": "version: 1.62.1\n"})
        self.assertEqual(found, [(".github/actions/a/action.yml", 2, "1.95.1"), (".github/actions/a/action.yml", 3, "1.96.0")])

    def test_each_way_of_naming_the_gradle_version_is_found(self):
        workflow = ("env:\n  GRADLE_VERSION: 9.1.1\nsteps:\n  - uses: gradle/actions/setup-gradle@v4\n    with:\n"
                    "      gradle-version: 9.1.2\n      other-version: 1.1.1\n  - uses: a\n    with:\n"
                    "      gradle-version: ${{ env.GRADLE_VERSION }}\n    env:\n      ANDROID_GRADLE: 9.1.5\n")
        action = "inputs:\n  gradle-version:\n    description: The Gradle to install\n    default: \"9.1.3\"\n"
        build = ('plugins { id("com.android.library") version "9.5.3" }\n'
                 'dependencies { classpath("com.android.tools.build:gradle:9.5.4") }\norg.gradle.jvmargs=-Xmx2g\n')
        found = stated({".github/workflows/a.yml": workflow, ".github/actions/a/action.yml": action, "a.kts": build,
                        "src/a/gradle-wrapper.properties": "distributionUrl=https\\://example.invalid/gradle-9.1.4-bin.zip\n"},
                       GRADLE)
        self.assertEqual(found, [(".github/actions/a/action.yml", 4, "9.1.3"), (".github/workflows/a.yml", 2, "9.1.1"),
                                 (".github/workflows/a.yml", 6, "9.1.2"), (".github/workflows/a.yml", 12, "9.1.5"),
                                 ("src/a/gradle-wrapper.properties", 1, "9.1.4")])

    def test_a_number_shaped_as_an_ndk_release_is_found(self):
        found = stated({"a.yml": "NDK_VERSION: 29.0.14206865\nrun: sdkmanager \"ndk;30.0.16248370\" \"build-tools;36.0.0\"\n",
                        "a.py": "ndk = default / 'ndk/28.2.13676358'\n"}, [NDK_SHAPED])
        self.assertEqual(found, [("a.py", 1, "28.2.13676358"), ("a.yml", 1, "29.0.14206865"), ("a.yml", 2, "30.0.16248370")])

    def test_each_way_that_a_document_names_a_version_is_found(self):
        def found(text, *patterns):
            return [version for _, _, version in stated({"a.md": text}, patterns)]
        self.assertEqual(found("Rust 1.2 or [Rust 1.2.3](a), as `rustup which --toolchain 1.2.4 cargo`. Rust, 2 of them.",
                               *RUST_IN_PROSE), ["1.2", "1.2.3", "1.2.4"])
        self.assertEqual(found("the NDK, Gradle 9 and Gradle 9.1.2. Gradle's 3", *GRADLE_IN_PROSE), ["9", "9.1.2"])
        for name, text, versions in (
                ("Android platform", "Android SDK 36, `platforms;android-35`, API 34", ["36", "35"]),
                ("Android build tools", "build tools 36.0.0, Gradle 1, `build-tools;35.0.1`.", ["36.0.0", "35.0.1"]),
                (".NET", "CMake, .NET 10, .NET 9.", ["10", "9"]), ("CMake", "Use CMake 3.16.", ["3.16"]),
                ("Swift", "Xcode 27 and Swift 6.2.", ["6.2"]), ("Playwright", "pinned Playwright **1.2.3**", ["1.2.3"]),
                ("Python of the gate's tools", "Use a Python 3.14 environment", ["3.14"])):
            with self.subTest(tool=name):
                self.assertEqual(found(text, re.compile(TOOLS[name].prose)), versions)

    def test_a_document_may_leave_out_the_last_parts_of_a_version(self):
        found = [("a.md", line, version) for line, version in enumerate(("1.95", "1.95.0", "1", "1.9", "1.95.1", "1.96"), 1)]
        self.assertEqual(differing(found, "1.95.0", shorter=True), ["a.md:4 names 1.9", "a.md:5 names 1.95.1", "a.md:6 names 1.96"])
        self.assertEqual(len(differing(found, "1.95.0")), 5)

    def test_each_way_of_writing_a_feature_list_is_found(self):
        script = ('cargo test -p math-motif --features a,b --lib\n'
                  'features+=(--features latex)\n'
                  '"$cargo" test --locked \\\n    --package math-motif-c --features "$parser,c" --test formats\n'
                  'cargo build --features "$features" "${features[@]}"\n')
        python = "run('build', '--features', 'd,e')\nrun('check', '--features', features)\n"
        self.assertEqual(feature_lists({"a.md": "Pass `--no-default-features --features latex,mathml` to `cargo`."}),
                         [("a.md", (), ["latex", "mathml"])])
        self.assertEqual(feature_lists({"a.sh": script, "a.py": python}),
                         [("a.sh", ("math-motif",), ["a", "b"]),
                          ("a.sh", (), ["latex"]), ("a.sh", ("math-motif-c",), ["c"]), ("a.py", (), ["d", "e"])])


class VersionTests(Comparison):
    """Every file that names the Rust, the NDK or the Gradle names the same one."""

    @classmethod
    def setUpClass(cls):
        cls.texts = sources()
        cls.documents = documents()

    def workflows_state(self, found, what):
        self.assertTrue(any(is_workflow(path) for path, _, _ in found),
                        f"No workflow or action under .github names {what} in a way this test finds. If they take "
                        "it from one place now, compare that place here; otherwise teach the patterns the new way.")

    def test_rustup_and_the_pins_read_the_toolchain_file(self):
        toolchain = tomllib.loads((ROOT / TOOLCHAIN_FILE).read_text(encoding="utf-8"))["toolchain"]
        # A component or a target here would make rustup install it wherever a build ran in src.
        self.assertEqual(list(toolchain), ["channel"])
        self.assertRegex(toolchain["channel"], r"^\d+\.\d+\.\d+$")
        self.assertEqual(pins.RUST, toolchain["channel"])

    def test_every_file_names_the_rust_of_the_toolchain_file(self):
        found = rust_stated(self.texts)
        self.workflows_state(found, "the Rust version")
        self.assertIn((TOOLCHAIN_FILE, pins.RUST), {(path, version) for path, _, version in found})
        self.assert_all_name(found, pins.RUST, TOOLCHAIN_FILE)

    def test_every_manifest_names_the_pinned_rust_as_the_least_it_builds_with(self):
        """No older Rust builds or tests the packages, so none is claimed."""
        members = tomllib.loads((ROOT / "src/Cargo.toml").read_text(encoding="utf-8"))["workspace"]["members"]
        found = stated(self.texts, [LEAST_RUST])
        self.assertEqual(sorted(path for path, _, _ in found), sorted(f"src/{member}/Cargo.toml" for member in members))
        self.assert_all_name(found, pins.RUST.rsplit(".", 1)[0], TOOLCHAIN_FILE)

    def test_every_file_names_the_ndk_of_the_platform_gate(self):
        found = stated(self.texts, [NDK_SHAPED])
        self.workflows_state(found, "the NDK version")
        self.assertIn(("scripts/pins.py", pins.NDK), {(path, version) for path, _, version in found})
        self.assert_all_name(found, pins.NDK, "scripts/pins.py")

    def test_every_file_names_the_gradle_of_the_platform_gate(self):
        found = stated(self.texts, GRADLE)
        self.workflows_state(found, "the Gradle version")
        self.assertIn(("scripts/pins.py", pins.GRADLE), {(path, version) for path, _, version in found})
        self.assert_all_name(found, pins.GRADLE, "scripts/pins.py")

    def test_the_documents_name_the_same_rust_ndk_and_gradle(self):
        for patterns, expected, source in ((RUST_IN_PROSE, pins.RUST, TOOLCHAIN_FILE),
                                           ([NDK_SHAPED], pins.NDK, "scripts/pins.py"),
                                           (GRADLE_IN_PROSE, pins.GRADLE, "scripts/pins.py")):
            with self.subTest(source=source, version=expected):
                self.assert_all_name(stated(self.documents, patterns), expected, source, shorter=True)

    def test_every_file_and_document_names_the_other_tools_as_the_file_that_decides_does(self):
        for name, tool in TOOLS.items():
            with self.subTest(tool=name):
                expected = re.search(tool.decides, self.texts[tool.source])
                self.assertTrue(expected, f"{tool.source} names no version of {name} in a way this test finds")
                patterns = [re.compile(pattern) for pattern in (tool.decides, *tool.named)]
                self.assert_all_name(stated(self.texts, patterns), expected[1], tool.source)
                self.assert_all_name(stated(self.documents, [re.compile(tool.prose)]), expected[1], tool.source, shorter=True)


class RunnerTests(unittest.TestCase):
    """What runs with the pinned Rust, and where these tests run."""

    def test_no_lane_runs_the_cargo_in_path(self):
        """rustup finds the toolchain file only from src/ or below, and another Rust may come first in PATH."""
        lanes = json.loads(sources()["queuekeeper.json"])["lanes"]
        self.assertEqual(lanes["rust"]["command"], ["scripts/build-rust-core.sh", "--test"])
        self.assertEqual([name for name, lane in lanes.items()
                          if re.search(r"(?<![\w/-])(?:cargo|rustc)(?![\w-])", " ".join(lane.get("command", ())))], [])

    def test_the_rust_lanes_script_runs_the_pinned_cargo_with_the_lanes_arguments(self):
        with tempfile.TemporaryDirectory() as directory:
            # A rustup that answers `which --toolchain VERSION NAME` with a program of that version's folder.
            pinned = Path(directory) / pins.RUST
            pinned.mkdir()
            for path, text in ((Path(directory) / "rustup", f'echo "{directory}/$3/$4"'),
                               (pinned / "cargo", 'printf "%s\\n" "$RUSTC" "$RUSTDOC" "$@"')):
                path.write_text(f"#!/bin/sh\n{text}\n")
                path.chmod(0o755)
            environment = {**os.environ, "PATH": f"{directory}{os.pathsep}{os.environ['PATH']}"}
            for arguments in ([], ["--test", "layout", "--", "--nocapture"], ["--", "--nocapture"]):
                with self.subTest(arguments=arguments):
                    ran = subprocess.run(["bash", ROOT / "scripts/build-rust-core.sh", "--test", *arguments], env=environment,
                                         capture_output=True, text=True, check=True, timeout=60).stdout.splitlines()
                    self.assertEqual(ran, [f"{pinned}/rustc", f"{pinned}/rustdoc", "test", "--manifest-path",
                                           str(ROOT / "src/Cargo.toml"), "--locked", *arguments])

    def test_the_tests_that_a_hosted_workflow_runs_need_no_queuekeeper(self):
        """A hosted runner has none, and a workflow runs only after a change has landed."""
        text = (ROOT / ".github/workflows/linux.yml").read_text(encoding="utf-8")
        modules = re.findall(r"\bscripts\.tests\.(\w+)", text)
        self.assertEqual(modules, ["test_pins", "test_generated_files"])
        # A module that is None in sys.modules cannot be imported.
        code = "import importlib, sys; sys.modules.update(queuekeeper=None, queuekeeper_apple=None); " \
               "[importlib.import_module(f'scripts.tests.{name}') for name in sys.argv[1:]]"
        result = subprocess.run([sys.executable, "-B", "-c", code, *modules], cwd=ROOT, capture_output=True, text=True,
                                timeout=60)
        self.assertEqual(result.returncode, 0, result.stderr)


class FeatureTests(Comparison):
    """The Cargo features that the manifests declare, and the lists of them that scripts and workflows write."""

    # What an app's own platform supplies, so that the Windows library leaves the core's out by default.
    HOST_SUPPLIED = {"encodings", "system-fonts"}
    # What only the core's own tests use. Its manifest turns it on for them, so nothing else names it.
    TEST_ONLY = {"internals"}
    # What only the library of the panic tests has, which scripts/build-panic-tests.sh builds. The core has no such
    # feature, and no default and no workflow names it.
    HOOKS = "test-hooks"

    @classmethod
    def setUpClass(cls):
        cls.texts = sources()
        cls.packages = packages()

    def test_the_c_interface_passes_every_feature_of_the_core_on(self):
        core, interface = dict(self.packages["math-motif"]), dict(self.packages["math-motif-c"])
        for name in self.TEST_ONLY:
            self.assertNotIn(name, core.pop(name) + core["default"])
        where = "the features of src/capi/Cargo.toml, and those of src/core/Cargo.toml"
        self.assertEqual(interface.pop(self.HOOKS), [], where)
        self.assertEqual(sorted(interface), sorted(core), where)
        self.assertEqual(sorted(interface["default"]), sorted(core["default"]), where)
        self.assertEqual({name: passed for name, passed in interface.items() if name != "default"},
                         {name: [f"math-motif/{name}"] for name in core if name != "default"}, where)

    def test_the_windows_library_passes_its_features_on_to_the_c_interface(self):
        interface, windows = self.packages["math-motif-c"], self.packages["math-motif-windows"]
        passed = {name: to for name, to in windows.items() if name != "default"}
        expected = {name: [f"math-motif-c/{name}"] for name in interface if name not in {"default", *self.HOST_SUPPLIED}}
        # Its one feature with a name of its own turns on the decoder that Windows otherwise supplies.
        expected["rust-encodings"] = ["math-motif-c/encodings"]
        where = "the features of src/bindings/windows/native/Cargo.toml, and those of src/capi/Cargo.toml"
        self.assertEqual(passed, expected, where)
        self.assertEqual(sorted(windows["default"]), sorted(set(interface["default"]) - self.HOST_SUPPLIED), where)

    def test_every_feature_that_a_command_names_is_one_its_package_declares(self):
        lists = feature_lists({**self.texts, **documents()})
        for place in ("scripts/", ".github/", "doc/developer-guide.md"):
            self.assertTrue(any(path.startswith(place) for path, _, _ in lists), f"no feature list found under {place}")
        unknown = []
        for path, selected, features in lists:
            # Cargo takes a feature that any of the packages it builds declares.
            declared = set().union(*(self.packages.get(package, ()) for package in selected or self.packages))
            for feature in features:
                if feature not in declared:
                    unknown.append(f"{path}: {feature} is not a feature of {' or '.join(selected or self.packages)}")
        if unknown:
            self.fail("\n".join(unknown))

    def test_the_license_report_names_features_of_the_c_interface(self):
        self.assertLessEqual(set(crate_licenses.FEATURES.split(",")), set(self.packages["math-motif-c"]),
                             "FEATURES in tools/rust/crate_licenses.py, and the features of src/capi/Cargo.toml")

    def windows_build(self, **selection):
        """The arguments that scripts/build-windows.sh gives rustup for a Windows target and a selection of
        backends, with a rustup that prints them in place of the real one."""
        with tempfile.TemporaryDirectory() as directory:
            rustup = Path(directory) / "rustup"
            rustup.write_text('#!/bin/sh\nprintf "%s\\n" "$@"\n')
            rustup.chmod(0o755)
            environment = {name: value for name, value in os.environ.items() if not name.startswith("MATH_MOTIF_")}
            environment.update(selection, PATH=f"{directory}{os.pathsep}{environment['PATH']}")
            return subprocess.run(["bash", ROOT / "scripts/build-windows.sh", "--target", "x86_64-pc-windows-msvc"],
                                  env=environment, capture_output=True, text=True, check=True, timeout=60).stdout.splitlines()

    def test_the_platform_gate_checks_the_features_that_the_windows_build_selects(self):
        rust = {f"MATH_MOTIF_{name}": "rust" for name in ("ENCODINGS", "INK")}
        for name, selection in (("native", {}), ("rust", rust)):
            with self.subTest(configuration=name):
                arguments = self.windows_build(**selection)
                self.assertEqual(arguments[:4], ["run", pins.RUST, "cargo", "build"],
                                 f"what scripts/build-windows.sh runs rustup with, and {TOOLCHAIN_FILE} names "
                                 f"{pins.RUST}")
                self.assertIn("--no-default-features", arguments)
                self.assertEqual(arguments[arguments.index("--package") + 1], "math-motif-windows")
                built = {feature for index, argument in enumerate(arguments) if argument == "--features"
                         for feature in arguments[index + 1].split(",")}
                self.assertEqual(sorted(pins.FEATURES[name].split(",")), sorted(built),
                                 f"FEATURES[{name!r}] in scripts/pins.py, and what scripts/build-windows.sh "
                                 "builds with that selection")
                self.assertLessEqual(built, set(self.packages["math-motif-windows"]))

    def test_a_test_of_the_whole_workspace_names_every_feature(self):
        """Such a command names its features itself, so a feature that the manifests gain is one that it
        leaves out until it is added: tests that need the feature then compile to nothing there."""
        every = sorted({feature for features in self.packages.values() for feature in features
                        if feature != "default" and feature not in {*self.TEST_ONLY, self.HOOKS}})
        for path, text in self.texts.items():
            for command in commands(text):
                if is_workflow(path) and re.search(r"\bcargo test\b", command) and "--workspace" in command \
                        and "--no-default-features" in command:
                    with self.subTest(path=path):
                        listed = sorted({feature for written in FEATURES.findall(command) for feature in written.split(",")})
                        self.assertEqual(listed, every, f"{path} names the first, in: {command.strip()}")


if __name__ == "__main__":
    unittest.main()
