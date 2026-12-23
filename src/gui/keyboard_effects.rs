//! Efectos RGB del teclado y generación de cuadros de color.

use super::*;

pub(super) const KEYBOARD_REACTIVE_FADE: Duration = Duration::from_millis(220);
pub(super) const KEYBOARD_RIPPLE_DURATION: Duration = Duration::from_millis(1050);
pub(super) const KEYBOARD_RAIN: u8 = 8;
pub(super) const KEYBOARD_RAIN_SPEED: f32 = 0.95;
pub(super) const KEYBOARD_DIRECTIONS: [(KeyboardDirection, &str); 4] = [
    (KeyboardDirection::Right, "Izquierda a derecha"),
    (KeyboardDirection::Left, "Derecha a izquierda"),
    (KeyboardDirection::Down, "Arriba hacia abajo"),
    (KeyboardDirection::Up, "Abajo hacia arriba"),
];
pub(super) const KEYBOARD_RAIN_AXES: [(KeyboardDirection, &str); 2] = [
    (KeyboardDirection::Right, "Horizontal"),
    (KeyboardDirection::Down, "Vertical"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyboardEffectGroup {
    Fixed,
    Animated,
    Reactive,
}

pub(super) struct KeyboardEffect {
    pub(super) mode: u8,
    pub(super) group: KeyboardEffectGroup,
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) colors: u8,
    pub(super) directional: bool,
    pub(super) sample: [[u8; 3]; 2],
}

pub(super) const fn keyboard_option(
    mode: u8,
    group: KeyboardEffectGroup,
    name: &'static str,
    description: &'static str,
    colors: u8,
    directional: bool,
    sample: [[u8; 3]; 2],
) -> KeyboardEffect {
    KeyboardEffect {
        mode,
        group,
        name,
        description,
        colors,
        directional,
        sample,
    }
}

pub(super) use KeyboardEffectGroup::{Animated, Fixed, Reactive};
pub(super) const KEYBOARD_EFFECTS: [KeyboardEffect; 14] = [
    keyboard_option(
        0,
        Fixed,
        "Estático",
        "Un color uniforme en todas las teclas.",
        1,
        false,
        [[88, 211, 227]; 2],
    ),
    keyboard_option(
        KEYBOARD_GRADIENT,
        Fixed,
        "Degradado A/B",
        "Dos colores fijos a lo largo del teclado.",
        2,
        true,
        [[87, 232, 211], [173, 114, 252]],
    ),
    keyboard_option(
        4,
        Fixed,
        "Apagado",
        "Apaga la iluminación de las teclas.",
        0,
        false,
        [[70, 82, 96]; 2],
    ),
    keyboard_option(
        KEYBOARD_AURORA,
        Animated,
        "Aurora A/B",
        "Dos colores se desplazan en franjas suaves por el teclado.",
        2,
        true,
        [[87, 232, 211], [173, 114, 252]],
    ),
    keyboard_option(
        KEYBOARD_COMET,
        Animated,
        "Cometa",
        "Una franja de luz recorre las teclas y deja una estela.",
        1,
        true,
        [[35, 61, 79], [133, 230, 252]],
    ),
    keyboard_option(
        7,
        Animated,
        "Arcoíris",
        "Un espectro multicolor en movimiento.",
        0,
        true,
        [[244, 130, 184], [127, 220, 135]],
    ),
    keyboard_option(
        6,
        Animated,
        "Onda",
        "Un color sube y baja de intensidad en ondas.",
        1,
        true,
        [[55, 105, 143], [126, 197, 250]],
    ),
    keyboard_option(
        1,
        Animated,
        "Respiración",
        "Todo el teclado se ilumina y se atenúa lentamente.",
        1,
        false,
        [[46, 94, 88], [125, 226, 193]],
    ),
    keyboard_option(
        5,
        Animated,
        "Pulso",
        "Todo el teclado late con ciclos cortos.",
        1,
        false,
        [[45, 56, 73], [210, 223, 238]],
    ),
    keyboard_option(
        KEYBOARD_RAIN,
        Animated,
        "Lluvia",
        "Gotas de luz recorren el teclado y se desvanecen.",
        1,
        true,
        [[91, 133, 160], [126, 228, 177]],
    ),
    keyboard_option(
        2,
        Animated,
        "Ciclo de color",
        "Todo el teclado recorre el espectro al mismo tiempo.",
        0,
        false,
        [[169, 132, 251], [114, 215, 226]],
    ),
    keyboard_option(
        3,
        Animated,
        "Mezcla A/B",
        "Todo el teclado alterna gradualmente entre dos colores.",
        2,
        false,
        [[246, 184, 102], [213, 117, 181]],
    ),
    keyboard_option(
        9,
        Reactive,
        "Reactiva",
        "Al pulsar una tecla, esa tecla se ilumina y se desvanece.",
        1,
        false,
        [[53, 97, 129], [132, 220, 244]],
    ),
    keyboard_option(
        KEYBOARD_RIPPLE,
        Reactive,
        "Onda al teclear",
        "Cada pulsación origina una onda en las teclas cercanas.",
        1,
        false,
        [[118, 165, 244], [48, 77, 118]],
    ),
];

pub(super) fn keyboard_ripple_frame(
    settings: &KeyboardSettings,
    presses: &[Option<Instant>; KEYBOARD_LED_COUNT],
    now: Instant,
) -> Vec<[u8; 3]> {
    let positions = crate::keyboard::lighting_positions();
    let pulses: Vec<_> = presses
        .iter()
        .zip(positions)
        .filter_map(|(press, position)| {
            let age = now.saturating_duration_since((*press)?);
            (age < KEYBOARD_RIPPLE_DURATION).then_some((
                *position,
                age.as_secs_f32() / KEYBOARD_RIPPLE_DURATION.as_secs_f32(),
            ))
        })
        .collect();
    let mut frame = vec![[0, 0, 0]; KEYBOARD_LED_COUNT];
    if pulses.is_empty() {
        return frame;
    }
    for (rgb, &[x, y]) in frame.iter_mut().zip(positions) {
        let level = pulses
            .iter()
            .map(|&([origin_x, origin_y], progress)| {
                let distance = (x - origin_x).hypot((y - origin_y) * 0.48);
                (1.0 - (distance - progress * 0.9).abs() * 10.0).max(0.0) * (1.0 - progress)
            })
            .fold(0.0_f32, f32::max);
        *rgb = scale_color(settings.color, level);
    }
    frame
}

pub(super) fn keyboard_effect(mode: u8) -> &'static KeyboardEffect {
    KEYBOARD_EFFECTS
        .iter()
        .find(|effect| effect.mode == mode)
        .unwrap_or(&KEYBOARD_EFFECTS[0])
}

