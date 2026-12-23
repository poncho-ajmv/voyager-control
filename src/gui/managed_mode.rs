//! Modos administrados por Voyager: combinan la curva de ventiladores de un modo del EC con el
//! procesador sin boost desde el plan de energía de Windows, y un control de temperatura.
//!
//! - **Enfriamiento:** ventiladores de Extremo; busca 62–66 °C con un máximo de 70 °C.
//! - **Chill:** ventiladores de Silencioso; acepta temperaturas como las de Extremo con un tope.

use super::*;

/// Acción de tecla S que activa Enfriamiento.
pub(super) const ACTION_COOLING: u8 = 17;
/// Acción de tecla S que activa Chill.
pub(super) const ACTION_CHILL: u8 = 18;

/// Color de Enfriamiento: celeste cian.
pub(super) const COOLING_RGB: [u8; 3] = [40, 215, 235];
/// Color de Chill: morado intenso.
pub(super) const CHILL_RGB: [u8; 3] = [160, 90, 255];

/// Estado máximo del procesador más alto que aplica el control, en porcentaje.
pub(super) const MANAGED_CEILING: u32 = 100;
/// Cambio del estado máximo en cada paso del control, en puntos porcentuales.
pub(super) const MANAGED_STEP: u32 = 5;
/// Intervalo entre lecturas de temperatura y ajustes del control.
pub(super) const MANAGED_TICK: Duration = Duration::from_secs(2);
/// Tiempo en el máximo, ya con el límite de emergencia, antes de avisar en la interfaz.
pub(super) const MANAGED_HOT_WARNING: Duration = Duration::from_secs(60);

/// Configuración de un modo administrado.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct ManagedMode {
    pub(super) action: u8,
    pub(super) name: &'static str,
    /// Nombre completo y abreviado en el widget de perfil activo de la LCD (ASCII en mayúsculas).
    pub(super) lcd_name: &'static str,
    pub(super) lcd_short: &'static str,
    pub(super) help: &'static str,
    pub(super) rgb: [u8; 3],
    /// Modo del EC que define la curva de ventiladores.
    pub(super) fans: PerformanceMode,
    /// Por debajo de este valor el control devuelve rendimiento al procesador.
    pub(super) target_low: u8,
    /// Por encima de este valor el control quita rendimiento al procesador.
    pub(super) target_high: u8,
    /// Temperatura máxima: al alcanzarla el procesador baja de inmediato a `emergency`.
    pub(super) max_temp: u8,
    /// Estado máximo más bajo del control normal, en porcentaje.
    pub(super) floor: u32,
    /// Estado máximo aplicado al alcanzar `max_temp`, hasta volver por debajo de la banda.
    pub(super) emergency: u32,
}

/// Calibrado el 14 de diciembre de 2026: con 16 hilos al 100 %, Extremo sin boost se
/// estabilizó en 61–62 °C sin bajar de 100 %.
pub(super) const COOLING: ManagedMode = ManagedMode {
    action: ACTION_COOLING,
    name: "Enfriamiento",
    lcd_name: "ENFRIAMIENTO",
    lcd_short: "ENF",
    help: "Enfriamiento usa los ventiladores de Extremo y limita el procesador para buscar 65 °C, con un máximo de 70 °C.",
    rgb: COOLING_RGB,
    fans: PerformanceMode::Extreme,
    target_low: 62,
    target_high: 66,
    max_temp: 70,
    floor: 85,
    emergency: 50,
};

/// Ventiladores de Silencioso con el procesador sin boost. Acepta la temperatura que alcanza
/// Extremo bajo carga (unos 89 °C) y protege con un tope.
pub(super) const CHILL: ManagedMode = ManagedMode {
    action: ACTION_CHILL,
    name: "Chill",
    lcd_name: "CHILL",
    lcd_short: "CHL",
    help: "Chill usa los ventiladores de Silencioso con el procesador sin boost. Acepta temperaturas como las de Extremo, con un máximo de 90 °C.",
    rgb: CHILL_RGB,
    fans: PerformanceMode::Quiet,
    target_low: 80,
    target_high: 85,
    max_temp: 90,
    floor: 85,
    emergency: 50,
};

/// Modos administrados en el orden de los botones.
pub(super) const MANAGED_MODES: [&ManagedMode; 2] = [&COOLING, &CHILL];

