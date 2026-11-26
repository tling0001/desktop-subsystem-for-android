# Port plan: Android Emulator QEMU (Windows/WHPX) into DSA

## Source baseline and build model

The primary upstream is Google's AOSP `platform/external/qemu` on `emu-master-dev`, not an arbitrary standalone QEMU clone. The Emulator source tree is assembled from the AOSP manifest and includes companion projects, notably `hardware/google/aemu`, `hardware/google/gfxstream`, `device/generic/goldfish`, and emulator dependency prebuilts. The QEMU repo's documentation describes Android's generated Bazel build and Windows x64 support.

A reproducible source workspace can be initialized with:

```powershell
GitHub Actions workflow `Build Google Android Emulator QEMU (Windows)` -Workspace C:\src\dsa-google-emulator
GitHub Actions workflow `Build Google Android Emulator QEMU (Windows)` -Workspace C:\src\dsa-google-emulator -Sync
```

The sync operation downloads a substantial source tree. It does not build it and it does not modify the DSA guest images.

## Integration gates

1. **Fork build gate:** build a minimal Windows x64 emulator-QEMU executable from the AOSP source baseline and capture the exact manifest revisions, build commands and produced binaries.
2. **Acceleration gate:** establish whether that baseline's WHPX acceleration path works for DSA's x86_64 host and image; if the target emulator branch lacks WHPX support, isolate and port WHPX acceleration from a compatible QEMU revision rather than changing guest images prematurely.
3. **Ranchu machine gate:** boot the DSA kernel/initrd and disk images on the Ranchu/Goldfish-compatible machine, initially serial-only. Audit boot args and device assumptions before changing the image.
4. **Graphics gate:** enable the emulator's gfxstream virtual device and host renderer. Verify guest EGL/GLES and surface lifecycle before attempting DSA's window manager integration.
5. **Host-output gate:** replace/redirect emulator's single-window display output with a DSA bridge. The renderer needs an output contract carrying task/surface identity, dimensions, damage, synchronization and lifetime.
6. **Multi-window gate:** preserve task IDs, task-to-window mapping, resize, focus, input, task termination and surface re-creation. The emulator's conventional single-display presentation is not considered sufficient.
7. **VM control gate:** replace emulator launcher assumptions with DSA lifecycle/control, filesystem, network, adb and input services; avoid importing its full Qt/Studio frontend.
8. **Regression gate:** boot, graphics, multiple tasks, resize, input, suspend/resume, renderer/device loss, reboot, shutdown, storage persistence and networking.

## Scope boundaries

- Do not delete or replace the HCS backend while the experimental backend is incomplete.
- Do not use speculative command-line switches in the production launcher. Validate them against the built fork.
- Keep the Android Emulator's QEMU fork and host glue as external source/dependency workspaces; do not vendor huge generated build trees into the DSA repository.
- Do not equate stock AVD images with DSA images. DSA's guest kernel, HALs, init scripts, task-aware compositor and storage layout are a separate compatibility target.
- Consider Cuttlefish/crosvm a possible future VMM alternative, but it is not the current implementation target; its virtio and host service architecture would require a different port.
