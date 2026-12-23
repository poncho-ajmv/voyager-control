//! Acciones y colores de las teclas S, decodificación de la barra y modos térmicos.

use super::*;

pub(super) fn effective_s_key_color(extra: &KeyExtra, action: u8) -> [u8; 3] {
    if extra.color_custom {
        extra.color
    } else {
        s_key_default_color(action_color(action))
    }
}

pub(super) fn s_key_default_color([red, green, blue]: [u8; 3]) -> [u8; 3] {
    let (hue, saturation, _) = rgb_to_hsv(red, green, blue);
    hsv_to_rgb(hue, saturation, S_KEY_DEFAULT_BRIGHTNESS)
}

pub(super) fn s_key_preview_text(rgb: [u8; 3]) -> Color32 {
    let [red, green, blue] = rgb;
    if red.max(green).max(blue) < 90 {
        BASE5
    } else {
        Color32::from_rgb(red, green, blue)
    }
}

pub(super) fn action_color(action: u8) -> [u8; 3] {
    match action {
        1 => mode_rgb(Some(PerformanceMode::Quiet)),
        2 => mode_rgb(Some(PerformanceMode::Balanced)),
        3 => mode_rgb(Some(PerformanceMode::Extreme)),
        11 => mode_rgb(Some(PerformanceMode::User)),
        10 => [120, 160, 255],
        12 => [180, 130, 255],
        13 => [90, 210, 220],
        ACTION_COOLING => COOLING_RGB,
        ACTION_CHILL => CHILL_RGB,
        14..=16 => [240, 150, 70],
        4..=9 => [110, 190, 170],
        _ => [105, 120, 132],
    }
}

pub(super) fn action_name(action: u8) -> &'static str {
    match action {
        1 => "Silencioso",
        2 => "Equilibrado",
        3 => "Extremo",
        4 => "Reproducir / pausar",
        5 => "Pista siguiente",
        6 => "Pista anterior",
        7 => "Silenciar audio",
        8 => "Subir volumen",
        9 => "Bajar volumen",
        10 => "Abrir app / archivo / sitio",
        11 => "Extra",
        12 => "Perfil completo",
        13 => "Macro / secuencia",
        14 => "Bloquear pantalla",
        15 => "Suspender equipo",
        16 => "Captura de pantalla",
        ACTION_COOLING => "Enfriamiento",
        ACTION_CHILL => "Chill",
        _ => "Sin acción",
    }
}

pub(super) fn bar_key_position(index: usize) -> (bool, u16) {
    if index < 5 {
        (false, 3 + index as u16)
    } else {
        (true, 4 + (index - 5) as u16)
    }
}

pub(super) fn bar_key_signature(index: usize) -> Vec<u8> {
    let (second_row, position) = bar_key_position(index);
    let mut signature = Vec::with_capacity(if second_row { 16 } else { 8 });
    if second_row {
        signature.extend_from_slice(&encode_hid_data_signal(BAR_REPORT_ID, BAR_ROW_INDEX, 1));
    }
    signature.extend_from_slice(&encode_hid_data_signal(BAR_REPORT_ID, position, 1));
    signature
}

pub(super) fn bar_press_positions(values: &[HidControlValue]) -> (bool, Vec<u16>) {
    let mut second_row = false;
    let mut positions = Vec::new();
    for value in values {
        if value.raw_value == 0 {
            continue;
        }
        match value.data_index {
            BAR_ROW_INDEX => second_row = true,
            3..=8 => positions.push(value.data_index),
            _ => {}
        }
    }
    positions.sort_unstable();
    positions.dedup();
    (second_row, positions)
}

