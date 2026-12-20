import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import platform_gate as gate


class PlatformGateTests(unittest.TestCase):
    def test_queue_requires_the_platform_gate(self):
        config = json.loads((gate.ROOT / 'queuekeeper.json').read_text())
        self.assertIn('gate-platform', config['queue']['lanes'])
        self.assertTrue(config['lanes']['gate-platform']['here'])

    def test_portable_counts_must_report_success_and_nonzero_tests(self):
        self.assertEqual(gate.cpp_count('38 of 38 tests passed, 100 checks\n'), 38)
        self.assertEqual(gate.csharp_count('38 passed, 0 failed, 8 skipped (Windows only)\n'), (38, 8))
        for parse, negative in ((gate.cpp_count, ('0 of 0 tests passed, 0 checks', '2 of 3 tests passed, 10 checks', '')),
                                (gate.csharp_count, ('0 passed, 0 failed, 8 skipped (Windows only)',
                                                     '3 passed, 1 failed, 8 skipped (Windows only)', ''))):
            for text in negative:
                with self.subTest(text=text), self.assertRaises(gate.Failed):
                    parse(text)

    def test_android_must_report_tests_and_no_failures_or_skips(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaises(gate.Failed):
                gate.android_count(root)
            path = root / 'TEST-emulator.xml'
            for attributes in ('tests="0"', 'tests="3" failures="1"', 'tests="3" errors="1"', 'tests="3" skipped="1"'):
                path.write_text(f'<testsuite {attributes}/>')
                with self.subTest(attributes=attributes), self.assertRaises(gate.Failed):
                    gate.android_count(root)
            path.write_text('<testsuite tests="53" failures="0" errors="0" skipped="0"/>')
            self.assertEqual(gate.android_count(root), 53)

    def test_android_suites_aggregate_and_report_the_expected_device(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'TEST-emulator.xml').write_text(
                '<testsuites tests="53" failures="0" errors="0" skipped="0">'
                '<testsuite tests="53"><properties><property name="device" value="emulator-5580"/>'
                '</properties></testsuite></testsuites>')
            self.assertEqual(gate.android_count(root, 'emulator-5580'), 53)
            with self.assertRaises(gate.Failed):
                gate.android_count(root, 'emulator-5582')
