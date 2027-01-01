"""Replays of the Android and Windows push regressions and the repair handoff."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import platform_watch as watch


# Projected from actions/runs?branch=main&event=push and actions/runs/{id}/jobs.
BASE = "6e29ec8f"
FIRST = "c154cae7"
LATER = "bb5ba33c"
FIX = "2947eb43"
X64 = "test (windows-latest, x86_64-pc-windows-msvc)"
ARM = "test (windows-11-arm, aarch64-pc-windows-msvc)"
ANDROID = "android (auto, 31)"
PUSHES = [
    ("Windows", 53202960510, FIX, "success"),
    ("Windows", 53187474776, "34acf146", "failure"),
    ("Android", 53187474832, "34acf146", "success"),
    ("Windows", 53120402605, LATER, "failure"),
    ("Android", 53120402578, LATER, "failure"),
    ("Windows", 53004591335, "bdb53baa", "cancelled"),
    ("Windows", 52505684553, FIRST, "failure"),
    ("Android", 52505684535, FIRST, "failure"),
    ("Windows", 52466425462, BASE, "success"),
    ("Android", 52466425312, BASE, "success"),
]


class PlatformWatchTests(unittest.TestCase):
    def setUp(self):
        folder = self.enterContext(tempfile.TemporaryDirectory())
        self.root = Path(folder)
        self.enterContext(patch.object(watch, "directory", return_value=self.root))
        self.enterContext(patch.dict(os.environ, {"CODEX_THREAD_ID": "owner"}))

    def test_repeated_pushes_and_cancellation_keep_the_first_landing(self):
        self.assertEqual(watch.failures(PUSHES, lambda run: {X64: "failure"}), {})
        jobs = {53120402605: [X64], 53120402578: [ANDROID], 52505684553: [X64], 52505684535: [ANDROID]}
        self.assertEqual(watch.failures(PUSHES[3:], lambda run: {name: "failure" for name in jobs[run]}),
                         {FIRST: {X64: 53120402605, ANDROID: 53120402578}})
        self.assertEqual(watch.failures(PUSHES[1:], lambda run: {X64: "failure"}), {FIRST: {X64: 53187474776}})

    def test_a_different_failed_job_has_its_own_owner(self):
        jobs = {53187474776: [ARM, X64], 53120402605: [X64], 52505684553: [X64]}
        self.assertEqual(watch.failures(PUSHES[1:], lambda run: {name: "failure" for name in jobs[run]}),
                         {"34acf146": {ARM: 53187474776}, FIRST: {X64: 53187474776}})

    def test_a_pending_push_keeps_the_failure_until_the_job_passes(self):
        pending = [("Windows", 53202960510, FIX, None), *PUSHES[1:]]
        self.assertEqual(watch.failures(pending, lambda run: {X64: "failure"}), {FIRST: {X64: 53187474776}})

    def test_rebased_commit_has_the_original_session(self):
        watch.register("e8394929")
        event = dict(landedTip=FIRST, landedAs=FIRST, entry="qk2374-issue-162-wave-9", tip="e8394929")
        with patch.object(watch, "command", return_value='{"branch":"wave-9"}'):
            self.assertEqual(watch.owners(FIRST, [event]), [("wave-9", "owner")])
            self.assertEqual(watch.owners(LATER, [event]), [])

    def test_only_one_session_can_accept_and_a_stale_claim_can_be_taken_over(self):
        with patch.object(watch.time, "time", return_value=100):
            watch.claim("a" * 40)
            with patch.dict(os.environ, {"CODEX_THREAD_ID": "successor"}):
                with self.assertRaises(SystemExit):
                    watch.claim("a" * 40)
                with patch.object(watch.time, "time", return_value=100 + watch.LEASE + 1):
                    watch.claim("a" * 40)
                    self.assertEqual(watch.holder("a" * 40), "successor")
