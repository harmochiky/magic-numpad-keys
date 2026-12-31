# Shared WSL-to-Windows helpers. Sourced by winbuild.sh and live.sh, not run directly.
# shellcheck shell=bash

die() { echo "${0##*/}: $*" >&2; exit 1; }

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
command -v wslpath >/dev/null || die "wslpath not found, run this inside WSL"
ps=${POWERSHELL:-$(command -v powershell.exe || wslpath -u 'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe')}
[[ -x $ps ]] || die "powershell.exe not found at $ps"
cdrive=$(wslpath -u 'C:\')

# Runs a PowerShell script passed as UTF-16 base64, so no quoting reaches the Windows command line.
run_ps() {
  local enc
  enc=$(printf '%s' "$1" | iconv -f UTF-8 -t UTF-16LE | base64 -w0)
  "$ps" -NoProfile -NonInteractive -EncodedCommand "$enc" </dev/null
}
# Quotes a value as a PowerShell single-quoted string.
psq() { local s=${1//\'/\'\'}; printf "'%s'" "$s"; }
