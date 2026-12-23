//! Worker HID de la barra y el teclado, modo térmico y reanudación de Windows.

use super::*;

pub(super) fn mode_worker(
    messages: Sender<WorkerMessage>,
    stop: Arc<AtomicBool>,
    context: egui::Context,
) {
    let mut cycles = 0_u32;
    while !stop.load(Ordering::Relaxed) {
        if let Ok(value) = read_performance_mode() {
            send_worker_message(&messages, WorkerMessage::ModeValue(value));
            context.request_repaint();
        }
        if cycles.is_multiple_of(5) {
            let temperature = read_thermal_zone_temperature().ok();
            send_worker_message(&messages, WorkerMessage::Temperature(temperature));
            context.request_repaint();
        }
        cycles = cycles.wrapping_add(1);
        for _ in 0..20 {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

pub(super) static HID_RECONNECT_REQUESTED: AtomicBool = AtomicBool::new(false);

pub(super) struct ResumeNotification(isize);

impl ResumeNotification {
    pub(super) fn register() -> Option<Self> {
        use windows_sys::Win32::{
            System::Power::{
                DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification,
            },
            UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC},
        };

        unsafe extern "system" fn on_power_event(
            _: *const std::ffi::c_void,
            event: u32,
            _: *const std::ffi::c_void,
        ) -> u32 {
            if event == PBT_APMRESUMEAUTOMATIC {
                HID_RECONNECT_REQUESTED.store(true, Ordering::Relaxed);
            }
            0
        }

        let mut callback = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(on_power_event),
            Context: std::ptr::null_mut(),
        };
        let mut handle = std::ptr::null_mut();
        // Windows copies the routine and context for this registration.
        let status = unsafe {
            PowerRegisterSuspendResumeNotification(
                DEVICE_NOTIFY_CALLBACK,
                (&raw mut callback).cast(),
                &raw mut handle,
            )
        };
        (status == 0).then(|| Self(handle as isize))
    }
}

impl Drop for ResumeNotification {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Power::PowerUnregisterSuspendResumeNotification(self.0)
        };
    }
}

