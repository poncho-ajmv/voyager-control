use eframe::egui::{self, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};

const ROW_UNITS: f32 = 15.0;
pub const MAIN_KEY_LED_COUNT: usize = 80;
pub const LIGHTING_KEY_COUNT: usize = MAIN_KEY_LED_COUNT + 1;
pub const PAUSE_SCAN_CODE: u16 = 0xE145;

// Corsair dev-voyager-a1600-keyboard 5.31.99 uses Bragi's KeyboardDefaultLeds with
// model-specific Home/End/PgUp/PgDn assignments. Fn occupies hardware slot 122.
// Rows follow the physical preview; the final slot is the ISO key next to left Shift.
pub const VOYAGER_LED_SLOTS: [usize; LIGHTING_KEY_COUNT] = [
    41, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 73, 76, 53, 30, 31, 32, 33, 34, 35, 36,
    37, 38, 39, 45, 46, 42, 43, 20, 26, 8, 21, 23, 28, 24, 12, 18, 19, 47, 48, 49, 57, 4, 22, 7, 9,
    10, 11, 13, 14, 15, 51, 52, 40, 106, 29, 27, 6, 25, 5, 17, 16, 54, 55, 56, 110, 105, 122, 108,
    107, 44, 111, 109, 80, 82, 81, 79, 100,
];
pub const ANSI_BACKSLASH_SLOT: usize = 49;
pub const ISO_HASH_SLOT: usize = 50;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Cap,
    Modifier,
    Stack,
}

const F_KEY: f32 = 0.9375;

struct Key {
    label: &'static str,
    sub: &'static str,
    units: f32,
    kind: Kind,
}

const fn cap(label: &'static str, units: f32) -> Key {
    Key {
        label,
        sub: "",
        units,
        kind: Kind::Cap,
    }
}

const fn cap_sub(label: &'static str, sub: &'static str) -> Key {
    Key {
        label,
        sub,
        units: 1.0,
        kind: Kind::Cap,
    }
}

const fn cap_sub_wide(label: &'static str, sub: &'static str, units: f32) -> Key {
    Key {
        label,
        sub,
        units,
        kind: Kind::Cap,
    }
}

const fn modifier(label: &'static str, units: f32) -> Key {
    Key {
        label,
        sub: "",
        units,
        kind: Kind::Modifier,
    }
}

const fn function_key(label: &'static str, sub: &'static str) -> Key {
    Key {
        label,
        sub,
        units: F_KEY,
        kind: Kind::Modifier,
    }
}

const fn arrows() -> Key {
    Key {
        label: "",
        sub: "",
        units: 1.0,
        kind: Kind::Stack,
    }
}

