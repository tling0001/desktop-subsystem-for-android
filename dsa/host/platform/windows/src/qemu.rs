//! Experimental QEMU/WHPX backend command construction and graphics-device selection.
//!
//! This module intentionally stays independent of the HCS launcher. It provides a
//! repeatable, testable command-line plan and a small runtime helper for QEMU. It does
//! not yet provide DSA's HVS control transport, HCN networking, shared graphics regions,
//! dynamic memory management or per-task compositor integration.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::vm::{AndroidVmConfig, GuestArch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QemuGraphicsBackend {
    /// No virtual GPU device. Useful for boot and serial smoke tests.
    None,
    /// Windows-port virglrenderer OpenGL path in WINQ-EMU. Not task/window aware.
    Virgl,
    /// Generic QEMU/rutabaga gfxstream device integration (not yet ported to Windows).
    Gfxstream,
    /// Google Android Emulator QEMU Goldfish/Ranchu gfxstream stack. Requires its fork-specific
    /// machine/device wiring and emulator host glue; the generic launch planner cannot enable it.
    AndroidEmulatorGfxstream,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QemuFlavor {
    /// Stock QEMU. Use a named CPU model because stock WHPX builds may not support `host`.
    Upstream,
    /// cmspam/winq-emu-qemu fork. Its WHPX host CPU passthrough is fork-specific.
    WinqEmu,
    /// Google's Android Emulator QEMU fork with Ranchu and its Android virtio-vsock device.
    GoogleAndroidEmulator,
}

#[derive(Debug, Clone)]
pub struct QemuConfig {
    /// Path to qemu-system-x86_64.exe. ARM64 host support is not implemented.
    pub executable: PathBuf,
    /// Optional serial output path. When omitted, serial output is disabled.
    pub serial_log: Option<PathBuf>,
    /// Use QEMU's user-mode network stack (no HCN dependency).
    pub user_network: bool,
    /// Select upstream or the WINQ-EMU QEMU fork.
    pub flavor: QemuFlavor,
    /// Host-side TCP port forwarding for future DSA control/graphics transports.
    /// The guest ports must be configured to listen; this alone does not port HVS.
    pub host_forward_ports: Vec<u16>,
    /// Optional QMP TCP port for lifecycle control/diagnostics.
    pub qmp_port: Option<u16>,
    /// RAM size in MiB; if absent use Android VM configuration.
    pub memory_mb: Option<u32>,
    /// Optional display backend. `none` is the headless smoke-test default.
    pub display: String,
    /// Guest GPU device backend. Virgl is the initial Windows graphics fallback.
    pub graphics: QemuGraphicsBackend,
}

