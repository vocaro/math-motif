"""The tool versions and the Cargo feature sets that the platform gate builds with.

They are apart from the gate, whose modules need Queuekeeper, so that a hosted runner can read them too. The
build scripts, the hosted workflows, queuekeeper.json and the documents name the same versions, and
scripts/tests/test_pins.py fails when one names another.
"""
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[1]
# The Rust is the one that src/rust-toolchain.toml names for rustup.
RUST = tomllib.loads((ROOT / 'src/rust-toolchain.toml').read_text())['toolchain']['channel']
NDK = '29.0.14206865'
GRADLE = '9.9.1'
# What scripts/build-windows.sh builds the Windows library with, for its default selection and for the Rust one.
FEATURES = {'native': 'latex,mathml',
            'rust': 'latex,mathml,outline-ink,rust-encodings'}