const ROWS: [&[Key]; 6] = [
    &[
        function_key("ESC", "lock"),
        function_key("F1", "dim"),
        function_key("F2", "bright"),
        function_key("F3", "lighting_down"),
        function_key("F4", "lighting_up"),
        function_key("F5", "fan"),
        function_key("F6", "mute"),
        function_key("F7", "volume_down"),
        function_key("F8", "volume_up"),
        function_key("F9", "display"),
        function_key("F10", "play_pause"),
        function_key("F11", "previous"),
        function_key("F12", "next"),
        modifier("PRTSC", F_KEY),
        modifier("INSERT", F_KEY),
        function_key("DEL", "cross"),
    ],
    &[
        cap_sub("`", "~"),
        cap_sub("1", "!"),
        cap_sub("2", "@"),
        cap_sub("3", "#"),
        cap_sub("4", "$"),
        cap_sub("5", "%"),
        cap_sub("6", "^"),
        cap_sub("7", "&"),
        cap_sub("8", "*"),
        cap_sub("9", "("),
        cap_sub("0", ")"),
        cap_sub("-", "_"),
        cap_sub("=", "+"),
        modifier("Backspace", 2.0),
    ],
    &[
        modifier("Tab", 1.5),
        cap("Q", 1.0),
        cap("W", 1.0),
        cap("E", 1.0),
        cap("R", 1.0),
        cap("T", 1.0),
        cap("Y", 1.0),
        cap("U", 1.0),
        cap("I", 1.0),
        cap("O", 1.0),
        cap("P", 1.0),
        cap_sub("[", "{"),
        cap_sub("]", "}"),
        cap_sub_wide("\\", "|", 1.5),
    ],
    &[
        modifier("Caps Lock", 1.75),
        cap("A", 1.0),
        cap("S", 1.0),
        cap("D", 1.0),
        cap("F", 1.0),
        cap("G", 1.0),
        cap("H", 1.0),
        cap("J", 1.0),
        cap("K", 1.0),
        cap("L", 1.0),
        cap_sub(";", ":"),
        cap_sub("'", "\""),
        modifier("Enter", 2.25),
    ],
    &[
        modifier("Shift", 2.25),
        cap("Z", 1.0),
        cap("X", 1.0),
        cap("C", 1.0),
        cap("V", 1.0),
        cap("B", 1.0),
        cap("N", 1.0),
        cap("M", 1.0),
        cap_sub(",", "<"),
        cap_sub(".", ">"),
        cap_sub("/", "?"),
        modifier("Shift", 2.75),
    ],
    &[
        modifier("Ctrl", 1.0),
        modifier("Fn", 1.0),
        modifier("Win", 1.0),
        modifier("Alt", 1.0),
        modifier("", 6.0),
        modifier("Alt", 1.0),
        modifier("Ctrl", 1.0),
        cap("←", 1.0),
        arrows(),
        cap("→", 1.0),
    ],
];

pub fn lighting_positions() -> &'static [[f32; 2]; LIGHTING_KEY_COUNT] {
    use std::sync::OnceLock;

    static POSITIONS: OnceLock<[[f32; 2]; LIGHTING_KEY_COUNT]> = OnceLock::new();
    POSITIONS.get_or_init(|| {
        let mut positions = [[0.0; 2]; LIGHTING_KEY_COUNT];
        let mut index = 0;
        for (row, keys) in ROWS.iter().enumerate() {
            let row_width = keys.iter().map(|key| key.units).sum::<f32>();
            let y = (row as f32 + 0.5) / ROWS.len() as f32;
            let mut x = 0.0;
            for key in *keys {
                let center = (x + key.units / 2.0) / row_width;
                if key.kind == Kind::Stack {
                    let offset = 0.25 / ROWS.len() as f32;
                    positions[index] = [center, y - offset];
                    index += 1;
                    positions[index] = [center, y + offset];
                } else {
                    positions[index] = [center, y];
                }
                index += 1;
                x += key.units;
            }
        }
        debug_assert_eq!(index, MAIN_KEY_LED_COUNT);
        positions[MAIN_KEY_LED_COUNT] = [0.117, positions[57][1]];
        positions
    })
}

pub fn key_index_for_scan_code(make_code: u16, extended: bool) -> Option<usize> {
    let code = if extended {
        0xE000 | make_code
    } else {
        make_code
    };
    let index = match code {
        0x0001 => 0,
        0x003B..=0x0044 => (code - 0x003A) as usize,
        0x0057 => 11,
        0x0058 => 12,
        0xE037 => 13,
        0xE052 => 14,
        0xE053 => 15,
        0x0029 => 16,
        0x0002..=0x000B => (code + 15) as usize,
        0x000C..=0x000E => (code + 15) as usize,
        PAUSE_SCAN_CODE => 29,
        0x000F => 30,
        0x0010..=0x0019 => (code + 15) as usize,
        0x001A | 0x001B => (code + 15) as usize,
        0x002B => 43,
        0x003A | 0x0046 => 44,
        0x001E..=0x0026 => (code + 15) as usize,
        0x0027 | 0x0028 => (code + 15) as usize,
        0x001C => 56,
        0x002A => 57,
        0x002C..=0x0032 => (code + 14) as usize,
        0x0033..=0x0035 => (code + 14) as usize,
        0x0036 => 68,
        0x0056 => MAIN_KEY_LED_COUNT,
        0x001D if !extended => 69,
        0xE05B => 71,
        0x0038 if !extended => 72,
        0x0039 => 73,
        0xE038 => 74,
        0xE01D | 0xE05D => 75,
        0xE04B | 0xE047 => 76,
        0x0048 | 0xE048 | 0xE049 => 77,
        0xE050 | 0xE051 => 78,
        0xE04D | 0xE04F => 79,
        _ => return None,
    };
    Some(index)
}

fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(
        lerp(from.r(), to.r()),
        lerp(from.g(), to.g()),
        lerp(from.b(), to.b()),
    )
}

fn dim(color: Color32, factor: f32) -> Color32 {
    let channel = |value: u8| (f32::from(value) * factor).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
}

fn key_diffusion(row: usize, row_count: usize, center_x: f32) -> f32 {
    let x = (center_x / ROW_UNITS - 0.5) * 1.6;
    let y = ((row as f32 + 0.5) / row_count as f32 - 0.5) * 1.2;
    0.84 + 0.16 * (1.0 - (x * x + y * y).min(1.0))
}

fn key_font(_text: &str, size: f32) -> FontId {
    FontId::proportional(size)
}

fn color_at(colors: &[[u8; 3]], index: usize) -> [u8; 3] {
    colors.get(index).copied().unwrap_or([0, 0, 0])
}

pub fn draw(
    ui: &mut egui::Ui,
    width: f32,
    colors: &[[u8; 3]],
    draw_bar: impl FnOnce(&mut egui::Ui),
) -> Option<usize> {
    let size_unit = width / ROW_UNITS;
    let pad = width * 0.082;
    let gap = size_unit * 0.064;
    let key_h = size_unit * 0.78;
    let function_h = size_unit * 0.51;
    let top = size_unit * 0.21;
    let strip_h = size_unit * 1.39;
    let speaker_h = size_unit * 0.57;
    let rows_offset = top + strip_h + speaker_h + size_unit * 0.37;
    let palm_h = size_unit * 0.80;
    let surface_height = rows_offset + function_h + key_h * 5.0 + gap * 5.0 + palm_h;
    let (deck, _) = ui.allocate_exact_size(Vec2::new(width, surface_height + 4.0), Sense::hover());
    let deck = deck.with_max_y(deck.bottom() - 4.0);
    let mut key_rects = Vec::with_capacity(MAIN_KEY_LED_COUNT);
    let painter = ui.painter();
    let radius = (size_unit * 0.24).clamp(8.0, 17.0) as u8;
    let deck_radius = egui::CornerRadius {
        nw: radius,
        ne: radius,
        sw: 7,
        se: 7,
    };
    painter.rect_filled(
        deck.translate(Vec2::new(0.0, 4.0)),
        deck_radius,
        Color32::from_rgb(12, 14, 17),
    );
    painter.rect_filled(deck, deck_radius, Color32::from_rgb(25, 27, 31));
    painter.rect_stroke(
        deck,
        deck_radius,
        Stroke::new(1.0, Color32::from_rgb(42, 45, 51)),
        StrokeKind::Inside,
    );
    let hinge = Rect::from_min_max(
        egui::pos2(deck.left() + pad * 0.52, deck.top() + 1.0),
        egui::pos2(deck.right() - pad * 0.52, deck.top() + top + strip_h * 0.4),
    );
    painter.rect_filled(hinge, 7.0, Color32::from_rgb(15, 17, 20));
    let strip = Rect::from_center_size(
        egui::pos2(deck.center().x, deck.top() + top + strip_h / 2.0),
        Vec2::new(width * 0.79, strip_h),
    );
    for right in [false, true] {
        let outer = if right { deck.right() } else { deck.left() };
        let edge = if right { strip.right() } else { strip.left() };
        let direction = if right { -1.0 } else { 1.0 };
        let shoulder = vec![
            egui::pos2(outer + direction * size_unit * 0.24, strip.bottom()),
            egui::pos2(outer + direction * size_unit * 0.65, strip.top() + 3.0),
            egui::pos2(edge, strip.top() + 1.0),
            egui::pos2(edge, strip.bottom() - 2.0),
        ];
        painter.add(egui::Shape::convex_polygon(
            shoulder,
            Color32::from_rgb(16, 18, 21),
            Stroke::NONE,
        ));
    }
    let rows_top = deck.top() + rows_offset;
    let rows_bottom = deck.bottom() - palm_h;
    let grid_left = deck.left() + pad;
    let grid_right = deck.right() - pad;
    let grille = Rect::from_min_max(
        egui::pos2(
            grid_left - pad * 0.20,
            rows_top - speaker_h - size_unit * 0.14,
        ),
        egui::pos2(grid_right + pad * 0.20, rows_top - size_unit * 0.14),
    );
    draw_grille(painter, grille);
    let side_width = pad * 0.52;
    let right_speaker = grid_right + pad * 0.23;
    draw_grille(
        painter,
        Rect::from_min_size(
            egui::pos2(deck.left() + pad * 0.23, rows_top),
            egui::vec2(side_width, rows_bottom - rows_top),
        ),
    );
    let power = Rect::from_min_size(
        egui::pos2(right_speaker + side_width * 0.10, rows_top),
        Vec2::splat(side_width * 0.68),
    );
    painter.rect_filled(power, 4.0, Color32::from_rgb(19, 21, 24));
    painter.rect_stroke(
        power,
        4.0,
        Stroke::new(1.0, Color32::from_rgb(39, 43, 48)),
        StrokeKind::Inside,
    );
    let speaker_top = power.bottom() + size_unit * 0.10;
    draw_grille(
        painter,
        Rect::from_min_size(
            egui::pos2(right_speaker, speaker_top),
            egui::vec2(side_width, rows_bottom - speaker_top),
        ),
    );
    let recess = Rect::from_min_max(
        egui::pos2(grid_left, rows_top),
        egui::pos2(grid_right, rows_bottom),
    )
    .expand(size_unit * 0.10);
    painter.rect_filled(recess, 7.0, Color32::from_rgb(16, 18, 21));
    painter.rect_stroke(
        recess,
        7.0,
        Stroke::new(1.0, Color32::from_rgb(39, 42, 47)),
        StrokeKind::Inside,
    );
    let touchpad = Rect::from_center_size(
        egui::pos2(deck.center().x, deck.bottom() + palm_h * 0.17),
        egui::vec2(width * 0.435, palm_h * 1.55),
    );
    let palm = painter.with_clip_rect(deck.shrink2(egui::vec2(3.0, 1.0)));
    palm.rect_filled(touchpad, 8.0, Color32::from_rgb(20, 22, 25));
    palm.rect_stroke(
        touchpad,
        8.0,
        Stroke::new(1.0, Color32::from_rgb(37, 40, 46)),
        StrokeKind::Inside,
    );

    let unit = (grid_right - grid_left) / ROW_UNITS;
    let font = (size_unit * 0.25).clamp(9.0, 18.0);
    let mut led_index = 0;
    for (row_index, row) in ROWS.iter().enumerate() {
        let row_top = if row_index == 0 {
            rows_top
        } else {
            rows_top + function_h + gap + (row_index - 1) as f32 * (key_h + gap)
        };
        let row_height = if row_index == 0 { function_h } else { key_h };
        let mut x = 0.0;
        for key in row.iter() {
            let key_rect = Rect::from_min_max(
                egui::pos2(grid_left + x * unit + gap * 0.5, row_top),
                egui::pos2(
                    grid_left + (x + key.units) * unit - gap * 0.5,
                    row_top + row_height,
                ),
            );
            let diffusion = key_diffusion(row_index, ROWS.len(), x + key.units * 0.5);
            if key.kind == Kind::Stack {
                let mid = key_rect.center().y;
                let top = Rect::from_min_max(key_rect.min, egui::pos2(key_rect.max.x, mid - 1.0));
                let bottom =
                    Rect::from_min_max(egui::pos2(key_rect.min.x, mid + 1.0), key_rect.max);
                for (rect, key) in [(top, cap("↑", 1.0)), (bottom, cap("↓", 1.0))] {
                    draw_lit_key(
                        painter,
                        rect,
                        &key,
                        color_at(colors, led_index),
                        diffusion,
                        font * 0.9,
                        false,
                    );
                    key_rects.push((led_index, rect));
                    led_index += 1;
                }
            } else {
                draw_lit_key(
                    painter,
                    key_rect,
                    key,
                    color_at(colors, led_index),
                    diffusion,
                    font,
                    row_index == 0,
                );
                key_rects.push((led_index, key_rect));
                led_index += 1;
            }
            x += key.units;
        }
    }
    debug_assert_eq!(led_index, MAIN_KEY_LED_COUNT);
    let selected = key_rects.into_iter().find_map(|(index, rect)| {
        ui.interact(rect, ui.id().with(("keyboard-key", index)), Sense::click())
            .clicked()
            .then_some(index)
    });
    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("keyboard-control-bar")
            .max_rect(strip),
    );
    bar_ui.set_width(strip.width());
    draw_bar(&mut bar_ui);
    selected
}

