# Builds the Windows part of a release: umbrify-setup.exe (installs itself), umbrify-portable.zip and SHA256SUMS.txt.
# UMBRIFY_BUILD_VERSION names a nightly build. Nothing is uploaded. For a whole release: tools\publish.ps1.
#   pwsh -File tools\release.ps1 [-Out <folder>] [-Cargo <command that takes cargo's arguments>] [-Check]
# -Check installs, starts, replaces and removes the result in a folder of its own, on a desktop nobody sees.
# -NoBuild takes the program that is there.
param([string]$Out = "$PSScriptRoot\..\target\dist", [string]$Cargo = 'cargo', [switch]$Check, [switch]$NoBuild)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
Push-Location $root
try {
    $build = @(if ($NoBuild) { '--version' } else { 'build', '--release', '--locked', '-p', 'umbrify-app' })
    # Nothing goes out without the licenses of what is in it.
    $licenses = 'run', '--locked', '-p', 'umbrify-release', '--', 'licenses', '--check'
    foreach ($step in $licenses, $build) {
        if ($Cargo -like '*.ps1') { & pwsh -NoProfile -File $Cargo @step } else { & $Cargo @step }
        if ($LASTEXITCODE) { throw "cargo $($step -join ' ') failed with $LASTEXITCODE" }
    }
} finally { Pop-Location }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$root\target" }
$exe = "$target\release\umbrify.exe"
$version = $env:UMBRIFY_BUILD_VERSION
if (-not $version) { $version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value }

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$setup, $zip = "$Out\umbrify-setup.exe", "$Out\umbrify-portable.zip"
Copy-Item $exe $setup -Force
$folder = "$Out\portable\umbrify"
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item $exe "$folder\umbrify.exe" -Force
# This file makes the program keep everything in its own folder.
Set-Content "$folder\portable" '' -NoNewline
Copy-Item "$root\LICENSE", "$root\NOTICE.md", "$root\THIRD_PARTY.md" $folder -Force
Compress-Archive $folder $zip -Force
Remove-Item "$Out\portable" -Recurse -Force
$sums = foreach ($f in $setup, $zip) { "$((Get-FileHash $f -Algorithm SHA256).Hash.ToLower())  $(Split-Path $f -Leaf)" }
Set-Content "$Out\SHA256SUMS.txt" $sums
"umbrify $version"
Get-ChildItem $Out -File | ForEach-Object { '{0,-24} {1,8:n1} MB' -f $_.Name, ($_.Length / 1MB) }
if (-not $Check) { return }