pub(super) fn hid_worker(
    messages: Sender<WorkerMessage>,
    commands: Receiver<WorkerCommand>,
    stop: Arc<AtomicBool>,
    lcd_animation: Arc<LcdAnimationFrame>,
) {
    let _resume = ResumeNotification::register();
    let mut api = match hidapi::HidApi::new() {
        Ok(api) => api,
        Err(error) => {
            send_worker_message(
                &messages,
                WorkerMessage::Failed(format!("No se inició HID: {error}")),
            );
            return;
        }
    };
    let mut keyboard = KeyboardWriter {
        device: None,
        software_mode: false,
    };
    while !stop.load(Ordering::Relaxed) {
        if HID_RECONNECT_REQUESTED.swap(false, Ordering::Relaxed) {
            keyboard.device = None;
            keyboard.software_mode = false;
            send_worker_message(&messages, WorkerMessage::Reconnecting);
        }
        let connection = api
            .refresh_devices()
            .map_err(|error| format!("No se pudo actualizar la lista de dispositivos: {error}"))
            .and_then(|()| open_bar(&api));
        let (device, width, height) = match connection {
            Ok(connection) => connection,
            Err(error) => {
                send_worker_message(
                    &messages,
                    WorkerMessage::Failed(format!("{error} Reintentando conexión…")),
                );
                if wait_before_reconnect(&api, &mut keyboard, &commands, &messages, &stop) {
                    return;
                }
                continue;
            }
        };

        lcd_animation.take();
        send_worker_message(&messages, WorkerMessage::Ready(width, height));
        let _restore_mode = SoftwareModeGuard(&device);
        let mut report = [0_u8; 64];
        let mut reconnect = false;
        let mut software_mode_enabled = true;
        let mut last_software_mode_ping = Instant::now();
        let mut keyboard_ready_reported = false;
        while !stop.load(Ordering::Relaxed) && !reconnect {
            if HID_RECONNECT_REQUESTED.load(Ordering::Relaxed) {
                break;
            }
            let mut pending_keyboard_frame = None;
            while let Ok(command) = commands.try_recv() {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                match command {
                    WorkerCommand::FillColor(rgb) => match (|| {
                        if !software_mode_enabled {
                            set_software_mode(&device, true)?;
                            software_mode_enabled = true;
                        }
                        fill_display_color(&device, rgb)
                    })() {
                        Ok(()) => {
                            send_worker_message(
                                &messages,
                                WorkerMessage::Operation(format!(
                                    "Color #{:02X}{:02X}{:02X} aplicado en la LCD.",
                                    rgb[0], rgb[1], rgb[2]
                                )),
                            );
                        }
                        Err(error) => {
                            send_worker_message(
                                &messages,
                                WorkerMessage::Failed(format!(
                                    "No se cambió el color de la LCD: {error}. Reconectando…"
                                )),
                            );
                            reconnect = true;
                            break;
                        }
                    },
                    WorkerCommand::DisplayBmp(image) => {
                        match write_lcd_frame(&device, &image, &mut software_mode_enabled) {
                            Ok(()) => {
                                send_worker_message(
                                    &messages,
                                    WorkerMessage::Operation(
                                        "Imagen aplicada en la LCD.".to_owned(),
                                    ),
                                );
                            }
                            Err(error) => {
                                send_worker_message(
                                    &messages,
                                    WorkerMessage::Failed(format!(
                                        "No se envió la imagen: {error}. Reconectando…"
                                    )),
                                );
                                reconnect = true;
                                break;
                            }
                        }
                    }
                    WorkerCommand::SetSKeyColors(colors, arrows) => {
                        match set_s_key_colors(&device, &colors, arrows) {
                            Ok(()) => {
                                send_worker_message(&messages, WorkerMessage::SKeyColorsApplied)
                            }
                            Err(error) => send_worker_message(
                                &messages,
                                WorkerMessage::SKeyColorsFailed(error),
                            ),
                        }
                    }
                    WorkerCommand::SetKeyboardColors(colors) => {
                        pending_keyboard_frame = None;
                        match keyboard.write(&api, &colors) {
                            Ok(()) => {
                                keyboard_ready_reported = true;
                                send_worker_message(&messages, WorkerMessage::KeyboardReady(true));
                                send_worker_message(
                                    &messages,
                                    WorkerMessage::Operation(
                                        "Efecto aplicado al teclado.".to_owned(),
                                    ),
                                );
                            }
                            Err(error) => {
                                send_worker_message(&messages, WorkerMessage::KeyboardReady(false));
                                send_worker_message(
                                    &messages,
                                    WorkerMessage::Operation(format!(
                                        "No se cambió la iluminación del teclado: {error}"
                                    )),
                                );
                            }
                        }
                    }
                    WorkerCommand::AnimateKeyboardColors(colors) => {
                        pending_keyboard_frame = Some(colors);
                    }
                    WorkerCommand::RestoreFirmwareDisplay => {
                        match set_software_mode(&device, false) {
                            Ok(()) => {
                                software_mode_enabled = false;
                                send_worker_message(
                                    &messages,
                                    WorkerMessage::Operation(
                                        "La LCD volvió al control predeterminado del equipo."
                                            .to_owned(),
                                    ),
                                );
                            }
                            Err(error) => {
                                send_worker_message(
                                    &messages,
                                    WorkerMessage::Failed(format!(
                                        "No se pudo restaurar la pantalla predeterminada: {error}"
                                    )),
                                );
                            }
                        }
                    }
                    WorkerCommand::Stop => return,
                }
            }
            if stop.load(Ordering::Relaxed) {
                return;
            }
            if reconnect || HID_RECONNECT_REQUESTED.load(Ordering::Relaxed) {
                break;
            }
            if let Some(colors) = pending_keyboard_frame.take() {
                match keyboard.write(&api, &colors) {
                    // Solo avisar en el cambio de estado: notificar cada cuadro reiniciaba el
                    // temporizador de la UI y disparaba una ráfaga de envíos (parpadeo).
                    Ok(()) => {
                        if !keyboard_ready_reported {
                            keyboard_ready_reported = true;
                            send_worker_message(&messages, WorkerMessage::KeyboardReady(true));
                        }
                    }
                    Err(_) => {
                        keyboard_ready_reported = false;
                        send_worker_message(&messages, WorkerMessage::KeyboardReady(false));
                    }
                }
            }
            if let Some(image) = lcd_animation.take()
                && let Err(error) = write_lcd_frame(&device, &image, &mut software_mode_enabled)
            {
                send_worker_message(
                    &messages,
                    WorkerMessage::Failed(format!("No se envió la imagen: {error}. Reconectando…")),
                );
                reconnect = true;
            }
            // La barra puede volver sola al mapa de fábrica; se reafirma el modo de software.
            if software_mode_enabled && last_software_mode_ping.elapsed() >= Duration::from_secs(2)
            {
                last_software_mode_ping = Instant::now();
                if let Err(error) = set_software_mode(&device, true) {
                    send_worker_message(
                        &messages,
                        WorkerMessage::Failed(format!(
                            "La barra dejó de aceptar el modo de software: {error}. Reconectando…"
                        )),
                    );
                    reconnect = true;
                }
            }
            if reconnect || stop.load(Ordering::Relaxed) {
                break;
            }
            match device.read_timeout(&mut report, 10) {
                Ok(_) => {}
                Err(error) => {
                    send_worker_message(
                        &messages,
                        WorkerMessage::Failed(format!(
                            "Se perdió la conexión con la barra: {error}. Reconectando…"
                        )),
                    );
                    reconnect = true;
                }
            }
        }
        drop(_restore_mode);
        if reconnect && wait_before_reconnect(&api, &mut keyboard, &commands, &messages, &stop) {
            return;
        }
    }
}

