"""The shared browser's life, with a program in place of the browser that answers as Chrome does."""
import os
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
import browsers

# Each picture is the process ID and the page's address. `hang` and `die` in the address do so.
STANDIN = f'''#!{sys.executable}
import base64, json, os, time
buffer = b''
def send(value): os.write(4, json.dumps(value).encode() + b'\\0')
while True:
    while b'\\0' not in buffer:
        data = os.read(3, 65536)
        if not data: raise SystemExit
        buffer += data
    text, _, buffer = buffer.partition(b'\\0')
    message = json.loads(text)
    method, result = message['method'], {{}}
    if method == 'Target.createTarget': result = {{'targetId': 't'}}
    if method == 'Target.attachToTarget': result = {{'sessionId': 's'}}
    if method == 'Page.navigate':
        url = message['params']['url']
        if 'hang' in url: time.sleep(600)
        if 'die' in url: raise SystemExit('the stand-in died')
        send({{'method': 'an event before the answer'}})
    if method == 'Runtime.evaluate': result = {{'result': {{'value': True}}}}
    if method == 'Page.captureScreenshot':
        result = {{'data': base64.b64encode(f'{{os.getpid()}} {{url}}'.encode()).decode()}}
    send({{'id': message['id'], 'result': result}})
    send({{'method': 'an event after the answer'}})
'''


def alive(process):
    try:
        os.kill(process, 0)
        return True
    except ProcessLookupError:
        return False


class BrowsersTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name).resolve()
        self.program = self.folder / 'standin'
        self.program.write_text(STANDIN)
        self.program.chmod(0o755)
        for name, value in (('APPLICATIONS', {'chrome': self.folder}), ('EXECUTABLES', {'chrome': 'standin'})):
            patch = mock.patch.object(browsers, name, value)
            patch.start()
            self.addCleanup(patch.stop)
        self.addCleanup(browsers.stop_all)

    def draw(self, page, timeout=30):
        target = self.folder / 'picture'
        browsers.screenshot('chrome', self.folder / page, target, 10, 10, timeout)
        process, url = target.read_text().split()
        self.assertEqual(url, (self.folder / page).as_uri())
        return int(process)

    def test_pictures_share_one_browser_until_it_is_stopped(self):
        first = self.draw('a')
        profile = browsers.running['chrome'].profile
        self.assertEqual(self.draw('b'), first)
        browsers.stop_all()
        self.assertFalse(profile.exists())
        self.assert_ends(first)

    def test_a_browser_is_replaced_after_its_share_of_pictures(self):
        with mock.patch.object(browsers, 'PAGES', 3):
            drew = [self.draw(page) for page in 'abcdefg']
        self.assertEqual([drew.count(process) for process in dict.fromkeys(drew)], [3, 3, 1])
        self.assert_ends(drew[0])

    def test_a_browser_that_holds_too_much_memory_is_replaced(self):
        first = self.draw('a')
        with mock.patch.object(browsers, 'MEMORY', 1):
            self.assertEqual(self.draw('b'), first)
        self.assert_ends(first)
        self.assertNotEqual(self.draw('c'), first)

    def test_after_a_hang_the_next_picture_has_a_new_browser(self):
        first = self.draw('a')
        with self.assertRaises(subprocess.TimeoutExpired):
            self.draw('hang', timeout=0.5)
        self.assert_ends(first)
        self.assertNotEqual(self.draw('a'), first)

    def test_a_browser_that_ends_is_reported_with_its_output(self):
        with self.assertRaisesRegex(RuntimeError, 'the stand-in died'):
            self.draw('die')
        self.draw('a')

    def test_the_browser_ends_with_a_run_that_is_killed(self):
        script = textwrap.dedent(f'''
            import sys, time
            from pathlib import Path
            sys.path.insert(0, {str(HERE)!r})
            import browsers
            browsers.APPLICATIONS, browsers.EXECUTABLES = {{'chrome': Path({str(self.folder)!r})}}, {{'chrome': 'standin'}}
            target = Path({str(self.folder / 'picture')!r})
            browsers.screenshot('chrome', Path({str(self.folder / 'a')!r}), target, 10, 10)
            print(target.read_text().split()[0], browsers.running['chrome'].profile, flush=True)
            time.sleep(600)''')
        with subprocess.Popen([sys.executable, '-c', script], stdout=subprocess.PIPE, text=True) as run:
            process, profile = run.stdout.readline().split()
            run.send_signal(signal.SIGKILL)
        self.addCleanup(shutil.rmtree, profile, ignore_errors=True)
        self.assert_ends(int(process))

    def assert_ends(self, process):
        limit = time.monotonic() + 10
        while alive(process) and time.monotonic() < limit:
            time.sleep(0.02)
        self.assertFalse(alive(process), 'the browser still runs')


if __name__ == '__main__':
    unittest.main()
