import struct
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from verify_nuget_package import verify  # noqa: E402


def pe_header(machine):
    header = bytearray(70)
    header[:2] = b'MZ'
    struct.pack_into('<I', header, 0x3C, 64)
    header[64:68] = b'PE\0\0'
    struct.pack_into('<H', header, 68, machine)
    return header


class VerifyNuGetPackageTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.package = Path(scratch.name) / 'MathMotif.2.0.0.nupkg'
        self.entries = {
            'MathMotif.nuspec': '''<package xmlns="http://schemas.microsoft.com/packaging/2013/05/nuspec.xsd">
                <metadata><id>MathMotif</id><version>2.0.0</version><readme>README.md</readme>
                <license type="file">LICENSE</license></metadata></package>''',
            'lib/net10.0/MathMotif.dll': b'managed assembly',
            'LICENSE': b'license', 'README.md': b'readme',
            'licenses/THIRD_PARTY_NOTICES.md': b'notices',
            'licenses/Windows-x64-Rust-crates.txt': b'crates',
            'licenses/Windows-ARM64-Rust-crates.txt': b'crates',
            'runtimes/win-x64/native/math_motif_windows.dll': pe_header(0x8664),
            'runtimes/win-arm64/native/math_motif_windows.dll': pe_header(0xAA64),
        }

    def write_package(self):
        with zipfile.ZipFile(self.package, 'w') as archive:
            for name, data in self.entries.items():
                archive.writestr(name, data)

    def test_verified_package_contains_both_correct_architectures(self):
        self.write_package()
        verify(self.package, '2.0.0')

    def test_wrong_version_fails(self):
        self.write_package()
        with self.assertRaisesRegex(ValueError, 'version'):
            verify(self.package, '2.1.0')

    def test_swapped_arm64_dll_fails(self):
        self.entries['runtimes/win-arm64/native/math_motif_windows.dll'] = pe_header(0x8664)
        self.write_package()
        with self.assertRaisesRegex(ValueError, 'architecture'):
            verify(self.package, '2.0.0')

    def test_missing_notices_fails(self):
        del self.entries['licenses/Windows-x64-Rust-crates.txt']
        self.write_package()
        with self.assertRaises(KeyError):
            verify(self.package, '2.0.0')