pub(super) fn write_lcd_frame(
    device: &hidapi::HidDevice,
    image: &[u8],
    software_mode_enabled: &mut bool,
) -> Result<(), Box<dyn Error>> {
    if !*software_mode_enabled {
        set_software_mode(device, true)?;
        *software_mode_enabled = true;
    }
    display_bmp(device, image)
}

pub(super) fn open_bar(api: &hidapi::HidApi) -> Result<(hidapi::HidDevice, u16, u16), String> {
    let info = api
        .device_list()
        .find(|device| is_voyager_bar(device))
        .ok_or_else(|| "No se encontró la barra CORSAIR 1B1C:0D02.".to_owned())?;
    let device = info
        .open_device(api)
        .map_err(|error| format!("No se abrió la barra: {error}"))?;
    let mut display_info = [0_u8; 32];
    display_info[0] = DISPLAY_INFO_REPORT_ID;
    device
        .get_feature_report(&mut display_info)
        .map_err(|error| format!("No se leyó la LCD: {error}"))?;
    let width = u16::from_le_bytes([display_info[1], display_info[2]]);
    let height = u16::from_le_bytes([display_info[3], display_info[4]]);
    if (width, height) != (DISPLAY_WIDTH, DISPLAY_HEIGHT) {
        return Err(format!(
            "La LCD reportó un tamaño inesperado: {width} × {height}."
        ));
    }
    set_software_mode(&device, true)
        .map_err(|error| format!("No se activó la barra S: {error}"))?;
    Ok((device, width, height))
}

