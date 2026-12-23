//! Historial de sensores, hora local y lecturas de CPU, RAM, batería y disco.

use super::*;

/// Una serie deja de considerarse actual si no recibió muestras en este plazo.
pub(super) const SENSOR_STALE_AFTER: Duration = Duration::from_secs(5);

/// Serie de un sensor con la hora de cada muestra. Las lecturas ausentes no se guardan,
/// pero la hora permite que la ventana de la gráfica cubra el tiempo real y que una
/// serie sin datos recientes no se presente como actual.
#[derive(Clone, Default)]
pub(super) struct SensorRing<T> {
    pub(super) samples: VecDeque<(Instant, T)>,
}

impl<T: Copy> SensorRing<T> {
    pub(super) fn push(&mut self, at: Instant, value: Option<T>) {
        let horizon = Duration::from_secs(HISTORY_SECS as u64);
        while self
            .samples
            .front()
            .is_some_and(|(time, _)| at.saturating_duration_since(*time) >= horizon)
        {
            self.samples.pop_front();
        }
        let Some(value) = value else {
            return;
        };
        if self.samples.len() >= HISTORY_SECS {
            self.samples.pop_front();
        }
        self.samples.push_back((at, value));
    }

    /// Valores tomados durante los últimos `secs` segundos antes de `now`.
    pub(super) fn window(&self, now: Instant, secs: usize) -> Vec<T> {
        let span = Duration::from_secs(secs as u64);
        self.samples
            .iter()
            .filter(|(time, _)| now.saturating_duration_since(*time) < span)
            .map(|(_, value)| *value)
            .collect()
    }

    /// Verdadero si la serie no tiene una muestra reciente que mostrar.
    pub(super) fn is_stale(&self, now: Instant) -> bool {
        self.samples
            .back()
            .is_none_or(|(time, _)| now.saturating_duration_since(*time) >= SENSOR_STALE_AFTER)
    }

