//! Componentes de interfaz reutilizables, estilos y selectores de color.

use super::*;

// egui 0.36 no expone peso; los estilos 300/500/600 usan Bahnschrift Regular.
pub(super) fn heading_family() -> egui::FontFamily {
    egui::FontFamily::Name("heading".into())
}

// Saira es la tipografía de marca de Corsair (brand book); la barra usa SemiBold.
pub(super) fn bar_label_family() -> egui::FontFamily {
    egui::FontFamily::Name("saira".into())
}

pub(super) fn section_heading(value: &str) -> RichText {
    rich_text(value)
        .size(23.0)
        .color(text())
        .family(heading_family())
        .line_height(Some(27.6))
}

pub(super) fn style_application(context: &eframe::CreationContext<'_>, dark: bool) {
    DARK_THEME.store(dark, Ordering::Relaxed);
    let mut fonts = egui::FontDefinitions::default();
    for (name, path) in [
        ("Segoe UI", r"C:\Windows\Fonts\segoeui.ttf"),
        ("Consolas", r"C:\Windows\Fonts\consola.ttf"),
        ("Bahnschrift", r"C:\Windows\Fonts\bahnschrift.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
        }
    }
    if fonts.font_data.contains_key("Segoe UI") {
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "Segoe UI".to_owned());
    }
    if fonts.font_data.contains_key("Consolas") {
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .insert(0, "Consolas".to_owned());
    }
    fonts.font_data.insert(
        "Saira".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../assets/Saira-SemiBold.ttf"
        ))),
    );
    // Los símbolos que no tengan las fuentes propias salen de las predeterminadas de egui.
    let proportional = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    proportional.push("Hack".to_owned());
    let fallback = proportional.clone();
    let saira_fonts = fonts.families.entry(bar_label_family()).or_default();
    saira_fonts.push("Saira".to_owned());
    saira_fonts.extend(fallback.iter().cloned());
    let heading_fonts = fonts.families.entry(heading_family()).or_default();
    if fonts.font_data.contains_key("Bahnschrift") {
        heading_fonts.push("Bahnschrift".to_owned());
    }
    heading_fonts.extend(fallback);
    context.egui_ctx.set_fonts(fonts);

    let mut dark_visuals = egui::Visuals::dark();
    dark_visuals.panel_fill = BASE0;
    dark_visuals.window_fill = BASE1;
    dark_visuals.faint_bg_color = BASE2;
    dark_visuals.extreme_bg_color = Color32::from_rgb(10, 14, 18);
    dark_visuals.override_text_color = Some(BASE5);
    dark_visuals.weak_text_color = Some(BASE6);
    dark_visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BASE4);
    dark_visuals.widgets.noninteractive.fg_stroke.color = BASE5;
    dark_visuals.widgets.inactive.weak_bg_fill = BASE2;
    dark_visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 64, 72);
    dark_visuals.widgets.active.weak_bg_fill = Color32::from_rgb(48, 64, 72);
    dark_visuals.widgets.open.weak_bg_fill = BASE2;
    dark_visuals.widgets.inactive.bg_fill = BASE2;
    dark_visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BASE4);
    dark_visuals.widgets.inactive.fg_stroke.color = BASE5;
    dark_visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 64, 72);
    dark_visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    dark_visuals.widgets.hovered.fg_stroke.color = Color32::WHITE;
    dark_visuals.widgets.active.bg_fill = Color32::from_rgb(48, 64, 72);
    dark_visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    dark_visuals.widgets.active.fg_stroke.color = BASE5;
    dark_visuals.widgets.open.bg_fill = BASE2;
    dark_visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    dark_visuals.widgets.open.fg_stroke.color = BASE5;
    dark_visuals.selection.bg_fill = ACCENT;
    dark_visuals.selection.stroke.color = Color32::BLACK;

    let light_bg = Color32::from_rgb(245, 246, 248);
    let light_panel = Color32::WHITE;
    let light_alt = Color32::from_rgb(237, 240, 243);
    let light_line = Color32::from_rgb(204, 211, 218);
    let light_text = Color32::from_rgb(26, 32, 38);
    let mut light_visuals = egui::Visuals::light();
    light_visuals.panel_fill = light_bg;
    light_visuals.window_fill = light_panel;
    light_visuals.faint_bg_color = light_alt;
    light_visuals.extreme_bg_color = Color32::from_rgb(231, 235, 239);
    let light_focus = Color32::from_rgb(132, 97, 0);
    light_visuals.override_text_color = Some(light_text);
    light_visuals.weak_text_color = Some(Color32::from_rgb(96, 108, 120));
    light_visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, light_line);
    light_visuals.widgets.noninteractive.fg_stroke.color = light_text;
    light_visuals.widgets.inactive.weak_bg_fill = light_alt;
    light_visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(255, 239, 174);
    light_visuals.widgets.active.weak_bg_fill = Color32::from_rgb(255, 239, 174);
    light_visuals.widgets.open.weak_bg_fill = light_alt;
    light_visuals.widgets.inactive.bg_fill = light_alt;
    light_visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, light_line);
    light_visuals.widgets.inactive.fg_stroke.color = light_text;
    light_visuals.widgets.hovered.bg_fill = Color32::from_rgb(255, 239, 174);
    light_visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, light_focus);
    light_visuals.widgets.hovered.fg_stroke.color = light_text;
    light_visuals.widgets.active.bg_fill = Color32::from_rgb(255, 239, 174);
    light_visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, light_focus);
    light_visuals.widgets.active.fg_stroke.color = light_text;
    light_visuals.widgets.open.bg_fill = light_alt;
    light_visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, light_focus);
    light_visuals.widgets.open.fg_stroke.color = light_text;
    light_visuals.selection.bg_fill = ACCENT;
    light_visuals.selection.stroke.color = Color32::BLACK;
    for visuals in [&mut dark_visuals, &mut light_visuals] {
        visuals.widgets.inactive.corner_radius = 5.into();
        visuals.widgets.hovered.corner_radius = 5.into();
        visuals.widgets.active.corner_radius = 5.into();
        visuals.widgets.open.corner_radius = 5.into();
    }

    let mut style = (*context.egui_ctx.style_of(egui::Theme::Dark)).clone();
    style.spacing.item_spacing = Vec2::new(9.0, 9.0);
    style.spacing.button_padding = Vec2::new(11.0, 7.0);
    style.spacing.interact_size = Vec2::new(40.0, 32.0);
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(10.5));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(11.5));
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(23.0, heading_family()),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(11.5, heading_family()),
    );
    style.visuals = dark_visuals;
    let mut light_style = style.clone();
    light_style.visuals = light_visuals;
    context.egui_ctx.set_style_of(egui::Theme::Dark, style);
    context
        .egui_ctx
        .set_style_of(egui::Theme::Light, light_style);
    context.egui_ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
}

pub(super) fn small_text_button(ui: &mut egui::Ui, text: RichText) -> egui::Response {
    ui.add(egui::Button::new(text).small())
}

pub(super) fn lcd_editor_panel<R>(
    ui: &mut egui::Ui,
    width: f32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(panel())
                .stroke(egui::Stroke::new(1.0, line()))
                .corner_radius(9_u8)
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add_contents(ui)
                })
                .inner
        },
    )
    .inner
}

