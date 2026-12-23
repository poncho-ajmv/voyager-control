//! Composición de páginas LCD y dibujo de widgets, sensores y gráficas.

use super::*;

pub(super) const HISTORY_SECS: usize = 900;
pub(super) const GRAPH_PEN: [u8; 3] = [255, 255, 255];
pub(super) const GRAPH_GPU_PEN: [u8; 3] = [170, 180, 192];
pub(super) const GRAPH_SHADOW: [u8; 3] = [16, 19, 22];
pub(super) const GRAPH_DIM: [u8; 3] = [139, 147, 156];
pub(super) const GRAPH_BASE: [u8; 3] = [70, 78, 86];
pub(super) const GRAPH_GRID: [u8; 3] = [44, 51, 59];
pub(super) const GRAPH_DITHER: [u8; 3] = [111, 121, 132];
pub(super) const GRAPH_THRESH: [u8; 3] = [211, 171, 100];
pub(super) const LCD_GRAPH_FILL: [u8; 3] = [41, 64, 71];
pub(super) const LCD_GRAPH_PATTERN: [u8; 3] = [65, 89, 97];
pub(super) const GRAPH_AMBER: [u8; 3] = [242, 181, 68];
pub(super) const GRAPH_SOFT: [u8; 3] = [170, 179, 189];

pub(super) struct WidgetContext<'a> {
    pub(super) temperature: Option<f32>,
    pub(super) mode: Option<PerformanceMode>,
    /// Modo administrado activo: tiene prioridad sobre `mode` en el widget de perfil activo.
    pub(super) managed: Option<&'static ManagedMode>,
    pub(super) connected: bool,
    pub(super) history: &'a SensorHistory,
}

pub(super) fn page_frame_bmp(page: &LcdPage, context: &WidgetContext) -> Vec<u8> {
    let mut frame = image::RgbImage::from_pixel(
        u32::from(DISPLAY_WIDTH),
        u32::from(DISPLAY_HEIGHT),
        image::Rgb(page.color),
    );
    draw_page_widgets(&mut frame, page, context);
    rgb_image_to_bmp(&frame)
}

pub(super) fn page_frame_over_bmp(
    page: &LcdPage,
    background: &[u8],
    context: &WidgetContext,
) -> Vec<u8> {
    let mut frame = bmp_to_rgb(background).map_or_else(
        |_| {
            image::RgbImage::from_pixel(
                u32::from(DISPLAY_WIDTH),
                u32::from(DISPLAY_HEIGHT),
                image::Rgb([0, 0, 0]),
            )
        },
        |rgb| {
            image::RgbImage::from_raw(u32::from(DISPLAY_WIDTH), u32::from(DISPLAY_HEIGHT), rgb)
                .expect("la vista previa BMP ya validó las dimensiones")
        },
    );
    draw_page_widgets(&mut frame, page, context);
    rgb_image_to_bmp(&frame)
}

pub(super) fn draw_page_widgets(
    frame: &mut image::RgbImage,
    page: &LcdPage,
    context: &WidgetContext,
) {
    for widget in &page.widgets {
        draw_widget_overlay(frame, widget, context);
    }
}

pub(super) const COMPACT_GRAPH_SIZE: [u8; 2] = [112, 54];
pub(super) const LCD_WIDGET_HANDLES: [[i8; 2]; 8] = [
    [-1, -1],
    [0, -1],
    [1, -1],
    [-1, 0],
    [1, 0],
    [-1, 1],
    [0, 1],
    [1, 1],
];

pub(super) fn compact_graph_dimensions(widget: &LcdWidget) -> [u32; 2] {
    widget
        .canvas_size
        .unwrap_or(COMPACT_GRAPH_SIZE)
        .map(u32::from)
}

pub(super) fn lcd_widget_handles(
    canvas: egui::Rect,
    bounds: egui::Rect,
) -> impl Iterator<Item = ([i8; 2], egui::Pos2)> {
    let safe = canvas.shrink(4.0);
    LCD_WIDGET_HANDLES.into_iter().map(move |handle| {
        let center = bounds.center()
            + bounds.size() * 0.5 * egui::vec2(f32::from(handle[0]), f32::from(handle[1]));
        (handle, center.clamp(safe.min, safe.max))
    })
}

pub(super) fn resized_lcd_widget(
    origin: [u32; 4],
    handle: [i8; 2],
    delta: egui::Vec2,
    minimum: [u8; 2],
) -> [u32; 4] {
    let screen = [f32::from(DISPLAY_WIDTH), f32::from(DISPLAY_HEIGHT)];
    let size = [origin[2] as f32, origin[3] as f32];
    let min = minimum.map(f32::from);
    let max: [f32; 2] = std::array::from_fn(|axis| {
        if handle[axis] < 0 {
            origin[axis] as f32 + size[axis]
        } else {
            screen[axis] - origin[axis] as f32
        }
    });
    let growth = [
        delta.x * f32::from(handle[0]),
        delta.y * f32::from(handle[1]),
    ];
    let next = if handle[0] != 0 && handle[1] != 0 {
        let [sx, sy] = [growth[0] / size[0], growth[1] / size[1]];
        let dominant = if sx.abs() >= sy.abs() { sx } else { sy };
        let lower = (min[0] / size[0]).max(min[1] / size[1]);
        let upper = (max[0] / size[0]).min(max[1] / size[1]);
        size.map(|extent| (extent * (1.0 + dominant).clamp(lower, upper)).round() as u32)
    } else {
        std::array::from_fn(|axis| {
            (size[axis] + growth[axis])
                .clamp(min[axis], max[axis])
                .round() as u32
        })
    };
    let start = |axis: usize| {
        if handle[axis] < 0 {
            origin[axis] + origin[axis + 2] - next[axis]
        } else {
            origin[axis]
        }
    };
    [start(0), start(1), next[0], next[1]]
}

pub(super) fn set_lcd_widget_rect(widget: &mut LcdWidget, [x, y, width, height]: [u32; 4]) {
    let lcd_width = u32::from(DISPLAY_WIDTH);
    let lcd_height = u32::from(DISPLAY_HEIGHT);
    if !matches!(widget.kind, 15..=26) {
        widget.canvas_size = Some([width as u8, height as u8]);
        (widget.x, widget.y) = (x as u8, y as u8);
        return;
    }
    if width == lcd_width && height == lcd_height {
        widget.opts &= !WIDGET_OPT_COMPACT;
        return;
    }
    widget.opts |= WIDGET_OPT_COMPACT;
    widget.canvas_size = Some([width as u8, height as u8]);
    (widget.x, widget.y) = (
        lcd_graph_position_percent(x, lcd_width - width),
        lcd_graph_position_percent(y, lcd_height - height),
    );
}

pub(super) fn lcd_graph_position_percent(offset: u32, travel: u32) -> u8 {
    if travel == 0 {
        return 50;
    }
    ((offset * 100 + travel / 2) / travel).min(100) as u8
}

