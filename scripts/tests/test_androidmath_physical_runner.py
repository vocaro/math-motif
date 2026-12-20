import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


HARNESS = Path(__file__).resolve().parents[2] / "tools/layoutperformance/androidmath"
sys.path.insert(0, str(HARNESS))
try:
    import run_physical  # noqa: E402
finally:
    sys.path.pop(0)


class PhysicalRunnerTests(unittest.TestCase):
    def test_explicit_serial_and_emulator_rejection(self):
        device = run_physical.Device("adb", "emulator-5554")
        with patch.object(run_physical, "output") as output:
            with self.assertRaisesRegex(ValueError, "physical Android device"):
                device.check()
            output.assert_not_called()
        self.assertEqual(device.command("shell", "getprop"), ["adb", "-s", "emulator-5554", "shell", "getprop"])

    def test_emulated_hardware_rejected_even_with_non_emulator_serial(self):
        device = run_physical.Device("adb", "network-device")
        with patch.object(run_physical, "output", side_effect=["device", "0", "0", "ranchu", "vendor/build"]):
            with self.assertRaisesRegex(ValueError, "physical measurements only"):
                device.check()

    def test_reuses_only_exact_installed_apks(self):
        device = run_physical.Device("adb", "phone")
        with tempfile.TemporaryDirectory() as directory:
            apks = Path(directory)
            for name in run_physical.APK_NAMES:
                (apks / name).write_bytes(name.encode())
            app_hash = run_physical.sha256(apks / run_physical.APK_NAMES[0])
            responses = ["package:/data/app/main/base.apk", app_hash + "  /data/app/main/base.apk",
                         "package:/data/app/test/base.apk", "different  /data/app/test/base.apk"]
            with (patch.object(device, "check"), patch.object(run_physical, "output", side_effect=responses),
                  patch.object(run_physical.subprocess, "run") as run):
                device.install(apks)
            run.assert_called_once_with(device.command("install", "-r", apks / run_physical.APK_NAMES[1]), check=True)

    def test_report_identity_and_counts(self):
        manifest = {"motifRevision": "a" * 40, "motifAarSha256": "b" * 64}
        cases = [line.split("\t", 1)[0] for line in (HARNESS.parent / "data/latex-comparison.tsv").read_text().splitlines()[1:]]
        rows = []
        for case in cases:
            row = {"id": case}
            for engine in run_physical.ENGINES:
                row[engine] = {"status": "rendered", **{stage: [1] * 100 for stage in run_physical.STAGES}}
            rows.append(row)
        report = {**manifest, "physicalDeviceLikely": True, "androidMathRevision": run_physical.UPSTREAM,
                  "acceptedCases": cases[:1], "calls": 100, "reverse": False, "rows": rows}
        run_physical.validate_report(report, manifest, cases[:1], 100, False)
        with self.assertRaisesRegex(ValueError, "does not match"):
            run_physical.validate_report(report, manifest, cases[:1], 100, True)
        report["rows"][0]["motif"]["parseNs"].pop()
        with self.assertRaisesRegex(ValueError, "incomplete samples"):
            run_physical.validate_report(report, manifest, cases[:1], 100, False)