pub(super) fn lcd_advanced_group(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(console())
        .stroke(egui::Stroke::new(1.0, line()))
        .corner_radius(6_u8)
        .inner_margin(7.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}

pub(super) fn lcd_widget_edge_alignment(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    ui.label(rich_text("Alinear a un borde").size(12.0).strong());
    let mut changed = false;
    let canvas_size = widget.canvas_size;
    let is_graph = matches!(widget.kind, 15..=26);
    ui.horizontal(|ui| {
        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        if let Some([widget_width, widget_height]) = canvas_size
            && !is_graph
        {
            changed |= lcd_pixel_position_field(
                ui,
                width,
                "X",
                &mut widget.x,
                DISPLAY_WIDTH,
                widget_width,
            );
            changed |= lcd_pixel_position_field(
                ui,
                width,
                "Y",
                &mut widget.y,
                DISPLAY_HEIGHT,
                widget_height,
            );
        } else if let Some([graph_width, graph_height]) = canvas_size {
            changed |=
                lcd_graph_position_field(ui, width, "X", &mut widget.x, DISPLAY_WIDTH, graph_width);
            changed |= lcd_graph_position_field(
                ui,
                width,
                "Y",
                &mut widget.y,
                DISPLAY_HEIGHT,
                graph_height,
            );
        } else {
            changed |= lcd_position_field(ui, width, "X", &mut widget.x, DISPLAY_WIDTH);
            changed |= lcd_position_field(ui, width, "Y", &mut widget.y, DISPLAY_HEIGHT);
        }
    });
    let [[left, right], [top, bottom]] = lcd_widget_position_limits(widget);
    widget.x = widget.x.clamp(left, right);
    widget.y = widget.y.clamp(top, bottom);
    let center = |end: u8| {
        if canvas_size.is_some() && !is_graph {
            end / 2
        } else {
            50
        }
    };
    for (position, values, options) in [
        (
            &mut widget.x,
            [left, center(right), right],
            ["Izquierda", "Centrar X", "Derecha"],
        ),
        (
            &mut widget.y,
            [top, center(bottom), bottom],
            ["Arriba", "Centrar Y", "Abajo"],
        ),
    ] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.spacing_mut().button_padding.x = 4.0;
            let width = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
            for (value, label) in values.into_iter().zip(options) {
                let button =
                    lcd_widget_choice(rich_text(label).size(11.5), *position == value).truncate();
                if ui.add_sized([width, 28.0], button).clicked() {
                    changed |= value != *position;
                    *position = value;
                }
            }
        });
    }
    changed
}

pub(super) fn lcd_sensor_appearance(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    ui.horizontal(|ui| {
        ui.label(rich_text("Estilo en la LCD").size(12.0).strong());
        if widget.kind == 6 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(rich_text("Sobre el sensor EC").size(10.5).color(muted()), |ui| {
                    ui.set_max_width(240.0);
                    ui.label(rich_text("Esta lectura viene del sensor EC de la Voyager. La temperatura del paquete de CPU se mide por separado."));
                });
            });
        }
    });
    let current = sensor_style(widget.kind, widget.style);
    let label = match widget.kind {
        4 => "Mostrar etiqueta BAT",
        5 => "Mostrar etiqueta CPU",
        6 => "Mostrar etiqueta TEMP",
        _ => "Mostrar etiqueta RAM",
    };
    let options: &[(&str, &str)] = match widget.kind {
        4 => &[
            ("Texto", "Valor y etiqueta como hoy"),
            ("Barra", "Valor con barra de nivel debajo"),
            ("Celdas", "Ícono de batería con cinco celdas"),
            ("Autonomía", "Porcentaje y tiempo restante o AC"),
        ],
        6 => &[
            ("Texto", "Valor y etiqueta como hoy"),
            ("Barra", "Valor con barra de 0 a 100 °C"),
            ("Termómetro", "Tubo vertical con mercurio"),
        ],
        _ => &[
            ("Texto", "Valor y etiqueta como hoy"),
            ("Barra", "Valor con barra de nivel debajo"),
            ("Medidor", "Valor grande y barra segmentada"),
        ],
    };
    let next = lcd_style_grid(ui, widget.kind, current, options).unwrap_or(current);

    let label_changed = lcd_widget_switch(
        ui,
        &mut widget.option,
        label,
        "Mostrar BAT, CPU, TEMP o RAM junto al valor",
    );
    if label_changed || current != next {
        widget.style = next;
        widget.scale = widget.scale.min(max_widget_scale(widget));
        return true;
    }
    false
}

pub(super) const LCD_TEXT_STYLES: &[(&str, &str)] = &[
    ("Normal", "Texto blanco sobre el fondo"),
    ("Invertido", "Texto negro sobre un recuadro blanco"),
];
pub(super) const LCD_PROFILE_STYLES: &[(&str, &str)] = &[
    ("Normal", "Sigla del perfil: SIL, EQU, EXT o USU"),
    ("Invert.", "Sigla negra sobre un recuadro blanco"),
    ("Nombre", "Nombre completo del perfil"),
    ("Color", "Nombre completo en el color del perfil"),
    ("Punto", "Punto del color del perfil junto a la sigla"),
    ("Tira", "Franja del color del perfil arriba de la sigla"),
    ("Cuadro", "Solo un cuadrado lleno con el color del perfil"),
];

pub(super) fn lcd_widget_styles(
    ui: &mut egui::Ui,
    kind: u8,
    current: u8,
    options: &[(&str, &str)],
) -> Option<u8> {
    ui.label(rich_text("Estilo en la LCD").size(12.0).strong());
    lcd_style_grid(ui, kind, current, options)
}

pub(super) fn lcd_style_grid(
    ui: &mut egui::Ui,
    kind: u8,
    current: u8,
    options: &[(&str, &str)],
) -> Option<u8> {
    let columns = match kind {
        12 => 4,
        4 if ui.available_width() < 245.0 => 2,
        _ => options.len(),
    };
    let gap = 5.0;
    let width = (ui.available_width() - gap * columns.saturating_sub(1) as f32) / columns as f32;
    let mut next = None;
    for (row, options) in options.chunks(columns).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (column, &option) in options.iter().enumerate() {
                let style = (row * columns + column) as u8;
                if lcd_style_choice(
                    ui,
                    width,
                    46.0,
                    (kind, style),
                    option,
                    current == style,
                    |frame| {
                        draw_lcd_style_sample(frame, kind, style);
                    },
                ) {
                    next = Some(style);
                }
            }
        });
    }
    next
}

