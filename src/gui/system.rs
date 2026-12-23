//! Bandeja del sistema, arranque con Windows y diálogos de archivos.

use super::*;

pub(super) static UI_CONTEXT: OnceLock<egui::Context> = OnceLock::new();
pub(super) const TRAY_MENU_SHOW_ID: &str = "voyager-show";
pub(super) const TRAY_MENU_QUIT_ID: &str = "voyager-quit";

pub(super) fn notify_ui_repaint() {
    if let Some(context) = UI_CONTEXT.get() {
        context.request_repaint();
    }
}

pub(super) fn reg_command() -> Command {
    let mut command = Command::new("reg.exe");
    command.creation_flags(CREATE_NO_WINDOW);
    command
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

pub(super) fn autostart_entry(exe: &Path, start_in_tray: bool) -> String {
    let argument = if start_in_tray { " --minimized" } else { "" };
    format!("\"{}\"{argument}", exe.display())
}

pub(super) fn autostart_target(start_in_tray: bool) -> Result<String, String> {
    std::env::current_exe()
        .map(|exe| autostart_entry(&exe, start_in_tray))
        .map_err(|error| format!("No se pudo ubicar el ejecutable: {error}"))
}

pub(super) fn autostart_is_enabled() -> bool {
    reg_command()
        .args(["query", AUTOSTART_KEY, "/v", AUTOSTART_VALUE])
        .output()
        .is_ok_and(|output| output.status.success())
}

pub(super) fn set_autostart(enabled: bool, start_in_tray: bool) -> Result<(), String> {
    if !enabled {
        reg_command()
            .args(["delete", AUTOSTART_KEY, "/v", AUTOSTART_VALUE, "/f"])
            .output()
            .map_err(|error| format!("No se pudo quitar el inicio automático: {error}"))?;
        return if autostart_is_enabled() {
            Err("Windows no quitó el inicio automático para este usuario.".to_owned())
        } else {
            Ok(())
        };
    }
    let target = autostart_target(start_in_tray)?;
    let output = reg_command()
        .args([
            "add",
            AUTOSTART_KEY,
            "/v",
            AUTOSTART_VALUE,
            "/t",
            "REG_SZ",
            "/d",
            &target,
            "/f",
        ])
        .output()
        .map_err(|error| format!("No se pudo guardar el inicio automático: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err("Windows rechazó el inicio automático para este usuario.".to_owned())
    }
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

pub fn show_error(message: &str) {
    use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut std::ffi::c_void,
            text: *const u16,
            title: *const u16,
            flags: u32,
        ) -> i32;
    }
    let message = tr_text(message);
    let text: Vec<u16> = OsStr::new(&message).encode_wide().chain(Some(0)).collect();
    let title: Vec<u16> = OsStr::new("Voyager Control")
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) };
}

pub(super) fn select_image_path() -> Option<std::path::PathBuf> {
    let label = tr_text("Imágenes y GIF (*.gif;*.bmp;*.png;*.jpg;*.jpeg)");
    let filter = format!("{label}\0*.gif;*.bmp;*.png;*.jpg;*.jpeg");
    select_file_path(&filter, "Buscar GIF o imagen para LCD", "bmp", false)
}

pub(super) fn select_app_path() -> Option<std::path::PathBuf> {
    let label = tr_text("Aplicaciones (*.exe;*.lnk)");
    let filter = format!("{label}\0*.exe;*.lnk");
    select_file_path(
        &filter,
        "Seleccionar aplicación para una tecla S",
        "exe",
        false,
    )
}

pub(super) fn select_file_path(
    filter_spec: &str,
    dialog_title: &str,
    extension: &str,
    save: bool,
) -> Option<std::path::PathBuf> {
    use std::{ffi::OsString, mem::size_of, os::windows::ffi::OsStringExt, ptr};

    #[repr(C)]
    struct OpenFileNameW {
        struct_size: u32,
        owner: *mut std::ffi::c_void,
        instance: *mut std::ffi::c_void,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom_filter: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_file_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        default_extension: *const u16,
        custom_data: isize,
        hook: *mut std::ffi::c_void,
        template_name: *const u16,
        reserved: *mut std::ffi::c_void,
        reserved_value: u32,
        extended_flags: u32,
    }

    const _: () = {
        assert!(size_of::<OpenFileNameW>() == 152);
        assert!(std::mem::offset_of!(OpenFileNameW, file) == 48);
        assert!(std::mem::offset_of!(OpenFileNameW, flags) == 96);
        assert!(std::mem::offset_of!(OpenFileNameW, default_extension) == 104);
    };

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(dialog: *mut OpenFileNameW) -> i32;
        fn GetSaveFileNameW(dialog: *mut OpenFileNameW) -> i32;
    }

    let filter: Vec<u16> = filter_spec.encode_utf16().chain([0, 0]).collect();
    let title: Vec<u16> = format!("{}\0", tr_text(dialog_title))
        .encode_utf16()
        .collect();
    let default_extension: Vec<u16> = format!("{extension}\0").encode_utf16().collect();
    let mut file = vec![0_u16; 32_768];
    let mut dialog = OpenFileNameW {
        struct_size: size_of::<OpenFileNameW>() as u32,
        owner: ptr::null_mut(),
        instance: ptr::null_mut(),
        filter: filter.as_ptr(),
        custom_filter: ptr::null_mut(),
        max_custom_filter: 0,
        filter_index: 1,
        file: file.as_mut_ptr(),
        max_file: file.len() as u32,
        file_title: ptr::null_mut(),
        max_file_title: 0,
        initial_dir: ptr::null(),
        title: title.as_ptr(),
        flags: 0x0000_0008 | 0x0000_0800 | if save { 0x0000_0002 } else { 0x0000_1000 },
        file_offset: 0,
        file_extension: 0,
        default_extension: default_extension.as_ptr(),
        custom_data: 0,
        hook: ptr::null_mut(),
        template_name: ptr::null(),
        reserved: ptr::null_mut(),
        reserved_value: 0,
        extended_flags: 0,
    };

    if unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    } == 0
    {
        return None;
    }
    let path_len = file.iter().position(|character| *character == 0)?;
    Some(std::path::PathBuf::from(OsString::from_wide(
        &file[..path_len],
    )))
}
