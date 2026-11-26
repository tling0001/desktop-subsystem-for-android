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
  if (-not (Test-Path (Join-Path $qemu 'android\rebuild'))) { throw 'external/qemu/android/rebuild was not found. Sync the source first.' }
  & (Join-Path $PSScriptRoot 'verify-emulator-source.ps1') -QemuSource $qemu
  if ($LASTEXITCODE -ne 0) { throw 'Android Emulator QEMU source verification failed.' }
  Push-Location $qemu
  try {
    & .\android\rebuild --help
    if ($LASTEXITCODE -ne 0) { throw 'Emulator rebuild help probe failed; build environment may be incomplete.' }
    & .\android\rebuild
    if ($LASTEXITCODE -ne 0) { throw "Android Emulator build failed ($LASTEXITCODE)" }
  } finally { Pop-Location }
  $objs = Join-Path $qemu 'objs'
  if (-not (Test-Path $objs)) { throw 'Build completed but objs output directory is missing.' }
  Write-Host "Build output: $objs"
} finally { Pop-Location }