pub(super) fn draw_lcd_style_sample(frame: &mut image::RgbImage, kind: u8, style: u8) {
    if kind == 12 {
        let history = SensorHistory::default();
        let context = WidgetContext {
            temperature: None,
            mode: Some(PerformanceMode::Extreme),
            managed: None,
            connected: true,
            history: &history,
        };
        draw_profile_widget(frame, &context, style, 100, 24, 9);
        return;
    }
    if matches!(kind, 4..=7) {
        let (value, fraction) = match kind {
            4 => ("81%", 0.81),
            5 => ("24%", 0.24),
            6 => ("71°C", 0.71),
            _ => ("48%", 0.48),
        };
        let text_x = (49 - text_width(value, 1)) / 2;
        match (kind, style) {
            (4, 2) => draw_battery_cells(frame, 7, 3, fraction),
            (4, 3) => {
                draw_bitmap_text(frame, value, text_x, 1, 1, GRAPH_PEN);
                draw_bitmap_text(frame, "2H15", 13, 10, 1, GRAPH_SOFT);
            }
            (6, 2) => {
                outline_rect(frame, 8, 2, 5, 12, GRAPH_BASE);
                fill_rect(frame, 10, 6, 1, 9, GRAPH_PEN);
                fill_rect(frame, 8, 14, 5, 3, GRAPH_PEN);
                draw_bitmap_text(frame, value, 18, 6, 1, GRAPH_PEN);
            }
            (5 | 7, 2) => {
                draw_bitmap_text(frame, value, text_x, 2, 1, GRAPH_PEN);
                for i in 0..10 {
                    let color = if (i as f32) < fraction * 10.0 {
                        GRAPH_PEN
                    } else {
                        GRAPH_BASE
                    };
                    fill_rect(frame, 5 + i * 4, 12, 3, 4, color);
                }
            }
            (_, 1) => {
                draw_bitmap_text(frame, value, text_x, 2, 1, GRAPH_PEN);
                draw_level_bar(frame, 9, 12, 31, 4, fraction);
            }
            _ => draw_bitmap_text(frame, value, text_x, 6, 1, GRAPH_PEN),
        }
        return;
    }
    let sample = match kind {
        1 | 2 | 10 | 11 => "09:44",
        3 => "VIE",
        8 | 9 => "04/12",
        14 => "CON",
        _ => "HOLA",
    };
    let width = text_width(sample, 1);
    let x = (49 - width) / 2;
    if style == 1 {
        fill_rect(frame, x - 3, 4, width + 6, 11, GRAPH_PEN);
    }
    draw_bitmap_text(
        frame,
        sample,
        x,
        6,
        1,
        if style == 1 { [0, 0, 0] } else { GRAPH_PEN },
    );
}

pub(super) fn lcd_widget_choice(label: RichText, selected: bool) -> egui::Button<'static> {
    let button = egui::Button::new(label).selected(selected);
    if selected {
        button
            .fill(selected_row())
            .stroke(egui::Stroke::new(1.0, ACCENT))
    } else {
        button
    }
}

pub(super) fn lcd_widget_size(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    let current = widget_percent(widget);
    let maximum = max_widget_percent(widget);
    let mut percent = current;
    let custom_box = widget.canvas_size.is_some() && !matches!(widget.kind, 15..=26);
    let mut preset_clicked = false;
    ui.add_sized(
        [ui.available_width(), 30.0],
        egui::DragValue::new(&mut percent)
            .range(WIDGET_PERCENT_MIN..=maximum)
            .suffix(" %")
            .update_while_editing(false),
    )
    .on_hover_text(format!(
        "{}  ({}–{} %)",
        tr_text("Tamaño del widget"),
        WIDGET_PERCENT_MIN,
        maximum
    ));

    egui::ComboBox::from_id_salt("lcd-widget-size-presets")
        .selected_text(rich_text("Preajustes").size(11.5))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for preset in (WIDGET_PERCENT_MIN..=maximum).step_by(50) {
                if ui
                    .selectable_label(
                        preset == current && !custom_box,
                        plain_text(format!("{preset} %")),
                    )
                    .clicked()
                {
                    percent = preset;
                    preset_clicked = true;
                }
            }
        });

    if percent == current && !(custom_box && preset_clicked) {
        return false;
    }
    if custom_box {
        let [x, y, width, height] = lcd_widget_rect(widget);
        widget.canvas_size = None;
        widget.x = (((x + width / 2) * 100 + u32::from(DISPLAY_WIDTH) / 2)
            / u32::from(DISPLAY_WIDTH)) as u8;
        widget.y = (((y + height / 2) * 100 + u32::from(DISPLAY_HEIGHT) / 2)
            / u32::from(DISPLAY_HEIGHT)) as u8;
    }
    widget.size_percent = Some(percent);
    true
}

pub(super) fn lcd_widget_switch(
    ui: &mut egui::Ui,
    enabled: &mut bool,
    label: &str,
    tip: &str,
) -> bool {
    let clicked = ui
        .horizontal(|ui| {
            ui.label(rich_text(label).size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                settings_switch(ui, *enabled, label, GOOD)
                    .on_hover_text(tr_text(tip))
                    .clicked()
            })
            .inner
        })
        .inner;
    if clicked {
        *enabled = !*enabled;
    }
    clicked
}

pub(super) fn lcd_widget_segments(
    ui: &mut egui::Ui,
    selected: u8,
    choices: &[(u8, &str)],
) -> Option<u8> {
    ui.horizontal(|ui| {
        let mut next = None;
        let width = (ui.available_width()
            - ui.spacing().item_spacing.x * choices.len().saturating_sub(1) as f32)
            / choices.len() as f32;
        for &(value, label) in choices {
            if ui
                .add_sized(
                    [width, 28.0],
                    lcd_widget_choice(rich_text(label).size(12.0), selected == value),
                )
                .clicked()
            {
                next = Some(value);
            }
        }
        next
    })
    .inner
}

pub(super) fn lcd_clock_settings(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    ui.label(rich_text("Formato de hora").size(11.5).color(muted()));
    let mut changed = false;
    if let Some(format) = lcd_widget_segments(
        ui,
        u8::from(widget.option),
        &[(1, "12 horas"), (0, "24 horas")],
    ) {
        let hour12 = format == 1;
        changed |= widget.option != hour12;
        widget.option = hour12;
        if !hour12 {
            widget.meridiem = false;
        }
    }
    ui.add_space(6.0);
    changed |= lcd_widget_switch(
        ui,
        &mut widget.seconds,
        "Mostrar segundos",
        "Mostrar los segundos",
    );
    if widget.option {
        changed |= lcd_widget_switch(
            ui,
            &mut widget.meridiem,
            "Mostrar AM/PM",
            "Mostrar AM o PM después de la hora",
        );
    }
    changed
}

pub(super) const LCD_GRAPH_STYLES: [(&str, &str); 9] = [
    ("Línea", "Una línea de 1 px por segundo"),
    ("Área", "Relleno tramado bajo la línea"),
    ("Barras", "Una barra cada dos segundos"),
    ("Escalón", "Mantiene el valor hasta la muestra siguiente"),
    ("Puntos", "Un punto cada tres píxeles, sin línea"),
    ("Doble", "Trazo de 2 px sin relleno"),
    (
        "Banda",
        "Banda con el mínimo y el máximo de los últimos 16 s",
    ),
    ("Picos", "Impulsos verticales desde la base"),
    ("Espejo", "La curva reflejada bajo un eje central"),
];

pub(super) fn lcd_graph_style_choice(
    ui: &mut egui::Ui,
    width: f32,
    style: u8,
    selected: bool,
) -> bool {
    lcd_style_choice(
        ui,
        width,
        46.0,
        (0, style),
        LCD_GRAPH_STYLES[usize::from(style)],
        selected,
        |frame| {
            let plot = GraphPlot {
                gx: 2,
                gw: 45,
                gh: 15,
                bottom: 16,
            };
            draw_series(
                frame,
                &[18.0, 27.0, 25.0, 62.0, 48.0, 74.0, 52.0, 68.0, 80.0],
                style,
                &plot,
                (0.0, 100.0),
                SeriesPen {
                    dot: false,
                    ..SeriesPen::primary(None)
                },
            );
        },
    )
}

