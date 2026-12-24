//! Modo térmico por el proceso con privilegios y temperatura por las zonas de Linux.
use super::{helper, status::text};
use std::{error::Error, path::Path};

pub(crate) const EC_SOURCE: &str = "zona ACPI de Linux";
pub(crate) const ZONES_SOURCE: &str = "Zonas térmicas de Linux (/sys/class/thermal)";

const MODE_REGISTER: u32 = 0x751;
const THERMAL_REGISTER: u32 = 0x43E;

pub(crate) fn read_ec(address: u32) -> Result<[u8; 4], Box<dyn Error>> {
    let value = match address {
        MODE_REGISTER => helper::request("mode")?.parse::<u8>()?,
        THERMAL_REGISTER => ec_celsius(Path::new("/")).ok_or("Linux no informó la zona térmica")?,
        _ => return Err("Registro no disponible en Linux".into()),
    };
    Ok(u32::from(value).to_le_bytes())
}

pub(crate) fn write_ec(address: u32, value: u32) -> Result<(), Box<dyn Error>> {
    if address != MODE_REGISTER {
        return Err("Registro no disponible en Linux".into());
    }
    helper::request(&format!("mode {value}"))?;
    Ok(())
}

/// Zonas como `(nombre, milésimas de °C)`; el nombre es la ruta ACPI cuando existe.
pub(super) fn zones(root: &Path) -> Vec<(String, i32)> {
    let mut zones: Vec<_> = std::fs::read_dir(root.join("sys/class/thermal"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("thermal_zone")
        })
        .filter_map(|entry| {
            let path = entry.path();
            let name = text(&path.join("device/path")).or_else(|| text(&path.join("type")))?;
            Some((name, text(&path.join("temp"))?.parse().ok()?))
        })
        .collect();
    zones.sort();
    zones
}

/// Zona `ECTZ` de la BIOS: publica el mismo registro del EC que lee la app en Windows.
fn ec_celsius(root: &Path) -> Option<u8> {
    let (_, millidegrees) = zones(root)
        .into_iter()
        .find(|(name, _)| name.contains("ECTZ"))?;
    u8::try_from(millidegrees / 1000)
        .ok()
        .filter(|value| *value < 0x80)
}

pub(crate) fn query_thermal_zone_counters() -> Result<String, Box<dyn Error>> {
    let mut csv = "\"Name\",\"Temperature\",\"HighPrecisionTemperature\"\n".to_owned();
    for (name, millidegrees) in zones(Path::new("/")) {
        let kelvin_tenths = f64::from(millidegrees) / 100.0 + 2731.5;
        csv.push_str(&format!("\"{name}\",\"\",\"{kelvin_tenths}\"\n"));
    }
    Ok(csv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_only_the_embedded_controller_zone() {
        let root = std::env::temp_dir().join(format!("voyager-zones-{}", std::process::id()));
        let zone = |index: u8, path: &str, temp: &str| {
            let zone = root.join(format!("sys/class/thermal/thermal_zone{index}"));
            std::fs::create_dir_all(zone.join("device")).unwrap();
            std::fs::write(zone.join("device/path"), path).unwrap();
            std::fs::write(zone.join("temp"), temp).unwrap();
        };
        zone(0, "\\_TZ_.TZ01\n", "20050\n");
        assert_eq!(ec_celsius(&root), None);
        zone(1, "\\_SB_.ECTZ\n", "63050\n");
        assert_eq!(ec_celsius(&root), Some(63));
        std::fs::remove_dir_all(root).unwrap();
    }
}
