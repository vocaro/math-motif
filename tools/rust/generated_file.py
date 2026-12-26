"""What the generators in this folder share: each writes one file, or with --check compares it.

A check exits 0 only after it compared the file with what the generator writes now. It exits 1 when the
two differ, and 2 when the generator could not read what it generates from.
"""
import argparse
import difflib
import pathlib
import sys

# How many lines of a difference a failed check prints.
SHOWN = 60


class Unavailable(Exception):
    """What a generator reads is missing, or is not what it is pinned to. The message says what to do."""


def options(description, output):
    """The options every generator takes. Each adds its own."""
    parser = argparse.ArgumentParser(description=description, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true",
                        help="write nothing, and fail if the file differs from what would be written")
    parser.add_argument("--output", type=pathlib.Path, default=pathlib.Path(output),
                        help="the file to write, or with --check to compare (default: %(default)s)")
    return parser


def settle(output, text, check, command):
    """Write the text to the output file. With check, write nothing and exit 1 unless the file holds the text.

    command is what writes the file, for the message."""
    if not check:
        output.write_text(text, encoding="utf-8")
        return
    try:
        held = output.read_bytes()
    except OSError as error:
        raise SystemExit(f"{output} could not be read: {error}")
    if held == text.encode("utf-8"):
        print(f"{output} is what `{command}` writes")
        return
    difference = list(difflib.unified_diff(held.decode("utf-8", errors="replace").splitlines(), text.splitlines(),
                                           str(output), f"what `{command}` writes", lineterm="", n=1))
    if len(difference) > SHOWN:
        difference[SHOWN:] = [f"... and {len(difference) - SHOWN} more lines"]
    print("\n".join(difference or ["The two differ only in their line endings or their last newline."]))
    raise SystemExit(f"{output} differs from what `{command}` writes: it was edited by hand, or the generator "
                     "or what it reads has changed since the file was written")


def run(work):
    """Run a generator's main function. One that cannot read what it generates from exits 2 with the reason."""
    try:
        work()
    except Unavailable as error:
        print(error, file=sys.stderr)
        raise SystemExit(2)