pub(super) fn lcd_style_choice(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    key: (u8, u8),
    (label, tip): (&str, &str),
    selected: bool,
    paint_preview: impl FnOnce(&mut image::RgbImage),
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled(),
            selected,
            tr_text(label),
        )
    });
    let stroke = if selected || response.has_focus() {
        ACCENT
    } else if response.hovered() {
        muted()
    } else {
        line()
    };
    let fill = if selected {
        selected_row()
    } else {
        panel_alt()
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        5.0,
        fill,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let preview = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 15.0),
        egui::vec2(rect.width() - 8.0, 21.0),
    );
    painter.rect_filled(preview, 3.0, BASE3);
    let id = egui::Id::new(("lcd-widget-style", key));
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(id));
    let texture = texture.unwrap_or_else(|| {
        let mut frame = image::RgbImage::from_pixel(49, 19, image::Rgb([17, 23, 29]));
        paint_preview(&mut frame);
        let image = egui::ColorImage::from_rgb([49, 19], frame.as_raw());
        let handle =
            ui.ctx()
                .load_texture("lcd-widget-style", image, egui::TextureOptions::NEAREST);
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, handle.clone()));
        handle
    });
    painter.image(
        texture.id(),
        egui::Rect::from_center_size(
            preview.center(),
            egui::vec2(preview.width().min(49.0), 19.0),
        ),
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.text(
        egui::pos2(rect.center().x, rect.bottom() - 12.0),
        egui::Align2::CENTER_CENTER,
        tr_text(label),
        egui::FontId::proportional(11.5),
        text(),
    );
    response.on_hover_text(tr_text(tip)).clicked()
}

pub(super) fn lcd_widget_size_fields(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    let [x, y, old_width, old_height] = lcd_widget_rect(widget);
    let mut size = [old_width, old_height];
    for (axis, (label, limit)) in [("Ancho", DISPLAY_WIDTH), ("Alto", DISPLAY_HEIGHT)]
        .into_iter()
        .enumerate()
    {
        ui.horizontal(|ui| {
            let label = ui.label(rich_text(label).size(11.0).color(muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_sized(
                    [ui.available_width(), 24.0],
                    egui::DragValue::new(&mut size[axis])
                        .range(u32::from(widget_minimum_size(widget.kind)[axis])..=u32::from(limit))
                        .suffix(" px")
                        .update_while_editing(false),
                )
                .labelled_by(label.id);
            });
        });
    }
    if size == [old_width, old_height] {
        return false;
    }
    let [width, height] = size;
    let (x, y) = centered_box(x + old_width / 2, y + old_height / 2, width, height);
    set_lcd_widget_rect(widget, [x, y, width, height]);
    true
}

pub(super) fn lcd_graph_layout(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    ui.label(rich_text("Formato de la gráfica").size(11.5).color(muted()));
    let current = u8::from(lcd_graph_is_compact(widget));
    let Some(next) = lcd_widget_segments(ui, current, &[(0, "Página completa"), (1, "Compacta")])
    else {
        return false;
    };
    if next == current {
        return false;
    }
    if next == 1 {
        widget.opts |= WIDGET_OPT_COMPACT;
        let [[left, right], [top, bottom]] = lcd_widget_position_limits(widget);
        widget.x = widget.x.clamp(left, right);
        widget.y = widget.y.clamp(top, bottom);
    } else {
        widget.opts &= !WIDGET_OPT_COMPACT;
    }
    true
}

pub(super) fn lcd_graph_settings(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    let mut changed = false;
    ui.label(rich_text("Estilo en la LCD").size(12.0).strong());
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
        for style in 0..3 {
            if lcd_graph_style_choice(ui, width, style, widget.style == style) {
                changed |= widget.style != style;
                widget.style = style;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(rich_text("Más estilos").size(11.5).color(muted()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let current = LCD_GRAPH_STYLES
                .get(usize::from(widget.style))
                .filter(|_| widget.style >= 3)
                .map_or("Elegir…", |&(label, _)| label);
            egui::ComboBox::from_id_salt("lcd-graph-style")
                .width(100.0)
                .selected_text(rich_text(current))
                .show_ui(ui, |ui| {
                    for (index, &(label, tip)) in LCD_GRAPH_STYLES.iter().enumerate().skip(3) {
                        let style = index as u8;
                        if ui
                            .selectable_label(widget.style == style, rich_text(label))
                            .on_hover_text(tr_text(tip))
                            .clicked()
                        {
                            changed |= widget.style != style;
                            widget.style = style;
                        }
                    }
                });
        });
    });
    ui.add_space(4.0);
    ui.label(rich_text("Historial").size(11.5).color(muted()));
    let range = (widget.opts & WIDGET_OPT_RANGE_MASK) >> WIDGET_OPT_RANGE_SHIFT;
    if let Some(next) = lcd_widget_segments(ui, range, &[(0, "1 min"), (1, "5 min"), (2, "15 min")])
    {
        widget.opts = (widget.opts & !WIDGET_OPT_RANGE_MASK) | (next << WIDGET_OPT_RANGE_SHIFT);
        changed |= next != range;
    }
    ui.separator();
    changed |= lcd_widget_switch(
        ui,
        &mut widget.option,
        "Mostrar valor actual",
        "Mostrar el último valor arriba",
    );
    let mut threshold = widget.opts & WIDGET_OPT_THRESHOLD != 0;
    if lcd_widget_switch(
        ui,
        &mut threshold,
        "Guía de umbral",
        "Guía horizontal; el tramo que la supera se tiñe ámbar",
    ) {
        widget.opts ^= WIDGET_OPT_THRESHOLD;
        changed = true;
    }
    if threshold {
        ui.horizontal(|ui| {
            ui.label(rich_text("Umbral").size(11.5).color(muted()));
            let mut value = widget.param.min(100);
            let unit = if matches!(widget.kind, 21 | 26) {
                " °C"
            } else {
                " %"
            };
            if ui
                .add(
                    egui::Slider::new(&mut value, 0..=100)
                        .suffix(unit)
                        .trailing_fill(true),
                )
                .on_hover_text(tr_text("El valor 0 oculta la guía"))
                .changed()
            {
                widget.param = value;
                changed = true;
            }
        });
    }
    changed
}

pub(super) fn lcd_graph_advanced(ui: &mut egui::Ui, widget: &mut LcdWidget) -> bool {
    let mut changed = false;
    lcd_advanced_group(ui, |ui| {
        for (flag, label, tip) in [
            (
                WIDGET_OPT_STATS,
                "Mostrar máximo y mínimo",
                "Mostrar el mínimo y el máximo de la serie principal bajo la gráfica",
            ),
            (
                WIDGET_OPT_AUTO,
                "Escala automática",
                "Ajustar la escala al rango real de los datos",
            ),
            (
                WIDGET_OPT_SMOOTH,
                "Suavizar la curva",
                "Media móvil de 5 s para quitar el temblor",
            ),
        ] {
            let mut enabled = widget.opts & flag != 0;
            if lcd_widget_switch(ui, &mut enabled, label, tip) {
                widget.opts ^= flag;
                changed = true;
            }
        }
    });
    if matches!(widget.kind, 19 | 20 | 22) {
        ui.label(
            rich_text("La segunda serie va fina y punteada; el estilo se aplica a la principal.")
                .size(11.0)
                .color(muted()),
        );
    }
    changed
}

pub(super) fn lcd_pixel_position_field(
    ui: &mut egui::Ui,
    width: f32,
    axis: &str,
    position: &mut u8,
    screen: u16,
    size: u8,
) -> bool {
    let half = size / 2;
    let end = screen as u8 - size;
    let mut center = *position + half;
    if ui
        .add_sized(
            [width, 28.0],
            egui::DragValue::new(&mut center)
                .range(half..=half + end)
                .prefix(format!("{axis}  "))
                .suffix(" px")
                .update_while_editing(false),
        )
        .changed()
    {
        *position = center - half;
        return true;
    }
    false
}