$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\umbrify'
if ((Test-Path $key) -or (Get-Process umbrify -ErrorAction SilentlyContinue | Where-Object Path -eq "$env:LOCALAPPDATA\Programs\umbrify\umbrify.exe")) {
    throw 'umbrify is installed on this PC. The check would replace it.'
}
$box = Join-Path ([IO.Path]::GetTempPath()) "umbrify-release-$PID"
New-Item -ItemType Directory -Force "$box\local", "$box\roaming" | Out-Null
# A desktop of its own that nobody sees: the program is complete there, and cannot take the focus.
Add-Type @"
using System; using System.ComponentModel; using System.Runtime.InteropServices;
public static class Unseen {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Startup { public int cb; public string a, desktop, title; public int x, y, w, h, cw, ch, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct Info { public IntPtr process, thread; public int pid, tid; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktopW(string name, IntPtr a, IntPtr b, int flags, uint access, IntPtr s);
  [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr d);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string app, System.Text.StringBuilder line, IntPtr a, IntPtr b, bool inherit, int flags, IntPtr env, string dir, ref Startup s, out Info i);
  static IntPtr desktop; static string name;
  public static void Open(string n) { name = n; desktop = CreateDesktopW(n, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero); if (desktop == IntPtr.Zero) throw new Win32Exception(); }
  public static void Close() { CloseDesktop(desktop); }
  public static int Start(string line) {
    var s = new Startup { desktop = "WinSta0\\" + name }; s.cb = Marshal.SizeOf(s); Info i;
    if (!CreateProcessW(null, new System.Text.StringBuilder(line), IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref s, out i)) throw new Win32Exception();
    CloseHandle(i.process); CloseHandle(i.thread); return i.pid;
  }
}
"@
function Start-Boxed([string]$File, [string]$With) {
    $id = [Unseen]::Start("`"$File`" $With")
    try { $p = Get-Process -Id $id -ErrorAction Stop; $null = $p.Handle; $p } catch { $null }
}
function Wait-End($p, [int]$Seconds) { $null -eq $p -or $p.WaitForExit($Seconds * 1000) }
# A renamed program keeps running under its new path.
function Get-Running { Get-Process -Name 'umbrify*' -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$box\*" } }
function Assert-That([string]$What, [bool]$Ok) { if (-not $Ok) { throw "failed: $What" }; "ok: $What" }
$kept = @{}
foreach ($n in 'LOCALAPPDATA', 'APPDATA', 'UMBRIFY_LAB', 'UMBRIFY_LAB_ASIDE', 'UMBRIFY_LAB_SESSION') { $kept[$n] = [Environment]::GetEnvironmentVariable($n) }
try {
    $env:LOCALAPPDATA, $env:APPDATA, $env:UMBRIFY_LAB = "$box\local", "$box\roaming", "$box\lab"
    Remove-Item Env:UMBRIFY_LAB_ASIDE, Env:UMBRIFY_LAB_SESSION -ErrorAction SilentlyContinue
    [Unseen]::Open("UmbrifyRelease$PID")
    $asking = Start-Boxed $setup
    Start-Sleep 6
    Assert-That 'the window of the installer waits for an answer' ($asking -and -not $asking.HasExited)
    Assert-That 'nothing is installed before that' (-not (Test-Path "$box\local\Programs") -and -not (Test-Path $key))
    $asking.Kill(); [void]$asking.WaitForExit(20000)
    Assert-That 'the installer ends by itself' (Wait-End (Start-Boxed $setup '--quiet') 60)
    Start-Sleep 8
    $installed = "$box\local\Programs\umbrify\umbrify.exe"
    $lnk = "$box\roaming\Microsoft\Windows\Start Menu\Programs\umbrify.lnk"
    Assert-That 'the program is in its place' (Test-Path $installed)
    $words = (Get-Content "$root\THIRD_PARTY.md" -Raw).Replace("`r", '')
    Assert-That 'the licenses lie beside it' ((Get-Content "$(Split-Path $installed)\THIRD_PARTY.md" -Raw) -ceq $words)
    Assert-That 'the start menu has it' (Test-Path $lnk)
    Assert-That 'Windows lists the version' ((Get-ItemProperty $key).DisplayVersion -eq $version)
    $first = @(Get-Running)
    Assert-That 'the installed program runs' ($first.Count -eq 1 -and $first[0].Path -eq $installed)
    Assert-That 'installing over the running program works' (Wait-End (Start-Boxed $setup '--quiet') 60)
    Start-Sleep 8
    $second = @(Get-Running)
    Assert-That 'the new copy runs instead of the old one' ($second.Count -eq 1 -and $second[0].Id -ne $first[0].Id -and $second[0].Path -eq $installed)
    Assert-That 'removing the running program works' (Wait-End (Start-Boxed $installed '--uninstall --quiet') 60)
    Start-Sleep 2
    Assert-That 'it does not run any more' (@(Get-Running).Count -eq 0)
    Assert-That 'the entry in Windows is gone' (-not (Test-Path $key))
    Assert-That 'the program folder is gone' (-not (Test-Path "$box\local\Programs\umbrify"))
    Assert-That 'the start menu is clean' (-not (Test-Path $lnk))
    Expand-Archive $zip "$box\portable"
    $p = Start-Boxed "$box\portable\umbrify\umbrify.exe"
    Start-Sleep 8
    Assert-That 'the portable copy runs' ($p -and -not $p.HasExited)
    Assert-That 'the portable copy leaves no entry in Windows' (-not (Test-Path $key))
} finally {
    Get-Running | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(20000) }
    foreach ($n in $kept.Keys) { [Environment]::SetEnvironmentVariable($n, $kept[$n]) }
    if (Test-Path "$box\local\Programs") { Remove-Item $key -Recurse -ErrorAction SilentlyContinue }
    # What the removal could not delete while it ran.
    Get-ChildItem ([IO.Path]::GetTempPath()) -Filter 'umbrify*.exe.*' -File | Remove-Item -Force -ErrorAction SilentlyContinue
    Remove-Item $box -Recurse -Force -ErrorAction SilentlyContinue
    [Unseen]::Close()
}