impl QemuConfig {
    pub fn upstream(executable: impl Into<PathBuf>) -> Self {
        Self { executable: executable.into(), serial_log: None, user_network: true,
            flavor: QemuFlavor::Upstream, host_forward_ports: Vec::new(), qmp_port: None, memory_mb: None, display: "none".into(), graphics: QemuGraphicsBackend::None }
    }
    pub fn winq_emu(executable: impl Into<PathBuf>) -> Self {
        Self { flavor: QemuFlavor::WinqEmu, ..Self::upstream(executable) }
    }
    pub fn google_android_emulator(executable: impl Into<PathBuf>) -> Self {
        Self { flavor: QemuFlavor::GoogleAndroidEmulator, ..Self::upstream(executable) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QemuPlan {
    pub executable: PathBuf,
    pub args: Vec<String>,
}

impl QemuPlan {
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.executable);
        command.args(&self.args);
        command
    }

    /// Render a diagnostic command line. Paths containing whitespace are quoted.
    pub fn render(&self) -> String {
        let mut parts = vec![quote(&self.executable.to_string_lossy())];
        parts.extend(self.args.iter().map(|a| quote(a)));
        parts.join(" ")
    }

    /// Launch QEMU detached from the caller's console, with no shell involved.
    /// This is only a process-launch helper; it does not indicate that Android booted.
    pub fn spawn(&self) -> std::io::Result<std::process::Child> {
        let mut command = self.command();
        command.stdin(Stdio::null());
        if self.args.iter().any(|a| a.starts_with("-serial") || a == "stdio") {
            // Preserve stdout/stderr when a serial console is explicitly requested.
        } else {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
        command.spawn()
    }
}

/// Produce a basic QEMU/WHPX launch plan from DSA's VM configuration.
/// The guest image/boot flow must be validated separately: this is not yet a full DSA runtime.
pub fn plan(config: &AndroidVmConfig, qemu: &QemuConfig) -> Result<QemuPlan, String> {
    if GuestArch::HOST == GuestArch::Arm64 {
        return Err("experimental QEMU backend currently supports x86_64 hosts only".into());
    }
    let initrd = config.initrd.as_ref().ok_or("Android boot requires an initrd for the experimental QEMU backend")?;
    let memory = qemu.memory_mb.unwrap_or(config.memory_mb);
    if memory < 512 || config.processors == 0 {
        return Err("invalid VM memory or processor count".into());
    }
    if qemu.display.trim().is_empty() {
        return Err("QEMU display backend cannot be empty".into());
    }

    if matches!(qemu.graphics, QemuGraphicsBackend::Gfxstream | QemuGraphicsBackend::AndroidEmulatorGfxstream) {
        let message = match qemu.graphics {
            QemuGraphicsBackend::AndroidEmulatorGfxstream => "Google Android Emulator gfxstream requires its fork-specific Goldfish/Ranchu QEMU devices and emulator glue; this generic QEMU launcher does not implement those interfaces yet",
            _ => "gfxstream is not yet wired into the Windows QEMU/WINQ-EMU virtio-gpu device; use Virgl for the current graphics smoke test",
        };
        return Err(message.into());
    }

    let (machine, cpu) = match qemu.flavor {
        QemuFlavor::GoogleAndroidEmulator => ("type=ranchu,accel=whpx", "max"),
        QemuFlavor::WinqEmu => ("q35,accel=whpx", "host"),
        QemuFlavor::Upstream => ("q35,accel=whpx", "max"),
    };
    let mut args = vec![
        "-machine".into(), machine.into(),
        "-cpu".into(), cpu.into(),
        "-smp".into(), config.processors.to_string(),
        "-m".into(), memory.to_string(),
        "-kernel".into(), config.kernel.to_string_lossy().into_owned(),
        "-initrd".into(), initrd.to_string_lossy().into_owned(),
        "-append".into(), qemu_kernel_cmdline(config),
        "-display".into(), qemu.display.clone(),
        "-monitor".into(), "none".into(),
        "-no-reboot".into(),
    ];

    if let Some(log) = &qemu.serial_log {
        args.extend(["-serial".into(), format!("file:{}", log.display())]);
    } else {
        args.extend(["-serial".into(), "none".into()]);
    }

    // Attach images using explicit formats and drive IDs. Android's boot layout is not
    // assumed to be fully compatible; verify the guest's partition/boot requirements.
    add_drive(&mut args, "dsa-data", &config.data_disk, "vhdx", false);
    if let Some(path) = &config.system_image { add_drive(&mut args, "dsa-system", path, "vhdx", true); }
    if let Some(path) = &config.pstore_disk { add_drive(&mut args, "dsa-pstore", path, "vhdx", false); }
    if let Some(path) = &config.addon_disk { add_drive(&mut args, "dsa-addons", path, "vhd", true); }

    args.extend(["-device".into(), "virtio-blk-pci,drive=dsa-data".into()]);
    if config.system_image.is_some() { args.extend(["-device".into(), "virtio-blk-pci,drive=dsa-system".into()]); }
    if config.pstore_disk.is_some() { args.extend(["-device".into(), "virtio-blk-pci,drive=dsa-pstore".into()]); }
    if config.addon_disk.is_some() { args.extend(["-device".into(), "virtio-blk-pci,drive=dsa-addons".into()]); }

    // Google's emulator QEMU includes its own virtio-vsock implementation and host glue.
    // DSA guest services use AF_VSOCK to reach the host. This device is required for the
    // graphics stream (5566), process/window stream (5567), and other guest services.
    if qemu.flavor == QemuFlavor::GoogleAndroidEmulator {
        // The supplied Android Emulator fork wires its gfxstream renderer through its
        // virtio-gpu implementation; this is not the generic upstream virgl device.
        args.extend(["-device".into(), "virtio-gpu-pci".into()]);
        // DSA guest services use AF_VSOCK for graphics/process streams and other host APIs.
        args.extend(["-device".into(), "virtio-vsock-pci,guest-cid=77".into()]);
    }

    // Graphics device selection. WINQ-EMU currently supplies a Windows virglrenderer
    // port; it is a whole-guest display fallback, not DSA's per-task surface pipeline.
    if qemu.graphics == QemuGraphicsBackend::Virgl {
        args.extend(["-device".into(), "virtio-gpu-gl".into()]);
    }

    // A single network device: forwarding is merged into the user-mode network options.
    // This is groundwork only; the guest services still need a QEMU-compatible transport.
    if qemu.user_network {
        let forwards = qemu.host_forward_ports.iter()
            .map(|p| format!("hostfwd=tcp:127.0.0.1:{p}-:{p}"))
            .collect::<Vec<_>>();
        let mut netdev = "user,id=dsa-net".to_owned();
        for forward in forwards { netdev.push(','); netdev.push_str(&forward); }
        args.extend(["-netdev".into(), netdev,
                    "-device".into(), "virtio-net-pci,netdev=dsa-net".into()]);
    } else if !qemu.host_forward_ports.is_empty() {
        return Err("TCP port forwarding requires QEMU user networking to be enabled".into());
    }
    // Basic virtual keyboard/mouse support. DSA's input/window integration is not wired yet.
    args.extend(["-device".into(), "virtio-keyboard-pci".into(), "-device".into(), "virtio-mouse-pci".into()]);
    // QMP is an optional control channel. Bind only to loopback and document that this
    // experimental TCP transport must not be exposed to untrusted networks.
    if let Some(port) = qemu.qmp_port {
        args.extend(["-qmp".into(), format!("tcp:127.0.0.1:{port},server=on,wait=off")]);
    }
    Ok(QemuPlan { executable: qemu.executable.clone(), args })
}

fn qemu_kernel_cmdline(config: &AndroidVmConfig) -> String {
    // Hyper-V-specific console and memory/device arguments are not suitable for QEMU.
    // This initial QEMU path uses a QEMU serial console and deliberately drops HCS-only
    // page-reporting/direct-map/GPU-PV parameters. Android-specific config is retained.
    let mut cmdline = config.kernel_cmdline.trim().to_owned();
    if !cmdline.is_empty() { cmdline.push(' '); }
    cmdline.push_str("panic=-1 console=ttyS0,115200 earlycon=uart8250,io,0x3f8,115200");
    cmdline
}

fn add_drive(args: &mut Vec<String>, id: &str, path: &Path, format: &str, readonly: bool) {
    let mut drive = format!("file={},format={},if=none,id={}", path.display(), format, id);
    if readonly { drive.push_str(",readonly=on"); }
    args.extend(["-drive".into(), drive]);
}

fn quote(value: &str) -> String {
    if value.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else { value.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoting_spaces() { assert_eq!(quote("C:\\Program Files\\QEMU\\qemu.exe"), "\"C:\\Program Files\\QEMU\\qemu.exe\""); }
    #[test]
    fn flavor_cpu_choice() {
        assert_eq!(QemuFlavor::Upstream, QemuConfig::upstream("qemu.exe").flavor);
        assert_eq!(QemuFlavor::WinqEmu, QemuConfig::winq_emu("qemu.exe").flavor);
        assert_eq!(QemuFlavor::GoogleAndroidEmulator, QemuConfig::google_android_emulator("qemu.exe").flavor);
    }
    #[test]
    fn google_emulator_uses_ranchu_and_vsock_for_dsa_services() {
        let config = QemuConfig::google_android_emulator("emulator-qemu.exe");
        let plan = plan(&test_config(), &config).unwrap();
        assert!(plan.args.windows(2).any(|w| w == ["-machine", "type=ranchu,accel=whpx"]));
        assert!(plan.args.iter().any(|a| a == "virtio-vsock-pci,guest-cid=77"));
        assert!(plan.args.iter().any(|a| a == "virtio-gpu-pci"));
        assert!(plan.args.windows(2).any(|w| w == ["-cpu", "max"]));
    }
    #[test]
    fn forwarding_uses_single_network_device() {
        let mut config = QemuConfig::winq_emu("qemu.exe");
        config.host_forward_ports = vec![1234, 5678];
        let plan = plan(&test_config(), &config).unwrap();
        let netdevs = plan.args.iter().filter(|a| a.as_str() == "-netdev").count();
        let devices = plan.args.iter().filter(|a| a.as_str() == "-device").count();
        assert_eq!(netdevs, 1);
        assert!(plan.args.iter().any(|a| a.contains("hostfwd=tcp:127.0.0.1:1234-:1234")));
        assert!(plan.args.iter().any(|a| a.contains("hostfwd=tcp:127.0.0.1:5678-:5678")));
        assert_eq!(devices, 3); // network adapter plus keyboard and mouse
    }
    #[test]
    fn winq_virgl_selects_gpu_device() {
        let mut config = QemuConfig::winq_emu("qemu.exe");
        config.graphics = QemuGraphicsBackend::Virgl;
        let plan = plan(&test_config(), &config).unwrap();
        assert!(plan.args.iter().any(|a| a == "virtio-gpu-gl"));
    }
    #[test]
    fn android_emulator_gfxstream_is_guarded_until_goldfish_integration() {
        let mut config = QemuConfig::winq_emu("qemu.exe");
        config.graphics = QemuGraphicsBackend::AndroidEmulatorGfxstream;
        assert!(plan(&test_config(), &config).unwrap_err().contains("Goldfish/Ranchu"));
    }
    #[test]
    fn gfxstream_is_not_claimed_as_supported() {
        let mut config = QemuConfig::winq_emu("qemu.exe");
        config.graphics = QemuGraphicsBackend::Gfxstream;
        assert!(plan(&test_config(), &config).unwrap_err().contains("not yet wired"));
    }
    #[test]
    fn forwarding_without_user_network_is_rejected() {
        let mut config = QemuConfig::winq_emu("qemu.exe");
        config.user_network = false;
        config.host_forward_ports = vec![1234];
        assert!(plan(&test_config(), &config).unwrap_err().contains("requires QEMU user networking"));
    }
    #[test]
    fn winq_emu_selects_host_cpu_and_optional_qmp() {
        let mut config = QemuConfig::winq_emu("qemu.exe");
        config.qmp_port = Some(4444);
        let mut vm = test_config();
        let plan = plan(&vm, &config).unwrap();
        assert!(plan.args.windows(2).any(|w| w == ["-cpu", "host"]));
        assert!(plan.args.iter().any(|a| a.contains("127.0.0.1:4444")));
    }
    fn test_config() -> AndroidVmConfig {
        use std::path::PathBuf;
        AndroidVmConfig { owner: "test".into(), kernel: PathBuf::from("kernel"), initrd: Some(PathBuf::from("initrd")),
            kernel_cmdline: "androidboot.hardware=dsa".into(), memory_mb: 4096, processors: 4,
            system_image: None, data_disk: PathBuf::from("data.vhdx"), pstore_disk: None, addon_disk: None,
            socket_sids: vec![], page_reporting_order: 0, console_pipe: None, image_version: None,
            hosting_process_name_suffix: None, fine_grained_memory: false, always_allow_sparse_files: false,
            network_adapter: None, direct_mapped: None, picture_region: None, graphics_region: None, gpu_paravirtualization: false }
    }
}
