#!/usr/bin/env python3
"""Run a merge candidate on the Windows 11 ARM64 guest of this Mac. See doc/developer-guide.md."""
import contextlib
import fcntl
import hashlib
from pathlib import Path
import re
import subprocess
import signal
import sys
import tempfile
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]


class Failed(Exception):
    """The checked candidate failed."""


class Unmeasured(Exception):
    """The machine could not give a result."""

# Private to the operator, outside the checkout that supplies the program to test.
CONFIG = Path.home() / '.config/math-motif'
GUEST = CONFIG / 'windows-vm'
BOUND = 1900


def totals(output):
    """Check each test program. A successful transport can carry a partial log."""
    steps = re.split(r'^=== ([a-z-]+)\n', output.replace('\r', ''), flags=re.M)
    x64 = ['x-shipped', 'x-defaults', 'x-encodings']
    names = x64 + ['library', 'msvc', 'cpp', 'dotnet', 'panic', 'shipped', 'defaults', 'encodings',
             'cpp-rust', 'dotnet-rust', 'complete']
    if steps[1::2] != names:
        raise Failed(f'incomplete Windows run: saw {steps[1::2]}')
    logs = dict(zip(steps[1::2], steps[2::2]))
    total = 0
    for name in [*x64, 'shipped', 'defaults', 'encodings']:
        if name in x64 and r'x86_64-pc-windows-msvc' not in logs[name]:
            raise Failed(f'{name}: missing the x64 test executable')
        native = re.search(r'Running tests[\\/]windows\.rs .*?^test result: ok\. ([1-9]\d*) passed;', logs[name], re.M | re.S)
        if not native:
            raise Failed(f'{name}: missing the native Windows test results')
        suites = re.findall(r'^test result: ok\. (\d+) passed; 0 failed; 0 ignored;', logs[name], re.M)
        if len(suites) != logs[name].count('test result:'):
            raise Failed(f'{name}: Rust tests failed or were ignored')
        total += sum(map(int, suites))
    for name in ('cpp', 'cpp-rust'):
        suites = re.findall(r'^\d+: (\d+) of (\d+) tests passed, \d+ checks$', logs[name], re.M)
        if len(suites) != 2 or any(int(done) == 0 or done != expected for done, expected in suites):
            raise Failed(f'{name}: expected the C++ tests and panic tests to pass')
        total += sum(int(done) for done, _ in suites)
    for name in ('dotnet', 'panic', 'dotnet-rust'):
        result = re.findall(r'^([1-9]\d*) passed, 0 failed, 0 skipped \(Windows only\)$', logs[name], re.M)
        if len(result) != 1:
            raise Failed(f'{name}: missing, failed or skipped C# tests')
        total += int(result[0])
    return total


def control(*args, timeout=30):
    return subprocess.run(['prlctl', *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)


def checked(*args, timeout=30):
    result = control(*args, timeout=timeout)
    if result.returncode:
        detail = result.stdout.decode('utf-8', errors='replace').replace(args[1], '[guest]')
        raise Unmeasured(f'prlctl {args[0]} exited {result.returncode}: {detail[-750:]}')
    return result.stdout.decode('utf-8', errors='replace').strip()


@contextlib.contextmanager
def started(vm):
    """Leave a running, paused or suspended guest alone. Only one worktree may start it."""
    with (CONFIG / 'windows.lock').open('a') as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise Unmeasured('another Windows run holds this guest') from None
        if checked('status', vm).split()[-1:] != ['stopped']:
            raise Unmeasured('the Windows guest must be stopped and reserved for the gate')
        print('Starting the Windows guest', flush=True)
        checked('start', vm, timeout=120)
        try:
            # Starting the OS does not mean that Parallels Tools accepts commands yet.
            deadline = time.monotonic() + 120
            while time.monotonic() < deadline:
                # cmd can answer before PowerShell and the shared archive directory are available.
                # Only this read-only probe may be repeated. A lost reply to a build is ambiguous.
                probe = r"if ((Test-Path 'C:\mm') -and (Test-Path '\\Mac\Home\.config\math-motif')) { 'READY' }"
                ready = control('exec', vm, 'powershell.exe', '-NoProfile', '-NonInteractive', '-Command', probe, timeout=15)
                if not ready.returncode and ready.stdout.strip() == b'READY':
                    yield
                    return
                time.sleep(3)
            raise Unmeasured('Parallels Tools did not become ready')
        finally:
            print('Shutting down the Windows guest', flush=True)
            checked('stop', vm, '--noforce', timeout=120)
            if checked('status', vm).split()[-1:] != ['stopped']:
                raise Unmeasured('Windows did not shut down')


def powershell(vm, command, timeout=120):
    body = "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; " + command
    return checked('exec', vm, 'powershell.exe', '-NoProfile', '-NonInteractive', '-Command', body, timeout=timeout)


def verify(vm, archive):
    """A new folder for every invocation. No branch checkout or fetch in Windows."""
    name = 'gate-' + uuid.uuid4().hex[:12]
    folder = 'C:\\mm\\' + name
    source = r'\\Mac\Home\.config\math-motif' + '\\' + archive.name
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    powershell(vm, f"New-Item -ItemType Directory -Path '{folder}' | Out-Null")
    try:
        result = powershell(vm, f"""
Set-Location '{folder}'
Copy-Item -LiteralPath '{source}' -Destination source.tar
if ((Get-FileHash source.tar).Hash -ne '{digest}') {{ throw 'Wrong source archive' }}
tar.exe -xf source.tar
if ($LASTEXITCODE) {{ throw 'Could not unpack the candidate' }}
'Unpacked'
""")
        if 'Unpacked' not in result.splitlines():
            print(result[-1000:], flush=True)
            raise Unmeasured('Windows could not read or verify the candidate through the Parallels home share')
        # Parallels can lose the exit status. Require a marker from the controller
        # after Bash exits, in addition to the evidence from each test executable.
        output = powershell(vm, rf"""
Set-Location '{folder}'
$env:PATH='C:\Program Files\Git\bin;'+$env:PATH
& bash.exe --noprofile --norc scripts/windows-tests.sh
'EXIT=' + $LASTEXITCODE
""", timeout=BOUND)
        print(output, flush=True)
        if not output.endswith('EXIT=0'):
            raise Failed('the Windows script failed or its exit status is missing')
        return totals(output)
    finally:
        powershell(vm, f"Remove-Item -LiteralPath '{folder}' -Recurse -Force")


def interrupted(signum, frame):
    # Queuekeeper sends TERM before the outer time limit. Unwind the guest context on that path too.
    raise Unmeasured(f'Windows run interrupted by signal {signum}')


def main():
    signal.signal(signal.SIGTERM, interrupted)
    try:
        vm = str(uuid.UUID(GUEST.read_text().strip().strip('{}')))
        with tempfile.NamedTemporaryFile(dir=CONFIG, suffix='.tar') as archive:
            subprocess.run(['git', 'archive', '--format=tar', 'HEAD'], cwd=ROOT, stdout=archive, timeout=90, check=True)
            with started(vm):
                count = verify(vm, Path(archive.name))
        print(f'Executed {count} tests')
        return 0
    except Failed as error:
        print(f'Windows failed: {error}', file=sys.stderr)
        return 1
    except (OSError, ValueError, Unmeasured, subprocess.SubprocessError) as error:
        print(f'Windows unmeasured: {error}', file=sys.stderr)
        return 3


if __name__ == '__main__':
    sys.exit(main())
