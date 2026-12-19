import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("package_probe", Path(__file__).resolve().parents[2] / "tools/layoutperformance/package_probe.py")
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


def report(cpu, result="16.000 wide", stack=524288, system="iOS 27.2"):
    return {"platform": "iOS simulator", "system": system, "simulator": {}, "fontSize": 20, "count": 1000, "rounds": len(cpu),
            "rows": [{"thread": "512 KB thread", "stackBytes": stack, "formula": "x+1", "work": "layout", "result": result,
                      "cpuMilliseconds": cpu, "wallMilliseconds": cpu}]}


class PackageProbeTests(unittest.TestCase):
    def test_every_second_run_is_reversed(self):
        self.assertEqual(probe.order(["before", "after"], 3), ["before", "after", "after", "before", "before", "after"])
        self.assertEqual(probe.order(["only"], 2), ["only", "only"])

    def test_the_same_work_passes(self):
        probe.validate({"before": [report([3, 2, 4])], "after": [report([1, 2, 3])]}, 1000, 3)

    def test_other_work_fails(self):
        for other, count, rounds in [(report([1, 2, 3], result="17.000 wide"), 1000, 3), (report([1, 2, 3], stack=1 << 20), 1000, 3),
                                     (report([1, 2, 3], system="iOS 27.1"), 1000, 3), (report([1, 2]), 1000, 3),
                                     (report([1, 2, 3]), 500, 3)]:
            with self.subTest(other=other, count=count), self.assertRaises(RuntimeError):
                probe.validate({"before": [report([3, 2, 4])], "after": [other]}, count, rounds)

    def test_summary_takes_the_least_and_the_median_of_every_round(self):
        reports = {"before": [report([5, 9, 7]), report([6, 8, 4])], "after": [report([3, 1, 2]), report([2, 2, 5])]}
        row, = probe.summarize(reports)
        self.assertEqual((row["thread"], row["formula"], row["work"]), ("512 KB thread", "x+1", "layout"))
        self.assertEqual(row["builds"]["before"], {"least": 4, "median": 6.5, "runMedians": [7, 6]})
        self.assertEqual(row["builds"]["after"], {"least": 1, "median": 2, "runMedians": [2, 2]})
        self.assertIn("| 512 KB thread | x+1 | layout | 4.00 | 6.50 | 1.00 | 2.00 |", probe.table([row], ["before", "after"], 1000))


if __name__ == "__main__":
    unittest.main()