pub(super) fn lcd_graph_is_compact(widget: &LcdWidget) -> bool {
    widget.opts & WIDGET_OPT_COMPACT != 0
}

pub(super) fn lcd_graph_fills_page(widget: &LcdWidget) -> bool {
    matches!(widget.kind, 15..=26) && !lcd_graph_is_compact(widget)
}

pub(super) fn clone_lcd_widget(
    pages: &mut [LcdPage],
    source: usize,
    index: usize,
    target: usize,
) -> Option<usize> {
    let mut widget = pages.get(source)?.widgets.get(index)?.clone();
    let destination = &mut pages.get_mut(target)?.widgets;
    if destination.len() >= LCD_MAX_WIDGETS {
        return None;
    }
    if source == target && !lcd_graph_fills_page(&widget) {
        let [x, y, width, height] = lcd_widget_rect(&widget);
        let x = if x + width + 4 <= u32::from(DISPLAY_WIDTH) {
            x + 4
        } else {
            x.saturating_sub(4)
        };
        let y = if y + height + 4 <= u32::from(DISPLAY_HEIGHT) {
            y + 4
        } else {
            y.saturating_sub(4)
        };
        if widget.canvas_size.is_some() {
            set_lcd_widget_rect(&mut widget, [x, y, width, height]);
        } else {
            widget.x = (((x + width / 2) * 100).div_ceil(u32::from(DISPLAY_WIDTH))) as u8;
            widget.y = (((y + height / 2) * 100).div_ceil(u32::from(DISPLAY_HEIGHT))) as u8;
        }
    }
    let index = destination.len();
    destination.push(widget);
    Some(index)
}

pub(super) fn lcd_widget_position_limits(widget: &LcdWidget) -> [[u8; 2]; 2] {
    if let Some([width, height]) = widget.canvas_size
        && !matches!(widget.kind, 15..=26)
    {
        return [
            [0, DISPLAY_WIDTH as u8 - width],
            [0, DISPLAY_HEIGHT as u8 - height],
        ];
    }
    if !lcd_graph_is_compact(widget) || widget.canvas_size.is_some() {
        return [[0, 100]; 2];
    }
    let dimensions = [u32::from(DISPLAY_WIDTH), u32::from(DISPLAY_HEIGHT)];
    let size = compact_graph_dimensions(widget);
    std::array::from_fn(|axis| {
        let total = dimensions[axis];
        let extent = size[axis];
        let start = extent / 2;
        let end = total - extent + start;
        [
            (start * 100).div_ceil(total) as u8,
            (end * 100).div_ceil(total) as u8,
        ]
    })
}

pub(super) fn lcd_graph_rect(widget: &LcdWidget) -> [u32; 4] {
    let lcd_width = u32::from(DISPLAY_WIDTH);
    let lcd_height = u32::from(DISPLAY_HEIGHT);
    if !lcd_graph_is_compact(widget) {
        return [0, 0, lcd_width, lcd_height];
    }
    let [width, height] = compact_graph_dimensions(widget);
    // New graphs store position along the free space so every LCD pixel is addressable.
    if widget.canvas_size.is_some() {
        let x = ((lcd_width - width) * u32::from(widget.x) + 50) / 100;
        let y = ((lcd_height - height) * u32::from(widget.y) + 50) / 100;
        return [x, y, width, height];
    }
    let center_x = u32::from(widget.x) * lcd_width / 100;
    let center_y = u32::from(widget.y) * lcd_height / 100;
    let (x, y) = centered_box(center_x, center_y, width, height);
    [x, y, width, height]
}

pub(super) fn draw_widget_overlay(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    context: &WidgetContext,
) {
    if matches!(widget.kind, 15..=26) {
        if lcd_graph_is_compact(widget) {
            let [x, y, width, height] = lcd_graph_rect(widget);
            let mut region = image::imageops::crop_imm(frame, x, y, width, height).to_image();
            draw_lcd_graph_widget(&mut region, widget, context.history);
            image::imageops::replace(frame, &region, i64::from(x), i64::from(y));
        } else {
            draw_lcd_graph_widget(frame, widget, context.history);
        }
        return;
    }
    if widget.canvas_size.is_some() {
        draw_resized_widget(frame, widget, context);
    } else {
        draw_native_widget(
            frame,
            widget,
            context,
            u32::from(widget.x) * u32::from(DISPLAY_WIDTH) / 100,
            u32::from(widget.y) * u32::from(DISPLAY_HEIGHT) / 100,
        );
    }
}

pub(super) fn draw_resized_widget(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    context: &WidgetContext,
) {
    let [x, y, width, height] = lcd_widget_rect(widget);
    let lcd_width = u32::from(DISPLAY_WIDTH);
    let lcd_height = u32::from(DISPLAY_HEIGHT);
    // Native widgets paint with fixed colors; the unused color keeps the layer transparent.
    let transparent = image::Rgb([1, 2, 3]);
    let mut source = image::RgbImage::from_pixel(lcd_width, lcd_height, transparent);
    let (cx, cy) = (lcd_width / 2, lcd_height / 2);
    let [left, top, natural_width, natural_height] = lcd_native_widget_rect(widget, cx, cy);
    draw_native_widget(&mut source, widget, context, cx, cy);
    let (mut x0, mut y0, mut x1, mut y1) = (left, top, left + natural_width, top + natural_height);
    for (px, py, color) in source.enumerate_pixels() {
        if *color != transparent {
            x0 = x0.min(px);
            y0 = y0.min(py);
            x1 = x1.max(px + 1);
            y1 = y1.max(py + 1);
        }
    }
    let source = image::imageops::crop_imm(&source, x0, y0, x1 - x0, y1 - y0).to_image();
    let resized =
        image::imageops::resize(&source, width, height, image::imageops::FilterType::Nearest);
    for (px, py, color) in resized.enumerate_pixels() {
        if *color != transparent {
            put_pixel(frame, x + px, y + py, color.0);
        }
    }
}

