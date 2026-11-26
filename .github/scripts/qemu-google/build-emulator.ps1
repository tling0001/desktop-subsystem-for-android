[CmdletBinding()]
param(
  [string]$Workspace = "$env:RUNNER_TEMP\dsa-google-emulator",
  [string]$Branch = 'emu-master-dev',
  [switch]$Sync
)
$ErrorActionPreference = 'Stop'
if (-not (Get-Command git -ErrorAction SilentlyContinue)) { throw 'git is required.' }
if (-not (Get-Command python -ErrorAction SilentlyContinue)) { throw 'Python is required.' }
if ([string]::IsNullOrWhiteSpace($Workspace)) { throw 'Workspace must be a non-empty path.' }
$repoTool = Join-Path $env:RUNNER_TEMP 'repo.cmd'
$repoPy = Join-Path $env:RUNNER_TEMP 'repo'
Invoke-WebRequest -Uri 'https://storage.googleapis.com/git-repo-downloads/repo' -OutFile $repoPy
@('@echo off', "python `"$repoPy`" %*") | Set-Content -Path $repoTool -Encoding ASCII
$env:PATH = "$env:RUNNER_TEMP;$env:PATH"
if (-not (Test-Path -LiteralPath $Workspace)) { New-Item -ItemType Directory -Force -Path $Workspace | Out-Null }
Push-Location $Workspace
try {
  if (-not (Test-Path -LiteralPath '.repo')) {
    & $repoTool init -u https://android.googlesource.com/platform/manifest -b $Branch --worktree
    if ($LASTEXITCODE -ne 0) { throw "repo init failed ($LASTEXITCODE)" }
  }
  if ($Sync) {
    & $repoTool sync --no-tags --optimized-fetch --prune -j 8
    if ($LASTEXITCODE -ne 0) { throw "repo sync failed ($LASTEXITCODE)" }
  }
  $qemu = Join-Path $Workspace 'external\qemu'
  $rebuild = Join-Path $qemu 'android\rebuild.cmd'
  if (-not (Test-Path -LiteralPath $rebuild)) {
    throw 'Google QEMU source is absent. Enable the workflow source-sync option and rerun.'
  }
  & (Join-Path $PSScriptRoot 'verify-emulator-source.ps1') -QemuSource $qemu
  Push-Location $qemu
  try {
    # Run the Windows batch entry point through cmd.exe so its exit code is reliable.
    & $env:ComSpec /d /c "`"$rebuild`""
    $buildExitCode = $LASTEXITCODE
    if ($null -eq $buildExitCode -or $buildExitCode -ne 0) {
      throw "Android Emulator build failed (exit code: $buildExitCode)"
    }
  } finally { Pop-Location }
  $objs = Join-Path $qemu 'objs'
  if (-not (Test-Path -LiteralPath $objs)) { throw 'Build completed but objs output directory is missing.' }
  $binaries = @(Get-ChildItem -LiteralPath $objs -Recurse -File -Include '*.exe','*.dll' -ErrorAction SilentlyContinue)
  if ($binaries.Count -eq 0) { throw "Build produced no Windows executables or DLLs under $objs" }
  Write-Host "Build output: $objs"
  Write-Host "Windows binaries found: $($binaries.Count)"
} finally { Pop-Location }
