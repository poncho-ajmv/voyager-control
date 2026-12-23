//! Catálogo de widgets, controles de rotación y geometría de widgets LCD.

use super::*;

pub(super) fn bar_key_outline(
    center: egui::Pos2,
    half_width: f32,
    half_height: f32,
    grow: f32,
) -> [Vec<egui::Pos2>; 2] {
    let half_width = half_width * (1.0 + grow);
    let half_height = half_height * (1.0 + grow);
    let gap = half_width * 0.33;
    let shoulder = half_height * 0.42;
    [
        vec![
            egui::pos2(center.x - gap, center.y - half_height),
            egui::pos2(center.x - half_width, center.y - shoulder),
            egui::pos2(center.x - half_width, center.y + shoulder),
            egui::pos2(center.x - gap, center.y + half_height),
        ],
        vec![
            egui::pos2(center.x + gap, center.y - half_height),
            egui::pos2(center.x + half_width, center.y - shoulder),
            egui::pos2(center.x + half_width, center.y + shoulder),
            egui::pos2(center.x + gap, center.y + half_height),
        ],
    ]
}

pub(super) fn widget_name(kind: u8) -> &'static str {
    match kind {
        1 | 2 => "Reloj",
        3 => "Día",
        4 => "Batería",
        5 => "Carga de CPU",
        6 => "Temp. EC",
        7 => "Memoria RAM",
        8 => "Fecha",
        9 => "Día + fecha",
        10 => "Reloj dual",
        11 => "Hora UTC",
        12 => "Perfil activo",
        13 => "Texto fijo",
        14 => "Estado de conexión",
        15 => "Gráfica CPU",
        16 => "Gráfica RAM",
        17 => "Gráfica batería",
        18 => "Gráfica GPU",
        19 => "CPU + GPU",
        20 => "CPU + RAM",
        21 => "Temp. GPU",
        22 => "Red",
        23 => "Disco",
        24 => "Medidor CPU",
        25 => "Batería grande",
        26 => "Temp. equipo",
        _ => "Widget",
    }
}

pub(super) const WIDGET_PALETTE_GROUPS: [(u8, &str); 4] = [
    (0, "Reloj y fecha"),
    (1, "Sensores"),
    (2, "Gráficas"),
    (3, "Texto y sistema"),
];

pub(super) fn widget_palette_kinds(group: u8) -> &'static [u8] {
    match group {
        1 => &[4, 5, 7, 6, 12],
        2 => &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26],
        3 => &[14, 11, 13],
        _ => &[1, 10, 3, 8, 9],
    }
}

pub(super) fn widget_available(kind: u8, gpu: bool) -> bool {
    gpu || !matches!(kind, 18 | 19 | 21)
}

pub(super) fn widget_palette_hint(kind: u8) -> &'static str {
    match kind {
        1 => "hora y minutos",
        3 => "día de la semana",
        4 => "nivel y etiqueta",
        5 => "uso en %",
        6 => "sensor de zona",
        7 => "uso en %",
        8 => "día y mes",
        9 => "día con fecha",
        10 => "local y zona 2",
        11 => "sin zona",
        12 => "sigla o nombre",
        13 => "hasta 8 letras",
        14 => "barra conectada",
        15 => "historial 1 min",
        16 => "historial 1 min",
        17 => "historial 1 min",
        18 => "uso del motor 3D",
        19 => "dos líneas",
        20 => "CPU y memoria",
        21 => "grados del motor",
        22 => "bajada y subida",
        23 => "actividad del disco",
        24 => "barra grande",
        25 => "carga y tiempo",
        26 => "temperatura del equipo",
        _ => "",
    }
}

