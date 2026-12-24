//! Teclas S desde hidraw y, si el usuario dio acceso, pulsaciones del teclado para Reactiva.
use super::status::text;
use crate::{
    device::{BAR_PRODUCT_ID, KEYBOARD_PRODUCT_ID, VENDOR_ID},
    keyboard::PAUSE_SCAN_CODE,
    platform::input::*,
};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

type InputHandler = Box<dyn Fn(InputEvent) + Send + Sync>;
const RESCAN: Duration = Duration::from_secs(2);
/// `struct input_event` en 64 bits: dos enteros de tiempo, tipo, código y valor.
const EVENT_SIZE: usize = 24;

fn nodes(class: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(class)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
}

fn bar_node(root: &Path) -> Option<PathBuf> {
    let id = format!("HID_ID=0003:{VENDOR_ID:08X}:{BAR_PRODUCT_ID:08X}");
    let node = nodes(&root.join("sys/class/hidraw")).find(|path| {
        text(&path.join("device/uevent"))
            .is_some_and(|info| info.lines().any(|line| line.eq_ignore_ascii_case(&id)))
    })?;
    Some(root.join("dev").join(node.file_name()?))
}

fn keyboard_nodes(root: &Path) -> Vec<PathBuf> {
    let hex = |path: PathBuf| u16::from_str_radix(&text(&path)?, 16).ok();
    nodes(&root.join("sys/class/input"))
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("event"))
                && hex(path.join("device/id/vendor")) == Some(VENDOR_ID)
                && hex(path.join("device/id/product")) == Some(KEYBOARD_PRODUCT_ID)
        })
        .filter_map(|path| Some(root.join("dev/input").join(path.file_name()?)))
        .collect()
}

fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
}

/// Mismo índice que entrega Windows: el dato 0 está después del ID y de un byte de encabezado.
fn bar_values(report: &[u8]) -> Option<Vec<HidControlValue>> {
    let (&id, rest) = report.split_first()?;
    if id != 1 {
        return None;
    }
    let values = rest.iter().skip(1).zip(0..);
    Some(
        values
            .map(|(&value, data_index)| HidControlValue {
                data_index,
                raw_value: u32::from(value),
            })
            .collect(),
    )
}

/// Traduce el código de Linux al código físico que usa el mapa del teclado.
fn scan_code(code: u16) -> Option<(u16, bool)> {
    Some(match code {
        1..=88 => (code, false),
        97 => (0x1D, true),
        99 => (0x37, true),
        100 => (0x38, true),
        102 => (0x47, true),
        103 => (0x48, true),
        104 => (0x49, true),
        105 => (0x4B, true),
        106 => (0x4D, true),
        107 => (0x4F, true),
        108 => (0x50, true),
        109 => (0x51, true),
        110 => (0x52, true),
        111 => (0x53, true),
        119 => (PAUSE_SCAN_CODE, false),
        125 => (0x5B, true),
        127 => (0x5D, true),
        _ => return None,
    })
}

fn key_press(event: &[u8]) -> Option<(u16, bool)> {
    let field = |start: usize| {
        Some(u16::from_ne_bytes(
            event.get(start..start + 2)?.try_into().ok()?,
        ))
    };
    let value = i32::from_ne_bytes(event.get(20..24)?.try_into().ok()?);
    // Tipo 1 es tecla; el valor 1 es la pulsación y 2 la repetición.
    (field(16)? == 1 && value == 1)
        .then(|| scan_code(field(18)?))
        .flatten()
}

/// Lee todo lo pendiente. Devuelve `false` si el dispositivo se desconectó.
fn drain(file: &mut File, mut handle: impl FnMut(&[u8])) -> bool {
    let mut buffer = [0_u8; EVENT_SIZE * 64];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => return false,
            Ok(count) => handle(&buffer[..count]),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return true,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return false,
        }
    }
}

