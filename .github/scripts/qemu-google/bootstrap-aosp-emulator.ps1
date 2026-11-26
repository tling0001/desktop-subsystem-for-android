[CmdletBinding()]
param(
  [Parameter(Mandatory=$false)][string]$Workspace = "$env:USERPROFILE\src\dsa-google-emulator",
  [Parameter(Mandatory=$false)][string]$Branch = "emu-master-dev",
  [Parameter(Mandatory=$false)][switch]$Sync
)
$ErrorActionPreference = 'Stop'
if (-not (Get-Command repo -ErrorAction SilentlyContinue)) {
  throw "The Android repo launcher is required. Install Google's repo tool and ensure 'repo' is on PATH."
}
if (-not (Get-Command git -ErrorAction SilentlyContinue)) { throw 'git is required.' }
if (-not (Get-Command python -ErrorAction SilentlyContinue)) { throw 'Python is required for AOSP tooling.' }
if (-not (Test-Path $Workspace)) { New-Item -ItemType Directory -Path $Workspace | Out-Null }
Push-Location $Workspace
try {
  if (-not (Test-Path '.repo')) {
    repo init -u https://android.googlesource.com/platform/manifest -b $Branch --worktree
    if ($LASTEXITCODE -ne 0) { throw "repo init failed ($LASTEXITCODE)" }
  } else { Write-Host 'Existing repo workspace found; not reinitializing.' }
  if ($Sync) {
    repo sync --no-tags --optimized-fetch --prune -j 8
    if ($LASTEXITCODE -ne 0) { throw "repo sync failed ($LASTEXITCODE)" }
  }
  Write-Host "Workspace: $Workspace"
  Write-Host "Branch: $Branch"
  Write-Host 'This is a large AOSP source sync. No DSA patches are applied by this script.'
} finally { Pop-Location }