pub(super) fn draw_native_widget(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    context: &WidgetContext,
    center_x: u32,
    center_y: u32,
) {
    let (weekday, day, month, hour, minute, second) = local_time();
    let percent = u32::from(widget_percent(widget));
    let pixels = |value| scale_lcd_pixels(value, percent);
    let pad = pixels(1);
    if matches!(widget.kind, 1 | 2) {
        draw_local_clock(frame, widget, (center_x, center_y), (hour, minute, second));
        return;
    }
    if widget.kind == 10 {
        let (utc_hour, utc_minute, utc_second) = zone_time(zone_offset_minutes(widget));
        let lines = [
            clock_text(hour, minute, second, false, false),
            clock_text(utc_hour, utc_minute, utc_second, false, false),
        ];
        let total_width = pixels(lines[0].chars().count() as u32 * 6);
        let total_height = pixels(18);
        let inverted = widget.style == 1;
        let (start_x, start_y) = draw_widget_background(
            frame,
            center_x,
            center_y,
            total_width,
            total_height,
            if inverted { pad } else { 0 },
        );
        let pen = if inverted { [0, 0, 0] } else { GRAPH_PEN };
        for (row, line) in lines.iter().enumerate() {
            draw_bitmap_text_percent(
                frame,
                line,
                start_x,
                start_y + pixels(row as u32 * 10),
                percent,
                pen,
            );
        }
        return;
    }
    if matches!(widget.kind, 4..=7) {
        let style = sensor_style(widget.kind, widget.style);
        if style > 0 {
            draw_sensor_style(frame, widget, context, style, percent, center_x, center_y);
            return;
        }
    }
    if widget.kind == 12 {
        draw_profile_widget(
            frame,
            context,
            widget.style.min(6),
            percent,
            center_x,
            center_y,
        );
        return;
    }
    let labeled = |text: String, label: &str| match widget.option {
        true => format!("{label} {text}"),
        false => text,
    };
    let line = match widget.kind {
        3 => ["DOM", "LUN", "MAR", "MIE", "JUE", "VIE", "SAB"][usize::from(weekday.min(6))]
            .to_owned(),
        4 => labeled(
            battery_percent().map_or_else(|| "--%".to_owned(), |value| format!("{value}%")),
            "BAT",
        ),
        5 => labeled(
            cpu_load_percent().map_or_else(|| "--%".to_owned(), |value| format!("{value}%")),
            "CPU",
        ),
        6 => labeled(
            context
                .temperature
                .map_or_else(|| "--°C".to_owned(), |value| format!("{value:.0}°C")),
            "TEMP",
        ),
        7 => labeled(
            ram_usage_percent().map_or_else(|| "--%".to_owned(), |value| format!("{value}%")),
            "RAM",
        ),
        8 => format!("{day:02}/{month:02}"),
        9 => format!(
            "{} {day:02}/{month:02}",
            ["DOM", "LUN", "MAR", "MIE", "JUE", "VIE", "SAB"][usize::from(weekday.min(6))]
        ),
        11 => {
            let (utc_hour, utc_minute, utc_second) = utc_time();
            format!(
                "UTC {}",
                clock_text(utc_hour, utc_minute, utc_second, widget.seconds, false)
            )
        }
        13 => widget.text.clone(),
        14 => if context.connected { "CON" } else { "---" }.to_owned(),
        _ => return,
    };
    let text_width = pixels(line.chars().count() as u32 * 6);
    let text_height = pixels(8);
    let inverted = widget.style == 1;
    let (start_x, start_y) = draw_widget_background(
        frame,
        center_x,
        center_y,
        text_width,
        text_height,
        if inverted { pad } else { 0 },
    );
    let pen = if inverted {
        [0, 0, 0]
    } else if widget.kind == 9 {
        GRAPH_SOFT
    } else {
        GRAPH_PEN
    };
    draw_bitmap_text_percent(frame, &line, start_x, start_y, percent, pen);
}

pub(super) fn draw_lcd_graph_widget(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    history: &SensorHistory,
) {
    let percent = u32::from(widget_percent(widget));
    match widget.kind {
        19 | 20 => {
            let (secondary, label) = if widget.kind == 19 {
                (&history.gpu, "CPU/GPU")
            } else {
                (&history.ram, "CPU/RAM")
            };
            if widget.kind == 19 && secondary.is_stale(Instant::now()) {
                draw_placeholder(frame, "GPU --", percent);
                return;
            }
            let primary = history_window(&history.cpu, widget);
            let secondary = history_window(secondary, widget);
            let bounds = graph_bounds(widget, &[&primary, &secondary]);
            let chip = dual_chip_text(widget, &primary, &secondary);
            let [primary, secondary] = [primary, secondary]
                .map(|values| values.into_iter().map(f32::from).collect::<Vec<_>>());
            draw_dual_graph(
                frame,
                widget,
                [&primary, &secondary],
                percent,
                (label, chip.as_deref()),
                bounds,
            );
        }
        22 => {
            draw_network_graph(frame, widget, history, percent);
        }
        21 => {
            if history.gpu_temp.is_stale(Instant::now()) {
                draw_placeholder(frame, "GPU --", percent);
                return;
            }
            let samples = history_window(&history.gpu_temp, widget);
            draw_graph(frame, widget, &samples, percent);
        }
        26 => {
            if history.temp.is_stale(Instant::now()) {
                draw_placeholder(frame, "TEMP --", percent);
                return;
            }
            let samples = history_window(&history.temp, widget);
            draw_graph(frame, widget, &samples, percent);
        }
        24 => {
            draw_gauge(frame, cpu_load_percent().unwrap_or(0), percent);
        }
        25 => {
            draw_battery_card(frame, battery_status(), percent);
        }
        _ => {
            let ring = match widget.kind {
                15 => &history.cpu,
                16 => &history.ram,
                17 => &history.battery,
                18 => &history.gpu,
                _ => &history.disk,
            };
            if widget.kind == 18 && ring.is_stale(Instant::now()) {
                draw_placeholder(frame, "GPU --", percent);
                return;
            }
            let samples = history_window(ring, widget);
            draw_graph(frame, widget, &samples, percent);
        }
    }
}

pub(super) fn draw_widget_background(
    frame: &mut image::RgbImage,
    center_x: u32,
    center_y: u32,
    width: u32,
    height: u32,
    padding: u32,
) -> (u32, u32) {
    let (width, height) = (width + 2 * padding, height + 2 * padding);
    let (x, y) = centered_box(center_x, center_y, width, height);
    if padding > 0 {
        fill_rect(frame, x, y, width, height, GRAPH_PEN);
    }
    (x + padding, y + padding)
}

pub(super) struct GraphPlot {
    pub(super) gx: u32,
    pub(super) gw: u32,
    pub(super) gh: u32,
    pub(super) bottom: u32,
}

impl GraphPlot {
    pub(super) fn y(&self, value: f32, lo: f32, hi: f32) -> u32 {
        let fraction = ((value - lo) / (hi - lo).max(f32::EPSILON)).clamp(0.0, 1.0);
        self.bottom - (fraction * (self.gh - 2) as f32).round() as u32
    }
}

// Marco "Cinta" del mockup: rótulo arriba, trazo a sangre y 8 px libres al pie.
pub(super) fn graph_plot((width, height): (u32, u32), percent: u32) -> GraphPlot {
    let gy = 7 + scale_lcd_pixels(9, percent);
    GraphPlot {
        gx: 4,
        gw: width - 8,
        gh: height - 8 - gy,
        bottom: height - 9,
    }
}

pub(super) fn graph_range_secs(opts: u8) -> usize {
    match (opts & WIDGET_OPT_RANGE_MASK) >> WIDGET_OPT_RANGE_SHIFT {
        1 => 300,
        2 => HISTORY_SECS,
        _ => 60,
    }
}