pub(super) fn keyboard_effect_button(
    ui: &mut egui::Ui,
    effect: &KeyboardEffect,
    active: bool,
    width: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 32.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let border = if active || response.has_focus() {
        accent_text()
    } else {
        line()
    };
    let fill = if active {
        selected_row()
    } else if response.hovered() {
        panel_alt()
    } else {
        console()
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        5.0,
        fill,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let swatch = egui::Rect::from_center_size(
        rect.left_center() + egui::vec2(16.0, 0.0),
        egui::vec2(17.0, 8.0),
    );
    let [[r, g, b], [r2, g2, b2]] = effect.sample;
    paint_led_track(
        painter,
        swatch,
        Color32::from_rgb(r, g, b),
        Color32::from_rgb(r2, g2, b2),
    );
    let name = tr_text(effect.name);
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.clone(),
        egui::FontId::proportional(12.0),
        if active { accent_text() } else { text() },
    );
    job.wrap.max_width = (rect.width() - 32.0).max(1.0);
    job.wrap.max_rows = 1;
    let galley = painter.layout_job(job);
    painter.galley(
        rect.left_center() + egui::vec2(28.0, -galley.size().y / 2.0),
        galley,
        text(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), active, &name)
    });
    response.on_hover_text(name).clicked()
}

pub(super) fn draw_keyboard_effect_colors(
    ui: &mut egui::Ui,
    count: u8,
    settings: &mut KeyboardSettings,
    editor_id: egui::Id,
) {
    let mut open = ui.data(|data| data.get_temp::<usize>(editor_id));
    let slots = if count == 2 {
        &[("Color A", settings.color), ("Color B", settings.second)][..]
    } else {
        &[("Color", settings.color)][..]
    };
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let button_width = (width - 5.0 * (slots.len() - 1) as f32) / slots.len() as f32;
        for (index, &(label, [r, g, b])) in slots.iter().enumerate() {
            let active = open == Some(index);
            let name = tr_text(label);
            let hex = format!("#{r:02X}{g:02X}{b:02X}");
            let response = ui.add_sized(
                [button_width, 40.0],
                estado_control_button(plain_text("")).stroke(egui::Stroke::new(
                    1.0,
                    if active { accent_text() } else { line() },
                )),
            );
            let painter = ui.painter();
            let swatch = egui::Rect::from_center_size(
                response.rect.left_center() + egui::vec2(15.0, 0.0),
                egui::vec2(15.0, 15.0),
            );
            painter.rect(
                swatch,
                3.0,
                Color32::from_rgb(r, g, b),
                egui::Stroke::new(1.0, line()),
                egui::StrokeKind::Inside,
            );
            let left = response.rect.left_center() + egui::vec2(28.0, 0.0);
            painter.text(
                left - egui::vec2(0.0, 7.0),
                egui::Align2::LEFT_CENTER,
                &name,
                egui::FontId::proportional(11.0),
                muted(),
            );
            painter.text(
                left + egui::vec2(0.0, 7.0),
                egui::Align2::LEFT_CENTER,
                &hex,
                egui::FontId::monospace(12.0),
                text(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    active,
                    format!("{name} {hex}"),
                )
            });
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                open = (!active).then_some(index);
            }
        }
    });
    ui.data_mut(|data| {
        if let Some(index) = open {
            data.insert_temp(editor_id, index);
        } else {
            data.remove::<usize>(editor_id);
        }
    });
    if let Some(index) = open.filter(|&index| index < slots.len()) {
        ui.add_space(4.0);
        let color = if index == 0 {
            &mut settings.color
        } else {
            &mut settings.second
        };
        led_color_selector(ui, ("keyboard-effect-color", index), color, None);
    }
}

