# Silent playback check. The probe's SessionManager holds the lab mutex during rotation.
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
$env:CARGO_INCREMENTAL = '0'
pwsh -NoProfile -File C:\Projects\umbrify-ref\tools\cargo-q.ps1 build --release -q -p umbrify-engine --features silent --example playback_probe --manifest-path "$repo\Cargo.toml"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$labRoot = Join-Path $env:LOCALAPPDATA 'UmbrifyLab\session-root'
$dataDir = if (Test-Path -LiteralPath "$labRoot\umbrify\session.json") {
  "$labRoot\umbrify"
} elseif (Test-Path -LiteralPath "$labRoot\session.json") {
  $labRoot
} else {
  # Older lab layouts kept the session in a single named subdirectory.
  $candidates = @(Get-ChildItem -LiteralPath $labRoot -Directory -Attributes !ReparsePoint |
    Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'session.json') })
  if ($candidates.Count -ne 1) { throw 'Expected one lab session directory' }
  $candidates[0].FullName
}
try {
  $env:UMBRIFY_LAB_ROOT = $labRoot
  $env:UMBRIFY_DATA_DIR = $dataDir
  $env:UMBRIFY_CACHE_DIR = "$labRoot\probe-cache"
  $env:UMBRIFY_SILENT_AUDIO = '1'
  & "$repo\target\release\examples\playback_probe.exe"
} finally {
  Remove-Item Env:\UMBRIFY_LAB_ROOT, Env:\UMBRIFY_DATA_DIR, Env:\UMBRIFY_CACHE_DIR, Env:\UMBRIFY_SILENT_AUDIO -ErrorAction SilentlyContinue
}
exit $LASTEXITCODE
