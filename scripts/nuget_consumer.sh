#!/usr/bin/env bash
# Exercise a package as an installed dependency in a clean Windows console app.
set -euo pipefail
version=$1
source=$2
architecture=$3
consumer=$(mktemp -d)
trap 'rm -rf "$consumer"' EXIT
export NUGET_PACKAGES="$(cygpath -m "$consumer/packages")"
dotnet new console --framework net10.0 --no-restore -o "$consumer/app"
cat > "$consumer/app/Program.cs" <<'CS'
using MathMotif;
using System.Runtime.InteropServices;
if (!RuntimeInformation.ProcessArchitecture.ToString().Equals(args[0], StringComparison.OrdinalIgnoreCase))
    throw new Exception($"Unexpected process architecture: {RuntimeInformation.ProcessArchitecture}");
var formula = MathMLNode.Parse("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>"u8);
using var layout = new MathLayout(formula, new MathStyle(28));
if (layout.Width <= 0) throw new Exception("The packaged native library could not lay out a formula.");
Console.WriteLine($"{RuntimeInformation.ProcessArchitecture}: {layout.Width}");
CS
dotnet add "$consumer/app/app.csproj" package MathMotif --version "$version" --source "$source"
dotnet run --project "$consumer/app" --no-restore -- "$architecture"
