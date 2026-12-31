#!/usr/bin/env bash
# Builds and tests magic-numpad-keys from WSL with the Windows .NET Framework 4 compiler.
# Usage: bash tools/winbuild.sh build|test|check
#   build  compiles magic-numpad-keys.exe and magic-numpad-keys-tests.exe
#   test   compiles magic-numpad-keys-tests.exe and runs it
#   check  compiles both and runs the tests
# Sources are copied to a fresh folder in the Windows TEMP and compiled there.
# Only finished exes are copied back to build/. Nothing is installed or launched
# apart from the test exe, which touches no hooks, devices or settings.
set -euo pipefail

mode=${1:-}
case $mode in
  build) app=true  tests=true run=false ;;
  test)  app=false tests=true run=true  ;;
  check) app=true  tests=true run=true  ;;
  *) echo "usage: $0 build|test|check" >&2; exit 2 ;;
esac

source "$(dirname "${BASH_SOURCE[0]}")/win.sh"
out=$root/build
sources=(MagicNumpadKeys.cs MagicNumpadKeysTests.cs)

for f in "${sources[@]}"; do [[ -f $root/$f ]] || die "missing $f"; done

wintemp=$(cd "$cdrive" && run_ps '[IO.Path]::GetTempPath()' | tr -d '\r')
[[ -n $wintemp ]] || die "could not read the Windows TEMP folder"
tempdir=$(wslpath -u "$wintemp")
[[ -d $tempdir ]] || die "Windows TEMP not reachable at $tempdir"

work=$(mktemp -d "$tempdir/NumpadKeysBuild.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
for f in "${sources[@]}"; do cp -- "$root/$f" "$work/"; done

script=$(printf '$work = %s; $app = $%s; $tests = $%s; $run = $%s\n' \
  "$(psq "$(wslpath -w "$work")")" "$app" "$tests" "$run"
cat <<'PS'
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-Location -LiteralPath $work
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path -LiteralPath $csc)) { [Console]::WriteLine("csc.exe not found at $csc"); exit 1 }
function Csc { & $csc /nologo /r:System.Windows.Forms.dll /r:System.Drawing.dll @args; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } }
if ($app) { Csc /target:winexe /optimize+ /out:magic-numpad-keys.exe MagicNumpadKeys.cs }
if ($tests) { Csc /target:exe /define:LOGIC_TESTS /out:magic-numpad-keys-tests.exe MagicNumpadKeys.cs MagicNumpadKeysTests.cs }
if ($run) { & .\magic-numpad-keys-tests.exe; exit $LASTEXITCODE }
exit 0
PS
)

(cd "$work" && run_ps "$script") || die "$mode failed"

mkdir -p -- "$out"
cp -- "$work"/*.exe "$out/"
(cd "$out" && sha256sum -- *.exe >SHA256SUMS)
echo "winbuild: $mode ok, output in build/"
