"""The MathML Core tables that the operator and mathvariant generators read, pinned in mathml-core-pins.json
by the revision of w3c/mathml-core and each table's SHA-256.

    python3 tools/rust/mathml_core.py fetch [FOLDER]
        downloads each pinned table that FOLDER lacks, and writes it only if it matches its pin. A table that
        is there and differs from its pin is kept, and the command fails.
    python3 tools/rust/mathml_core.py pin CHECKOUT
        pins the tables as a w3c/mathml-core checkout has them at its HEAD: the first step of moving the
        generated tables to another revision. doc/licenses/W3C-LICENSE.txt names the revision too.

FOLDER holds the tables as a checkout does, in tables/. Unnamed, it is mathml-core/REVISION in the gate's
cache (MATHML_GATE_CACHE, or ~/Library/Caches/MathMotif/gate), which is where the generators' checks read them.
Only `fetch` downloads.
"""
import hashlib
import json
import os
import pathlib
import subprocess
import sys
import urllib.request

from generated_file import Unavailable, run

PINS = pathlib.Path(__file__).resolve().parent / "mathml-core-pins.json"
# No table is near this size: a larger answer is not one.
LIMIT = 8 * 1024 * 1024


def pins():
    return json.loads(PINS.read_text(encoding="utf-8"))


def cache():
    """Where the pinned tables are kept on this machine, beside the gate's other pinned sources."""
    root = os.environ.get("MATHML_GATE_CACHE", pathlib.Path.home() / "Library/Caches/MathMotif/gate")
    return pathlib.Path(root) / "mathml-core" / pins()["revision"]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def named(folder):
    """How to name the folder in a command: nothing for the cache."""
    return "" if folder is None else f" {folder}"


def table(path, folder=None):
    """The text of a pinned table, as tables/NAME, from the folder. It is unavailable if the folder lacks it,
    or holds other bytes than the pinned ones."""
    pinned = pins()
    expected = next((entry["sha256"] for entry in pinned["files"] if entry["path"] == path), None)
    if expected is None:
        raise Unavailable(f"{PINS.name} does not pin {path}. Add it there, then run "
                          "`python3 tools/rust/mathml_core.py pin CHECKOUT`.")
    source = (pathlib.Path(folder) if folder is not None else cache()) / path
    try:
        data = source.read_bytes()
    except OSError:
        raise Unavailable(f"{source} is missing. Run `python3 tools/rust/mathml_core.py fetch{named(folder)}` for "
                          f"the tables of {pinned['repository']} {pinned['revision']}.")
    if digest(data) != expected:
        raise Unavailable(f"{source} is not the table of {pinned['repository']} {pinned['revision']}: its SHA-256 "
                          f"is {digest(data)}, and {PINS.name} pins {expected}. To generate from another "
                          "revision, pin it first with `python3 tools/rust/mathml_core.py pin CHECKOUT`.")
    return data.decode("utf-8")


def fetch(folder=None, open_url=urllib.request.urlopen):
    """Download each pinned table that the folder lacks, and return how many that was."""
    pinned = pins()
    folder = pathlib.Path(folder) if folder is not None else cache()
    drifted = [entry["path"] for entry in pinned["files"]
               if (folder / entry["path"]).is_file() and digest((folder / entry["path"]).read_bytes()) != entry["sha256"]]
    if drifted:
        raise Unavailable(f"{len(drifted)} tables in {folder} differ from their pins and are kept for inspection; "
                          f"remove them to fetch them again: {', '.join(drifted)}")
    fetched = 0
    for entry in pinned["files"]:
        path = folder / entry["path"]
        if path.is_file():
            continue
        url = f"https://raw.githubusercontent.com/{pinned['repository']}/{pinned['revision']}/{entry['path']}"
        try:
            with open_url(url, timeout=30) as response:
                data = response.read(LIMIT + 1)
        except OSError as error:
            raise Unavailable(f"{url} could not be downloaded: {error}")
        if len(data) > LIMIT or digest(data) != entry["sha256"]:
            raise Unavailable(f"{url} is not the pinned table: its SHA-256 is {digest(data)}, and {PINS.name} pins "
                              f"{entry['sha256']}. It was not written.")
        path.parent.mkdir(parents=True, exist_ok=True)
        # Whole or not at all: a table cut short by a stop would differ from its pin and stop the next fetch.
        partial = path.with_name(path.name + ".part")
        partial.write_bytes(data)
        os.replace(partial, path)
        fetched += 1
    print(f"{folder}: {len(pinned['files'])} tables of {pinned['repository']} {pinned['revision']}, {fetched} fetched now")
    return fetched


def pin(checkout):
    """Pin the tables to what a checkout has at its HEAD."""
    checkout = pathlib.Path(checkout)
    pinned = pins()

    def git(*arguments):
        return subprocess.run(["git", "-C", str(checkout), *arguments], capture_output=True, text=True, check=True).stdout

    try:
        changed = git("status", "--porcelain", "--", *(entry["path"] for entry in pinned["files"]))
        if changed:
            raise Unavailable(f"{checkout} has tables that differ from its HEAD, which no revision names:\n"
                              + changed.rstrip())
        pinned["revision"] = git("rev-parse", "HEAD").strip()
        for entry in pinned["files"]:
            entry["sha256"] = digest((checkout / entry["path"]).read_bytes())
    except subprocess.CalledProcessError as error:
        raise Unavailable(f"{checkout} is not a git checkout: {error.stderr.strip()}")
    except OSError as error:
        raise Unavailable(f"{checkout} lacks a pinned table: {error}")
    PINS.write_text(json.dumps(pinned, indent=2) + "\n", encoding="utf-8")
    print(f"{PINS.name}: {len(pinned['files'])} tables of {pinned['repository']} {pinned['revision']}")


def main():
    arguments = sys.argv[1:]
    if arguments[:1] == ["fetch"] and len(arguments) <= 2:
        fetch(*arguments[1:])
    elif arguments[:1] == ["pin"] and len(arguments) == 2:
        pin(arguments[1])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    run(main)
