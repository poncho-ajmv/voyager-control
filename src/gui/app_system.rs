//! Sección Sistema: inicio automático, respaldos, conexión y modos térmicos.

use super::*;

impl VoyagerApp {
    pub(super) fn update_autostart(&mut self, enabled: bool) {
        match set_autostart(enabled, self.preferences.start_in_tray) {
            Ok(()) => {
                self.autostart_enabled = enabled;
                self.status = if enabled {
                    "Inicio automático activado."
                } else {
                    "Inicio automático desactivado."
                }
                .to_owned();
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn draw_system(&mut self, ui: &mut egui::Ui) {
        self.draw_profile_section_header(ui, "Sistema", "Apariencia, idioma e inicio");
        ui.add_space(12.0);
        ui.columns(2, |columns| {
            card(&mut columns[0], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(estado_heading("Inicio y bandeja"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(rich_text(platform::STARTUP_LABEL).size(13.0).strong().color(text()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let active = self.autostart_enabled;
                        let green = success_text();
                        if settings_switch(ui, active, platform::STARTUP_LABEL, green)
                            .on_hover_text(tr_text(platform::STARTUP_LABEL))
                            .clicked()
                        {
                            self.update_autostart(!active);
                        }
                        ui.label(rich_text(if self.autostart_enabled { "Activo" } else { "Inactivo" })
                            .size(12.0).color(if self.autostart_enabled { green } else { muted() }));
                    });
                });
                ui.separator();
                let mut start_in_tray = self.preferences.start_in_tray;
                if ui
                    .add_enabled(
                        self.tray.is_some(),
                        egui::Checkbox::new(&mut start_in_tray, rich_text("Empezar en la bandeja").size(13.0).color(text())),
                    )
                    .changed()
                {
                    self.preferences.start_in_tray = start_in_tray;
                    if self.persist_preferences()
                        && self.autostart_enabled
                        && let Err(error) = set_autostart(true, start_in_tray)
                    {
                        self.status = error;
                    }
                }
                if self.tray.is_none() {
                    ui.label(rich_text(TRAY_UNAVAILABLE_MESSAGE).size(12.0)
                        .color(error_text()));
                } else {
                    ui.label(
                        rich_text("Al cerrar, la app sigue en la bandeja; para salir usá el menú del icono.")
                            .size(12.0).color(muted()),
                    );
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(rich_text("Perfil de inicio").size(13.0).strong().color(text()));
                    if let Some(profile) =
                        self.profile_store.get(self.preferences.startup_profile_id)
                    {
                        ui.label(profile_name_text(&profile.name).size(13.0).color(text()));
                    }
                    if ui.add(egui::Button::new(rich_text("Administrar").color(text()))
                        .fill(panel_alt()).stroke(egui::Stroke::new(1.0, line()))).clicked()
                    {
                        self.selected_profile_id = self.active_profile_id;
                        self.open_profile_panel(ProfilePanelView::Manage);
                    }
                });
            });
            card(&mut columns[1], |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(estado_heading("Apariencia"));
                ui.separator();
                ui.label(rich_text("Tema").size(13.0).strong().color(text()));
                ui.horizontal_wrapped(|ui| {
                    for (label, dark) in [("Oscuro", true), ("Claro", false)] {
                        if theme_card(ui, label, dark, self.preferences.theme_dark == dark) {
                            self.preferences.theme_dark = dark;
                            DARK_THEME.store(dark, Ordering::Relaxed);
                            ui.ctx().set_theme(if dark {
                                egui::Theme::Dark
                            } else {
                                egui::Theme::Light
                            });
                            ui.ctx().request_repaint();
                            self.persist_preferences();
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(rich_text("Idioma").size(13.0).strong().color(text()));
                    for language in [Language::Spanish, Language::English] {
                        let selected = self.preferences.language == language;
                        let color = if selected { text_color_on(ACCENT) } else { text() };
                        if ui
                            .add(egui::Button::new(rich_text(language.native_label()).color(color)).selected(selected)
                                .fill(if selected { ACCENT } else { panel_alt() })
                                .stroke(egui::Stroke::new(1.0, if selected { ACCENT } else { line() })))
                            .clicked()
                        {
                            self.select_language(language, ui.ctx());
                        }
                    }
                });
            });
        });
        ui.add_space(12.0);
        ui.columns(2, |columns| {
            card(&mut columns[0], |ui| self.draw_profile_transfer(ui));
            card(&mut columns[1], |ui| self.draw_hardware_connection(ui));
        });
    }

    pub(super) fn draw_profile_transfer(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(ui.available_width());
        ui.label(estado_heading("Respaldo de perfiles"));
        ui.separator();
        ui.label(rich_text("El respaldo incluye los fondos de la LCD. El perfil importado queda disponible en Cambiar perfil.").size(12.0).color(muted()));
        let id = ui.id().with("portable-profile");
        let mut exported = ui
            .data(|data| data.get_temp::<u32>(id))
            .unwrap_or(self.active_profile_id);
        if self.profile_store.get(exported).is_none() {
            exported = self
                .profile_store
                .profiles
                .first()
                .map_or(0, |profile| profile.id);
        }
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(rich_text("Perfil para exportar"));
            let selected = self.profile_store.get(exported).map_or_else(
                || rich_text("Sin perfiles"),
                |profile| profile_name_text(&profile.name),
            );
            egui::ComboBox::from_id_salt("portable-profile-selection")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for profile in &self.profile_store.profiles {
                        ui.selectable_value(
                            &mut exported,
                            profile.id,
                            profile_name_text(&profile.name),
                        );
                    }
                })
                .response
                .labelled_by(label.id);
        });
        ui.data_mut(|data| data.insert_temp(id, exported));
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    exported != 0,
                    estado_control_button(rich_text("Exportar perfil")),
                )
                .clicked()
                && let Some(profile) = self.profile_store.get(exported).cloned()
                && let Some(path) = select_file_path(
                    "Voyager (*.voyager)\0*.voyager",
                    "Exportar perfil",
                    "voyager",
                    true,
                )
            {
                self.status = match crate::profiles::export_portable_profile(&path, profile) {
                    Ok(()) => "Respaldo del perfil guardado.".to_owned(),
                    Err(error) => format!("No se pudo exportar el perfil: {error}"),
                };
            }
            if ui
                .add(estado_control_button(rich_text("Importar perfil")))
                .clicked()
                && let Some(path) = select_file_path(
                    "Voyager (*.voyager)\0*.voyager",
                    "Importar perfil",
                    "voyager",
                    false,
                )
            {
                let result = (|| {
                    let directory = app_data_directory().map_err(|error| error.to_string())?;
                    let store_path = directory.join("profiles.bin");
                    self.preserve_profiles_if_unreadable(&store_path)?;
                    crate::profiles::import_portable_profile(
                        &path,
                        &directory.join("fondos"),
                        &store_path,
                        &mut self.profile_store,
                    )
                })();
                self.status = match result {
                    Ok(id) => {
                        let name = self
                            .profile_store
                            .get(id)
                            .map_or("", |profile| profile.name.as_str());
                        format!("Perfil {name} importado. Disponible en Cambiar perfil.")
                    }
                    Err(error) => format!("No se pudo importar el perfil: {error}"),
                };
            }
        });
    }

    pub(super) fn draw_hardware_connection(&self, ui: &mut egui::Ui) {
        ui.set_min_width(ui.available_width());
        ui.label(estado_heading("Conexión del equipo"));
        ui.separator();
        for (label, connected) in [
            ("Barra y LCD", self.connected),
            ("Teclado RGB", self.keyboard_ready),
        ] {
            ui.horizontal(|ui| {
                ui.label(rich_text(label));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        rich_text(if connected {
                            "Conectado"
                        } else {
                            "Sin conexión"
                        })
                        .color(if connected {
                            success_text()
                        } else {
                            muted()
                        }),
                    );
                });
            });
        }
        if ui
            .add(estado_control_button(rich_text("Reconectar")))
            .clicked()
        {
            HID_RECONNECT_REQUESTED.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn draw_modes(&mut self, ui: &mut egui::Ui) {
        let content_width = ui.available_width();
        ui.horizontal(|ui| {
            ui.label(estado_heading("Rendimiento"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (caption, color) = if let (Some(managed), Some(max_state)) =
                    (self.managed_mode(), self.managed_max_state())
                {
                    let temperature = self
                        .temperature
                        .map_or_else(|| "--".to_owned(), |value| format!("{value:.0}"));
                    (
                        current_language().tr_args(
                            "{} · {} °C · procesador al {} %",
                            &[&tr_text(managed.name), &temperature, &max_state.to_string()],
                        ),
                        muted(),
                    )
                } else if self.mode.is_some() {
                    (tr_text(EXTRA_MODE_HELP), muted())
                } else {
                    (tr_text("Sin lectura"), error_text())
                };
                ui.add(egui::Label::new(plain_text(caption).size(13.0).color(color)).truncate());
            });
        });
        ui.add_space(2.0);
        let slots = [
            ModeSlot::Ec("Silencioso", PerformanceMode::Quiet),
            ModeSlot::Ec("Equilibrado", PerformanceMode::Balanced),
            ModeSlot::Ec("Extremo", PerformanceMode::Extreme),
            ModeSlot::Managed(&COOLING),
            ModeSlot::Managed(&CHILL),
            ModeSlot::Ec("Extra", PerformanceMode::User),
        ];
        let gap = 8.0;
        let columns = if content_width < 520.0 { 2 } else { 3 };
        let button_width = (content_width - gap * (columns - 1) as f32) / columns as f32;
        // Con un modo administrado activo, el EC está en el modo de sus ventiladores, pero el
        // botón resaltado es el del modo administrado.
        let managed = self.managed_mode();
        let current = if managed.is_some() { None } else { self.mode };
        let mut clicked = None;
        for row in slots.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for slot in row {
                    match *slot {
                        ModeSlot::Ec(label, mode) => {
                            if mode_segment(ui, &tr_text(label), mode, current, button_width) {
                                clicked = Some(*slot);
                            }
                        }
                        ModeSlot::Managed(mode) => {
                            let [red, green, blue] = mode.rgb;
                            let response = segment_button(
                                ui,
                                &tr_text(mode.name),
                                Color32::from_rgb(red, green, blue),
                                managed == Some(mode),
                                button_width,
                            )
                            .on_hover_text(tr_text(mode.help));
                            if response.clicked() {
                                clicked = Some(*slot);
                            }
                        }
                    }
                }
            });
        }
        match clicked {
            Some(ModeSlot::Ec(_, mode)) => self.choose_mode(mode),
            Some(ModeSlot::Managed(mode)) => self.start_managed(mode, None),
            None => {}
        }
    }
}

/// Botón de la grilla de rendimiento: un modo del EC o un modo administrado por Voyager.
#[derive(Clone, Copy)]
enum ModeSlot {
    Ec(&'static str, PerformanceMode),
    Managed(&'static ManagedMode),
}
