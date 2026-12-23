//! Captura de teclado y barra mediante Windows Raw Input.

use super::*;

pub(super) static RAW_KEY_MESSAGES: OnceLock<Sender<WorkerMessage>> = OnceLock::new();
pub(super) static RAW_KEYBOARD_THREAD_ID: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HidControlValue {
    pub(super) data_index: u16,
    pub(super) raw_value: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct HidData {
    pub(super) data_index: u16,
    pub(super) reserved: u16,
    pub(super) raw_value: u32,
}

/// Últimos valores HID registrados por dispositivo e informe, para suprimir repeticiones.
pub(super) type HidStateByReport = HashMap<(usize, u8), Vec<HidControlValue>>;

pub(super) static LAST_HID_STATE: OnceLock<Mutex<HidStateByReport>> = OnceLock::new();
pub(super) static LAST_KEYBOARD_STATE: OnceLock<Mutex<HashMap<usize, HashSet<u32>>>> =
    OnceLock::new();

#[repr(C)]
pub(super) struct RawKeyboard {
    pub(super) make_code: u16,
    pub(super) flags: u16,
    pub(super) reserved: u16,
    pub(super) virtual_key: u16,
    pub(super) message: u32,
    pub(super) extra_information: u32,
}

#[repr(C)]
pub(super) struct RawInputDevice {
    pub(super) usage_page: u16,
    pub(super) usage: u16,
    pub(super) flags: u32,
    pub(super) target: *mut std::ffi::c_void,
}

#[repr(C)]
pub(super) struct RawInputHeader {
    pub(super) kind: u32,
    pub(super) size: u32,
    pub(super) device: *mut std::ffi::c_void,
    pub(super) wparam: usize,
}

#[repr(C)]
pub(super) struct WindowClassW {
    pub(super) style: u32,
    pub(super) procedure:
        Option<unsafe extern "system" fn(*mut std::ffi::c_void, u32, usize, isize) -> isize>,
    pub(super) class_extra: i32,
    pub(super) window_extra: i32,
    pub(super) instance: *mut std::ffi::c_void,
    pub(super) icon: *mut std::ffi::c_void,
    pub(super) cursor: *mut std::ffi::c_void,
    pub(super) background: *mut std::ffi::c_void,
    pub(super) menu_name: *const u16,
    pub(super) class_name: *const u16,
}

pub(super) fn raw_keyboard_worker(messages: Sender<WorkerMessage>, stop: Arc<AtomicBool>) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(class: *const WindowClassW) -> u16;
        fn CreateWindowExW(
            extended_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: *mut std::ffi::c_void,
            menu: *mut std::ffi::c_void,
            instance: *mut std::ffi::c_void,
            parameter: *mut std::ffi::c_void,
        ) -> *mut std::ffi::c_void;
        fn RegisterRawInputDevices(devices: *const RawInputDevice, count: u32, size: u32) -> i32;
        fn PeekMessageW(
            message: *mut NativeMessage,
            window: *mut std::ffi::c_void,
            min: u32,
            max: u32,
            remove: u32,
        ) -> i32;
        fn MsgWaitForMultipleObjectsEx(
            count: u32,
            handles: *const *mut std::ffi::c_void,
            milliseconds: u32,
            wake_mask: u32,
            flags: u32,
        ) -> u32;
        fn TranslateMessage(message: *const NativeMessage) -> i32;
        fn DispatchMessageW(message: *const NativeMessage) -> isize;
        fn GetCurrentThreadId() -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
    }

    #[repr(C)]
    struct NativeMessage {
        window: *mut std::ffi::c_void,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        point_x: i32,
        point_y: i32,
        private: u32,
    }

    pub(super) const WM_INPUT: u32 = 0x00FF;
    pub(super) const WM_INPUT_DEVICE_CHANGE: u32 = 0x00FE;
    pub(super) const WM_QUIT: u32 = 0x0012;
    pub(super) const GIDC_ARRIVAL: usize = 1;
    pub(super) const GIDC_REMOVAL: usize = 2;
    pub(super) const RIDEV_INPUTSINK: u32 = 0x0000_0100;
    pub(super) const RIDEV_DEVNOTIFY: u32 = 0x0000_2000;
    pub(super) const HWND_MESSAGE: *mut std::ffi::c_void = -3_isize as *mut std::ffi::c_void;
    let _ = RAW_KEY_MESSAGES.set(messages);

    unsafe extern "system" fn window_proc(
        window: *mut std::ffi::c_void,
        message: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        if message == WM_INPUT {
            process_raw_keyboard(lparam as *mut std::ffi::c_void);
        } else if message == WM_INPUT_DEVICE_CHANGE && matches!(wparam, GIDC_ARRIVAL | GIDC_REMOVAL)
        {
            reset_hid_device_state(lparam as usize);
        }
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn DefWindowProcW(
            window: *mut std::ffi::c_void,
            message: u32,
            wparam: usize,
            lparam: isize,
        ) -> isize;
    }

    let class_name: Vec<u16> = "VoyagerControlRawKeyboard\0".encode_utf16().collect();
    let window_title: Vec<u16> = "Voyager Control raw input\0".encode_utf16().collect();
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class = WindowClassW {
        style: 0,
        procedure: Some(window_proc),
        class_extra: 0,
        window_extra: 0,
        instance,
        icon: std::ptr::null_mut(),
        cursor: std::ptr::null_mut(),
        background: std::ptr::null_mut(),
        menu_name: std::ptr::null(),
        class_name: class_name.as_ptr(),
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        let _ = RAW_KEY_MESSAGES
            .get()
            .unwrap()
            .send(WorkerMessage::RawInputReady(
                false,
                "Windows no pudo iniciar la escucha física de las teclas S.".to_owned(),
            ));
        return;
    }
    let window = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null_mut(),
        )
    };
    if window.is_null() {
        let _ = RAW_KEY_MESSAGES
            .get()
            .unwrap()
            .send(WorkerMessage::RawInputReady(
                false,
                "Windows no pudo abrir la escucha física de las teclas S.".to_owned(),
            ));
        return;
    }
    let devices = [
        RawInputDevice {
            usage_page: 0x0C,
            usage: 0x01,
            flags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
            target: window,
        },
        RawInputDevice {
            usage_page: 0x01,
            usage: 0x06,
            flags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
            target: window,
        },
    ];
    if unsafe {
        RegisterRawInputDevices(
            devices.as_ptr(),
            devices.len() as u32,
            std::mem::size_of::<RawInputDevice>() as u32,
        )
    } == 0
    {
        let _ = RAW_KEY_MESSAGES
            .get()
            .unwrap()
            .send(WorkerMessage::RawInputReady(
                false,
                "Windows no permitió escuchar los botones físicos de la barra.".to_owned(),
            ));
        return;
    }

    let thread_id = unsafe { GetCurrentThreadId() };
    RAW_KEYBOARD_THREAD_ID.store(thread_id, Ordering::Relaxed);
    let _ = RAW_KEY_MESSAGES
        .get()
        .unwrap()
        .send(WorkerMessage::RawInputReady(
            true,
            "Escucha física lista. Probá S1–S10 y el efecto Reactiva.".to_owned(),
        ));
    let mut message = NativeMessage {
        window: std::ptr::null_mut(),
        message: 0,
        wparam: 0,
        lparam: 0,
        time: 0,
        point_x: 0,
        point_y: 0,
        private: 0,
    };
    'worker: while !stop.load(Ordering::Relaxed) {
        // Espera acotada: Stop también puede terminar el worker si PostThreadMessageW
        // llega antes de que Windows haya creado la cola de mensajes del hilo.
        unsafe {
            MsgWaitForMultipleObjectsEx(
                0,
                std::ptr::null(),
                100,
                0x04FF, // QS_ALLINPUT
                0x0004, // MWMO_INPUTAVAILABLE
            );
        }
        while unsafe { PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, 1) } != 0 {
            if stop.load(Ordering::Relaxed) || message.message == WM_QUIT {
                break 'worker;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    RAW_KEYBOARD_THREAD_ID.store(0, Ordering::Relaxed);
    let _ = window;

    pub(super) fn process_raw_keyboard(raw_input: *mut std::ffi::c_void) {
        const RID_INPUT: u32 = 0x1000_0003;
        const RIDI_DEVICENAME: u32 = 0x2000_0007;
        const RIM_TYPEHID: u32 = 2;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetRawInputData(
                input: *mut std::ffi::c_void,
                command: u32,
                data: *mut std::ffi::c_void,
                size: *mut u32,
                header_size: u32,
            ) -> u32;
            fn GetRawInputDeviceInfoW(
                device: *mut std::ffi::c_void,
                command: u32,
                data: *mut std::ffi::c_void,
                size: *mut u32,
            ) -> u32;
        }
        let header_size = std::mem::size_of::<RawInputHeader>() as u32;
        let mut size = 0_u32;
        if unsafe {
            GetRawInputData(
                raw_input,
                RID_INPUT,
                std::ptr::null_mut(),
                &mut size,
                header_size,
            )
        } == u32::MAX
            || size < header_size
        {
            return;
        }
        let mut storage = vec![0_u64; (size as usize).div_ceil(std::mem::size_of::<u64>())];
        if unsafe {
            GetRawInputData(
                raw_input,
                RID_INPUT,
                storage.as_mut_ptr().cast(),
                &mut size,
                header_size,
            )
        } == u32::MAX
        {
            return;
        }
        let header = unsafe { &*(storage.as_ptr().cast::<RawInputHeader>()) };
        let mut path_len = 0_u32;
        if unsafe {
            GetRawInputDeviceInfoW(
                header.device,
                RIDI_DEVICENAME,
                std::ptr::null_mut(),
                &mut path_len,
            )
        } == u32::MAX
            || path_len == 0
        {
            return;
        }
        let mut path = vec![0_u16; path_len as usize];
        if unsafe {
            GetRawInputDeviceInfoW(
                header.device,
                RIDI_DEVICENAME,
                path.as_mut_ptr().cast(),
                &mut path_len,
            )
        } == u32::MAX
        {
            return;
        }
        let path = String::from_utf16_lossy(&path).to_ascii_uppercase();
        let data_offset = std::mem::size_of::<RawInputHeader>();
        let raw_data =
            unsafe { std::slice::from_raw_parts(storage.as_ptr().cast::<u8>(), size as usize) };
        if path.contains("VID_1B1C&PID_1BD0") {
            if let Some((make_code, extended, pressed)) = raw_keyboard_event(raw_data, data_offset)
                && (if make_code == crate::keyboard::PAUSE_SCAN_CODE {
                    pressed
                } else {
                    raw_keyboard_pressed(header.device as usize, make_code, extended, pressed)
                })
                && let Some(messages) = RAW_KEY_MESSAGES.get()
            {
                send_worker_message(
                    messages,
                    WorkerMessage::HidKeyboardPress(make_code, extended),
                );
            }
            return;
        }
        if !path.contains("VID_1B1C&PID_0D02") {
            return;
        }
        if header.kind == RIM_TYPEHID {
            let Some(reports) = raw_hid_reports(raw_data, data_offset) else {
                return;
            };
            let preparsed_data = raw_hid_preparsed_data(header.device);
            if let Some(messages) = RAW_KEY_MESSAGES.get() {
                for report in reports {
                    let active_values = preparsed_data
                        .as_deref()
                        .and_then(|preparsed| active_hid_values(preparsed, &report));
                    if std::env::var_os("VOYAGER_HID_DEBUG").is_some() {
                        log_hid_debug(header.device as usize, &report, active_values.as_deref());
                    }
                    let Some(active_values) = active_values else {
                        continue;
                    };
                    if let Some(press) =
                        hid_bar_pressed(header.device as usize, report[0], &active_values)
                    {
                        match press {
                            BarInput::Key(index) => {
                                send_worker_message(messages, WorkerMessage::HidKey(index));
                            }
                            BarInput::PreviousPage => {
                                send_worker_message(messages, WorkerMessage::HidArrow(false));
                            }
                            BarInput::NextPage => {
                                send_worker_message(messages, WorkerMessage::HidArrow(true));
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn encode_hid_data_signal(report_id: u8, data_index: u16, raw_value: u32) -> [u8; 8] {
    let data_index = data_index.to_le_bytes();
    let raw_value = raw_value.to_le_bytes();
    [
        0xD1,
        report_id,
        data_index[0],
        data_index[1],
        raw_value[0],
        raw_value[1],
        raw_value[2],
        raw_value[3],
    ]
}

pub(super) fn log_hid_debug(device: usize, report: &[u8], values: Option<&[HidControlValue]>) {
    use std::io::Write;
    static LAST_DEBUG_STATE: OnceLock<Mutex<HashMap<usize, String>>> = OnceLock::new();
    let hex = report
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join("");
    let list = values.map_or_else(
        || "sin valores".to_owned(),
        |values| {
            values
                .iter()
                .map(|value| format!("{}:{:02X}", value.data_index, value.raw_value))
                .collect::<Vec<_>>()
                .join(" ")
        },
    );
    let signature = format!("raw={hex} [{list}]");
    let mut states = LAST_DEBUG_STATE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("HID debug lock poisoned");
    if states.get(&device).is_some_and(|last| *last == signature) {
        return;
    }
    states.insert(device, signature.clone());
    let Some(app_data) = std::env::var_os("APPDATA") else {
        return;
    };
    let path = std::path::PathBuf::from(app_data)
        .join("VoyagerControl")
        .join("hid-debug.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis());
        let _ = writeln!(file, "{millis} {signature}");
    }
}

pub(super) fn hid_bar_pressed(
    device_id: usize,
    report_id: u8,
    active: &[HidControlValue],
) -> Option<BarInput> {
    let mut states = LAST_HID_STATE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("HID state lock poisoned");
    let previous = states.get(&(device_id, report_id)).map(Vec::as_slice);
    let pressed = decode_bar_press(previous, active);
    states.insert((device_id, report_id), active.to_vec());
    pressed
}

pub(super) fn raw_keyboard_event(raw_data: &[u8], data_offset: usize) -> Option<(u16, bool, bool)> {
    pub(super) const RI_KEY_BREAK: u16 = 1;
    pub(super) const RI_KEY_E0: u16 = 2;
    pub(super) const VK_PAUSE: u16 = 0x13;
    if raw_data.len() < std::mem::size_of::<RawInputHeader>() {
        return None;
    }
    let header = unsafe { std::ptr::read_unaligned(raw_data.as_ptr().cast::<RawInputHeader>()) };
    if header.kind != windows_sys::Win32::UI::Input::RIM_TYPEKEYBOARD {
        return None;
    }
    let end = data_offset.checked_add(std::mem::size_of::<RawKeyboard>())?;
    let keyboard = unsafe {
        std::ptr::read_unaligned(
            raw_data
                .get(data_offset..end)?
                .as_ptr()
                .cast::<RawKeyboard>(),
        )
    };
    if keyboard.virtual_key == VK_PAUSE {
        return Some((
            crate::keyboard::PAUSE_SCAN_CODE,
            false,
            keyboard.flags & RI_KEY_BREAK == 0,
        ));
    }
    Some((
        keyboard.make_code,
        keyboard.flags & RI_KEY_E0 != 0,
        keyboard.flags & RI_KEY_BREAK == 0,
    ))
}

pub(super) fn raw_keyboard_pressed(
    device_id: usize,
    make_code: u16,
    extended: bool,
    pressed: bool,
) -> bool {
    let key = u32::from(make_code) | if extended { 0x1_0000 } else { 0 };
    let mut states = LAST_KEYBOARD_STATE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("keyboard state lock poisoned");
    let held = states.entry(device_id).or_default();
    if pressed {
        held.insert(key)
    } else {
        held.remove(&key);
        false
    }
}

pub(super) fn reset_hid_device_state(device_id: usize) {
    if let Some(states) = LAST_HID_STATE.get() {
        let mut states = states.lock().expect("HID state lock poisoned");
        clear_hid_device_state(&mut states, device_id);
    }
    if let Some(states) = LAST_KEYBOARD_STATE.get() {
        let mut states = states.lock().expect("keyboard state lock poisoned");
        states.remove(&device_id);
    }
}

pub(super) fn clear_hid_device_state(
    states: &mut HashMap<(usize, u8), Vec<HidControlValue>>,
    device_id: usize,
) {
    states.retain(|(known_device, _), _| *known_device != device_id);
}

pub(super) fn raw_hid_preparsed_data(device: *mut std::ffi::c_void) -> Option<Vec<u64>> {
    pub(super) const RIDI_PREPARSEDDATA: u32 = 0x2000_0005;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetRawInputDeviceInfoW(
            device: *mut std::ffi::c_void,
            command: u32,
            data: *mut std::ffi::c_void,
            size: *mut u32,
        ) -> u32;
    }
    let mut size = 0_u32;
    if unsafe {
        GetRawInputDeviceInfoW(device, RIDI_PREPARSEDDATA, std::ptr::null_mut(), &mut size)
    } == u32::MAX
        || size == 0
    {
        return None;
    }
    let mut data = vec![0_u64; (size as usize).div_ceil(std::mem::size_of::<u64>())];
    if unsafe {
        GetRawInputDeviceInfoW(
            device,
            RIDI_PREPARSEDDATA,
            data.as_mut_ptr().cast(),
            &mut size,
        )
    } == u32::MAX
    {
        return None;
    }
    Some(data)
}

pub(super) fn active_hid_values(
    preparsed_data: &[u64],
    report: &[u8],
) -> Option<Vec<HidControlValue>> {
    #[link(name = "hid")]
    unsafe extern "system" {
        fn HidP_MaxDataListLength(report_type: i32, preparsed_data: *const std::ffi::c_void)
        -> u32;
        fn HidP_GetData(
            report_type: i32,
            data_list: *mut HidData,
            data_length: *mut u32,
            preparsed_data: *const std::ffi::c_void,
            report: *const i8,
            report_length: u32,
        ) -> i32;
    }
    pub(super) const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
    let capacity = unsafe { HidP_MaxDataListLength(0, preparsed_data.as_ptr().cast()) } as usize;
    if capacity == 0 || capacity > 4096 || report.is_empty() {
        return None;
    }
    let mut data = vec![HidData::default(); capacity];
    let mut data_length = capacity as u32;
    let status = unsafe {
        HidP_GetData(
            0,
            data.as_mut_ptr(),
            &mut data_length,
            preparsed_data.as_ptr().cast(),
            report.as_ptr().cast(),
            report.len() as u32,
        )
    };
    if status != HIDP_STATUS_SUCCESS || data_length as usize > data.len() {
        return None;
    }
    Some(
        data.into_iter()
            .take(data_length as usize)
            .filter(|item| item.raw_value != 0)
            .map(|item| HidControlValue {
                data_index: item.data_index,
                raw_value: item.raw_value,
            })
            .collect(),
    )
}

pub(super) fn raw_hid_reports(raw_data: &[u8], data_offset: usize) -> Option<Vec<Vec<u8>>> {
    let header = raw_data.get(data_offset..data_offset.checked_add(8)?)?;
    let report_size = u32::from_le_bytes(header[0..4].try_into().ok()?) as usize;
    let report_count = u32::from_le_bytes(header[4..8].try_into().ok()?) as usize;
    if report_size == 0 || report_count == 0 {
        return None;
    }
    let reports_start = data_offset.checked_add(8)?;
    let reports_end = reports_start.checked_add(report_size.checked_mul(report_count)?)?;
    raw_data.get(reports_start..reports_end)?;
    let mut reports = Vec::new();
    for index in 0..report_count {
        let start = reports_start.checked_add(index.checked_mul(report_size)?)?;
        let end = start.checked_add(report_size)?;
        let report = raw_data.get(start..end)?;
        reports.push(report.to_vec());
    }
    Some(reports)
}

pub(super) fn stop_raw_keyboard_listener() {
    pub(super) const WM_QUIT: u32 = 0x0012;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PostThreadMessageW(thread_id: u32, message: u32, wparam: usize, lparam: isize) -> i32;
    }
    let thread_id = RAW_KEYBOARD_THREAD_ID.load(Ordering::Relaxed);
    if thread_id != 0 {
        unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0) };
    }
}
