//! Historial de sensores, zonas horarias.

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
