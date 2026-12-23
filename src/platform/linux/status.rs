use crate::device::{BAR_PRODUCT_ID, KEYBOARD_PRODUCT_ID, VENDOR_ID};
use std::{fs, path::Path};

pub(super) fn text(path: &Path) -> Option<String> {
    let value = fs::read_to_string(path).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn memory(info: &str) -> Option<String> {
    let kib = |name: &str| -> Option<u64> {
        let mut parts = info
            .lines()
            .find_map(|line| line.strip_prefix(name))?
            .split_whitespace();
        let n = parts.next()?.parse().ok()?;
        (parts.next()? == "kB").then_some(n)
    };
    let total = kib("MemTotal:")?;
    let used = total.checked_sub(kib("MemAvailable:")?)?;
    let gib = 1024. * 1024.;
    Some(format!(
        "{:.1} / {:.1} GiB",
        used as f64 / gib,
        total as f64 / gib
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Detection {
    Unknown,
    Missing,
    Present,
}

impl Detection {
    fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unavailable",
            Self::Missing => "Not detected",
            Self::Present => "Detected",
        }
    }
}

fn usb_devices(dir: &Path) -> [Detection; 2] {
    let Ok(entries) = fs::read_dir(dir) else {
        return [Detection::Unknown; 2];
    };
    let mut states = [Detection::Missing; 2];
    let mut incomplete = false;
    for entry in entries {
        let Ok(entry) = entry else {
            incomplete = true;
            continue;
        };
        // Skip interface entries such as 1-2:1.0. Their parent provides the USB IDs.
        if entry.file_name().as_encoded_bytes().contains(&b':') {
            continue;
        }
        let hex = |name: &str| u16::from_str_radix(&text(&entry.path().join(name))?, 16).ok();
        let Some(vendor) = hex("idVendor") else {
            incomplete = true;
            continue;
        };
        if vendor != VENDOR_ID {
            continue;
        }
        match hex("idProduct") {
            Some(BAR_PRODUCT_ID) => states[0] = Detection::Present,
            Some(KEYBOARD_PRODUCT_ID) => states[1] = Detection::Present,
            None => incomplete = true,
            _ => {}
        }
    }
    if incomplete {
        states
            .iter_mut()
            .filter(|s| **s == Detection::Missing)
            .for_each(|s| *s = Detection::Unknown);
    }
    states
}

pub(super) struct Status {
    model: Option<String>,
    memory: Option<String>,
    usb: [Detection; 2],
    zones: Vec<(String, String)>,
}

impl Status {
    pub(super) fn read(root: &Path) -> Self {
        let mut zones = Vec::new();
        if let Ok(entries) = fs::read_dir(root.join("sys/class/thermal")) {
            for e in entries.flatten() {
                let id = e.file_name().to_string_lossy().into_owned();
                if !id.starts_with("thermal_zone") {
                    continue;
                }
                let name = text(&e.path().join("type")).unwrap_or(id);
                let temp = text(&e.path().join("temp"))
                    .and_then(|v| v.parse::<i32>().ok())
                    .filter(|v| *v > -273150)
                    .map(|v| format!("{:.1} °C", v as f64 / 1000.))
                    .unwrap_or_else(|| "Unavailable".into());
                zones.push((name, temp));
            }
        }
        zones.sort();
        Self {
            model: text(&root.join("sys/class/dmi/id/product_name")),
            memory: text(&root.join("proc/meminfo")).and_then(|v| memory(&v)),
            usb: usb_devices(&root.join("sys/bus/usb/devices")),
            zones,
        }
    }
    pub(super) fn rows(&self) -> Vec<(&str, &str)> {
        let mut rows = vec![
            ("System", self.model.as_deref().unwrap_or("Unavailable")),
            (
                "Memory in use",
                self.memory.as_deref().unwrap_or("Unavailable"),
            ),
            ("Stream Deck Bar", self.usb[0].label()),
            ("Voyager keyboard", self.usb[1].label()),
        ];
        if self.zones.is_empty() {
            rows.push(("Thermal zones", "Unavailable"))
        }
        rows.extend(self.zones.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_requires_consistent_kib_values() {
        assert_eq!(
            memory("MemTotal: 2097152 kB\nMemAvailable: 524288 kB").as_deref(),
            Some("1.5 / 2.0 GiB")
        );
        assert_eq!(memory("MemTotal: 1 kB\nMemAvailable: 2 kB"), None);
        assert_eq!(memory("MemTotal: 1 kB"), None);
    }

    #[test]
    fn reads_only_matching_devices_and_valid_temperatures() {
        let root = std::env::temp_dir().join(format!(
            "voyager-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let write = |path: &str, value: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, value).unwrap();
        };
        assert_eq!(Status::read(&root).usb, [Detection::Unknown; 2]);
        write("sys/class/dmi/id/product_name", "Voyager a1600\n");
        write("sys/bus/usb/devices/1-1/idVendor", "1234\n");
        write("sys/bus/usb/devices/1-1/idProduct", "0d02\n");
        assert_eq!(Status::read(&root).usb, [Detection::Missing; 2]);
        write("sys/bus/usb/devices/1-1/idVendor", "1B1C\n");
        write("sys/bus/usb/devices/1-2/idVendor", "1b1c");
        assert_eq!(
            Status::read(&root).usb,
            [Detection::Present, Detection::Unknown]
        );
        write("sys/bus/usb/devices/1-2/idProduct", "1bd0");
        write("sys/class/thermal/thermal_zone0/type", "acpitz\n");
        write("sys/class/thermal/thermal_zone0/temp", "63100\n");
        write("sys/class/thermal/thermal_zone1/temp", "bad");
        write("sys/class/thermal/cooling_device0/temp", "95000");
        let s = Status::read(&root);
        assert_eq!(s.usb, [Detection::Present; 2]);
        assert_eq!(s.model.as_deref(), Some("Voyager a1600"));
        assert_eq!(
            s.zones,
            vec![
                ("acpitz".into(), "63.1 °C".into()),
                ("thermal_zone1".into(), "Unavailable".into())
            ]
        );
        fs::remove_dir_all(root).unwrap();
    }
}