pub(super) fn widget_palette_tile(
    ui: &mut egui::Ui,
    kind: u8,
    width: f32,
    gpu: bool,
    language: Language,
) -> bool {
    let enabled = widget_available(kind, gpu);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 44.0), egui::Sense::click());
    let hot = enabled && response.hovered();
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect(
        rect,
        6.0,
        if hot { panel_alt() } else { console() },
        egui::Stroke::new(
            1.0,
            if hot {
                ACCENT
            } else {
                line().gamma_multiply(if enabled { 0.45 } else { 0.25 })
            },
        ),
        egui::StrokeKind::Inside,
    );
    let icon = egui::Rect::from_min_size(
        rect.min + egui::vec2(8.0, (rect.height() - 24.0) / 2.0),
        egui::vec2(46.0, 24.0),
    );
    painter.rect_filled(icon, 3.0, Color32::BLACK);
    draw_widget_icon(&painter, icon, kind, language);
    if !enabled {
        painter.rect_filled(icon, 3.0, Color32::from_black_alpha(120));
    }
    painter.text(
        egui::pos2(rect.min.x + 62.0, rect.min.y + 8.0),
        egui::Align2::LEFT_TOP,
        language.tr(widget_name(kind)).into_owned(),
        egui::FontId::proportional(11.0),
        if enabled { text() } else { muted() },
    );
    painter.text(
        egui::pos2(rect.min.x + 62.0, rect.min.y + 24.0),
        egui::Align2::LEFT_TOP,
        language.tr(widget_palette_hint(kind)).into_owned(),
        egui::FontId::proportional(10.5),
        muted(),
    );
    if !enabled {
        return false;
    }
    if hot {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

pub(super) fn draw_widget_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    kind: u8,
    language: Language,
) {
    let center = rect.center();
    let white = Color32::WHITE;
    let text = |value: &str, size: f32| {
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            value,
            egui::FontId::monospace(size),
            white,
        );
    };
    match kind {
        1 => text("12:03", 8.0),
        2 => text("12:03", 10.0),
        3 => text(
            if language == Language::English {
                "MON"
            } else {
                "LUN"
            },
            9.0,
        ),
        4 => {
            let mut x = center.x - 13.0;
            for index in 0..5 {
                let seg =
                    egui::Rect::from_min_size(egui::pos2(x, center.y - 5.0), egui::vec2(4.0, 10.0));
                painter.rect_filled(
                    seg,
                    0.5,
                    if index < 4 {
                        white
                    } else {
                        Color32::from_gray(70)
                    },
                );
                x += 5.5;
            }
        }
        5 => {
            let mut x = center.x - 8.0;
            for height in [5.0, 9.0, 12.0] {
                let bar = egui::Rect::from_min_size(
                    egui::pos2(x, center.y + 6.0 - height),
                    egui::vec2(3.5, height),
                );
                painter.rect_filled(bar, 0.5, white);
                x += 5.5;
            }
        }
        6 => text("45°", 9.0),
        7 => {
            for (row, column) in [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
                let chip = egui::Rect::from_min_size(
                    egui::pos2(center.x - 9.0 + column * 11.0, center.y - 8.0 + row * 9.0),
                    egui::vec2(7.0, 6.0),
                );
                painter.rect_filled(chip, 1.0, white);
            }
        }
        8 => text("24/11", 8.0),
        9 => text(
            if language == Language::English {
                "MON 24"
            } else {
                "LUN 24"
            },
            7.0,
        ),
        10 => {
            painter.text(
                egui::pos2(center.x, center.y - 6.0),
                egui::Align2::CENTER_CENTER,
                "12:03",
                egui::FontId::monospace(6.5),
                white,
            );
            painter.text(
                egui::pos2(center.x, center.y + 3.0),
                egui::Align2::CENTER_CENTER,
                "03:03",
                egui::FontId::monospace(6.5),
                Color32::from_gray(150),
            );
        }
        11 => text("UTC", 8.0),
        12 => text(
            if language == Language::English {
                "QUI"
            } else {
                "SIL"
            },
            8.0,
        ),
        13 => text("VOY", 8.0),
        14 => text(
            if language == Language::English {
                "ON"
            } else {
                "CON"
            },
            8.0,
        ),
        15..=23 => draw_graph_icon(painter, rect),
        24 => draw_gauge_icon(painter, rect),
        25 => draw_battery_icon(painter, rect),
        _ => {}
    }
}