/// Modo administrado que activa una acción de tecla S.
pub(super) fn managed_mode_for_action(action: u8) -> Option<&'static ManagedMode> {
    MANAGED_MODES.into_iter().find(|mode| mode.action == action)
}

const RECOVERY_MAGIC: &[u8; 6] = b"VCOOL\x01";
const RECOVERY_SIZE: usize = 6 + 16 + 16;

/// Próximo estado máximo del procesador según la temperatura de la zona EC.
///
/// - Desde `max_temp`: límite de emergencia inmediato.
/// - Sobre la banda: baja un paso, sin pasar del piso normal. Si venía de una emergencia,
///   se mantiene hasta que la temperatura vuelva por debajo de la banda.
/// - Bajo la banda: sube un paso hasta el techo.
pub(super) fn next_max_state(mode: &ManagedMode, temperature: u8, current: u32) -> u32 {
    let current = current.clamp(mode.emergency, MANAGED_CEILING);
    if temperature >= mode.max_temp {
        mode.emergency
    } else if temperature > mode.target_high {
        if current > mode.floor {
            current.saturating_sub(MANAGED_STEP).max(mode.floor)
        } else {
            current
        }
    } else if temperature < mode.target_low {
        (current + MANAGED_STEP).min(MANAGED_CEILING)
    } else {
        current
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PowerGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

impl PowerGuid {
    const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    fn to_bytes(self) -> [u8; 16] {
        let mut bytes = [0; 16];
        bytes[0..4].copy_from_slice(&self.data1.to_le_bytes());
        bytes[4..6].copy_from_slice(&self.data2.to_le_bytes());
        bytes[6..8].copy_from_slice(&self.data3.to_le_bytes());
        bytes[8..16].copy_from_slice(&self.data4);
        bytes
    }

    fn from_bytes(bytes: &[u8; 16]) -> Self {
        Self {
            data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            data4: bytes[8..16].try_into().unwrap_or([0; 8]),
        }
    }
}

/// `SUB_PROCESSOR`: administración de energía del procesador.
const SUB_PROCESSOR: PowerGuid = PowerGuid::new(
    0x5453_3251,
    0x82be,
    0x4824,
    [0x96, 0xc1, 0x47, 0xb6, 0x0b, 0x74, 0x0d, 0x00],
);
/// `PERFBOOSTMODE`: modo de boost del procesador. 0 lo desactiva.
const PERF_BOOST_MODE: PowerGuid = PowerGuid::new(
    0xbe33_7238,
    0x0d82,
    0x4146,
    [0xa9, 0x60, 0x4f, 0x37, 0x49, 0xd4, 0x70, 0xc7],
);
/// `PROCTHROTTLEMAX`: estado máximo del procesador, en porcentaje.
const MAX_PROCESSOR_STATE: PowerGuid = PowerGuid::new(
    0xbc50_38f7,
    0x23e0,
    0x4960,
    [0x96, 0xda, 0x33, 0xab, 0xaf, 0x59, 0x35, 0xec],
);

#[link(name = "powrprof")]
unsafe extern "system" {
    fn PowerGetActiveScheme(root: *mut c_void, scheme: *mut *mut PowerGuid) -> u32;
    fn PowerReadACValueIndex(
        root: *mut c_void,
        scheme: *const PowerGuid,
        subgroup: *const PowerGuid,
        setting: *const PowerGuid,
        value: *mut u32,
    ) -> u32;
    fn PowerReadDCValueIndex(
        root: *mut c_void,
        scheme: *const PowerGuid,
        subgroup: *const PowerGuid,
        setting: *const PowerGuid,
        value: *mut u32,
    ) -> u32;
    fn PowerWriteACValueIndex(
        root: *mut c_void,
        scheme: *const PowerGuid,
        subgroup: *const PowerGuid,
        setting: *const PowerGuid,
        value: u32,
    ) -> u32;
    fn PowerWriteDCValueIndex(
        root: *mut c_void,
        scheme: *const PowerGuid,
        subgroup: *const PowerGuid,
        setting: *const PowerGuid,
        value: u32,
    ) -> u32;
    fn PowerSetActiveScheme(root: *mut c_void, scheme: *const PowerGuid) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

use std::ffi::c_void;

fn power_error(operation: &str, code: u32) -> String {
    format!("Windows rechazó {operation} del plan de energía (código {code}).")
}

/// Plan de energía activo de Windows.
fn active_scheme() -> Result<PowerGuid, String> {
    let mut pointer: *mut PowerGuid = std::ptr::null_mut();
    let code = unsafe { PowerGetActiveScheme(std::ptr::null_mut(), &mut pointer) };
    if code != 0 || pointer.is_null() {
        return Err(power_error("la lectura", code));
    }
    let scheme = unsafe { *pointer };
    unsafe { LocalFree(pointer.cast()) };
    Ok(scheme)
}

fn read_setting(scheme: &PowerGuid, setting: &PowerGuid, ac: bool) -> Result<u32, String> {
    let mut value = 0;
    let code = unsafe {
        if ac {
            PowerReadACValueIndex(
                std::ptr::null_mut(),
                scheme,
                &SUB_PROCESSOR,
                setting,
                &mut value,
            )
        } else {
            PowerReadDCValueIndex(
                std::ptr::null_mut(),
                scheme,
                &SUB_PROCESSOR,
                setting,
                &mut value,
            )
        }
    };
    if code != 0 {
        return Err(power_error("la lectura", code));
    }
    Ok(value)
}

fn write_setting(scheme: &PowerGuid, setting: &PowerGuid, ac: u32, dc: u32) -> Result<(), String> {
    let code = unsafe {
        PowerWriteACValueIndex(std::ptr::null_mut(), scheme, &SUB_PROCESSOR, setting, ac)
    };
    if code != 0 {
        return Err(power_error("la escritura", code));
    }
    let code = unsafe {
        PowerWriteDCValueIndex(std::ptr::null_mut(), scheme, &SUB_PROCESSOR, setting, dc)
    };
    if code != 0 {
        return Err(power_error("la escritura", code));
    }
    Ok(())
}

fn activate_scheme(scheme: &PowerGuid) -> Result<(), String> {
    let code = unsafe { PowerSetActiveScheme(std::ptr::null_mut(), scheme) };
    if code != 0 {
        return Err(power_error("la activación", code));
    }
    Ok(())
}

/// Valores del plan de energía que modifica el modo Enfriamiento, en corriente y batería.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ProcessorPlan {
    pub(super) scheme: PowerGuid,
    pub(super) boost_ac: u32,
    pub(super) boost_dc: u32,
    pub(super) max_ac: u32,
    pub(super) max_dc: u32,
}

impl ProcessorPlan {
    /// Lee los valores actuales del plan activo.
    pub(super) fn read_active() -> Result<Self, String> {
        let scheme = active_scheme()?;
        Ok(Self {
            scheme,
            boost_ac: read_setting(&scheme, &PERF_BOOST_MODE, true)?,
            boost_dc: read_setting(&scheme, &PERF_BOOST_MODE, false)?,
            max_ac: read_setting(&scheme, &MAX_PROCESSOR_STATE, true)?,
            max_dc: read_setting(&scheme, &MAX_PROCESSOR_STATE, false)?,
        })
    }

    /// Escribe estos valores en su plan y lo vuelve a activar para que Windows los aplique.
    pub(super) fn apply(&self) -> Result<(), String> {
        write_setting(&self.scheme, &PERF_BOOST_MODE, self.boost_ac, self.boost_dc)?;
        write_setting(&self.scheme, &MAX_PROCESSOR_STATE, self.max_ac, self.max_dc)?;
        activate_scheme(&self.scheme)
    }

    /// Mismo plan con el boost desactivado y el estado máximo indicado.
    pub(super) fn limited(&self, max_state: u32) -> Self {
        Self {
            boost_ac: 0,
            boost_dc: 0,
            max_ac: max_state,
            max_dc: max_state,
            ..*self
        }
    }

    fn encode(&self) -> [u8; RECOVERY_SIZE] {
        let mut bytes = [0; RECOVERY_SIZE];
        bytes[0..6].copy_from_slice(RECOVERY_MAGIC);
        bytes[6..22].copy_from_slice(&self.scheme.to_bytes());
        for (index, value) in [self.boost_ac, self.boost_dc, self.max_ac, self.max_dc]
            .into_iter()
            .enumerate()
        {
            let start = 22 + index * 4;
            bytes[start..start + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != RECOVERY_SIZE || &bytes[0..6] != RECOVERY_MAGIC {
            return None;
        }
        let value = |index: usize| -> Option<u32> {
            let start = 22 + index * 4;
            Some(u32::from_le_bytes(bytes[start..start + 4].try_into().ok()?))
        };
        let plan = Self {
            scheme: PowerGuid::from_bytes(bytes[6..22].try_into().ok()?),
            boost_ac: value(0)?,
            boost_dc: value(1)?,
            max_ac: value(2)?,
            max_dc: value(3)?,
        };
        (plan.max_ac <= 100 && plan.max_dc <= 100).then_some(plan)
    }
}

fn recovery_path() -> Result<std::path::PathBuf, String> {
    crate::app_data_directory()
        .map(|directory| directory.join("enfriamiento.bin"))
        .map_err(|error| error.to_string())
}

/// Guarda el plan original antes de modificarlo, para restaurarlo tras un cierre abrupto.
pub(super) fn save_recovery(original: &ProcessorPlan) -> Result<(), String> {
    let path = recovery_path()?;
    crate::profiles::atomic_write(&path, &original.encode())
        .map_err(|error| format!("No se pudo guardar la copia del plan de energía: {error}"))
}

pub(super) fn clear_recovery() {
    if let Ok(path) = recovery_path() {
        let _ = std::fs::remove_file(path);
    }
}

/// Restaura el plan guardado por una sesión anterior que no terminó su modo administrado.
/// Devuelve un mensaje para la barra de estado cuando hubo algo que restaurar.
pub(super) fn restore_pending_plan() -> Option<String> {
    let path = recovery_path().ok()?;
    let bytes = std::fs::read(&path).ok()?;
    let Some(original) = ProcessorPlan::decode(&bytes) else {
        let _ = std::fs::remove_file(&path);
        return Some("Se descartó una copia dañada del plan de energía.".to_owned());
    };
    match original.apply() {
        Ok(()) => {
            let _ = std::fs::remove_file(&path);
            Some(
                "Se restauró el plan de energía de una sesión anterior de un modo administrado."
                    .to_owned(),
            )
        }
        Err(error) => Some(format!(
            "No se pudo restaurar el plan de energía anterior: {error}"
        )),
    }
}

/// Estado del modo Enfriamiento mientras está activo.
pub(super) struct ManagedSession {
    pub(super) mode: &'static ManagedMode,
    pub(super) original: ProcessorPlan,
    pub(super) started: Instant,
    pub(super) max_state: u32,
    pub(super) next_tick: Instant,
    pub(super) hot_since: Option<Instant>,
    pub(super) warned: bool,
}

impl ManagedSession {
    /// Guarda el plan original, limita el procesador y devuelve la sesión.
    /// Si algo falla, deja el plan como estaba.
    pub(super) fn start(mode: &'static ManagedMode) -> Result<Self, String> {
        let original = ProcessorPlan::read_active()?;
        save_recovery(&original)?;
        if let Err(error) = original.limited(MANAGED_CEILING).apply() {
            let _ = original.apply();
            clear_recovery();
            return Err(error);
        }
        Ok(Self {
            mode,
            original,
            started: Instant::now(),
            max_state: MANAGED_CEILING,
            next_tick: Instant::now(),
            hot_since: None,
            warned: false,
        })
    }

    /// Verdadero cuando ya pasó el margen inicial: una lectura del modo pedida antes de
    /// activar el modo puede llegar tarde y no debe terminarlo.
    pub(super) fn settled(&self) -> bool {
        self.started.elapsed() >= Duration::from_secs(4)
    }

    /// Restaura el plan original. Si falla, conserva la copia para el próximo arranque.
    pub(super) fn finish(self) -> Result<(), String> {
        self.original.apply()?;
        clear_recovery();
        Ok(())
    }

    /// Ajusta el procesador según la temperatura y vuelve a aplicar el límite si otra
    /// aplicación cambió el plan. Devuelve un aviso cuando se sostiene el máximo.
    pub(super) fn tick(&mut self, temperature: Option<u8>, now: Instant) -> Option<String> {
        self.next_tick = now + MANAGED_TICK;
        let temperature = temperature?;
        let next = next_max_state(self.mode, temperature, self.max_state);
        let desired = self.original.limited(next);
        let current = ProcessorPlan::read_active().ok();
        if next != self.max_state || current != Some(desired) {
            if let Err(error) = desired.apply() {
                return Some(error);
            }
            self.max_state = next;
        }
        if temperature >= self.mode.max_temp && self.max_state == self.mode.emergency {
            let since = *self.hot_since.get_or_insert(now);
            if !self.warned && now.duration_since(since) >= MANAGED_HOT_WARNING {
                self.warned = true;
                return Some(format!(
                    "{}: la temperatura sigue en {temperature} °C con el procesador al mínimo.",
                    tr_text(self.mode.name)
                ));
            }
        } else {
            self.hot_since = None;
            self.warned = false;
        }
        None
    }
}

impl VoyagerApp {
    /// Modo administrado activo, si lo hay.
    pub(super) fn managed_mode(&self) -> Option<&'static ManagedMode> {
        self.managed.as_ref().map(|session| session.mode)
    }

    /// Activa un modo administrado: ventiladores de su modo del EC y procesador sin boost.
    /// Si había otro modo administrado activo, primero restaura el plan original.
    pub(super) fn start_managed(&mut self, mode: &'static ManagedMode, key: Option<usize>) {
        let prefix = key.map_or_else(String::new, |index| format!("S{} → ", index + 1));
        let name = tr_text(mode.name);
        if self.managed_mode() == Some(mode) {
            self.status = format!("{prefix}{name} ya está activo.");
            return;
        }
        if !self.stop_managed() {
            return;
        }
        let session = match ManagedSession::start(mode) {
            Ok(session) => session,
            Err(error) => {
                self.status = format!("No se pudo activar {name}: {error}");
                return;
            }
        };
        if let Err(error) = apply_performance_mode(mode.fans) {
            let restore = session.finish().err();
            self.status = match restore {
                None => format!("No se pudo activar {name}: {error}"),
                Some(restore) => format!(
                    "No se pudo activar {name}: {error}. Tampoco se restauró el plan de energía: {restore}"
                ),
            };
            return;
        }
        self.mode = Some(mode.fans);
        self.managed = Some(session);
        self.refresh_mode_indicators();
        self.status = format!(
            "{prefix}{name} activo: ventiladores de {}, procesador sin boost hacia {}–{} °C, máximo {} °C.",
            tr_text(mode_name(mode.fans)),
            mode.target_low,
            mode.target_high,
            mode.max_temp
        );
    }

    /// Termina el modo administrado y restaura el plan de energía original.
    /// Devuelve `false` si Windows no aceptó la restauración; la copia queda para el próximo arranque.
    pub(super) fn stop_managed(&mut self) -> bool {
        let Some(session) = self.managed.take() else {
            return true;
        };
        self.refresh_mode_indicators();
        match session.finish() {
            Ok(()) => true,
            Err(error) => {
                self.status = format!(
                    "No se restauró el plan de energía: {error}. Se volverá a intentar al abrir Voyager."
                );
                false
            }
        }
    }

    /// Paso del control de temperatura, cada `MANAGED_TICK`.
    pub(super) fn tick_managed(&mut self) {
        let now = Instant::now();
        let Some(session) = self.managed.as_mut() else {
            return;
        };
        if now < session.next_tick {
            return;
        }
        let temperature = read_thermal_zone_temperature().ok();
        if temperature.is_some() {
            self.temperature = temperature;
        }
        let celsius = temperature.map(|value| value.round().clamp(0.0, 255.0) as u8);
        if let Some(message) = session.tick(celsius, now) {
            self.status = message;
        }
    }

    pub(super) fn managed_next_tick(&self) -> Option<Instant> {
        self.managed.as_ref().map(|session| session.next_tick)
    }

    pub(super) fn managed_max_state(&self) -> Option<u32> {
        self.managed.as_ref().map(|session| session.max_state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_lowers_above_the_band_and_raises_below_it() {
        assert_eq!(next_max_state(&COOLING, 68, 100), 95);
        assert_eq!(next_max_state(&COOLING, 60, 90), 95);
        assert_eq!(next_max_state(&COOLING, 64, 90), 90);
        assert_eq!(next_max_state(&COOLING, 66, 90), 90);
        assert_eq!(next_max_state(&COOLING, 62, 90), 90);
    }

    #[test]
    fn control_respects_floor_ceiling_and_the_maximum_temperature() {
        let mode = &COOLING;
        assert_eq!(next_max_state(mode, 68, mode.floor), mode.floor);
        assert_eq!(next_max_state(mode, 68, 88), mode.floor);
        assert_eq!(next_max_state(mode, 50, MANAGED_CEILING), MANAGED_CEILING);
        assert_eq!(next_max_state(mode, mode.max_temp, 100), mode.emergency);
        assert_eq!(next_max_state(mode, 90, 85), mode.emergency);
    }

    #[test]
    fn emergency_holds_until_the_temperature_drops_below_the_band() {
        let mode = &COOLING;
        assert_eq!(next_max_state(mode, 70, mode.emergency), mode.emergency);
        assert_eq!(next_max_state(mode, 64, mode.emergency), mode.emergency);
        assert_eq!(
            next_max_state(mode, 60, mode.emergency),
            mode.emergency + MANAGED_STEP
        );
        let mut state = mode.emergency;
        for _ in 0..20 {
            state = next_max_state(mode, 58, state);
        }
        assert_eq!(state, MANAGED_CEILING);
    }

    #[test]
    fn chill_keeps_full_performance_at_temperatures_that_cooling_would_limit() {
        assert_eq!(next_max_state(&CHILL, 70, 100), 100);
        assert_eq!(next_max_state(&COOLING, 70, 100), COOLING.emergency);
        assert_eq!(next_max_state(&CHILL, CHILL.max_temp, 100), CHILL.emergency);
    }

    #[test]
    fn managed_modes_have_their_own_actions_fans_and_valid_bands() {
        assert_eq!(managed_mode_for_action(ACTION_COOLING), Some(&COOLING));
        assert_eq!(managed_mode_for_action(ACTION_CHILL), Some(&CHILL));
        assert_eq!(managed_mode_for_action(11), None);
        assert_eq!(COOLING.fans.value(), PerformanceMode::Extreme.value());
        assert_eq!(CHILL.fans.value(), PerformanceMode::Quiet.value());
        for mode in MANAGED_MODES {
            assert!(mode.target_low < mode.target_high && mode.target_high < mode.max_temp);
            assert!(mode.emergency < mode.floor && mode.floor <= MANAGED_CEILING);
        }
    }

    #[test]
    fn recovery_file_roundtrip_and_rejects_damage() {
        let plan = ProcessorPlan {
            scheme: MAX_PROCESSOR_STATE,
            boost_ac: 2,
            boost_dc: 1,
            max_ac: 100,
            max_dc: 99,
        };
        let bytes = plan.encode();
        assert_eq!(ProcessorPlan::decode(&bytes), Some(plan));
        assert_eq!(ProcessorPlan::decode(&bytes[..RECOVERY_SIZE - 1]), None);
        let mut damaged = bytes;
        damaged[0] = b'X';
        assert_eq!(ProcessorPlan::decode(&damaged), None);
        let mut out_of_range = bytes;
        out_of_range[30..34].copy_from_slice(&150_u32.to_le_bytes());
        assert_eq!(ProcessorPlan::decode(&out_of_range), None);
    }

    #[test]
    fn limited_plan_disables_boost_and_keeps_the_scheme() {
        let plan = ProcessorPlan {
            scheme: PERF_BOOST_MODE,
            boost_ac: 2,
            boost_dc: 2,
            max_ac: 100,
            max_dc: 100,
        };
        let limited = plan.limited(70);
        assert_eq!(limited.scheme, plan.scheme);
        assert_eq!(
            (
                limited.boost_ac,
                limited.boost_dc,
                limited.max_ac,
                limited.max_dc
            ),
            (0, 0, 70, 70)
        );
    }

    /// Prueba manual en Windows: `cargo test -- --ignored cooling_session_restores`.
    /// Limita el plan activo un instante y comprueba que vuelve exactamente a su estado.
    #[test]
    #[ignore = "modifica el plan de energía activo"]
    fn cooling_session_restores_the_active_plan() {
        let before = ProcessorPlan::read_active().expect("leer el plan activo");
        let session = ManagedSession::start(&COOLING).expect("activar el límite");
        let limited = ProcessorPlan::read_active().expect("leer el plan limitado");
        assert_eq!(limited, before.limited(MANAGED_CEILING));
        session.finish().expect("restaurar el plan");
        assert_eq!(ProcessorPlan::read_active().expect("leer el plan"), before);
        assert!(!recovery_path().unwrap().exists());
    }

    #[test]
    fn processor_guids_match_windows() {
        assert_eq!(
            SUB_PROCESSOR.to_bytes(),
            [
                0x51, 0x32, 0x53, 0x54, 0xbe, 0x82, 0x24, 0x48, 0x96, 0xc1, 0x47, 0xb6, 0x0b, 0x74,
                0x0d, 0x00
            ]
        );
        assert_eq!(
            PowerGuid::from_bytes(&PERF_BOOST_MODE.to_bytes()),
            PERF_BOOST_MODE
        );
    }
}
