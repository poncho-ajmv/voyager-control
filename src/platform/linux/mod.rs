//! Servicios de Linux con la misma interfaz que los de Windows.
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub(crate) mod acpi;
pub(crate) mod actions;
pub(crate) mod desktop;
pub(crate) mod gif;
pub(crate) mod gpu;
mod helper;
pub(crate) mod instance;
pub(crate) mod power;
pub(crate) mod raw_input;
mod report;
pub(crate) mod resume;
pub(crate) mod sensors;
mod setup;
mod status;

pub(crate) const STARTUP_LABEL: &str = "Inicio con el sistema";
pub(crate) const NO_STARTUP_LABEL: &str = "No inicia con el sistema";
pub(crate) const APP_TARGET_HINT: &str = "firefox, /ruta/app, /carpeta o https://sitio";
pub(crate) const APP_FILTER: (&str, &str) = ("Aplicaciones y archivos", "*");
/// Se agrega al error de apertura de la barra y el teclado.
pub(crate) const HID_ACCESS_HINT: &str =
    ". Si faltan permisos, instalá el .deb o ejecutá la AppImage con sudo y --setup.";

static TERMINATE: AtomicBool = AtomicBool::new(false);

fn config_root_from(config: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    config
        .filter(|path| path.is_absolute())
        .or_else(|| Some(home?.join(".config")))
}

fn user_config_root() -> Option<PathBuf> {
    let variable = |name| std::env::var_os(name).map(PathBuf::from);
    config_root_from(variable("XDG_CONFIG_HOME"), variable("HOME"))
}

pub(crate) fn config_dir() -> Result<PathBuf, &'static str> {
    Ok(user_config_root()
        .ok_or("No se encontró la carpeta de configuración.")?
        .join("voyager-control"))
}

/// Cierra la app de forma ordenada con SIGTERM, SIGHUP o Ctrl+C, para devolver la barra a su
/// modo normal al cerrar la sesión.
pub(crate) fn watch_termination(wake: impl Fn() + Send + 'static) {
    let _ = ctrlc::set_handler(move || {
        TERMINATE.store(true, Ordering::Relaxed);
        wake();
    });
}

pub(crate) fn termination_requested() -> bool {
    TERMINATE.load(Ordering::Relaxed)
}

/// Atiende las opciones propias de Linux. Devuelve `true` si no hay que seguir.
pub(crate) fn run_command(args: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
    match args.get(1).map(String::as_str) {
        Some("--status") => {
            for (label, value) in status::Status::read(Path::new("/")).rows() {
                println!("{label}: {value}");
            }
        }
        Some("--report") => print!("{}", report::report(Path::new("/"))),
        Some("--setup") => setup::install()?,
        Some("--remove-setup") => setup::remove()?,
        Some(helper::HELPER_ARGUMENT) => helper::serve()?,
        None | Some("--minimized")
            if std::env::var_os("DISPLAY").is_none_or(|value| value.is_empty()) =>
        {
            return Err("La ventana necesita X11 o XWayland. Usá --help en una terminal.".into());
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_follows_the_desktop_standard() {
        let path = |value: &str| Some(PathBuf::from(value));
        assert_eq!(
            config_root_from(path("/cfg"), path("/home/a")),
            path("/cfg")
        );
        assert_eq!(
            config_root_from(path("cfg"), path("/home/a")),
            path("/home/a/.config")
        );
        assert_eq!(
            config_root_from(None, path("/home/a")),
            path("/home/a/.config")
        );
        assert_eq!(config_root_from(None, None), None);
    }
}