pub(super) fn lcd_graph_position_field(
    ui: &mut egui::Ui,
    width: f32,
    axis: &str,
    position: &mut u8,
    screen: u16,
    size: u8,
) -> bool {
    let travel = u32::from(screen) - u32::from(size);
    let middle = u32::from(size) / 2;
    let mut center = (travel * u32::from(*position) + 50) / 100 + middle;
    if ui
        .add_sized(
            [width, 28.0],
            egui::DragValue::new(&mut center)
                .range(middle..=middle + travel)
                .prefix(format!("{axis}  "))
                .suffix(" px")
                .update_while_editing(false),
        )
        .changed()
    {
        *position = lcd_graph_position_percent(center - middle, travel);
        return true;
    }
    false
}

pub(super) fn lcd_position_field(
    ui: &mut egui::Ui,
    width: f32,
    axis: &str,
    position: &mut u8,
    extent: u16,
) -> bool {
    ui.add_sized(
        [width, 28.0],
        egui::DragValue::new(position)
            .range(0..=100)
            .prefix(format!("{axis}  "))
            .suffix(" px")
            .custom_formatter(move |percent, _| (percent as u16 * extent / 100).to_string())
            .custom_parser(move |value| {
                let pixels = value.parse::<u16>().ok()?.min(extent);
                Some(f64::from((pixels * 100).div_ceil(extent)))
            })
            .update_while_editing(false),
    )
    .changed()
}

pub(super) fn card<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(panel())
        .corner_radius(12_u8)
        .inner_margin(14.0)
        .show(ui, add_contents)
        .inner
}

pub(super) fn rail_button(
    ui: &mut egui::Ui,
    section: crate::profiles::Section,
    selected: bool,
) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), egui::Sense::click());
    let highlight = accent_text();
    let painter = ui.painter();
    if selected {
        painter.rect_filled(
            rect,
            6.0,
            theme_color(
                Color32::from_rgb(57, 48, 22),
                Color32::from_rgb(255, 239, 180),
            ),
        );
        let bar = egui::Rect::from_min_max(
            rect.left_top() + egui::vec2(0.0, 2.0),
            rect.left_bottom() + egui::vec2(2.0, -2.0),
        );
        painter.rect_filled(bar, 1.0, highlight);
    } else if response.hovered() {
        painter.rect_filled(rect, 6.0, panel_alt());
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(1.0, highlight),
            egui::StrokeKind::Inside,
        );
    }
    let icon_color = if selected { highlight } else { muted() };
    paint_nav_icon(
        painter,
        section,
        rect.left_center() + egui::vec2(19.0, 0.0),
        icon_color,
    );
    let label = tr_text(section.label());
    painter.text(
        rect.left_center() + egui::vec2(37.0, 0.0),
        egui::Align2::LEFT_CENTER,
        &label,
        egui::FontId::proportional(13.0),
        if selected { text() } else { muted() },
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, &label)
    });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub(super) fn paint_nav_icon(
    painter: &egui::Painter,
    section: crate::profiles::Section,
    center: egui::Pos2,
    color: Color32,
) {
    let stroke = egui::Stroke::new(1.4, color);
    match section {
        crate::profiles::Section::Estado => {
            painter.line(
                vec![
                    center + egui::vec2(-8.0, 1.0),
                    center + egui::vec2(-4.0, 1.0),
                    center + egui::vec2(-1.0, -5.0),
                    center + egui::vec2(3.0, 6.0),
                    center + egui::vec2(6.0, -2.0),
                    center + egui::vec2(8.0, -2.0),
                ],
                stroke,
            );
        }
        crate::profiles::Section::Pantalla => {
            painter.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(17.0, 11.0)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    center + egui::vec2(-4.0, 8.0),
                    center + egui::vec2(4.0, 8.0),
                ],
                stroke,
            );
        }
        crate::profiles::Section::Teclas => {
            painter.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(14.0, 14.0)),
                3.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "S",
                egui::FontId::new(9.0, bar_label_family()),
                color,
            );
        }
        crate::profiles::Section::Teclado => {
            painter.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(18.0, 12.0)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            for x in [-5.0, -2.5, 0.0, 2.5, 5.0] {
                painter.circle_filled(center + egui::vec2(x, -1.7), 0.65, color);
            }
            painter.line_segment(
                [
                    center + egui::vec2(-4.0, 2.0),
                    center + egui::vec2(4.0, 2.0),
                ],
                stroke,
            );
        }
        crate::profiles::Section::Sistema => {
            for (y, x) in [(-5.0, -3.0), (0.0, 4.0), (5.0, -1.0)] {
                painter.line_segment(
                    [center + egui::vec2(-8.0, y), center + egui::vec2(8.0, y)],
                    stroke,
                );
                painter.circle_filled(center + egui::vec2(x, y), 2.2, color);
            }
        }
    }
}

pub(super) fn profile_matches_search(name: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || name.to_lowercase().contains(&query)
}

pub(super) fn estado_heading(label: &str) -> RichText {
    rich_text(label)
        .size(22.0)
        .color(text())
        .family(bar_label_family())
}

pub(super) fn estado_row_title(label: &str) -> RichText {
    rich_text(label)
        .size(14.0)
        .color(text())
        .family(bar_label_family())
}

pub(super) fn estado_settings_link(ui: &mut egui::Ui, label: &str) -> bool {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = Vec2::ZERO;
        ui.add(
            egui::Button::new(estado_row_title(&format!("{}  ›", tr_text(label))))
                .frame(false)
                .min_size(egui::vec2(0.0, 26.0)),
        )
        .clicked()
    })
    .inner
}

pub(super) fn estado_control_button(label: RichText) -> egui::Button<'static> {
    egui::Button::new(label)
        .fill(panel_alt())
        .stroke(egui::Stroke::new(1.0, line()))
}

pub(super) fn estado_divider(ui: &mut egui::Ui) {
    let (rule, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), egui::Sense::hover());
    ui.painter().hline(
        rule.x_range(),
        rule.center().y,
        egui::Stroke::new(1.0, line()),
    );
}

pub(super) fn estado_summary_status(ui: &mut egui::Ui, value: &str, color: Color32) {
    ui.label(plain_text(value).size(14.0).color(color));
    let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(5.0), egui::Sense::hover());
    ui.painter().circle_filled(dot.center(), 2.5, color);
}

pub(super) const S_CONTROL_COLORS: [&str; 8] = [
    "Ámbar", "Blanco", "Azul", "Coral", "Verde", "Violeta", "Cian", "Oscuro",
];
pub(super) const S_KEY_DEFAULT_BRIGHTNESS: f32 = 1.0;

pub(super) fn s_controls_panel() -> egui::Frame {
    egui::Frame::new()
        .fill(panel())
        .stroke(egui::Stroke::new(1.0, line()))
        .corner_radius(10_u8)
        .inner_margin(egui::Margin::same(18))
}

