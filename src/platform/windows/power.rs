const RECOVERY_MAGIC: &[u8; 6] = b"VCOOL\x01";
const RECOVERY_SIZE: usize = 6 + 16 + 16;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PowerGuid {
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
pub(crate) struct ProcessorPlan {
    scheme: PowerGuid,
    boost_ac: u32,
    boost_dc: u32,
    max_ac: u32,
    max_dc: u32,
}

impl ProcessorPlan {
    /// Lee los valores actuales del plan activo.
    pub(crate) fn read_active() -> Result<Self, String> {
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
    pub(crate) fn apply(&self) -> Result<(), String> {
        write_setting(&self.scheme, &PERF_BOOST_MODE, self.boost_ac, self.boost_dc)?;
        write_setting(&self.scheme, &MAX_PROCESSOR_STATE, self.max_ac, self.max_dc)?;
        activate_scheme(&self.scheme)
    }

    /// Mismo plan con el boost desactivado y el estado máximo indicado.
    pub(crate) fn limited(&self, max_state: u32) -> Self {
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

pub(crate) fn recovery_path() -> Result<std::path::PathBuf, String> {
    crate::app_data_directory()
        .map(|directory| directory.join("enfriamiento.bin"))
        .map_err(|error| error.to_string())
}

/// Guarda el plan original antes de modificarlo, para restaurarlo tras un cierre abrupto.
pub(crate) fn save_recovery(original: &ProcessorPlan) -> Result<(), String> {
    let path = recovery_path()?;
    crate::profiles::atomic_write(&path, &original.encode())
        .map_err(|error| format!("No se pudo guardar la copia del plan de energía: {error}"))
}

pub(crate) fn clear_recovery() {
    if let Ok(path) = recovery_path() {
        let _ = std::fs::remove_file(path);
    }
}

/// Restaura el plan guardado por una sesión anterior que no terminó su modo administrado.
/// Devuelve un mensaje para la barra de estado cuando hubo algo que restaurar.
pub(crate) fn restore_pending_plan() -> Option<String> {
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

#[cfg(test)]
mod tests {
    use super::*;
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
