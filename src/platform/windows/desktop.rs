//! Windows shell, native dialogs and monitor geometry.
use crate::platform::{WindowRect, WorkArea};
use std::{os::windows::process::CommandExt, path::Path, process::Command};

pub(crate) fn set_skip_taskbar(window: &winit::window::Window, skip: bool) {
    use winit::platform::windows::WindowExtWindows;
    window.set_skip_taskbar(skip);
}

pub(crate) fn tray_available() -> bool {
    true
}

const AUTOSTART_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const AUTOSTART_VALUE: &str = "VoyagerControl";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn reg_command() -> Command {
    let mut command = Command::new("reg.exe");
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

pub(crate) fn autostart_entry(exe: &Path, start_in_tray: bool) -> String {
    let argument = if start_in_tray { " --minimized" } else { "" };
    format!("\"{}\"{argument}", exe.display())
}

fn autostart_target(start_in_tray: bool) -> Result<String, String> {
    std::env::current_exe()
        .map(|exe| autostart_entry(&exe, start_in_tray))
        .map_err(|error| format!("No se pudo ubicar el ejecutable: {error}"))
}

pub(crate) fn autostart_is_enabled() -> bool {
    reg_command()
        .args(["query", AUTOSTART_KEY, "/v", AUTOSTART_VALUE])
        .output()
        .is_ok_and(|output| output.status.success())
}

pub(crate) fn set_autostart(enabled: bool, start_in_tray: bool) -> Result<(), String> {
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

#[repr(C)]
struct WindowsRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: WindowsRect,
    work: WindowsRect,
    flags: u32,
}

unsafe extern "system" {
    fn MonitorFromRect(rect: *const WindowsRect, flags: u32) -> isize;
    fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
}

pub(crate) fn work_area_for_rect(rect: WindowRect) -> Option<WorkArea> {
    let bounds = WindowsRect {
        left: rect.x,
        top: rect.y,
        right: rect.x.saturating_add(i32::try_from(rect.width).ok()?),
        bottom: rect.y.saturating_add(i32::try_from(rect.height).ok()?),
    };
    let monitor = unsafe { MonitorFromRect(&bounds, 2) };
    if monitor == 0 {
        return None;
    }
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        monitor: WindowsRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        work: WindowsRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        flags: 0,
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    Some(WorkArea {
        left: info.work.left,
        top: info.work.top,
        right: info.work.right,
        bottom: info.work.bottom,
    })
}

pub(crate) fn show_error(message: &str) {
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

    let text: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    let title: Vec<u16> = OsStr::new("Voyager Control")
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) };
}

pub(crate) fn select_file_path(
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
    let title: Vec<u16> = format!("{}\0", dialog_title).encode_utf16().collect();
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
