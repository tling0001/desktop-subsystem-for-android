# Windows QEMU graphics port: Android Emulator gfxstream, with virgl fallback

## Strategy change: use Google's Android Emulator QEMU fork as the preferred gfxstream path

Generic upstream QEMU / rutabaga is no longer the first target for DSA's Android-specific graphics.
The preferred port target is Google's Android Emulator QEMU fork (`platform/external/qemu`),
plus the associated emulator host glue and `hardware/google/gfxstream` renderer. That fork
provides the Android-specific Goldfish/Ranchu virtual-device family and graphics plumbing which
Android guest images expect. It is a more natural fit than trying to make generic
`virtio-gpu-rutabaga` emulate DSA's Android-specific task/display behavior.

Relevant upstream projects and documentation:

- https://android.googlesource.com/platform/external/qemu/
- https://android.googlesource.com/platform/hardware/google/gfxstream/
- https://android.googlesource.com/platform/hardware/google/aemu/
- https://github.com/google/gfxstream

This is a source-port target, not a claim that Google's emulator QEMU currently provides DSA's
multi-window protocol or that its Windows build has been validated in this repository.

## Existing renderer work in DSA

DSA has a Windows standalone gfxstream host renderer build in `dsa/graphics/host/`, including
D3D11 shared-texture callbacks and Windows Vulkan external-memory support. This is useful as a
potential output bridge, but it is not yet integrated into the Android Emulator QEMU device/glue
stack. The renderer's callback and resource ownership model must be reconciled with the emulator
fork's `RenderLib` / `Renderer` / `RenderChannel` / `EmuglPipe` model, rather than assuming that
loading the DLL alone is sufficient.

## Target architecture and staged port

1. **Fork/source baseline:** pin a reproducible Android Emulator QEMU fork revision and its required
   `android-emu`, `android-qemu2-glue`, `aemu`, gfxstream, ANGLE and Windows dependencies. Record
   the license obligations and build instructions for every component.
2. **WHPX boot baseline:** configure the emulator fork for Windows WHPX, without graphics first.
   Identify the fork's WHPX accelerator support and build the PC/q35 device configuration needed
   for DSA's existing x86_64 kernel and images. Avoid silently assuming emulator AVD images and DSA
   images have identical boot/device requirements.
3. **Goldfish graphics path:** port/enable the Android emulator graphics device(s), pipe transport,
   renderer startup and guest renderControl/gfxstream compatibility. Preserve the Android guest's
   graphics HAL expectations. The emulator's `-gpu` modes are emulator wrapper options; don't
   incorrectly emit them as ordinary upstream QEMU arguments without the matching fork/wrapper.
4. **Windows host presentation:** map renderer output into DSA's HWND-backed windows. Establish
   lifetime, threading, shared-resource handles, synchronization, resize and device-lost behavior.
   Use D3D11 shared resources where the renderer API permits it; don't assume POSIX FD semantics
   translate directly to Win32 handles.
5. **DSA multi-window:** adapt DSA's task/display IDs and task surfaces. The Android Emulator's
   conventional renderer/window path is normally a single emulator display, so this integration
   must retain DSA's per-task windows and must not regress to a single Android desktop framebuffer.
   Investigate whether the guest hwcomposer/task-surface implementation can be retained or whether
   a DSA-specific host interface must be added to Goldfish device/glue code.
6. **DSA control and lifecycle:** port the minimal host-side device agents needed for VM start/stop,
   display/task enumeration, input, app lifecycle, network and diagnostics. Do not bring in the full
   Android Studio/Qt frontend or unrelated emulator services unless required.
7. **Testing:** gate the graphics backend until WHPX boot, guest GLES, guest Vulkan (if supported),
   resize, multiple Android tasks, app/window lifecycle, renderer restart, device-loss and input tests
   pass on Windows.

## Alternative: generic QEMU rutabaga / virtio-gpu gfxstream

Keep this as a secondary research path. Linux QEMU documentation describes gfxstream/rutabaga and
experimental Android capsets, but the Windows device/transport/blob-resource implementation and
multi-window protocol are not available in this DSA experiment. It is not a drop-in replacement for
Goldfish graphics plumbing.

## Interim fallback: WINQ-EMU virgl

`QemuGraphicsBackend::Virgl` still emits `-device virtio-gpu-gl` as an experimental smoke-test
configuration for WINQ-EMU builds with the virglrenderer port. This path is not task/window-aware
and should not be treated as parity with DSA's native windowing architecture.

## Guarded planner options

The QEMU planner contains an `AndroidEmulatorGfxstream` graphics option for explicitly identifying
the intended target. It currently returns a clear unsupported error instead of emitting speculative
QEMU command-line flags. The backend is not launchable until the fork/device/glue integration above
is implemented.

## AOSP source workspace groundwork

A helper script is now available at `GitHub Actions workflow `Build Google Android Emulator QEMU (Windows)`` to initialize (and optionally sync) a full AOSP emulator source workspace using Google's `emu-master-dev` manifest. The accompanying `docs/qemu-google/PORTING-PLAN.md` records build, WHPX, Ranchu, gfxstream, DSA surface bridge, and multi-window gates. This deliberately stops short of adding unverified device flags to the launcher.
