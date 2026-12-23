#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod gpu;
mod gui;
mod i18n;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod keyboard;
#[cfg(windows)]
mod network;
mod profiles;

use profiles::atomic_write as write_atomic;

use std::{
    env,
    error::Error,
    fs, io,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

const VENDOR_ID: u16 = 0x1B1C;
const BAR_PRODUCT_ID: u16 = 0x0D02;
const USAGE_PAGE: u16 = 0x000C;
const USAGE: u16 = 0x0001;
const DISPLAY_WIDTH: u16 = 160;
const DISPLAY_HEIGHT: u16 = 80;
const MODE_REPORT_ID: u8 = 0x03;
const MODE_REPORT_COMMAND: u8 = 0x0A;
const DISPLAY_COLOR_COMMAND: u8 = 0x04;
const DISPLAY_INFO_REPORT_ID: u8 = 0x09;
const KEYBOARD_PRODUCT_ID: u16 = 0x1BD0;
const KEYBOARD_USAGE_PAGE: u16 = 0xFF42;
const KEYBOARD_USAGE: u16 = 0x0001;
const KEYBOARD_PACKET_SIZE: usize = 65;
const KEYBOARD_LED_COUNT: usize = 123;
const IMAGE_REPORT_ID: u8 = 0x02;
const IMAGE_COMMAND: u8 = 0x02;
const REPORT_SIZE: usize = 1024;
const REPORT_HEADER_SIZE: usize = 8;
const MAX_IMAGE_CHUNK: usize = 1008;
const BMP_SIZE: usize = 54 + (DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 3);
const ACPI_DRIVER: &str = r"\\.\ACPIDriver";
const IOCTL_READ_EC: u32 = 0x9C40_A488;
const IOCTL_WRITE_EC: u32 = 0x9C40_A48C;
const PERFORMANCE_MODE_ADDRESS: u32 = 0x751;
const KEY_COUNT: usize = 10;
const PREVIOUS_KEY_COUNT: usize = 8;
const KEY_BINDING_SIZE: usize = 2 + 64;
const KEY_MAP_SIZE: usize = KEY_COUNT * KEY_BINDING_SIZE;
const LCD_PROFILE_MAGIC: &[u8; 5] = b"VLCD\x01";
const LCD_PROFILE_MAGIC_V2: &[u8; 5] = b"VLCD\x02";
const LCD_PROFILE_MAGIC_V3: &[u8; 5] = b"VLCD\x03";
const LCD_PROFILE_MAGIC_V4: &[u8; 5] = b"VLCD\x04";
const LCD_PROFILE_MAGIC_V5: &[u8; 5] = b"VLCD\x05";
const LCD_PROFILE_MAGIC_V6: &[u8; 5] = b"VLCD\x06";
const LCD_PROFILE_MAGIC_V7: &[u8; 5] = b"VLCD\x07";
const LCD_PROFILE_MAGIC_V8: &[u8; 5] = b"VLCD\x08";
const LCD_PROFILE_MAGIC_V9: &[u8; 5] = b"VLCD\x09";
const LCD_GRAPH_MIN_SIZE: [u8; 2] = [88, 44];
const LCD_WIDGET_MIN_SIZE: [u8; 2] = [5, 7];
const WIDGET_PERCENT_MIN: u16 = 100;
const WIDGET_PERCENT_MAX: u16 = 500;
const WIDGET_FLAGS_MASK: u8 = 0b111;
const WIDGET_OPTS_MASK: u8 = 0b111_1111;
const WIDGET_TEXT_LEN: usize = 8;
pub const WIDGET_STYLE_MAX: u8 = 8;

pub const WIDGET_OPT_THRESHOLD: u8 = 0b0000_0001;
pub const WIDGET_OPT_STATS: u8 = 0b0000_0010;
pub const WIDGET_OPT_AUTO: u8 = 0b0000_0100;
pub const WIDGET_OPT_SMOOTH: u8 = 0b0000_1000;
pub const WIDGET_OPT_RANGE_SHIFT: u8 = 4;
pub const WIDGET_OPT_RANGE_MASK: u8 = 0b11 << WIDGET_OPT_RANGE_SHIFT;
const WIDGET_OPT_COMPACT: u8 = 1 << 6;

fn widget_flags(widget: &LcdWidget) -> u8 {
    u8::from(widget.seconds) | (u8::from(widget.option) << 1) | (u8::from(widget.meridiem) << 2)
}
const LCD_PROFILE_MAX_PATH: usize = 4096;
const LCD_MAX_PAGES: usize = 8;
const LCD_MAX_WIDGETS: usize = 6;
const LCD_WIDGET_KIND_MAX: u8 = 26;
const LCD_ROTATE_SECS_RANGE: (u16, u16) = (3, u16::MAX);
const LEGACY_WIDGET_MAX: u8 = 9;
const APP_TARGETS_MAGIC: &[u8; 5] = b"VAPP\x01";
const KEY_EXTRAS_MAGIC: &[u8; 5] = b"VEXT\x02";
const LEGACY_KEY_EXTRAS_MAGIC: &[u8; 5] = b"VEXT\x01";
const KEYBOARD_MAGIC: &[u8; 5] = b"VKEY\x01";
const KEYBOARD_DIRECTION_MAGIC: &[u8; 5] = b"VKEY\x02";
const MAX_EXTRA_STRING: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
struct LcdWidget {
    kind: u8,
    x: u8,
    y: u8,
    scale: u8,
    size_percent: Option<u16>,
    canvas_size: Option<[u8; 2]>,
    seconds: bool,
    option: bool,
    meridiem: bool,
    style: u8,
    opts: u8,
    param: u8,
    text: String,
}

fn default_widget_opts(kind: u8) -> u8 {
    match kind {
        15..=23 | 26 => WIDGET_OPT_THRESHOLD | if kind == 22 { WIDGET_OPT_AUTO } else { 0 },
        _ => 0,
    }
}

impl LcdWidget {
    fn new(kind: u8) -> Self {
        let graph = (15..=26).contains(&kind);
        Self {
            kind,
            x: 50,
            y: 50,
            scale: if graph { 1 } else { 2 },
            size_percent: None,
            canvas_size: None,
            seconds: false,
            option: graph || matches!(kind, 4..=7),
            meridiem: false,
            style: if graph { 1 } else { 0 },
            opts: default_widget_opts(kind),
            param: if kind == 10 {
                crate::gui::zone_param(0)
            } else {
                80
            },
            text: if kind == 13 {
                "VOYAGER".to_owned()
            } else {
                String::new()
            },
        }
    }
}

fn valid_widget_text(text: &str) -> bool {
    text.len() <= WIDGET_TEXT_LEN && text.is_ascii()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LcdPage {
    color: [u8; 3],
    image_path: String,
    widgets: Vec<LcdWidget>,
}

impl Default for LcdPage {
    fn default() -> Self {
        Self {
            color: [246, 190, 0],
            image_path: String::new(),
            widgets: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LcdProfile {
    pages: Vec<LcdPage>,
    rotate: bool,
    rotate_secs: u16,
}

impl Default for LcdProfile {
    fn default() -> Self {
        Self {
            pages: vec![LcdPage::default()],
            rotate: false,
            rotate_secs: 600,
        }
    }
}

fn valid_widget_layout(widget_x: u8, widget_y: u8, widget_scale: u8) -> bool {
    widget_x <= 100 && widget_y <= 100 && (1..=4).contains(&widget_scale)
}

fn valid_size_percent(widget: &LcdWidget) -> bool {
    widget
        .size_percent
        .is_none_or(|percent| (WIDGET_PERCENT_MIN..=WIDGET_PERCENT_MAX).contains(&percent))
}

fn valid_widget_options(widget: &LcdWidget) -> bool {
    widget.opts <= WIDGET_OPTS_MASK
        && (widget.opts & WIDGET_OPT_COMPACT == 0 || matches!(widget.kind, 15..=26))
}

fn widget_minimum_size(kind: u8) -> [u8; 2] {
    if matches!(kind, 15..=26) {
        LCD_GRAPH_MIN_SIZE
    } else {
        LCD_WIDGET_MIN_SIZE
    }
}

fn valid_canvas_size(widget: &LcdWidget) -> bool {
    let Some([width, height]) = widget.canvas_size else {
        return valid_widget_layout(widget.x, widget.y, widget.scale);
    };
    let [min_width, min_height] = widget_minimum_size(widget.kind);
    if !(min_width..=DISPLAY_WIDTH as u8).contains(&width)
        || !(min_height..=DISPLAY_HEIGHT as u8).contains(&height)
        || !(1..=4).contains(&widget.scale)
    {
        return false;
    }
    if matches!(widget.kind, 15..=26) {
        return widget.x <= 100 && widget.y <= 100;
    }
    widget.x <= DISPLAY_WIDTH as u8 - width && widget.y <= DISPLAY_HEIGHT as u8 - height
}

fn valid_page(page: &LcdPage) -> bool {
    page.widgets.len() <= LCD_MAX_WIDGETS
        && page.image_path.len() <= LCD_PROFILE_MAX_PATH
        && page.widgets.iter().all(|widget| {
            (1..=LCD_WIDGET_KIND_MAX).contains(&widget.kind)
                && widget.style <= WIDGET_STYLE_MAX
                && valid_widget_options(widget)
                && widget.param <= 100
                && valid_size_percent(widget)
                && valid_canvas_size(widget)
                && valid_widget_text(&widget.text)
        })
}

#[cfg(windows)]
fn attach_console() {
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

fn should_attach_console(args: &[String]) -> bool {
    args.len() > 1 && !(args.len() == 2 && args[1] == "--minimized")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyBinding {
    action: u8,
    signature_len: u8,
    signature: [u8; 64],
}

const KEYBOARD_GRADIENT: u8 = 10;
const KEYBOARD_AURORA: u8 = 11;
const KEYBOARD_COMET: u8 = 12;
const KEYBOARD_RIPPLE: u8 = 13;
const KEYBOARD_MODE_MAX: u8 = KEYBOARD_RIPPLE;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
enum KeyboardDirection {
    #[default]
    Right,
    Left,
    Down,
    Up,
}

impl KeyboardDirection {
    fn decode(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Right),
            1 => Some(Self::Left),
            2 => Some(Self::Down),
            3 => Some(Self::Up),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyboardSettings {
    mode: u8,
    color: [u8; 3],
    second: [u8; 3],
    brightness: u8,
    speed: u8,
    direction: KeyboardDirection,
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        Self {
            mode: 0,
            color: [255, 255, 255],
            second: [28, 151, 255],
            brightness: 100,
            speed: 100,
            direction: KeyboardDirection::Right,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct KeyExtra {
    color: [u8; 3],
    color_custom: bool,
}

impl Default for KeyBinding {
    fn default() -> Self {
        Self {
            action: 0,
            signature_len: 0,
            signature: [0; 64],
        }
    }
}

/// Código de acción más alto admitido en `keys.bin`. 17 es Enfriamiento y 18 es Chill.
const KEY_ACTION_MAX: u8 = 18;

/// S1–S3 eligen Silencioso, Equilibrado y Extremo; S4 activa Enfriamiento y S5 el perfil Extra.
fn default_key_bindings() -> [KeyBinding; KEY_COUNT] {
    let mut bindings = [KeyBinding::default(); KEY_COUNT];
    bindings[0].action = 1;
    bindings[1].action = 2;
    bindings[2].action = 3;
    bindings[3].action = 17;
    bindings[4].action = 11;
    bindings
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    #[cfg(windows)]
    if should_attach_console(&args) {
        attach_console();
    }
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!(
            "Voyager Control\n\
             Sin argumentos: abrir interfaz gráfica\n\
             --mode quiet|balanced|extreme: seleccionar modo\n\
             --restore-bar-mode: devolver la barra a su modo normal\n\
             --lcd-info: detectar la barra y consultar la resolución\n\
             --thermal: leer la zona térmica EC y compararla con el contador WMI\n\
             --fill-color RRGGBB: pintar la LCD de un color\n\
             --software-mode: mostrar informes HID\n\
             --display-bmp archivo.bmp: enviar imagen 160×80 a la LCD\n\
             --minimized: abrir la interfaz oculta en la bandeja"
        );
        return Ok(());
    }
    let software_mode = args.iter().any(|arg| arg == "--software-mode");
    let restore_bar_mode = args.iter().any(|arg| arg == "--restore-bar-mode");
    let lcd_info = args.iter().any(|arg| arg == "--lcd-info");
    let thermal = args.iter().any(|arg| arg == "--thermal");
    let start_minimized = args.iter().any(|arg| arg == "--minimized");
    let mode_argument = args
        .windows(2)
        .find(|pair| pair[0] == "--mode")
        .map(|pair| pair[1].as_str());
    let image_path = args
        .windows(2)
        .find(|pair| pair[0] == "--display-bmp")
        .map(|pair| pair[1].as_str());
    let fill_color = args
        .windows(2)
        .find(|pair| pair[0] == "--fill-color")
        .map(|pair| pair[1].as_str());

    if args.iter().any(|arg| arg == "--mode") && mode_argument.is_none() {
        return Err("Falta el modo. Usa quiet, balanced o extreme".into());
    }
    if args.iter().any(|arg| arg == "--display-bmp") && image_path.is_none() {
        return Err("Falta el archivo BMP después de --display-bmp".into());
    }
    if args.iter().any(|arg| arg == "--fill-color") && fill_color.is_none() {
        return Err("Falta el color RRGGBB después de --fill-color".into());
    }

    if let Some(mode) = mode_argument {
        set_performance_mode(mode)?;
        return Ok(());
    }

    if thermal {
        return run_thermal_diagnostic();
    }

    if args.len() == 1 || (start_minimized && args.len() == 2) {
        let result = match instance::GuiInstance::acquire(start_minimized) {
            Ok(Some(instance)) => {
                gui::run(start_minimized, instance).map_err(|error| error.to_string())
            }
            Ok(None) => return Ok(()),
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = result {
            gui::show_error(&format!("No se pudo iniciar Voyager Control:\n{error}"));
        }
        return Ok(());
    }

    if !software_mode
        && !restore_bar_mode
        && !lcd_info
        && image_path.is_none()
        && fill_color.is_none()
    {
        return Err("Opción inválida. Usa --help para ver los comandos disponibles.".into());
    }

    let api = hidapi::HidApi::new()?;
    let info = api
        .device_list()
        .find(|device| is_voyager_bar(device))
        .ok_or("No se encontró la barra CORSAIR 1B1C:0D02")?;

    println!(
        "Barra: {}",
        info.product_string().unwrap_or("CORSAIR Stream Deck Bar")
    );
    println!("Uso HID: {:04X}:{:04X}", info.usage_page(), info.usage());

    let device = info.open_device(&api)?;
    let mut display_info = [0_u8; 32];
    display_info[0] = DISPLAY_INFO_REPORT_ID;
    device.get_feature_report(&mut display_info)?;
    let width = u16::from_le_bytes([display_info[1], display_info[2]]);
    let height = u16::from_le_bytes([display_info[3], display_info[4]]);
    println!("LCD reporta {width} × {height}");
    if (width, height) != (DISPLAY_WIDTH, DISPLAY_HEIGHT) {
        return Err("La resolución no coincide con la pantalla 160 × 80 esperada".into());
    }
    if lcd_info {
        return Ok(());
    }
    if restore_bar_mode {
        set_software_mode(&device, false)?;
        println!("Modo normal de la barra restaurado.");
        return Ok(());
    }
    if let Some(color) = fill_color {
        let rgb = parse_hex_color(color)?;
        set_software_mode(&device, true)?;
        let _restore_mode = SoftwareModeGuard(&device);
        fill_display_color(&device, rgb)?;
        println!(
            "Comando de color #{color} enviado a la barra; falta confirmar el resultado en la LCD."
        );
        return Ok(());
    }

    if let Some(path) = image_path {
        let bmp = fs::read(path)?;
        validate_bmp(&bmp)?;
        set_software_mode(&device, true)?;
        let _restore_mode = SoftwareModeGuard(&device);
        display_bmp(&device, &bmp)?;
        println!("Informes de imagen enviados a la barra; falta confirmar el resultado en la LCD.");
    } else if software_mode {
        set_software_mode(&device, true)?;
        let _restore_mode = SoftwareModeGuard(&device);
        let running = Arc::new(AtomicBool::new(true));
        let stop = Arc::clone(&running);
        ctrlc::set_handler(move || stop.store(false, Ordering::Relaxed))?;
        println!("Modo de software activo. Pulsa Ctrl+C para salir.");
        let mut report = [0_u8; 64];
        while running.load(Ordering::Relaxed) {
            let count = device.read_timeout(&mut report, 250)?;
            if count > 0 {
                print!("HID:");
                for byte in &report[..count] {
                    print!(" {byte:02X}");
                }
                println!();
            } else {
                thread::sleep(Duration::from_millis(10));
            }
        }
    }

    Ok(())
}

fn is_voyager_bar(device: &hidapi::DeviceInfo) -> bool {
    device.vendor_id() == VENDOR_ID
        && device.product_id() == BAR_PRODUCT_ID
        && device.usage_page() == USAGE_PAGE
        && device.usage() == USAGE
}

fn key_map_path() -> Result<std::path::PathBuf, Box<dyn Error>> {
    let app_data = env::var_os("APPDATA").ok_or("No se encontró la carpeta APPDATA")?;
    let directory = std::path::PathBuf::from(app_data).join("VoyagerControl");
    fs::create_dir_all(&directory)?;
    Ok(directory.join("keys.bin"))
}

fn app_data_directory() -> Result<std::path::PathBuf, Box<dyn Error>> {
    let app_data = env::var_os("APPDATA").ok_or("No se encontró la carpeta APPDATA")?;
    let directory = std::path::PathBuf::from(app_data).join("VoyagerControl");
    fs::create_dir_all(&directory)?;
    Ok(directory)
}

fn preferences_path() -> Result<std::path::PathBuf, Box<dyn Error>> {
    Ok(app_data_directory()?.join("prefs.bin"))
}

fn profiles_path() -> Result<std::path::PathBuf, Box<dyn Error>> {
    Ok(app_data_directory()?.join("profiles.bin"))
}

fn write_config_payloads(payloads: &[(&std::path::Path, &[u8])]) -> Result<(), String> {
    write_config_payloads_with(payloads, write_atomic)
}

fn write_config_payloads_with(
    payloads: &[(&std::path::Path, &[u8])],
    mut write: impl FnMut(&std::path::Path, &[u8]) -> io::Result<()>,
) -> Result<(), String> {
    let mut backups = Vec::with_capacity(payloads.len());
    for (path, _) in payloads {
        let previous = match fs::read(path) {
            Ok(data) => Some(data),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("No se pudo respaldar {}: {error}", path.display())),
        };
        backups.push(previous);
    }
    for (index, (path, data)) in payloads.iter().enumerate() {
        if let Err(error) = write(path, data) {
            let mut errors = vec![format!(
                "No se pudo aplicar el perfil en {}: {error}",
                path.display()
            )];
            for (rollback_index, (rollback_path, _)) in payloads[..index].iter().enumerate() {
                let rollback = match &backups[rollback_index] {
                    Some(previous) => write(rollback_path, previous),
                    None => match fs::remove_file(rollback_path) {
                        Ok(()) => Ok(()),
                        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                        Err(error) => Err(error),
                    },
                };
                if let Err(rollback_error) = rollback {
                    errors.push(format!(
                        "Tampoco se pudo restaurar {}: {rollback_error}",
                        rollback_path.display()
                    ));
                }
            }
            return Err(errors.join(". "));
        }
    }
    Ok(())
}

fn restore_profile_configs(snapshot: &crate::profiles::ProfileSnapshot) -> Result<(), String> {
    write_config_payloads(&[
        (
            &key_map_path().map_err(|error| error.to_string())?,
            &snapshot.keys,
        ),
        (
            &app_targets_path().map_err(|error| error.to_string())?,
            &snapshot.apps,
        ),
        (
            &key_extras_path().map_err(|error| error.to_string())?,
            &snapshot.extras,
        ),
        (
            &lcd_profile_path().map_err(|error| error.to_string())?,
            &snapshot.screen,
        ),
        (
            &keyboard_color_path().map_err(|error| error.to_string())?,
            &snapshot.keyboard,
        ),
    ])
}

fn lcd_profile_path() -> Result<std::path::PathBuf, Box<dyn Error>> {
    let app_data = env::var_os("APPDATA").ok_or("No se encontró la carpeta APPDATA")?;
    let directory = std::path::PathBuf::from(app_data).join("VoyagerControl");
    fs::create_dir_all(&directory)?;
    Ok(directory.join("screen.bin"))
}

fn app_targets_path() -> Result<std::path::PathBuf, Box<dyn Error>> {
    let app_data = env::var_os("APPDATA").ok_or("No se encontró la carpeta APPDATA")?;
    let directory = std::path::PathBuf::from(app_data).join("VoyagerControl");
    fs::create_dir_all(&directory)?;
    Ok(directory.join("apps.bin"))
}

fn keyboard_color_path() -> Result<std::path::PathBuf, Box<dyn Error>> {
    let app_data = env::var_os("APPDATA").ok_or("No se encontró la carpeta APPDATA")?;
    let directory = std::path::PathBuf::from(app_data).join("VoyagerControl");
    fs::create_dir_all(&directory)?;
    Ok(directory.join("keyboard.bin"))
}

fn load_keyboard_settings() -> Option<KeyboardSettings> {
    decode_keyboard_settings(&fs::read(keyboard_color_path().ok()?).ok()?)
}

fn encode_keyboard_settings(settings: &KeyboardSettings) -> Vec<u8> {
    let extended = settings.direction != KeyboardDirection::Right || settings.mode > 9;
    let mut data = if extended {
        KEYBOARD_DIRECTION_MAGIC
    } else {
        KEYBOARD_MAGIC
    }
    .to_vec();
    data.push(settings.mode);
    data.extend_from_slice(&settings.color);
    data.extend_from_slice(&settings.second);
    data.push(settings.brightness);
    data.push(settings.speed);
    if extended {
        data.push(settings.direction as u8);
    }
    data
}

fn decode_keyboard_settings(data: &[u8]) -> Option<KeyboardSettings> {
    if data.len() == 3 {
        return Some(KeyboardSettings {
            color: [data[0], data[1], data[2]],
            ..KeyboardSettings::default()
        });
    }
    let direction = match data.len() {
        14 if data.starts_with(KEYBOARD_MAGIC) && data[5] <= 9 => KeyboardDirection::Right,
        15 if data.starts_with(KEYBOARD_DIRECTION_MAGIC) => KeyboardDirection::decode(data[14])?,
        _ => return None,
    };
    let settings = KeyboardSettings {
        mode: data[5],
        color: [data[6], data[7], data[8]],
        second: [data[9], data[10], data[11]],
        brightness: data[12].min(100),
        speed: keyboard_speed_percent(data[13]),
        direction,
    };
    (settings.mode <= KEYBOARD_MODE_MAX).then_some(settings)
}

fn keyboard_speed_percent(raw: u8) -> u8 {
    // 0/1/2 son los antiguos Lento/Normal/Rápido; los porcentajes siempre son >= 10.
    match raw {
        0 => 50,
        1 => 100,
        2 => 200,
        3..=9 => 100,
        other => other.min(200),
    }
}

fn load_app_targets() -> Result<[String; KEY_COUNT], Box<dyn Error>> {
    let data = match fs::read(app_targets_path()?) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(std::array::from_fn(|_| String::new()));
        }
        Err(error) => return Err(error.into()),
    };
    decode_app_targets(&data).map_err(Into::into)
}

fn encode_app_targets(targets: &[String; KEY_COUNT]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut data = APP_TARGETS_MAGIC.to_vec();
    for target in targets {
        let bytes = target.as_bytes();
        if bytes.len() > LCD_PROFILE_MAX_PATH {
            return Err("La ruta de aplicación supera los 4096 bytes".into());
        }
        data.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        data.extend_from_slice(bytes);
    }
    Ok(data)
}

fn decode_app_targets(data: &[u8]) -> Result<[String; KEY_COUNT], String> {
    if data.len() < APP_TARGETS_MAGIC.len() || &data[..5] != APP_TARGETS_MAGIC {
        return Err("Las rutas de aplicaciones guardadas están dañadas".to_owned());
    }
    let mut cursor = APP_TARGETS_MAGIC.len();
    let mut targets = std::array::from_fn(|_| String::new());
    for target in &mut targets {
        let length_bytes = data
            .get(cursor..cursor + 2)
            .ok_or_else(|| "Las rutas de aplicaciones guardadas están incompletas".to_owned())?;
        let length = u16::from_le_bytes([length_bytes[0], length_bytes[1]]) as usize;
        cursor += 2;
        if length > LCD_PROFILE_MAX_PATH {
            return Err("Una ruta de aplicación supera el límite permitido".to_owned());
        }
        let path = data
            .get(cursor..cursor + length)
            .ok_or_else(|| "Una ruta de aplicación está incompleta".to_owned())?;
        *target = String::from_utf8(path.to_vec())
            .map_err(|_| "Una ruta de aplicación no es UTF-8".to_owned())?;
        cursor += length;
    }
    if cursor != data.len() {
        return Err("Las rutas de aplicaciones guardadas tienen datos extra".to_owned());
    }
    Ok(targets)
}

fn key_extras_path() -> Result<std::path::PathBuf, Box<dyn Error>> {
    let app_data = env::var_os("APPDATA").ok_or("No se encontró la carpeta APPDATA")?;
    let directory = std::path::PathBuf::from(app_data).join("VoyagerControl");
    fs::create_dir_all(&directory)?;
    Ok(directory.join("keys.extra"))
}

fn read_extra_u8(data: &[u8], cursor: &mut usize) -> Result<u8, String> {
    let value = *data
        .get(*cursor)
        .ok_or_else(|| "Los datos de acciones están incompletos".to_owned())?;
    *cursor += 1;
    Ok(value)
}

fn read_extra_u16(data: &[u8], cursor: &mut usize) -> Result<u16, String> {
    let bytes = data
        .get(*cursor..*cursor + 2)
        .ok_or_else(|| "Los datos de acciones están incompletos".to_owned())?;
    *cursor += 2;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_extra_u32(data: &[u8], cursor: &mut usize) -> Result<u32, String> {
    let bytes = data
        .get(*cursor..*cursor + 4)
        .ok_or_else(|| "Los datos de acciones están incompletos".to_owned())?;
    *cursor += 4;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_extra_string(data: &[u8], cursor: &mut usize) -> Result<String, String> {
    let length = usize::from(read_extra_u16(data, cursor)?);
    if length > MAX_EXTRA_STRING {
        return Err("Un texto de acción supera el límite permitido".to_owned());
    }
    let bytes = data
        .get(*cursor..*cursor + length)
        .ok_or_else(|| "Un texto de acción está incompleto".to_owned())?;
    *cursor += length;
    String::from_utf8(bytes.to_vec())
        .map_err(|_| "Un texto de acción no es UTF-8 válido".to_owned())
}

fn encode_key_extras(extras: &[KeyExtra; KEY_COUNT]) -> Result<Vec<u8>, String> {
    let mut data = KEY_EXTRAS_MAGIC.to_vec();
    for extra in extras {
        data.extend_from_slice(&extra.color);
        data.push(u8::from(extra.color_custom));
    }
    Ok(data)
}

fn decode_key_extras(data: &[u8]) -> Result<[KeyExtra; KEY_COUNT], String> {
    let legacy = data.starts_with(LEGACY_KEY_EXTRAS_MAGIC);
    let header = if legacy {
        LEGACY_KEY_EXTRAS_MAGIC
    } else if data.starts_with(KEY_EXTRAS_MAGIC) {
        KEY_EXTRAS_MAGIC
    } else {
        return Err("Los datos de acciones avanzadas están dañados".to_owned());
    };
    let mut cursor = header.len();
    let mut extras = std::array::from_fn(|_| KeyExtra::default());
    for extra in &mut extras {
        extra.color = [
            read_extra_u8(data, &mut cursor)?,
            read_extra_u8(data, &mut cursor)?,
            read_extra_u8(data, &mut cursor)?,
        ];
        extra.color_custom = read_extra_u8(data, &mut cursor)? != 0;
        if legacy {
            read_extra_u8(data, &mut cursor)?;
            read_extra_string(data, &mut cursor)?;
            read_extra_string(data, &mut cursor)?;
            read_extra_u32(data, &mut cursor)?;
            read_extra_string(data, &mut cursor)?;
            // Perfil completo del formato anterior: ya no existe, solo se descarta.
            read_extra_u8(data, &mut cursor)?;
            read_extra_u8(data, &mut cursor)?;
            for _ in 0..7 {
                read_extra_u8(data, &mut cursor)?;
            }
            read_extra_string(data, &mut cursor)?;
            read_extra_string(data, &mut cursor)?;
        }
    }
    if cursor != data.len() {
        return Err("Los datos de acciones avanzadas tienen contenido extra".to_owned());
    }
    Ok(extras)
}

fn load_key_extras() -> Result<[KeyExtra; KEY_COUNT], Box<dyn Error>> {
    let data = match fs::read(key_extras_path()?) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(std::array::from_fn(|_| KeyExtra::default()));
        }
        Err(error) => return Err(error.into()),
    };
    decode_key_extras(&data).map_err(Into::into)
}

fn load_lcd_profile() -> Result<Option<LcdProfile>, Box<dyn Error>> {
    let path = lcd_profile_path()?;
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    decode_lcd_profile(&data).map(Some).map_err(Into::into)
}

fn encode_lcd_profile(profile: &LcdProfile) -> Result<Vec<u8>, String> {
    if profile.pages.is_empty() {
        return Err("El perfil LCD no tiene páginas".to_owned());
    }
    if profile.pages.len() > LCD_MAX_PAGES {
        return Err(format!(
            "El perfil LCD admite hasta {LCD_MAX_PAGES} páginas"
        ));
    }
    if !(LCD_ROTATE_SECS_RANGE.0..=LCD_ROTATE_SECS_RANGE.1).contains(&profile.rotate_secs) {
        return Err(format!(
            "La rotación debe estar entre {} y {} segundos",
            LCD_ROTATE_SECS_RANGE.0, LCD_ROTATE_SECS_RANGE.1
        ));
    }
    for page in &profile.pages {
        if !valid_page(page) {
            return Err("Una página tiene widgets o imagen no válidos".to_owned());
        }
    }
    let mut data = Vec::new();
    let with_canvas_size = profile
        .pages
        .iter()
        .flat_map(|page| &page.widgets)
        .any(|widget| widget.canvas_size.is_some());
    let with_size_percent = with_canvas_size
        || profile
            .pages
            .iter()
            .flat_map(|page| &page.widgets)
            .any(|widget| widget.size_percent.is_some());
    data.extend_from_slice(if with_canvas_size {
        LCD_PROFILE_MAGIC_V9
    } else if with_size_percent {
        LCD_PROFILE_MAGIC_V8
    } else {
        LCD_PROFILE_MAGIC_V7
    });
    data.push(profile.pages.len() as u8);
    data.push(u8::from(profile.rotate));
    data.extend_from_slice(&profile.rotate_secs.to_le_bytes());
    for page in &profile.pages {
        data.extend_from_slice(&page.color);
        data.push(page.widgets.len() as u8);
        for widget in &page.widgets {
            data.extend_from_slice(&[widget.kind, widget.x, widget.y, widget.scale]);
            data.push(widget_flags(widget));
            data.push(widget.style);
            data.push(widget.opts);
            data.push(widget.param);
            let mut text = [0_u8; WIDGET_TEXT_LEN];
            text[..widget.text.len()].copy_from_slice(widget.text.as_bytes());
            data.extend_from_slice(&text);
            if with_size_percent {
                data.extend_from_slice(&widget.size_percent.unwrap_or(0).to_le_bytes());
            }
            if with_canvas_size {
                data.extend_from_slice(&widget.canvas_size.unwrap_or([0, 0]));
            }
        }
        data.extend_from_slice(&(page.image_path.len() as u32).to_le_bytes());
        data.extend_from_slice(page.image_path.as_bytes());
    }
    Ok(data)
}

fn decode_lcd_profile(data: &[u8]) -> Result<LcdProfile, String> {
    if data.len() < 13 {
        return Err("El perfil LCD está dañado o pertenece a otra versión".to_owned());
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V9 {
        return decode_lcd_profile_pages(data, true, false, true, true, true, true);
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V8 {
        return decode_lcd_profile_pages(data, true, false, true, true, true, false);
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V7 {
        return decode_lcd_profile_pages(data, true, false, true, true, false, false);
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V6 {
        return decode_lcd_profile_pages(data, true, false, true, false, false, false);
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V5 {
        return decode_lcd_profile_pages(data, true, false, false, false, false, false);
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V4 {
        return decode_lcd_profile_pages(data, true, true, false, false, false, false);
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V3 {
        return decode_lcd_profile_pages(data, false, false, false, false, false, false);
    }
    if &data[..5] == LCD_PROFILE_MAGIC_V2 {
        if data.len() < 16 {
            return Err("El perfil LCD está dañado o pertenece a otra versión".to_owned());
        }
        let widget = data[5];
        if widget > LEGACY_WIDGET_MAX {
            return Err("El widget guardado no es válido".to_owned());
        }
        let color = [data[6], data[7], data[8]];
        let widget_x = data[9];
        let widget_y = data[10];
        let widget_scale = data[11];
        if !valid_widget_layout(widget_x, widget_y, widget_scale) {
            return Err("La posición guardada del widget no es válida".to_owned());
        }
        let path_len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        if path_len > LCD_PROFILE_MAX_PATH || data.len() != 16 + path_len {
            return Err("La ruta guardada en el perfil LCD está dañada".to_owned());
        }
        let image_path = String::from_utf8(data[16..].to_vec())
            .map_err(|_| "La ruta guardada en el perfil LCD no es UTF-8".to_owned())?;
        return Ok(LcdProfile {
            pages: vec![legacy_lcd_page(
                widget,
                widget_x,
                widget_y,
                widget_scale,
                color,
                image_path,
            )],
            rotate: false,
            rotate_secs: LcdProfile::default().rotate_secs,
        });
    }
    if &data[..5] != LCD_PROFILE_MAGIC {
        return Err("El perfil LCD está dañado o pertenece a otra versión".to_owned());
    }
    let widget = data[5];
    if widget > LEGACY_WIDGET_MAX {
        return Err("El widget guardado no es válido".to_owned());
    }
    let color = [data[6], data[7], data[8]];
    let path_len = u32::from_le_bytes(data[9..13].try_into().unwrap()) as usize;
    if path_len > LCD_PROFILE_MAX_PATH || data.len() != 13 + path_len {
        return Err("La ruta guardada en el perfil LCD está dañada".to_owned());
    }
    let image_path = String::from_utf8(data[13..].to_vec())
        .map_err(|_| "La ruta guardada en el perfil LCD no es UTF-8".to_owned())?;
    Ok(LcdProfile {
        pages: vec![legacy_lcd_page(widget, 50, 50, 2, color, image_path)],
        rotate: false,
        rotate_secs: LcdProfile::default().rotate_secs,
    })
}

fn decode_lcd_profile_pages(
    data: &[u8],
    with_options: bool,
    legacy_meridiem: bool,
    with_style: bool,
    with_extras: bool,
    with_size_percent: bool,
    with_canvas_size: bool,
) -> Result<LcdProfile, String> {
    let mut cursor = 5;
    let page_count = take_bytes(data, &mut cursor, 1)?[0] as usize;
    if page_count == 0 || page_count > LCD_MAX_PAGES {
        return Err("El perfil LCD tiene un número de páginas no válido".to_owned());
    }
    let rotate = take_bytes(data, &mut cursor, 1)?[0];
    if rotate > 1 {
        return Err("El estado de rotación del perfil LCD no es válido".to_owned());
    }
    let rotate_secs = u16::from_le_bytes(
        take_bytes(data, &mut cursor, 2)?
            .try_into()
            .expect("dos bytes de rotación"),
    );
    if !(LCD_ROTATE_SECS_RANGE.0..=LCD_ROTATE_SECS_RANGE.1).contains(&rotate_secs) {
        return Err("Los segundos de rotación del perfil LCD no son válidos".to_owned());
    }
    let mut pages = Vec::with_capacity(page_count);
    for _ in 0..page_count {
        let color_bytes = take_bytes(data, &mut cursor, 3)?;
        let color = [color_bytes[0], color_bytes[1], color_bytes[2]];
        let widget_count = take_bytes(data, &mut cursor, 1)?[0] as usize;
        if widget_count > LCD_MAX_WIDGETS {
            return Err("Una página del perfil LCD tiene demasiados widgets".to_owned());
        }
        let mut widgets = Vec::with_capacity(widget_count);
        for _ in 0..widget_count {
            let size = if with_options { 5 } else { 4 };
            let raw = take_bytes(data, &mut cursor, size)?;
            let mut widget = LcdWidget::new(raw[0]);
            widget.x = raw[1];
            widget.y = raw[2];
            widget.scale = raw[3];
            if with_options {
                let flags = raw[4];
                if flags > WIDGET_FLAGS_MASK {
                    return Err("Un widget del perfil LCD tiene opciones no válidas".to_owned());
                }
                widget.seconds = flags & 1 == 1;
                widget.option = flags & 2 == 2;
                widget.meridiem = if legacy_meridiem {
                    widget.option && matches!(widget.kind, 1 | 2)
                } else {
                    flags & 4 == 4
                };
            }
            if with_style {
                widget.style = take_bytes(data, &mut cursor, 1)?[0];
                if with_extras {
                    widget.opts = take_bytes(data, &mut cursor, 1)?[0];
                    widget.param = take_bytes(data, &mut cursor, 1)?[0];
                }
                let text = take_bytes(data, &mut cursor, WIDGET_TEXT_LEN)?;
                let end = text
                    .iter()
                    .position(|&byte| byte == 0)
                    .unwrap_or(text.len());
                widget.text = String::from_utf8(text[..end].to_vec())
                    .map_err(|_| "El texto de un widget del perfil LCD no es válido".to_owned())?;
            }
            if with_size_percent {
                let raw = take_bytes(data, &mut cursor, 2)?;
                let percent = u16::from_le_bytes([raw[0], raw[1]]);
                widget.size_percent = (percent != 0).then_some(percent);
            }
            if with_canvas_size {
                let raw = take_bytes(data, &mut cursor, 2)?;
                let size = [raw[0], raw[1]];
                widget.canvas_size = (size != [0, 0]).then_some(size);
            }
            if !(1..=LCD_WIDGET_KIND_MAX).contains(&widget.kind)
                || widget.style > WIDGET_STYLE_MAX
                || !valid_widget_options(&widget)
                || widget.param > 100
                || !valid_size_percent(&widget)
                || !valid_canvas_size(&widget)
                || !valid_widget_text(&widget.text)
            {
                return Err("Un widget del perfil LCD no es válido".to_owned());
            }
            widgets.push(widget);
        }
        let path_len = u32::from_le_bytes(
            take_bytes(data, &mut cursor, 4)?
                .try_into()
                .expect("cuatro bytes de longitud"),
        ) as usize;
        if path_len > LCD_PROFILE_MAX_PATH {
            return Err("La ruta guardada en el perfil LCD está dañada".to_owned());
        }
        let image_path = String::from_utf8(take_bytes(data, &mut cursor, path_len)?.to_vec())
            .map_err(|_| "La ruta guardada en el perfil LCD no es UTF-8".to_owned())?;
        pages.push(LcdPage {
            color,
            image_path,
            widgets,
        });
    }
    if cursor != data.len() {
        return Err("El perfil LCD tiene contenido extra".to_owned());
    }
    Ok(LcdProfile {
        pages,
        rotate: rotate == 1,
        rotate_secs,
    })
}

fn take_bytes<'data>(
    data: &'data [u8],
    cursor: &mut usize,
    count: usize,
) -> Result<&'data [u8], String> {
    let end = cursor
        .checked_add(count)
        .ok_or_else(|| "El perfil LCD está dañado".to_owned())?;
    let slice = data
        .get(*cursor..end)
        .ok_or_else(|| "El perfil LCD está dañado o incompleto".to_owned())?;
    *cursor = end;
    Ok(slice)
}

fn legacy_lcd_page(
    widget: u8,
    x: u8,
    y: u8,
    scale: u8,
    color: [u8; 3],
    image_path: String,
) -> LcdPage {
    let widget_at = |kind: u8, y: u8| {
        let mut widget = LcdWidget::new(kind);
        widget.x = x;
        widget.y = y;
        widget.scale = scale;
        widget
    };
    let top = y.saturating_sub(20).max(10);
    let bottom = y.saturating_add(20).min(90);
    let widgets = match widget {
        1 => vec![widget_at(1, y)],
        2 => vec![widget_at(4, y)],
        3 => vec![widget_at(1, top), widget_at(4, bottom)],
        4 => vec![widget_at(5, y)],
        5 => vec![widget_at(6, y)],
        6 => vec![widget_at(2, y)],
        7 => vec![widget_at(3, top), widget_at(1, bottom)],
        8 => vec![widget_at(4, top), widget_at(5, bottom)],
        9 => vec![widget_at(7, y)],
        _ => Vec::new(),
    };
    LcdPage {
        color,
        image_path,
        widgets,
    }
}

fn load_key_bindings() -> Result<[KeyBinding; KEY_COUNT], Box<dyn Error>> {
    let path = key_map_path()?;
    let data = match fs::read(&path) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(default_key_bindings());
        }
        Err(error) => return Err(error.into()),
    };
    Ok(decode_key_bindings(&data)?)
}

fn decode_key_bindings(data: &[u8]) -> Result<[KeyBinding; KEY_COUNT], String> {
    if data.len() == PREVIOUS_KEY_COUNT * KEY_BINDING_SIZE {
        let mut expanded = encode_key_bindings(&default_key_bindings());
        expanded[..data.len()].copy_from_slice(data);
        return decode_key_bindings(&expanded);
    }
    if data.len() == 3 * 65 {
        let mut bindings = default_key_bindings();
        for (index, binding) in bindings.iter_mut().take(3).enumerate() {
            let start = index * 65;
            let signature_len = data[start];
            if (2..=64).contains(&signature_len) {
                binding.signature_len = signature_len;
                binding.signature[..usize::from(signature_len)]
                    .copy_from_slice(&data[start + 1..start + 1 + usize::from(signature_len)]);
            }
        }
        return Ok(bindings);
    }
    if data.len() != KEY_MAP_SIZE {
        return Err("El mapa está dañado; vuelve a configurar las asignaciones S1–S10".into());
    }

    let mut bindings = [KeyBinding::default(); KEY_COUNT];
    for (index, binding) in bindings.iter_mut().enumerate() {
        let start = index * KEY_BINDING_SIZE;
        binding.action = data[start];
        if binding.action > KEY_ACTION_MAX {
            return Err(format!("La asignación S{} está dañada", index + 1));
        }
        let signature_len = data[start + 1];
        if signature_len == 0 || (2..=64).contains(&signature_len) {
            binding.signature_len = signature_len;
            binding.signature[..usize::from(signature_len)]
                .copy_from_slice(&data[start + 2..start + 2 + usize::from(signature_len)]);
        }
    }
    Ok(bindings)
}

fn encode_key_bindings(bindings: &[KeyBinding; KEY_COUNT]) -> Vec<u8> {
    let mut data = Vec::with_capacity(KEY_MAP_SIZE);
    for binding in bindings {
        data.push(binding.action);
        data.push(binding.signature_len);
        data.extend_from_slice(&binding.signature);
    }
    data
}

fn save_key_bindings(
    bindings: &[KeyBinding; KEY_COUNT],
) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let path = key_map_path()?;
    write_atomic(&path, &encode_key_bindings(bindings))?;
    Ok(path)
}

fn mode_for_action(action: u8) -> Option<PerformanceMode> {
    match action {
        1 => Some(PerformanceMode::Quiet),
        2 => Some(PerformanceMode::Balanced),
        3 => Some(PerformanceMode::Extreme),
        11 => Some(PerformanceMode::User),
        _ => None,
    }
}

fn perform_media_action(action: u8) -> Result<&'static str, String> {
    #[cfg(windows)]
    {
        let (virtual_key, label) = match action {
            4 => (0xB3, "Reproducir / pausar"),
            5 => (0xB0, "Pista siguiente"),
            6 => (0xB1, "Pista anterior"),
            7 => (0xAD, "Silenciar"),
            8 => (0xAF, "Subir volumen"),
            9 => (0xAE, "Bajar volumen"),
            _ => return Err("Acción multimedia desconocida".to_owned()),
        };
        #[link(name = "user32")]
        unsafe extern "system" {
            fn keybd_event(virtual_key: u8, scan_code: u8, flags: u32, extra_info: usize);
        }
        unsafe {
            keybd_event(virtual_key, 0, 0, 0);
            keybd_event(virtual_key, 0, 2, 0);
        }
        Ok(label)
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        Err("Las acciones multimedia solo están disponibles en Windows".to_owned())
    }
}

fn lock_screen() -> Result<(), String> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn LockWorkStation() -> i32;
        }
        if unsafe { LockWorkStation() } == 0 {
            Err("Windows no pudo bloquear la pantalla.".to_owned())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        Err("Bloquear pantalla solo está disponible en Windows".to_owned())
    }
}

fn suspend_system() -> Result<(), String> {
    #[cfg(windows)]
    {
        #[link(name = "powrprof")]
        unsafe extern "system" {
            fn SetSuspendState(hibernate: i32, force: i32, disable_wake: i32) -> i32;
        }
        if unsafe { SetSuspendState(0, 0, 0) } == 0 {
            Err("Windows no pudo suspender el equipo.".to_owned())
        } else {
            Ok(())
        }
    }
    #[cfg(not(windows))]
    {
        Err("Suspender solo está disponible en Windows".to_owned())
    }
}

fn take_screenshot() -> Result<(), String> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn keybd_event(virtual_key: u8, scan_code: u8, flags: u32, extra_info: usize);
        }
        const KEYEVENTF_KEYUP: u32 = 2;
        const VK_LWIN: u8 = 0x5B;
        const VK_SHIFT: u8 = 0x10;
        const VK_S: u8 = 0x53;
        unsafe {
            keybd_event(VK_LWIN, 0, 0, 0);
            keybd_event(VK_SHIFT, 0, 0, 0);
            keybd_event(VK_S, 0, 0, 0);
            keybd_event(VK_S, 0, KEYEVENTF_KEYUP, 0);
            keybd_event(VK_SHIFT, 0, KEYEVENTF_KEYUP, 0);
            keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, 0);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Captura de pantalla solo está disponible en Windows".to_owned())
    }
}

fn launch_application(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("Elegí una aplicación para esta tecla S.".to_owned());
    }
    #[cfg(windows)]
    {
        use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(
                window: *mut std::ffi::c_void,
                operation: *const u16,
                file: *const u16,
                parameters: *const u16,
                directory: *const u16,
                show_command: i32,
            ) -> *mut std::ffi::c_void;
        }
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let file: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if result as usize <= 32 {
            return Err(format!("Windows no pudo abrir {path}."));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Abrir aplicaciones solo está disponible en Windows".to_owned())
    }
}

fn parse_hex_color(value: &str) -> Result<[u8; 3], Box<dyn Error>> {
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 6 || !value.is_ascii() {
        return Err("El color debe tener formato RRGGBB, por ejemplo 00A0FF".into());
    }
    Ok([
        u8::from_str_radix(&value[0..2], 16)?,
        u8::from_str_radix(&value[2..4], 16)?,
        u8::from_str_radix(&value[4..6], 16)?,
    ])
}

fn fill_display_color(device: &hidapi::HidDevice, rgb: [u8; 3]) -> Result<(), Box<dyn Error>> {
    let mut report = [0_u8; 32];
    report[0] = MODE_REPORT_ID;
    report[1] = DISPLAY_COLOR_COMMAND;
    report[2..5].copy_from_slice(&rgb);
    device.send_feature_report(&report)?;
    Ok(())
}

fn set_performance_mode(name: &str) -> Result<(), Box<dyn Error>> {
    let mode = match name.to_ascii_lowercase().as_str() {
        "quiet" | "silencioso" => PerformanceMode::Quiet,
        "balanced" | "equilibrado" | "normal" => PerformanceMode::Balanced,
        "extreme" | "extremo" | "hard" => PerformanceMode::Extreme,
        _ => return Err("Modo inválido. Usa quiet, balanced o extreme".into()),
    };
    apply_performance_mode(mode)?;
    println!("Modo seleccionado: {mode}.");
    Ok(())
}

fn apply_performance_mode(mode: PerformanceMode) -> Result<(), Box<dyn Error>> {
    apply_performance_mode_with_io(mode, read_performance_mode, |address, value| {
        write_ec(address, value)
    })
}

fn apply_performance_mode_with_io<R, W>(
    mode: PerformanceMode,
    mut read: R,
    mut write: W,
) -> Result<(), Box<dyn Error>>
where
    R: FnMut() -> Result<u32, Box<dyn Error>>,
    W: FnMut(u32, u32) -> Result<(), Box<dyn Error>>,
{
    let previous = read()?;
    if !matches!(previous, 0x00 | 0x80 | 0x10 | 0xA0) {
        return Err(format!("Modo actual desconocido (0x{previous:02X}); no se cambiará").into());
    }
    if previous == mode.value() {
        return Ok(());
    }
    let original_error = match write(PERFORMANCE_MODE_ADDRESS, mode.value()) {
        Ok(()) => match read() {
            Ok(actual) if actual == mode.value() => return Ok(()),
            Ok(actual) => format!(
                "El controlador no confirmó el cambio: pedido {}, leído {}",
                mode,
                PerformanceMode::from_value(actual)
            ),
            Err(error) => format!("No se pudo verificar el cambio de modo: {error}"),
        },
        Err(error) => error.to_string(),
    };
    let restore_result = write(PERFORMANCE_MODE_ADDRESS, previous).and_then(|_| {
        let actual = read()?;
        if actual != previous {
            return Err(format!(
                "El controlador no confirmó la restauración: pedido {}, leído {}",
                PerformanceMode::from_value(previous),
                PerformanceMode::from_value(actual)
            )
            .into());
        }
        Ok(())
    });
    match restore_result {
        Ok(()) => Err(format!("{original_error}; modo previo restaurado y verificado").into()),
        Err(restore_error) => Err(format!(
            "{original_error}; no se pudo restaurar y verificar el modo previo: {restore_error}"
        )
        .into()),
    }
}

static MODEL_VERIFIED: OnceLock<()> = OnceLock::new();

fn ensure_voyager_model() -> Result<(), Box<dyn Error>> {
    if MODEL_VERIFIED.get().is_none() {
        check_voyager_model()?;
        let _ = MODEL_VERIFIED.set(());
    }
    Ok(())
}

#[cfg(windows)]
fn check_voyager_model() -> Result<(), Box<dyn Error>> {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr::null_mut};

    type Hkey = *mut std::ffi::c_void;
    const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002_u32 as isize as Hkey;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            key: Hkey,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            value_type: *mut u32,
            data: *mut std::ffi::c_void,
            data_size: *mut u32,
        ) -> i32;
    }

    let sub_key: Vec<u16> = OsStr::new("HARDWARE\\DESCRIPTION\\System\\BIOS")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new("SystemProductName")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let mut product_name = [0_u16; 128];
    let mut size_bytes = std::mem::size_of_val(&product_name) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub_key.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            product_name.as_mut_ptr().cast(),
            &mut size_bytes,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status).into());
    }
    let chars = (size_bytes as usize / 2)
        .saturating_sub(1)
        .min(product_name.len());
    let product_name = String::from_utf16_lossy(&product_name[..chars]);
    if !product_name.eq_ignore_ascii_case("Voyager a1600") {
        return Err(format!(
            "Se esperaba una Corsair Voyager a1600, pero Windows informa `{product_name}`; no se cambiará el modo"
        )
        .into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn check_voyager_model() -> Result<(), Box<dyn Error>> {
    Err("Esta aplicación solo funciona en Windows".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PerformanceMode {
    Quiet,
    Balanced,
    Extreme,
    User,
}

impl PerformanceMode {
    const fn value(self) -> u32 {
        match self {
            Self::Balanced => 0x00,
            Self::Quiet => 0x80,
            Self::Extreme => 0x10,
            Self::User => 0xA0,
        }
    }

    const fn from_value(value: u32) -> &'static str {
        match value {
            0x00 => "Equilibrado",
            0x80 => "Silencioso",
            0x10 => "Extremo",
            0xA0 => "Extra",
            _ => "Desconocido",
        }
    }
}

impl std::fmt::Display for PerformanceMode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(Self::from_value(self.value()))
    }
}

fn read_performance_mode() -> Result<u32, Box<dyn Error>> {
    ensure_voyager_model()?;
    let mut output = [0_u8; 4];
    device_io_control(IOCTL_READ_EC, PERFORMANCE_MODE_ADDRESS, 0, &mut output)?;
    Ok(u32::from_le_bytes(output))
}

const EC_THERMAL_ZONE_ADDRESS: u32 = 0x43E;

fn read_thermal_zone_raw() -> Result<u8, Box<dyn Error>> {
    ensure_voyager_model()?;
    let mut output = [0_u8; 4];
    device_io_control(IOCTL_READ_EC, EC_THERMAL_ZONE_ADDRESS, 0, &mut output)?;
    Ok(output[0])
}

fn read_thermal_zone_temperature() -> Result<f32, Box<dyn Error>> {
    thermal_celsius_from_raw(read_thermal_zone_raw()?)
}

fn thermal_celsius_from_raw(raw: u8) -> Result<f32, Box<dyn Error>> {
    // DSDT: ECTZ._TMP = 0x0AAC (2732 décimas K) + EC.XHPP × 10, o sea XHPP °C.
    let xhpp = u32::from(raw & 0x7F);
    if xhpp == 0 || xhpp > 110 {
        return Err(
            format!("La zona térmica EC informó una lectura fuera de rango ({xhpp})").into(),
        );
    }
    Ok(xhpp as f32 + 0.05)
}

fn run_thermal_diagnostic() -> Result<(), Box<dyn Error>> {
    let raw = read_thermal_zone_raw()?;
    let xhpp = raw & 0x7F;
    println!("Zona térmica EC · \\\\.\\ACPIDriver, registro {EC_THERMAL_ZONE_ADDRESS:#05X}");
    println!(
        "  XHPP = {xhpp} (crudo {raw:#04X}, bit alto {})",
        if raw & 0x80 != 0 { "activo" } else { "apagado" }
    );
    match thermal_celsius_from_raw(raw) {
        Ok(celsius) => println!("  Lectura EC = {celsius:.2} °C · resolución 1 °C"),
        Err(error) => println!("  Lectura EC no disponible: {error}"),
    }
    println!("  Equivalencia ACPI: _SB.ECTZ._TMP = 2732 + XHPP×10 décimas de K");
    println!();

    let ec_celsius = thermal_celsius_from_raw(raw).ok().map(f64::from);
    match query_thermal_zone_counters() {
        Ok(csv) => {
            let zones = parse_thermal_zone_csv(&csv);
            if zones.is_empty() {
                println!("El contador WMI no devolvió zonas térmicas.");
            } else {
                println!("Contador WMI (Win32_PerfFormattedData_Counters_ThermalZoneInformation):");
                for (name, celsius) in zones {
                    match celsius {
                        Some(value) => match ec_celsius.map(|ec| value - ec) {
                            Some(delta) if name.contains("ECTZ") => {
                                println!("  {name}: {value:.2} °C (Δ {delta:+.2} °C vs EC)")
                            }
                            _ => println!("  {name}: {value:.2} °C"),
                        },
                        None => println!("  {name}: sin HighPrecisionTemperature"),
                    }
                }
                println!(
                    "  Nota: \\_TZ.TZ01 suele ser un respaldo fijo (2932 décimas de K); no se usa."
                );
            }
        }
        Err(error) => println!("No se pudo consultar el contador WMI: {error}"),
    }
    println!();
    println!("La zona EC no equivale al paquete de CPU; la correlación aún no está comprobada.");
    Ok(())
}

fn query_thermal_zone_counters() -> Result<String, Box<dyn Error>> {
    let script = "Get-CimInstance -Namespace root/cimv2 \
        -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation \
        | Select-Object Name,Temperature,HighPrecisionTemperature \
        | ConvertTo-Csv -NoTypeInformation";
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|error| format!("No se pudo ejecutar PowerShell: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("PowerShell terminó con error: {}", stderr.trim()).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse_thermal_zone_csv(csv: &str) -> Vec<(String, Option<f64>)> {
    let mut zones = Vec::new();
    for line in csv.lines().skip(1) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let columns: Vec<&str> = line.split("\",\"").collect();
        let name = columns
            .first()
            .map(|column| column.trim_matches('"'))
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let celsius = columns
            .get(2)
            .map(|column| column.trim_matches('"').trim())
            .and_then(|value| value.parse::<f64>().ok())
            .map(thermal_zone_celsius);
        zones.push((name.to_owned(), celsius));
    }
    zones
}

fn thermal_zone_celsius(high_precision_tenths_kelvin: f64) -> f64 {
    high_precision_tenths_kelvin / 10.0 - 273.15
}

fn write_ec(address: u32, value: u32) -> Result<(), Box<dyn Error>> {
    let mut ignored_output = [0_u8; 4];
    device_io_control(IOCTL_WRITE_EC, address, value, &mut ignored_output)
}

#[cfg(windows)]
fn device_io_control(
    code: u32,
    address: u32,
    value: u32,
    output: &mut [u8; 4],
) -> Result<(), Box<dyn Error>> {
    use std::{
        ffi::OsStr,
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };

    type Handle = *mut std::ffi::c_void;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE_VALUE: Handle = -1_isize as Handle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const std::ffi::c_void,
            creation: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        fn DeviceIoControl(
            handle: Handle,
            code: u32,
            input: *const u8,
            input_len: u32,
            output: *mut u8,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut std::ffi::c_void,
        ) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    let wide_name: Vec<u16> = OsStr::new(ACPI_DRIVER)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let handle = unsafe {
        CreateFileW(
            wide_name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error().into());
    }

    let input = [address.to_le_bytes(), value.to_le_bytes()].concat();
    let mut returned = 0_u32;
    let succeeded = unsafe {
        DeviceIoControl(
            handle,
            code,
            input.as_ptr(),
            input.len() as u32,
            output.as_mut_ptr(),
            output.len() as u32,
            &mut returned,
            null_mut(),
        )
    };
    let last_error = if succeeded == 0 {
        Some(io::Error::last_os_error())
    } else if returned != output.len() as u32 {
        Some(io::Error::other(format!(
            "respuesta IOCTL incompleta: {returned} bytes"
        )))
    } else {
        None
    };
    unsafe { CloseHandle(handle) };
    if let Some(error) = last_error {
        return Err(error.into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn device_io_control(
    _code: u32,
    _address: u32,
    _value: u32,
    _output: &mut [u8; 4],
) -> Result<(), Box<dyn Error>> {
    Err("Esta aplicación solo funciona en Windows".into())
}

fn validate_bmp(data: &[u8]) -> Result<(), Box<dyn Error>> {
    if data.len() != BMP_SIZE
        || data.get(0..2) != Some(&b"BM"[..])
        || u32::from_le_bytes(data[2..6].try_into()?) as usize != BMP_SIZE
        || u32::from_le_bytes(data[14..18].try_into()?) != 40
        || u16::from_le_bytes(data[26..28].try_into()?) != 1
        || u32::from_le_bytes(data[18..22].try_into()?) != u32::from(DISPLAY_WIDTH)
        || i32::from_le_bytes(data[22..26].try_into()?).unsigned_abs() != u32::from(DISPLAY_HEIGHT)
        || u16::from_le_bytes(data[28..30].try_into()?) != 24
        || u32::from_le_bytes(data[30..34].try_into()?) != 0
        || u32::from_le_bytes(data[10..14].try_into()?) != 54
    {
        return Err(
            "El BMP debe ser de 160 × 80, 24 bits, sin compresión y con cabecera de 54 bytes"
                .into(),
        );
    }
    Ok(())
}

fn convert_bmp_for_device(bmp: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    validate_bmp(bmp)?;
    let width = usize::from(DISPLAY_WIDTH);
    let height = usize::from(DISPLAY_HEIGHT);
    let row_size = width * 3;
    let top_down = i32::from_le_bytes(bmp[22..26].try_into()?) < 0;
    let mut output = bmp.to_vec();

    // BS010 converts the landscape BMP into its transposed 80 × 160 buffer
    // before sending the byte stream to the bar.
    output[18..22].copy_from_slice(&(u32::from(DISPLAY_HEIGHT)).to_le_bytes());
    output[22..26].copy_from_slice(&(i32::from(DISPLAY_WIDTH)).to_le_bytes());
    for source_y in 0..height {
        let source_row = if top_down {
            source_y
        } else {
            height - source_y - 1
        };
        for source_x in 0..width {
            let target_x = if top_down {
                height - source_y - 1
            } else {
                source_y
            };
            let target_row = width - source_x - 1;
            let source_offset = 54 + source_row * row_size + source_x * 3;
            let target_offset = 54 + target_row * height * 3 + target_x * 3;
            output[target_offset..target_offset + 3]
                .copy_from_slice(&bmp[source_offset..source_offset + 3]);
        }
    }
    Ok(output)
}

fn display_bmp(device: &hidapi::HidDevice, bmp: &[u8]) -> Result<(), Box<dyn Error>> {
    let image = convert_bmp_for_device(bmp)?;
    for report in image_reports(&image) {
        let written = device.write(&report)?;
        if written != REPORT_SIZE {
            return Err(format!("Informe incompleto: {written}/{REPORT_SIZE} bytes").into());
        }
    }
    Ok(())
}

fn image_reports(image: &[u8]) -> Vec<[u8; REPORT_SIZE]> {
    image
        .chunks(MAX_IMAGE_CHUNK)
        .enumerate()
        .map(|(sequence, chunk)| {
            let mut report = [0_u8; REPORT_SIZE];
            report[0] = IMAGE_REPORT_ID;
            report[1] = IMAGE_COMMAND;
            report[3] = u8::from((sequence + 1) * MAX_IMAGE_CHUNK >= image.len());
            report[4..6].copy_from_slice(&(sequence as u16).to_le_bytes());
            report[6..8].copy_from_slice(&(chunk.len() as u16).to_le_bytes());
            report[REPORT_HEADER_SIZE..REPORT_HEADER_SIZE + chunk.len()].copy_from_slice(chunk);
            report
        })
        .collect()
}

fn set_software_mode(device: &hidapi::HidDevice, enabled: bool) -> Result<(), Box<dyn Error>> {
    let mut report = [0_u8; 32];
    report[0] = MODE_REPORT_ID;
    report[1] = MODE_REPORT_COMMAND;
    report[2] = u8::from(enabled);
    device.send_feature_report(&report)?;
    Ok(())
}

struct SoftwareModeGuard<'a>(&'a hidapi::HidDevice);

impl Drop for SoftwareModeGuard<'_> {
    fn drop(&mut self) {
        let _ = set_software_mode(self.0, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn minimized_gui_does_not_attach_console() {
        assert!(!should_attach_console(&[]));
        assert!(!should_attach_console(&[
            "voyager-control".to_owned(),
            "--minimized".to_owned()
        ]));
        assert!(should_attach_console(&[
            "voyager-control".to_owned(),
            "--help".to_owned()
        ]));
        assert!(should_attach_console(&[
            "voyager-control".to_owned(),
            "--minimized".to_owned(),
            "--help".to_owned()
        ]));
    }

    #[test]
    fn key_bindings_keep_actions_and_clear_invalid_signature_lengths() {
        let mut bindings = [KeyBinding::default(); KEY_COUNT];
        for (index, binding) in bindings.iter_mut().enumerate() {
            binding.action = (index + 1) as u8;
        }
        bindings[0].signature_len = 1;
        bindings[1].signature_len = 65;
        bindings[2].signature_len = u8::MAX;
        bindings[3].signature_len = 64;
        bindings[3].signature.fill(0x5A);

        let decoded = decode_key_bindings(&encode_key_bindings(&bindings)).unwrap();
        assert!(
            decoded
                .iter()
                .zip(1_u8..=10)
                .all(|(binding, action)| binding.action == action)
        );
        assert!(
            decoded[..3]
                .iter()
                .all(|binding| binding.signature_len == 0)
        );
        assert_eq!(decoded[3].signature_len, 64);
        assert_eq!(decoded[3].signature, [0x5A; 64]);
    }

    #[test]
    fn key_bindings_keep_actions_with_duplicate_signatures() {
        let mut bindings = default_key_bindings();
        bindings[0].action = 11;
        bindings[1].action = 16;
        for binding in &mut bindings[..2] {
            binding.signature_len = 4;
            binding.signature[..4].copy_from_slice(&[1, 2, 3, 4]);
        }

        let decoded = decode_key_bindings(&encode_key_bindings(&bindings)).unwrap();
        assert_eq!((decoded[0].action, decoded[1].action), (11, 16));
        assert_eq!(decoded[0].signature_len, 4);
        assert_eq!(decoded[1].signature_len, 4);
        assert_eq!(decoded[0].signature[..4], [1, 2, 3, 4]);
        assert_eq!(decoded[1].signature[..4], [1, 2, 3, 4]);
    }

    #[test]
    fn key_bindings_still_validate_actions_and_total_size() {
        let mut data = encode_key_bindings(&default_key_bindings());
        data[0] = KEY_ACTION_MAX + 1;
        data[1] = 1;
        assert!(decode_key_bindings(&data).is_err());

        data[0] = KEY_ACTION_MAX;
        data[1] = 0;
        assert_eq!(
            decode_key_bindings(&data).unwrap()[0].action,
            KEY_ACTION_MAX
        );

        let mut truncated = data.clone();
        truncated.pop();
        assert!(decode_key_bindings(&truncated).is_err());
        data.push(0);
        assert!(decode_key_bindings(&data).is_err());
    }

    #[test]
    fn v2_lcd_profile_rejects_truncated_path_lengths_without_panicking() {
        let mut data = b"VLCD\x02".to_vec();
        data.extend_from_slice(&[1, 1, 2, 3, 50, 50, 2, 0, 0, 0, 0]);
        assert_eq!(data.len(), 16);
        for len in 13..16 {
            assert!(decode_lcd_profile(&data[..len]).is_err());
        }
        assert!(decode_lcd_profile(&data).is_ok());
    }

    #[test]
    fn failed_mode_write_restores_and_verifies_previous_mode() {
        let current = Cell::new(PerformanceMode::Balanced.value());
        let reads = Cell::new(0);
        let mut writes = Vec::new();
        let error = apply_performance_mode_with_io(
            PerformanceMode::Quiet,
            || {
                reads.set(reads.get() + 1);
                Ok(current.get())
            },
            |address, value| {
                writes.push((address, value));
                if writes.len() == 1 {
                    Err("fallo de escritura".into())
                } else {
                    current.set(value);
                    Ok(())
                }
            },
        )
        .unwrap_err();

        assert_eq!(reads.get(), 2);
        assert_eq!(
            writes,
            vec![
                (PERFORMANCE_MODE_ADDRESS, PerformanceMode::Quiet.value()),
                (PERFORMANCE_MODE_ADDRESS, PerformanceMode::Balanced.value()),
            ]
        );
        assert_eq!(current.get(), PerformanceMode::Balanced.value());
        let message = error.to_string();
        assert!(message.contains("fallo de escritura"));
        assert!(message.contains("modo previo restaurado y verificado"));
    }

    #[test]
    fn failed_mode_verification_restores_and_verifies_previous_mode() {
        let current = Cell::new(PerformanceMode::Balanced.value());
        let reads = Cell::new(0);
        let mut writes = Vec::new();
        let error = apply_performance_mode_with_io(
            PerformanceMode::Quiet,
            || {
                reads.set(reads.get() + 1);
                Ok(current.get())
            },
            |address, value| {
                writes.push((address, value));
                if writes.len() == 2 {
                    current.set(value);
                }
                Ok(())
            },
        )
        .unwrap_err();

        assert_eq!(reads.get(), 3);
        assert_eq!(writes.len(), 2);
        assert_eq!(writes[1], (PERFORMANCE_MODE_ADDRESS, current.get()));
        let message = error.to_string();
        assert!(message.contains("El controlador no confirmó el cambio"));
        assert!(message.contains("modo previo restaurado y verificado"));
    }

    #[test]
    fn failed_mode_restoration_reports_original_and_restore_errors() {
        let current = Cell::new(PerformanceMode::Balanced.value());
        let reads = Cell::new(0);
        let mut writes = Vec::new();
        let error = apply_performance_mode_with_io(
            PerformanceMode::Quiet,
            || {
                reads.set(reads.get() + 1);
                Ok(current.get())
            },
            |address, value| {
                writes.push((address, value));
                if writes.len() == 2 {
                    Err("fallo de restauración".into())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();

        assert_eq!(reads.get(), 2);
        assert_eq!(writes.len(), 2);
        let message = error.to_string();
        assert!(message.contains("El controlador no confirmó el cambio"));
        assert!(message.contains("fallo de restauración"));
    }

    #[test]
    fn config_transaction_restores_written_and_absent_files_on_failure() {
        let root = std::env::temp_dir().join(format!("voyager-transaction-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let existing = root.join("existing.bin");
        let absent = root.join("absent.bin");
        let blocked = root.join("missing").join("blocked.bin");
        fs::write(&existing, b"old").unwrap();

        assert!(write_config_payloads(&[(&existing, b"new"), (&blocked, b"blocked")]).is_err());
        assert_eq!(fs::read(&existing).unwrap(), b"old");
        assert!(write_config_payloads(&[(&absent, b"new"), (&blocked, b"blocked")]).is_err());
        assert!(!absent.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn config_transaction_continues_when_one_rollback_fails() {
        let root = std::env::temp_dir().join(format!("voyager-rollback-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let locked = root.join("locked.bin");
        let restored = root.join("restored.bin");
        let blocked = root.join("blocked.bin");
        fs::write(&locked, b"original").unwrap();
        fs::write(&restored, b"original").unwrap();

        let error = write_config_payloads_with(
            &[(&locked, b"new"), (&restored, b"new"), (&blocked, b"new")],
            |path, data| {
                if path == blocked || (path == locked && data == b"original") {
                    return Err(io::Error::other("write blocked"));
                }
                write_atomic(path, data)
            },
        )
        .unwrap_err();

        assert!(error.contains("blocked.bin"));
        assert!(error.contains("locked.bin"));
        assert_eq!(fs::read(&locked).unwrap(), b"new");
        assert_eq!(fs::read(&restored).unwrap(), b"original");
        fs::remove_file(locked).unwrap();
        fs::remove_file(restored).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn thermal_zone_uses_xhpp_degrees_with_high_bit_masked() {
        assert_eq!(thermal_celsius_from_raw(85).unwrap(), 85.05);
        assert_eq!(thermal_celsius_from_raw(0x80 | 85).unwrap(), 85.05);
        assert_eq!(thermal_celsius_from_raw(1).unwrap(), 1.05);
        assert_eq!(thermal_celsius_from_raw(110).unwrap(), 110.05);
    }

    #[test]
    fn thermal_zone_rejects_readings_outside_the_valid_range() {
        assert!(thermal_celsius_from_raw(0).is_err());
        assert!(thermal_celsius_from_raw(0x80).is_err());
        assert!(thermal_celsius_from_raw(111).is_err());
        assert!(thermal_celsius_from_raw(0x7F).is_err());
    }

    #[test]
    fn parses_wmi_thermal_zone_csv_and_converts_kelvin_tenths() {
        let csv = "\"Name\",\"Temperature\",\"HighPrecisionTemperature\"\r\n\
                   \"\\\\_TZ.TZ01\",\"293\",\"2932\"\r\n\
                   \"\\\\_SB.ECTZ\",\"325\",\"3252\"\r\n";
        let zones = parse_thermal_zone_csv(csv);
        assert_eq!(zones.len(), 2);
        assert_eq!(zones[0].0, "\\\\_TZ.TZ01");
        assert!((zones[0].1.unwrap() - 20.05).abs() < 0.001);
        assert_eq!(zones[1].0, "\\\\_SB.ECTZ");
        assert!((zones[1].1.unwrap() - 52.05).abs() < 0.001);
    }

    #[test]
    fn wmi_zone_without_high_precision_reading_stays_unavailable() {
        let csv = "\"Name\",\"Temperature\",\"HighPrecisionTemperature\"\r\n\
                   \"\\\\_SB.ECTZ\",\"\",\"\"\r\n";
        let zones = parse_thermal_zone_csv(csv);
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].1, None);
    }

    #[test]
    fn keyboard_settings_roundtrip_and_limits() {
        let settings = KeyboardSettings {
            mode: 3,
            color: [10, 20, 30],
            second: [200, 100, 50],
            brightness: 55,
            speed: 120,
            direction: KeyboardDirection::Right,
        };
        let encoded = encode_keyboard_settings(&settings);
        assert_eq!(encoded.len(), 14);
        assert_eq!(decode_keyboard_settings(&encoded), Some(settings));

        let mut out_of_range = encoded.clone();
        out_of_range[12] = 0;
        out_of_range[13] = 9;
        let decoded = decode_keyboard_settings(&out_of_range).unwrap();
        assert_eq!(decoded.brightness, 0);
        assert_eq!(decoded.speed, 100);

        let mut legacy = encoded;
        for (raw, brightness) in [(5, 5), (20, 20), (255, 100)] {
            legacy[12] = raw;
            assert_eq!(
                decode_keyboard_settings(&legacy).unwrap().brightness,
                brightness
            );
        }
        for (raw, percent) in [(0, 50), (1, 100), (2, 200)] {
            legacy[13] = raw;
            assert_eq!(decode_keyboard_settings(&legacy).unwrap().speed, percent);
        }
        legacy[13] = 255;
        assert_eq!(decode_keyboard_settings(&legacy).unwrap().speed, 200);

        for (mode, direction) in [
            (6, KeyboardDirection::Up),
            (KEYBOARD_GRADIENT, KeyboardDirection::Right),
            (KEYBOARD_AURORA, KeyboardDirection::Down),
            (KEYBOARD_COMET, KeyboardDirection::Left),
        ] {
            let settings = KeyboardSettings {
                mode,
                direction,
                ..settings
            };
            let mut encoded = encode_keyboard_settings(&settings);
            assert_eq!(encoded.len(), 15);
            assert_eq!(decode_keyboard_settings(&encoded), Some(settings));
            encoded[14] = 4;
            assert_eq!(decode_keyboard_settings(&encoded), None);
        }
    }

    #[test]
    fn keyboard_settings_decode_legacy_and_reject_damaged_files() {
        assert_eq!(
            decode_keyboard_settings(&[7, 8, 9]),
            Some(KeyboardSettings {
                color: [7, 8, 9],
                ..KeyboardSettings::default()
            })
        );
        let mut reactive = encode_keyboard_settings(&KeyboardSettings::default());
        reactive[5] = 9;
        assert_eq!(decode_keyboard_settings(&reactive).unwrap().mode, 9);

        let mut bad_mode = encode_keyboard_settings(&KeyboardSettings::default());
        bad_mode[5] = KEYBOARD_MODE_MAX + 1;
        assert_eq!(decode_keyboard_settings(&bad_mode), None);
        assert_eq!(decode_keyboard_settings(&[]), None);
        assert_eq!(decode_keyboard_settings(b"VKEY\x01\x00"), None);
    }

    #[test]
    fn lcd_profile_preserves_custom_sizes_alongside_legacy_widgets() {
        let mut old_clock = LcdWidget::new(2);
        old_clock.scale = 2;
        let mut clock = LcdWidget::new(1);
        clock.size_percent = Some(235);
        let mut profile = LcdProfile::default();
        profile.pages[0].widgets = vec![old_clock, clock, LcdWidget::new(9)];
        profile.pages[0].widgets[2].size_percent = Some(185);
        let encoded = encode_lcd_profile(&profile).unwrap();
        assert_eq!(&encoded[..5], LCD_PROFILE_MAGIC_V8);
        assert_eq!(decode_lcd_profile(&encoded).unwrap(), profile);
        assert!(decode_lcd_profile(&encoded[..encoded.len() - 1]).is_err());
        profile.pages[0].widgets[2].size_percent = Some(WIDGET_PERCENT_MAX + 1);
        assert!(encode_lcd_profile(&profile).is_err());
    }

    #[test]
    fn lcd_profile_saves_movable_graphs_with_their_positions() {
        let mut profile = LcdProfile::default();
        let mut movable = LcdWidget::new(15);
        movable.opts |= WIDGET_OPT_COMPACT;
        (movable.x, movable.y) = (58, 62);
        profile.pages[0].widgets = vec![movable, LcdWidget::new(26), LcdWidget::new(1)];
        let encoded = encode_lcd_profile(&profile).unwrap();
        assert_eq!(decode_lcd_profile(&encoded).unwrap(), profile);
        profile.pages[0].widgets[0].canvas_size = Some([103, 47]);
        let encoded = encode_lcd_profile(&profile).unwrap();
        assert_eq!(&encoded[..5], LCD_PROFILE_MAGIC_V9);
        assert_eq!(decode_lcd_profile(&encoded).unwrap(), profile);
        assert!(decode_lcd_profile(&encoded[..encoded.len() - 1]).is_err());
        profile.pages[0].widgets[0].canvas_size = Some([80, 47]);
        assert!(encode_lcd_profile(&profile).is_err());
        profile.pages[0].widgets[0].canvas_size = Some([103, 47]);
        let clock = &mut profile.pages[0].widgets[2];
        clock.canvas_size = Some([25, 14]);
        (clock.x, clock.y) = (111, 47);
        let encoded = encode_lcd_profile(&profile).unwrap();
        assert_eq!(decode_lcd_profile(&encoded).unwrap(), profile);
        profile.pages[0].widgets[2].x = 137;
        assert!(encode_lcd_profile(&profile).is_err());
        profile.pages[0].widgets[2].x = 111;
        profile.pages[0].widgets[2].opts |= WIDGET_OPT_COMPACT;
        assert!(encode_lcd_profile(&profile).is_err());
    }

    #[test]
    fn lcd_profile_roundtrip_accepts_every_widget() {
        let widgets: Vec<LcdWidget> = (1..=LCD_WIDGET_KIND_MAX).map(LcdWidget::new).collect();
        let mut pages: Vec<LcdPage> = widgets
            .chunks(LCD_MAX_WIDGETS)
            .enumerate()
            .map(|(index, chunk)| LcdPage {
                color: [index as u8, 2, 3],
                image_path: if index == 0 {
                    "C:\\fondo.png".to_owned()
                } else {
                    String::new()
                },
                widgets: chunk.to_vec(),
            })
            .collect();
        pages[2].widgets[1].style = 3;
        pages[2].widgets[1].text = "HOLA".to_owned();
        pages[2].widgets[1].opts = WIDGET_OPT_STATS | WIDGET_OPT_SMOOTH;
        pages[2].widgets[1].param = 65;
        let profile = LcdProfile {
            pages,
            rotate: true,
            rotate_secs: 25,
        };
        let encoded = encode_lcd_profile(&profile).unwrap();
        assert_eq!(&encoded[..5], LCD_PROFILE_MAGIC_V7);
        assert_eq!(decode_lcd_profile(&encoded).unwrap(), profile);

        let mut rejected = profile.clone();
        rejected.pages[0].widgets[0].kind = LCD_WIDGET_KIND_MAX + 1;
        assert!(encode_lcd_profile(&rejected).is_err());

        let mut rejected = profile.clone();
        rejected.pages[0].widgets[0].style = WIDGET_STYLE_MAX + 1;
        assert!(encode_lcd_profile(&rejected).is_err());

        let mut rejected = profile.clone();
        rejected.pages[0].widgets[0].opts = WIDGET_OPTS_MASK + 1;
        assert!(encode_lcd_profile(&rejected).is_err());

        let mut rejected = profile.clone();
        rejected.pages[0].widgets[0].param = 101;
        assert!(encode_lcd_profile(&rejected).is_err());

        let mut rejected = profile.clone();
        rejected.pages[0].widgets[0].text = "DEMASIADO".to_owned();
        assert!(encode_lcd_profile(&rejected).is_err());

        let mut rejected = profile;
        rejected.rotate_secs = LCD_ROTATE_SECS_RANGE.0 - 1;
        assert!(encode_lcd_profile(&rejected).is_err());
    }

    #[test]
    fn v6_profile_reads_into_v7_defaults() {
        let mut data = b"VLCD\x06".to_vec();
        data.push(1); // páginas
        data.push(0); // sin rotación
        data.extend_from_slice(&10_u16.to_le_bytes());
        data.extend_from_slice(&[1, 2, 3]);
        data.push(2); // widgets
        data.extend_from_slice(&[15, 50, 50, 1]); // gráfica CPU
        data.push(0b10); // con valores
        data.push(1); // área
        data.extend_from_slice(&[0; 8]);
        data.extend_from_slice(&[16, 50, 20, 1]); // gráfica RAM
        data.push(0);
        data.push(0); // línea
        data.extend_from_slice(&[0; 8]);
        data.extend_from_slice(&0_u32.to_le_bytes());
        let decoded = decode_lcd_profile(&data).expect("perfil V6 legible");
        let widgets = &decoded.pages[0].widgets;
        assert_eq!((widgets[0].style, widgets[0].option), (1, true));
        assert_eq!(
            (widgets[0].opts, widgets[0].param),
            (WIDGET_OPT_THRESHOLD, 80),
            "una página V6 conserva la guía del 80 %"
        );
        let reencoded = encode_lcd_profile(&decoded).unwrap();
        assert_eq!(&reencoded[..5], LCD_PROFILE_MAGIC_V7);
    }
}