pub(super) fn read_s_key_color_bank(
    device: &hidapi::HidDevice,
    report_id: u8,
) -> Result<[u8; 18], String> {
    let mut report = [0_u8; 32];
    report[0] = report_id;
    let count = device
        .get_feature_report(&mut report)
        .map_err(|error| format!("no se leyó el banco de color {report_id:02X}: {error}"))?;
    if count < 20 || report[0] != report_id || report[1] != 18 {
        return Err(format!(
            "el banco de color {report_id:02X} devolvió un formato inválido"
        ));
    }
    let mut colors = [0_u8; 18];
    colors.copy_from_slice(&report[2..20]);
    Ok(colors)
}

pub(super) fn s_key_color_payloads(
    colors: &[[u8; 3]; KEY_COUNT],
    arrows: [[u8; 3]; 2],
) -> ([u8; 18], [u8; 18]) {
    let mut first = [0_u8; 18];
    for (index, color) in colors.iter().take(5).enumerate() {
        first[index * 3..index * 3 + 3].copy_from_slice(color);
    }
    first[15..].copy_from_slice(&arrows[0]);
    let mut second = [0_u8; 18];
    second[..3].copy_from_slice(&arrows[1]);
    for (index, color) in colors.iter().skip(5).take(5).enumerate() {
        second[3 + index * 3..6 + index * 3].copy_from_slice(color);
    }
    (first, second)
}

pub(super) fn s_key_color_packet(bank: u8, colors: &[u8; 18]) -> [u8; 32] {
    let mut packet = [0_u8; 32];
    packet[0] = 0x03;
    packet[1] = 0x06;
    packet[2] = bank;
    packet[3] = 18;
    packet[4..22].copy_from_slice(colors);
    packet
}

pub(super) fn write_s_key_color_bank(
    device: &hidapi::HidDevice,
    bank: u8,
    colors: &[u8; 18],
) -> Result<(), String> {
    let packet = s_key_color_packet(bank, colors);
    device
        .send_feature_report(&packet)
        .map_err(|error| format!("no se escribió el banco {bank}: {error}"))?;
    std::thread::sleep(Duration::from_millis(80));
    Ok(())
}

pub(super) fn set_s_key_colors(
    device: &hidapi::HidDevice,
    colors: &[[u8; 3]; KEY_COUNT],
    arrows: [[u8; 3]; 2],
) -> Result<(), String> {
    let original_first = read_s_key_color_bank(device, 0x0A)?;
    let original_second = read_s_key_color_bank(device, 0x0B)?;
    let (first, second) = s_key_color_payloads(colors, arrows);
    let result = (|| {
        write_s_key_color_bank(device, 0, &first)?;
        write_s_key_color_bank(device, 1, &second)?;
        let actual_first = read_s_key_color_bank(device, 0x0A)?;
        let actual_second = read_s_key_color_bank(device, 0x0B)?;
        if actual_first != first || actual_second != second {
            return Err("el hardware no confirmó los colores enviados".to_owned());
        }
        Ok(())
    })();
    let Err(original_error) = result else {
        return Ok(());
    };
    let mut rollback_errors = Vec::new();
    if let Err(error) = write_s_key_color_bank(device, 0, &original_first) {
        rollback_errors.push(error);
    }
    if let Err(error) = write_s_key_color_bank(device, 1, &original_second) {
        rollback_errors.push(error);
    }
    match read_s_key_color_bank(device, 0x0A) {
        Ok(actual) if actual == original_first => {}
        Ok(_) => rollback_errors
            .push("el banco 0A no coincide con el original después de restaurarlo".to_owned()),
        Err(error) => rollback_errors.push(error),
    }
    match read_s_key_color_bank(device, 0x0B) {
        Ok(actual) if actual == original_second => {}
        Ok(_) => rollback_errors
            .push("el banco 0B no coincide con el original después de restaurarlo".to_owned()),
        Err(error) => rollback_errors.push(error),
    }
    if rollback_errors.is_empty() {
        Err(original_error)
    } else {
        Err(format!(
            "{original_error}. No se pudo restaurar los bancos de color originales: {}",
            rollback_errors.join("; ")
        ))
    }
}

