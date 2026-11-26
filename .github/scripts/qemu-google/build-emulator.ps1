[CmdletBinding()]
param(
  [string]$Workspace = "$env:RUNNER_TEMP\dsa-google-emulator",
  [string]$Branch = 'emu-master-dev',
  [switch]$Sync
)
$ErrorActionPreference = 'Stop'
if (-not (Get-Command git -ErrorAction SilentlyContinue)) { throw 'git is required.' }
if (-not (Get-Command python -ErrorAction SilentlyContinue)) { throw 'Python is required.' }
$repoTool = Join-Path $env:RUNNER_TEMP 'repo.cmd'
$repoPy = Join-Path $env:RUNNER_TEMP 'repo'
Invoke-WebRequest -Uri 'https://storage.googleapis.com/git-repo-downloads/repo' -OutFile $repoPy
@("@echo off", "python `"$repoPy`" %*") | Set-Content -Path $repoTool -Encoding ASCII
$env:PATH = "$env:RUNNER_TEMP;$env:PATH"
if (-not (Test-Path $Workspace)) { New-Item -ItemType Directory -Path $Workspace | Out-Null }
Push-Location $Workspace
try {
  if (-not (Test-Path '.repo')) {
    & $repoTool init -u https://android.googlesource.com/platform/manifest -b $Branch --worktree
    if ($LASTEXITCODE -ne 0) { throw "repo init failed ($LASTEXITCODE)" }
  }
  if ($Sync) {
    & $repoTool sync --no-tags --optimized-fetch --prune -j 8
    if ($LASTEXITCODE -ne 0) { throw "repo sync failed ($LASTEXITCODE)" }
  }
  $qemu = Join-Path $Workspace 'external\qemu'
  $rebuild = Join-Path $qemu 'android\rebuild.cmd'
  if (-not (Test-Path -LiteralPath $rebuild)) { throw 'external/qemu/android/rebuild.cmd was not found. Sync the source first.' }
  & (Join-Path $PSScriptRoot 'verify-emulator-source.ps1') -QemuSource $qemu
  # A PowerShell verifier reports failure by throwing; LASTEXITCODE is only meaningful
  # for native executables and may be null/stale after a reused workspace.
  Push-Location $qemu
  try {
    # The checked-in Windows entry point is rebuild.cmd (not an extensionless rebuild
    # script). Do not run a --help probe: the wrapper forwards arguments to the real
    # CMake driver and may treat --help as a configure/build invocation.
    & $rebuild
    if ($LASTEXITCODE -ne 0) { throw "Android Emulator build failed ($LASTEXITCODE)" }
  } finally { Pop-Location }
  $objs = Join-Path $qemu 'objs'
  if (-not (Test-Path $objs)) { throw 'Build completed but objs output directory is missing.' }
  Write-Host "Build output: $objs"
} finally { Pop-Location }
