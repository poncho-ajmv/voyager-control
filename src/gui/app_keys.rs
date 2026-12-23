//! Sección Teclas S: asignaciones, colores y vista previa de la barra.

use super::*;

impl VoyagerApp {
    pub(super) fn draw_key_assignments(&mut self, ui: &mut egui::Ui) {
        let mut save = false;
        let mut discard = false;
        let app_targets_ready = self.app_targets_ready();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(page_heading("Teclas S"));
                ui.label(
                    rich_text("Acciones y colores de la barra superior")
                        .size(13.0)
                        .color(muted()),
                );
                if !app_targets_ready {
                    ui.label(
                        rich_text("Falta el destino de una aplicación.")
                            .size(11.0)
                            .color(error_text()),
                    );
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.draw_profile_button(ui);
                save = ui
                    .add_enabled(
                        self.bindings_dirty && app_targets_ready,
                        egui::Button::new(rich_text("Guardar teclas").size(12.0).color(
                            if self.bindings_dirty && app_targets_ready {
                                text_color_on(ACCENT)
                            } else {
                                muted()
                            },
                        ))
                        .fill(if self.bindings_dirty && app_targets_ready {
                            ACCENT
                        } else {
                            panel_alt()
                        })
                        .stroke(egui::Stroke::new(1.0, line())),
                    )
                    .clicked();
                discard = ui
                    .add_enabled(
                        self.bindings_dirty,
                        egui::Button::new(rich_text("Descartar cambios"))
                            .fill(console())
                            .stroke(egui::Stroke::new(1.0, line())),
                    )
                    .clicked();
                let (label, color) = if self.bindings_dirty {
                    ("Cambios pendientes", accent_text())
                } else {
                    ("Guardado", muted())
                };
                ui.label(rich_text(label).size(12.0).color(color));
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.0, color);
            });
        });
        ui.add_space(12.0);
        let width = ui.available_width();
        let gap = 20.0;
        let detail_width = (width * 0.30).clamp(292.0, 406.0);
        let two_columns = width >= 755.0;
        let list_width = if two_columns {
            width - detail_width - gap
        } else {
            width
        };
        let mut draw_panels = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(list_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(list_width);
                    s_controls_panel().show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(estado_heading("Barra superior"));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            estado_control_button(
                                                rich_text("Probar secuencia")
                                                    .size(13.0)
                                                    .color(text()),
                                            )
                                            .min_size(egui::vec2(0.0, 38.0)),
                                        )
                                        .clicked()
                                    {
                                        self.bar_preview.probe_start = Some(Instant::now());
                                        ui.ctx().request_repaint();
                                    }
                                },
                            );
                        });
                        self.draw_bar_preview(ui, false);
                        ui.add_space(7.0);
                        self.draw_assignment_list(ui);
                    });
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(if two_columns { detail_width } else { width }, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(if two_columns { detail_width } else { width });
                    s_controls_panel().show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.draw_s_control_editor(ui);
                    });
                },
            );
        };
        if two_columns {
            ui.horizontal_top(draw_panels);
        } else {
            draw_panels(ui);
        }
        if save {
            self.save_bindings();
        } else if discard {
            self.discard_binding_changes();
        }
    }

    pub(super) fn draw_assignment_list(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(estado_heading("Asignaciones"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let count = self
                    .bindings
                    .iter()
                    .filter(|binding| binding.action != 0)
                    .count()
                    .to_string();
                ui.label(
                    plain_text(current_language().tr_args("{} de 10 asignadas", &[&count]))
                        .size(13.0)
                        .color(muted()),
                );
            });
        });
        let colors = self.s_key_colors();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            ui.columns(2, |columns| {
                for (column, ui) in columns.iter_mut().enumerate() {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(
                        rich_text(if column == 0 { "Izquierda" } else { "Derecha" })
                            .size(13.0)
                            .color(muted()),
                    );
                    for (index, rgb) in colors.iter().enumerate().skip(column * 5).take(5) {
                        let action = self.bindings[index].action;
                        let title = tr_text(action_name(action));
                        let key_name = format!("S{}", index + 1);
                        let selected = self.selected_bar_control == index;
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 44.0),
                            egui::Sense::click(),
                        );
                        let painter = ui.painter();
                        if selected || response.hovered() {
                            painter.rect_filled(
                                rect.shrink(1.0),
                                5.0,
                                if selected {
                                    selected_row()
                                } else {
                                    panel_alt()
                                },
                            );
                        }
                        painter.hline(
                            rect.x_range(),
                            rect.bottom() - 0.5,
                            egui::Stroke::new(1.0, line()),
                        );
                        if selected || response.has_focus() {
                            painter.rect_stroke(
                                rect.shrink(1.0),
                                5.0,
                                egui::Stroke::new(1.0, accent_text()),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let dot = rect.left_center() + egui::vec2(11.0, 0.0);
                        painter.circle_filled(dot, 4.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                        painter.circle_stroke(dot, 4.0, egui::Stroke::new(1.0, line()));
                        painter.text(
                            rect.left_center() + egui::vec2(23.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            &key_name,
                            egui::FontId::new(15.0, bar_label_family()),
                            text(),
                        );
                        let action_color = if action == 0 { muted() } else { text() };
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            title.clone(),
                            egui::FontId::proportional(14.0),
                            action_color,
                        );
                        job.wrap.max_width = (rect.width() - 80.0).max(1.0);
                        job.wrap.max_rows = 1;
                        let galley = painter.layout_job(job);
                        painter.galley(
                            rect.left_center() + egui::vec2(60.0, -galley.size().y / 2.0),
                            galley,
                            action_color,
                        );
                        if selected {
                            painter.text(
                                rect.right_center() - egui::vec2(9.0, 0.0),
                                egui::Align2::RIGHT_CENTER,
                                "›",
                                egui::FontId::proportional(19.0),
                                accent_text(),
                            );
                        }
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::Button,
                                ui.is_enabled(),
                                selected,
                                format!("{key_name}. {title}"),
                            )
                        });
                        if response
                            .on_hover_text(title)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.selected_bar_control = index;
                            ui.ctx().request_repaint();
                        }
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(rich_text("Flechas de la LCD").size(13.0).color(muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (side, label, glyph) in [(1, "Derecha", "›"), (0, "Izquierda", "‹")] {
                    let control = KEY_COUNT + side;
                    let selected = self.selected_bar_control == control;
                    let label = plain_text(format!("{glyph}  {}", tr_text(label)))
                        .size(13.0)
                        .color(if selected { accent_text() } else { text() });
                    if ui
                        .add(
                            egui::Button::new(label)
                                .selected(selected)
                                .fill(if selected { selected_row() } else { console() })
                                .stroke(egui::Stroke::new(
                                    1.0,
                                    if selected { accent_text() } else { line() },
                                ))
                                .min_size(egui::vec2(0.0, 40.0)),
                        )
                        .clicked()
                    {
                        self.selected_bar_control = control;
                        ui.ctx().request_repaint();
                    }
                }
            });
        });
    }

    pub(super) fn draw_s_control_editor(&mut self, ui: &mut egui::Ui) {
        let index = self.selected_bar_control;
        let live = self
            .preview_bar_color
            .filter(|(control, _)| *control == index)
            .map(|(_, color)| color);
        ui.push_id(("s-control-details", index), |ui| {
            if index < KEY_COUNT {
                ui.label(estado_heading(&format!("S{}", index + 1)));
                s_control_preview(
                    ui,
                    index,
                    live.unwrap_or_else(|| self.s_key_colors()[index]),
                    live.is_none() && !self.key_extras[index].color_custom,
                );
                self.draw_key_card(ui, index);
                ui.add_space(3.0);
                ui.separator();
                ui.label(
                    rich_text("El color se previsualiza al cambiar. Guardá para conservarlo.")
                        .size(13.0)
                        .color(muted()),
                );
            } else {
                let side = index - KEY_COUNT;
                let (title, detail) = if side == 0 {
                    ("Flecha izquierda", "Vuelve a la página anterior de la LCD.")
                } else {
                    ("Flecha derecha", "Avanza a la página siguiente de la LCD.")
                };
                ui.label(estado_heading(title));
                ui.label(rich_text(detail).size(13.0).color(muted()));
                s_control_preview(
                    ui,
                    index,
                    live.unwrap_or(self.preferences.lcd_nav_colors[side]),
                    false,
                );
                ui.label(estado_row_title("Color de la flecha"));
                let selection = led_color_selector(
                    ui,
                    "arrow-color",
                    &mut self.preferences.lcd_nav_colors[side],
                    None,
                );
                self.preview_bar_color = (selection.preview
                    != self.preferences.lcd_nav_colors[side])
                    .then_some((index, selection.preview));
                if selection.changed {
                    self.on_lcd_nav_color_changed(side);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(dot.center(), 3.0, success_text());
                    ui.label(
                        rich_text("El color se aplica al cambiar.")
                            .size(13.0)
                            .color(muted()),
                    );
                });
            }
        });
    }

    pub(super) fn draw_bar_preview(&mut self, ui: &mut egui::Ui, from_keyboard: bool) {
        let now = Instant::now();
        let mut key_colors = self.s_key_colors();
        let mut arrows = self.preferences.lcd_nav_colors;
        if !from_keyboard
            && let Some((index, color)) = self.preview_bar_color
            && self.selected_bar_control == index
        {
            if index < KEY_COUNT {
                key_colors[index] = color;
            } else {
                arrows[index - KEY_COUNT] = color;
            }
        }
        let action_labels: Vec<String> = self
            .bindings
            .iter()
            .map(|binding| tr_text(action_name(binding.action)))
            .collect();

        let width = ui.available_width();
        let compact = width < 560.0;
        let pad = if compact { 7.0 } else { 12.0 };
        let gap = if compact { 8.0 } else { 16.0 };
        let arrow_w = if compact { 12.0 } else { 20.0 };
        let span = (width - pad * 2.0 - 112.0 - arrow_w * 2.0 - gap * 4.0).max(160.0);
        let key_w = (span / 13.6).clamp(11.0, 46.0);
        let key_gap = (key_w * 0.45).max(if compact { 2.0 } else { 4.0 });
        let key_h = (key_w * 1.05).clamp(24.0, 48.0);
        // Ventana 2:1 (160×80), apenas más alta que las teclas para quedar embutida.
        let lcd_h = (key_h * 1.15).clamp(26.0, 56.0);
        let lcd_w = lcd_h * 2.0;
        let height = lcd_h.max(key_h) + pad * 2.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let painter = ui.painter().clone();

        if self.lcd_test_until.is_none() && (self.preview_dirty || self.bmp_preview.is_none()) {
            let frame = self.compose_active_frame();
            if let Err(error) = self.set_bmp_preview(ui.ctx(), &frame) {
                self.status = error;
            }
            self.preview_dirty = false;
        }

        let mut key_pulse = [0.0_f32; KEY_COUNT];
        if let Some(start) = self.bar_preview.probe_start {
            let elapsed = now.duration_since(start).as_secs_f32();
            if elapsed < 1.5 {
                key_pulse[((elapsed / 0.15) as usize).min(KEY_COUNT - 1)] = 1.0;
            }
            if elapsed >= 2.8 {
                self.bar_preview.probe_start = None;
            }
        }
        if let Some((index, start)) = self.bar_preview.key_pulse {
            let elapsed = now.duration_since(start).as_secs_f32();
            if elapsed < 0.8 {
                key_pulse[index] = key_pulse[index].max(1.0 - elapsed / 0.8);
            } else {
                self.bar_preview.key_pulse = None;
            }
        }
        let mut arrow_pulse = [0.0_f32; 2];
        if let Some(start) = self.bar_preview.probe_start {
            let elapsed = now.duration_since(start).as_secs_f32();
            if (1.7..2.2).contains(&elapsed) {
                arrow_pulse[0] = 1.0;
            } else if (2.2..2.7).contains(&elapsed) {
                arrow_pulse[1] = 1.0;
            }
        }
        if let Some((side, start)) = self.bar_preview.arrow_pulse {
            let elapsed = now.duration_since(start).as_secs_f32();
            if elapsed < 0.7 {
                arrow_pulse[side] = arrow_pulse[side].max(1.0 - elapsed / 0.7);
            } else {
                self.bar_preview.arrow_pulse = None;
            }
        }
        if self.bar_preview.probe_start.is_some()
            || self.bar_preview.key_pulse.is_some()
            || self.bar_preview.arrow_pulse.is_some()
        {
            ui.ctx().request_repaint();
        }

        let bar_radius = if from_keyboard { 4.0 } else { 10.0 };
        painter.rect_filled(rect, bar_radius, Color32::from_rgb(13, 14, 17));
        painter.rect_filled(
            egui::Rect::from_min_max(
                rect.left_top() + Vec2::splat(1.0),
                egui::pos2(rect.right() - 1.0, rect.top() + rect.height() * 0.42),
            ),
            bar_radius - 1.0,
            if from_keyboard {
                Color32::from_rgb(20, 22, 26)
            } else {
                Color32::from_rgb(32, 36, 41)
            },
        );
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(rect.left() + rect.width() * 0.30, rect.top()),
                egui::pos2(rect.left() + rect.width() * 0.40, rect.top()),
                egui::pos2(rect.left() + rect.width() * 0.22, rect.bottom()),
                egui::pos2(rect.left() + rect.width() * 0.14, rect.bottom()),
            ],
            Color32::from_rgba_unmultiplied(175, 215, 255, 10),
            egui::Stroke::NONE,
        ));
        painter.rect_stroke(
            rect,
            bar_radius,
            egui::Stroke::new(1.0, Color32::from_rgb(43, 47, 53)),
            egui::StrokeKind::Inside,
        );

        let paint_key = |index: usize, key_rect: egui::Rect| {
            let [red, green, blue] = key_colors[index];
            let pulse = key_pulse[index];
            let center = key_rect.center();
            let brackets = bar_key_outline(
                center,
                key_rect.width() / 2.0,
                key_rect.height() / 2.0,
                pulse * 0.05,
            );
            let hexagon = vec![
                brackets[0][0],
                brackets[0][1],
                brackets[0][2],
                brackets[0][3],
                brackets[1][3],
                brackets[1][2],
                brackets[1][1],
                brackets[1][0],
            ];
            painter.add(egui::Shape::convex_polygon(
                hexagon,
                Color32::from_rgba_unmultiplied(red, green, blue, (10.0 + 34.0 * pulse) as u8),
                egui::Stroke::NONE,
            ));
            let outer_glow =
                Color32::from_rgba_unmultiplied(red, green, blue, (16.0 + 44.0 * pulse) as u8);
            let inner_glow =
                Color32::from_rgba_unmultiplied(red, green, blue, (36.0 + 74.0 * pulse) as u8);
            let solid = Color32::from_rgb(red - red / 6, green - green / 6, blue - blue / 6);
            for points in &brackets {
                painter.add(egui::Shape::line(
                    points.clone(),
                    egui::Stroke::new(5.5, outer_glow),
                ));
                painter.add(egui::Shape::line(
                    points.clone(),
                    egui::Stroke::new(2.8, inner_glow),
                ));
                painter.add(egui::Shape::line(
                    points.clone(),
                    egui::Stroke::new(2.1 + pulse * 0.7, solid),
                ));
            }
            if key_rect.width() >= 18.0 {
                let font = egui::FontId::new(
                    (key_rect.height() * 0.56)
                        .min(key_rect.width() * 0.66)
                        .clamp(9.0, 17.0),
                    bar_label_family(),
                );
                painter.text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    format!("S{}", index + 1),
                    font,
                    s_key_preview_text([red, green, blue]),
                );
            }
        };
        let paint_arrow = |left_side: bool, arrow_rect: egui::Rect, color: [u8; 3], pulse: f32| {
            let center = arrow_rect.center();
            let half = arrow_rect.width() * 0.18;
            let dy = arrow_rect.height() * 0.15;
            let direction = if left_side { 1.0 } else { -1.0 };
            let points = vec![
                egui::pos2(center.x + half * direction, center.y - dy),
                egui::pos2(center.x - half * direction, center.y),
                egui::pos2(center.x + half * direction, center.y + dy),
            ];
            let [red, green, blue] = color;
            let glow =
                Color32::from_rgba_unmultiplied(red, green, blue, (40.0 + 90.0 * pulse) as u8);
            painter.add(egui::Shape::line(
                points.clone(),
                egui::Stroke::new(3.0, glow),
            ));
            painter.add(egui::Shape::line(
                points,
                egui::Stroke::new(1.2 + pulse * 0.5, Color32::from_rgb(red, green, blue)),
            ));
        };

        let center_y = rect.center().y;
        let total = key_w * 10.0 + key_gap * 8.0 + arrow_w * 2.0 + lcd_w + gap * 4.0;
        let mut x = rect.center().x - total / 2.0;
        let mut key_rects = [egui::Rect::NOTHING; KEY_COUNT];
        for (index, key_rect) in key_rects.iter_mut().enumerate().take(5) {
            *key_rect = egui::Rect::from_center_size(
                egui::pos2(x + key_w / 2.0, center_y),
                egui::vec2(key_w, key_h),
            );
            paint_key(index, *key_rect);
            x += key_w + if index < 4 { key_gap } else { 0.0 };
        }
        x += gap;
        paint_arrow(
            true,
            egui::Rect::from_center_size(
                egui::pos2(x + arrow_w / 2.0, center_y),
                egui::vec2(arrow_w, key_h),
            ),
            arrows[0],
            arrow_pulse[0],
        );
        x += arrow_w + gap;
        let lcd_rect = egui::Rect::from_center_size(
            egui::pos2(x + lcd_w / 2.0, center_y),
            egui::vec2(lcd_w, lcd_h),
        );
        painter.rect_filled(lcd_rect.expand(2.5), 5.0, Color32::from_rgb(7, 8, 10));
        painter.rect_filled(lcd_rect, 2.0, Color32::from_rgb(9, 26, 46));
        painter.rect_stroke(
            lcd_rect,
            2.0,
            egui::Stroke::new(1.0, Color32::from_rgb(24, 34, 48)),
            egui::StrokeKind::Inside,
        );
        if let Some(texture) = &self.bmp_preview {
            painter.image(
                texture.id(),
                lcd_rect.shrink(1.0),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        x += lcd_w + gap;
        paint_arrow(
            false,
            egui::Rect::from_center_size(
                egui::pos2(x + arrow_w / 2.0, center_y),
                egui::vec2(arrow_w, key_h),
            ),
            arrows[1],
            arrow_pulse[1],
        );
        x += arrow_w + gap;
        for (index, key_rect) in key_rects.iter_mut().enumerate().skip(5) {
            *key_rect = egui::Rect::from_center_size(
                egui::pos2(x + key_w / 2.0, center_y),
                egui::vec2(key_w, key_h),
            );
            paint_key(index, *key_rect);
            x += key_w + if index < 9 { key_gap } else { 0.0 };
        }

        let arrow_offset = lcd_w / 2.0 + gap + arrow_w / 2.0;
        for (side, label) in ["Flecha izquierda", "Flecha derecha"]
            .into_iter()
            .enumerate()
        {
            let offset = if side == 0 {
                -arrow_offset
            } else {
                arrow_offset
            };
            let hit = egui::Rect::from_center_size(
                lcd_rect.center() + egui::vec2(offset, 0.0),
                egui::vec2(arrow_w + gap, key_h),
            );
            if ui
                .interact(
                    hit,
                    ui.id().with(("bar-preview-arrow", side)),
                    egui::Sense::click(),
                )
                .on_hover_text(tr_text(label))
                .clicked()
            {
                self.selected_bar_control = KEY_COUNT + side;
                self.bar_preview.arrow_pulse = Some((side, Instant::now()));
                if from_keyboard {
                    self.select_section(crate::profiles::Section::Teclas);
                }
            }
            if !from_keyboard && self.selected_bar_control == KEY_COUNT + side {
                painter.rect_stroke(
                    hit,
                    4.0,
                    egui::Stroke::new(1.0, ACCENT),
                    egui::StrokeKind::Outside,
                );
            }
        }
        if ui
            .interact(
                lcd_rect,
                ui.id().with("bar-preview-lcd"),
                egui::Sense::click(),
            )
            .on_hover_text(tr_text("Editar pantalla"))
            .clicked()
        {
            self.select_section(crate::profiles::Section::Pantalla);
        }
        for (index, key_rect) in key_rects.iter().enumerate() {
            if !from_keyboard && self.selected_bar_control == index {
                painter.rect_stroke(
                    key_rect.expand(4.0),
                    4.0,
                    egui::Stroke::new(1.0, ACCENT),
                    egui::StrokeKind::Outside,
                );
            }
            let response = ui.interact(
                *key_rect,
                ui.id().with(("bar-preview-key", index)),
                egui::Sense::click(),
            );
            if response
                .on_hover_text(action_labels[index].clone())
                .clicked()
            {
                self.selected_bar_control = index;
                self.bar_preview.key_pulse = Some((index, Instant::now()));
                if from_keyboard {
                    self.select_section(crate::profiles::Section::Teclas);
                }
                ui.ctx().request_repaint();
            }
        }
    }

    pub(super) fn draw_key_card(&mut self, ui: &mut egui::Ui, index: usize) {
        let binding = &mut self.bindings[index];
        let action_label = action_name(binding.action);
        let mut changed = false;
        let mut app_target_changed = false;
        let mut color_changed = false;
        ui.label(estado_row_title("Acción al presionar"));
        ui.scope(|ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt(("s-action", index))
                    .selected_text(rich_text(action_label).size(14.0).color(text()))
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (value, label) in [
                            (0, "Sin acción"),
                            (1, "Silencioso"),
                            (2, "Equilibrado"),
                            (3, "Extremo"),
                            (ACTION_COOLING, "Enfriamiento"),
                            (ACTION_CHILL, "Chill"),
                            (11, "Extra"),
                            (14, "Bloquear pantalla"),
                            (15, "Suspender equipo"),
                            (16, "Captura de pantalla"),
                            (10, "Abrir aplicación / archivo / sitio"),
                            (4, "Reproducir / pausar"),
                            (5, "Pista siguiente"),
                            (6, "Pista anterior"),
                            (7, "Silenciar audio"),
                            (8, "Subir volumen"),
                            (9, "Bajar volumen"),
                        ] {
                            changed |= ui
                                .selectable_value(&mut binding.action, value, rich_text(label))
                                .changed();
                        }
                    });
            });
            if binding.action == 10 {
                ui.label(
                    rich_text("Destino: aplicación, archivo, carpeta o URL")
                        .size(11.0)
                        .color(muted()),
                );
                let target_response = ui.add_sized(
                    [ui.available_width(), 28.0],
                    egui::TextEdit::singleline(&mut self.app_targets[index])
                        .font(egui::TextStyle::Button)
                        .hint_text(tr_text("C:\\ruta\\app.exe, C:\\carpeta o https://sitio")),
                );
                app_target_changed |= target_response.changed();
                ui.horizontal_wrapped(|ui| {
                    if small_text_button(ui, rich_text("Examinar app").size(11.5)).clicked()
                        && let Some(path) = select_app_path()
                    {
                        self.app_targets[index] = path.display().to_string();
                        app_target_changed = true;
                    }
                    if small_text_button(ui, rich_text("Sitio web").size(11.5)).clicked()
                        && self.app_targets[index].trim().is_empty()
                    {
                        self.app_targets[index] = "https://".to_owned();
                        app_target_changed = true;
                    }
                    if small_text_button(ui, rich_text("Abrir ahora").size(11.5)).clicked() {
                        match launch_application(&self.app_targets[index]) {
                            Ok(()) => {
                                self.status =
                                    format!("S{}: abriendo {}…", index + 1, self.app_targets[index])
                            }
                            Err(error) => self.status = error,
                        }
                    }
                });
            }
        });
        ui.add_space(3.0);
        ui.label(estado_row_title("Color de la tecla"));
        let mut custom = effective_s_key_color(&self.key_extras[index], binding.action);
        let mut automatic = !self.key_extras[index].color_custom;
        let selection = led_color_selector(ui, "s-key-color", &mut custom, Some(&mut automatic));
        self.preview_bar_color =
            (selection.preview != custom).then_some((index, selection.preview));
        if selection.changed {
            if !automatic {
                self.key_extras[index].color = custom;
            }
            self.key_extras[index].color_custom = !automatic;
            color_changed = true;
        }
        if changed || app_target_changed || color_changed {
            self.bindings_dirty = self.bindings != self.saved_bindings
                || self.app_targets != self.saved_app_targets
                || self.key_extras != self.saved_key_extras;
            if color_changed || (changed && !self.key_extras[index].color_custom) {
                if color_changed {
                    self.bar_preview.key_pulse = Some((index, Instant::now()));
                }
                let _ = self.commands.send(WorkerCommand::SetSKeyColors(
                    self.s_key_colors(),
                    self.preferences.lcd_nav_colors,
                ));
                self.status = if self.bindings_dirty {
                    "Color aplicado; guardá para conservarlo o descartá para volver al anterior."
                        .to_owned()
                } else {
                    "Color aplicado; coincide con el guardado.".to_owned()
                };
            } else {
                self.status = if self.bindings_dirty {
                    "Hay cambios sin guardar; presioná Guardar teclas.".to_owned()
                } else {
                    "Los cambios coinciden con las asignaciones guardadas.".to_owned()
                };
            }
        }
    }
}
