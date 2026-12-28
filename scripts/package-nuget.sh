#!/usr/bin/env bash
# Packs the .NET library for VERSION as dist/MathMotif.VERSION.nupkg and checks the package. The native
# library and the notices of each architecture come from RUNTIMES/win-x64 and RUNTIMES/win-arm64, each
# the dist/runtime that scripts/package-windows-sdk.sh made for that architecture.
#
#   scripts/package-nuget.sh VERSION RUNTIMES
set -euo pipefail

usage='usage: scripts/package-nuget.sh VERSION RUNTIMES'
version=${1:?$usage}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "VERSION is MAJOR.MINOR.PATCH, such as 1.0.0" >&2; exit 2; }
runtimes=$(cd "${2:?$usage}" && pwd)
cd "$(dirname "$0")/.."

# The check below takes the one package that is there.
rm -f dist/MathMotif.*.nupkg
# Version is the library's own, which its assembly states, and PackageVersion is the package's.
dotnet pack src/bindings/windows/dotnet/MathMotif -c Release -o dist -p:Version="$version" -p:PackageVersion="$version" -p:NativeArtifactDirectory="$runtimes"
python3 scripts/verify_nuget_package.py "dist/MathMotif.$version.nupkg" "$version"
# The libraries are shipped ones: without the hook of the panic tests.
python3 scripts/check_test_hooks.py "dist/MathMotif.$version.nupkg"
python3 - <<'PY'
from pathlib import Path
import zipfile
from scripts.nuget_readme import GUIDE, render
package, = Path('dist').glob('MathMotif.*.nupkg')
with zipfile.ZipFile(package) as archive:
    assert archive.read('README.md').decode('utf-8') == render(GUIDE.read_text(encoding='utf-8'))
    required = {'lib/net10.0/MathMotif.dll', 'LICENSE'}
    required.update(f'runtimes/{rid}/native/math_motif_windows.dll' for rid in ('win-x64', 'win-arm64'))
    assert required <= set(archive.namelist()), required - set(archive.namelist())
PY
