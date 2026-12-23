//! Win32 clock, CPU, RAM, battery and disk readings.
use std::{
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
pub(crate) fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut SystemTime);
    }
    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    (
        time.day_of_week,
        time.day,
        time.month,
        time.hour,
        time.minute,
        time.second,
    )
}

pub(crate) fn utc_time() -> (u16, u16, u16) {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTime(time: *mut SystemTime);
    }
    let mut time = SystemTime::default();
    unsafe { GetSystemTime(&mut time) };
    (time.hour, time.minute, time.second)
}

pub(crate) fn ram_usage_percent() -> Option<u8> {
    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..MemoryStatusEx::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        None
    } else {
        Some(status.memory_load.min(100) as u8)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct BatteryStatus {
    pub(crate) percent: Option<u8>,
    pub(crate) seconds_left: Option<u32>,
    pub(crate) ac: bool,
}

pub(crate) fn battery_status() -> BatteryStatus {
    #[repr(C)]
    #[derive(Default)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }
    let mut status = SystemPowerStatus::default();
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return BatteryStatus::default();
    }
    BatteryStatus {
        percent: (status.battery_life_percent <= 100).then_some(status.battery_life_percent),
        seconds_left: (status.battery_life_time != u32::MAX && status.battery_life_time > 0)
            .then_some(status.battery_life_time),
        ac: status.ac_line_status == 1,
    }
}

pub(crate) fn battery_percent() -> Option<u8> {
    battery_status().percent
}

// Actividad del disco por PDH; el contador necesita dos lecturas para dar valor.
pub(crate) struct DiskReader {
    pub(crate) query: isize,
    pub(crate) counter: isize,
}

impl DiskReader {
    pub(crate) fn open() -> Option<Self> {
        #[link(name = "pdh")]
        unsafe extern "system" {
            fn PdhOpenQueryW(source: *const u16, data: usize, query: *mut isize) -> u32;
            fn PdhAddEnglishCounterW(
                query: isize,
                path: *const u16,
                data: usize,
                counter: *mut isize,
            ) -> u32;
            fn PdhCollectQueryData(query: isize) -> u32;
        }
        let path: Vec<u16> = "\\PhysicalDisk(_Total)\\% Disk Time\0"
            .encode_utf16()
            .collect();
        unsafe {
            let mut query = 0_isize;
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let mut counter = 0_isize;
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                return None;
            }
            let _ = PdhCollectQueryData(query);
            Some(Self { query, counter })
        }
    }

    pub(crate) fn read(&mut self) -> Option<u8> {
        #[repr(C)]
        struct CounterValue {
            status: u32,
            padding: u32,
            double_value: f64,
        }
        #[link(name = "pdh")]
        unsafe extern "system" {
            fn PdhCollectQueryData(query: isize) -> u32;
            fn PdhGetFormattedCounterValue(
                counter: isize,
                format: u32,
                kind: *mut u32,
                value: *mut CounterValue,
            ) -> u32;
        }
        const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
        const PDH_CSTATUS_VALID_DATA: u32 = 0;
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut value = CounterValue {
                status: 0,
                padding: 0,
                double_value: 0.0,
            };
            if PdhGetFormattedCounterValue(
                self.counter,
                PDH_FMT_DOUBLE,
                std::ptr::null_mut(),
                &mut value,
            ) != 0
                || value.status != PDH_CSTATUS_VALID_DATA
            {
                return None;
            }
            Some(value.double_value.clamp(0.0, 100.0).round() as u8)
        }
    }
}

pub(crate) fn cpu_load_percent() -> Option<u8> {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn ticks(self) -> u64 {
            (u64::from(self.high) << 32) | u64::from(self.low)
        }
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    }

    struct Sample {
        counters: (u64, u64),
        at: Instant,
        percent: Option<u8>,
    }
    static PREVIOUS: OnceLock<Mutex<Option<Sample>>> = OnceLock::new();

    let mut idle = FileTime::default();
    let mut kernel = FileTime::default();
    let mut user = FileTime::default();
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let counters = (kernel.ticks().saturating_add(user.ticks()), idle.ticks());
    let mut previous = PREVIOUS.get_or_init(|| Mutex::new(None)).lock().ok()?;
    // GetSystemTimes avanza por tramos de ~15 ms; reutilizar la muestra evita "--%" cuando se dibuja dos veces seguidas.
    if let Some(sample) = previous.as_ref()
        && sample.at.elapsed() < Duration::from_secs(1)
    {
        return sample.percent;
    }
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

pub(crate) fn cpu_load_from_counters(previous: (u64, u64), current: (u64, u64)) -> Option<u8> {
    let total_delta = current.0.saturating_sub(previous.0);
    let idle_delta = current.1.saturating_sub(previous.1).min(total_delta);
    (total_delta > 0).then(|| ((total_delta - idle_delta) * 100 / total_delta).min(100) as u8)
}