pub(super) fn graph_range_label(opts: u8) -> Option<&'static str> {
    match (opts & WIDGET_OPT_RANGE_MASK) >> WIDGET_OPT_RANGE_SHIFT {
        1 => Some("5M"),
        2 => Some("15M"),
        _ => None,
    }
}

pub(super) fn graph_history<T: Copy>(ring: &SensorRing<T>, widget: &LcdWidget) -> Vec<T> {
    ring.window(Instant::now(), graph_range_secs(widget.opts))
}

pub(super) fn history_window(ring: &SensorRing<u8>, widget: &LcdWidget) -> Vec<u8> {
    let values = graph_history(ring, widget);
    if widget.opts & WIDGET_OPT_SMOOTH != 0 {
        smoothed(&values, 5)
            .into_iter()
            .map(|value| value as u8)
            .collect()
    } else {
        values
    }
}

pub(super) fn smoothed<T: Copy + Into<f32>>(values: &[T], radius: usize) -> Vec<f32> {
    (0..values.len())
        .map(|index| {
            let start = index.saturating_sub(radius);
            let end = (index + radius).min(values.len() - 1);
            let sum: f32 = values[start..=end].iter().copied().map(Into::into).sum();
            sum / (end - start + 1) as f32
        })
        .collect()
}

pub(super) fn graph_bounds(widget: &LcdWidget, series: &[&[u8]]) -> (f32, f32) {
    if widget.opts & WIDGET_OPT_AUTO == 0 {
        return (0.0, 100.0);
    }
    let mut low = u8::MAX;
    let mut high = 0_u8;
    for values in series {
        for &value in *values {
            low = low.min(value);
            high = high.max(value);
        }
    }
    if high == 0 && low == u8::MAX {
        return (0.0, 100.0);
    }
    let low = u16::from(low / 10) * 10;
    let mut high = u16::from(high).div_ceil(10) * 10;
    high = high.max(low + 10);
    (f32::from(low), f32::from(high))
}

pub(super) fn value_suffix(kind: u8) -> &'static str {
    match kind {
        21 | 26 => "°C",
        22 => "M",
        _ => "%",
    }
}

pub(super) fn chip_text(widget: &LcdWidget, values: &[u8]) -> Option<String> {
    let latest = values.last()?;
    widget
        .option
        .then(|| format!("{latest}{}", value_suffix(widget.kind)))
}

pub(super) fn dual_chip_text(
    widget: &LcdWidget,
    primary: &[u8],
    secondary: &[u8],
) -> Option<String> {
    if !widget.option {
        return None;
    }
    let cpu = primary.last().copied().unwrap_or(0);
    let other = secondary.last().copied().unwrap_or(0);
    let letter = if widget.kind == 19 { "G" } else { "R" };
    Some(format!("C{cpu}% {letter}{other}%"))
}

pub(super) fn draw_graph(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    values: &[u8],
    percent: u32,
) {
    let plot = graph_plot(frame.dimensions(), percent);
    let (lo, hi) = graph_bounds(widget, &[values]);
    let threshold = (widget.opts & WIDGET_OPT_THRESHOLD != 0 && widget.param > 0)
        .then(|| plot.y(f32::from(widget.param), lo, hi));
    draw_history_header(
        frame,
        graph_label(widget.kind),
        chip_text(widget, values).as_deref(),
        percent,
    );
    draw_graph_guides(frame, &plot, lo, hi, threshold);
    let values: Vec<f32> = values.iter().copied().map(f32::from).collect();
    draw_series(
        frame,
        &values,
        widget.style.min(WIDGET_STYLE_MAX),
        &plot,
        (lo, hi),
        SeriesPen::primary(threshold),
    );
    draw_graph_baseline(frame, &plot);
    draw_history_footer(frame, widget, &values);
}

pub(super) fn draw_dual_graph(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    [primary, secondary]: [&[f32]; 2],
    percent: u32,
    (label, chip): (&str, Option<&str>),
    (lo, hi): (f32, f32),
) {
    let plot = graph_plot(frame.dimensions(), percent);
    let threshold = (widget.opts & WIDGET_OPT_THRESHOLD != 0 && widget.param > 0)
        .then(|| plot.y(f32::from(widget.param), lo, hi));
    draw_history_header(frame, label, chip, percent);
    draw_graph_guides(frame, &plot, lo, hi, threshold);
    draw_series(
        frame,
        primary,
        widget.style.min(WIDGET_STYLE_MAX),
        &plot,
        (lo, hi),
        SeriesPen::primary(threshold),
    );
    draw_series(frame, secondary, 0, &plot, (lo, hi), SeriesPen::SECONDARY);
    draw_graph_baseline(frame, &plot);
    draw_history_footer(frame, widget, primary);
}

pub(super) fn draw_history_footer(frame: &mut image::RgbImage, widget: &LcdWidget, values: &[f32]) {
    let range = graph_range_label(widget.opts).unwrap_or_default();
    let range_x = frame.width() - 6 - text_width(range, 1);
    let y = frame.height() - 8;
    draw_bitmap_text(frame, range, range_x, y, 1, GRAPH_DIM);
    if widget.opts & WIDGET_OPT_STATS != 0
        && let Some(min) = values.iter().copied().reduce(f32::min)
        && let Some(max) = values.iter().copied().reduce(f32::max)
    {
        let value_label = |value: f32| {
            if widget.kind == 22 {
                network_rate_label(value)
            } else {
                format!("{value:.0}{}", value_suffix(widget.kind))
            }
        };
        let (min, max) = (value_label(min), value_label(max));
        let stats = format!("MIN {min} MAX {max}");
        if 6 + text_width(&stats, 1) + 4 <= range_x {
            draw_bitmap_text(frame, &stats, 6, y, 1, GRAPH_SOFT);
        } else {
            let stats = format!("{min}/{max}");
            if 6 + text_width(&stats, 1) + 4 <= range_x {
                draw_bitmap_text(frame, &stats, 6, y, 1, GRAPH_SOFT);
            }
        }
    }
}

pub(super) fn draw_network_graph(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    history: &SensorHistory,
    percent: u32,
) {
    let [rx, tx] = [&history.net_rx, &history.net_tx].map(|ring| {
        let values = graph_history(ring, widget);
        if widget.opts & WIDGET_OPT_SMOOTH != 0 {
            smoothed(&values, 5)
        } else {
            values
        }
    });
    let chip = widget.option.then(|| {
        let latest = |series: &[f32]| series.last().copied().unwrap_or(0.0);
        let received = latest(&rx);
        format!(
            "{}/{}",
            network_rate_label(received),
            network_rate_label(latest(&tx))
        )
    });
    let hi = if widget.opts & WIDGET_OPT_AUTO == 0 {
        100.0
    } else {
        let peak = rx.iter().chain(&tx).copied().fold(0.0, f32::max);
        let step = if peak < 1.0 {
            0.1
        } else if peak < 10.0 {
            1.0
        } else {
            10.0
        };
        (peak / step).ceil().max(1.0) * step
    };
    draw_dual_graph(
        frame,
        widget,
        [&rx, &tx],
        percent,
        ("RED", chip.as_deref()),
        (0.0, hi),
    );
}