fn draw_grille(painter: &egui::Painter, rect: Rect) {
    let step = 5.0;
    let rows = (rect.height() / step) as usize;
    let cols = (rect.width() / step) as usize;
    for row in 0..rows {
        for col in 0..cols {
            let x = rect.left() + (col as f32 + 0.35 + (row % 2) as f32 * 0.48) * step;
            let y = rect.top() + (row as f32 + 0.55) * step;
            painter.circle_filled(egui::pos2(x, y), 0.88, Color32::from_rgb(8, 10, 12));
        }
    }
}

fn draw_cap(painter: &egui::Painter, rect: Rect, fill: Color32, edge: Color32, glow: Color32) {
    let radius = (rect.height() * 0.13).clamp(2.5, 5.0);
    let drop = (rect.height() * 0.055).clamp(1.0, 2.5);
    painter.rect_filled(rect.expand(rect.height() * 0.07), radius + 1.5, glow);
    let shadow = Rect::from_min_size(rect.min + Vec2::new(0.0, drop + 1.0), rect.size());
    painter.rect_filled(
        shadow,
        radius,
        Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    );
    let side = Rect::from_min_size(rect.min + Vec2::new(0.0, drop), rect.size());
    painter.rect_filled(side, radius, dim(fill, 0.55));
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(rect, radius, Stroke::new(0.7, edge), StrokeKind::Inside);
    let glint = Rect::from_min_max(
        egui::pos2(rect.left() + radius, rect.top() + 1.0),
        egui::pos2(rect.right() - radius, rect.top() + 1.8),
    );
    painter.rect_filled(glint, 0.8, mix(edge, Color32::WHITE, 0.18));
}

