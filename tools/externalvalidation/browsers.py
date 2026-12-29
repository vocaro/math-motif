"""Pictures of local pages from an installed browser that stays open for many pictures.

Browsers keep memory of the pages they have shown, so a new one takes over after `PAGES` pictures, or
sooner when one holds more than `MEMORY`. A run of thousands of pictures otherwise fills the Mac.

The browser runs without a window and with a new temporary profile, never the user's. Chrome is
driven over a pipe and Firefox through Marionette, its automation interface, on a loopback port that
Firefox picks. It ends with this process, however this process ends (`keep`).
"""
import atexit
import base64
import json
import os
import select
import shutil
import signal
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path

APPLICATIONS = {'firefox': Path('/Applications/Firefox.app'), 'chrome': Path('/Applications/Google Chrome.app')}
EXECUTABLES = {'firefox': 'Contents/MacOS/firefox', 'chrome': 'Contents/MacOS/Google Chrome'}
PAGES = 40                                 # pictures that one browser draws
MEMORY = 4 << 20                           # kilobytes that a browser and its helpers may hold after a picture
FIRST = ('<!doctype html><meta charset="utf-8"><math style="font-family:STIX Two Math"><mtable><mtr><mtd><mi>x</mi></mtd></mtr>'
         '<mtr><mtd><mn>1</mn></mtd></mtr></mtable></math>')
# Asked of the new page once the browser has gone to it, whether or not it has loaded by then.
READY = ("new Promise(done => document.readyState === 'complete' ? done() : addEventListener('load', done))"
         ".then(() => document.fonts.ready).then(() => true)")
# Runs a command, whose output goes to the log, writes its status to standard output when it ends, and
# stops its whole process group at the end of standard input. `taken` gives the command its descriptors
# and `dropped` closes the shells' own, so that a pipe ends with the command.
KEEPER = '{{ "$@"{taken} >&2 & exec{dropped}; wait $!; echo $?; }} & exec{dropped} >&-; read _; kill -9 0'


def keep(command, log, descriptors=()):
    """Starts a command that ends with this process, however this process ends: a shell in the command's
    process group stops the group. The command has `descriptors` as its 3, 4 and so on. The process
    returned is the shell's, and its `stdout` gives the command's status once the command has ended."""
    script = KEEPER.format(taken=''.join(f' {number}<&{given}' for number, given in enumerate(descriptors, 3)),
                           dropped=''.join(f' {given}<&-' for given in descriptors))
    return subprocess.Popen(['/bin/sh', '-c', script, 'browser', *command], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=log, start_new_session=True, pass_fds=descriptors)


def end(process):
    """Stops all that `keep` started."""
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):  # The second is macOS's answer for a group that has ended.
        pass
    process.wait()
    process.stdin.close()


def output(log):
    """The end of what a browser wrote."""
    log.seek(0)
    return log.read().decode(errors='replace')[-2000:]