pub(super) fn keyboard_mode_uses_speed(mode: u8) -> bool {
    keyboard_effect(mode).group == Animated
}

pub(super) fn keyboard_mode_name(mode: u8) -> &'static str {
    keyboard_effect(mode).name
}

pub(super) fn keyboard_rain_axis(direction: KeyboardDirection) -> KeyboardDirection {
    match direction {
        KeyboardDirection::Right | KeyboardDirection::Left => KeyboardDirection::Right,
        KeyboardDirection::Down | KeyboardDirection::Up => KeyboardDirection::Down,
    }
}

pub(super) fn keyboard_light_coordinates(index: usize) -> [f32; 2] {
    pub(super) const MAIN_KEYS: usize = crate::keyboard::LIGHTING_KEY_COUNT;
    crate::keyboard::lighting_positions()
        .get(index)
        .copied()
        .unwrap_or_else(|| {
            [
                (index - MAIN_KEYS) as f32 / (KEYBOARD_LED_COUNT - MAIN_KEYS - 1) as f32,
                0.5,
            ]
        })
}

pub(super) fn keyboard_light_position(index: usize, direction: KeyboardDirection) -> f32 {
    let [x, y] = keyboard_light_coordinates(index);
    match direction {
        KeyboardDirection::Right => x,
        KeyboardDirection::Left => 1.0 - x,
        KeyboardDirection::Down => y,
        KeyboardDirection::Up => 1.0 - y,
    }
}

pub(super) fn scale_color(color: [u8; 3], factor: f32) -> [u8; 3] {
    color.map(|channel| (f32::from(channel) * factor).round().clamp(0.0, 255.0) as u8)
}