pub(super) fn s_control_preview(ui: &mut egui::Ui, index: usize, rgb: [u8; 3], automatic: bool) {
    let name = led_color_name(rgb, automatic, index < KEY_COUNT);
    let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    egui::Frame::new()
        .fill(Color32::from_rgb(16, 21, 26))
        .stroke(egui::Stroke::new(1.0, BASE4))
        .corner_radius(8_u8)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (face, _) = ui.allocate_exact_size(Vec2::splat(58.0), egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(face, 7.0, BASE1);
                painter.rect_stroke(
                    face,
                    7.0,
                    egui::Stroke::new(1.0, BASE4),
                    egui::StrokeKind::Inside,
                );
                if index < KEY_COUNT {
                    for points in bar_key_outline(face.center(), 20.0, 22.0, 0.0) {
                        painter.add(egui::Shape::line(
                            points.to_vec(),
                            egui::Stroke::new(1.6, color),
                        ));
                    }
                    painter.text(
                        face.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("S{}", index + 1),
                        egui::FontId::new(16.0, bar_label_family()),
                        s_key_preview_text(rgb),
                    );
                } else {
                    let sign = if index == KEY_COUNT { -1.0 } else { 1.0 };
                    let mid = face.center();
                    painter.add(egui::Shape::line(
                        vec![
                            mid + egui::vec2(-sign * 4.0, -8.0),
                            mid + egui::vec2(sign * 4.0, 0.0),
                            mid + egui::vec2(-sign * 4.0, 8.0),
                        ],
                        egui::Stroke::new(2.0, color),
                    ));
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(
                        rich_text(name)
                            .size(15.0)
                            .color(BASE5)
                            .family(bar_label_family()),
                    );
                    ui.label(
                        plain_text(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
                            .size(13.0)
                            .color(Color32::from_rgb(186, 200, 213)),
                    );
                });
            });
        });
}

#[derive(Clone, Copy)]
pub(super) struct LedPickerPosition {
    pub(super) color: [u8; 3],
    pub(super) hue: f32,
    pub(super) saturation: f32,
    pub(super) value: f32,
    pub(super) dragging: bool,
}

impl LedPickerPosition {
    pub(super) fn from_rgb(color: [u8; 3]) -> Self {
        let (hue, saturation, value) = rgb_to_hsv(color[0], color[1], color[2]);
        Self {
            color,
            hue,
            saturation,
            value,
            dragging: false,
        }
    }

    pub(super) fn rgb(self) -> [u8; 3] {
        hsv_to_rgb(self.hue, self.saturation, self.value)
    }
}

pub(super) struct LedColorSelection {
    pub(super) changed: bool,
    pub(super) preview: [u8; 3],
}

pub(super) fn led_color_name(rgb: [u8; 3], automatic: bool, s_key: bool) -> &'static str {
    if automatic {
        return "Automático";
    }
    COLOR_PRESETS
        .iter()
        .position(|&preset| preset == rgb || (s_key && s_key_default_color(preset) == rgb))
        .map_or("Color personalizado", |slot| S_CONTROL_COLORS[slot])
}