fn draw_lit_key(
    painter: &egui::Painter,
    rect: Rect,
    key: &Key,
    [r, g, b]: [u8; 3],
    diffusion: f32,
    font: f32,
    function_row: bool,
) {
    let light = dim(Color32::from_rgb(r, g, b), diffusion);
    let intensity = f32::from(r.max(g).max(b)) / 255.0 * diffusion;
    let fill = mix(Color32::from_rgb(20, 21, 24), light, 0.018 * intensity);
    let edge_amount = if function_row { 0.25 } else { 0.025 };
    let edge = mix(
        Color32::from_rgb(37, 39, 44),
        light,
        edge_amount * intensity,
    );
    let glow_amount = if function_row { 23.0 } else { 10.0 };
    let glow = Color32::from_rgba_unmultiplied(
        light.r(),
        light.g(),
        light.b(),
        (intensity * glow_amount) as u8,
    );
    let legend = mix(Color32::from_rgb(154, 161, 169), light, intensity.sqrt())
        .lerp_to_gamma(Color32::WHITE, 0.29);
    draw_cap(painter, rect, fill, edge, glow);
    let font = if function_row { font * 0.78 } else { font };
    let halo_alpha = (intensity * 38.0).round() as u8;
    draw_key_label(painter, rect, key, font, legend, halo_alpha);
}