pub(super) fn keyboard_effect_color(
    settings: &KeyboardSettings,
    phase: f32,
    index: usize,
    press: Option<Instant>,
) -> [u8; 3] {
    let speed = f32::from(settings.speed.clamp(10, 200)) / 100.0;
    match settings.mode {
        1 => {
            // Respiración: coseno de 4 s por vuelta con piso del 20 %. Por debajo de
            // eso el LED se apagaba del todo al fondo de cada ciclo y parecía parpadeo.
            let pulse = 0.5 - 0.5 * (phase * speed * std::f32::consts::TAU / 4.0).cos();
            scale_color(settings.color, 0.20 + 0.80 * pulse)
        }
        2 => {
            let [r, g, b] = hsv_to_rgb((phase * speed * 0.06).rem_euclid(1.0), 1.0, 1.0);
            [r, g, b]
        }
        3 => {
            let t = 0.5 - 0.5 * (phase * speed * std::f32::consts::TAU / 3.6).cos();
            keyboard_mix(settings, t)
        }
        4 => [0, 0, 0],
        5 => {
            // Pulso suave (coseno) en vez de encendido/apagado seco: 1,4 s por vuelta.
            let pulse = 0.5 + 0.5 * (phase * speed * std::f32::consts::TAU / 1.4).cos();
            scale_color(settings.color, pulse)
        }
        6 => {
            let position = keyboard_light_position(index, settings.direction);
            let wave = (phase * speed * 1.1 - position * 1.6) * std::f32::consts::TAU;
            let wave = 0.18 + 0.82 * (0.5 + 0.5 * wave.sin());
            scale_color(settings.color, wave)
        }
        7 => {
            let position = keyboard_light_position(index, settings.direction);
            let hue = phase * speed * 0.08 - position * 0.85;
            let [r, g, b] = hsv_to_rgb(hue.rem_euclid(1.0), 1.0, 1.0);
            [r, g, b]
        }
        KEYBOARD_RAIN => {
            let [x, y] = keyboard_light_coordinates(index);
            let (position, lane) = match keyboard_rain_axis(settings.direction) {
                KeyboardDirection::Down => (y, (x * 15.0).floor()),
                _ => (x, (y * 6.0).floor()),
            };
            let drop_offset = (lane * 0.618).fract() * 1.45;
            let tail =
                (phase * speed * KEYBOARD_RAIN_SPEED + drop_offset - position).rem_euclid(1.45);
            let head = (tail / 0.12).min(1.0);
            let trail = (1.0 - (tail - 0.12).max(0.0) / 0.34).max(0.0).powi(2);
            scale_color(settings.color, 0.08 + 0.92 * head * trail)
        }
        9 => {
            let fade = press
                .map(|started| {
                    1.0 - started.elapsed().as_secs_f32() / KEYBOARD_REACTIVE_FADE.as_secs_f32()
                })
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            scale_color(settings.color, fade)
        }
        KEYBOARD_GRADIENT => {
            keyboard_mix(settings, keyboard_light_position(index, settings.direction))
        }
        KEYBOARD_AURORA => {
            let position = keyboard_light_position(index, settings.direction);
            let wave = (position * 1.17 - phase * speed / 5.0) * std::f32::consts::TAU;
            keyboard_mix(settings, 0.5 + 0.5 * wave.sin())
        }
        KEYBOARD_COMET => {
            let position = keyboard_light_position(index, settings.direction);
            let tail = (phase * speed * 0.33 + 0.75 - position).rem_euclid(1.3);
            let head = (tail / 0.06).min(1.0);
            let trail = (1.0 - (tail - 0.06).max(0.0) / 0.42).max(0.0).powi(2);
            scale_color(settings.color, 0.08 + 0.92 * head * trail)
        }
        _ => settings.color,
    }
}

pub(super) fn keyboard_mix(settings: &KeyboardSettings, t: f32) -> [u8; 3] {
    let [r, g, b] = settings.color;
    let [r2, g2, b2] = settings.second;
    let mixed = lerp_color(Color32::from_rgb(r, g, b), Color32::from_rgb(r2, g2, b2), t);
    [mixed.r(), mixed.g(), mixed.b()]
}

