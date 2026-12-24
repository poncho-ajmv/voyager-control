//! Sección Estado: resumen, vista previa de la LCD y controles rápidos.

use super::*;

impl VoyagerApp {
    pub(super) fn draw_estado(&mut self, ui: &mut egui::Ui) {
        self.draw_estado_header(ui);
        ui.add_space(12.0);
        let padding = if ui.available_width() < 1000.0 {
            18
        } else {
            26
        };
        egui::Frame::new()
            .fill(panel())
            .stroke(egui::Stroke::new(1.0, line()))
            .corner_radius(12)
            .inner_margin(egui::Margin::symmetric(padding, 20))
            .show(ui, |ui| {
                self.draw_modes(ui);
                ui.add_space(7.0);
                estado_divider(ui);
                ui.add_space(7.0);
                self.draw_estado_columns(ui);
            });
    }

    pub(super) fn draw_estado_columns(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        if width < 630.0 {
            self.draw_estado_screen(ui);
            ui.add_space(8.0);
            self.draw_estado_summary(ui);
            return;
        }

        let gap = if width < 1000.0 { 36.0 } else { 48.0 };
        let screen_width = ((width - gap) * 0.60).min(width - gap - 302.0);
        let summary_width = width - gap - screen_width;
        let layout = egui::Layout::top_down(egui::Align::Min);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let screen = ui.allocate_ui_with_layout(egui::vec2(screen_width, 0.0), layout, |ui| {
                ui.set_width(screen_width);
                ui.spacing_mut().item_spacing.x = 9.0;
                self.draw_estado_screen(ui);
            });
            let summary =
                ui.allocate_ui_with_layout(egui::vec2(summary_width, 0.0), layout, |ui| {
                    ui.set_width(summary_width);
                    ui.spacing_mut().item_spacing.x = 9.0;
                    self.draw_estado_summary(ui);
                });
            let boundary = (screen.response.rect.right() + summary.response.rect.left()) / 2.0;
            ui.painter().vline(
                boundary,
                screen.response.rect.union(summary.response.rect).y_range(),
                egui::Stroke::new(1.0, line()),
            );
        });
    }

    pub(super) fn draw_estado_header(&mut self, ui: &mut egui::Ui) {
        self.draw_profile_section_header(ui, "Estado", "Modo térmico y estado de la Voyager");
    }

    pub(super) fn draw_estado_screen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(estado_heading("Pantalla central"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let accent = accent_text();
                if ui
                    .add(
                        egui::Button::new(
                            plain_text(format!("{}  ›", tr_text("Editar pantalla")))
                                .size(13.0)
                                .color(accent),
                        )
                        .fill(theme_color(Color32::from_rgb(32, 30, 23), selected_row()))
                        .stroke(egui::Stroke::new(1.0, line()))
                        .min_size(egui::vec2(0.0, 36.0)),
                    )
                    .clicked()
                {
                    self.select_section(crate::profiles::Section::Pantalla);
                }
            });
        });
        self.draw_estado_lcd_preview(ui, ui.available_width());
        let page = (self.lcd_page + 1).to_string();
        let pages = self.lcd_pages.len().to_string();
        let widgets = self.active_page().widgets.len();
        let caption = current_language().tr_args(
            if widgets == 1 {
                "Página {} de {}, con {} widget"
            } else {
                "Página {} de {}, con {} widgets"
            },
            &[&page, &pages, &widgets.to_string()],
        );
        ui.horizontal(|ui| {
            ui.label(plain_text(caption).size(13.0).color(muted()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    plain_text(format!("{DISPLAY_WIDTH} × {DISPLAY_HEIGHT} px"))
                        .size(13.0)
                        .color(muted()),
                );
            });
        });
    }

    pub(super) fn draw_estado_summary(&mut self, ui: &mut egui::Ui) {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 36.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| ui.label(estado_heading("Resumen")),
        );
        ui.spacing_mut().item_spacing.y = 7.0;
        estado_divider(ui);

        let good = success_text();
        let warning = accent_text();
        let pending = u8::from(self.bindings_dirty) + u8::from(self.lcd_profile_dirty);
        let (status, status_color) = match pending {
            0 => (tr_text("Al día"), good),
            1 => (tr_text("1 pendiente"), warning),
            _ => (tr_text("2 pendientes"), warning),
        };
        ui.horizontal(|ui| {
            ui.add_sized([0.0, 26.0], egui::Label::new(estado_row_title("Cambios")));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                estado_summary_status(ui, &status, status_color);
            });
        });

        let keys_ready = !self.bindings_dirty || self.app_targets_ready();
        let changes_detail = match (self.bindings_dirty, self.lcd_profile_dirty) {
            (false, false) => "Teclas S y pantalla guardadas",
            (true, false) => "Teclas S sin guardar",
            (false, true) => "Pantalla sin guardar",
            (true, true) => "Teclas S y Pantalla sin guardar",
        };
        if pending == 0 {
            ui.label(rich_text(changes_detail).size(13.0).color(muted()));
        } else {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let save = ui.add_enabled(
                    keys_ready,
                    egui::Button::new(
                        rich_text("Guardar todo")
                            .size(13.0)
                            .color(Color32::from_rgb(11, 14, 18)),
                    )
                    .fill(ACCENT)
                    .stroke(egui::Stroke::NONE)
                    .min_size(egui::vec2(0.0, 32.0)),
                );
                if save.clicked() {
                    self.save_all_pending();
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(rich_text(changes_detail).size(13.0).color(muted()))
                            .wrap(),
                    );
                });
            });
            if !keys_ready {
                ui.label(
                    rich_text("Falta el destino de una aplicación.")
                        .size(13.0)
                        .color(error_text()),
                );
            }
        }
        estado_divider(ui);

        let language = self.preferences.language;
        let startup_name = self
            .profile_store
            .get(self.preferences.startup_profile_id)
            .map(|profile| profile_name_text(&profile.name).text().to_owned());
        let startup_detail = if self.autostart_enabled {
            match (startup_name.as_deref(), self.preferences.start_in_tray) {
                (Some(name), true) => language.tr_args("Abre en la bandeja y aplica {}", &[name]),
                (Some(name), false) => language.tr_args("Abre la ventana y aplica {}", &[name]),
                (None, true) => tr_text("Abre en la bandeja sin perfil de inicio"),
                (None, false) => tr_text("Abre la ventana sin perfil de inicio"),
            }
        } else {
            tr_text(platform::NO_STARTUP_LABEL)
        };
        ui.horizontal(|ui| {
            if estado_settings_link(ui, platform::STARTUP_LABEL) {
                self.select_section(crate::profiles::Section::Sistema);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if settings_switch(ui, self.autostart_enabled, platform::STARTUP_LABEL, good)
                    .on_hover_text(tr_text(platform::STARTUP_LABEL))
                    .clicked()
                {
                    self.update_autostart(!self.autostart_enabled);
                }
                ui.label(
                    rich_text(if self.autostart_enabled {
                        "Activo"
                    } else {
                        "Inactivo"
                    })
                    .size(14.0)
                    .color(if self.autostart_enabled {
                        good
                    } else {
                        muted()
                    }),
                );
            });
        });
        ui.label(plain_text(startup_detail).size(13.0).color(muted()));
        estado_divider(ui);

        let has_rotation = self.lcd_rotate && self.lcd_pages.len() > 1;
        let value = if self.lcd_rotation_paused && has_rotation {
            tr_text("En pausa")
        } else if has_rotation {
            language.tr_args("Cada {}", &[&format_secs(self.lcd_rotate_secs)])
        } else {
            tr_text("Manual")
        };
        ui.horizontal(|ui| {
            if estado_settings_link(ui, "Rotación de pantalla") {
                self.select_section(crate::profiles::Section::Pantalla);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(plain_text(&value).size(14.0).color(
                    if has_rotation && self.lcd_rotation_paused {
                        warning
                    } else {
                        muted()
                    },
                ));
            });
        });
        ui.spacing_mut().button_padding.y = 3.0;
        let count = self.lcd_pages.len();
        let can_change_page = count > 1 && !self.lcd_profile_dirty;
        let page_caption = language.tr_args(
            "Página {} de {}",
            &[&(self.lcd_page + 1).to_string(), &count.to_string()],
        );
        let pager = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let mut direction = None;
            for (forward, label, glyph) in [
                (false, "Página anterior", "‹"),
                (true, "Página siguiente", "›"),
            ] {
                if forward {
                    ui.label(plain_text(&page_caption).size(13.0).color(text()));
                }
                if ui
                    .add_enabled(
                        can_change_page,
                        estado_control_button(plain_text(glyph).size(20.0).color(text()))
                            .min_size(Vec2::splat(34.0)),
                    )
                    .on_hover_text(tr_text(label))
                    .clicked()
                {
                    direction = Some(forward);
                }
            }
            direction
        };
        let direction = if ui.available_width() < 290.0 {
            let direction = ui.horizontal(pager).inner;
            self.draw_estado_pause(ui, has_rotation);
            direction
        } else {
            ui.horizontal(|ui| {
                let direction = ui.horizontal(pager).inner;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.draw_estado_pause(ui, has_rotation);
                });
                direction
            })
            .inner
        };
        if let Some(forward) = direction {
            let target = if forward {
                (self.lcd_page + 1) % count
            } else {
                (self.lcd_page + count - 1) % count
            };
            self.select_page(target, true);
            self.reset_rotation_timer();
        }
        estado_divider(ui);
    }

    pub(super) fn draw_estado_pause(&mut self, ui: &mut egui::Ui, has_rotation: bool) {
        let label = if self.lcd_rotation_paused {
            "Reanudar"
        } else {
            "Pausar rotación"
        };
        if ui
            .add_enabled(
                has_rotation && !self.lcd_profile_dirty,
                estado_control_button(rich_text(label).size(13.0).color(text()))
                    .min_size(egui::vec2(130.0, 34.0)),
            )
            .on_hover_text(tr_text("Durante esta sesión"))
            .clicked()
        {
            self.lcd_rotation_paused = !self.lcd_rotation_paused;
            self.reset_rotation_timer();
        }
    }

    pub(super) fn draw_estado_lcd_preview(&mut self, ui: &mut egui::Ui, width: f32) {
        if self.lcd_test_until.is_none() && (self.preview_dirty || self.bmp_preview.is_none()) {
            let frame = self.compose_active_frame();
            if let Err(error) = self.set_bmp_preview(ui.ctx(), &frame) {
                self.status = error;
            }
            self.preview_dirty = false;
        }
        let bezel = 8.0;
        let content_width = (width - bezel * 2.0).max(1.0);
        let (outer, _) = ui.allocate_exact_size(
            egui::vec2(width, content_width / 2.0 + bezel * 2.0),
            egui::Sense::hover(),
        );
        let rect = outer.shrink(bezel);
        let painter = ui.painter();
        painter.rect_filled(outer, 8.0, Color32::from_rgb(10, 14, 18));
        painter.rect_stroke(
            outer,
            8.0,
            egui::Stroke::new(1.0, line()),
            egui::StrokeKind::Inside,
        );
        if let Some(texture) = &self.bmp_preview {
            painter.image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}
