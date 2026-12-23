//! Sección Teclado y barra de estado inferior.

use super::*;

impl VoyagerApp {
    pub(super) fn draw_keyboard_card(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            page_title(ui, "Teclado", "Iluminación RGB");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.draw_profile_button(ui);
                ui.label(
                    rich_text("Se aplica al cambiar")
                        .size(12.0)
                        .color(success_text()),
                );
            });
        });
        ui.add_space(12.0);
        let available = ui.available_width();
        let controls_width = if available >= 760.0 {
            (available * 0.28).clamp(266.0, 338.0)
        } else {
            available
        };
        let preview_width = if available >= 760.0 {
            available - controls_width - 14.0
        } else {
            available
        };
        let mut row = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.allocate_ui_with_layout(
                Vec2::new(preview_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(preview_width);
                    card(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(estado_heading("Vista del equipo"));
                            if keyboard_mode_uses_speed(self.keyboard_mode) {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let label = if self.keyboard_preview_phase.is_some() {
                                            "Reproducir vista previa"
                                        } else {
                                            "Pausar vista previa"
                                        };
                                        if ui
                                            .add(estado_control_button(rich_text(label).size(12.0)))
                                            .clicked()
                                            && self.keyboard_preview_phase.take().is_none()
                                        {
                                            self.keyboard_preview_phase = Some(
                                                self.keyboard_effect_start.elapsed().as_secs_f32(),
                                            );
                                        }
                                    },
                                );
                            }
                        });
                        ui.add_space(8.0);
                        let colors = keyboard_frame_colors(
                            &self.keyboard_settings(),
                            self.keyboard_preview_phase.unwrap_or_else(|| {
                                self.keyboard_effect_start.elapsed().as_secs_f32()
                            }),
                            &self.keyboard_presses,
                        );
                        if let Some(index) =
                            crate::keyboard::draw(ui, ui.available_width(), &colors, |ui| {
                                self.draw_bar_preview(ui, true);
                            })
                        {
                            self.trigger_keyboard_reactive(index);
                        }
                        ui.add_space(7.0);
                        let effect = self.keyboard_mode;
                        ui.horizontal_wrapped(|ui| {
                            ui.label(estado_row_title(keyboard_mode_name(effect)));
                            let hint = if keyboard_effect(effect).group == Reactive {
                                "Tocá una tecla de la vista para probarlo."
                            } else {
                                "Elegí una tecla S arriba para abrir su asignación."
                            };
                            ui.label(rich_text(hint).size(12.0).color(muted()));
                        });
                    });
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(controls_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(controls_width);
                    card(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.draw_keyboard_controls(ui);
                    });
                },
            );
        };
        if available >= 760.0 {
            ui.horizontal_top(row);
        } else {
            row(ui);
        }
        if self.keyboard_brightness > 0
            && ((self.keyboard_preview_phase.is_none()
                && keyboard_mode_uses_speed(self.keyboard_mode))
                || self.keyboard_reactive_active)
        {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
    }

    pub(super) fn draw_keyboard_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(estado_heading("Efectos de iluminación"));
        ui.add_space(8.0);
        let width = ui.available_width();
        let gap = 5.0;
        let active_mode = self.keyboard_mode;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (group, label) in [
                (Fixed, "Fijos"),
                (Animated, "Animados"),
                (Reactive, "Reactivos"),
            ] {
                let selected = self.keyboard_effect_group == group;
                let button =
                    estado_control_button(rich_text(label).size(12.0).color(if selected {
                        text()
                    } else {
                        muted()
                    }))
                    .fill(if selected { panel_alt() } else { console() });
                let response = ui.add_sized([(width - 2.0 * gap) / 3.0, 29.0], button);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        selected,
                        tr_text(label),
                    )
                });
                if response.clicked() {
                    self.keyboard_effect_group = group;
                }
            }
        });

        ui.add_space(5.0);
        let color_editor_id = ui.make_persistent_id("keyboard-color-editor");
        let available: Vec<_> = KEYBOARD_EFFECTS
            .iter()
            .filter(|effect| effect.group == self.keyboard_effect_group)
            .collect();
        for row in available.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for effect in row {
                    let width = (width - gap) / 2.0;
                    if keyboard_effect_button(ui, effect, effect.mode == active_mode, width) {
                        ui.data_mut(|data| data.remove::<usize>(color_editor_id));
                        if effect.mode != self.keyboard_mode || !self.keyboard_color_configured {
                            self.keyboard_mode = effect.mode;
                            self.keyboard_presses.fill(None);
                            self.keyboard_reactive_active = false;
                            self.mark_keyboard_change(true);
                        }
                    }
                }
            });
        }

        ui.add_space(4.0);
        ui.separator();
        let effect = keyboard_effect(self.keyboard_mode);
        ui.label(estado_row_title(effect.name));
        ui.label(rich_text(effect.description).size(12.0).color(muted()));
        let mut settings = self.keyboard_settings();
        let original = settings;
        if effect.mode != 4 {
            ui.add_space(4.0);
            ui.spacing_mut().slider_width = (width - 61.0).clamp(88.0, 310.0);
            control_label(ui, "Brillo");
            ui.add(egui::Slider::new(&mut settings.brightness, 0..=100).suffix(" %"));
            if effect.group == Animated {
                control_label(ui, "Velocidad");
                ui.add(egui::Slider::new(&mut settings.speed, 10..=200).suffix(" %"));
            }
            if effect.directional {
                let (label, choices, current) = if effect.mode == KEYBOARD_RAIN {
                    (
                        "Orientación",
                        &KEYBOARD_RAIN_AXES[..],
                        keyboard_rain_axis(settings.direction),
                    )
                } else {
                    ("Dirección", &KEYBOARD_DIRECTIONS[..], settings.direction)
                };
                let mut selected = current;
                let current_label = choices
                    .iter()
                    .find_map(|&(direction, label)| (direction == current).then_some(label))
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    control_label(ui, label);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("keyboard-effect-direction")
                            .width((width - 78.0).min(170.0))
                            .selected_text(tr_text(current_label))
                            .show_ui(ui, |ui| {
                                for &(direction, label) in choices {
                                    ui.selectable_value(&mut selected, direction, tr_text(label));
                                }
                            });
                    });
                });
                if selected != current {
                    settings.direction = selected;
                }
            }
            if effect.colors > 0 {
                ui.add_space(4.0);
                draw_keyboard_effect_colors(ui, effect.colors, &mut settings, color_editor_id);
            }
        }
        if settings != original {
            self.keyboard_brightness = settings.brightness;
            self.keyboard_speed = settings.speed;
            self.keyboard_direction = settings.direction;
            self.keyboard_color = settings.color;
            self.keyboard_second = settings.second;
            let restart_effect = settings
                != KeyboardSettings {
                    brightness: settings.brightness,
                    ..original
                };
            self.mark_keyboard_change(restart_effect);
        }

        ui.separator();
        let (label, color) = if self.keyboard_change_due.is_some() {
            ("Enviando…", accent_text())
        } else if !self.keyboard_ready {
            (
                "El teclado no está disponible; se reintenta al reconectar.",
                error_text(),
            )
        } else if effect.group == Reactive {
            (
                "Tocá una tecla física o hacé clic en la vista para probarlo.",
                muted(),
            )
        } else if effect.group == Animated {
            (
                "Efecto en curso: la app envía cada cuadro; se detiene al cerrar.",
                muted(),
            )
        } else if effect.mode == 4 {
            (
                "El teclado queda apagado hasta que elijas otro efecto.",
                muted(),
            )
        } else if self.keyboard_color_configured {
            ("Aplicado y guardado; se reaplica al reconectar.", muted())
        } else {
            ("Elegí un efecto para aplicarlo y guardarlo.", muted())
        };
        ui.label(rich_text(label).size(11.0).color(color));
    }

    pub(super) fn draw_status_bar(&mut self, ui: &mut egui::Ui) {
        self.lcd_profile_dirty = self.current_lcd_profile() != self.saved_lcd_profile;
        let (connection, color) = if self.connected {
            ("Conectada", success_text())
        } else {
            ("Desconectada", error_text())
        };
        let connection = tr_text(connection);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, color);
            let message = if self.status.is_empty() {
                &connection
            } else {
                &self.status
            };
            let message_width = (ui.available_width() - 195.0).max(0.0);
            let message = tr_text(message);
            let mut job = egui::text::LayoutJob::simple_singleline(
                message.clone(),
                egui::FontId::proportional(11.0),
                muted(),
            );
            job.wrap.max_width = message_width;
            job.wrap.max_rows = 1;
            let galley = ui.painter().layout_job(job);
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(message_width, 18.0), egui::Sense::hover());
            ui.painter().galley(
                egui::pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
                galley,
                muted(),
            );
            response.on_hover_text(message);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(plain_text("Voyager a1600").size(11.0).color(muted()));
                ui.label(plain_text("·").size(11.0).color(muted()));
                ui.label(plain_text(connection).size(11.0).color(color));
            });
        });
    }
}
