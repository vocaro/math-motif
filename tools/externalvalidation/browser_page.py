"""Run a script in a browser of its own and take the JSON it reports. Nothing leaves this Mac.

A server on the loopback interface serves the page and the folders it names. The browser runs with a
new profile, without a window, and is stopped when the page has reported or this process ends.

The page's process can die while the browser goes on, as Firefox does to show that a tab has crashed.
So the page holds a connection to the server, which its end closes, whichever process it ran in.
"""
import atexit
import functools
import http.server
import json
import mimetypes
import select
import shutil
import subprocess
import tempfile
import threading
from pathlib import Path

import browsers
import compare

BEAT = 60       # seconds between the bytes that keep a browser from giving up an idle connection
# The page calls report(value) once, or its script fails and the error is reported. `alive` is a name, so
# that the browser does not collect the response and close its connection.
PAGE = """<!doctype html><meta charset="utf-8">{head}<body><script>
const alive = fetch('/alive').catch(() => null);
const report = value => fetch('/result', {{method: 'POST', body: JSON.stringify(value)}});
const fail = error => report({{error: String(error && error.stack || error)}});
addEventListener('error', event => fail(event.message));
addEventListener('unhandledrejection', event => fail(event.reason));
</script>{body}</body>"""


class PageError(Exception):
    pass


def serve(page, folders):
    """A server for `page` and, under each name of `folders`, that folder's files. The event is set when
    the page has reported, which fills the list, or has ended, which leaves it empty."""
    done, result = threading.Event(), []

    class Handler(http.server.BaseHTTPRequestHandler):
        def answer(self, status, body=b'', kind='text/html; charset=utf-8'):
            self.send_response(status)
            self.send_header('Content-Type', kind)
            self.send_header('Content-Length', str(len(body)))
            # An isolated page has the finest clock that a browser gives.
            self.send_header('Cross-Origin-Opener-Policy', 'same-origin')
            self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            name, _, rest = self.path.lstrip('/').partition('/')
            if not name:
                return self.answer(200, page.encode())
            if name == 'alive':
                return self.hold()
            if name in folders:
                root = Path(folders[name]).resolve()
                file = (root / rest.partition('?')[0]).resolve()
                if file.is_relative_to(root) and file.is_file():
                    return self.answer(200, file.read_bytes(), mimetypes.guess_type(file.name)[0] or 'application/octet-stream')
            return self.answer(404)

        def hold(self):
            """Answers without an end, and waits for the page's side of the connection to close."""
            self.close_connection = True
            try:
                self.send_response(200)
                self.send_header('Content-Type', 'application/octet-stream')
                self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
                self.end_headers()
                while not select.select([self.connection], [], [], BEAT)[0]:
                    self.wfile.write(b'.')
            except OSError:
                pass
            done.set()

        def do_POST(self):
            body = self.rfile.read(int(self.headers['Content-Length']))
            self.answer(200)
            if self.path == '/result' and not done.is_set():
                result.append(json.loads(body))
                done.set()

        def log_message(self, *arguments):
            pass

    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, done, result


@functools.cache
def webkit():
    """The program that loads a page in WebKit, built once in a process."""
    folder = tempfile.mkdtemp(prefix='webkit-page-')
    atexit.register(shutil.rmtree, folder, ignore_errors=True)
    subprocess.run(['swiftc', '-O', '-swift-version', '6', str(compare.HERE / 'webkit_page.swift'), '-o', f'{folder}/webkit_page'],
                   check=True, timeout=600)
    return f'{folder}/webkit_page'


def command(browser, url, profile):
    if browser == 'safari':
        return [webkit(), url]
    executable = str(compare.APPLICATIONS[browser] / compare.EXECUTABLES[browser])
    if browser == 'firefox':
        return [executable, '--headless', '--no-remote', '--profile', profile, url]
    return [executable, '--headless=new', '--no-first-run', '--no-default-browser-check', '--use-mock-keychain',
            '--password-store=basic', '--disable-background-networking', '--disable-component-update', '--disable-sync',
            '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows',
            f'--user-data-dir={profile}', url]


def watch(process, done):
    """Sets the event when the browser itself ends, before or after its page has loaded."""
    with process.stdout:
        process.stdout.read()
    done.set()


def run(browser, head, body, folders, timeout=300):
    """What the page reports, from `firefox`, `chrome`, or the system's WebKit for `safari`."""
    server, done, result = serve(PAGE.format(head=head, body=body), folders)
    profile = tempfile.mkdtemp(prefix=f'page-{browser}-')
    process = None
    try:
        with tempfile.TemporaryFile() as log:
            process = browsers.keep(command(browser, f'http://127.0.0.1:{server.server_port}/', profile), log)
            threading.Thread(target=watch, args=(process, done), daemon=True).start()
            in_time = done.wait(timeout)
            if not result:
                raise PageError(f'{browser} {"or its page ended without a report" if in_time else f"reported nothing in {timeout} s"}:\n'
                                f'{browsers.output(log)}')
    finally:
        if process is not None:
            browsers.end(process)
        server.shutdown()
        server.server_close()
        shutil.rmtree(profile, ignore_errors=True)
    if isinstance(result[0], dict) and 'error' in result[0]:
        raise PageError(f'{browser}: {result[0]["error"]}')
    return result[0]
