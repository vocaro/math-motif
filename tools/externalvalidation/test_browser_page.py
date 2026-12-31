"""How a page's run ends, with a program in place of the browser. No browser starts."""
import shutil
import signal
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import browser_page
import compare
from test_browsers import alive

# Loads the page and does what its body says, as a browser with a helper process. Its connection to
# `/alive` is the page's, and closes without the browser in `crash the page`.
STANDIN = f'''#!{sys.executable}
import os, subprocess, sys, time, urllib.request
page = urllib.request.urlopen(sys.argv[-1]).read().decode()
if 'end at once' in page: raise SystemExit('the stand-in ended')
if 'crash the page' in page:
    # Only the child holds the connection. Exit without closing it or running Python cleanup.
    child = "import os, sys, urllib.request; held = urllib.request.urlopen(sys.argv[1]); os._exit(17)"
    completed = subprocess.run([sys.executable, '-c', child, sys.argv[-1] + 'alive'], timeout=10)
    if completed.returncode != 17: raise SystemExit('the page failed to open its connection')
else:
    held = urllib.request.urlopen(sys.argv[-1] + 'alive')
if 'report' in page.rpartition('</script>')[2]: urllib.request.urlopen(sys.argv[-1] + 'result', b'[1]')
if 'stay' in page:
    helper = subprocess.Popen(['/bin/sleep', '600'])
    print('processes', os.getpid(), helper.pid, sys.argv[-2], file=open(os.environ['STANDIN_NOTE'], 'w'), flush=True)
time.sleep(600)
'''


class PageTests(unittest.TestCase):
    def setUp(self):
        self.folder = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        (self.folder / 'standin').write_text(STANDIN)
        (self.folder / 'standin').chmod(0o755)
        self.enterContext(mock.patch.object(compare, 'APPLICATIONS', {'firefox': self.folder}))
        self.enterContext(mock.patch.object(compare, 'EXECUTABLES', {'firefox': 'standin'}))

    def fails(self, body, message, timeout=60, limit=30):
        start = time.monotonic()
        with self.assertRaisesRegex(browser_page.PageError, message):
            browser_page.run('firefox', '', body, {}, timeout=timeout)
        self.assertLess(time.monotonic() - start, limit)

    def test_a_report_ends_the_run(self):
        self.assertEqual(browser_page.run('firefox', '', 'report', {}, timeout=60), [1])

    def test_a_browser_that_ends_is_reported_with_its_output(self):
        self.fails('end at once', '(?s)ended without a report.*the stand-in ended')

    def test_a_page_whose_process_dies_is_reported_while_the_browser_runs(self):
        self.fails('crash the page', '^firefox or its page ended without a report:', limit=5)

    def test_a_page_that_says_nothing_is_stopped_at_the_limit(self):
        self.fails('wait', 'reported nothing in 2 s', timeout=2)

    def test_the_connection_of_a_page_stays_open_past_a_beat(self):
        with mock.patch.object(browser_page, 'BEAT', 0.05):
            self.fails('wait', 'reported nothing in 2 s', timeout=2)

    def test_the_browser_ends_with_a_run_that_is_killed(self):
        for sent in (signal.SIGTERM, signal.SIGKILL):
            with self.subTest(sent.name):
                self.kill(sent)

    def kill(self, sent):
        note = self.folder / f'note-{sent.name}'
        script = textwrap.dedent(f'''
            import os, sys
            from pathlib import Path
            sys.path.insert(0, {str(HERE)!r})
            os.environ['STANDIN_NOTE'] = {str(note)!r}
            import browser_page, compare
            compare.APPLICATIONS, compare.EXECUTABLES = {{'firefox': Path({str(self.folder)!r})}}, {{'firefox': 'standin'}}
            browser_page.run('firefox', '', 'stay', {{}})''')
        with subprocess.Popen([sys.executable, '-c', script]) as run:
            limit = time.monotonic() + 30
            while not (note.exists() and note.read_text().endswith('\n')) and time.monotonic() < limit:
                time.sleep(0.02)
            _, browser, helper, profile = note.read_text().split()
            run.send_signal(sent)
        self.addCleanup(shutil.rmtree, profile, ignore_errors=True)
        limit = time.monotonic() + 10
        while (alive(int(browser)) or alive(int(helper))) and time.monotonic() < limit:
            time.sleep(0.02)
        self.assertEqual([alive(int(browser)), alive(int(helper))], [False, False], 'the browser still runs')


if __name__ == '__main__':
    unittest.main()