fn draw_key_label(
    painter: &egui::Painter,
    rect: Rect,
    key: &Key,
    font: f32,
    legend: Color32,
    halo_alpha: u8,
) {
    let size = if key.kind == Kind::Modifier {
        font * 0.82
    } else {
        font
    };
    let center = rect.center();
    if key.label.is_empty() {
        let y = rect.top() + rect.height() * 0.36;
        painter.hline(
            (center.x - size * 0.52)..=(center.x + size * 0.52),
            y,
            Stroke::new(1.6, legend),
        );
    } else if key.units == F_KEY && !key.sub.is_empty() {
        paint_glow_text(
            painter,
            egui::pos2(center.x - size * 0.46, center.y),
            key.label,
            size,
            legend,
            halo_alpha,
        );
        draw_function_icon(
            painter,
            egui::pos2(center.x + size * 0.91, center.y),
            size,
            key.sub,
            legend,
        );
    } else if key.sub.is_empty() {
        let y = center.y
            + if key.kind == Kind::Cap && key.label.len() == 1 {
                font * 0.02
            } else {
                0.0
            };
        paint_glow_text(
            painter,
            egui::pos2(center.x, y),
            key.label,
            size,
            legend,
            halo_alpha,
        );
    } else {
        paint_glow_text(
            painter,
            egui::pos2(center.x, rect.top() + rect.height() * 0.29),
            key.label,
            size,
            legend,
            halo_alpha,
        );
        paint_glow_text(
            painter,
            egui::pos2(center.x, rect.top() + rect.height() * 0.69),
            key.sub,
            size * 0.64,
            legend.gamma_multiply(0.75),
            halo_alpha,
        );
    }
}

fn draw_function_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    icon: &str,
    color: Color32,
) {
    let unit = size * 0.28;
    let point = |x, y| center + egui::vec2(x * unit, y * unit);
    let stroke = Stroke::new(0.8, color);
    let line = |x1, y1, x2, y2| {
        painter.line_segment([point(x1, y1), point(x2, y2)], stroke);
    };
    let outline = |x1, y1, x2, y2| {
        painter.rect_stroke(
            Rect::from_min_max(point(x1, y1), point(x2, y2)),
            0.7,
            stroke,
            StrokeKind::Inside,
        );
    };
    let triangle = |direction: f32, offset: f32| {
        painter.add(egui::Shape::convex_polygon(
            vec![
                point(offset - direction * 0.55, -0.85),
                point(offset - direction * 0.55, 0.85),
                point(offset + direction * 0.65, 0.0),
            ],
            color,
            Stroke::NONE,
        ));
    };
    match icon {
        "lock" => {
            outline(-0.8, -0.05, 0.8, 1.0);
            outline(-0.45, -0.9, 0.45, 0.1);
        }
        "bright" | "dim" => {
            painter.circle_stroke(center, unit * 0.48, stroke);
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sine, cosine) = angle.sin_cos();
                let outer = if icon == "bright" { 1.25 } else { 1.0 };
                line(cosine * 0.75, sine * 0.75, cosine * outer, sine * outer);
            }
        }
        "lighting_down" | "lighting_up" => {
            line(-1.08, 0.68, 1.08, 0.68);
            for x in [-0.8, 0.0, 0.8] {
                line(x, 0.35, x * 1.25, -0.12);
            }
            if icon == "lighting_up" {
                line(0.0, -0.32, 0.0, -1.1);
            }
        }
        "fan" => {
            painter.circle_stroke(center, unit, stroke);
            for offset in 0..3 {
                let angle = offset as f32 * std::f32::consts::TAU / 3.0;
                line(0.0, 0.0, angle.cos() * 0.76, angle.sin() * 0.76);
            }
        }
        "mute" | "volume_down" | "volume_up" => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    point(-1.4, -0.36),
                    point(-0.85, -0.36),
                    point(-0.35, -0.83),
                    point(-0.35, 0.83),
                    point(-0.85, 0.36),
                    point(-1.4, 0.36),
                ],
                color,
                Stroke::NONE,
            ));
            if icon == "mute" {
                line(0.05, -0.44, 0.85, 0.44);
                line(0.05, 0.44, 0.85, -0.44);
            } else {
                line(0.08, -0.54, 0.47, 0.0);
                line(0.47, 0.0, 0.08, 0.54);
                if icon == "volume_up" {
                    line(0.54, -0.76, 1.02, 0.0);
                    line(1.02, 0.0, 0.54, 0.76);
                }
            }
        }
        "display" => {
            outline(-1.2, -0.9, 1.2, 0.55);
            line(-0.38, 0.98, 0.38, 0.98);
        }
        "play_pause" => {
            triangle(1.0, -0.68);
            line(0.38, -0.8, 0.38, 0.8);
            line(0.92, -0.8, 0.92, 0.8);
        }
        "previous" | "next" => {
            let direction = if icon == "previous" { -1.0 } else { 1.0 };
            triangle(direction, -0.53);
            triangle(direction, 0.53);
        }
        "cross" => {
            line(-0.85, 0.0, 0.85, 0.0);
            line(0.0, -0.85, 0.0, 0.85);
        }
        _ => {}
    }
}