pub(super) fn keyboard_frame_colors(
    settings: &KeyboardSettings,
    phase: f32,
    presses: &[Option<Instant>; KEYBOARD_LED_COUNT],
) -> Vec<[u8; 3]> {
    let brightness = settings.brightness.min(100);
    if brightness == 0 {
        return vec![[0; 3]; KEYBOARD_LED_COUNT];
    }
    let mut frame = if settings.mode == KEYBOARD_RIPPLE {
        keyboard_ripple_frame(settings, presses, Instant::now())
    } else {
        presses
            .iter()
            .enumerate()
            .map(|(index, &press)| keyboard_effect_color(settings, phase, index, press))
            .collect()
    };
    if brightness < 100 {
        let factor = f32::from(brightness) / 100.0;
        for color in &mut frame {
            *color = scale_color(*color, factor);
        }
    }
    frame
}

#[cfg(test)]
pub(super) fn keyboard_frame_color(settings: &KeyboardSettings, phase: f32) -> [u8; 3] {
    keyboard_frame_colors(settings, phase, &[None; KEYBOARD_LED_COUNT])[KEYBOARD_LED_COUNT / 2]
}

pub(super) fn corner_inset(radius: f32, distance: f32) -> f32 {
    if distance >= radius {
        return 0.0;
    }
    let delta = radius - distance;
    radius - (radius * radius - delta * delta).max(0.0).sqrt()
}

pub(super) fn lerp_color(from: Color32, to: Color32, t: f32) -> Color32 {
    let blend = |a: u8, b: u8| {
        (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(
        blend(from.r(), to.r()),
        blend(from.g(), to.g()),
        blend(from.b(), to.b()),
    )
}

pub(super) fn paint_sv_field(painter: &egui::Painter, rect: egui::Rect, hue: f32) {
    let radius = 9.0;
    let hue_full = hsv_color(hue, 1.0, 1.0);
    let columns = rect.width().ceil().max(1.0) as usize;
    for index in 0..columns {
        let x = rect.left() + index as f32;
        let width = (rect.right() - x).min(1.0);
        if width <= 0.0 {
            break;
        }
        let u = ((index as f32 + 0.5) / columns as f32).clamp(0.0, 1.0);
        let inset = corner_inset(
            radius,
            (index as f32).min(columns as f32 - 1.0 - index as f32),
        );
        let strip = egui::Rect::from_min_max(
            egui::pos2(x, rect.top() + inset),
            egui::pos2(x + width, rect.bottom() - inset),
        );
        painter.rect_filled(strip, 0.0, lerp_color(Color32::WHITE, hue_full, u));
    }
    let rows = rect.height().ceil().max(1.0) as usize;
    for index in 0..rows {
        let y = rect.top() + index as f32;
        let height = (rect.bottom() - y).min(1.0);
        if height <= 0.0 {
            break;
        }
        let alpha = (((index as f32 + 0.5) / rows as f32) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8;
        let inset = corner_inset(radius, (index as f32).min(rows as f32 - 1.0 - index as f32));
        let strip = egui::Rect::from_min_max(
            egui::pos2(rect.left() + inset, y),
            egui::pos2(rect.right() - inset, y + height),
        );
        painter.rect_filled(strip, 0.0, Color32::from_black_alpha(alpha));
    }
}

pub(super) fn paint_hue_bar(painter: &egui::Painter, rect: egui::Rect) {
    let radius = rect.height() * 0.5;
    let columns = rect.width().ceil().max(1.0) as usize;
    for index in 0..columns {
        let x = rect.left() + index as f32;
        let width = (rect.right() - x).min(1.0);
        if width <= 0.0 {
            break;
        }
        let u = ((index as f32 + 0.5) / columns as f32).clamp(0.0, 1.0);
        let inset = corner_inset(
            radius,
            (index as f32).min(columns as f32 - 1.0 - index as f32),
        );
        let strip = egui::Rect::from_min_max(
            egui::pos2(x, rect.top() + inset),
            egui::pos2(x + width, rect.bottom() - inset),
        );
        painter.rect_filled(strip, 0.0, hsv_color(u, 1.0, 1.0));
    }
}

pub(super) fn control_label(ui: &mut egui::Ui, text: &str) {
    ui.label(rich_text(text).size(11.0).strong().color(muted()));
}

pub(super) fn page_heading(title: &str) -> RichText {
    rich_text(title)
        .size(32.0)
        .color(text())
        .family(bar_label_family())
}

pub(super) fn page_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(page_heading(title));
        ui.label(rich_text(subtitle).size(13.0).color(muted()));
    });
}