pub(super) fn draw_graph_icon(painter: &egui::Painter, rect: egui::Rect) {
    let points = [
        egui::pos2(rect.left() + 6.0, rect.center().y + 6.0),
        egui::pos2(rect.left() + 14.0, rect.center().y - 2.0),
        egui::pos2(rect.left() + 20.0, rect.center().y + 4.0),
        egui::pos2(rect.left() + 28.0, rect.center().y - 6.0),
        egui::pos2(rect.left() + 36.0, rect.center().y - 1.0),
    ];
    painter.add(egui::Shape::line(
        points.to_vec(),
        egui::Stroke::new(1.5, Color32::WHITE),
    ));
}

pub(super) fn draw_gauge_icon(painter: &egui::Painter, rect: egui::Rect) {
    let bar = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.center().y - 4.0),
        egui::vec2(34.0, 8.0),
    );
    painter.rect_stroke(
        bar,
        2.0,
        egui::Stroke::new(1.0, Color32::from_gray(110)),
        egui::StrokeKind::Inside,
    );
    let filled = egui::Rect::from_min_size(bar.min + egui::vec2(2.0, 2.0), egui::vec2(18.0, 4.0));
    painter.rect_filled(filled, 1.0, Color32::WHITE);
}

pub(super) fn draw_battery_icon(painter: &egui::Painter, rect: egui::Rect) {
    let body = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, rect.center().y - 5.0),
        egui::vec2(28.0, 10.0),
    );
    painter.rect_stroke(
        body,
        1.0,
        egui::Stroke::new(1.0, Color32::WHITE),
        egui::StrokeKind::Inside,
    );
    let tip = egui::Rect::from_min_size(
        egui::pos2(body.right(), body.center().y - 2.0),
        egui::vec2(3.0, 4.0),
    );
    painter.rect_filled(tip, 0.5, Color32::WHITE);
    let filled = egui::Rect::from_min_size(body.min + egui::vec2(2.0, 2.0), egui::vec2(16.0, 6.0));
    painter.rect_filled(filled, 0.5, Color32::WHITE);
}

pub(super) fn widget_scale(kind: u8, base: u32) -> u32 {
    let base = base.clamp(1, 4);
    if kind == 2 { (base * 2).min(5) } else { base }
}

pub(super) const ROTATE_PRESETS: [(u16, &str); 6] = [
    (5, "5 s"),
    (10, "10 s"),
    (30, "30 s"),
    (60, "1 min"),
    (300, "5 min"),
    (600, "10 min"),
];

pub(super) fn rotate_is_custom(secs: u16) -> bool {
    !ROTATE_PRESETS.iter().any(|(value, _)| *value == secs)
}

pub(super) fn format_secs(secs: u16) -> String {
    if secs < 60 {
        return format!("{secs} s");
    }
    if secs >= 3600 {
        let hours = secs / 3600;
        let minutes = secs % 3600 / 60;
        return if minutes == 0 {
            format!("{hours} h")
        } else {
            format!("{hours} h {minutes} min")
        };
    }
    let minutes = secs / 60;
    let rest = secs % 60;
    if rest == 0 {
        format!("{minutes} min")
    } else {
        format!("{minutes} min {rest} s")
    }
}

