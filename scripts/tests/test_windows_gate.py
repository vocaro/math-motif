"""Tests of what the Windows lane will accept and when it may stop Windows."""
import contextlib
import io
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import windows_gate as gate  # noqa: E402


class GuestTests(unittest.TestCase):
    def setUp(self):
        folder = self.enterContext(tempfile.TemporaryDirectory())
        self.enterContext(patch.object(gate, 'CONFIG', Path(folder)))
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.checked = self.enterContext(patch.object(gate, 'checked'))
        self.ready = self.enterContext(patch.object(gate, 'control'))
        self.ready.return_value = subprocess.CompletedProcess([], 0, b'READY\r\n')

    def test_running_or_suspended_guests_are_left_alone(self):
        for state in ('running', 'paused', 'suspended'):
            self.checked.return_value = 'VM is ' + state
            with self.assertRaises(gate.Unmeasured), gate.started('id'):
                self.fail('ran in a guest already in use')
        self.assertEqual([call.args[0] for call in self.checked.call_args_list], ['status'] * 3)

    def test_failed_compile_still_stops_only_the_guest_it_started(self):
        self.checked.return_value = 'VM is stopped'
        with self.assertRaisesRegex(gate.Failed, 'MSVC'), gate.started('id'):
            raise gate.Failed('MSVC')
        self.assertEqual([c.args for c in self.checked.call_args_list],
                         [('status', 'id'), ('start', 'id'), ('stop', 'id', '--noforce'), ('status', 'id')])

    @patch('windows_gate.time.sleep')
    def test_tools_can_lose_the_first_powershell_probe_after_boot(self, sleep):
        self.checked.return_value = 'VM is stopped'
        self.ready.side_effect = [
            subprocess.CompletedProcess([], 255, b'PrlJob_GetResult: Invalid argument.'),
            subprocess.CompletedProcess([], 0, b'READY\r\n'),
        ]
        with gate.started('id'):
            self.assertEqual(self.ready.call_count, 2)
            self.assertEqual(self.ready.call_args.args[2], 'powershell.exe')
        sleep.assert_called_once_with(3)

    def test_a_failed_start_does_not_claim_the_machine(self):
        self.checked.side_effect = ['VM is stopped', gate.Unmeasured('busy')]
        with self.assertRaisesRegex(gate.Unmeasured, 'busy'), gate.started('id'):
            self.fail('the start failed')
        self.assertEqual(self.checked.call_count, 2)

    def test_a_timeout_in_parallels_tools_releases_the_machine(self):
        self.checked.return_value = 'VM is stopped'
        self.ready.side_effect = subprocess.TimeoutExpired(['prlctl'], 15)
        with self.assertRaises(subprocess.TimeoutExpired), gate.started('id'):
            self.fail('the tools are unavailable')
        self.assertEqual(self.checked.call_args_list[-2].args, ('stop', 'id', '--noforce'))


class EvidenceTests(unittest.TestCase):
    def test_a_successful_exit_alone_is_no_measurement(self):
        for text in ('', '=== complete\n', '=== shipped\n=== complete\n'):
            with self.assertRaises(gate.Failed):
                gate.totals(text)

    def test_a_complete_run_must_have_each_native_suite(self):
        rust = 'Running tests\\windows.rs (target/debug/windows.exe)\ntest result: ok. 9 passed; 0 failed; 0 ignored;\n'
        cpp = '1: 70 of 70 tests passed, 600 checks\n2: 4 of 4 tests passed, 8 checks\n'
        dotnet = '77 passed, 0 failed, 0 skipped (Windows only)\n'
        x64 = rust.replace('target/debug', 'target/x86_64-pc-windows-msvc/debug')
        evidence = {'x-shipped': x64, 'x-defaults': x64, 'x-encodings': x64,
                    'library': '', 'msvc': '', 'cpp': cpp, 'dotnet': dotnet, 'panic': dotnet,
                    'shipped': rust, 'defaults': rust, 'encodings': rust, 'cpp-rust': cpp, 'dotnet-rust': dotnet,
                    'complete': ''}
        log = ''.join(f'=== {name}\n{body}' for name, body in evidence.items())
        self.assertEqual(gate.totals(log.replace('\n', '\r\n')), 6 * 9 + 2 * 74 + 3 * 77)
        for old, new in [('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc'), ('9 passed;', '0 passed;'), ('0 skipped', '1 skipped'), ('4 of 4', '3 of 4'),
                         ('=== msvc', '=== clang'), ('=== complete', ''), ('windows.rs', 'portable.rs')]:
            with self.subTest(old=old), self.assertRaises(gate.Failed):
                gate.totals(log.replace(old, new, 1))

    def test_the_guest_and_the_workflow_test_the_shipped_features(self):
        command = '--package math-motif-windows --no-default-features --features latex,mathml'
        self.assertIn(command, (gate.ROOT / '.github/workflows/windows.yml').read_text())
        shell = (gate.ROOT / 'scripts/windows-tests.sh').read_text()
        self.assertIn('step shipped', shell)
        self.assertIn('--no-default-features --features latex,mathml', shell)