pub(super) fn keyboard_color_payload(colors: &[[u8; 3]]) -> Vec<u8> {
    use crate::keyboard::{ANSI_BACKSLASH_SLOT, ISO_HASH_SLOT, VOYAGER_LED_SLOTS};

    let mut wire_colors = [[0; 3]; KEYBOARD_LED_COUNT];
    if let Some(&color) = colors.first()
        && colors.iter().all(|&entry| entry == color)
    {
        wire_colors.fill(color);
    } else {
        for (&slot, &color) in VOYAGER_LED_SLOTS.iter().zip(colors) {
            wire_colors[slot] = color;
        }
        // The ANSI backslash and ISO hash are alternative keys at this scan position.
        wire_colors[ISO_HASH_SLOT] = wire_colors[ANSI_BACKSLASH_SLOT];
    }
    let mut data = Vec::with_capacity(KEYBOARD_LED_COUNT * 3);
    data.extend(wire_colors.iter().map(|color| color[0]));
    data.extend(wire_colors.iter().map(|color| color[1]));
    data.extend(wire_colors.iter().map(|color| color[2]));
    data
}

pub(super) fn keyboard_send_packet(
    device: &hidapi::HidDevice,
    packet: &[u8; KEYBOARD_PACKET_SIZE],
    what: &str,
) -> Result<(), String> {
    device
        .write(packet)
        .map_err(|error| format!("{what}: no se escribió: {error}"))?;
    // Respuesta corta: la animación necesita cuadros seguidos y esperar 250 ms por
    // paquete la vuelve a saltos.
    let mut response = [0_u8; 64];
    match device.read_timeout(&mut response, 10) {
        Ok(count) if count >= 3 && response[2] != 0 => Err(format!(
            "{what}: el teclado devolvió estado {}",
            response[2]
        )),
        _ => Ok(()),
    }
}

pub(super) fn keyboard_data_chunks(data: &[u8]) -> Vec<&[u8]> {
    let mut chunks = Vec::new();
    let first = (KEYBOARD_PACKET_SIZE - 8).min(data.len());
    chunks.push(&data[..first]);
    let mut offset = first;
    while offset < data.len() {
        let chunk = (KEYBOARD_PACKET_SIZE - 4).min(data.len() - offset);
        chunks.push(&data[offset..offset + chunk]);
        offset += chunk;
    }
    chunks
}

pub(super) struct KeyboardWriter {
    pub(super) device: Option<hidapi::HidDevice>,
    pub(super) software_mode: bool,
}

impl KeyboardWriter {
    pub(super) fn write(&mut self, api: &hidapi::HidApi, colors: &[[u8; 3]]) -> Result<(), String> {
        if self.device.is_none() {
            let info = api
                .device_list()
                .find(|device| {
                    device.vendor_id() == VENDOR_ID
                        && device.product_id() == KEYBOARD_PRODUCT_ID
                        && device.usage_page() == KEYBOARD_USAGE_PAGE
                        && device.usage() == KEYBOARD_USAGE
                })
                .ok_or_else(|| "No se encontró el teclado CORSAIR 1B1C:1BD0.".to_owned())?;
            let device = info
                .open_device(api)
                .map_err(|error| format!("No se abrió el teclado: {error}"))?;
            self.device = Some(device);
            self.software_mode = false;
        }
        let device = self.device.take().expect("el teclado acaba de abrirse");
        // El modo software se fija una vez por conexión. Repetirlo en cada cuadro
        // reiniciaba la salida de LEDs y el efecto se veía como parpadeo.
        let result = (|| {
            if !self.software_mode {
                keyboard_set_software_mode(&device)?;
                self.software_mode = true;
            }
            keyboard_transmit(&device, colors)
        })();
        if result.is_ok() {
            self.device = Some(device);
        } else {
            self.software_mode = false;
        }
        result
    }
}

