//! Acciones de las teclas S: multimedia, sesión, captura y aplicaciones.
use std::{
    collections::HashMap,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
};
use zbus::{blocking::Connection, zvariant::Value};

/// Comando sin las bibliotecas propias de la AppImage, que no deben llegar a otros programas.
pub(super) fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    if std::env::var_os("APPDIR").is_some() {
        command.env_remove("LD_LIBRARY_PATH");
    }
    command.stdin(Stdio::null());
    command
}

fn succeeds(program: &str, args: &[&str]) -> bool {
    command(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Inicia el programa sin esperarlo; un hilo recoge su salida para no dejar procesos zombis.
fn start(mut command: Command) -> bool {
    match command.stdout(Stdio::null()).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
            true
        }
        Err(_) => false,
    }
}

pub(crate) fn perform_media_action(action: u8) -> Result<&'static str, String> {
    let (label, done) = match action {
        4 => ("Reproducir / pausar", player("PlayPause")),
        5 => ("Pista siguiente", player("Next")),
        6 => ("Pista anterior", player("Previous")),
        7 => ("Silenciar", volume("toggle")),
        8 => ("Subir volumen", volume("+")),
        9 => ("Bajar volumen", volume("-")),
        _ => return Err("Acción multimedia desconocida".to_owned()),
    };
    if done {
        Ok(label)
    } else if action <= 6 {
        Err("No hay un reproductor abierto que Linux pueda controlar.".to_owned())
    } else {
        Err("Linux no pudo cambiar el volumen.".to_owned())
    }
}

fn volume(change: &str) -> bool {
    if change == "toggle" {
        return succeeds("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
            || succeeds("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
    }
    let sink = "@DEFAULT_AUDIO_SINK@";
    succeeds(
        "wpctl",
        &["set-volume", "-l", "1.0", sink, &format!("2%{change}")],
    ) || succeeds(
        "pactl",
        &["set-sink-volume", "@DEFAULT_SINK@", &format!("{change}2%")],
    )
}

/// Envía la orden al reproductor activo o, si ninguno suena, al primero disponible.
fn player(method: &str) -> bool {
    const PATH: &str = "/org/mpris/MediaPlayer2";
    const INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
    let Ok(bus) = Connection::session() else {
        return false;
    };
    let Ok(reply) = bus.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "ListNames",
        &(),
    ) else {
        return false;
    };
    let names: Vec<String> = reply.body().deserialize().unwrap_or_default();
    let players: Vec<_> = names
        .iter()
        .filter(|name| name.starts_with("org.mpris.MediaPlayer2."))
        .collect();
    let playing = players.iter().find(|name| {
        zbus::blocking::Proxy::new(&bus, name.as_str(), PATH, INTERFACE)
            .and_then(|player| player.get_property::<String>("PlaybackStatus"))
            .is_ok_and(|status| status == "Playing")
    });
    let Some(target) = playing.or(players.first()) else {
        return false;
    };
    bus.call_method(Some(target.as_str()), PATH, Some(INTERFACE), method, &())
        .is_ok()
}

pub(crate) fn lock_screen() -> Result<(), String> {
    let session = std::env::var("XDG_SESSION_ID").unwrap_or_default();
    let mut args = vec!["lock-session"];
    if !session.is_empty() {
        args.push(&session);
    }
    if succeeds("loginctl", &args) || succeeds("xdg-screensaver", &["lock"]) {
        Ok(())
    } else {
        Err("Linux no pudo bloquear la pantalla.".to_owned())
    }
}

pub(crate) fn suspend_system() -> Result<(), String> {
    if succeeds("systemctl", &["suspend"]) {
        Ok(())
    } else {
        Err("Linux no pudo suspender el equipo.".to_owned())
    }
}

pub(crate) fn take_screenshot() -> Result<(), String> {
    for (program, args) in [
        ("spectacle", &["--region"][..]),
        ("gnome-screenshot", &["--interactive"]),
        ("xfce4-screenshooter", &["--region"]),
    ] {
        let mut command = command(program);
        command.args(args);
        if start(command) {
            return Ok(());
        }
    }
    portal_screenshot().map_err(|_| "Linux no pudo iniciar la captura de pantalla.".to_owned())
}

fn portal_screenshot() -> zbus::Result<()> {
    // El portal cancela la captura si se cierra la conexión que la pidió.
    static BUS: Mutex<Option<Connection>> = Mutex::new(None);
    let bus = Connection::session()?;
    let options = HashMap::from([("interactive", Value::from(true))]);
    bus.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Screenshot"),
        "Screenshot",
        &("", options),
    )?;
    if let Ok(mut held) = BUS.lock() {
        *held = Some(bus);
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
enum Target {
    /// Acceso directo `.desktop`.
    Entry,
    Program,
    /// Archivo, carpeta o sitio: lo abre la aplicación predeterminada.
    Document,
}

fn target_kind(target: &str, search_path: &str) -> Target {
    let executable = |path: &Path| {
        path.metadata()
            .is_ok_and(|data| data.is_file() && data.permissions().mode() & 0o111 != 0)
    };
    if target.ends_with(".desktop") {
        Target::Entry
    } else if target.contains('/') {
        if executable(Path::new(target)) {
            Target::Program
        } else {
            Target::Document
        }
    } else if std::env::split_paths(search_path).any(|dir| executable(&dir.join(target))) {
        Target::Program
    } else {
        Target::Document
    }
}

pub(crate) fn launch_application(path: &str) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("Elegí una aplicación para esta tecla S.".to_owned());
    }
    let search_path = std::env::var("PATH").unwrap_or_default();
    let started = match target_kind(path, &search_path) {
        Target::Entry => {
            succeeds("gio", &["launch", path]) || {
                let name = Path::new(path).file_stem().and_then(|name| name.to_str());
                name.is_some_and(|name| succeeds("gtk-launch", &[name]))
            }
        }
        Target::Program => start(command(path)),
        Target::Document => {
            let known = path.contains("://") || path.starts_with("mailto:");
            (known || Path::new(path).exists()) && succeeds("xdg-open", &[path])
        }
    };
    if started {
        Ok(())
    } else {
        Err(format!("Linux no pudo abrir {path}."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_distinguish_programs_shortcuts_and_documents() {
        let path = "/usr/bin:/bin";
        assert_eq!(target_kind("sh", path), Target::Program);
        assert_eq!(target_kind("/bin/sh", path), Target::Program);
        assert_eq!(
            target_kind("/usr/share/applications/a.desktop", path),
            Target::Entry
        );
        assert_eq!(target_kind("/etc/passwd", path), Target::Document);
        assert_eq!(target_kind("/tmp", path), Target::Document);
        assert_eq!(target_kind("https://example.com", path), Target::Document);
        assert!(launch_application("/no/existe").is_err());
    }
}