pub(crate) fn raw_keyboard_worker(messages: InputHandler, stop: Arc<AtomicBool>) {
    let root = Path::new("/");
    let mut bar: Option<File> = None;
    let mut previous = Vec::new();
    let mut keyboards: Vec<File> = Vec::new();
    let mut next_scan = Instant::now();
    let mut reported = None;
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= next_scan {
            next_scan = Instant::now() + RESCAN;
            if bar.is_none() {
                previous.clear();
                let (ready, message) = match bar_node(root).map(|path| open(&path)) {
                    Some(Ok(file)) => {
                        bar = Some(file);
                        (true, "Escucha física lista. Probá las teclas S1–S10.")
                    }
                    Some(Err(error)) if error.kind() == io::ErrorKind::PermissionDenied => (
                        false,
                        "Linux no dio acceso a las teclas S. Instalá el .deb o ejecutá la AppImage con sudo y --setup.",
                    ),
                    Some(Err(_)) => (
                        false,
                        "Linux no pudo abrir la escucha física de las teclas S.",
                    ),
                    None => (false, "Linux no encontró la barra de teclas S."),
                };
                if reported != Some(message) {
                    reported = Some(message);
                    messages(InputEvent::Ready(ready, message.to_owned()));
                }
            }
            if keyboards.is_empty() {
                // Sin permiso queda vacío: solo el efecto Reactiva depende de esta lectura.
                keyboards = keyboard_nodes(root)
                    .iter()
                    .filter_map(|path| open(path).ok())
                    .collect();
            }
        }
        let mut polled: Vec<_> = bar
            .iter()
            .chain(&keyboards)
            .map(|file| libc::pollfd {
                fd: file.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        // Con cero descriptores solo espera; el límite permite atender el cierre.
        unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, 100) };
        if let Some(file) = &mut bar
            && !drain(file, |report| {
                let Some(values) = bar_values(report) else {
                    return;
                };
                match decode_bar_press(Some(&previous), &values) {
                    Some(BarInput::Key(index)) => messages(InputEvent::Key(index)),
                    Some(BarInput::PreviousPage) => messages(InputEvent::Arrow(false)),
                    Some(BarInput::NextPage) => messages(InputEvent::Arrow(true)),
                    None => {}
                }
                previous = values;
            })
        {
            bar = None;
        }
        keyboards.retain_mut(|file| {
            drain(file, |events| {
                for (code, extended) in events
                    .as_chunks::<EVENT_SIZE>()
                    .0
                    .iter()
                    .filter_map(|event| key_press(event))
                {
                    messages(InputEvent::KeyboardPress(code, extended));
                }
            })
        });
    }
}

/// El lector revisa la señal de cierre cada 100 ms.
pub(crate) fn stop_raw_keyboard_listener() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_reports_captured_from_the_real_bar() {
        // Informes guardados por la app de Windows en la Voyager: reposo y S2.
        let idle = [1, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut pressed = idle;
        pressed[6] = 1;
        let idle = bar_values(&idle).unwrap();
        let pressed = bar_values(&pressed).unwrap();
        assert_eq!(
            decode_bar_press(Some(&idle), &pressed),
            Some(BarInput::Key(1))
        );
        assert_eq!(
            decode_bar_press(Some(&[]), &pressed),
            Some(BarInput::Key(1))
        );
        assert_eq!(decode_bar_press(Some(&pressed), &pressed), None);
        assert_eq!(decode_bar_press(Some(&pressed), &idle), None);
        assert!(bar_values(&[2, 0, 7]).is_none());
    }

    #[test]
    fn keyboard_events_use_the_physical_key_map() {
        let event = |kind: u16, code: u16, value: i32| {
            let mut event = [0_u8; EVENT_SIZE];
            event[16..18].copy_from_slice(&kind.to_ne_bytes());
            event[18..20].copy_from_slice(&code.to_ne_bytes());
            event[20..].copy_from_slice(&value.to_ne_bytes());
            event
        };
        assert_eq!(key_press(&event(1, 30, 1)), Some((0x1E, false)));
        assert_eq!(key_press(&event(1, 105, 1)), Some((0x4B, true)));
        for ignored in [event(1, 30, 0), event(1, 30, 2), event(4, 30, 1)] {
            assert_eq!(key_press(&ignored), None);
        }
        let mapped = |code| {
            let (code, extended) = scan_code(code).unwrap();
            crate::keyboard::key_index_for_scan_code(code, extended).is_some()
        };
        assert!(
            [
                1, 30, 57, 88, 86, 97, 100, 103, 105, 106, 108, 111, 119, 125
            ]
            .into_iter()
            .all(mapped)
        );
    }
}
