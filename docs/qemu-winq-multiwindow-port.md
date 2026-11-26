# WINQ-EMU/QEMU multi-window port status

## Goal

The QEMU backend must retain DSA's existing task-to-window architecture. It must not expose
one full Android desktop window as a substitute. The target is one native Windows window per
Android task, with the existing app-window host, window manager, input, accessibility,
caption, taskbar, IME, clipboard, drag/drop, overlay and resize behavior preserved.

## Existing multi-window pipeline (HCS/emulator graphics path)

1. The Android agent tracks Android tasks and reports their bounds and lifecycle.
2. The DSA hwcomposer (`dsa/guest/hwcomposer`) partitions SurfaceFlinger layers by task.
3. The guest emulator/gfxstream renderControl interface composes each task into its own
   ColorBuffer/display and announces task-to-display mappings to the host renderer.
4. The host renderer transfers task frames to the window manager.
5. `dsa-wm.exe` creates/maintains per-task window processes and their Windows-native windows.
   Each window uses the existing DirectComposition surface and input/accessibility plumbing.

## QEMU port blockers

The existing guest hwcomposer is not a generic QEMU virtio-gpu hwcomposer. It relies on the
Android emulator renderer's renderControl API, including display creation, composition,
ColorBuffer sharing, and `rcSetDisplayColorBuffer`. The experimental QEMU command builder
currently does not instantiate or implement that renderer/device API. As a result, a booted
Android VM would not yet produce DSA's task-separated frame stream.

The QEMU backend also needs a replacement for the HCS-specific VM lifecycle and transport,
shared graphics regions, guest control channel, networking, dynamic memory and device setup.

## Port plan

1. **QEMU boot smoke test**: validate WINQ-EMU + WHPX booting the same Android kernel,
   initrd, disk images and bootconfig. Confirm guest serial output and persistence.
2. **Guest control transport**: implement an authenticated, versioned QEMU-compatible transport
   (initially TCP over QEMU user networking, bound/forwarded only to loopback on the host).
   Port control-channel connection, task updates and host API before graphics.
3. **Renderer device/API**: port or integrate the Android emulator/gfxstream QEMU device and
   renderControl host implementation to Windows. The required API includes task displays,
   ColorBuffer create/open/close, composition and frame posting, resize and synchronization.
4. **Task frame routing**: feed the renderer's per-task frames to the existing DSA window
   manager and per-task app-window processes; preserve task IDs, lifecycle and overlay semantics.
5. **Input and sizing**: wire per-window input, guest resize requests and task bounds to Android
   task management. Validate resize gating and frame-size/scale behavior.
6. **Feature parity**: verify captions, Alt+Tab/taskbar, snapping, touch/pen, keyboard/IME,
   accessibility, clipboard, file drag/drop, notifications, overlays, media controls and recovery.
7. **Replace HCS gradually**: implement lifecycle, storage, networking, memory, diagnostics,
   shutdown/recovery and installer/settings integration. Keep HCS as a fallback until parity.

## Current source change

The experimental QEMU command builder's user networking was corrected to produce only one
`dsa-net` device and to merge loopback host-forward rules into that device. Forwarding now
requires user networking explicitly. This avoids duplicate network-device IDs and makes the
configuration deterministic. It does not, by itself, implement the guest transport.

## Test acceptance criteria for multi-window

- Launch two and then several apps: each Android task has a separate Windows window.
- Background/foreground, task switch and task removal do not misroute frames.
- Resize, maximize, snap and DPI changes produce correctly sized task frames.
- No app frame includes wallpaper, another app, or unrelated display-wide layers.
- App overlays are handled without covering the entire Windows desktop unexpectedly.
- GPU reset, renderer restart and guest-agent restart recover task windows and frames.
- Per-window input, IME, accessibility, clipboard, drag/drop and taskbar behavior remain intact.
