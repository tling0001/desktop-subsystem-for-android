[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$QemuSource)
$ErrorActionPreference = 'Stop'
$required = @(
  'android-qemu2-glue/emulation/virtio-gpu-gfxstream-renderer.cpp',
  'android-qemu2-glue/display.cpp',
  'android-qemu2-glue/qemu-display-agent-impl.cpp',
  'hw/arm/ranchu.c',
  'hw/display/virtio-gpu.c',
  'android/docs/WINDOWS-DEV.md',
  'android/rebuild'
)
foreach ($relative in $required) {
  $path = Join-Path $QemuSource $relative
  if (-not (Test-Path $path)) { throw "Google Android Emulator QEMU source is incomplete: missing $relative" }
}
$renderer = Get-Content (Join-Path $QemuSource 'android-qemu2-glue/emulation/virtio-gpu-gfxstream-renderer.cpp') -Raw
foreach ($symbol in @('stream_renderer_init','stream_renderer_create_blob','stream_renderer_export_blob','stream_renderer_create_fence')) {
  if (-not $renderer.Contains($symbol)) { throw "Expected gfxstream renderer ABI symbol is missing: $symbol" }
}
$ranchu = Get-Content (Join-Path $QemuSource 'hw/arm/ranchu.c') -Raw
if (-not $ranchu.Contains('DEFINE_MACHINE("ranchu"')) { throw 'Ranchu machine registration was not found.' }
Write-Host 'Google Android Emulator QEMU source checks passed.'
Write-Host 'Detected: Ranchu board, virtio-gpu gfxstream loader, Android display glue and Windows build entry point.'