pub(super) fn network_rate_label(rate: f32) -> String {
    if rate >= 1.0 {
        format!("{rate:.1}M")
    } else if rate >= 0.001 || rate == 0.0 {
        format!("{:.0}K", rate * 1_000.0)
    } else {
        format!("{:.0}B", rate * 1_000_000.0)
    }
}

pub(super) fn sensor_style(kind: u8, style: u8) -> u8 {
    match kind {
        4 => style.min(3),
        5..=7 => style.min(2),
        _ => style.min(1),
    }
}

pub(super) fn sensor_reading(
    widget: &LcdWidget,
    context: &WidgetContext,
) -> (String, f32, Option<String>) {
    let label = match widget.kind {
        4 => "BAT",
        5 => "CPU",
        6 => "TEMP",
        _ => "RAM",
    };
    let (raw, fraction, extra) = match widget.kind {
        4 => {
            let status = battery_status();
            let percent = status.percent;
            (
                percent.map_or("--%".to_owned(), |value| format!("{value}%")),
                f32::from(percent.unwrap_or(0)) / 100.0,
                Some(battery_time_text(status)),
            )
        }
        6 => {
            let temperature = context.temperature;
            (
                temperature.map_or("--°C".to_owned(), |value| format!("{value:.0}°C")),
                temperature.unwrap_or(0.0) / 100.0,
                None,
            )
        }
        kind => {
            let load = if kind == 5 {
                cpu_load_percent()
            } else {
                ram_usage_percent()
            };
            (
                load.map_or("--%".to_owned(), |value| format!("{value}%")),
                f32::from(load.unwrap_or(0)) / 100.0,
                None,
            )
        }
    };
    let text = if widget.option {
        format!("{label} {raw}")
    } else {
        raw
    };
    (text, fraction, extra)
}

pub(super) fn draw_sensor_style(
    frame: &mut image::RgbImage,
    widget: &LcdWidget,
    context: &WidgetContext,
    style: u8,
    percent: u32,
    center_x: u32,
    center_y: u32,
) {
    let (text, fraction, extra) = sensor_reading(widget, context);
    let pixels = |value| scale_lcd_pixels(value, percent);
    let text_w = pixels(text_width(&text, 1));
    let text_h = pixels(7);
    match (widget.kind, style) {
        (4, 2) => {
            let (icon_w, icon_h) = (34, 14);
            let total_w = icon_w + 6 + text_w;
            let total_h = icon_h.max(text_h);
            let (x, y) = centered_box(center_x, center_y, total_w, total_h);
            draw_battery_cells(frame, x, y + (total_h - icon_h) / 2, fraction);
            draw_bitmap_text_percent(
                frame,
                &text,
                x + icon_w + 6,
                y + (total_h - text_h) / 2,
                percent,
                GRAPH_PEN,
            );
        }
        (4, 3) => {
            let small = secondary_text_percent(percent);
            let time = extra.as_deref().unwrap_or("---");
            let time_w = scale_lcd_pixels(text_width(time, 1), small);
            let total_h = text_h + pixels(2) + scale_lcd_pixels(7, small);
            let (x, y) = centered_box(center_x, center_y, text_w, total_h);
            draw_bitmap_text_percent(frame, &text, x, y, percent, GRAPH_PEN);
            draw_bitmap_text_percent(
                frame,
                time,
                x + text_w.saturating_sub(time_w) / 2,
                y + text_h + pixels(2),
                small,
                GRAPH_DIM,
            );
        }
        (5 | 7, 2) => {
            let (bar_w, bar_h) = (104, 9);
            let total_w = text_w.max(bar_w);
            let total_h = text_h + 4 + bar_h;
            let (x, y) = centered_box(center_x, center_y, total_w, total_h);
            draw_bitmap_text_percent(
                frame,
                &text,
                x + (total_w - text_w) / 2,
                y,
                percent,
                GRAPH_PEN,
            );
            draw_segments(frame, x + (total_w - bar_w) / 2, y + text_h + 4, fraction);
        }
        (6, 2) => {
            let (tube_w, tube_h) = (8, 44);
            let total_w = tube_w + 8 + text_w;
            let total_h = tube_h.max(text_h);
            let (x, y) = centered_box(center_x, center_y, total_w, total_h);
            draw_thermometer(frame, x, y + (total_h - tube_h) / 2, fraction);
            draw_bitmap_text_percent(
                frame,
                &text,
                x + tube_w + 8,
                y + (total_h - text_h) / 2,
                percent,
                GRAPH_PEN,
            );
        }
        _ => {
            let bar_h = pixels(3);
            let total_h = text_h + pixels(2) + bar_h;
            let (x, y) = centered_box(center_x, center_y, text_w, total_h);
            draw_bitmap_text_percent(frame, &text, x, y, percent, GRAPH_PEN);
            draw_level_bar(frame, x, y + text_h + pixels(2), text_w, bar_h, fraction);
        }
    }
}

pub(super) fn centered_box(center_x: u32, center_y: u32, width: u32, height: u32) -> (u32, u32) {
    (
        center_x
            .saturating_sub(width / 2)
            .min(u32::from(DISPLAY_WIDTH).saturating_sub(width)),
        center_y
            .saturating_sub(height / 2)
            .min(u32::from(DISPLAY_HEIGHT).saturating_sub(height)),
    )
}

pub(super) fn draw_level_bar(
    frame: &mut image::RgbImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    fraction: f32,
) {
    fill_rect(frame, x, y, width, height, GRAPH_BASE);
    let inner = width.saturating_sub(2);
    let fill = (inner as f32 * fraction.clamp(0.0, 1.0)).round() as u32;
    if fill > 0 {
        fill_rect(
            frame,
            x + 1,
            y + 1,
            fill,
            height.saturating_sub(2),
            GRAPH_PEN,
        );
    }
}

pub(super) fn draw_battery_cells(frame: &mut image::RgbImage, x: u32, y: u32, fraction: f32) {
    let (body_w, body_h) = (30, 14);
    fill_rect(frame, x, y, body_w, 1, GRAPH_BASE);
    fill_rect(frame, x, y + body_h - 1, body_w, 1, GRAPH_BASE);
    fill_rect(frame, x, y, 1, body_h, GRAPH_BASE);
    fill_rect(frame, x + body_w - 1, y, 1, body_h, GRAPH_BASE);
    fill_rect(frame, x + body_w, y + 4, 4, 6, GRAPH_BASE);
    let filled = (fraction.clamp(0.0, 1.0) * 5.0).round() as u32;
    for index in 0..5 {
        let cell_x = x + 2 + index * 6;
        if index < filled {
            fill_rect(frame, cell_x, y + 2, 5, 10, GRAPH_PEN);
        } else {
            outline_rect(frame, cell_x, y + 2, 5, 10, GRAPH_GRID);
        }
    }
}

