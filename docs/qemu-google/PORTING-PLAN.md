# Port plan: Android Emulator QEMU (Windows/WHPX) into DSA

## Source baseline and build model

The primary upstream is Google's AOSP `platform/external/qemu` on `emu-master-dev`, not an arbitrary standalone QEMU clone. The Emulator source tree is assembled from the AOSP manifest and includes companion projects, notably `hardware/google/aemu`, `hardware/google/gfxstream`, `device/generic/goldfish`, and emulator dependency prebuilts. The QEMU repo's documentation describes Android's generated Bazel build and Windows x64 support.

A reproducible source workspace can be initialized with:

```powershell
GitHub Actions workflow `Build Google Android Emulator QEMU (Windows)` -Workspace C:\src\dsa-google-emulator
GitHub Actions workflow `Build Google Android Emulator QEMU (Windows)` -Workspace C:\src\dsa-google-emulator -Sync
```

The sync operation downloads a substantial source tree. It is performed by the GitHub Actions workflow, not a local developer bootstrap script. The workflow checks out DSA first, syncs the AOSP manifest on its Windows runner, validates the expected source files, invokes the checked-in `android/rebuild.cmd` entry point, and uploads build outputs plus the manifest used for the build. It does not modify DSA guest images.

## Integration gates

1. **Fork build gate:** build a minimal Windows x64 emulator-QEMU executable from the AOSP source baseline and capture the exact manifest revisions, build commands and produced binaries.
2. **Acceleration gate:** establish whether that baseline's WHPX acceleration path works for DSA's x86_64 host and image; if the target emulator branch lacks WHPX support, isolate and port WHPX acceleration from a compatible QEMU revision rather than changing guest images prematurely.
3. **Ranchu machine gate:** boot the DSA kernel/initrd and disk images on the Ranchu/Goldfish-compatible machine, initially serial-only. Audit boot args and device assumptions before changing the image.
4. **Graphics gate:** enable the emulator's gfxstream virtual device and host renderer. Verify guest EGL/GLES and surface lifecycle before attempting DSA's window manager integration.
5. **Host-output gate:** use the QEMU source's existing `QAndroidMultiDisplayAgent` implementation (`android-qemu2-glue/qemu-multi-display-agent-impl.cpp`) as the first integration seam. It already forwards create/destroy, pose, color-buffer association, enumeration and coordinate translation to the emulator's `MultiDisplay` manager. This is a control/topology API; it is not itself a Windows presentation bridge.
6. **Multi-window gate:** map DSA task IDs to stable emulator display IDs, and route each display's color buffer to DSA's existing per-display renderer callbacks (`dsa_gfx_set_display_callbacks2`). The DSA renderer already keys pending frames, imported targets and forgotten surfaces by `display_id`. The remaining hard boundary is the QEMU-to-renderer ABI: Google's QEMU loads `stream_renderer_*` functions, while DSA's current host DLL exposes the `dsa_gfx_*` interface and serves the guest render stream. Do not cast or alias these ABIs; add and test an explicit adapter or keep the renderer processes separate with a defined transport. Preserve resize, focus, input, task termination and surface re-creation. The emulator's conventional single-display presentation is not considered sufficient.
7. **VM control gate:** replace emulator launcher assumptions with DSA lifecycle/control, filesystem, network, adb and input services; avoid importing its full Qt/Studio frontend.
8. **Regression gate:** boot, graphics, multiple tasks, resize, input, suspend/resume, renderer/device loss, reboot, shutdown, storage persistence and networking.

## Source inspection notes (uploaded Google QEMU source)

The supplied QEMU archive contains:

- `android-qemu2-glue/emulation/virtio-gpu-gfxstream-renderer.cpp`, which dynamically loads the `stream_renderer_*` renderer ABI, including blob and fence entry points.
- `android-qemu2-glue/qemu-multi-display-agent-impl.cpp`, which exposes the emulator `MultiDisplay` operations through `QAndroidMultiDisplayAgent`: display creation/destruction, pose, color-buffer association, enumeration, and coordinate translation.
- `android-qemu2-glue/display.cpp`, which registers the conventional emulator UI display listener and framebuffer surface. Its standard UI path still assumes an emulator window; DSA must use headless/host-owned presentation rather than presenting through this window.
- `android/rebuild.cmd`, the Windows build entry point (it forwards to `android/build/python/cmake.py`). There is no extensionless `android/rebuild` file in this archive.

The multi-display agent gives DSA a real Android-emulator-side display topology API, but it does not automatically make Android application tasks into independent displays. DSA's guest hwcomposer/task integration must explicitly allocate one virtual display per task, keep a stable task-to-display mapping, and send each display's completed color buffer to the existing DSA per-display presenter. System UI and activities that belong to the shared primary display must remain on the primary display.

## Scope boundaries

- Do not delete or replace the HCS backend while the experimental backend is incomplete.
- Do not use speculative command-line switches in the production launcher. Validate them against the built fork.
- Keep the Android Emulator's QEMU fork and host glue as external source/dependency workspaces; do not vendor huge generated build trees into the DSA repository.
- Do not equate stock AVD images with DSA images. DSA's guest kernel, HALs, init scripts, task-aware compositor and storage layout are a separate compatibility target.
- Consider Cuttlefish/crosvm a possible future VMM alternative, but it is not the current implementation target; its virtio and host service architecture would require a different port.
