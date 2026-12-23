//! Perfiles: instantáneas, almacén, aplicación y panel de perfiles.

use super::*;

impl VoyagerApp {
    pub(super) fn current_profile_snapshot(
        &self,
    ) -> Result<crate::profiles::ProfileSnapshot, String> {
        Ok(crate::profiles::ProfileSnapshot {
            mode: self.mode.map(|mode| mode.value()),
            keys: encode_key_bindings(&self.bindings),
            apps: encode_app_targets(&self.app_targets).map_err(|error| error.to_string())?,
            extras: encode_key_extras(&self.key_extras)?,
            screen: encode_lcd_profile(&self.current_lcd_profile())?,
            keyboard: encode_keyboard_settings(&self.keyboard_settings()),
        })
    }

    pub(super) fn blank_profile_snapshot() -> Result<crate::profiles::ProfileSnapshot, String> {
        Ok(crate::profiles::ProfileSnapshot {
            mode: None,
            keys: encode_key_bindings(&[KeyBinding::default(); KEY_COUNT]),
            apps: encode_app_targets(&std::array::from_fn(|_| String::new()))
                .map_err(|error| error.to_string())?,
            extras: encode_key_extras(&std::array::from_fn(|_| KeyExtra::default()))?,
            screen: encode_lcd_profile(&LcdProfile::default())?,
            keyboard: encode_keyboard_settings(&KeyboardSettings::default()),
        })
    }

    pub(super) fn preserve_profiles_if_unreadable(&mut self, path: &Path) -> Result<(), String> {
        if self.profiles_need_backup {
            crate::profiles::preserve_unreadable_profiles(path).map_err(|error| {
                format!("No se pudo conservar el archivo de perfiles anterior: {error}")
            })?;
            self.profiles_need_backup = false;
        }
        Ok(())
    }

    pub(super) fn save_profile_store(&mut self) -> bool {
        let result = profiles_path()
            .map_err(|error| error.to_string())
            .and_then(|path| {
                self.preserve_profiles_if_unreadable(&path)?;
                crate::profiles::save_profiles(&path, &self.profile_store)
            });
        if let Err(error) = result {
            self.status = format!("No se pudieron guardar los perfiles: {error}");
            false
        } else {
            true
        }
    }

