#!/usr/bin/env bash
# Looks at and updates the helper installed on this PC.
# Usage: bash tools/live.sh status|install|rollback
#   status    read-only: running copy, installed build, driver, Fn setting, sign-in shortcut
#   install   swaps in build/magic-numpad-keys.exe, keeping the old one in backup/
#   rollback  puts the newest backup back
# Only magic-numpad-keys.exe is ever replaced. The driver, service, registry and startup items are left alone.
# NUMPAD_KEYS_HOME (a Windows path) points at another folder, for trying this script out safely.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/win.sh"

mode=${1:-}
case $mode in status|install|rollback) ;; *) echo "usage: $0 status|install|rollback" >&2; exit 2 ;; esac

built=$root/build/magic-numpad-keys.exe
hash=
if [[ -f $built ]]; then hash=$(sha256sum "$built" | cut -d' ' -f1); fi
if [[ $mode == install ]]; then
  [[ -n $hash ]] || die "no build yet, run make check first"
  for f in MagicNumpadKeys.cs MagicNumpadKeysTests.cs; do
    [[ $built -nt $root/$f ]] || die "$f is newer than the build, run make check first"
  done
fi

vars=$(printf '$mode = %s; $built = %s; $builtHash = %s; $dir = %s\n' "$(psq "$mode")" \
  "$(psq "$(wslpath -w "$root")\\build\\magic-numpad-keys.exe")" "$(psq "$hash")" "$(psq "${NUMPAD_KEYS_HOME:-}")")
script=$vars$'\n'$(cat <<'PS'
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'MagicKeyboardA1843' }
$exe = Join-Path $dir 'magic-numpad-keys.exe'
$backups = Join-Path $dir 'backup'
function Fail($text) { [Console]::WriteLine("FAILED: $text"); exit 1 }
function Running { @(Get-Process -Name magic-numpad-keys -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) }
function Hash($path) { (Get-FileHash -LiteralPath $path).Hash.ToLower() }
function Newest { Get-ChildItem -LiteralPath $backups -Filter 'magic-numpad-keys.*.exe' -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1 }
function Stop-Helper {
  $p = Running
  if ($p.Count) { $p | Stop-Process; $p | Wait-Process -Timeout 5 }
}
function Start-Helper {
  Start-Process -FilePath $exe -WorkingDirectory $dir
  Start-Sleep -Seconds 2
  (Running).Count -eq 1
}
if (-not (Test-Path -LiteralPath $exe)) { Fail "no helper installed at $exe" }

if ($mode -eq 'status') {
  $p = Running
  if ($p.Count) { "helper     running, pid $($p[0].Id), since $($p[0].StartTime.ToString('yyyy-MM-dd HH:mm'))" } else { 'helper     NOT running' }
  "installed  $exe"
  "           $(Hash $exe)"
  if (-not $builtHash) { 'build      none, run make check' }
  elseif ($builtHash -eq (Hash $exe)) { 'build      same as installed' }
  else { "build      $builtHash, not the installed file (a rebuild of the same source also differs)" }
  $b = Newest
  if ($b) { "backup     $($b.Name)" } else { 'backup     none' }
  $kbd = @(Get-PnpDevice -Class HIDClass -PresentOnly -ErrorAction SilentlyContinue | Where-Object { ($_.HardwareID -join ' ') -match 'VID&0001004C_PID&026C|VID_05AC&PID_026C' -and $_.InstanceId -notlike 'HID\*' })
  if (-not $kbd.Count) { 'keyboard   not connected' }
  foreach ($k in $kbd) {
    $filter = (Get-PnpDeviceProperty -InstanceId $k.InstanceId -KeyName DEVPKEY_Device_LowerFilters).Data -join ', '
    "keyboard   $($k.InstanceId.Split('\')[0]), status $($k.Status), driver filter $filter"
  }
  $fn = Get-ItemProperty -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Services\KeyMagic2' -Name OSXFnBehavior -ErrorAction SilentlyContinue
  if ($fn) { "fn         OSXFnBehavior $($fn.OSXFnBehavior -join ' ') (should be 0)" } else { 'fn         OSXFnBehavior not set' }
  $link = Join-Path ([Environment]::GetFolderPath('Startup')) 'magic-numpad-keys.lnk'
  if (Test-Path -LiteralPath $link) { 'sign-in    starts at sign-in' } else { 'sign-in    NO startup shortcut' }
  exit 0
}

if ($mode -eq 'install') {
  # Copy next to the target first, so the helper is only down for a rename.
  $new = "$exe.new"
  Copy-Item -LiteralPath $built -Destination $new -Force
  if ((Hash $new) -ne $builtHash) { Remove-Item -LiteralPath $new; Fail 'the copied build does not match, nothing was changed' }
  [void](New-Item -ItemType Directory -Path $backups -Force)
  $old = Join-Path $backups ('magic-numpad-keys.' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '.exe')
  Copy-Item -LiteralPath $exe -Destination $old
  Stop-Helper
  Move-Item -LiteralPath $new -Destination $exe -Force
  if (Start-Helper) { "installed and running, previous copy is $old"; exit 0 }
  Stop-Helper
  Move-Item -LiteralPath $old -Destination $exe -Force
  if (Start-Helper) { Fail 'the new build did not stay running, the previous one is back and running' }
  Fail 'the new build did not stay running. The previous one is back in place but is NOT running'
}

$b = Newest
if (-not $b) { Fail "no backup in $backups" }
Stop-Helper
Move-Item -LiteralPath $b.FullName -Destination $exe -Force
if (Start-Helper) { "rolled back to $($b.Name) and running"; exit 0 }
Fail "rolled back to $($b.Name) but it is NOT running"
PS
)

cd "$cdrive"
run_ps "$script"