pub(super) fn led_color_selector(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    color: &mut [u8; 3],
    mut automatic: Option<&mut bool>,
) -> LedColorSelection {
    let id = ui.make_persistent_id(id);
    let mut position = ui
        .data(|data| data.get_temp::<LedPickerPosition>(id))
        .filter(|position| position.color == *color)
        .unwrap_or_else(|| LedPickerPosition::from_rgb(*color));
    if position.dragging
        && !ui.input(|input| input.pointer.primary_down() || input.pointer.any_released())
    {
        position = LedPickerPosition::from_rgb(*color);
    }
    let is_auto = automatic.as_deref().copied().unwrap_or(false);
    let s_key = automatic.is_some();
    let mut picked = false;
    let mut invalid_hex = false;
    let start_color = position.rgb();
    let number_font = egui::FontId::monospace(13.0);
    egui::Frame::new()
        .fill(Color32::from_rgb(16, 21, 27))
        .stroke(egui::Stroke::new(1.0, Color32::from_rgb(59, 71, 82)))
        .corner_radius(8_u8)
        .inner_margin(egui::Margin::same(9))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 7.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let label = led_color_name(start_color, is_auto && !position.dragging, s_key);
                let sample = Color32::from_rgb(start_color[0], start_color[1], start_color[2]);
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, sample);
                ui.painter().circle_stroke(
                    dot.center(),
                    4.0,
                    egui::Stroke::new(1.0, Color32::from_rgb(117, 133, 149)),
                );
                let hex_width = 138.0;
                let name_width = (ui.available_width() - hex_width - 5.0).max(18.0);
                let (name_rect, name_response) =
                    ui.allocate_exact_size(egui::vec2(name_width, 31.0), egui::Sense::hover());
                let name = tr_text(label);
                let mut job = egui::text::LayoutJob::simple_singleline(
                    name.clone(),
                    egui::FontId::new(13.0, bar_label_family()),
                    BASE5,
                );
                job.wrap.max_width = name_width;
                job.wrap.max_rows = 1;
                let galley = ui.painter().layout_job(job);
                ui.painter().galley(
                    name_rect.left_center() - egui::vec2(0.0, galley.size().y / 2.0),
                    galley,
                    BASE5,
                );
                name_response.on_hover_text(name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let field_id = id.with("hex");
                    let value_id = field_id.with("value");
                    let error_id = field_id.with("error");
                    let default = format!(
                        "#{:02X}{:02X}{:02X}",
                        start_color[0], start_color[1], start_color[2]
                    );
                    let mut text = ui
                        .data(|data| data.get_temp::<String>(value_id))
                        .unwrap_or_else(|| default.clone());
                    let mut error = ui
                        .data(|data| data.get_temp::<bool>(error_id))
                        .unwrap_or(false);
                    let (control, _) =
                        ui.allocate_exact_size(egui::vec2(hex_width, 31.0), egui::Sense::hover());
                    let apply_rect = egui::Rect::from_min_max(
                        egui::pos2(control.right() - 30.0, control.top()),
                        control.right_bottom(),
                    );
                    let apply = ui
                        .interact(apply_rect, field_id.with("apply"), egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(tr_text("Aplicar código HEX"));
                    if !error
                        && !apply.clicked()
                        && !ui.memory(|memory| memory.has_focus(field_id))
                        && !ui
                            .ctx()
                            .read_response(field_id)
                            .is_some_and(|response| response.lost_focus())
                    {
                        text = default;
                    }
                    let painter = ui.painter().clone();
                    painter.rect_filled(control, 5.0, BASE2);
                    let field_rect = egui::Rect::from_min_max(
                        control.left_top() + egui::vec2(32.0, 3.0),
                        apply_rect.left_bottom() - egui::vec2(3.0, 1.0),
                    );
                    let field = ui.put(
                        field_rect,
                        egui::TextEdit::singleline(&mut text)
                            .id(field_id)
                            .font(number_font.clone())
                            .horizontal_align(egui::Align::Center)
                            .vertical_align(egui::Align::Center)
                            .text_color(BASE5)
                            .frame(egui::Frame::NONE)
                            .char_limit(7),
                    );
                    field.widget_info(|| {
                        egui::WidgetInfo::text_edit(
                            ui.is_enabled(),
                            &text,
                            &text,
                            tr_text("Código HEX"),
                        )
                    });
                    if field.changed() {
                        error = false;
                    }
                    if apply.clicked()
                        || ((field.has_focus() || field.lost_focus())
                            && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                    {
                        match parse_hex_color(&text) {
                            Ok(rgb) => {
                                position = LedPickerPosition::from_rgb(rgb);
                                picked = true;
                                error = false;
                            }
                            Err(_) => {
                                field.request_focus();
                                error = true;
                            }
                        }
                    }
                    let outline = if error {
                        BAD
                    } else if field.has_focus() || apply.has_focus() {
                        ACCENT
                    } else {
                        BASE4
                    };
                    painter.rect_stroke(
                        control,
                        5.0,
                        egui::Stroke::new(1.0, outline),
                        egui::StrokeKind::Inside,
                    );
                    if apply.hovered() || apply.has_focus() {
                        painter.rect_filled(apply_rect.shrink(2.0), 4.0, BASE4);
                    }
                    painter.vline(
                        apply_rect.left(),
                        (control.top() + 6.0)..=(control.bottom() - 6.0),
                        egui::Stroke::new(1.0, BASE4),
                    );
                    painter.text(
                        control.left_center() + egui::vec2(8.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "HEX",
                        egui::FontId::proportional(11.0),
                        Color32::from_rgb(184, 199, 212),
                    );
                    paint_led_check(&painter, apply_rect.center(), 1.0);
                    apply.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            tr_text("Aplicar código HEX"),
                        )
                    });
                    invalid_hex = error;
                    ui.data_mut(|data| {
                        data.insert_temp(value_id, text);
                        data.insert_temp(error_id, error);
                    });
                });
            });

            let width = ui.available_width();
            let (field, field_response) =
                ui.allocate_exact_size(egui::vec2(width, 83.0), egui::Sense::click_and_drag());
            let field_response = field_response.on_hover_cursor(egui::CursorIcon::Crosshair);
            field_response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    tr_text("Ajustar saturación y luminosidad"),
                )
            });
            let field_interaction = field_response.clicked()
                || field_response.dragged()
                || field_response.drag_started()
                || field_response.drag_stopped();
            if field_interaction && let Some(pointer) = field_response.interact_pointer_pos() {
                position.saturation = ((pointer.x - field.left()) / field.width()).clamp(0.0, 1.0);
                position.value = 1.0 - ((pointer.y - field.top()) / field.height()).clamp(0.0, 1.0);
            }
            let field_keys = if field_response.has_focus() {
                ui.input(|input| {
                    let x = i32::from(input.key_pressed(egui::Key::ArrowRight))
                        - i32::from(input.key_pressed(egui::Key::ArrowLeft));
                    let y = i32::from(input.key_pressed(egui::Key::ArrowUp))
                        - i32::from(input.key_pressed(egui::Key::ArrowDown));
                    let amount = if input.modifiers.shift { 0.08 } else { 0.025 };
                    (x as f32 * amount, y as f32 * amount)
                })
            } else {
                (0.0, 0.0)
            };
            position.saturation = (position.saturation + field_keys.0).clamp(0.0, 1.0);
            position.value = (position.value + field_keys.1).clamp(0.0, 1.0);
            picked |= field_response.clicked()
                || field_response.drag_stopped()
                || field_keys != (0.0, 0.0);

            let (hue_rect, hue_response) =
                ui.allocate_exact_size(egui::vec2(width, 16.0), egui::Sense::click_and_drag());
            let hue_response = hue_response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            hue_response.widget_info(|| {
                egui::WidgetInfo::slider(
                    ui.is_enabled(),
                    (position.hue * 360.0) as f64,
                    tr_text("Matiz"),
                )
            });
            if led_track_change(ui, &hue_response, hue_rect, &mut position.hue, true) {
                if position.saturation < 0.001 || position.value < 0.08 {
                    position.saturation = 0.72;
                    if !s_key {
                        position.value = 0.88;
                    }
                }
                picked |= !hue_response.dragged() || hue_response.drag_stopped();
            }

            let brightness_value_rect = ui
                .horizontal(|ui| {
                    ui.label(
                        rich_text("Brillo del color")
                            .size(12.0)
                            .color(Color32::from_rgb(201, 213, 223)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.allocate_exact_size(egui::vec2(53.0, 22.0), egui::Sense::hover())
                            .0
                    })
                    .inner
                })
                .inner;
            let (brightness_rect, brightness_response) =
                ui.allocate_exact_size(egui::vec2(width, 15.0), egui::Sense::click_and_drag());
            let brightness_response =
                brightness_response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            brightness_response.widget_info(|| {
                egui::WidgetInfo::slider(
                    ui.is_enabled(),
                    (position.value * 100.0) as f64,
                    tr_text("Brillo del color"),
                )
            });
            if led_track_change(
                ui,
                &brightness_response,
                brightness_rect,
                &mut position.value,
                false,
            ) {
                picked |= !brightness_response.dragged() || brightness_response.drag_stopped();
            }
            position.dragging = (field_response.dragged()
                || hue_response.dragged()
                || brightness_response.dragged())
                && !picked;

            let painter = ui.painter();
            painter.rect(
                brightness_value_rect,
                4.0,
                BASE2,
                egui::Stroke::new(1.0, BASE4),
                egui::StrokeKind::Inside,
            );
            painter.text(
                brightness_value_rect.right_center() - egui::vec2(7.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                format!("{:.0} %", position.value * 100.0),
                number_font,
                BASE5,
            );
            painter.rect_filled(field, 6.0, BASE3);
            paint_sv_field(painter, field, position.hue);
            painter.rect_stroke(
                field,
                6.0,
                egui::Stroke::new(1.0, BASE4),
                egui::StrokeKind::Inside,
            );
            let marker = egui::pos2(
                field.left() + position.saturation * field.width(),
                field.bottom() - position.value * field.height(),
            );
            let marker = field.shrink(7.0).clamp(marker);
            painter.circle_stroke(marker, 7.0, egui::Stroke::new(1.4, Color32::BLACK));
            painter.circle_stroke(marker, 6.0, egui::Stroke::new(1.5, Color32::WHITE));
            paint_hue_bar(painter, hue_rect);
            paint_led_track(
                painter,
                brightness_rect,
                Color32::from_rgb(10, 13, 17),
                hsv_color(position.hue, position.saturation, 1.0),
            );
            for (rect, value, response) in [
                (hue_rect, position.hue, &hue_response),
                (brightness_rect, position.value, &brightness_response),
            ] {
                let track_center = egui::pos2(
                    egui::lerp(rect.left() + 5.0..=rect.right() - 5.0, value),
                    rect.center().y,
                );
                let thumb = egui::Rect::from_center_size(track_center, egui::vec2(7.0, 16.0));
                painter.rect_filled(thumb, 2.0, BASE3);
                painter.rect_stroke(
                    thumb,
                    2.0,
                    egui::Stroke::new(1.5, Color32::WHITE),
                    egui::StrokeKind::Inside,
                );
                if response.has_focus() {
                    painter.rect_stroke(
                        rect,
                        3.0,
                        egui::Stroke::new(1.0, ACCENT),
                        egui::StrokeKind::Outside,
                    );
                }
            }
            if field_response.has_focus() {
                painter.rect_stroke(
                    field,
                    5.0,
                    egui::Stroke::new(1.0, ACCENT),
                    egui::StrokeKind::Outside,
                );
            }

            ui.horizontal(|ui| {
                let gap = 4.0;
                ui.spacing_mut().item_spacing.x = gap;
                let width =
                    (width - gap * (COLOR_PRESETS.len() - 1) as f32) / COLOR_PRESETS.len() as f32;
                for (preset, name) in COLOR_PRESETS.into_iter().zip(S_CONTROL_COLORS) {
                    let preset_at_default = if s_key {
                        s_key_default_color(preset)
                    } else {
                        preset
                    };
                    let current = position.rgb();
                    let selected = (preset == current || preset_at_default == current)
                        && (!is_auto || position.dragging);
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(width, 27.0), egui::Sense::click());
                    let painter = ui.painter();
                    let stroke = if selected || response.has_focus() || response.hovered() {
                        ACCENT
                    } else {
                        BASE4
                    };
                    painter.rect_filled(rect, 4.0, BASE2);
                    painter.rect_stroke(
                        rect,
                        4.0,
                        egui::Stroke::new(1.0, stroke),
                        egui::StrokeKind::Inside,
                    );
                    let fill = Color32::from_rgb(preset[0], preset[1], preset[2]);
                    painter.rect_filled(rect.shrink2(egui::vec2(4.0, 6.0)), 2.0, fill);
                    if selected {
                        painter.circle_filled(rect.center(), 6.0, BASE3);
                        paint_led_check(painter, rect.center(), 0.78);
                    }
                    let name = tr_text(name);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            ui.is_enabled(),
                            selected,
                            &name,
                        )
                    });
                    if response
                        .on_hover_text(name)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        position = LedPickerPosition::from_rgb(preset_at_default);
                        picked = true;
                    }
                }
            });
        });
    if invalid_hex {
        ui.label(
            rich_text("Ingresá un color HEX como #5AD2DC.")
                .size(12.0)
                .color(error_text()),
        );
    }
    let mut changed = false;
    if picked {
        position.dragging = false;
        let rgb = position.rgb();
        changed = *color != rgb || is_auto;
        *color = rgb;
        position.color = rgb;
        if let Some(auto) = automatic.as_mut() {
            **auto = false;
        }
        ui.data_mut(|data| data.remove::<bool>(id.with("hex").with("error")));
        ui.ctx().request_repaint();
    }
    if let Some(auto) = automatic {
        let active = *auto;
        let label = tr_text("Color automático");
        let button = estado_control_button(plain_text(label).size(13.0).color(if active {
            accent_text()
        } else {
            text()
        }))
        .selected(active)
        .fill(if active { selected_row() } else { panel_alt() });
        if ui.add(button).clicked() && !active {
            *auto = true;
            changed = true;
        }
    }
    let preview = if position.dragging {
        position.rgb()
    } else {
        *color
    };
    ui.data_mut(|data| data.insert_temp(id, position));
    LedColorSelection { changed, preview }
}