pub(super) fn draw_segments(frame: &mut image::RgbImage, x: u32, y: u32, fraction: f32) {
    let (cells, cell_w, height) = (21_u32, 4, 9);
    let filled = (fraction.clamp(0.0, 1.0) * cells as f32).round() as u32;
    for index in 0..cells {
        let cell_x = x + index * (cell_w + 1);
        if index < filled {
            fill_rect(frame, cell_x, y, cell_w, height, GRAPH_PEN);
        } else {
            outline_rect(frame, cell_x, y, cell_w, height, GRAPH_GRID);
        }
    }
}

pub(super) fn draw_thermometer(frame: &mut image::RgbImage, x: u32, y: u32, fraction: f32) {
    let (tube_w, tube_h) = (8, 44);
    fill_rect(frame, x, y + 3, tube_w, 1, GRAPH_BASE);
    fill_rect(frame, x, y + tube_h - 1, tube_w, 1, GRAPH_BASE);
    fill_rect(frame, x, y + 3, 1, tube_h - 4, GRAPH_BASE);
    fill_rect(frame, x + tube_w - 1, y + 3, 1, tube_h - 4, GRAPH_BASE);
    fill_rect(frame, x + 2, y, 4, 3, GRAPH_BASE);
    let inner_h = tube_h - 5;
    let fill = (inner_h as f32 * fraction.clamp(0.0, 1.0)).round() as u32;
    if fill > 0 {
        fill_rect(frame, x + 2, y + tube_h - 1 - fill, 4, fill, GRAPH_PEN);
    }
}

pub(super) fn profile_mode_text(mode: Option<PerformanceMode>, full: bool) -> String {
    let Some(mode) = mode else {
        return "--".to_owned();
    };
    if full {
        mode_name(mode).to_ascii_uppercase()
    } else {
        match mode {
            PerformanceMode::Quiet => "SIL",
            PerformanceMode::Balanced => "EQU",
            PerformanceMode::Extreme => "EXT",
            PerformanceMode::User => "XTR",
        }
        .to_owned()
    }
}

pub(super) fn draw_profile_widget(
    frame: &mut image::RgbImage,
    context: &WidgetContext,
    style: u8,
    percent: u32,
    center_x: u32,
    center_y: u32,
) {
    let pixels = |value| scale_lcd_pixels(value, percent);
    let pad = pixels(1);
    let tint = context
        .managed
        .map_or_else(|| mode_rgb(context.mode), |managed| managed.rgb);
    if style == 6 {
        let side = pixels(8);
        let x = center_x
            .saturating_sub(side / 2)
            .min(u32::from(DISPLAY_WIDTH).saturating_sub(side));
        let y = center_y
            .saturating_sub(side / 2)
            .min(u32::from(DISPLAY_HEIGHT).saturating_sub(side));
        fill_rect(frame, x, y, side, side, tint);
        return;
    }
    let full = matches!(style, 2 | 3);
    let line = match context.managed {
        Some(managed) if full => managed.lcd_name.to_owned(),
        Some(managed) => managed.lcd_short.to_owned(),
        None => profile_mode_text(context.mode, full),
    };
    let pen = match style {
        1 => [0, 0, 0],
        3 => tint,
        _ => GRAPH_PEN,
    };
    let text_w = pixels(line.chars().count() as u32 * 6);
    let line_h = pixels(8);
    let dot_w = if style == 4 { pixels(6) } else { 0 };
    let stripe_h = if style == 5 { pixels(3) } else { 0 };
    let total_w = dot_w + text_w;
    let total_h = stripe_h + line_h;
    let (start_x, start_y) = draw_widget_background(
        frame,
        center_x,
        center_y,
        total_w,
        total_h,
        if style == 1 { pad } else { 0 },
    );
    if style == 4 {
        let size = pixels(4);
        fill_rect(
            frame,
            start_x,
            start_y + (line_h - size) / 2,
            size,
            size,
            tint,
        );
    }
    if style == 5 {
        fill_rect(frame, start_x, start_y, text_w, pixels(2), tint);
    }
    let text_x = start_x + dot_w;
    let text_y = start_y + stripe_h;
    draw_bitmap_text_percent(frame, &line, text_x, text_y, percent, pen);
}

pub(super) fn draw_gauge(frame: &mut image::RgbImage, value: u8, percent: u32) {
    let text = format!("{value}%");
    draw_level_card(frame, "CPU", Some(&text), value, &text, percent);
}

pub(super) fn draw_level_card(
    frame: &mut image::RgbImage,
    label: &str,
    header: Option<&str>,
    value: u8,
    caption: &str,
    percent: u32,
) {
    draw_graph_header(frame, label, header, percent);
    let x = 6;
    let y = (frame.height() / 3).max(7 + scale_lcd_pixels(9, percent));
    let width = frame.width() - 12;
    let height = (frame.height() / 6 + 1).min(14);
    outline_rect(frame, x, y, width, height, GRAPH_BASE);
    let filled = (f32::from(value.min(100)) / 100.0 * (width - 4) as f32).round() as u32;
    if filled > 0 {
        fill_rect(frame, x + 2, y + 2, filled, height - 4, GRAPH_PEN);
    }
    let text_scale = if frame.height() < u32::from(DISPLAY_HEIGHT) {
        1
    } else {
        2
    };
    let text_x = (frame.width() - text_width(caption, text_scale)) / 2;
    let text_y = (frame.height() * 3 / 5).max(y + height + 4);
    draw_bitmap_text(frame, caption, text_x, text_y, text_scale, GRAPH_PEN);
}

pub(super) fn battery_time_text(status: BatteryStatus) -> String {
    match (status.percent, status.ac) {
        (None, _) => "---".to_owned(),
        (Some(_), true) => "AC".to_owned(),
        (Some(_), false) => match status.seconds_left {
            Some(seconds) if seconds >= 3600 => {
                format!("{}H{:02}", seconds / 3600, (seconds % 3600) / 60)
            }
            Some(seconds) => format!("{}M", (seconds / 60).max(1)),
            None => "---".to_owned(),
        },
    }
}

pub(super) fn draw_battery_card(
    frame: &mut image::RgbImage,
    status: BatteryStatus,
    header_percent: u32,
) {
    let percent = status.percent.map(|value| format!("{value}%"));
    draw_level_card(
        frame,
        "BAT",
        percent.as_deref(),
        status.percent.unwrap_or(0),
        &battery_time_text(status),
        header_percent,
    );
}

pub(super) fn draw_placeholder(frame: &mut image::RgbImage, text: &str, percent: u32) {
    let width = scale_lcd_pixels(text_width(text, 1), percent);
    let height = scale_lcd_pixels(8, percent);
    let x = frame.width().saturating_sub(width) / 2;
    let y = frame.height().saturating_sub(height) / 2;
    draw_bitmap_text_percent(frame, text, x, y, percent, GRAPH_PEN);
}

