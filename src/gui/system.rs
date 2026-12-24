//! Bandeja del sistema, inicio automático y diálogos de archivos.

use super::*;

pub(super) static UI_CONTEXT: OnceLock<egui::Context> = OnceLock::new();
pub(super) const TRAY_MENU_SHOW_ID: &str = "voyager-show";
pub(super) const TRAY_MENU_QUIT_ID: &str = "voyager-quit";

pub(super) fn notify_ui_repaint() {
    if let Some(context) = UI_CONTEXT.get() {
        context.request_repaint();
    }
}

pub(super) fn start_in_tray_preference() -> bool {
    preferences_path()
        .ok()
        .and_then(|path| crate::profiles::load_preferences(&path).ok())
        .is_some_and(|preferences| preferences.start_in_tray)
}

pub(super) fn window_starts_hidden(
    force_minimized: bool,
    tray_preference: bool,
    first_launch: bool,
) -> bool {
    force_minimized || (tray_preference && !first_launch)
}

pub(super) fn executable_stamp() -> Option<String> {
    let modified = std::env::current_exe()
        .ok()?
        .metadata()
        .ok()?
        .modified()
        .ok()?;
    Some(
        modified
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos()
            .to_string(),
    )
}

pub(super) fn first_launch_pending() -> bool {
    let Some(stamp) = executable_stamp() else {
        return false;
    };
    let Ok(preferences) = preferences_path() else {
        return false;
    };
    std::fs::read_to_string(preferences.with_file_name("first-launch.bin"))
        .map_or(true, |saved| saved.trim() != stamp)
}

pub(super) fn mark_first_launch_seen() {
    let Some(stamp) = executable_stamp() else {
        return;
    };
    if let Ok(preferences) = preferences_path() {
        let _ = std::fs::write(preferences.with_file_name("first-launch.bin"), stamp);
    }
}

pub(super) fn initial_window_visible(hide_requested: bool, tray_available: bool) -> bool {
    !(hide_requested && tray_available)
}

pub(super) fn send_worker_message(messages: &Sender<WorkerMessage>, message: WorkerMessage) {
    let _ = messages.send(message);
    notify_ui_repaint();
}

pub(super) fn tray_tooltip(mode: Option<PerformanceMode>) -> String {
    match mode {
        Some(mode) => format!("Voyager Control · {}", tr_text(mode_name(mode))),
        None => "Voyager Control".to_owned(),
    }
}

pub(super) fn tray_icon_for_mode(mode: Option<PerformanceMode>) -> Option<Icon> {
    pub(super) const SIZE: u32 = 32;
    let [red, green, blue] = mode_rgb(mode);
    let mut rgba = vec![0_u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let offset = ((y * SIZE + x) * 4) as usize;
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            if dx * dx + dy * dy <= 14.0 * 14.0 {
                rgba[offset] = red;
                rgba[offset + 1] = green;
                rgba[offset + 2] = blue;
                rgba[offset + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).ok()
}

pub(super) fn build_tray_icon(
    mode: Option<PerformanceMode>,
) -> Option<(TrayIcon, MenuItem, MenuItem)> {
    if !platform::desktop::tray_available() {
        return None;
    }
    let icon = tray_icon_for_mode(mode)?;
    let show = MenuItem::with_id(TRAY_MENU_SHOW_ID, tr_text("Mostrar ventana"), true, None);
    let quit = MenuItem::with_id(TRAY_MENU_QUIT_ID, tr_text("Salir"), true, None);
    let menu = Menu::new();
    menu.append(&show).ok()?;
    menu.append(&quit).ok()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(tray_tooltip(mode))
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()
        .ok()?;
    Some((tray, show, quit))
}

pub(super) fn select_image_path() -> Option<std::path::PathBuf> {
    let label = tr_text("Imágenes y GIF (*.gif;*.bmp;*.png;*.jpg;*.jpeg)");
    let filter = format!("{label}\0*.gif;*.bmp;*.png;*.jpg;*.jpeg");
    select_file_path(&filter, "Buscar GIF o imagen para LCD", "bmp", false)
}

pub(super) fn select_app_path() -> Option<std::path::PathBuf> {
    let (label, patterns) = platform::APP_FILTER;
    let filter = format!("{}\0{patterns}", tr_text(label));
    select_file_path(
        &filter,
        "Seleccionar aplicación para una tecla S",
        "exe",
        false,
    )
}

pub fn show_error(message: &str) {
    platform::desktop::show_error(&tr_text(message));
}
pub(super) fn select_file_path(
    filter_spec: &str,
    dialog_title: &str,
    extension: &str,
    save: bool,
) -> Option<std::path::PathBuf> {
    platform::desktop::select_file_path(filter_spec, &tr_text(dialog_title), extension, save)
}
