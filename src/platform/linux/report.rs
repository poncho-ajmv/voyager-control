//! Plain-text report for bug reports. Leaves out serial numbers, host and user names.
use super::status::{Status, text};
use crate::device::VENDOR_ID;
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

const FILES: [&str; 13] = [
    "proc/sys/kernel/osrelease",
    "sys/class/dmi/id/sys_vendor",
    "sys/class/dmi/id/product_name",
    "sys/class/dmi/id/board_name",
    "sys/class/dmi/id/bios_version",
    "sys/firmware/acpi/platform_profile",
    "sys/firmware/acpi/platform_profile_choices",
    "sys/devices/system/cpu/amd_pstate/status",
    "sys/devices/system/cpu/cpufreq/boost",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_driver",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_governor",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq",
    "sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference",
];

fn entries(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, entry.path())
        })
        .collect();
    found.sort();
    found
}

fn names(dir: &Path) -> String {
    let names: Vec<_> = entries(dir).into_iter().map(|(name, _)| name).collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

/// Opens the node without sending anything, which also checks udev access rules.
fn access(node: &Path) -> String {
    match fs::OpenOptions::new().read(true).write(true).open(node) {
        Ok(_) => "read and write allowed".into(),
        Err(error) => error.to_string(),
    }
}

fn corsair_hid(root: &Path, out: &mut String) {
    let vendor = format!(":{VENDOR_ID:08X}:");
    let mut found = false;
    for (name, path) in entries(&root.join("sys/class/hidraw")) {
        let info = text(&path.join("device/uevent")).unwrap_or_default();
        let field = |key: &str| info.lines().find_map(|line| line.strip_prefix(key));
        let Some(id) = field("HID_ID=").filter(|id| id.to_uppercase().contains(&vendor)) else {
            continue;
        };
        found = true;
        let descriptor: String = fs::read(path.join("device/report_descriptor"))
            .unwrap_or_default()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let _ = writeln!(
            out,
            "{name}: {id} · {} · driver {}\n  access: {}\n  descriptor: {descriptor}",
            field("HID_NAME=").unwrap_or("unnamed"),
            field("DRIVER=").unwrap_or("none"),
            access(&root.join("dev").join(&name)),
        );
    }
    if !found {
        out.push_str("No Corsair hidraw nodes\n");
    }
}

fn sensors(root: &Path, out: &mut String) {
    for (chip, path) in entries(&root.join("sys/class/hwmon")) {
        let label = text(&path.join("name")).unwrap_or_default();
        let _ = writeln!(out, "{chip}: {label}");
        for (name, path) in entries(&path) {
            let is_reading = ["temp", "fan", "pwm"].iter().any(|p| name.starts_with(p));
            if is_reading && let Some(value) = text(&path) {
                let _ = writeln!(out, "  {name}: {value}");
            }
        }
    }
}

pub(super) fn report(root: &Path) -> String {
    let mut out = format!("Voyager Control {}\n", env!("CARGO_PKG_VERSION"));
    let release = text(&root.join("etc/os-release")).unwrap_or_default();
    let distribution = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="));
    let _ = writeln!(out, "Distribution: {}", distribution.unwrap_or("unknown"));
    for name in ["XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP"] {
        let _ = writeln!(out, "{name}: {}", std::env::var(name).unwrap_or_default());
    }
    out.push_str("\n[status]\n");
    for (label, value) in Status::read(root).rows() {
        let _ = writeln!(out, "{label}: {value}");
    }
    out.push_str("\n[system]\n");
    for file in FILES {
        let value = text(&root.join(file)).unwrap_or_else(|| "unavailable".into());
        let _ = writeln!(out, "{file}: {value}");
    }
    out.push_str("\n[control]\n");
    for file in [
        "proc/acpi/call",
        "usr/bin/pkexec",
        &super::helper::PACKAGE_HELPER[1..],
        &super::helper::LOCAL_HELPER[1..],
        "usr/lib/udev/rules.d/70-voyager-control.rules",
        &super::setup::RULES[1..],
        &super::setup::POLICY[1..],
    ] {
        let found = root.join(file).exists();
        let _ = writeln!(out, "{file}: {}", if found { "present" } else { "missing" });
    }
    for (name, millidegrees) in super::acpi::zones(root) {
        let _ = writeln!(out, "{name}: {millidegrees}");
    }
    out.push_str("\n[corsair hid]\n");
    corsair_hid(root, &mut out);
    out.push_str("\n[sensors]\n");
    sensors(root, &mut out);
    out.push_str("\n[interfaces]\n");
    for dir in [
        "sys/class/leds",
        "sys/class/platform-profile",
        "sys/bus/wmi/devices",
        "sys/bus/platform/devices",
        "sys/module",
    ] {
        let _ = writeln!(out, "{dir}: {}", names(&root.join(dir)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_corsair_devices_without_serials_or_other_hardware() {
        let root = std::env::temp_dir().join(format!("voyager-report-{}", std::process::id()));
        let write = |path: &str, value: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, value).unwrap();
        };
        write(
            "sys/class/hidraw/hidraw0/device/uevent",
            "DRIVER=hid-generic\nHID_ID=0003:00001B1C:00000D02\nHID_NAME=Bar\nHID_UNIQ=SERIAL1",
        );
        write(
            "sys/class/hidraw/hidraw0/device/report_descriptor",
            "\x05\x0c",
        );
        write("dev/hidraw0", "");
        write(
            "sys/class/hidraw/hidraw1/device/uevent",
            "HID_ID=0003:0000046D:00000001\nHID_NAME=OtherMouse",
        );
        write("sys/class/dmi/id/product_serial", "SERIAL2");
        write("sys/class/hwmon/hwmon0/name", "k10temp");
        write("sys/class/hwmon/hwmon0/temp1_input", "61000");
        let report = report(&root);
        fs::remove_dir_all(&root).unwrap();
        for expected in [
            "hidraw0: 0003:00001B1C:00000D02 · Bar · driver hid-generic",
            "access: read and write allowed",
            "descriptor: 050c",
            "hwmon0: k10temp\n  temp1_input: 61000",
        ] {
            assert!(report.contains(expected), "{expected}\n{report}");
        }
        for hidden in ["SERIAL", "OtherMouse"] {
            assert!(!report.contains(hidden), "{hidden}");
        }
    }
}