pub(super) fn graph_label(kind: u8) -> &'static str {
    match kind {
        15 => "CPU",
        16 => "RAM",
        17 => "BAT",
        18 => "GPU",
        19 => "CPU/GPU",
        20 => "CPU/RAM",
        21 => "GPU",
        22 => "RED",
        23 => "DISK",
        24 => "CPU",
        26 => "TEMP",
        _ => "BAT",
    }
}

pub(super) fn draw_history_header(
    frame: &mut image::RgbImage,
    label: &str,
    value: Option<&str>,
    percent: u32,
) {
    pub(super) const PADDING: u32 = 4;
    let plot = graph_plot(frame.dimensions(), percent);
    if let Some(value) = value {
        let right = frame.width() - PADDING;
        let label_width = text_width(label, 1) + 5;
        let value_width = text_width(value, 1).max(1);
        let row_width = right - PADDING;
        let available = if label_width + value_width <= row_width {
            draw_bitmap_text(frame, label, PADDING, 5, 1, GRAPH_SOFT);
            row_width - label_width
        } else {
            row_width
        };
        let percent = percent.min((available * 100 + 49) / value_width).max(100);
        let width = scale_lcd_pixels(value_width, percent);
        draw_bitmap_text_percent(
            frame,
            value,
            right.saturating_sub(width),
            5,
            percent,
            GRAPH_PEN,
        );
    } else {
        let width = text_width(label, 1).max(1);
        let percent = percent.min((frame.width() - 2 * PADDING) * 100 / width);
        draw_bitmap_text_percent(frame, label, PADDING, 5, percent, GRAPH_SOFT);
    }
    let separator = plot.bottom - plot.gh;
    fill_rect(frame, plot.gx, separator, plot.gw, 1, GRAPH_GRID);
}

pub(super) fn draw_graph_header(
    frame: &mut image::RgbImage,
    label: &str,
    value: Option<&str>,
    percent: u32,
) {
    let content_width = text_width(label, 1) + value.map_or(0, |value| text_width(value, 1) + 2);
    let percent = percent.min((frame.width() - 12) * 100 / content_width.max(1));
    let pixels = |value| scale_lcd_pixels(value, percent);
    draw_bitmap_text_percent(frame, label, 4, 4, percent, GRAPH_DIM);
    let Some(value) = value else {
        return;
    };
    let width = pixels(text_width(value, 1) + 2);
    let x = frame.width() - 4 - width;
    fill_rect(frame, x, 4, width, pixels(9), GRAPH_PEN);
    draw_bitmap_text_percent(
        frame,
        value,
        x + pixels(1),
        4 + pixels(1),
        percent,
        [0, 0, 0],
    );
}

pub(super) fn text_width(text: &str, scale: u32) -> u32 {
    let chars = text.chars().count();
    if chars == 0 {
        return 0;
    }
    (chars as u32 - 1)
        .saturating_mul(6)
        .saturating_mul(scale)
        .saturating_add(5_u32.saturating_mul(scale))
}

pub(super) fn draw_graph_guides(
    frame: &mut image::RgbImage,
    plot: &GraphPlot,
    lo: f32,
    hi: f32,
    threshold: Option<u32>,
) {
    if let Some(y) = threshold {
        dash_row(frame, plot.gx, plot.gw, y, GRAPH_THRESH, 2, 2);
    }
    if lo <= 0.0 && hi >= 100.0 {
        dash_row(
            frame,
            plot.gx,
            plot.gw,
            plot.y(50.0, lo, hi),
            GRAPH_GRID,
            1,
            3,
        );
    }
}

pub(super) fn dash_row(
    frame: &mut image::RgbImage,
    x: u32,
    width: u32,
    y: u32,
    color: [u8; 3],
    on: u32,
    off: u32,
) {
    for column in 0..width {
        if column % (on + off) < on {
            put_pixel(frame, x + column, y, color);
        }
    }
}

pub(super) fn draw_graph_baseline(frame: &mut image::RgbImage, plot: &GraphPlot) {
    fill_rect(frame, plot.gx, plot.bottom, plot.gw, 1, GRAPH_BASE);
}

pub(super) fn outline_rect(
    frame: &mut image::RgbImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    color: [u8; 3],
) {
    fill_rect(frame, x, y, width, 1, color);
    fill_rect(frame, x, y + height - 1, width, 1, color);
    fill_rect(frame, x, y, 1, height, color);
    fill_rect(frame, x + width - 1, y, 1, height, color);
}

pub(super) fn put_pixel(frame: &mut image::RgbImage, x: u32, y: u32, color: [u8; 3]) {
    if x < frame.width() && y < frame.height() {
        frame.put_pixel(x, y, image::Rgb(color));
    }
}

pub(super) fn fill_rect(
    frame: &mut image::RgbImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    color: [u8; 3],
) {
    for py in y..y + height {
        for px in x..x + width {
            put_pixel(frame, px, py, color);
        }
    }
}

/// Trazo de una serie: color, punto final, halo y umbral opcional.
#[derive(Clone, Copy)]
pub(super) struct SeriesPen {
    pub(super) color: [u8; 3],
    pub(super) dot: bool,
    pub(super) halo: bool,
    pub(super) threshold: Option<u32>,
}

impl SeriesPen {
    /// Serie principal: trazo blanco con punto en la última muestra.
    pub(super) const fn primary(threshold: Option<u32>) -> Self {
        Self {
            color: GRAPH_PEN,
            dot: true,
            halo: false,
            threshold,
        }
    }

    /// Serie secundaria de las gráficas dobles: gris con halo y sin punto.
    pub(super) const SECONDARY: Self = Self {
        color: GRAPH_GPU_PEN,
        dot: false,
        halo: true,
        threshold: None,
    };
}

pub(super) fn draw_series(
    frame: &mut image::RgbImage,
    values: &[f32],
    style: u8,
    plot: &GraphPlot,
    (lo, hi): (f32, f32),
    series: SeriesPen,
) {
    let SeriesPen {
        color: pen,
        dot,
        halo,
        threshold,
    } = series;
    if values.is_empty() {
        return;
    }
    match style {
        2 => {
            draw_bars(frame, values, plot, lo, hi, pen);
            return;
        }
        6 => {
            draw_band(frame, values, plot, lo, hi, pen);
            return;
        }
        7 => {
            draw_spikes(frame, values, plot, lo, hi, pen, threshold);
            return;
        }
        8 => {
            draw_mirror(frame, values, plot, lo, hi);
            return;
        }
        _ => {}
    }
    let step = style == 3;
    let tops = graph_tops(values, plot, step, lo, hi);
    if style == 1 {
        draw_dither(frame, plot, &tops);
    }
    if halo {
        // Halo oscuro + trazo punteado: la segunda serie se distingue sobre la trama.
        draw_stroke(frame, plot, &tops, 3, GRAPH_SHADOW, false, false);
        draw_stroke(frame, plot, &tops, 1, pen, false, true);
    } else if style == 4 {
        draw_dots(frame, plot, &tops, pen);
    } else {
        let thickness = if matches!(style, 0 | 3) { 1 } else { 2 };
        draw_stroke(frame, plot, &tops, thickness, pen, step, false);
    }
    if let Some(threshold) = threshold {
        draw_amber(frame, plot, &tops, threshold);
    }
    if dot {
        draw_dot(frame, values, plot, lo, hi);
    }
}

