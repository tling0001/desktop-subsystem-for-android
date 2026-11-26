# Experimental QEMU + WHPX backend

This snapshot expands the isolated Rust QEMU command-plan builder and compares upstream QEMU with the cmspam WINQ-EMU QEMU fork. It remains an experiment, not a selectable or production runtime: the service/session launcher and installer still use HCS.

## Recommended QEMU flavor

Keep upstream QEMU as the baseline and make the WINQ-EMU fork an optional experimental binary. WINQ-EMU is based on QEMU 11.0.0 and adds Windows WHPX host CPU passthrough and other WHPX improvements. Its Venus/virtio GPU changes are Linux Mesa-oriented and must not be presumed compatible with DSA's Android custom hwcomposer/graphics path. The first DSA integration should use conventional virtio devices and headless/display output, not require Venus.

Repository: https://github.com/cmspam/winq-emu-qemu
WINQ project: https://github.com/cmspam/winq-emu

## Requirements

- Windows x64; ARM64 host support is not implemented in this backend.
- Windows Hypervisor Platform enabled (WHPX); this is distinct from Virtual Machine Platform.
- Hardware virtualization enabled in firmware and a compatible Windows hypervisor configuration.
- A QEMU Windows executable built with WHPX. Upstream builds and the WINQ-EMU fork are separate choices.
- DSA Android kernel/initrd/disk images, whose boot and virtual-device compatibility must be verified.

WHPX is an API for software such as QEMU to use the Windows hypervisor. It is not itself a hypervisor and does not guarantee that enabling only this optional feature will be sufficient on every system.

## Code in this snapshot

`dsa-host-windows::qemu` provides:

- `QemuFlavor::Upstream` and `QemuFlavor::WinqEmu` choices (the fork's `-cpu host` behavior is fork-specific; upstream uses `max` in this plan).
- `QemuConfig` convenience constructors, QEMU executable path, serial log, display choice, networking, and memory override.
- `QemuPlan` command rendering and a process spawn helper.
- QEMU-oriented console parameters rather than HCS/Hyper-V UART parameters.
- Explicit disk formats, virtio-blk attachment, basic user-mode networking, and basic virtio input devices.

## Critical caveats

- This launch-plan code is not wired into the service, `AndroidVmLauncher`, settings UI, installer, or CLI backend selection.
- The current Android image may not boot with the devices/boot parameters in this plan; its partition, boot, binder, graphics and storage requirements need validation.
- The authenticated DSA control and log channel currently relies on Hyper-V sockets. QEMU needs a transport adapter (for example virtio-vsock if the Windows QEMU build and guest support it, or a user-mode socket/pipe bridge) and corresponding guest-side work. Do not bypass the protocol's authentication/schema checks.
- HCN networking must be replaced/adapted. QEMU user networking here is only a basic temporary network path.
- Shared-memory picture/graphics regions, HCS GPU assignment, direct-mapped disks, memory resize/discard and HCS lifecycle callbacks are not reproduced.
- DSA's custom compositor/window-manager task integration therefore remains unavailable under this backend.
- QEMU process startup is not proof of Android boot. Diagnostics, readiness probes, cleanup, graceful shutdown and recovery are still needed.
- QEMU's display/input options here are smoke-test-oriented and not native per-Android-task Windows windows.

## Suggested staged integration

1. Test QEMU/WHPX boot with the DSA guest images and basic virtio devices on a Windows machine.
2. Verify disk image format support and partition visibility; avoid conversion or writes to original disks during initial testing.
3. Implement a guest control/log transport and protocol handshake, including guest agent changes.
4. Implement network/DNS integration and host access.
5. Add an explicit backend setting, capability checks and QEMU provisioning without altering the supported HCS path.
6. Rebuild/adapt graphics remoting and task/window integration. Investigate WINQ's Vulkan/Venus patches only after Android/Mesa/hwcomposer compatibility is demonstrated.
7. Add tests, Windows integration tests, installer packaging and recovery/cleanup behavior before calling this supported.

## Safety of the experiment

The launch plan does not modify VM images, enable Windows features, download binaries, or change the production HCS backend. QEMU executables must be obtained from a trusted source and validated by the user.

## Continued WINQ-EMU port work (prototype additions)

The launch-plan builder now prefers the WINQ-EMU CPU mode when constructed with `QemuConfig::winq_emu`, supports optional QMP on loopback, and can add optional loopback-only TCP host-forwarding entries. Host forwarding is a possible replacement for Hyper-V socket transports during porting, but **is not yet a usable DSA control channel**: Android guest services have not been moved to those TCP ports, the authentication handshake is not connected, and the host services do not yet consume them. QMP must likewise remain loopback-only and should not be enabled on an untrusted network.

This is still not an integrated launcher. The next source-level port must replace the HCS assumptions in `AndroidVmLauncher`, service startup, VM listener, renderer and compositor. A parallel launcher implementation alone does not deliver DSA functionality.

## gfxstream on Windows QEMU: feasibility

Porting gfxstream to a native Windows QEMU build is technically possible in principle, but is a major graphics-stack port rather than a switch or a build flag. The Linux QEMU/gfxstream path relies on host-side components and integration conventions that are not inherently portable to Windows (Linux file descriptors, Unix-domain socket/shared-memory conventions, synchronization primitives, Vulkan/GL loader integration, guest-side Android emulator graphics drivers, and device plumbing). Windows implementations or abstractions would need to be supplied for each dependency.

For DSA, the key question is not only whether gfxstream can render Android's Vulkan/OpenGL workloads on Windows, but whether its guest graphics transport can be adapted to DSA's custom task-splitting hwcomposer and per-window graphics stream. A conventional emulator-style single display surface would not automatically produce DSA's independent task windows.

Suggested investigation/port order:
1. Build WINQ-EMU for Windows with WHPX and verify a minimal guest boot without gfxstream.
2. Confirm the guest Android image can load the intended gfxstream guest HAL/renderer. DSA's current guest image may not include these components.
3. Port/replace gfxstream host dependencies and QEMU device integration for Windows (Windows shared memory, synchronization, sockets/transport, Vulkan surface handling and lifetime management).
4. Prove rendering in one guest surface before attempting task-specific surfaces.
5. Adapt gfxstream or its QEMU device interface to DSA's task/layer model and compositor protocol. This likely requires coordinated changes to the guest hwcomposer, host renderer and QEMU device.
6. Only then benchmark against DSA's existing host-rendered graphics path and WINQ-EMU's Venus changes. Venus and gfxstream are different paths and should not be treated as interchangeable.

The practical recommendation is to prioritize a working TCP-based authenticated control transport and bootable VM first. Keep gfxstream as a separate research branch so its complexity does not block the QEMU/WHPX runtime port.