    #[cfg(test)]
    pub(super) fn values(&self) -> Vec<T> {
        self.samples.iter().map(|(_, value)| *value).collect()
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.samples.len()
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

#[derive(Clone, Default)]
pub(super) struct SensorHistory {
    pub(super) cpu: SensorRing<u8>,
    pub(super) ram: SensorRing<u8>,
    pub(super) battery: SensorRing<u8>,
    pub(super) temp: SensorRing<u8>,
    pub(super) gpu: SensorRing<u8>,
    pub(super) gpu_temp: SensorRing<u8>,
    pub(super) net_rx: SensorRing<f32>,
    pub(super) net_tx: SensorRing<f32>,
    pub(super) disk: SensorRing<u8>,
}

#[derive(Clone, Copy, Default)]
pub(super) struct SensorSample {
    pub(super) cpu: Option<u8>,
    pub(super) ram: Option<u8>,
    pub(super) battery: Option<u8>,
    pub(super) temp: Option<u8>,
    pub(super) gpu: Option<u8>,
    pub(super) gpu_temp: Option<u8>,
    pub(super) net_rx: Option<f32>,
    pub(super) net_tx: Option<f32>,
    pub(super) disk: Option<u8>,
}

impl SensorHistory {
    pub(super) fn push(&mut self, sample: SensorSample) {
        self.push_at(Instant::now(), sample);
    }

    pub(super) fn push_at(&mut self, at: Instant, sample: SensorSample) {
        self.cpu.push(at, sample.cpu);
        self.ram.push(at, sample.ram);
        self.battery.push(at, sample.battery);
        self.temp.push(at, sample.temp);
        self.gpu.push(at, sample.gpu);
        self.gpu_temp.push(at, sample.gpu_temp);
        self.net_rx.push(at, sample.net_rx);
        self.net_tx.push(at, sample.net_tx);
        self.disk.push(at, sample.disk);
    }
}

pub(super) fn meridiem_suffix(hour: u16) -> &'static str {
    if hour < 12 { "AM" } else { "PM" }
}

pub(super) fn clock_text(
    hour: u16,
    minute: u16,
    second: u16,
    seconds: bool,
    hour12: bool,
) -> String {
    let hour = if hour12 {
        let hour = hour % 12;
        if hour == 0 { 12 } else { hour }
    } else {
        hour
    };
    let second = if seconds {
        format!(":{second:02}")
    } else {
        String::new()
    };
    format!("{hour:02}:{minute:02}{second}")
}

// Segunda zona del reloj dual: param = (desvío en minutos + 720) / 30.
pub(super) const WIDGET_ZONES: &[(i16, &str)] = &[
    (-720, "UTC-12"),
    (-660, "UTC-11"),
    (-600, "UTC-10"),
    (-540, "UTC-9"),
    (-480, "UTC-8 · Los Ángeles"),
    (-420, "UTC-7 · Phoenix"),
    (-360, "UTC-6 · Ciudad de México"),
    (-300, "UTC-5 · Bogotá"),
    (-240, "UTC-4 · Santiago"),
    (-180, "UTC-3 · Buenos Aires"),
    (-120, "UTC-2"),
    (-60, "UTC-1"),
    (0, "UTC"),
    (60, "UTC+1 · Madrid"),
    (120, "UTC+2 · Berlín"),
    (180, "UTC+3 · Moscú"),
    (240, "UTC+4"),
    (300, "UTC+5"),
    (330, "UTC+5:30 · India"),
    (360, "UTC+6"),
    (420, "UTC+7"),
    (480, "UTC+8 · Pekín"),
    (540, "UTC+9 · Tokio"),
    (600, "UTC+10 · Sídney"),
    (660, "UTC+11"),
    (720, "UTC+12"),
    (780, "UTC+13"),
    (840, "UTC+14"),
];

pub(super) fn zone_offset_minutes(widget: &LcdWidget) -> i16 {
    if widget.param <= 52 {
        i16::from(widget.param) * 30 - 720
    } else {
        0
    }
}

pub(crate) fn zone_param(minutes: i16) -> u8 {
    ((minutes + 720) / 30).clamp(0, 52) as u8
}

pub(super) fn zone_hour(hour: u16, minute: u16, offset_minutes: i16) -> (u16, u16) {
    let total_minutes = i32::from(hour) * 60 + i32::from(minute) + i32::from(offset_minutes);
    let local_minutes = total_minutes.rem_euclid(1440);
    ((local_minutes / 60) as u16, (local_minutes % 60) as u16)
}

pub(super) fn zone_time(offset_minutes: i16) -> (u16, u16, u16) {
    let (hour, minute, second) = utc_time();
    let (hour, minute) = zone_hour(hour, minute, offset_minutes);
    (hour, minute, second)
}

pub(super) fn local_time() -> (u16, u16, u16, u16, u16, u16) {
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

pub(super) fn utc_time() -> (u16, u16, u16) {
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

pub(super) fn ram_usage_percent() -> Option<u8> {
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
pub(super) struct BatteryStatus {
    pub(super) percent: Option<u8>,
    pub(super) seconds_left: Option<u32>,
    pub(super) ac: bool,
}

pub(super) fn battery_status() -> BatteryStatus {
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

pub(super) fn battery_percent() -> Option<u8> {
    battery_status().percent
}

// Actividad del disco por PDH; el contador necesita dos lecturas para dar valor.
pub(super) struct DiskReader {
    pub(super) query: isize,
    pub(super) counter: isize,
}

impl DiskReader {
    pub(super) fn open() -> Option<Self> {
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

    pub(super) fn read(&mut self) -> Option<u8> {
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

pub(super) fn cpu_load_percent() -> Option<u8> {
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

pub(super) fn cpu_load_from_counters(previous: (u64, u64), current: (u64, u64)) -> Option<u8> {
    let total_delta = current.0.saturating_sub(previous.0);
    let idle_delta = current.1.saturating_sub(previous.1).min(total_delta);
    (total_delta > 0).then(|| ((total_delta - idle_delta) * 100 / total_delta).min(100) as u8)
}
