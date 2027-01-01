#!/usr/bin/env bash
# Runs a development build and takes pictures of its own window. It never takes the focus, never
# installs the key hook and never touches the installed helper.
# Usage: bash tools/shots.sh <output folder> <scale> <step>...
#   click:X,Y  drag:X,Y,X2,Y2  down:X,Y  up:X,Y  move:X,Y  wheel:X,Y,STEPS  ctrlwheel:X,Y,STEPS
#   key:VK,SCAN  keyup:VK,SCAN  text:WORDS  wait:MS  shot:NAME  stats:NAME  menu:NAME  tree:NAME  hide  show
# menu takes a picture of the open menu, tree lists what a screen reader finds.
# Positions are in logical pixels. Messages are posted to the window, so the real mouse and
# keyboard are left alone.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/win.sh"
out=${1:?output folder}; scale=${2:?scale}; shift 2
exe=${SHOTS_EXE:-$root/target/x86_64-pc-windows-gnullvm/release/magic-numpad-keys.exe}
[[ -f $exe ]] || die "no build at $exe"

wintemp=$(cd "$cdrive" && run_ps '[IO.Path]::GetTempPath()' | tr -d '\r')
work=$(mktemp -d "$(wslpath -u "$wintemp")/NumpadKeysShots.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
cp -- "$exe" "$work/magic-numpad-keys.exe"
if [[ -n ${SHOTS_SETTINGS:-} ]]; then cp -- "$SHOTS_SETTINGS" "$work/settings.ini"; fi
printf '%s\n' "$@" >"$work/steps.txt"

script=$(printf '$work = %s; $scale = %s\n' "$(psq "$(wslpath -w "$work")")" "$scale"
cat <<'PS'
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Text;
public static class W {
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rr, B; }
  public static IntPtr Find(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var s = new StringBuilder(99); GetClassName(h, s, 99);
      if (p == pid && s.ToString() == "MagicNumpadKeysWindow") { found = h; return false; } return true; }, IntPtr.Zero);
    return found;
  }
  public static R Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r; }
  public static void Shot(IntPtr h, string file) {
    R r = Rect(h);
    using (var b = new Bitmap(r.Rr - r.L, r.B - r.T)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } b.Save(file); }
  }
}
'@
[void][W]::SetThreadDpiAwarenessContext([IntPtr]-4)
$p = Start-Process -FilePath "$work\magic-numpad-keys.exe" -WorkingDirectory $work -PassThru -ArgumentList @('--dev', '--show', '--as-focused', '--scale', $scale, '--pos', '40,40')
try {
  $h = [IntPtr]::Zero
  for ($i = 0; $i -lt 60 -and ($h -eq [IntPtr]::Zero -or -not [W]::IsWindowVisible($h)); $i++) { Start-Sleep -Milliseconds 100; $h = [W]::Find($p.Id) }
  if ($h -eq [IntPtr]::Zero) { [Console]::WriteLine("no window, exited: $($p.HasExited)"); exit 1 }
  Start-Sleep -Milliseconds 700
  function At($x, $y) { [IntPtr](([int]([double]$y * $scale) -shl 16) -bor ([int]([double]$x * $scale) -band 0xFFFF)) }
  function Screen($x, $y) { $r = [W]::Rect($h); [IntPtr](((([int]([double]$y * $scale)) + $r.T) -shl 16) -bor ((([int]([double]$x * $scale)) + $r.L) -band 0xFFFF)) }
  function Post($m, $w, $l) { [void][W]::PostMessage($h, $m, [IntPtr]$w, $l) }
  foreach ($s in Get-Content "$work\steps.txt") {
    if (-not $s) { continue }
    $n, $a = $s -split ':', 2
    $v = if ($a) { $a -split ',' } else { @() }
    switch ($n) {
      'click' { Post 0x201 1 (At $v[0] $v[1]); Post 0x202 0 (At $v[0] $v[1]) }
      'down' { Post 0x201 1 (At $v[0] $v[1]) }
      'up' { Post 0x202 0 (At $v[0] $v[1]) }
      'move' { Post 0x200 0 (At $v[0] $v[1]) }
      'drag' { Post 0x201 1 (At $v[0] $v[1]); Post 0x200 1 (At $v[2] $v[3]); Post 0x202 0 (At $v[2] $v[3]) }
      'wheel' { Post 0x20A ([int64]([int]$v[2] * 120) * 65536) (Screen $v[0] $v[1]) }
      'ctrlwheel' { Post 0x20A ([int64]([int]$v[2] * 120) * 65536 + 8) (Screen $v[0] $v[1]) }
      'key' { Post 0x100 ([int]$v[0]) ([IntPtr](1 -bor ([int]$v[1] -shl 16))) }
      'keyup' { Post 0x101 ([int]$v[0]) ([IntPtr]([int64]0xC0000001L -bor ([int64][int]$v[1] -shl 16))) }
      'text' { $e = [W]::FindWindowEx($h, [IntPtr]::Zero, 'Edit', $null); [void][W]::SendMessage($e, 0x0C, [IntPtr]::Zero, $a) }
      'wait' { Start-Sleep -Milliseconds ([int]$a) }
      'hide' { Post 0x10 0 ([IntPtr]::Zero) }
      'show' { Post 0x8005 0 ([IntPtr]::Zero) }
      'shot' { Start-Sleep -Milliseconds 120; [W]::Shot($h, "$work\$a.png") }
      'menu' { Start-Sleep -Milliseconds 300; $m = [W]::FindWindowEx([IntPtr]::Zero, [IntPtr]::Zero, '#32768', $null); if ($m -ne [IntPtr]::Zero) { [W]::Shot($m, "$work\$a.png") } else { "$a no menu" } }
      'tree' {
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
        $e = [Windows.Automation.AutomationElement]::FromHandle($h)
        $all = $e.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
        "$a $($all.Count) elements"
        $all | Group-Object { $_.Current.ControlType.ProgrammaticName } | ForEach-Object { "  $($_.Count) $($_.Name): " + (($_.Group | Select-Object -First 4 | ForEach-Object { $_.Current.Name }) -join ' / ') }
      }
      'stats' { $p.Refresh(); $r = [W]::Rect($h); "$a cpu $([int]$p.TotalProcessorTime.TotalMilliseconds) ms, private $([math]::Round($p.PrivateMemorySize64/1MB,1)) MB, working $([math]::Round($p.WorkingSet64/1MB,1)) MB, handles $($p.HandleCount), threads $($p.Threads.Count), window $($r.Rr-$r.L)x$($r.B-$r.T), visible $([W]::IsWindowVisible($h))" }
      default { [Console]::WriteLine("unknown step $s"); exit 1 }
    }
    if ($n -ne 'stats') { Start-Sleep -Milliseconds 25 }
    if ($p.HasExited) { [Console]::WriteLine("the app stopped after $s"); exit 1 }
  }
} finally {
  if (-not $p.HasExited) { Stop-Process -Id $p.Id; [void]$p.WaitForExit(4000) }
}
PS
)
(cd "$work" && run_ps "$script") || die "failed"
mkdir -p -- "$out"
shopt -s nullglob
for f in "$work"/*.png; do install -m 644 -- "$f" "$out/"; done
if [[ -n ${SHOTS_KEEP_SETTINGS:-} && -f $work/settings.ini ]]; then cp -- "$work/settings.ini" "$SHOTS_KEEP_SETTINGS"; fi