class Browser:
    """One running browser. After an error it is of no more use, and `close` stops it."""

    def __init__(self, renderer, timeout):
        self.renderer, self.deadline, self.buffer, self.number = renderer, time.monotonic() + timeout, b'', 0
        self.timeout, self.socket, self.pictures = timeout, None, 0
        self.profile = Path(tempfile.mkdtemp(prefix=f'browser-{renderer}-'))
        self.log = tempfile.TemporaryFile()
        theirs, self.output = os.pipe()
        self.input, answers = os.pipe()
        if renderer == 'firefox':
            # Marionette takes a free port and writes it to the profile. No setting of its own changes a drawing.
            (self.profile / 'user.js').write_text('user_pref("marionette.port", 0);\nuser_pref("remote.prefs.recommended", false);\n')
            arguments = ['--headless', '--no-remote', '--marionette', '--profile', str(self.profile)]
        else:
            arguments = ['--headless=new', '--no-first-run', '--no-default-browser-check', '--use-mock-keychain',
                         '--password-store=basic', '--hide-scrollbars', '--force-device-scale-factor=1',
                         '--force-color-profile=srgb', f'--user-data-dir={self.profile}', '--remote-debugging-pipe', 'about:blank']
        executable = str(APPLICATIONS[renderer] / EXECUTABLES[renderer])
        try:
            self.process = keep([executable, *arguments], self.log, (theirs, answers))
        finally:
            os.close(theirs)
            os.close(answers)
        try:
            self.start()
        except BaseException:
            self.close()
            raise

    def start(self):
        if self.renderer == 'chrome':
            target = self.command('Target.createTarget', {'url': 'about:blank'})['targetId']
            self.session = self.command('Target.attachToTarget', {'targetId': target, 'flatten': True})['sessionId']
            return
        port = self.profile / 'MarionetteActivePort'
        while not (port.exists() and port.read_text().strip()):
            self.remaining()
            if select.select([self.process.stdout], [], [], 0.05)[0]:
                raise self.ended()
        self.socket = socket.create_connection(('127.0.0.1', int(port.read_text())), timeout=self.remaining())
        self.message()  # The greeting.
        self.command('WebDriver:NewSession', {'capabilities': {'alwaysMatch': {'pageLoadStrategy': 'normal'}}})
        # The page that Firefox opens with runs no script, and the first formula that it draws can be
        # rounded to other pixels than the same one later. So neither is a picture's.
        first = self.profile / 'first.html'
        first.write_text(FIRST)
        self.picture(first.as_uri(), 800, 600, self.remaining())

    # Messages

    def remaining(self):
        left = self.deadline - time.monotonic()
        if left <= 0:
            raise subprocess.TimeoutExpired(self.renderer, self.timeout)
        return left

    def ended(self):
        return RuntimeError(f'{self.renderer} ended:\n{output(self.log)}')

    def read(self):
        source = self.socket or self.input
        if not select.select([source], [], [], self.remaining())[0]:
            raise subprocess.TimeoutExpired(self.renderer, self.timeout)
        data = self.socket.recv(1 << 20) if self.socket else os.read(self.input, 1 << 20)
        if not data:
            raise self.ended()
        return data

    def message(self):
        """The next message: Chrome ends each with a zero byte, and Marionette puts its length before it."""
        chunks, end = [self.buffer], b'\0' if self.renderer == 'chrome' else b':'
        while end not in chunks[-1]:
            chunks.append(self.read())
        text, _, rest = b''.join(chunks).partition(end)
        if self.renderer == 'firefox':
            chunks, length, size = [rest], int(text), len(rest)
            while size < length:
                chunks.append(self.read())
                size += len(chunks[-1])
            rest = b''.join(chunks)
            text, rest = rest[:length], rest[length:]
        self.buffer = rest
        return json.loads(text)

    def command(self, name, parameters=None):
        self.number += 1
        if self.renderer == 'firefox':
            data = json.dumps([0, self.number, name, parameters or {}]).encode()
            self.socket.settimeout(self.remaining())
            self.socket.sendall(b'%d:%s' % (len(data), data))
            _, _, error, result = self.message()
        else:
            request = {'id': self.number, 'method': name, 'params': parameters or {}}
            if hasattr(self, 'session'):
                request['sessionId'] = self.session
            os.write(self.output, json.dumps(request).encode() + b'\0')
            while (answer := self.message()).get('id') != self.number:
                pass
            error, result = answer.get('error'), answer.get('result')
        if error:
            raise RuntimeError(f'{self.renderer}: {name}: {error}')
        return result

    # Pictures

    def picture(self, url, width, height, timeout):
        """The page as PNG data, once it and its fonts have loaded."""
        self.deadline, self.timeout = time.monotonic() + timeout, timeout
        if self.renderer == 'chrome':
            self.command('Emulation.setDeviceMetricsOverride', {'width': width, 'height': height, 'deviceScaleFactor': 1, 'mobile': False})
            loaded = self.command('Page.navigate', {'url': url})
            if 'errorText' in loaded:
                raise RuntimeError(f'chrome: {url}: {loaded["errorText"]}')
            ready = self.command('Runtime.evaluate', {'expression': READY, 'awaitPromise': True, 'returnByValue': True})
            if ready['result'].get('value') is not True:
                raise RuntimeError(f'chrome: {url}: {ready}')
            data = self.command('Page.captureScreenshot', {'format': 'png'})['data']
        else:
            self.command('WebDriver:Navigate', {'url': url})
            for _ in range(3):  # The window's own frame is known only once it has a size.
                inner = self.command('WebDriver:ExecuteScript', {'script': 'return [innerWidth, innerHeight]', 'args': []})['value']
                if inner == [width, height]:
                    break
                outer = self.command('WebDriver:GetWindowRect')
                self.command('WebDriver:SetWindowRect', {'width': outer['width'] + width - inner[0], 'height': outer['height'] + height - inner[1]})
            else:
                raise RuntimeError(f'firefox: no window of {width} by {height} pixels')
            self.command('WebDriver:ExecuteScript', {'script': f'return {READY}', 'args': []})
            data = self.command('WebDriver:TakeScreenshot', {'full': False})['value']
        return base64.b64decode(data)

    def memory(self):
        """The resident kilobytes of this browser's own processes."""
        table = subprocess.run(['ps', '-axo', 'pgid=,rss='], check=True, capture_output=True, text=True, timeout=30).stdout
        return sum(int(size) for group, size in map(str.split, table.splitlines()) if int(group) == self.process.pid)

    def is_spent(self):
        """Whether another browser should draw the next picture."""
        self.pictures += 1
        return self.pictures >= PAGES or self.memory() > MEMORY

    def close(self):
        """Stops this browser's own processes and removes its profile."""
        end(self.process)
        self.process.stdout.close()
        if self.socket:
            self.socket.close()
        os.close(self.input)
        os.close(self.output)
        self.log.close()
        shutil.rmtree(self.profile, ignore_errors=True)


running, turns = {}, {name: threading.Lock() for name in APPLICATIONS}


def screenshot(renderer, source, target, width, height, timeout=300):
    """Saves a picture of a page. Pictures take turns in the one browser of their kind.

    `timeout` bounds a hang, not the work, and starts with the picture's turn. After any failure the
    browser is stopped, and the next picture starts another."""
    target.unlink(missing_ok=True)
    with turns[renderer]:
        try:
            if renderer not in running:
                running[renderer] = Browser(renderer, timeout)
            target.write_bytes(running[renderer].picture(source.as_uri(), width, height, timeout))
            if running[renderer].is_spent():
                stop(renderer)
        except BaseException:
            stop(renderer)
            raise


def stop(renderer):
    if browser := running.pop(renderer, None):
        browser.close()


@atexit.register
def stop_all():
    for renderer in list(running):
        stop(renderer)
