#!/usr/bin/env python3
"""Build, visually review, and time the comparison on one explicitly selected phone."""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

from summarize import STAGES

HERE = Path(__file__).resolve().parent
RUNNER = "com.vocaro.mathcomparison.test/androidx.test.runner.AndroidJUnitRunner"
REMOTE = "/sdcard/Android/data/com.vocaro.mathcomparison/files/comparison"
APK_NAMES = ("androidmath-comparison-release.apk", "androidmath-comparison-release-androidTest.apk")
UPSTREAM = "170d8e373f3a345727ef1ada2ec34907de1fa1c8"
UPSTREAM_SHA = "2fd80ca27109a7c342a9ee3d4a2f8e973d752d6c91fe5f657b099cd00bae487a"
ENGINES = ("motif", "androidMath")
IDENTITY = ("fingerprint", "model", "manufacturer", "hardware", "api", "android", "abi",
            "densityDpi", "fontSizePixels", "androidMathRevision", "motifRevision", "motifAarSha256")


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


def output(command):
    return subprocess.check_output(command, text=True, stderr=subprocess.STDOUT)


class Device:
    def __init__(self, adb, serial):
        self.adb, self.serial = adb, serial

    def command(self, *arguments):
        return [self.adb, "-s", self.serial, *map(str, arguments)]

    def check(self):
        if self.serial.startswith("emulator-") or output(self.command("get-state")).strip() != "device":
            raise ValueError("select an authorized physical Android device")
        props = {key: output(self.command("shell", "getprop", key)).strip() for key in (
            "ro.kernel.qemu", "ro.boot.qemu", "ro.hardware", "ro.build.fingerprint")}
        if (not props["ro.hardware"] or not props["ro.build.fingerprint"] or
                props["ro.kernel.qemu"] == "1" or props["ro.boot.qemu"] == "1" or
                any(marker in (props["ro.hardware"] + " " + props["ro.build.fingerprint"]).lower()
                    for marker in ("generic", "goldfish", "ranchu", "emulator", "cuttlefish"))):
            raise ValueError("emulator or unrecognized hardware; physical measurements only")
        return props

    def conditions(self):
        conditions = {"utc": datetime.now(timezone.utc).isoformat(), "serial": self.serial,
                      "properties": self.check()}
        for name, command in (("battery", ("dumpsys", "battery")),
                              ("thermal", ("dumpsys", "thermalservice")),
                              ("density", ("wm", "density")),
                              ("refreshRate", ("settings", "get", "system", "peak_refresh_rate"))):
            try:
                conditions[name] = output(self.command("shell", *command)).strip()
            except subprocess.CalledProcessError as error:
                conditions[name] = f"unavailable (exit {error.returncode}): {error.output}"
        return conditions

    def install(self, directory):
        self.check()
        for name, package in zip(APK_NAMES, ("com.vocaro.mathcomparison", "com.vocaro.mathcomparison.test")):
            # An exact installed APK can be reused without asking the owner to approve its update.
            try:
                paths = output(self.command("shell", "pm", "path", package)).strip().splitlines()
                if len(paths) == 1 and paths[0].startswith("package:"):
                    remote_hash = output(self.command("shell", "sha256sum", paths[0].removeprefix("package:"))).split()[0]
                    if remote_hash == sha256(directory / name):
                        continue
            except (subprocess.CalledProcessError, IndexError):
                pass
            subprocess.run(self.command("install", "-r", directory / name), check=True)

    def capture(self, directory, manifest, accepted=(), calls=100, reverse=False):
        directory.mkdir()
        write_json(directory / "conditions-before.json", self.conditions())
        command = self.command("shell", "am", "instrument", "-w", "-r", "-e", "motifRevision",
                               manifest["motifRevision"], "-e", "motifAarSha256", manifest["motifAarSha256"],
                               "-e", "reverse", str(reverse).lower(), "-e", "calls", calls)
        if accepted:
            command.extend(("-e", "acceptedCases", ",".join(accepted)))
        result = subprocess.run([*command, RUNNER], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        (directory / "instrumentation.log").write_text(result.stdout)
        write_json(directory / "conditions-after.json", self.conditions())
        if result.returncode or not re.search(r"^OK \(1 test\)\s*$", result.stdout, re.MULTILINE):
            raise ValueError(f"instrumentation failed; inspect {directory / 'instrumentation.log'}")
        subprocess.run(self.command("pull", f"{REMOTE}/comparison.json", directory / "comparison.json"), check=True)
        report = json.loads((directory / "comparison.json").read_text())
        validate_report(report, manifest, accepted, calls, reverse)
        if not accepted:
            for row in report["rows"]:
                for engine in ENGINES:
                    if row[engine]["status"] == "rendered":
                        for suffix in ("", "-view"):
                            name = f"{row['id']}-{engine}{suffix}.png"
                            subprocess.run(self.command("pull", f"{REMOTE}/{name}", directory / name), check=True)
        return report


def validate_report(report, manifest, accepted, calls, reverse):
    if (not report["physicalDeviceLikely"] or report["androidMathRevision"] != UPSTREAM or
            any(report[key] != manifest[key] for key in ("motifRevision", "motifAarSha256")) or
            set(report["acceptedCases"]) != set(accepted) or report["calls"] != calls or
            report["reverse"] != reverse):
        raise ValueError("instrumentation report does not match the requested physical run")
    rows = {row["id"]: row for row in report["rows"]}
    case_ids = {line.split("\t", 1)[0] for line in (HERE.parent / "data/latex-comparison.tsv").read_text().splitlines()[1:]}
    if set(rows) != case_ids or len(rows) != len(report["rows"]):
        raise ValueError("incorrect comparison fixture in report")
    for case in accepted:
        for engine in ENGINES:
            row = rows[case][engine]
            if row["status"] != "rendered" or any(len(row[stage]) != calls for stage in STAGES):
                raise ValueError(f"incomplete samples for {case} ({engine})")


def visual(args, device):
    if not re.fullmatch(r"[0-9a-f]{40}", args.motif_revision):
        raise ValueError("provide the exact full Math Motif source commit used to build the AAR")
    motif, upstream = args.motif_aar.resolve(), args.androidmath_aar.resolve()
    if sha256(upstream) != UPSTREAM_SHA:
        raise ValueError("AndroidMath AAR digest mismatch")
    device.check()
    args.directory.mkdir(parents=True)
    manifest = {"serial": device.serial, "motifRevision": args.motif_revision,
                "motifAarSha256": sha256(motif), "androidMathAarSha256": UPSTREAM_SHA,
                "androidMathRevision": UPSTREAM}
    if not args.prepared_apks:
        subprocess.run(["gradle", "-p", str(HERE), f"-PmathMotifAar={motif}", f"-PandroidMathAar={upstream}",
                        f"-PmathMotifRevision={args.motif_revision}", "assembleRelease", "assembleReleaseAndroidTest"], check=True)
    apks = args.directory / "apks"
    apks.mkdir()
    base = HERE / "build/outputs/apk"
    for path, name in zip((base / "release", base / "androidTest/release"), APK_NAMES):
        shutil.copyfile(path / name, apks / name)
    manifest["apks"] = {name: sha256(apks / name) for name in APK_NAMES}
    write_json(args.directory / "manifest.json", manifest)
    device.install(apks)
    device.capture(args.directory / "visual", manifest)
    print(f"Review the images and JSON in {args.directory / 'visual'} before selecting timing cases.")


def timing(args, device):
    cases = args.accepted.split(",")
    if not all(cases) or len(set(cases)) != len(cases):
        raise ValueError("accepted case IDs must be distinct and nonempty")
    if args.rounds < 6 or args.rounds % 2 or args.calls < 100 or args.cooldown < 30:
        raise ValueError("use an even number of at least six rounds, 100 samples and 30 seconds of cool-down")
    manifest = json.loads((args.directory / "manifest.json").read_text())
    if manifest["serial"] != device.serial or manifest["androidMathAarSha256"] != UPSTREAM_SHA:
        raise ValueError("device or upstream dependency differs from the visual run")
    visual_report = json.loads((args.directory / "visual/comparison.json").read_text())
    validate_report(visual_report, manifest, (), 100, False)
    rows = {row["id"]: row for row in visual_report["rows"]}
    if any(case not in rows or any(rows[case][engine]["status"] != "rendered" for engine in ENGINES) for case in cases):
        raise ValueError("each accepted case must have rendered through both engines in the visual run")
    apks = args.directory / "apks"
    if any(sha256(apks / name) != manifest["apks"][name] for name in APK_NAMES):
        raise ValueError("saved APK digest mismatch")
    visual_conditions = json.loads((args.directory / "visual/conditions-before.json").read_text())
    if device.check() != visual_conditions["properties"]:
        raise ValueError("physical device properties differ from the visual run")
    destination = args.directory / "timing"
    destination.mkdir()
    device.install(apks)
    reports = []
    for index in range(args.rounds):
        if index:
            time.sleep(args.cooldown)
        round_dir = destination / f"round-{index + 1:02}"
        report = device.capture(round_dir, manifest, cases, args.calls, index % 2 == 1)
        if any(report[key] != visual_report[key] for key in IDENTITY):
            raise ValueError("device, fixture, or dependency identity changed since visual review")
        reports.append(round_dir / "comparison.json")
    summary = output([sys.executable, str(HERE / "summarize.py"), *map(str, reports)])
    (destination / "summary.tsv").write_text(summary)
    print(summary, end="")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True, help="physical serial from adb devices -l")
    parser.add_argument("--adb", default=shutil.which("adb") or str(Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk")) / "platform-tools/adb"))
    parser.add_argument("--directory", type=Path, required=True, help="new result directory for visual; same directory for timing")
    commands = parser.add_subparsers(dest="phase", required=True)
    visual_args = commands.add_parser("visual")
    visual_args.add_argument("--motif-aar", type=Path, required=True)
    visual_args.add_argument("--androidmath-aar", type=Path, required=True)
    visual_args.add_argument("--motif-revision", required=True)
    visual_args.add_argument("--prepared-apks", action="store_true",
                             help="use APKs already built with exactly the supplied Gradle properties")
    timing_args = commands.add_parser("timing")
    timing_args.add_argument("--accepted", required=True, help="comma-separated case IDs after visual review")
    timing_args.add_argument("--rounds", type=int, default=6)
    timing_args.add_argument("--calls", type=int, default=100)
    timing_args.add_argument("--cooldown", type=int, default=30)
    args = parser.parse_args()
    try:
        (visual if args.phase == "visual" else timing)(args, Device(args.adb, args.serial))
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"comparison stopped: {error}\n")


if __name__ == "__main__":
    main()
