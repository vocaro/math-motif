import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("layout_benchmark", Path(__file__).resolve().parents[2] / "tools/layoutperformance/benchmark.py")
benchmark = importlib.util.module_from_spec(spec)
spec.loader.exec_module(benchmark)


class WorkloadIdentityTests(unittest.TestCase):
    def setUp(self):
        self.row = {"digest": benchmark.EXPECTED_DIGEST, "warmupAttempts": 120,
                    "warmupSuccesses": 109, "attempts": 480, "successes": 436,
                    "rejected": 44, "mismatches": 0}

    def test_preserved_workload_passes(self):
        benchmark.validate([self.row], 480)

    def test_partitioned_workload_passes(self):
        rows = [self.row | {"attempts": 120, "successes": 109, "rejected": 11} for _ in range(4)]
        benchmark.validate(rows, 480)

    def test_changed_digest_fails_even_when_every_worker_agrees(self):
        row = self.row | {"digest": "0000000000000000"}
        with self.assertRaises(RuntimeError):
            benchmark.validate([row], 480)

    def test_all_rejected_workload_fails(self):
        row = self.row | {"successes": 0, "rejected": 480, "warmupSuccesses": 0}
        with self.assertRaises(RuntimeError):
            benchmark.validate([row], 480)

    def test_missing_attempt_and_geometry_mismatch_fail(self):
        for changes in [{"attempts": 479}, {"mismatches": 1}, {"rejected": 45}]:
            with self.subTest(changes=changes), self.assertRaises(RuntimeError):
                benchmark.validate([self.row | changes], 480)


if __name__ == "__main__":
    unittest.main()
