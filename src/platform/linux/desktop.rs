//! Inicio automático, diálogos y bandeja del escritorio.
use super::actions::command;
use crate::platform::{WindowRect, WorkArea};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

/// Una ventana oculta ya no aparece en la barra de tareas de X11.
pub(crate) fn set_skip_taskbar(_: &winit::window::Window, _: bool) {}

/// El gestor de ventanas decide la posición y mantiene la ventana dentro del monitor.
pub(crate) fn work_area_for_rect(_: WindowRect) -> Option<WorkArea> {
    None
}

/// Sin un panel que muestre iconos, ocultar la ventana la dejaría inaccesible.
pub(crate) fn tray_available() -> bool {
    // Al iniciar sesión, el panel puede tardar unos segundos en estar listo.
    let wait = std::env::args().any(|arg| arg == "--minimized");
    let deadline = Instant::now() + Duration::from_secs(if wait { 10 } else { 0 });
    loop {
        if tray_host_registered().unwrap_or(false) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn tray_host_registered() -> zbus::Result<bool> {
    let bus = zbus::blocking::Connection::session()?;
    let watcher = "org.kde.StatusNotifierWatcher";
    zbus::blocking::Proxy::new(&bus, watcher, "/StatusNotifierWatcher", watcher)?
        .get_property("IsStatusNotifierHostRegistered")
}

/// Línea `Exec` con las reglas de comillas de los archivos `.desktop`.
pub(crate) fn autostart_entry(exe: &Path, start_in_tray: bool) -> String {
    let mut quoted = String::new();
    for character in exe.display().to_string().chars() {
        match character {
            // La barra se escapa una vez por las comillas y otra por el formato del archivo.
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str(r"\\");
                quoted.push(character);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    let argument = if start_in_tray { " --minimized" } else { "" };
    format!("\"{quoted}\"{argument}")
}

fn autostart_path() -> Option<PathBuf> {
    Some(super::user_config_root()?.join("autostart/voyager-control.desktop"))
}

pub(crate) fn autostart_is_enabled() -> bool {
    autostart_path().is_some_and(|path| path.exists())
}

pub(crate) fn set_autostart(enabled: bool, start_in_tray: bool) -> Result<(), String> {
    let path = autostart_path().ok_or("No se encontró la carpeta de configuración.")?;
    if !enabled {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("No se pudo quitar el inicio automático: {error}"))
            }
            _ => Ok(()),
        };
    }
    // Dentro de la AppImage el ejecutable vive en una carpeta temporal.
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .map_or_else(std::env::current_exe, Ok)
        .map_err(|error| format!("No se pudo ubicar el ejecutable: {error}"))?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Voyager Control\nExec={}\nIcon=voyager-control\nTerminal=false\n",
        autostart_entry(&exe, start_in_tray)
    );
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| crate::profiles::atomic_write(&path, entry.as_bytes()))
        .map_err(|error| format!("No se pudo guardar el inicio automático: {error}"))
}

pub(crate) fn show_error(message: &str) {
    eprintln!("{message}");
    let shown = |program: &str, args: &[&str]| {
        command(program)
            .args(args)
            .stderr(Stdio::null())
            .status()
            .is_ok()
    };
    let _ = shown(
        "zenity",
        &[
            "--error",
            "--no-markup",
            "--title=Voyager Control",
            "--text",
            message,
        ],
    ) || shown(
        "kdialog",
        &["--title", "Voyager Control", "--error", message],
    );
}

/// Usa el diálogo de GNOME (zenity) o de KDE (kdialog). `filter_spec` tiene la forma
/// `descripción\0*.a;*.b`, igual que en Windows.
pub(crate) fn select_file_path(
    filter_spec: &str,
    dialog_title: &str,
    extension: &str,
    save: bool,
) -> Option<PathBuf> {
    let (label, patterns) = filter_spec.split_once('\0').unwrap_or((filter_spec, "*"));
    let patterns = patterns.replace(';', " ");
    let mut zenity = command("zenity");
    zenity
        .args(["--file-selection", "--title", dialog_title])
        .args(["--file-filter", &format!("{label} | {patterns}")]);
    if save {
        zenity.args(["--save", "--confirm-overwrite"]);
    }
    let mut kdialog = command("kdialog");
    kdialog
        .args(["--title", dialog_title])
        .arg(if save {
            "--getsavefilename"
        } else {
            "--getopenfilename"
        })
        .args([".", &format!("{patterns}|{label}")]);
    let output = zenity.output().or_else(|_| kdialog.output());
    let Ok(output) = output else {
        show_error("Instalá zenity o kdialog para elegir archivos, o escribí la ruta.");
        return None;
    };
    let path = String::from_utf8(output.stdout).ok()?;
    let mut path = PathBuf::from(path.trim_end_matches('\n'));
    if !output.status.success() || path.as_os_str().is_empty() {
        return None;
    }
    if save && path.extension().is_none() {
        path.set_extension(extension);
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_entry_escapes_the_executable_path() {
        assert_eq!(
            autostart_entry(Path::new("/home/a b/50% $x.AppImage"), true),
            r#""/home/a b/50%% \\$x.AppImage" --minimized"#
        );
        assert_eq!(
            autostart_entry(Path::new("/usr/bin/v"), false),
            "\"/usr/bin/v\""
        );
    }
}