pub(super) fn bar_key_for_position(second_row: bool, position: u16) -> Option<usize> {
    match (second_row, position) {
        (false, 3..=7) => Some((position - 3) as usize),
        (true, 4..=8) => Some((position + 1) as usize),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum BarInput {
    Key(usize),
    PreviousPage,
    NextPage,
}

pub(super) fn decode_bar_press(
    previous: Option<&[HidControlValue]>,
    active: &[HidControlValue],
) -> Option<BarInput> {
    let previous = previous?;
    let (second_row, positions) = bar_press_positions(active);
    let (_, previous_positions) = bar_press_positions(previous);
    let mut rising = positions
        .into_iter()
        .filter(|position| !previous_positions.contains(position));
    let position = rising.next()?;
    if rising.next().is_some() {
        return None;
    }
    match (second_row, position) {
        (false, 8) => Some(BarInput::PreviousPage),
        (true, 3) => Some(BarInput::NextPage),
        _ => bar_key_for_position(second_row, position).map(BarInput::Key),
    }
}

pub(super) fn ensure_default_key_signatures(bindings: &mut [KeyBinding; KEY_COUNT]) {
    for (index, binding) in bindings.iter_mut().enumerate() {
        let signature = bar_key_signature(index);
        binding.signature_len = signature.len() as u8;
        binding.signature[..signature.len()].copy_from_slice(&signature);
    }
}

pub(super) fn mode_name(mode: PerformanceMode) -> &'static str {
    PerformanceMode::from_value(mode.value())
}

pub(super) fn mode_rgb(mode: Option<PerformanceMode>) -> [u8; 3] {
    match mode {
        Some(PerformanceMode::Quiet) => [92, 202, 139],
        Some(PerformanceMode::Balanced) => [246, 190, 0],
        Some(PerformanceMode::Extreme) => [234, 106, 90],
        Some(PerformanceMode::User) => [255, 120, 170],
        None => [143, 158, 170],
    }
}

pub(super) fn mode_color(mode: Option<PerformanceMode>) -> Color32 {
    let [red, green, blue] = mode_rgb(mode);
    Color32::from_rgb(red, green, blue)
}

pub(super) fn mode_from_value(value: u32) -> Option<PerformanceMode> {
    match value {
        0x80 => Some(PerformanceMode::Quiet),
        0x00 => Some(PerformanceMode::Balanced),
        0x10 => Some(PerformanceMode::Extreme),
        0xA0 => Some(PerformanceMode::User),
        _ => None,
    }
}

pub(super) fn mode_segment(
    ui: &mut egui::Ui,
    label: &str,
    mode: PerformanceMode,
    current: Option<PerformanceMode>,
    width: f32,
) -> bool {
    let selected = current.is_some_and(|current| mode_name(current) == mode_name(mode));
    let response = segment_button(ui, label, mode_color(Some(mode)), selected, width);
    if mode == PerformanceMode::User {
        response.on_hover_text(tr_text(EXTRA_MODE_HELP))
    } else {
        response
    }
    .clicked()
}

/// Botón de modo con punto de color; relleno de acento cuando está activo.
pub(super) fn segment_button(
    ui: &mut egui::Ui,
    label: &str,
    dot: Color32,
    selected: bool,
    width: f32,
) -> egui::Response {
    let color = if selected { Color32::BLACK } else { dot };
    let mut job = egui::text::LayoutJob::default();
    job.append(
        "● ",
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::proportional(9.0),
            color,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.append(
        label,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::new(14.0, bar_label_family()),
            color: if selected { Color32::BLACK } else { text() },
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    let button = egui::Button::new(job)
        .fill(if selected { ACCENT } else { panel_alt() })
        .stroke(egui::Stroke::new(
            1.0,
            if selected { ACCENT } else { line() },
        ));
    ui.add_sized([width, 40.0], button)
}

/// S5: el firmware la tiene preasignada a ciclar el modo térmico, como Fn+F5.
pub(super) const FIRMWARE_MODE_KEY: usize = 4;
/// Una misma tecla o flecha repetida antes de este plazo es un rebote de la barra capacitiva:
/// una sola pulsación llega como dos flancos separados unos 190 ms.
pub(super) const BAR_PRESS_DEBOUNCE: Duration = Duration::from_millis(350);
/// Tiempo durante el que se vigila el modo elegido con S5 frente al ciclo del firmware.
pub(super) const MODE_REASSERT_WINDOW: Duration = Duration::from_secs(2);
/// Intervalo entre lecturas del modo durante esa vigilancia.
pub(super) const MODE_REASSERT_INTERVAL: Duration = Duration::from_millis(150);

/// Margen tras la vigilancia en el que se ignoran lecturas del modo pedidas durante el ciclo:
/// `mode_worker` lee cada 2 s y su mensaje puede llegar después.
pub(super) const MODE_REASSERT_GRACE: Duration = Duration::from_millis(2500);

/// Vigilancia del modo elegido con S5.
pub(super) struct ModeReassert {
    pub(super) target: PerformanceMode,
    /// Fin de las lecturas y correcciones.
    pub(super) until: Instant,
    /// Fin del período en que las lecturas del worker no cambian el estado.
    pub(super) ignore_until: Instant,
    pub(super) next_check: Instant,
}

impl ModeReassert {
    pub(super) fn new(target: PerformanceMode, now: Instant) -> Self {
        Self {
            target,
            until: now + MODE_REASSERT_WINDOW,
            ignore_until: now + MODE_REASSERT_WINDOW + MODE_REASSERT_GRACE,
            next_check: now + MODE_REASSERT_INTERVAL,
        }
    }
}

/// Verdadero si `control` repite la pulsación anterior dentro del plazo de rebote.
pub(super) fn is_bar_bounce(
    previous: Option<(usize, Instant)>,
    control: usize,
    now: Instant,
) -> bool {
    previous.is_some_and(|(previous_control, time)| {
        previous_control == control && now.saturating_duration_since(time) < BAR_PRESS_DEBOUNCE
    })
}

/// Modo del EC que deja una acción de tecla S, si elige uno.
pub(super) fn thermal_target_for_action(action: u8) -> Option<PerformanceMode> {
    managed_mode_for_action(action)
        .map(|mode| mode.fans)
        .or_else(|| mode_for_action(action))
}
