//! Hora y sensores desde `/proc` y `/sys`.
use super::status::text;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

fn number(path: &Path) -> Option<u64> {
    text(path)?.parse().ok()
}

fn broken_down_time(
    convert: unsafe extern "C" fn(*const libc::time_t, *mut libc::tm) -> *mut libc::tm,
) -> libc::tm {
    let mut time = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        convert(&now, &mut time);
    }
    time
}

pub(crate) fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    let time = broken_down_time(libc::localtime_r);
    (
        time.tm_wday as u16,
        time.tm_mday as u16,
        time.tm_mon as u16 + 1,
        time.tm_hour as u16,
        time.tm_min as u16,
        time.tm_sec as u16,
    )
}

pub(crate) fn utc_time() -> (u16, u16, u16) {
    let time = broken_down_time(libc::gmtime_r);
    (time.tm_hour as u16, time.tm_min as u16, time.tm_sec as u16)
}

pub(crate) fn ram_usage_percent() -> Option<u8> {
    let info = text(Path::new("/proc/meminfo"))?;
    let kib = |name: &str| -> Option<u64> {
        let line = info.lines().find_map(|line| line.strip_prefix(name))?;
        line.split_whitespace().next()?.parse().ok()
    };
    let total = kib("MemTotal:")?;
    let used = total.checked_sub(kib("MemAvailable:")?)?;
    u8::try_from((used * 100).checked_div(total)?).ok()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BatteryStatus {
    pub(crate) percent: Option<u8>,
    pub(crate) seconds_left: Option<u32>,
    pub(crate) ac: bool,
}

pub(crate) fn battery_status() -> BatteryStatus {
    battery_status_in(Path::new("/"))
}

fn battery_status_in(root: &Path) -> BatteryStatus {
    let supplies: Vec<_> = std::fs::read_dir(root.join("sys/class/power_supply"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    let kind = |path: &Path| text(&path.join("type")).unwrap_or_default();
    // `scope=Device` son baterías de ratones y auriculares.
    let battery = supplies.iter().find(|path| {
        kind(path) == "Battery" && text(&path.join("scope")).as_deref() != Some("Device")
    });
    let ac = supplies
        .iter()
        .any(|path| kind(path) == "Mains" && number(&path.join("online")) == Some(1));
    let Some(battery) = battery else {
        return BatteryStatus {
            ac,
            ..Default::default()
        };
    };
    let discharging = text(&battery.join("status")).as_deref() == Some("Discharging");
    let seconds_left = [("energy_now", "power_now"), ("charge_now", "current_now")]
        .into_iter()
        .find_map(|(stored, rate)| {
            let stored = number(&battery.join(stored))?;
            (stored * 3600).checked_div(number(&battery.join(rate))?)
        })
        .filter(|seconds| discharging && *seconds > 0)
        .and_then(|seconds| u32::try_from(seconds).ok());
    BatteryStatus {
        percent: number(&battery.join("capacity")).map(|value| value.min(100) as u8),
        seconds_left,
        ac,
    }
}

pub(crate) fn battery_percent() -> Option<u8> {
    battery_status().percent
}

/// Actividad del disco más ocupado, igual que el contador de Windows: tiempo con operaciones.
pub(crate) struct DiskReader {
    disks: Vec<PathBuf>,
    previous: Vec<Option<u64>>,
    at: Instant,
}

impl DiskReader {
    pub(crate) fn open() -> Option<Self> {
        let disks: Vec<_> = std::fs::read_dir("/sys/block")
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.join("device").exists())
            .map(|path| path.join("stat"))
            .collect();
        (!disks.is_empty()).then(|| Self {
            previous: disks.iter().map(|disk| busy_milliseconds(disk)).collect(),
            disks,
            at: Instant::now(),
        })
    }

    pub(crate) fn read(&mut self) -> Option<u8> {
        let elapsed = self.at.elapsed().as_millis() as u64;
        if elapsed == 0 {
            return None;
        }
        self.at = Instant::now();
        let current: Vec<_> = self
            .disks
            .iter()
            .map(|disk| busy_milliseconds(disk))
            .collect();
        let busiest = current
            .iter()
            .zip(&self.previous)
            .filter_map(|(now, before)| Some((*now)?.saturating_sub((*before)?)))
            .max();
        self.previous = current;
        busiest.map(|busy| (busy * 100 / elapsed).min(100) as u8)
    }
}

fn busy_milliseconds(stat: &Path) -> Option<u64> {
    text(stat)?.split_whitespace().nth(9)?.parse().ok()
}

pub(crate) fn cpu_load_percent() -> Option<u8> {
    struct Sample {
        counters: (u64, u64),
        at: Instant,
        percent: Option<u8>,
    }
    static PREVIOUS: Mutex<Option<Sample>> = Mutex::new(None);

    let mut previous = PREVIOUS.lock().ok()?;
    // Reutiliza la muestra cuando la pantalla se dibuja varias veces por segundo.
    if let Some(sample) = previous.as_ref()
        && sample.at.elapsed() < Duration::from_secs(1)
    {
        return sample.percent;
    }
    let counters = cpu_counters(&text(Path::new("/proc/stat"))?)?;
    let percent = previous
        .as_ref()
        .and_then(|sample| cpu_load_from_counters(sample.counters, counters));
    *previous = Some(Sample {
        counters,
        at: Instant::now(),
        percent,
    });
    percent
}

/// Total e inactivo de la línea `cpu`. Los campos 9 y 10 ya están incluidos en los primeros.
fn cpu_counters(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().next()?.strip_prefix("cpu ")?;
    let fields = line
        .split_whitespace()
        .take(8)
        .map(|field| field.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    Some((fields.iter().sum(), fields.get(3)? + fields.get(4)?))
}

pub(crate) fn cpu_load_from_counters(previous: (u64, u64), current: (u64, u64)) -> Option<u8> {
    let total_delta = current.0.saturating_sub(previous.0);
    let idle_delta = current.1.saturating_sub(previous.1).min(total_delta);
    (total_delta > 0).then(|| ((total_delta - idle_delta) * 100 / total_delta).min(100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_counters_include_io_wait_as_idle_time() {
        let stat = "cpu  10 1 5 70 4 2 3 1 9 9\ncpu0 1 1 1 1";
        assert_eq!(cpu_counters(stat), Some((96, 74)));
        assert_eq!(cpu_counters("intr 1"), None);
    }

    #[test]
    fn battery_ignores_peripherals_and_estimates_only_while_discharging() {
        let root = std::env::temp_dir().join(format!("voyager-battery-{}", std::process::id()));
        let put = |path: &str, value: &str| {
            let path = root.join("sys/class/power_supply").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, value).unwrap();
        };
        put("hidpp_battery_0/type", "Battery");
        put("hidpp_battery_0/scope", "Device");
        put("hidpp_battery_0/capacity", "5");
        put("BAT0/type", "Battery");
        put("BAT0/capacity", "80");
        put("BAT0/status", "Discharging");
        put("BAT0/charge_now", "5000000");
        put("BAT0/current_now", "2500000");
        put("AC0/type", "Mains");
        put("AC0/online", "0");
        let expected = BatteryStatus {
            percent: Some(80),
            seconds_left: Some(7200),
            ac: false,
        };
        assert_eq!(battery_status_in(&root), expected);
        put("BAT0/status", "Charging");
        put("AC0/online", "1");
        let status = battery_status_in(&root);
        assert_eq!((status.seconds_left, status.ac), (None, true));
        std::fs::remove_dir_all(root).unwrap();
    }
}