pub(super) fn graph_tops(
    values: &[f32],
    plot: &GraphPlot,
    step: bool,
    lo: f32,
    hi: f32,
) -> Vec<u32> {
    let count = values.len();
    if count == 0 {
        return Vec::new();
    }
    let y_at = |index: usize| plot.y(values[index], lo, hi);
    (0..plot.gw)
        .map(|x| {
            let sample = x as f32 / (plot.gw - 1) as f32 * (count - 1) as f32;
            if step || count == 1 {
                return y_at((sample as usize).min(count - 1));
            }
            let index = (sample.floor() as usize).min(count - 2);
            let fraction = sample - index as f32;
            let previous = y_at(index) as f32;
            let next = y_at(index + 1) as f32;
            (previous + (next - previous) * fraction).round() as u32
        })
        .collect()
}

pub(super) fn draw_stroke(
    frame: &mut image::RgbImage,
    plot: &GraphPlot,
    tops: &[u32],
    thickness: u32,
    pen: [u8; 3],
    step: bool,
    dashed: bool,
) {
    for (x, &top) in tops.iter().enumerate() {
        if dashed && x % 2 == 1 {
            continue;
        }
        let column = plot.gx + x as u32;
        if step && x > 0 && tops[x - 1] != top {
            let previous = tops[x - 1];
            fill_rect(
                frame,
                column,
                previous.min(top),
                thickness,
                previous.abs_diff(top) + 1,
                pen,
            );
        }
        fill_rect(
            frame,
            column,
            top.saturating_sub(thickness - 1),
            1,
            thickness,
            pen,
        );
    }
}

pub(super) fn draw_dither(frame: &mut image::RgbImage, plot: &GraphPlot, tops: &[u32]) {
    for (x, &top) in tops.iter().enumerate() {
        let x = x as u32;
        let column = plot.gx + x;
        fill_rect(frame, column, top, 1, plot.bottom - top + 1, LCD_GRAPH_FILL);
        for y in (top..plot.bottom).filter(|y| (x + y % 4).is_multiple_of(4) && y % 2 == 0) {
            put_pixel(frame, column, y, LCD_GRAPH_PATTERN);
        }
    }
}

pub(super) fn draw_dots(frame: &mut image::RgbImage, plot: &GraphPlot, tops: &[u32], pen: [u8; 3]) {
    for (x, &top) in tops.iter().enumerate().step_by(3) {
        put_pixel(frame, plot.gx + x as u32, top, pen);
    }
}

pub(super) fn draw_bars(
    frame: &mut image::RgbImage,
    values: &[f32],
    plot: &GraphPlot,
    lo: f32,
    hi: f32,
    pen: [u8; 3],
) {
    let count = values.len();
    for bar in 0..30_u32 {
        let index = ((bar as f32 * (count - 1) as f32 / 29.0).round() as usize).min(count - 1);
        let top = plot.y(values[index], lo, hi);
        let height = plot.bottom - top;
        if height > 0 {
            fill_rect(frame, plot.gx + 2 + bar * 5, top, 3, height, pen);
        }
    }
}

pub(super) fn draw_spikes(
    frame: &mut image::RgbImage,
    values: &[f32],
    plot: &GraphPlot,
    lo: f32,
    hi: f32,
    pen: [u8; 3],
    threshold: Option<u32>,
) {
    let tops = graph_tops(values, plot, false, lo, hi);
    for (x, &top) in tops.iter().enumerate().step_by(2) {
        let color = match threshold {
            Some(threshold) if top < threshold => GRAPH_AMBER,
            _ => pen,
        };
        fill_rect(
            frame,
            plot.gx + x as u32,
            top,
            1,
            plot.bottom - top + 1,
            color,
        );
    }
}

pub(super) fn draw_band(
    frame: &mut image::RgbImage,
    values: &[f32],
    plot: &GraphPlot,
    lo: f32,
    hi: f32,
    pen: [u8; 3],
) {
    let count = values.len();
    let radius = 8_usize;
    for x in 0..plot.gw {
        let index = (x as f32 / (plot.gw - 1) as f32 * (count - 1) as f32).round() as usize;
        let start = index.saturating_sub(radius);
        let end = (index + radius).min(count - 1);
        let window = &values[start..=end];
        let high = window.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let low = window.iter().copied().fold(f32::INFINITY, f32::min);
        let y_high = plot.y(high, lo, hi);
        let y_low = plot.y(low, lo, hi);
        for y in y_high..=y_low {
            if (x + y) % 3 == 0 {
                put_pixel(frame, plot.gx + x, y, GRAPH_DITHER);
            }
        }
        put_pixel(frame, plot.gx + x, plot.y(values[index], lo, hi), pen);
    }
}

pub(super) fn draw_mirror(
    frame: &mut image::RgbImage,
    values: &[f32],
    plot: &GraphPlot,
    lo: f32,
    hi: f32,
) {
    let tops = graph_tops(values, plot, false, lo, hi);
    let axis = plot.bottom - (plot.gh - 2) / 2;
    for (x, &top) in tops.iter().enumerate() {
        let low = 2 * axis - top;
        let (upper, lower) = (top.min(low), top.max(low));
        for y in upper..=lower {
            if (x as u32 + y).is_multiple_of(3) {
                put_pixel(frame, plot.gx + x as u32, y, GRAPH_DITHER);
            }
        }
        put_pixel(frame, plot.gx + x as u32, top, GRAPH_PEN);
        put_pixel(frame, plot.gx + x as u32, low, GRAPH_SOFT);
    }
}

pub(super) fn draw_amber(
    frame: &mut image::RgbImage,
    plot: &GraphPlot,
    tops: &[u32],
    threshold: u32,
) {
    for (x, &top) in tops.iter().enumerate() {
        if top < threshold {
            fill_rect(
                frame,
                plot.gx + x as u32,
                top.saturating_sub(1),
                1,
                2,
                GRAPH_AMBER,
            );
        }
    }
}

pub(super) fn draw_dot(
    frame: &mut image::RgbImage,
    values: &[f32],
    plot: &GraphPlot,
    lo: f32,
    hi: f32,
) {
    let value = values.last().copied().unwrap_or(0.0);
    let y = plot.y(value, lo, hi);
    fill_rect(
        frame,
        plot.gx + plot.gw - 2,
        y.saturating_sub(1),
        3,
        3,
        GRAPH_PEN,
    );
}
