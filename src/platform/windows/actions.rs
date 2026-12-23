pub(crate) fn perform_media_action(action: u8) -> Result<&'static str, String> {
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

pub(crate) fn lock_screen() -> Result<(), String> {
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

pub(crate) fn suspend_system() -> Result<(), String> {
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

pub(crate) fn take_screenshot() -> Result<(), String> {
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

pub(crate) fn launch_application(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("Elegí una aplicación para esta tecla S.".to_owned());
    }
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