fn paint_glow_text(
    painter: &egui::Painter,
    pos: egui::Pos2,
    text: &str,
    size: f32,
    color: Color32,
    halo_alpha: u8,
) {
    if halo_alpha > 0 {
        let halo = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), halo_alpha);
        for offset in [
            Vec2::new(-0.7, 0.0),
            Vec2::new(0.7, 0.0),
            Vec2::new(0.0, -0.7),
            Vec2::new(0.0, 0.7),
        ] {
            painter.text(
                pos + offset,
                egui::Align2::CENTER_CENTER,
                text,
                key_font(text, size),
                halo,
            );
        }
    }
    painter.text(
        pos,
        egui::Align2::CENTER_CENTER,
        text,
        key_font(text, size),
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_fill_the_grid() {
        for (index, row) in ROWS.iter().enumerate() {
            let sum: f32 = row.iter().map(|key| key.units).sum();
            assert_eq!(sum, ROW_UNITS, "row {index}");
        }
    }

    #[test]
    fn preview_has_one_slot_per_physical_key() {
        let total: usize = ROWS
            .iter()
            .flat_map(|row| row.iter())
            .map(|key| if key.kind == Kind::Stack { 2 } else { 1 })
            .sum();
        assert_eq!(total, MAIN_KEY_LED_COUNT);
    }

    #[test]
    fn scan_codes_follow_the_preview_key_order() {
        assert_eq!(key_index_for_scan_code(0x01, false), Some(0));
        assert_eq!(key_index_for_scan_code(0x3B, false), Some(1));
        assert_eq!(key_index_for_scan_code(0x57, false), Some(11));
        assert_eq!(key_index_for_scan_code(0x58, false), Some(12));
        assert_eq!(key_index_for_scan_code(0x1E, false), Some(45));
        assert_eq!(key_index_for_scan_code(0x39, false), Some(73));
        assert_eq!(key_index_for_scan_code(0x4B, true), Some(76));
        assert_eq!(key_index_for_scan_code(0x48, true), Some(77));
        assert_eq!(key_index_for_scan_code(0x50, true), Some(78));
        assert_eq!(key_index_for_scan_code(0x4D, true), Some(79));
        assert_eq!(key_index_for_scan_code(0x38, false), Some(72));
        assert_eq!(key_index_for_scan_code(0x38, true), Some(74));
        for (scan, index) in [(0x47, 76), (0x49, 77), (0x51, 78), (0x4F, 79)] {
            assert_eq!(key_index_for_scan_code(scan, true), Some(index));
        }
        assert_eq!(
            key_index_for_scan_code(0x56, false),
            Some(MAIN_KEY_LED_COUNT)
        );
    }

    #[test]
    fn light_diffusion_is_brightest_at_the_center() {
        let center = key_diffusion(3, ROWS.len(), ROW_UNITS * 0.5);
        let corner = key_diffusion(0, ROWS.len(), 0.0);
        assert!(center > corner);
        assert!((0.84..=1.0).contains(&corner));
    }
}
