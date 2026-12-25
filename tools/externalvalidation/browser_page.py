"""Run a script in a browser of its own and take the JSON it reports. Nothing leaves this Mac.

A server on the loopback interface serves the page and the folders it names. The browser runs with a
new profile, without a window, and is stopped when the page has reported.
"""
import atexit
import functools
import http.server
import json
import mimetypes
import os
import shutil
import signal
import subprocess
import tempfile
import threading
from pathlib import Path

import compare

# The page calls report(value) once, or its script fails and the error is reported.
PAGE = """<!doctype html><meta charset="utf-8">{head}<body><script>
const report = value => fetch('/result', {{method: 'POST', body: JSON.stringify(value)}});
const fail = error => report({{error: String(error && error.stack || error)}});
addEventListener('error', event => fail(event.message));
addEventListener('unhandledrejection', event => fail(event.reason));
</script>{body}</body>"""


class PageError(Exception):
    pass


def serve(page, folders):
    """A server for `page` and, under each name of `folders`, that folder's files."""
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
            if name in folders:
                root = Path(folders[name]).resolve()
                file = (root / rest.partition('?')[0]).resolve()
                if file.is_relative_to(root) and file.is_file():
                    return self.answer(200, file.read_bytes(), mimetypes.guess_type(file.name)[0] or 'application/octet-stream')
            return self.answer(404)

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


def run(browser, head, body, folders, timeout=300):
    """What the page reports, from `firefox`, `chrome`, or the system's WebKit for `safari`."""
    server, done, result = serve(PAGE.format(head=head, body=body), folders)
    profile = tempfile.mkdtemp(prefix=f'page-{browser}-')
    process = None
    try:
        with tempfile.TemporaryFile() as log:
            process = subprocess.Popen(command(browser, f'http://127.0.0.1:{server.server_port}/', profile),
                                       stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
            if not done.wait(timeout):
                log.seek(0)
                raise PageError(f'{browser} reported nothing in {timeout} s:\n{log.read().decode(errors="replace")[-2000:]}')
    finally:
        if process is not None:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            process.wait()
        server.shutdown()
        server.server_close()
        shutil.rmtree(profile, ignore_errors=True)
    if isinstance(result[0], dict) and 'error' in result[0]:
        raise PageError(f'{browser}: {result[0]["error"]}')
    return result[0]
