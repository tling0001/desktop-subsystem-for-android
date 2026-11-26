# Google Android Emulator QEMU: DSA multi-window integration

## What the supplied QEMU source contains

The supplied source archive is the Android Emulator QEMU tree (`QEMU_VERSION` 2.12.0) with Android-specific glue. This is an older emulator-QEMU baseline, so the build workflow validates its actual source layout rather than assuming that a newer upstream QEMU interface is present. It includes:

- `hw/arm/ranchu.c`: the Android ARM Ranchu machine.
- `android-qemu2-glue/emulation/virtio-gpu-gfxstream-renderer.cpp`: a dynamic adapter that loads `libgfxstream_backend` and forwards the standard `stream_renderer_*` ABI.
- `android-qemu2-glue/display.cpp` and `qemu-display-agent-impl.cpp`: Android Emulator display/framebuffer callbacks.
- `android/docs/WINDOWS-DEV.md` and `android/rebuild`: Google's Windows build path.

This is a useful Android-specific QEMU base, but the emulator display glue is not itself DSA's multi-window implementation. Its QFrameBuffer / QemuConsole display path represents emulator display scanout. Simply adding more QEMU consoles or enabling `virtio-gpu` would not create one native Windows window per Android task.

## DSA already has the task-display graphics model

DSA's graphics patch series contains the important guest/renderer behavior:

- `dsa/graphics/patches/0005-give-each-task-window-a-display-and-share-color-buffers.patch` assigns a display to each task window and shares its color buffers.
- The host renderer exposes `dsa_gfx_set_display_callbacks2`, with a stable `display_id` on every target/frame callback.
- The Windows compositor can create and present a separate D3D11 shared texture for each display ID.
- The guest hwcomposer sets the display pose and publishes the task's completed color buffer.

That DSA display-ID pipeline, rather than the emulator's single QFrameBuffer, must remain the source of truth for independent app windows.

## ABI boundary that must not be papered over

Google's `virtio-gpu-gfxstream-renderer.cpp` expects the upstream `stream_renderer_*` ABI exported by `libgfxstream_backend`. DSA's current Windows renderer DLL is an embedder/backend with DSA-specific entry points (`dsa_gfx_*`) and a task-display presentation ABI. They are not interchangeable or drop-in DLL replacements. Renaming the DSA DLL to `libgfxstream_backend.dll` would be incorrect and unsafe.

The integration must choose and implement one explicit boundary:

1. **Preferred:** run the DSA-patched gfxstream host renderer as DSA's graphics service, and use a QEMU-compatible guest/host transport for the existing DSA graphics stream and process pipe. QEMU owns the VM and Android devices; DSA owns task-aware rendering and Windows presentation.
2. **Alternative:** write a tested adapter from the QEMU `stream_renderer_*` ABI to DSA's renderer. This is a substantial ABI/lifecycle/resource/fence translation layer and cannot be treated as a filename or symbol shim.

The current DSA graphics guest transport includes Hyper-V-specific transport work (patch `0001`). A QEMU backend therefore still needs a QEMU-compatible transport (for example, a deliberately designed virtio-serial or vsock service) and matching guest changes. TCP forwarding alone is not a substitute for the current authenticated, framed graphics/process protocol.

## Multi-window acceptance requirements

A working port must demonstrate all of the following before it is called complete:

1. Each task receives a stable, unique display ID, including after task recreation.
2. The renderer presents each display ID independently to a D3D11 shared texture.
3. Window resize changes the display pose without destroying the task's reusable color buffers.
4. Frame-ready callbacks are fence-correct and never expose a texture while it is being overwritten.
5. Input from each native window is routed to the matching Android task/display.
6. Task close destroys its display and color buffers without affecting other tasks.
7. System UI, dialogs and activities that intentionally share the primary display remain supported.
8. VM restart and GPU device loss recreate resources without merging windows or leaking old display IDs.

## Build workflow

`.github/workflows/build-google-emulator.yml` now verifies the Android QEMU source layout, builds the emulator through Google's `android\\rebuild` entry point, and separately builds DSA's Windows x64 gfxstream host renderer. The two artifacts are deliberately separate until the ABI/transport integration is implemented and tested.

The workflow is a build baseline, not proof of a bootable DSA VM. In particular, a successful QEMU build does not validate DSA's guest image, QEMU transport, task-window protocol or WHPX runtime integration.


## DSA QEMU launch groundwork (v11)

The Windows QEMU launch planner now has an explicit `GoogleAndroidEmulator` flavor. It
selects `-machine type=ranchu,accel=whpx`, adds Google's `virtio-gpu-pci` device (the
renderer is selected by the emulator fork's gfxstream configuration), and adds
`virtio-vsock-pci,guest-cid=77`. The CID matches the Android Emulator convention in this supplied QEMU tree; the
host remains CID 2 as expected by Linux `VMADDR_CID_HOST`. These are necessary device-level prerequisites for the DSA guest graphics and
process/window streams, which use AF_VSOCK ports 5566 and 5567.

This does **not** yet start the Google emulator QEMU binary from DSA's VM manager. The
existing launcher is still a plan builder and is not connected to `AndroidVmLauncher`.
Also, Google's emulator virtio-vsock implementation routes connections through its
emulator-side pipe/transport glue; it is not automatically a generic Windows host AF_VSOCK
listener for DSA's renderer. The next integration must register a host transport/service
for DSA's ports (or implement a QEMU-side transport adapter) and test reconnect, framing,
authentication, and backpressure. Do not treat the presence of the virtio-vsock PCI device
as proof that ports 5566/5567 are connected.

The source verifier now checks the Android virtio-vsock implementation and the launch
configuration present in the supplied Google QEMU tree. The build script also checks for
actual `.exe`/`.dll` output and invokes `rebuild.cmd` through `cmd.exe` to capture its exit
code reliably.
