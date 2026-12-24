use std::path::{Path, PathBuf};

pub(crate) mod acpi;
pub(crate) mod actions;
pub(crate) mod desktop;
pub(crate) mod gif;
pub(crate) mod gpu;
pub(crate) mod instance;
pub(crate) mod power;
pub(crate) mod raw_input;
pub(crate) mod resume;
pub(crate) mod sensors;

pub(crate) const STARTUP_LABEL: &str = "Inicio con Windows";
pub(crate) const NO_STARTUP_LABEL: &str = "No inicia con Windows";
pub(crate) const APP_TARGET_HINT: &str = r"C:\ruta\app.exe, C:\carpeta o https://sitio";
pub(crate) const APP_FILTER: (&str, &str) = ("Aplicaciones (*.exe;*.lnk)", "*.exe;*.lnk");
/// Windows abre los dispositivos HID sin permisos adicionales.
pub(crate) const HID_ACCESS_HINT: &str = "";

pub(crate) fn config_dir() -> Result<PathBuf, &'static str> {
    config_dir_from(std::env::var_os("APPDATA").as_deref().map(Path::new))
}

fn config_dir_from(root: Option<&Path>) -> Result<PathBuf, &'static str> {
    Ok(root
        .ok_or("No se encontró la carpeta APPDATA")?
        .join("VoyagerControl"))
}

pub(crate) fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn AllocConsole() -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            AllocConsole();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_existing_config_location() {
        let root = Path::new(r"C:\Users\Test User\AppData\Roaming");
        assert_eq!(
            config_dir_from(Some(root)).unwrap(),
            root.join("VoyagerControl")
        );
        assert!(config_dir_from(None).is_err());
    }
}