pub(super) fn led_track_change(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: egui::Rect,
    value: &mut f32,
    wraps: bool,
) -> bool {
    if response.clicked()
        || response.dragged()
        || response.drag_started()
        || response.drag_stopped()
    {
        if let Some(pointer) = response.interact_pointer_pos() {
            *value = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            if wraps {
                *value = value.min(359.0 / 360.0);
            }
        }
        return true;
    }
    if !response.has_focus() {
        return false;
    }
    let step = ui.input(|input| {
        let increase =
            input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowUp);
        let decrease =
            input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowDown);
        (i32::from(increase) - i32::from(decrease)) as f32
            * if input.modifiers.shift { 0.1 } else { 0.01 }
    });
    if step == 0.0 {
        return false;
    }
    *value = if wraps {
        (*value + step).rem_euclid(1.0)
    } else {
        (*value + step).clamp(0.0, 1.0)
    };
    true
}

pub(super) fn paint_led_check(painter: &egui::Painter, center: egui::Pos2, scale: f32) {
    let points = [
        egui::vec2(-4.0, 0.0),
        egui::vec2(-1.3, 2.7),
        egui::vec2(4.4, -3.3),
    ];
    painter.line(
        points
            .into_iter()
            .map(|point| center + point * scale)
            .collect(),
        egui::Stroke::new(1.4, BASE5),
    );
}

pub(super) fn paint_led_track(
    painter: &egui::Painter,
    rect: egui::Rect,
    start: Color32,
    end: Color32,
) {
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [
        (rect.left_top(), start),
        (rect.right_top(), end),
        (rect.right_bottom(), end),
        (rect.left_bottom(), start),
    ] {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    painter.rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(1.0, Color32::from_rgb(99, 119, 136)),
        egui::StrokeKind::Inside,
    );
}

pub(super) fn theme_card(ui: &mut egui::Ui, label: &str, dark: bool, selected: bool) -> bool {
    let size = egui::vec2(150.0, 92.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if dark {
        BASE0
    } else {
        Color32::from_rgb(245, 246, 248)
    };
    let panel_fill = if dark { BASE1 } else { Color32::WHITE };
    let stroke = if selected { ACCENT } else { line() };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    let preview =
        egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 9.0), egui::vec2(130.0, 48.0));
    ui.painter().rect_filled(preview, 4.0, panel_fill);
    ui.painter().rect_filled(
        egui::Rect::from_min_size(preview.min, egui::vec2(24.0, preview.height())),
        0.0,
        if dark {
            BASE2
        } else {
            Color32::from_rgb(237, 240, 243)
        },
    );
    ui.painter().rect_filled(
        egui::Rect::from_min_size(preview.min + egui::vec2(32.0, 8.0), egui::vec2(58.0, 32.0)),
        2.0,
        if dark {
            BASE3
        } else {
            Color32::from_rgb(231, 235, 239)
        },
    );
    ui.painter().rect_filled(
        egui::Rect::from_min_size(preview.min + egui::vec2(98.0, 8.0), egui::vec2(23.0, 10.0)),
        2.0,
        ACCENT,
    );
    let label = tr_text(label);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, &label)
    });
    let foreground = if dark {
        BASE5
    } else {
        Color32::from_rgb(26, 32, 38)
    };
    let indicator = if dark {
        ACCENT
    } else {
        Color32::from_rgb(122, 85, 0)
    };
    if response.has_focus() {
        let focus = accent_text();
        ui.painter().rect_stroke(
            rect.expand(2.0),
            9.0,
            egui::Stroke::new(1.0, focus),
            egui::StrokeKind::Outside,
        );
    }
    let current = tr_text("Actual");
    ui.painter().text(
        rect.left_bottom() + egui::vec2(10.0, -12.0),
        egui::Align2::LEFT_CENTER,
        &label,
        egui::FontId::proportional(12.0),
        foreground,
    );
    if selected {
        ui.painter().text(
            rect.right_bottom() + egui::vec2(-10.0, -12.0),
            egui::Align2::RIGHT_CENTER,
            &current,
            egui::FontId::new(10.5, heading_family()),
            indicator,
        );
    }
    response.clicked()
}

pub(super) const COLOR_PRESETS: [[u8; 3]; 8] = [
    [246, 190, 0],
    [255, 255, 255],
    [28, 151, 255],
    [234, 106, 90],
    [92, 202, 139],
    [180, 130, 255],
    [90, 210, 220],
    [20, 24, 29],
];

pub(super) fn text_color_on(color: Color32) -> Color32 {
    if 0.299 * color.r() as f32 + 0.587 * color.g() as f32 + 0.114 * color.b() as f32 > 140.0 {
        Color32::from_rgb(11, 14, 18)
    } else {
        Color32::WHITE
    }
}

pub(super) fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (rf, gf, bf) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let hue = if delta <= f32::EPSILON {
        0.0
    } else if max == rf {
        ((gf - bf) / delta).rem_euclid(6.0) / 6.0
    } else if max == gf {
        (((bf - rf) / delta) + 2.0) / 6.0
    } else {
        (((rf - gf) / delta) + 4.0) / 6.0
    };
    let saturation = if max <= f32::EPSILON {
        0.0
    } else {
        delta / max
    };
    (hue, saturation, max)
}

pub(super) fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> [u8; 3] {
    let hue = hue.rem_euclid(1.0);
    let saturation = saturation.clamp(0.0, 1.0);
    let value = value.clamp(0.0, 1.0);
    let chroma = value * saturation;
    let sector = hue * 6.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = value - chroma;
    let to_byte = |channel: f32| ((channel + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [to_byte(r), to_byte(g), to_byte(b)]
}

pub(super) fn hsv_color(hue: f32, saturation: f32, value: f32) -> Color32 {
    let [r, g, b] = hsv_to_rgb(hue, saturation, value);
    Color32::from_rgb(r, g, b)
}
