//! Modos administrados por Voyager: combinan la curva de ventiladores de un modo del EC con el
//! procesador sin boost desde el sistema operativo, y un control de temperatura.
//!
//! - **Enfriamiento:** ventiladores de Extremo; busca 62–66 °C con un máximo de 70 °C.
//! - **Chill:** ventiladores de Silencioso; acepta temperaturas como las de Extremo con un tope.

use super::*;
use crate::platform::power::{ProcessorPlan, clear_recovery, save_recovery};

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
    /// Devuelve `false` si el sistema no aceptó la restauración; la copia queda para el próximo arranque.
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

    /// Prueba manual en Windows: `cargo test -- --ignored cooling_session_restores`.
    /// Limita el plan activo un instante y comprueba que vuelve exactamente a su estado.
    #[test]
    #[cfg(windows)]
    #[ignore = "modifica el plan de energía activo"]
    fn cooling_session_restores_the_active_plan() {
        let before = ProcessorPlan::read_active().expect("leer el plan activo");
        let session = ManagedSession::start(&COOLING).expect("activar el límite");
        let limited = ProcessorPlan::read_active().expect("leer el plan limitado");
        assert_eq!(limited, before.limited(MANAGED_CEILING));
        session.finish().expect("restaurar el plan");
        assert_eq!(ProcessorPlan::read_active().expect("leer el plan"), before);
        assert!(!crate::platform::power::recovery_path().unwrap().exists());
    }

    #[test]
    fn managed_modes_keep_their_temperature_boundaries() {
        for (mode, low, high, limit) in [(&COOLING, 62, 66, 70), (&CHILL, 80, 85, 90)] {
            assert_eq!(next_max_state(mode, low - 1, 90), 95);
            assert_eq!(next_max_state(mode, low, 90), 90);
            assert_eq!(next_max_state(mode, high, 90), 90);
            assert_eq!(next_max_state(mode, high + 1, 90), 85);
            assert_eq!(next_max_state(mode, limit - 1, 90), 85);
            assert_eq!(next_max_state(mode, limit, 90), 50);
        }
    }
}
