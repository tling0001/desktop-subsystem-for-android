[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$QemuSource)
$ErrorActionPreference = 'Stop'
$required = @(
  'android-qemu2-glue/emulation/virtio-gpu-gfxstream-renderer.cpp',
  'android-qemu2-glue/display.cpp',
  'android-qemu2-glue/qemu-display-agent-impl.cpp',
  'android-qemu2-glue/qemu-multi-display-agent-impl.cpp',
  'hw/arm/ranchu.c',
  'hw/display/virtio-gpu.c',
  'hw/virtio/virtio-vsock.c',
  'android-qemu2-glue/emulation/virtio_vsock_device.cpp',
  'android/docs/WINDOWS-DEV.md',
  'android/rebuild.cmd'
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
$vsockGlue = Get-Content (Join-Path $QemuSource 'android-qemu2-glue/emulation/virtio_vsock_device.cpp') -Raw
foreach ($symbol in @('virtio_vsock_ctor','virtio_vsock_host_to_guest_open','virtio_vsock_host_to_guest_send')) {
  if (-not $vsockGlue.Contains($symbol)) { throw "Android virtio-vsock host glue is missing $symbol" }
}
$main = Get-Content (Join-Path $QemuSource 'android-qemu2-glue/main.cpp') -Raw
if (-not $main.Contains('virtio-vsock-pci,guest-cid=77')) { throw 'Expected Android Emulator virtio-vsock device configuration was not found.' }
Write-Host 'Google Android Emulator QEMU source checks passed.'
$multiDisplay = Get-Content (Join-Path $QemuSource 'android-qemu2-glue/qemu-multi-display-agent-impl.cpp') -Raw
foreach ($symbol in @('setMultiDisplay','createDisplay','destroyDisplay','setDisplayPose','getDisplayColorBuffer','setDisplayColorBuffer')) {
  if (-not $multiDisplay.Contains($symbol)) { throw "Android multi-display agent is missing $symbol" }
}
Write-Host 'Detected: Ranchu board, gfxstream renderer ABI, Android display glue, multi-display agent, Android virtio-vsock host glue and Windows rebuild.cmd.'