pub(super) fn countdown_text(secs: u16) -> String {
    if secs >= 3600 {
        return format!("{}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60);
    }
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub(super) fn rotate_slider(ui: &mut egui::Ui, secs: &mut u16) -> bool {
    let width = ui.available_width().max(80.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::click_and_drag());
    let fraction = rotate_fraction(*secs);
    let travel = (rect.width() - 14.0).max(0.0);
    let center = egui::pos2(rect.left() + 7.0 + travel * fraction, rect.center().y);
    if center.x > rect.left() + 7.0 {
        ui.painter().line_segment(
            [
                egui::pos2(rect.left(), rect.center().y),
                egui::pos2(center.x - 7.0, rect.center().y),
            ],
            egui::Stroke::new(3.0, line()),
        );
    }
    ui.painter()
        .circle_stroke(center, 7.0, egui::Stroke::new(2.5, ACCENT));
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut changed = false;
    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let value = rotate_value(((pos.x - rect.left() - 7.0) / travel).clamp(0.0, 1.0));
        if value != *secs {
            *secs = value;
            changed = true;
        }
    }
    changed
}

pub(super) fn rotate_fraction(secs: u16) -> f32 {
    let min = f64::from(LCD_ROTATE_SECS_RANGE.0).ln();
    let max = f64::from(LCD_ROTATE_SECS_RANGE.1).ln();
    let value = f64::from(secs.clamp(LCD_ROTATE_SECS_RANGE.0, LCD_ROTATE_SECS_RANGE.1)).ln();
    ((value - min) / (max - min)) as f32
}

pub(super) fn rotate_value(fraction: f32) -> u16 {
    let min = f64::from(LCD_ROTATE_SECS_RANGE.0).ln();
    let max = f64::from(LCD_ROTATE_SECS_RANGE.1).ln();
    let value = (min + f64::from(fraction.clamp(0.0, 1.0)) * (max - min)).exp();
    (value.round() as u16).clamp(LCD_ROTATE_SECS_RANGE.0, LCD_ROTATE_SECS_RANGE.1)
}

pub(super) fn settings_switch(
    ui: &mut egui::Ui,
    on: bool,
    label: &str,
    color: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(38.0, 22.0), egui::Sense::click());
    ui.painter()
        .rect_filled(rect, 11.0, if on { color } else { panel_alt() });
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            on,
            tr_text(label),
        )
    });
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            12.0,
            egui::Stroke::new(1.0, color),
            egui::StrokeKind::Outside,
        );
    }
    let knob_x = if on {
        rect.right() - 11.0
    } else {
        rect.left() + 11.0
    };
    ui.painter().circle_filled(
        egui::pos2(knob_x, rect.center().y),
        8.0,
        if on {
            egui::Color32::from_rgb(26, 32, 38)
        } else {
            muted()
        },
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub(super) fn align_button(ui: &mut egui::Ui, label: &str, tip: &str, active: bool) -> bool {
    let button =
        egui::Button::new(plain_text(tr_text(label)).size(11.0)).min_size(egui::vec2(0.0, 22.0));
    let button = if active {
        button
            .fill(selected_row())
            .stroke(egui::Stroke::new(1.0, ACCENT))
    } else {
        button
    };
    ui.add(button).on_hover_text(tr_text(tip)).clicked()
}

pub(super) const CLOCK_MERIDIEM_PIXELS: u32 = 18;

pub(super) fn scale_lcd_pixels(pixels: u32, percent: u32) -> u32 {
    (pixels * percent + 50) / 100
}

pub(super) fn clock_glyph_width(widget: &LcdWidget) -> u32 {
    if widget.seconds { 48 } else { 30 }
}

pub(super) fn clock_meridiem_width(widget: &LcdWidget) -> u32 {
    if widget.option && widget.meridiem {
        CLOCK_MERIDIEM_PIXELS
    } else {
        0
    }
}

pub(super) fn max_clock_percent(widget: &LcdWidget) -> u16 {
    let width = u32::from(DISPLAY_WIDTH) - clock_meridiem_width(widget);
    let unpadded =
        ((width * 100 + 49) / clock_glyph_width(widget)).min(u32::from(WIDGET_PERCENT_MAX));
    if widget.style != 1 {
        return unpadded as u16;
    }
    (u32::from(WIDGET_PERCENT_MIN)..=unpadded)
        .rev()
        .find(|&percent| {
            scale_lcd_pixels(clock_glyph_width(widget), percent) + 2 * scale_lcd_pixels(1, percent)
                <= width
        })
        .unwrap_or(u32::from(WIDGET_PERCENT_MIN)) as u16
}

pub(super) fn max_widget_percent(widget: &LcdWidget) -> u16 {
    if matches!(widget.kind, 1 | 2) {
        return max_clock_percent(widget);
    }
    let mut min = WIDGET_PERCENT_MIN;
    let mut max = if lcd_graph_is_compact(widget) {
        200
    } else {
        400
    };
    while min < max {
        let candidate = min + (max - min).div_ceil(2);
        let percent = u32::from(candidate);
        if widget_width(widget, percent) <= u32::from(DISPLAY_WIDTH)
            && widget_height(widget, percent) <= u32::from(DISPLAY_HEIGHT)
        {
            min = candidate;
        } else {
            max = candidate - 1;
        }
    }
    min
}

pub(super) fn widget_percent(widget: &LcdWidget) -> u16 {
    let legacy = || 100 * widget_scale(widget.kind, u32::from(widget.scale)) as u16;
    widget
        .size_percent
        .unwrap_or_else(legacy)
        .clamp(WIDGET_PERCENT_MIN, max_widget_percent(widget))
}

pub(super) fn clock_geometry(widget: &LcdWidget) -> (u32, u32, u32, u32) {
    let percent = u32::from(widget_percent(widget));
    let width = scale_lcd_pixels(clock_glyph_width(widget), percent);
    let suffix = clock_meridiem_width(widget);
    let height = scale_lcd_pixels(8, percent);
    let pad = if widget.style == 1 {
        scale_lcd_pixels(1, percent)
    } else {
        0
    };
    (width, suffix, height, pad)
}

pub(super) fn draw_local_clock(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    (center_x, center_y): (u32, u32),
    (hour, minute, second): (u16, u16, u16),
) {
    let (width, suffix, height, pad) = clock_geometry(widget);
    let (box_w, box_h) = (width + suffix + 2 * pad, height + 2 * pad);
    let (x, y) = centered_box(center_x, center_y, box_w, box_h);
    if pad > 0 {
        fill_rect(frame, x, y, box_w, box_h, GRAPH_PEN);
    }
    let (x, y) = (x + pad, y + pad);
    let pen = if pad > 0 { [0, 0, 0] } else { GRAPH_PEN };
    let time = clock_text(hour, minute, second, widget.seconds, widget.option);
    draw_bitmap_text_percent(frame, &time, x, y, u32::from(widget_percent(widget)), pen);
    if suffix > 0 {
        let suffix_ink = if pad > 0 { pen } else { GRAPH_SOFT };
        draw_bitmap_text(
            frame,
            meridiem_suffix(hour),
            x + width + 6,
            y + height - 8,
            1,
            suffix_ink,
        );
    }
}

pub(super) fn clock_suffix_scale(percent: u32) -> u32 {
    (percent / 3).max(1)
}

pub(super) fn secondary_text_percent(percent: u32) -> u32 {
    (percent / 2).max(100)
}

pub(super) fn widget_width(widget: &LcdWidget, percent: u32) -> u32 {
    if matches!(widget.kind, 15..=26) {
        return u32::from(DISPLAY_WIDTH);
    }
    let characters = match widget.kind {
        1 | 2 => 5 + if widget.seconds { 3 } else { 0 },
        3 => 3,
        4 | 5 | 7 => {
            if widget.option {
                8
            } else {
                4
            }
        }
        6 => {
            if widget.option {
                9
            } else {
                4
            }
        }
        8 => 5,
        9 => 9,
        10 => 5,
        11 => {
            if widget.seconds {
                12
            } else {
                9
            }
        }
        12 => match widget.style {
            2 | 3 => 11,
            4 => 4,
            6 => 2,
            _ => 3,
        },
        13 => widget.text.chars().count().max(1) as u32,
        14 => 3,
        _ => 0,
    };
    let mut width = scale_lcd_pixels(characters * 6, percent);
    if matches!(widget.kind, 1 | 2) && widget.meridiem {
        width += 18 * clock_suffix_scale(percent / 100);
    }
    if matches!(widget.kind, 4..=7) {
        width = match (widget.kind, sensor_style(widget.kind, widget.style)) {
            (4, 2) => width + 40,
            (6, 2) => width + 16,
            (5 | 7, 2) => width.max(104),
            _ => width,
        };
    }
    if widget.style == 1 && matches!(widget.kind, 3 | 8..=14) {
        width += 2 * scale_lcd_pixels(1, percent);
    }
    width
}

pub(super) fn widget_height(widget: &LcdWidget, percent: u32) -> u32 {
    let pixels = |value| scale_lcd_pixels(value, percent);
    let height = match widget.kind {
        15..=26 => u32::from(DISPLAY_HEIGHT),
        10 => pixels(18),
        12 if widget.style == 5 => pixels(3) + pixels(8),
        4..=7 => match (widget.kind, sensor_style(widget.kind, widget.style)) {
            (_, 1) => pixels(7) + pixels(2) + pixels(3),
            (4, 2) | (6, 2) => 44.max(pixels(8)),
            (4, 3) => pixels(7) + pixels(2) + scale_lcd_pixels(7, secondary_text_percent(percent)),
            (5 | 7, 2) => pixels(7) + 13,
            _ => pixels(8),
        },
        _ => pixels(8),
    };
    height
        + if widget.style == 1 && matches!(widget.kind, 3 | 8..=14) {
            2 * pixels(1)
        } else {
            0
        }
}

pub(super) fn max_widget_scale(widget: &LcdWidget) -> u8 {
    if matches!(widget.kind, 1 | 2) {
        return (1..=4)
            .rev()
            .find(|&percent| {
                widget_width(widget, 100 * widget_scale(widget.kind, u32::from(percent)))
                    <= u32::from(DISPLAY_WIDTH)
            })
            .unwrap_or(1);
    }
    (max_widget_percent(widget) / 100) as u8
}

pub(super) fn lcd_snap_axis(
    moving: egui::Rect,
    targets: impl Iterator<Item = egui::Rect>,
    axis: usize,
) -> Option<(f32, f32)> {
    pub(super) const SNAP_DISTANCE: f32 = 7.0;
    let landmarks = |rect: egui::Rect| [rect.min[axis], rect.center()[axis], rect.max[axis]];
    let source = landmarks(moving);
    targets
        .flat_map(|target| landmarks(target).into_iter().zip(source))
        .map(|(target, source)| (target - source, target))
        .filter(|(distance, _)| distance.abs() <= SNAP_DISTANCE)
        .min_by(|(a, _), (b, _)| a.abs().total_cmp(&b.abs()))
}

pub(super) fn lcd_alignment_guide(
    painter: &egui::Painter,
    rect: egui::Rect,
    axis: usize,
    position: f32,
    color: Color32,
) {
    let mut start = rect.min;
    let mut end = rect.max;
    start[axis] = position;
    end[axis] = position;
    painter.extend(egui::Shape::dashed_line(
        &[start, end],
        egui::Stroke::new(1.0, color),
        5.0,
        4.0,
    ));
}

pub(super) fn widget_block_rect(preview: egui::Rect, widget: &LcdWidget) -> egui::Rect {
    let [x, y, width, height] = lcd_widget_rect(widget);
    let pixels = preview.size() / egui::vec2(f32::from(DISPLAY_WIDTH), f32::from(DISPLAY_HEIGHT));
    egui::Rect::from_min_size(
        preview.min + pixels * egui::vec2(x as f32, y as f32),
        pixels * egui::vec2(width as f32, height as f32),
    )
}

pub(super) fn lcd_widget_rect(widget: &LcdWidget) -> [u32; 4] {
    if matches!(widget.kind, 15..=26) {
        return lcd_graph_rect(widget);
    }
    if let Some([width, height]) = widget.canvas_size {
        return [
            u32::from(widget.x),
            u32::from(widget.y),
            u32::from(width),
            u32::from(height),
        ];
    }
    lcd_native_widget_rect(
        widget,
        u32::from(widget.x) * u32::from(DISPLAY_WIDTH) / 100,
        u32::from(widget.y) * u32::from(DISPLAY_HEIGHT) / 100,
    )
}

pub(super) fn lcd_native_widget_rect(widget: &LcdWidget, center_x: u32, center_y: u32) -> [u32; 4] {
    let (width, height) = if matches!(widget.kind, 1 | 2) {
        let (main, suffix, height, pad) = clock_geometry(widget);
        (main + suffix + 2 * pad, height + 2 * pad)
    } else {
        let percent = u32::from(widget_percent(widget));
        (
            widget_width(widget, percent),
            widget_height(widget, percent),
        )
    };
    let [min_width, min_height] = LCD_WIDGET_MIN_SIZE.map(u32::from);
    let width = width.clamp(min_width, u32::from(DISPLAY_WIDTH));
    let height = height.clamp(min_height, u32::from(DISPLAY_HEIGHT));
    let (x, y) = centered_box(center_x, center_y, width, height);
    [x, y, width, height]
}