    pub(super) fn add_profile(&mut self) {
        let entered_name = self.profile_name.trim().to_owned();
        let name = if entered_name.is_empty() {
            self.profile_store
                .generic_profile_name(self.preferences.language)
        } else {
            entered_name
        };
        let current = match self.current_profile_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.status = format!("No se pudo capturar Predeterminado: {error}");
                return;
            }
        };
        let blank = match Self::blank_profile_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.status = format!("No se pudo preparar el perfil desde cero: {error}");
                return;
            }
        };
        let default_exists = self.profile_store.profiles.iter().any(|profile| {
            profile
                .name
                .eq_ignore_ascii_case(crate::profiles::DEFAULT_PROFILE_NAME)
        });
        let previous = self.profile_store.clone();
        let previous_startup = self.preferences.startup_profile_id;
        let (default_id, id) = match self.profile_store.add_blank_profile(&name, current, blank) {
            Ok(ids) => ids,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        if !self.save_profile_store() {
            self.profile_store = previous;
            return;
        }
        self.preferences.startup_profile_id = default_id;
        let preferences_saved = self.persist_preferences();
        if !preferences_saved {
            self.preferences.startup_profile_id = previous_startup;
            self.status = format!(
                "Perfil {name} creado desde cero, pero Predeterminado no quedó para el inicio: {}",
                self.status
            );
        }
        if self.active_profile_id == 0 {
            self.active_profile_id = default_id;
        }
        self.selected_profile_id = id;
        self.profile_name.clear();
        self.close_profile_panel();
        self.profile_preview_texture = None;
        self.profile_preview_id = 0;
        if preferences_saved {
            self.status = if default_exists {
                format!("Perfil {name} creado desde cero; Predeterminado se conservó sin cambios.")
            } else {
                format!(
                    "Perfil {name} creado desde cero. Tu configuración quedó como Predeterminado."
                )
            };
        }
    }

    pub(super) fn update_selected_profile(&mut self) {
        let Some(mut profile) = self.profile_store.get(self.selected_profile_id).cloned() else {
            self.status = "Elegí un perfil para actualizar.".to_owned();
            return;
        };
        profile.name = self.profile_name.trim().to_owned();
        profile.snapshot = match self.current_profile_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.status = format!("No se pudo capturar el perfil: {error}");
                return;
            }
        };
        let previous = self.profile_store.clone();
        if let Err(error) = self.profile_store.upsert(profile) {
            self.status = error;
            return;
        }
        if !self.save_profile_store() {
            self.profile_store = previous;
            return;
        }
        self.close_profile_panel();
        self.profile_preview_texture = None;
        self.profile_preview_id = 0;
        self.status = "Perfil actualizado con el estado actual.".to_owned();
    }

    pub(super) fn remove_selected_profile(&mut self) {
        let id = self.selected_profile_id;
        let previous = self.profile_store.clone();
        let previous_startup = self.preferences.startup_profile_id;
        if let Err(error) = self.profile_store.remove(id) {
            self.status = error;
            return;
        }
        let startup_changed = self.preferences.startup_profile_id == id;
        if startup_changed {
            self.preferences.startup_profile_id = 0;
        }
        if !self.save_profile_store() {
            self.profile_store = previous;
            self.preferences.startup_profile_id = previous_startup;
            return;
        }
        if self.active_profile_id == id {
            self.active_profile_id = 0;
        }
        self.selected_profile_id = self
            .profile_store
            .profiles
            .first()
            .map_or(0, |profile| profile.id);
        self.profile_name.clear();
        self.close_profile_panel();
        self.profile_preview_texture = None;
        self.profile_preview_id = 0;
        if startup_changed && !self.persist_preferences() {
            return;
        }
        self.status = "Perfil eliminado.".to_owned();
    }

    pub(super) fn choose_startup_profile(&mut self, id: u32) {
        if self.profile_store.set_startup(id).is_err() {
            return;
        }
        self.preferences.startup_profile_id = id;
        if self.persist_preferences() {
            self.status = "Perfil de inicio actualizado.".to_owned();
        }
    }

    pub(super) fn apply_user_profile(&mut self, id: u32) -> bool {
        let Some(profile) = self.profile_store.get(id).cloned() else {
            return false;
        };
        let bindings = match decode_key_bindings(&profile.snapshot.keys) {
            Ok(bindings) => bindings,
            Err(error) => {
                self.status = format!("El perfil tiene teclas inválidas: {error}");
                return false;
            }
        };
        let app_targets = match decode_app_targets(&profile.snapshot.apps) {
            Ok(targets) => targets,
            Err(error) => {
                self.status = format!("El perfil tiene aplicaciones inválidas: {error}");
                return false;
            }
        };
        let key_extras = match decode_key_extras(&profile.snapshot.extras) {
            Ok(extras) => extras,
            Err(error) => {
                self.status = format!("El perfil tiene acciones inválidas: {error}");
                return false;
            }
        };
        let lcd_profile = match decode_lcd_profile(&profile.snapshot.screen) {
            Ok(profile) => profile,
            Err(error) => {
                self.status = format!("El perfil LCD está dañado: {error}");
                return false;
            }
        };
        let Some(keyboard) = decode_keyboard_settings(&profile.snapshot.keyboard) else {
            self.status = "El perfil tiene ajustes de teclado inválidos.".to_owned();
            return false;
        };
        if let Err(error) = restore_profile_configs(&profile.snapshot) {
            self.status = error;
            return false;
        }

        self.bindings = bindings;
        self.saved_bindings = self.bindings;
        self.app_targets = app_targets;
        self.saved_app_targets = self.app_targets.clone();
        self.key_extras = key_extras;
        self.saved_key_extras = self.key_extras.clone();
        self.bindings_dirty = false;
        let _ = self.commands.send(WorkerCommand::SetSKeyColors(
            self.s_key_colors(),
            self.preferences.lcd_nav_colors,
        ));
        self.lcd_pages = lcd_profile.pages.clone();
        self.saved_lcd_profile = lcd_profile;
        self.lcd_page = 0;
        self.lcd_selected_widget = None;
        self.lcd_canvas_gesture = None;
        self.lcd_rotate = self.saved_lcd_profile.rotate;
        self.lcd_rotate_secs = self.saved_lcd_profile.rotate_secs;
        self.lcd_rotate_custom_open = rotate_is_custom(self.lcd_rotate_secs);
        self.next_page_rotate =
            Instant::now() + Duration::from_secs(u64::from(self.lcd_rotate_secs));
        self.lcd_profile_configured = true;
        self.lcd_profile_dirty = false;
        self.sync_lcd_color_fields();
        self.invalidate_background();
        self.gif_frames.clear();
        self.gif_playing = false;
        self.bmp_preview = None;
        self.preview_dirty = true;
        self.keyboard_color = keyboard.color;
        self.keyboard_second = keyboard.second;
        self.keyboard_mode = keyboard.mode;
        self.keyboard_brightness = keyboard.brightness;
        self.keyboard_speed = keyboard.speed;
        self.keyboard_direction = keyboard.direction;
        self.keyboard_effect_group = keyboard_effect(keyboard.mode).group;
        self.keyboard_preview_phase = None;
        self.keyboard_color_configured = true;
        self.keyboard_change_due = None;
        self.next_keyboard_retry =
            (!self.keyboard_ready).then(|| Instant::now() + KEYBOARD_RETRY_INTERVAL);
        self.keyboard_presses = [None; KEYBOARD_LED_COUNT];
        self.keyboard_reactive_active = false;
        self.keyboard_effect_start = Instant::now();
        self.next_keyboard_tick = Instant::now();
        self.keyboard_frame = keyboard_frame_colors(&keyboard, 0.0, &self.keyboard_presses);
        if self.keyboard_ready {
            let _ = self.commands.send(WorkerCommand::SetKeyboardColors(
                self.keyboard_frame.clone(),
            ));
        }
        // Enfriamiento no forma parte de los perfiles: aplicar uno restaura el plan de energía.
        self.stop_managed();
        let mut mode_error = None;
        if let Some(value) = profile.snapshot.mode
            && let Some(mode) = mode_from_value(value)
        {
            match apply_performance_mode(mode) {
                Ok(()) => {
                    self.mode = Some(mode);
                    self.refresh_mode_indicators();
                }
                Err(error) => mode_error = Some(error.to_string()),
            }
        }
        self.active_profile_id = id;
        self.selected_profile_id = id;
        self.lcd_rotation_paused = false;
        self.reset_rotation_timer();
        self.reapply_lcd_profile();
        self.status_hold_until = mode_error
            .is_some()
            .then(|| Instant::now() + STATUS_WARNING_HOLD);
        self.status = if let Some(error) = mode_error {
            format!(
                "Perfil {} aplicado parcialmente; no se pudo cambiar el modo: {error}.",
                profile.name
            )
        } else {
            format!("Perfil {} aplicado.", profile.name)
        };
        true
    }

    pub(super) fn profile_summary(&self, profile: &crate::profiles::UserProfile) -> ProfileSummary {
        let language = self.preferences.language;
        let mode = profile.snapshot.mode.and_then(mode_from_value);
        let keyboard = decode_keyboard_settings(&profile.snapshot.keyboard)
            .map(|settings| Self::keyboard_profile_label(&settings, language))
            .unwrap_or_else(|| language.tr("No disponible").into_owned());
        let lcd = decode_lcd_profile(&profile.snapshot.screen)
            .map(|profile| Self::lcd_profile_summary(&profile, language))
            .unwrap_or_else(|_| language.tr("No disponible").into_owned());
        let keys = decode_key_bindings(&profile.snapshot.keys)
            .map(|bindings| Self::configured_keys_label(&bindings, language))
            .unwrap_or_else(|_| language.tr("No disponible").into_owned());
        ProfileSummary {
            mode: mode.map_or_else(
                || language.tr("Actual").into_owned(),
                |mode| language.tr(mode_name(mode)).into_owned(),
            ),
            keyboard,
            lcd,
            keys,
        }
    }

    pub(super) fn keyboard_profile_label(
        settings: &KeyboardSettings,
        language: Language,
    ) -> String {
        format!(
            "{} · #{:02X}{:02X}{:02X} · {} %",
            language.tr(keyboard_mode_name(settings.mode)),
            settings.color[0],
            settings.color[1],
            settings.color[2],
            settings.brightness
        )
    }

    pub(super) fn lcd_profile_summary(profile: &LcdProfile, language: Language) -> String {
        let Some(page) = profile.pages.first() else {
            return language.tr("Sin páginas").into_owned();
        };
        let names = page
            .widgets
            .iter()
            .take(3)
            .map(|widget| language.tr(widget_name(widget.kind)).into_owned())
            .collect::<Vec<_>>()
            .join(" + ");
        let label = if names.is_empty() {
            if page.image_path.trim().is_empty() {
                language.tr("Color sólido").into_owned()
            } else {
                language.tr("Imagen").into_owned()
            }
        } else {
            names
        };
        if profile.pages.len() > 1 {
            let count = profile.pages.len().to_string();
            language.tr_args("{} · {} páginas", &[&label, &count])
        } else {
            label
        }
    }

    pub(super) fn configured_keys_label(
        bindings: &[KeyBinding; KEY_COUNT],
        language: Language,
    ) -> String {
        let configured = bindings
            .iter()
            .filter(|binding| binding.action != 0)
            .count();
        language.tr_args(
            "{} de {} configuradas",
            &[&configured.to_string(), &KEY_COUNT.to_string()],
        )
    }

    pub(super) fn profile_preview_texture(
        &mut self,
        context: &egui::Context,
        profile_id: u32,
    ) -> Option<egui::TextureHandle> {
        if self.profile_preview_id == profile_id
            && let Some(texture) = &self.profile_preview_texture
        {
            return Some(texture.clone());
        }
        let profile = self.profile_store.get(profile_id)?.clone();
        let lcd_profile = decode_lcd_profile(&profile.snapshot.screen).ok()?;
        let page = lcd_profile.pages.first()?;
        let background = if page.image_path.trim().is_empty() {
            None
        } else {
            image_file_to_bmp(&page.image_path).ok()
        };
        let widget_context = WidgetContext {
            temperature: self.temperature,
            mode: profile
                .snapshot
                .mode
                .and_then(mode_from_value)
                .or(self.mode),
            // Los perfiles guardan modos del EC; los modos administrados no forman parte de ellos.
            managed: None,
            connected: self.connected,
            history: &self.sensor_history,
        };
        let frame = if let Some(background) = background {
            page_frame_over_bmp(page, &background, &widget_context)
        } else {
            page_frame_bmp(page, &widget_context)
        };
        let image = bmp_color_image(&frame).ok()?;
        let texture = context.load_texture(
            format!("voyager-profile-preview-{profile_id}"),
            image,
            egui::TextureOptions::NEAREST,
        );
        self.profile_preview_texture = Some(texture.clone());
        self.profile_preview_id = profile_id;
        Some(texture)
    }

    pub(super) fn draw_profile_snapshot_card(
        &self,
        ui: &mut egui::Ui,
        mode: &str,
        keyboard: &str,
        lcd: &str,
        keys: &str,
    ) {
        egui::Frame::new()
            .fill(console())
            .corner_radius(8_u8)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(rich_text("Estado guardado").size(11.0).color(muted()));
                ui.add_space(6.0);
                for (label, value) in [
                    ("Modo térmico", mode),
                    ("Teclado", keyboard),
                    ("Pantalla", lcd),
                    ("Teclas S", keys),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(rich_text(label).size(11.0).color(muted()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                plain_text(self.tr_text(value))
                                    .size(11.0)
                                    .color(text())
                                    .line_height(Some(15.0)),
                            );
                        });
                    });
                    ui.add_space(4.0);
                }
            });
    }

    pub(super) fn draw_profile_baseline_card(&self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(console())
            .corner_radius(8_u8)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        rich_text("Empezará desde cero")
                            .size(13.0)
                            .color(text())
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(rich_text("Valores de fábrica").size(11.0).color(muted()));
                    });
                });
                ui.label(
                    rich_text("No copia tus ajustes actuales.")
                        .size(11.5)
                        .color(muted()),
                );
                ui.add_space(8.0);
                let language = self.preferences.language;
                let keyboard = Self::keyboard_profile_label(&KeyboardSettings::default(), language);
                let lcd = Self::lcd_profile_summary(&LcdProfile::default(), language);
                let keys =
                    Self::configured_keys_label(&[KeyBinding::default(); KEY_COUNT], language);
                for (label, value) in [
                    ("Modo térmico", "Sin cambiar"),
                    ("Teclado", keyboard.as_str()),
                    ("Pantalla", lcd.as_str()),
                    ("Teclas S", keys.as_str()),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(rich_text(label).size(11.0).color(muted()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                plain_text(self.tr_text(value))
                                    .size(11.0)
                                    .color(text())
                                    .line_height(Some(15.0)),
                            );
                        });
                    });
                    ui.add_space(4.0);
                }
            });
    }

    pub(super) fn draw_profile_panel(&mut self, context: &egui::Context) {
        if self.draft_transition.is_none()
            && self.profile_panel_open
            && context.input(|input| input.key_pressed(egui::Key::Escape))
        {
            self.close_profile_panel();
        }
        let open = self.profile_panel_open;
        let animated = context.animate_value_with_time(
            egui::Id::new("voyager_profile_panel_animation"),
            if open { 1.0 } else { 0.0 },
            if open { 0.17 } else { 0.14 },
        );
        let progress = if open {
            egui::emath::easing::cubic_out(animated)
        } else {
            animated
        };
        if !open && progress <= 0.0 {
            self.profile_search.clear();
            return;
        }
        let screen = context.content_rect();
        let width = 405.0_f32.min(screen.width());
        let height = screen.height();
        let slide = (1.0 - progress) * 12.0;
        let area = egui::Area::new(egui::Id::new("voyager_profile_drawer"))
            .fixed_pos([screen.right() - width + slide, screen.top()])
            .constrain(false)
            .default_size(Vec2::new(width, height))
            .order(egui::Order::Foreground)
            .interactable(true);
        let response = egui::Modal::new(egui::Id::new("voyager_profile_modal"))
            .backdrop_color(Color32::from_black_alpha((110.0 * progress) as u8))
            .area(area)
            .frame(
                egui::Frame::new()
                    .fill(panel())
                    .stroke(egui::Stroke::new(1.0, line()))
                    .corner_radius(10_u8)
                    .inner_margin(16.0)
                    .multiply_with_opacity(progress),
            )
            .show(context, |ui| {
                ui.multiply_opacity(progress);
                if !self.profile_panel_open {
                    ui.style_mut().visuals.disabled_alpha = 1.0;
                    ui.disable();
                }
                ui.set_width((width - 32.0).max(0.0));
                ui.set_height((height - 32.0).max(0.0));
                ui.horizontal(|ui| {
                    ui.label(estado_heading("Perfiles"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_text_button(ui, rich_text("×").size(16.0)).clicked() {
                            self.close_profile_panel();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    for (label, view) in [
                        ("Cambiar", ProfilePanelView::Switch),
                        ("Administrar", ProfilePanelView::Manage),
                        ("Nuevo", ProfilePanelView::New),
                    ] {
                        if ui
                            .add(
                                egui::Button::new(rich_text(label))
                                    .selected(self.profile_panel_view == view)
                                    .min_size(egui::vec2(88.0, 30.0)),
                            )
                            .clicked()
                            && self.profile_panel_view != view
                        {
                            if view == ProfilePanelView::Manage
                                && self.profile_store.get(self.selected_profile_id).is_none()
                            {
                                self.selected_profile_id = self.active_profile_id;
                            }
                            self.open_profile_panel(view);
                        }
                    }
                });
                ui.separator();
                match self.profile_panel_view {
                    ProfilePanelView::Switch => self.draw_profile_switch(ui),
                    ProfilePanelView::Manage => self.draw_profile_manage(ui),
                    ProfilePanelView::New => self.draw_profile_new(ui),
                }
            });
        if self.draft_transition.is_none()
            && self.profile_panel_open
            && response.backdrop_response.clicked()
        {
            self.close_profile_panel();
        }
    }

    pub(super) fn draw_profile_switch(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.profile_search)
                .hint_text(tr_text("Buscar perfil"))
                .desired_width(ui.available_width()),
        );
        ui.add_space(8.0);
        let query = self.profile_search.trim().to_lowercase();
        egui::ScrollArea::vertical()
            .max_height(216.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let profiles = self.profile_store.profiles.clone();
                for profile in profiles {
                    if !profile_matches_search(&profile.name, &query) {
                        continue;
                    }
                    let selected = self.selected_profile_id == profile.id;
                    let active = self.active_profile_id == profile.id;
                    let summary = self.profile_summary(&profile);
                    let initial = profile
                        .name
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_uppercase()
                        .collect::<String>();
                    let row_width = ui.available_width();
                    let row_id = ui.id().with(("profile_row", profile.id));
                    let selection =
                        egui::emath::easing::quadratic_out(ui.ctx().animate_value_with_time(
                            row_id.with("selected"),
                            if selected { 1.0 } else { 0.0 },
                            0.14,
                        ));
                    let row = egui::Frame::new()
                        .fill(Color32::TRANSPARENT.lerp_to_gamma(selected_row(), selection))
                        .stroke(egui::Stroke::new(
                            1.0,
                            Color32::TRANSPARENT.lerp_to_gamma(ACCENT, selection),
                        ))
                        .corner_radius(8_u8)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.set_width((row_width - 18.0).max(0.0));
                            ui.horizontal(|ui| {
                                let (avatar, _) =
                                    ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                                ui.painter().circle_filled(
                                    avatar.center(),
                                    15.0,
                                    selected_row().gamma_multiply(0.55),
                                );
                                ui.painter().circle_stroke(
                                    avatar.center(),
                                    15.0,
                                    egui::Stroke::new(1.0, line()),
                                );
                                ui.painter().text(
                                    avatar.center(),
                                    egui::Align2::CENTER_CENTER,
                                    &initial,
                                    egui::FontId::proportional(12.0),
                                    text(),
                                );
                                ui.vertical(|ui| {
                                    ui.label(
                                        profile_name_text(&profile.name).size(12.5).color(text()),
                                    );
                                    let mut detail = summary.mode.clone();
                                    if active {
                                        detail.push_str(&format!(" · {}", tr_text("En uso")));
                                    }
                                    if self.preferences.startup_profile_id == profile.id {
                                        detail.push_str(&format!(
                                            " · {}",
                                            tr_text("Perfil de inicio")
                                        ));
                                    }
                                    ui.label(rich_text(detail).size(10.5).color(muted()));
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            rich_text(if active { "•" } else { "›" })
                                                .size(13.0)
                                                .color(if active {
                                                    accent_text()
                                                } else {
                                                    muted()
                                                }),
                                        );
                                    },
                                );
                            });
                        });
                    if ui
                        .interact(row.response.rect, row_id, egui::Sense::click())
                        .clicked()
                    {
                        if self.selected_profile_id != profile.id {
                            self.profile_preview_changed_at = Some(Instant::now());
                        }
                        self.selected_profile_id = profile.id;
                        self.profile_name = profile.name.clone();
                        self.profile_delete_confirm = false;
                    }
                    ui.add_space(3.0);
                }
            });
        ui.add_space(8.0);
        let Some(profile) = self.profile_store.get(self.selected_profile_id).cloned() else {
            ui.label(rich_text("No hay un perfil seleccionado.").color(muted()));
            return;
        };
        let summary = self.profile_summary(&profile);
        let texture = self.profile_preview_texture(ui.ctx(), profile.id);
        let preview_opacity = self.profile_preview_changed_at.map_or(1.0, |changed_at| {
            let elapsed = changed_at.elapsed().as_secs_f32();
            if elapsed >= 0.15 {
                1.0
            } else {
                ui.ctx().request_repaint();
                0.25 + 0.75 * egui::emath::easing::quadratic_out(elapsed / 0.15)
            }
        });
        egui::Frame::new()
            .fill(console())
            .stroke(egui::Stroke::new(1.0, line()))
            .corner_radius(9_u8)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(rich_text("Vista previa").size(11.0).color(muted()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_text_button(
                            ui,
                            rich_text("Editar").size(11.5).color(accent_text()),
                        )
                        .clicked()
                        {
                            self.open_profile_panel(ProfilePanelView::Manage);
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    ui.multiply_opacity(preview_opacity);
                    let preview_size = Vec2::new(116.0, 58.0);
                    let (preview, _) = ui.allocate_exact_size(preview_size, egui::Sense::hover());
                    ui.painter().rect_filled(preview, 4.0, Color32::BLACK);
                    ui.painter().rect_stroke(
                        preview,
                        4.0,
                        egui::Stroke::new(1.0, line()),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(texture) = texture {
                        ui.painter().image(
                            texture.id(),
                            preview.shrink(2.0),
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().text(
                            preview.center(),
                            egui::Align2::CENTER_CENTER,
                            "LCD",
                            egui::FontId::proportional(11.0),
                            muted(),
                        );
                    }
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(
                            profile_name_text(&profile.name)
                                .size(12.5)
                                .color(text())
                                .strong(),
                        );
                        ui.label(
                            rich_text(format!("Modo {}", summary.mode.to_lowercase()))
                                .size(11.0)
                                .color(muted()),
                        );
                        ui.label(rich_text(&summary.keyboard).size(11.0).color(muted()));
                        ui.label(rich_text(&summary.lcd).size(11.0).color(muted()));
                        ui.label(rich_text(&summary.keys).size(11.0).color(muted()));
                    });
                });
                ui.add_space(12.0);
                let in_use = self.active_profile_id == profile.id;
                let apply_label = if in_use {
                    "Perfil en uso".to_owned()
                } else {
                    format!("Aplicar {}", profile.name)
                };
                let apply_button = egui::Button::new(rich_text(apply_label).color(if in_use {
                    muted()
                } else {
                    Color32::from_rgb(11, 14, 18)
                }))
                .fill(if in_use { panel_alt() } else { ACCENT })
                .min_size(egui::vec2(ui.available_width(), 38.0));
                if ui.add_enabled(!in_use, apply_button).clicked() {
                    self.request_draft_transition(
                        DraftTransition::ApplyProfile(profile.id),
                        ui.ctx(),
                    );
                }
            });
    }

    pub(super) fn draw_profile_manage(&mut self, ui: &mut egui::Ui) {
        let Some(profile) = self.profile_store.get(self.selected_profile_id).cloned() else {
            ui.label(rich_text("No hay un perfil seleccionado.").color(muted()));
            if ui.button(rich_text("Volver")).clicked() {
                self.open_profile_panel(ProfilePanelView::Switch);
            }
            return;
        };
        let summary = self.profile_summary(&profile);
        let initial = profile
            .name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .collect::<String>();
        egui::Frame::new()
            .fill(console())
            .corner_radius(8_u8)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (avatar, _) =
                        ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
                    ui.painter().circle_filled(
                        avatar.center(),
                        19.0,
                        selected_row().gamma_multiply(0.55),
                    );
                    ui.painter().circle_stroke(
                        avatar.center(),
                        19.0,
                        egui::Stroke::new(1.0, line()),
                    );
                    ui.painter().text(
                        avatar.center(),
                        egui::Align2::CENTER_CENTER,
                        &initial,
                        egui::FontId::proportional(13.0),
                        text(),
                    );
                    ui.vertical(|ui| {
                        ui.label(rich_text("Perfil seleccionado").size(11.0).color(muted()));
                        ui.label(
                            profile_name_text(&profile.name)
                                .size(12.5)
                                .color(text())
                                .strong(),
                        );
                    });
                });
            });
        ui.label(rich_text("Nombre").size(11.5).color(muted()));
        ui.add(
            egui::TextEdit::singleline(&mut self.profile_name)
                .desired_width(ui.available_width())
                .char_limit(48),
        );
        self.draw_profile_snapshot_card(
            ui,
            &summary.mode,
            &summary.keyboard,
            &summary.lcd,
            &summary.keys,
        );
        let mut startup = self.preferences.startup_profile_id == profile.id;
        if ui
            .add(egui::Checkbox::new(
                &mut startup,
                rich_text("Aplicar al iniciar").size(12.5),
            ))
            .changed()
        {
            self.choose_startup_profile(if startup { profile.id } else { 0 });
        }
        ui.label(
            rich_text("Este perfil se cargará al abrir Voyager Control.")
                .size(11.0)
                .color(muted()),
        );
        if self.profile_delete_confirm {
            ui.horizontal(|ui| {
                ui.label(
                    rich_text("¿Eliminar este perfil?")
                        .size(11.5)
                        .color(error_text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(rich_text("Eliminar")).small().fill(BAD))
                        .clicked()
                    {
                        self.remove_selected_profile();
                    }
                    if ui.button(rich_text("Cancelar")).clicked() {
                        self.profile_delete_confirm = false;
                    }
                });
            });
        } else if ui
            .add_enabled(
                self.profile_store.profiles.len() > 1,
                egui::Button::new(rich_text("Eliminar perfil").size(11.5).color(error_text()))
                    .frame(false),
            )
            .clicked()
        {
            self.profile_delete_confirm = true;
        }
        ui.add_space((ui.available_height() - 40.0).max(0.0));
        ui.horizontal(|ui| {
            if ui.button(rich_text("Volver")).clicked() {
                self.open_profile_panel(ProfilePanelView::Switch);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            rich_text("Actualizar perfil").color(Color32::from_rgb(11, 14, 18)),
                        )
                        .fill(ACCENT),
                    )
                    .clicked()
                {
                    self.update_selected_profile();
                }
            });
        });
    }

    pub(super) fn draw_profile_new(&mut self, ui: &mut egui::Ui) {
        ui.label(rich_text("Nombre").size(11.5).color(muted()));
        ui.add(
            egui::TextEdit::singleline(&mut self.profile_name)
                .desired_width(ui.available_width())
                .char_limit(48),
        );
        ui.add_space(12.0);
        self.draw_profile_baseline_card(ui);
        ui.add_space(8.0);
        ui.label(
            rich_text("La configuración actual se guarda completa y queda como perfil de inicio.")
                .size(11.0)
                .color(muted())
                .line_height(Some(16.0)),
        );
        ui.add_space((ui.available_height() - 40.0).max(0.0));
        ui.horizontal(|ui| {
            if ui.button(rich_text("Cancelar")).clicked() {
                self.open_profile_panel(ProfilePanelView::Switch);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            rich_text("Guardar y crear").color(Color32::from_rgb(11, 14, 18)),
                        )
                        .fill(ACCENT),
                    )
                    .clicked()
                {
                    self.add_profile();
                }
            });
        });
    }
}
