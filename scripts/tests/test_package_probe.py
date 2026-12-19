import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location("package_probe", Path(__file__).resolve().parents[2] / "tools/layoutperformance/package_probe.py")
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)
sys.path.insert(0, str(Path(spec.origin).parent))
import platform_probe
sys.path.pop(0)


def report(cpu, result="16.000 wide", stack=524288, system="iOS 27.2", calls=None):
    return {"platform": "iOS simulator", "system": system, "simulator": {}, "fontSize": 20, "count": 1000, "rounds": len(cpu),
            "memoryBefore": {"residentBytes": 10, "peakResidentBytes": 12},
            "memoryAfter": {"residentBytes": 14, "peakResidentBytes": 16},
            "concurrentLayouts": [{"workers": 1, "calls": 1000, "wallNanoseconds": 2_000},
                                  {"workers": 4, "calls": 1000, "wallNanoseconds": 1_000}],
            "rows": [{"thread": "512 KB thread", "stackBytes": stack, "formula": "x+1", "work": "layout", "result": result,
                      "cpuMilliseconds": cpu, "wallMilliseconds": [value + 1 for value in cpu],
                      "callNanoseconds": [1_000] * 1_000 if calls is None else calls, "firstCallNanoseconds": 2_000}]}


class PackageProbeTests(unittest.TestCase):
    def test_every_second_run_is_reversed(self):
        self.assertEqual(probe.order(["before", "after"], 3), ["before", "after", "after", "before", "before", "after"])
        self.assertEqual(probe.order(["only"], 2), ["only", "only"])

    def test_the_same_work_passes(self):
        probe.validate({"before": [report([3, 2, 4])], "after": [report([1, 2, 3])]}, 1000, 3)

    def test_other_work_fails(self):
        for other, count, rounds in [(report([1, 2, 3], result="17.000 wide"), 1000, 3), (report([1, 2, 3], stack=1 << 20), 1000, 3),
                                     (report([1, 2, 3], system="iOS 27.1"), 1000, 3), (report([1, 2]), 1000, 3),
                                     (report([1, 2, 3]), 500, 3), (report([1, 2, 3], calls=[]), 1000, 3)]:
            with self.subTest(other=other, count=count), self.assertRaises(RuntimeError):
                probe.validate({"before": [report([3, 2, 4])], "after": [other]}, count, rounds)

    def test_summary_takes_the_least_and_the_median_of_every_round(self):
        reports = {"before": [report([5, 9, 7]), report([6, 8, 4])], "after": [report([3, 1, 2]), report([2, 2, 5])]}
        row, = probe.summarize(reports)
        self.assertEqual((row["thread"], row["formula"], row["work"]), ("512 KB thread", "x+1", "layout"))
        self.assertEqual(row["builds"]["before"], {"least": 4, "median": 6.5, "runMedians": [7, 6],
                                                   "wallMedianMilliseconds": 7.5, "callMedianMicroseconds": 1,
                                                   "callP95Microseconds": 1, "firstCallMicroseconds": [2, 2]})
        self.assertEqual(row["builds"]["after"], {"least": 1, "median": 2, "runMedians": [2, 2],
                                                  "wallMedianMilliseconds": 3, "callMedianMicroseconds": 1,
                                                  "callP95Microseconds": 1, "firstCallMicroseconds": [2, 2]})
        self.assertIn("| 512 KB thread | x+1 | layout | 4.00 | 6.50 | 1.00 | 2.00 |", probe.table([row], ["before", "after"], 1000))

    def test_call_latency_uses_individual_wall_samples(self):
        calls = [value * 1_000 for value in range(1, 21)]
        row, = probe.summarize({"one": [report([2, 3], calls=calls)]})
        self.assertEqual(row["builds"]["one"]["callMedianMicroseconds"], 10.5)
        self.assertEqual(row["builds"]["one"]["callP95Microseconds"], 19)
        resources = probe.summarize_resources({"one": [report([2, 3])]})
        self.assertEqual(resources["one"][0]["concurrentLayouts"][0]["layoutsPerSecond"], 500_000_000)

    def test_platform_report_extraction(self):
        self.assertEqual(platform_probe.extract_report('PROBE_JSON {"rows":[]}\n'), {"rows": []})
        self.assertEqual(platform_probe.extract_report('INSTRUMENTATION_STATUS: PROBE_JSON={"rows":[]}\n'), {"rows": []})
        with self.assertRaises(RuntimeError):
            platform_probe.extract_report("no results\n")

    def test_aar_sizes_include_uncompressed_native_libraries(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "library.aar"
            with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as archive:
                archive.writestr("jni/arm64-v8a/libmathml_motif.so", b"a" * 1000)
                archive.writestr("classes.jar", b"classes")
            measurement = platform_probe.artifact(path)
        self.assertEqual(measurement["jni"]["jni/arm64-v8a/libmathml_motif.so"]["bytes"], 1000)
        self.assertLess(measurement["jni"]["jni/arm64-v8a/libmathml_motif.so"]["compressedBytes"], 1000)


if __name__ == "__main__":
    unittest.main()