pub(super) fn keyboard_set_software_mode(device: &hidapi::HidDevice) -> Result<(), String> {
    let mut packet = [0_u8; KEYBOARD_PACKET_SIZE];
    packet[1] = 0x08;
    packet[2] = 0x01;
    packet[3] = 0x03;
    packet[5] = 0x02;
    keyboard_send_packet(device, &packet, "modo software")
}

pub(super) fn keyboard_transmit(
    device: &hidapi::HidDevice,
    colors: &[[u8; 3]],
) -> Result<(), String> {
    let mut packet = [0_u8; KEYBOARD_PACKET_SIZE];
    packet[1] = 0x08;
    packet[2] = 0x0D;
    packet[3] = 0x00;
    packet[4] = 0x01;
    if keyboard_send_packet(device, &packet, "abrir canal de luz").is_err() {
        // Si una salida brusca cortó un envío, el firmware deja el canal abierto y
        // rechaza abrirlo (estado 3) hasta cerrarlo a mano. Un cierre y reintento.
        let mut close = [0_u8; KEYBOARD_PACKET_SIZE];
        close[1] = 0x08;
        close[2] = 0x05;
        close[3] = 0x01;
        keyboard_send_packet(device, &close, "cerrar canal trabado")?;
        keyboard_send_packet(device, &packet, "abrir canal de luz")?;
    }

    let data = keyboard_color_payload(colors);
    let chunks = keyboard_data_chunks(&data);
    let first_chunk = chunks[0];
    packet = [0_u8; KEYBOARD_PACKET_SIZE];
    packet[1] = 0x08;
    packet[2] = 0x06;
    packet[4] = (data.len() & 0xFF) as u8;
    packet[5] = ((data.len() >> 8) & 0xFF) as u8;
    packet[8..8 + first_chunk.len()].copy_from_slice(first_chunk);
    keyboard_send_packet(device, &packet, "datos de color")?;

    for chunk in &chunks[1..] {
        packet = [0_u8; KEYBOARD_PACKET_SIZE];
        packet[1] = 0x08;
        packet[2] = 0x07;
        packet[4..4 + chunk.len()].copy_from_slice(chunk);
        keyboard_send_packet(device, &packet, "datos de color")?;
    }

    packet = [0_u8; KEYBOARD_PACKET_SIZE];
    packet[1] = 0x08;
    packet[2] = 0x05;
    packet[3] = 0x01;
    packet[4] = 0x00;
    keyboard_send_packet(device, &packet, "cerrar canal de luz")?;
    Ok(())
}

pub(super) fn wait_before_reconnect(
    api: &hidapi::HidApi,
    keyboard: &mut KeyboardWriter,
    commands: &Receiver<WorkerCommand>,
    messages: &Sender<WorkerMessage>,
    stop: &AtomicBool,
) -> bool {
    let retry_at = Instant::now() + Duration::from_secs(2);
    while !stop.load(Ordering::Relaxed) {
        let remaining = retry_at.saturating_duration_since(Instant::now());
        if remaining.is_zero() || HID_RECONNECT_REQUESTED.load(Ordering::Relaxed) {
            return false;
        }
        match commands.recv_timeout(remaining.min(Duration::from_millis(100))) {
            Ok(WorkerCommand::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return true,
            Ok(WorkerCommand::SetKeyboardColors(colors)) => {
                send_worker_message(
                    messages,
                    WorkerMessage::KeyboardReady(keyboard.write(api, &colors).is_ok()),
                );
            }
            Ok(WorkerCommand::AnimateKeyboardColors(colors)) => {
                if keyboard.write(api, &colors).is_err() {
                    send_worker_message(messages, WorkerMessage::KeyboardReady(false));
                }
            }
            Ok(_) => {
                send_worker_message(
                    messages,
                    WorkerMessage::Failed(
                        "La barra está desconectada; no se envió esa acción.".to_owned(),
                    ),
                );
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    true
}
