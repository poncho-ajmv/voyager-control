//! Sección Pantalla: editor de páginas y widgets de la LCD.

use super::*;

impl VoyagerApp {
    pub(super) fn draw_lcd(&mut self, ui: &mut egui::Ui) {
        let mut restore_display = false;
        ui.horizontal(|ui| {
            page_title(ui, "Pantalla central", "LCD de 160 × 80 píxeles");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.draw_profile_button(ui);
                if ui
                    .add_enabled(
                        self.lcd_profile_dirty,
                        egui::Button::new(
                            rich_text("Guardar en la LCD")
                                .size(11.5)
                                .color(Color32::from_rgb(11, 14, 18)),
                        )
                        .fill(ACCENT),
                    )
                    .clicked()
                {
                    self.save_current_lcd_profile();
                }
                if ui
                    .add_enabled(
                        self.lcd_profile_dirty,
                        egui::Button::new(rich_text("Descartar")),
                    )
                    .clicked()
                {
                    self.discard_lcd_profile_changes();
                }
                let (label, color) = if self.lcd_profile_dirty {
                    ("Cambios pendientes", accent_text())
                } else {
                    ("Guardado", muted())
                };
                ui.label(rich_text(label).size(11.0).color(color));
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.0, color);
            });
        });
        ui.add_space(14.0);
        ui.horizontal_top(|ui| {
            let available = ui.available_width();
            let film_width = (available * 0.13).clamp(106.0, 168.0);
            let inspector_width = (available * 0.22).clamp(248.0, 284.0);
            let gap = 12.0;
            let stage_width = available - film_width - inspector_width - 2.0 * gap;
            let compact = ui.ctx().content_rect().height() < 790.0;
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                egui::vec2(film_width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    lcd_editor_panel(ui, film_width, |ui| self.draw_lcd_filmstrip(ui));
                    self.draw_lcd_size_panel(ui, film_width);
                },
            );
            restore_display =
                lcd_editor_panel(ui, stage_width, |ui| self.draw_lcd_stage(ui, compact));
            lcd_editor_panel(ui, inspector_width, |ui| {
                ui.horizontal(|ui| {
                    let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                    for (label, background) in [("Widgets", false), ("Fondo", true)] {
                        if ui
                            .add_sized(
                                [half, 30.0],
                                lcd_widget_choice(
                                    rich_text(label).strong(),
                                    self.lcd_background_tab == background,
                                ),
                            )
                            .clicked()
                        {
                            self.lcd_background_tab = background;
                        }
                    }
                });
                ui.add_space(8.0);
                if self.lcd_background_tab {
                    self.draw_lcd_background(ui);
                } else {
                    ui.spacing_mut().item_spacing.y = if compact || available < 1000.0 {
                        4.0
                    } else {
                        7.0
                    };
                    self.draw_lcd_ajustes(ui);
                    ui.add_space(if compact { 6.0 } else { 10.0 });
                    self.draw_lcd_inspector(ui);
                }
            });
        });
        if restore_display {
            self.lcd_pages = vec![LcdPage::default()];
            self.lcd_page = 0;
            self.lcd_selected_widget = None;
            self.lcd_rotate = false;
            self.lcd_rotate_secs = LcdProfile::default().rotate_secs;
            self.lcd_rotate_custom_open = false;
            self.next_page_rotate =
                Instant::now() + Duration::from_secs(u64::from(self.lcd_rotate_secs));
            self.sync_lcd_color_fields();
            self.invalidate_background();
            self.gif_frames.clear();
            self.gif_playing = false;
            self.gif_preview = None;
            self.gif_preview_frame = None;
            self.lcd_thumbnails.clear();
            self.lcd_thumbnail_media.clear();
            self.bmp_preview = None;
            self.preview_dirty = true;
            self.lcd_test_until = None;
            if self.send_lcd_command(WorkerCommand::RestoreFirmwareDisplay) {
                self.status = "Devolviendo la LCD al control predeterminado del equipo…".to_owned();
            } else {
                self.status = "La conexión con la barra no está activa.".to_owned();
            }
        }
        self.lcd_profile_dirty = self.current_lcd_profile() != self.saved_lcd_profile;
    }

    pub(super) fn draw_lcd_size_panel(&mut self, ui: &mut egui::Ui, width: f32) {
        if self.lcd_background_tab {
            return;
        }
        let Some(widget) = self
            .lcd_selected_widget
            .and_then(|index| self.lcd_pages[self.lcd_page].widgets.get_mut(index))
        else {
            return;
        };
        ui.add_space(1.0);
        let changed = lcd_editor_panel(ui, width, |ui| {
            ui.label(rich_text("Tamaño").size(15.0).family(heading_family()));
            ui.add(
                egui::Label::new(
                    rich_text(widget_name(widget.kind))
                        .size(11.0)
                        .color(muted()),
                )
                .truncate(),
            );
            let changed = lcd_widget_size_fields(ui, widget);
            ui.separator();
            let label = if matches!(widget.kind, 15..=26) {
                "Cabecera"
            } else {
                "Escala proporcional"
            };
            ui.label(rich_text(label).size(11.0).color(muted()));
            lcd_widget_size(ui, widget) || changed
        });
        if changed {
            self.preview_dirty = true;
            self.next_widget_refresh = Instant::now();
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn draw_lcd_filmstrip(&mut self, ui: &mut egui::Ui) {
        let page_count = self.lcd_pages.len();
        if self.lcd_thumbnails.len() != page_count
            || Instant::now() >= self.next_lcd_thumbnail_refresh
        {
            self.refresh_lcd_thumbnails(ui.ctx());
        }
        let mut goto_page = None;
        let mut add_page = false;
        let mut duplicate_page = false;
        let mut delete_page = false;
        let mut move_page = 0_i32;
        let mut reorder_page = None;

        ui.horizontal(|ui| {
            ui.label(rich_text("Páginas").size(17.0).family(heading_family()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    plain_text(format!("{page_count}/{LCD_MAX_PAGES}"))
                        .size(11.0)
                        .color(muted()),
                );
            });
        });
        ui.label(
            rich_text(tr_text("Arrastrá para ordenar"))
                .size(10.0)
                .color(muted()),
        );
        ui.add_space(6.0);
        // Keep the page controls and widget size within reach when all eight pages are populated.
        let has_size_panel = !self.lcd_background_tab && self.lcd_selected_widget.is_some();
        let (reserved, minimum) = if has_size_panel {
            (684.0, 86.0)
        } else {
            (568.0, 108.0)
        };
        let thumbnails_height = (ui.ctx().content_rect().height() - reserved).max(minimum);
        egui::ScrollArea::vertical()
            .id_salt("lcd-page-thumbnails")
            .max_height(thumbnails_height)
            .min_scrolled_height(thumbnails_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for index in 0..page_count {
                    let width = ui.available_width();
                    let size = egui::vec2(width, width / 2.0);
                    let (rect, response) =
                        ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                    let selected = index == self.lcd_page;
                    let page = &self.lcd_pages[index];
                    let painter = ui.painter();
                    if let Some(texture) = self
                        .lcd_thumbnails
                        .get(index)
                        .and_then(|item| item.as_ref())
                    {
                        painter.image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        painter.rect_filled(
                            rect,
                            3.0,
                            Color32::from_rgb(page.color[0], page.color[1], page.color[2]),
                        );
                    }
                    painter.rect_stroke(
                        rect,
                        3.0,
                        egui::Stroke::new(
                            1.0,
                            if selected {
                                ACCENT
                            } else {
                                line().gamma_multiply(0.7)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let badge = egui::Rect::from_min_size(
                        rect.left_bottom() + egui::vec2(3.0, -14.0),
                        egui::vec2(17.0, 11.0),
                    );
                    painter.rect_filled(badge, 2.0, bg());
                    painter.text(
                        badge.center(),
                        egui::Align2::CENTER_CENTER,
                        (index + 1).to_string(),
                        egui::FontId::new(9.0, heading_family()),
                        if selected { ACCENT } else { muted() },
                    );
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    response.dnd_set_drag_payload(index);
                    if response.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    }
                    if response.clicked() && index != self.lcd_page {
                        goto_page = Some(index);
                    }
                    ui.add_space(5.0);
                    let hovered_page = response.dnd_hover_payload::<usize>();
                    if hovered_page.is_some() {
                        let rect = response.rect.expand(2.0);
                        ui.painter().rect_stroke(
                            rect,
                            3.0,
                            egui::Stroke::new(2.0, ACCENT),
                            egui::StrokeKind::Outside,
                        );
                        if ui.input(|input| input.pointer.any_released())
                            && let Some(source) = hovered_page
                            && *source != index
                        {
                            reorder_page = Some((*source, index));
                        }
                    }
                }
            });
        ui.add_space(4.0);
        let width = ui.available_width();
        if ui
            .add_enabled(
                page_count < LCD_MAX_PAGES,
                egui::Button::new(rich_text("+ Página").color(accent_text()))
                    .fill(Color32::TRANSPARENT)
                    .stroke(egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.6)))
                    .min_size(egui::vec2(width, 24.0)),
            )
            .on_hover_text(tr_text("Agrega una página en blanco después de esta"))
            .clicked()
        {
            add_page = true;
        }
        if ui
            .add_enabled(
                page_count < LCD_MAX_PAGES,
                egui::Button::new(rich_text("Duplicar")),
            )
            .on_hover_text(tr_text("Copia esta página con sus widgets"))
            .clicked()
        {
            duplicate_page = true;
        }
        if ui
            .add_enabled(
                page_count > 1,
                egui::Button::new(rich_text("Eliminar").color(error_text())),
            )
            .on_hover_text(tr_text("Quita esta página"))
            .clicked()
        {
            delete_page = true;
        }
        let left_color = Color32::from_rgb(
            self.preferences.lcd_nav_colors[0][0],
            self.preferences.lcd_nav_colors[0][1],
            self.preferences.lcd_nav_colors[0][2],
        );
        let right_color = Color32::from_rgb(
            self.preferences.lcd_nav_colors[1][0],
            self.preferences.lcd_nav_colors[1][1],
            self.preferences.lcd_nav_colors[1][2],
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
            if ui
                .add_enabled(
                    self.lcd_page > 0,
                    egui::Button::new(rich_text("←").color(text_color_on(left_color)))
                        .fill(left_color)
                        .stroke(egui::Stroke::new(1.0, line()))
                        .min_size(egui::vec2(half, 22.0)),
                )
                .on_hover_text(tr_text("Mueve esta página un lugar a la izquierda"))
                .clicked()
            {
                move_page = -1;
            }
            if ui
                .add_enabled(
                    self.lcd_page + 1 < page_count,
                    egui::Button::new(rich_text("→").color(text_color_on(right_color)))
                        .fill(right_color)
                        .stroke(egui::Stroke::new(1.0, line()))
                        .min_size(egui::vec2(half, 22.0)),
                )
                .on_hover_text(tr_text("Mueve esta página un lugar a la derecha"))
                .clicked()
            {
                move_page = 1;
            }
        });
        if let Some(index) = goto_page {
            self.select_page(index, true);
            self.lcd_selected_widget = (!self.active_page().widgets.is_empty()).then_some(0);
        }
        if add_page {
            self.add_lcd_page(false);
        }
        if duplicate_page {
            self.add_lcd_page(true);
        }
        if delete_page {
            self.delete_lcd_page();
        }
        if move_page != 0 {
            self.move_lcd_page(move_page);
        }
        if let Some((source, target)) = reorder_page {
            self.reorder_lcd_page(source, target);
        }
    }

    pub(super) fn reorder_lcd_page(&mut self, source: usize, target: usize) {
        move_lcd_page_to(&mut self.lcd_pages, &mut self.lcd_page, source, target);
        self.lcd_selected_widget = None;
        self.lcd_canvas_gesture = None;
        self.reload_active_page_media();
        self.preview_dirty = true;
        self.lcd_thumbnails.clear();
        self.lcd_thumbnail_media.clear();
        self.next_lcd_thumbnail_refresh = Instant::now();
        self.status = "Orden de páginas actualizado; guardá el perfil LCD.".to_owned();
    }

    pub(super) fn add_lcd_page(&mut self, duplicate: bool) {
        if self.lcd_pages.len() >= LCD_MAX_PAGES {
            self.status = format!("El perfil admite hasta {LCD_MAX_PAGES} páginas.");
            return;
        }
        let page = if duplicate {
            self.active_page().clone()
        } else {
            LcdPage {
                color: self.active_page().color,
                image_path: String::new(),
                widgets: Vec::new(),
            }
        };
        let inserted = self.lcd_page + 1;
        self.lcd_pages.insert(inserted, page);
        self.select_page(inserted, false);
        self.status = if duplicate {
            "Página duplicada; guardá el perfil LCD para confirmarla.".to_owned()
        } else {
            "Página nueva; agregá widgets y guardá el perfil LCD.".to_owned()
        };
    }

    pub(super) fn delete_lcd_page(&mut self) {
        if self.lcd_pages.len() <= 1 {
            return;
        }
        self.lcd_pages.remove(self.lcd_page);
        let index = self.lcd_page.min(self.lcd_pages.len() - 1);
        self.select_page(index, false);
        self.status = "Página eliminada; guardá el perfil LCD para confirmar.".to_owned();
    }

    pub(super) fn move_lcd_page(&mut self, delta: i32) {
        let target = self.lcd_page as i32 + delta;
        if target < 0 || target as usize >= self.lcd_pages.len() {
            return;
        }
        let source = self.lcd_page;
        let target = target as usize;
        move_lcd_page_to(&mut self.lcd_pages, &mut self.lcd_page, source, target);
        self.select_page(target, false);
        self.status = "Orden de páginas actualizado; guardá el perfil LCD.".to_owned();
    }

    pub(super) fn draw_lcd_stage(&mut self, ui: &mut egui::Ui, compact: bool) -> bool {
        ui.spacing_mut().item_spacing.y = 5.0;
        let mut restore_display = false;
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    rich_text("Vista previa")
                        .size(17.0)
                        .family(heading_family()),
                );

                ui.label(
                    plain_text(self.preferences.language.tr_args(
                        "Página {} de {}",
                        &[
                            &format!("{}", self.lcd_page + 1),
                            &format!("{}", self.lcd_pages.len()),
                        ],
                    ))
                    .size(11.5)
                    .color(muted()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                restore_display = self.draw_lcd_quiet_actions(ui);
                if ui
                    .add(
                        egui::Button::new(rich_text("Vista limpia"))
                            .selected(self.lcd_clean_preview),
                    )
                    .clicked()
                {
                    self.lcd_clean_preview = !self.lcd_clean_preview;
                }
                if ui
                    .add_enabled(
                        !self.lcd_clean_preview,
                        egui::Button::new(rich_text("Guías")).selected(self.lcd_preview_guides),
                    )
                    .on_hover_text(tr_text("Mostrar los ejes de la LCD"))
                    .clicked()
                {
                    self.lcd_preview_guides = !self.lcd_preview_guides;
                }
            });
        });
        ui.add_space(8.0);
        let clean = self.lcd_clean_preview || self.lcd_background_tab;
        let bezel_padding = 6.0;
        let available = ui.available_width();
        let height = ui.ctx().content_rect().height();
        let max_width = ((height - 563.0) * 2.0).clamp(300.0, 672.0);
        let margin = if compact { 9.0 } else { 16.0 };
        let width = (available - margin * 2.0).clamp(1.0, max_width);
        let preview_size = Vec2::new(width, width / 2.0);
        let (workbench, _) = ui.allocate_exact_size(
            Vec2::new(available, preview_size.y + margin * 2.0),
            egui::Sense::hover(),
        );
        let rect = egui::Rect::from_center_size(workbench.center(), preview_size);
        let bezel = rect.expand(bezel_padding);
        let mut guides = [None; 2];
        if !clean {
            guides = self.handle_lcd_drag(ui, rect);
        }
        if self.lcd_test_until.is_none() && (self.preview_dirty || self.bmp_preview.is_none()) {
            let frame = self.compose_active_frame();
            if let Err(error) = self.set_bmp_preview(ui.ctx(), &frame) {
                self.status = error;
            }
            self.preview_dirty = false;
        }
        let painter = ui.painter();
        painter.rect_filled(workbench, 5.0, console());
        let dot_color = theme_color(line(), muted().gamma_multiply(0.45));
        for y in (7..workbench.height() as i32).step_by(15) {
            for x in (7..workbench.width() as i32).step_by(15) {
                let dot = workbench.min + egui::vec2(x as f32, y as f32);
                if !bezel.contains(dot) {
                    painter.circle_filled(dot, 0.75, dot_color);
                }
            }
        }
        painter.rect_filled(bezel, 4.0, Color32::BLACK);
        painter.rect_stroke(
            bezel,
            4.0,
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
        let selected = self
            .active_page()
            .widgets
            .get(self.lcd_selected_widget.unwrap_or(usize::MAX));
        if !clean {
            let lcd = painter.with_clip_rect(rect);
            if let Some(widget) = selected {
                let bounds = widget_block_rect(rect, widget);
                lcd.rect_stroke(
                    bounds,
                    2.0,
                    egui::Stroke::new(1.0, ACCENT),
                    egui::StrokeKind::Inside,
                );
                let size = (bounds.size().min_elem() * 0.27).clamp(4.0, 8.0);
                for (_, center) in lcd_widget_handles(rect, bounds) {
                    lcd.rect(
                        egui::Rect::from_center_size(center, egui::Vec2::splat(size)),
                        1.5,
                        ACCENT,
                        egui::Stroke::new(1.0, Color32::BLACK),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            for (axis, guide) in guides.into_iter().enumerate() {
                if let Some(position) = guide {
                    lcd_alignment_guide(
                        &lcd,
                        rect,
                        axis,
                        position,
                        Color32::from_rgb(92, 213, 223),
                    );
                } else if self.lcd_preview_guides {
                    lcd_alignment_guide(&lcd, rect, axis, rect.center()[axis], muted());
                }
            }
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let full_screen = selected.is_some_and(lcd_graph_fills_page);
            let hint = if clean {
                "160 × 80 px"
            } else if selected.is_some() {
                "Arrastrá los tiradores para ajustar el tamaño. Arrastrá dentro para mover."
            } else {
                "Arrastrá para alinear. Mantené Alt para mover libremente."
            };
            ui.label(rich_text(hint).size(11.0).color(muted()));
            if !clean
                && !full_screen
                && let Some(widget) = selected
            {
                let (x, y) = if widget.canvas_size.is_some() || lcd_graph_is_compact(widget) {
                    let [x, y, width, height] = lcd_widget_rect(widget);
                    (x + width / 2, y + height / 2)
                } else {
                    (
                        u32::from(widget.x) * u32::from(DISPLAY_WIDTH) / 100,
                        u32::from(widget.y) * u32::from(DISPLAY_HEIGHT) / 100,
                    )
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        plain_text(format!("X {x}  /  Y {y} px"))
                            .monospace()
                            .size(11.0),
                    );
                });
            }
        });
        if !clean {
            self.draw_lcd_advanced(ui);
        }
        ui.add_space(3.0);
        self.draw_lcd_rotation(ui);
        restore_display
    }

    pub(super) fn handle_lcd_drag(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
    ) -> [Option<f32>; 2] {
        let response = ui.interact(
            rect,
            ui.id().with("lcd-preview"),
            egui::Sense::click_and_drag(),
        );
        let widgets = &mut self.lcd_pages[self.lcd_page].widgets;
        let pointer = if response.drag_started() {
            ui.input(|input| input.pointer.press_origin())
        } else {
            response.interact_pointer_pos()
        };
        let handle_at = |position| {
            let index = self.lcd_selected_widget?;
            let bounds = widget_block_rect(rect, widgets.get(index)?);
            let radius = (bounds.size().min_elem() * 0.24).clamp(3.0, 8.5);
            lcd_widget_handles(rect, bounds)
                .filter(|&(_, center)| {
                    egui::Rect::from_center_size(center, egui::Vec2::splat(radius * 2.0))
                        .contains(position)
                })
                .min_by(|a, b| {
                    a.1.distance_sq(position)
                        .total_cmp(&b.1.distance_sq(position))
                })
                .map(|(handle, _)| (index, handle))
        };
        let resize_hit = pointer.and_then(handle_at);
        let hovered_handle = response.hover_pos().and_then(handle_at);
        let hit = resize_hit.map(|(index, _)| index).or_else(|| {
            pointer.and_then(|position| {
                widgets
                    .iter()
                    .rposition(|widget| {
                        !lcd_graph_fills_page(widget)
                            && widget_block_rect(rect, widget).contains(position)
                    })
                    .or_else(|| {
                        self.lcd_selected_widget
                            .filter(|&index| widgets.get(index).is_some_and(lcd_graph_fills_page))
                    })
                    .or_else(|| widgets.iter().rposition(lcd_graph_fills_page))
            })
        });
        if response.clicked() || response.drag_started() {
            self.lcd_selected_widget = hit;
        }
        if response.drag_started() {
            self.lcd_canvas_gesture = if let Some((index, handle)) = resize_hit {
                Some(LcdCanvasGesture::Resize {
                    index,
                    handle,
                    origin: lcd_widget_rect(&widgets[index]),
                })
            } else {
                hit.map(|index| {
                    let widget = &mut widgets[index];
                    if lcd_graph_fills_page(widget) {
                        let pos = pointer.unwrap_or(rect.center());
                        let relative = (pos - rect.min) / rect.size();
                        let canvas_size = compact_graph_dimensions(widget);
                        let anchor = |offset: f32, dimension: usize| {
                            let ratio = canvas_size[dimension] as f32
                                / [f32::from(DISPLAY_WIDTH), f32::from(DISPLAY_HEIGHT)][dimension];
                            (50.0 + (offset - 0.5) * 100.0 * (1.0 - ratio)).round() as u8
                        };
                        if widget.canvas_size.is_some() {
                            widget.x = (relative.x * 100.0).round() as u8;
                            widget.y = (relative.y * 100.0).round() as u8;
                        } else {
                            widget.x = anchor(relative.x, 0);
                            widget.y = anchor(relative.y, 1);
                        }
                        widget.opts |= WIDGET_OPT_COMPACT;
                        self.preview_dirty = true;
                        self.next_widget_refresh = Instant::now();
                    }
                    let [[left, right], [top, bottom]] = lcd_widget_position_limits(widget);
                    LcdCanvasGesture::Move {
                        index,
                        origin: [widget.x.clamp(left, right), widget.y.clamp(top, bottom)],
                    }
                })
            };
        }
        if response.double_clicked()
            && resize_hit.is_none()
            && let Some(index) = hit
            && !lcd_graph_fills_page(&widgets[index])
        {
            let widget = &mut widgets[index];
            if widget.canvas_size.is_some() && !matches!(widget.kind, 15..=26) {
                let [[_, right], [_, bottom]] = lcd_widget_position_limits(widget);
                (widget.x, widget.y) = (right / 2, bottom / 2);
            } else {
                (widget.x, widget.y) = (50, 50);
            }
            self.preview_dirty = true;
            self.next_widget_refresh = Instant::now();
        }
        let mut guides = [None; 2];
        if let Some(LcdCanvasGesture::Resize {
            index,
            handle,
            origin,
        }) = self.lcd_canvas_gesture
            && let Some(delta) = response.total_drag_delta()
            && let Some(widget) = widgets.get_mut(index)
        {
            let pixels = delta / rect.size()
                * egui::vec2(f32::from(DISPLAY_WIDTH), f32::from(DISPLAY_HEIGHT));
            let next = resized_lcd_widget(origin, handle, pixels, widget_minimum_size(widget.kind));
            if lcd_widget_rect(widget) != next {
                set_lcd_widget_rect(widget, next);
                self.preview_dirty = true;
                self.next_widget_refresh = Instant::now();
            }
        }
        if let Some(LcdCanvasGesture::Move { index, origin }) = self.lcd_canvas_gesture
            && let Some(delta) = response.total_drag_delta()
            && let Some(widget) = widgets.get(index)
        {
            let screen = egui::vec2(f32::from(DISPLAY_WIDTH), f32::from(DISPLAY_HEIGHT));
            let mut per_point = egui::Vec2::splat(100.0) / rect.size();
            if let Some([width, height]) = widget.canvas_size {
                if matches!(widget.kind, 15..=26) {
                    let free = screen - egui::vec2(f32::from(width), f32::from(height));
                    for axis in 0..2 {
                        per_point[axis] = if free[axis] > 0.0 {
                            per_point[axis] * screen[axis] / free[axis]
                        } else {
                            0.0
                        };
                    }
                } else {
                    per_point = screen / rect.size();
                }
            }
            let limits = lcd_widget_position_limits(widget);
            let raw = |axis: usize| {
                let [low, high] = limits[axis];
                (f32::from(origin[axis]) + delta[axis] * per_point[axis])
                    .clamp(f32::from(low), f32::from(high))
            };
            let mut position = [raw(0), raw(1)];
            if !ui.input(|input| input.modifiers.alt) {
                let mut candidate = widget.clone();
                candidate.x = position[0].round() as u8;
                candidate.y = position[1].round() as u8;
                let bounds = widget_block_rect(rect, &candidate);
                for axis in 0..2 {
                    if per_point[axis] == 0.0 {
                        continue;
                    }
                    let sibling_bounds = widgets
                        .iter()
                        .enumerate()
                        .filter(|&(other, widget)| other != index && !lcd_graph_fills_page(widget))
                        .map(|(_other, widget)| widget_block_rect(rect, widget));
                    if let Some((offset, target)) =
                        lcd_snap_axis(bounds, std::iter::once(rect).chain(sibling_bounds), axis)
                    {
                        let proposed = f32::from(if axis == 0 { candidate.x } else { candidate.y })
                            + offset * per_point[axis];
                        let [low, high] = limits[axis];
                        if (f32::from(low)..=f32::from(high)).contains(&proposed) {
                            position[axis] = proposed;
                            guides[axis] = Some(target);
                        }
                    }
                }
            }
            let [[left, right], [top, bottom]] = lcd_widget_position_limits(widget);
            let x = (position[0].round() as u8).clamp(left, right);
            let y = (position[1].round() as u8).clamp(top, bottom);
            let widget = &mut widgets[index];
            if (widget.x, widget.y) != (x, y) {
                widget.x = x;
                widget.y = y;
                self.preview_dirty = true;
                self.next_widget_refresh = Instant::now();
            }
        }
        let resize_handle = match self.lcd_canvas_gesture {
            Some(LcdCanvasGesture::Resize { handle, .. }) => Some(handle),
            _ => hovered_handle.map(|(_, handle)| handle),
        };
        if response.drag_stopped() {
            self.lcd_canvas_gesture = None;
        }
        if let Some([x, y]) = resize_handle {
            let icon = if y == 0 {
                egui::CursorIcon::ResizeHorizontal
            } else if x == 0 {
                egui::CursorIcon::ResizeVertical
            } else if x == y {
                egui::CursorIcon::ResizeNwSe
            } else {
                egui::CursorIcon::ResizeNeSw
            };
            ui.ctx().set_cursor_icon(icon);
        } else if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if response.hovered() && hit.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        guides
    }

    pub(super) fn draw_lcd_rotation(&mut self, ui: &mut egui::Ui) {
        let page_count = self.lcd_pages.len();
        let mut secs = self.lcd_rotate_secs;
        let mut open = self.lcd_rotate_custom_open;
        let mut toggle = false;
        let mut pause = false;
        egui::Frame::new()
            .fill(console())
            .stroke(egui::Stroke::new(1.0, line()))
            .corner_radius(6_u8)
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(rich_text("Rotación automática").size(12.0).strong());
                    toggle = settings_switch(ui, self.lcd_rotate, "Rotación de pantalla", GOOD)
                        .on_hover_text(tr_text("Encender o apagar la rotación automática"))
                        .clicked();
                    ui.add_enabled_ui(self.lcd_rotate, |ui| {
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("lcd-rotation-interval")
                                .width(88.0)
                                .selected_text(plain_text(format_secs(secs)))
                                .show_ui(ui, |ui| {
                                    for (value, label) in ROTATE_PRESETS {
                                        if ui
                                            .selectable_label(secs == value, rich_text(label))
                                            .clicked()
                                        {
                                            secs = value;
                                            open = false;
                                        }
                                    }
                                    if ui
                                        .selectable_label(
                                            rotate_is_custom(secs),
                                            rich_text("Otro…"),
                                        )
                                        .clicked()
                                    {
                                        open = true;
                                    }
                                })
                                .response
                                .on_hover_text(tr_text("Intervalo"));
                            if rotate_is_custom(secs) || open {
                                let label = if open { "Cerrar" } else { "Editar" };
                                if ui.button(rich_text(label)).clicked() {
                                    open = !open;
                                }
                            }
                        });
                    });
                    let paused = self.lcd_rotation_paused;
                    let label = if paused { "Reanudar" } else { "Pausar" };
                    pause = ui
                        .add_enabled(
                            self.lcd_rotate && page_count > 1 && !self.lcd_profile_dirty,
                            egui::Button::new(rich_text(label).size(11.5)),
                        )
                        .on_hover_text(tr_text("Durante esta sesión"))
                        .clicked();
                    let status = if !self.lcd_rotate {
                        tr_text("Desactivada")
                    } else if page_count < 2 {
                        tr_text("Faltan páginas")
                    } else if !self.connected {
                        tr_text("Sin conexión")
                    } else if paused {
                        tr_text("En pausa")
                    } else if self.lcd_profile_dirty {
                        tr_text("Cambios pendientes")
                    } else {
                        let remaining = self
                            .next_page_rotate
                            .saturating_duration_since(Instant::now())
                            .as_secs_f32()
                            .ceil() as u16;
                        ui.ctx().request_repaint_after(Duration::from_secs(1));
                        countdown_text(remaining)
                    };
                    ui.label(plain_text(status).size(11.5).color(muted()));
                });
                if self.lcd_rotate && open {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(
                            rich_text("Intervalo personalizado")
                                .size(11.5)
                                .color(muted()),
                        );
                        ui.add(
                            egui::DragValue::new(&mut secs)
                                .range(LCD_ROTATE_SECS_RANGE.0..=LCD_ROTATE_SECS_RANGE.1)
                                .suffix(" s")
                                .update_while_editing(false),
                        );
                    });
                    rotate_slider(ui, &mut secs);
                }
            });
        self.lcd_rotate_custom_open = open;
        if toggle {
            self.lcd_rotate = !self.lcd_rotate;
            self.lcd_rotation_paused = false;
        }
        if pause {
            self.lcd_rotation_paused = !self.lcd_rotation_paused;
        }
        if toggle || pause || self.lcd_rotate_secs != secs {
            self.lcd_rotate_secs = secs;
            self.reset_rotation_timer();
        }
    }

    pub(super) fn draw_lcd_background(&mut self, ui: &mut egui::Ui) {
        let page_index = self.lcd_page.min(self.lcd_pages.len() - 1);
        let has_image = !self.lcd_pages[page_index].image_path.trim().is_empty();
        ui.label(rich_text("Fondo").size(11.0).strong().color(muted()));
        if led_color_selector(
            ui,
            ("page-background", page_index),
            &mut self.lcd_color,
            None,
        )
        .changed
        {
            self.on_lcd_color_changed();
        }
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            rich_text("Buscar GIF o imagen…")
                                .size(11.0)
                                .color(accent_text()),
                        )
                        .fill(panel())
                        .stroke(egui::Stroke::new(1.0, ACCENT.gamma_multiply(0.6))),
                    )
                    .on_hover_text(tr_text(
                        "Abrí el explorador para elegir PNG, JPG, BMP o GIF",
                    ))
                    .clicked()
                    && let Some(path) = select_image_path()
                {
                    self.lcd_pages[page_index].image_path = path.to_string_lossy().into_owned();
                    self.reload_active_page_media();
                    self.next_widget_refresh = Instant::now();
                    self.status =
                        "Imagen de fondo para esta página; guardá el perfil LCD.".to_owned();
                }
            });
        });
        if has_image {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let path = &self.lcd_pages[page_index].image_path;
                let name = std::path::Path::new(path)
                    .file_name()
                    .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
                ui.label(rich_text(name).size(11.0).color(text()))
                    .on_hover_text(path);
                if ui
                    .add(
                        egui::Button::new(rich_text("Quitar imagen").size(11.5).color(muted()))
                            .small()
                            .frame(false),
                    )
                    .clicked()
                {
                    self.lcd_pages[page_index].image_path.clear();
                    self.reload_active_page_media();
                    self.next_widget_refresh = Instant::now();
                    self.status = "Fondo de esta página: color liso.".to_owned();
                }
            });
        }
        if has_image && is_gif_path(&self.lcd_pages[page_index].image_path) {
            ui.add_space(8.0);
            ui.label(rich_text("Vista previa GIF").size(11.0).color(muted()));
            ui.add_space(4.0);
            self.ensure_gif_preview(ui.ctx());
            let width = ui.available_width().min(288.0);
            let size = egui::vec2(width, width / 2.0);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 4.0, Color32::BLACK);
            if let Some(texture) = &self.gif_preview {
                painter.image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            painter.rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(1.0, line()),
                egui::StrokeKind::Inside,
            );
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.label(
                    rich_text(format!("GIF · {} cuadros", self.gif_frames.len()))
                        .size(10.5)
                        .color(muted())
                        .family(heading_family()),
                );
                if self.gif_frames.len() > 1 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if self.gif_playing {
                            "Pausar"
                        } else {
                            "Reproducir"
                        };
                        if ui
                            .add_sized([86.0, 22.0], egui::Button::new(rich_text(label).size(11.0)))
                            .clicked()
                        {
                            self.gif_playing = !self.gif_playing;
                            if self.gif_playing {
                                self.gif_frame_index = 0;
                                self.gif_preview_frame = None;
                                let delay = self
                                    .gif_frames
                                    .first()
                                    .map_or(Duration::from_secs(1), |(_, delay)| *delay);
                                self.next_gif_frame = Instant::now() + delay;
                                self.preview_dirty = true;
                            }
                        }
                    });
                }
            });
        }

        self.lcd_profile_dirty = self.current_lcd_profile() != self.saved_lcd_profile;
    }

    pub(super) fn draw_lcd_inspector(&mut self, ui: &mut egui::Ui) {
        let mut add_widget = None;
        let mut remove_widget = None;
        let mut copy_widget = None;
        let page_index = self.lcd_page.min(self.lcd_pages.len() - 1);
        let widget_count = self.lcd_pages[page_index].widgets.len();
        ui.horizontal(|ui| {
            ui.label(rich_text("Widgets").size(15.0).family(heading_family()));
            ui.label(
                rich_text(format!("{widget_count}/{LCD_MAX_WIDGETS}"))
                    .monospace()
                    .size(10.5)
                    .color(muted()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let room = widget_count < LCD_MAX_WIDGETS;
                let button =
                    egui::Button::new(rich_text("+ Widget").size(11.0).strong().color(if room {
                        text_color_on(ACCENT)
                    } else {
                        muted()
                    }))
                    .fill(if room {
                        ACCENT
                    } else {
                        line().gamma_multiply(0.35)
                    });
                if ui
                    .add_enabled(room, button)
                    .on_hover_text(tr_text("Mostrar la paleta de widgets"))
                    .clicked()
                {
                    self.lcd_palette_open = !self.lcd_palette_open;
                }
            });
        });
        ui.add_space(6.0);
        if widget_count >= LCD_MAX_WIDGETS {
            self.lcd_palette_open = false;
        }
        if self.lcd_palette_open {
            ui.horizontal_wrapped(|ui| {
                for (group, label) in WIDGET_PALETTE_GROUPS {
                    if align_button(
                        ui,
                        label,
                        "Grupo de widgets para agregar",
                        self.lcd_palette_group == group,
                    ) {
                        self.lcd_palette_group = group;
                    }
                }
            });
            ui.add_space(6.0);
            let columns = if ui.available_width() < 282.0 { 1 } else { 2 };
            let width = (ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32;
            let gpu = self.gpu_reader.is_some();
            for pair in widget_palette_kinds(self.lcd_palette_group).chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for &kind in pair {
                        if widget_palette_tile(ui, kind, width, gpu, self.preferences.language) {
                            add_widget = Some(kind);
                        }
                    }
                });
                ui.add_space(4.0);
            }
            ui.label(
                rich_text(if gpu {
                    "GPU por el driver AMD (ADL): uso del motor 3D."
                } else {
                    "Esperando datos de la GPU del controlador AMD."
                })
                .size(10.5)
                .color(muted()),
            );
            ui.add_space(2.0);
        }
        for (index, widget) in self.lcd_pages[page_index].widgets.iter().enumerate() {
            let selected = self.lcd_selected_widget == Some(index);
            ui.push_id(index, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.spacing_mut().button_padding.x = 7.0;
                    let name = tr_text(widget_name(widget.kind));
                    let row = egui::Button::new(plain_text(&name).size(12.0))
                        .right_text(
                            plain_text(
                                widget
                                    .canvas_size
                                    .filter(|_| !lcd_graph_fills_page(widget))
                                    .map_or_else(
                                        || format!("{} %", widget_percent(widget)),
                                        |[width, height]| format!("{width} × {height} px"),
                                    ),
                            )
                            .monospace()
                            .size(11.0)
                            .color(muted()),
                        )
                        .truncate()
                        .selected(selected)
                        .fill(if selected { selected_row() } else { bg() })
                        .stroke(egui::Stroke::new(
                            1.0,
                            if selected { ACCENT } else { line() },
                        ));
                    if ui
                        .add_sized([ui.available_width() - 36.0, 28.0], row)
                        .on_hover_text(name)
                        .clicked()
                    {
                        self.lcd_selected_widget = Some(index);
                        ui.ctx().request_repaint();
                    }
                    let menu = ui.menu_button("···", |ui| {
                        if ui
                            .add_enabled(
                                widget_count < LCD_MAX_WIDGETS,
                                egui::Button::new(rich_text("Duplicar widget")),
                            )
                            .clicked()
                        {
                            copy_widget = Some((index, page_index));
                            ui.close();
                        }
                        ui.add_enabled_ui(self.lcd_pages.len() > 1, |ui| {
                            ui.menu_button(rich_text("Copiar a otra página"), |ui| {
                                for (target, page) in self.lcd_pages.iter().enumerate() {
                                    if target == page_index {
                                        continue;
                                    }
                                    let label = self
                                        .preferences
                                        .language
                                        .tr_args("Página {}", &[&(target + 1).to_string()]);
                                    if ui
                                        .add_enabled(
                                            page.widgets.len() < LCD_MAX_WIDGETS,
                                            egui::Button::new(plain_text(label)),
                                        )
                                        .on_disabled_hover_text(tr_text(
                                            "Esta página ya tiene seis widgets.",
                                        ))
                                        .clicked()
                                    {
                                        copy_widget = Some((index, target));
                                        ui.close_kind(egui::UiKind::Menu);
                                    }
                                }
                            });
                        });
                        if ui
                            .button(rich_text("Quitar este widget").color(error_text()))
                            .clicked()
                        {
                            remove_widget = Some(index);
                            ui.close();
                        }
                    });
                    menu.response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            tr_text("Acciones del widget"),
                        )
                    });
                });
            });
            if ui.ctx().content_rect().height() >= 790.0 {
                ui.add_space(2.0);
            }
        }
        if widget_count == 0 {
            ui.label(
                rich_text("Página vacía: usá + Widget.")
                    .size(11.0)
                    .color(muted()),
            );
        }

        if let Some(kind) = add_widget {
            let count = self.lcd_pages[page_index].widgets.len();
            if count < LCD_MAX_WIDGETS {
                let y = (12 + 14 * count as u8).min(88);
                let mut widget = LcdWidget::new(kind);
                if !lcd_graph_fills_page(&widget) {
                    widget.y = y;
                }
                self.lcd_pages[page_index].widgets.push(widget);
                self.lcd_selected_widget = Some(count);
                self.preview_dirty = true;
                self.next_widget_refresh = Instant::now();
                self.status = format!(
                    "{} agregado a esta página; guardá el perfil LCD.",
                    widget_name(kind)
                );
            }
        }
        if let Some(index) = remove_widget
            && index < self.lcd_pages[page_index].widgets.len()
        {
            self.lcd_pages[page_index].widgets.remove(index);
            self.lcd_selected_widget = match self.lcd_selected_widget {
                Some(selected) if selected == index => None,
                Some(selected) if selected > index => Some(selected - 1),
                other => other,
            };
            self.preview_dirty = true;
            self.next_widget_refresh = Instant::now();
            self.status = "Widget quitado de esta página; guardá el perfil LCD.".to_owned();
        }
        if let Some((index, target)) = copy_widget
            && let Some(copied) = clone_lcd_widget(&mut self.lcd_pages, page_index, index, target)
        {
            self.lcd_profile_dirty = true;
            if target != page_index {
                self.select_page(target, false);
            }
            self.lcd_selected_widget = Some(copied);
            self.lcd_palette_open = false;
            self.next_lcd_thumbnail_refresh = Instant::now();
            self.preview_dirty = true;
            self.next_widget_refresh = Instant::now();
            self.status = "Widget copiado; guardá el perfil LCD para conservarlo.".to_owned();
            ui.ctx().request_repaint();
        }
        self.lcd_profile_dirty = self.current_lcd_profile() != self.saved_lcd_profile;
    }

    pub(super) fn draw_lcd_quiet_actions(&mut self, ui: &mut egui::Ui) -> bool {
        let mut restore_display = false;
        let menu = ui.menu_button("···", |ui| {
            if ui.button(rich_text("Patrón de prueba")).clicked() {
                let image = test_pattern_bmp();
                match self.set_bmp_preview(ui.ctx(), &image) {
                    Ok(()) => {
                        self.preview_dirty = false;
                        self.lcd_test_until = Some(Instant::now() + Duration::from_secs(30));
                        if self.connected && self.send_lcd_command(WorkerCommand::DisplayBmp(image))
                        {
                            self.status =
                                "Patrón de prueba enviado; en 30 s vuelve esta página.".to_owned();
                        } else {
                            self.status = "La conexión con la barra no está activa.".to_owned();
                        }
                    }
                    Err(error) => self.status = error,
                }
                ui.close();
            }
            if ui
                .button(rich_text("Restaurar pantalla").color(error_text()))
                .clicked()
            {
                restore_display = true;
                ui.close();
            }
        });
        menu.response
            .on_hover_text(tr_text("Herramientas de la pantalla"));
        restore_display
    }

    pub(super) fn draw_lcd_ajustes(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(console())
            .stroke(egui::Stroke::new(1.0, line()))
            .corner_radius(7_u8)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                self.draw_lcd_widget_settings(ui);
            });
    }

    pub(super) fn draw_lcd_widget_settings(&mut self, ui: &mut egui::Ui) {
        let page_index = self.lcd_page.min(self.lcd_pages.len() - 1);
        let selected = self
            .lcd_selected_widget
            .filter(|&index| index < self.lcd_pages[page_index].widgets.len());
        let Some(index) = selected else {
            ui.label(
                rich_text("Elegí un widget para ajustarlo.")
                    .size(11.0)
                    .color(muted()),
            );
            return;
        };
        let widget = &mut self.lcd_pages[page_index].widgets[index];
        ui.label(
            rich_text(widget_name(widget.kind))
                .size(16.0)
                .family(heading_family()),
        );
        let graph = matches!(widget.kind, 15..=23 | 26);
        let graph_widget = matches!(widget.kind, 15..=26);
        let full_screen = lcd_graph_fills_page(widget);
        let clock = matches!(widget.kind, 1 | 2);
        let subtitle = if graph {
            Some(if full_screen {
                "Gráfica de página completa"
            } else {
                "Gráfica compacta"
            })
        } else if clock {
            Some("Hora local")
        } else if widget.kind == 9 {
            Some("Calendario")
        } else if widget.kind == 6 {
            Some("Temperatura del equipo")
        } else if full_screen {
            Some("Widget de página completa")
        } else {
            None
        };
        if let Some(subtitle) = subtitle {
            ui.label(rich_text(subtitle).size(11.5).color(muted()));
        }
        if !graph_widget && !clock {
            return;
        }
        ui.separator();
        ui.add_space(3.0);
        let mut changed = false;
        if graph_widget {
            changed |= lcd_graph_layout(ui, widget);
            if graph {
                ui.add_space(5.0);
            }
        }
        if graph {
            changed |= lcd_graph_settings(ui, widget);
        } else if clock {
            changed |= lcd_clock_settings(ui, widget);
        }
        if changed {
            self.preview_dirty = true;
            self.next_widget_refresh = Instant::now();
        }
    }

    pub(super) fn draw_lcd_advanced(&mut self, ui: &mut egui::Ui) {
        let page_index = self.lcd_page;
        let Some(index) = self.lcd_selected_widget else {
            return;
        };
        let Some(widget) = self.active_page().widgets.get(index) else {
            return;
        };
        let kind = widget.kind;
        let graph_widget = matches!(kind, 15..=26);
        let full_screen = lcd_graph_fills_page(widget);
        let graph = matches!(kind, 15..=23 | 26);
        if !graph && full_screen {
            return;
        }
        let label = if graph {
            "Ajustes avanzados"
        } else {
            "Más ajustes"
        };
        let title = format!("{}   ·   {}", tr_text(label), tr_text(widget_name(kind)));
        ui.separator();
        egui::CollapsingHeader::new(plain_text(title).size(12.5).strong())
            .id_salt("lcd-advanced-dock")
            .default_open(true)
            .show_unindented(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                let mut changed = false;
                if graph_widget {
                    let widget = &mut self.lcd_pages[page_index].widgets[index];
                    if graph && !full_screen {
                        ui.columns_const(|[options, alignment]| {
                            changed |= lcd_graph_advanced(options, widget);
                            lcd_advanced_group(alignment, |ui| {
                                changed |= lcd_widget_edge_alignment(ui, widget);
                            });
                        });
                    } else if graph {
                        changed |= lcd_graph_advanced(ui, widget);
                    } else {
                        lcd_advanced_group(ui, |ui| {
                            changed |= lcd_widget_edge_alignment(ui, widget);
                        });
                    }
                } else {
                    ui.columns_const(|[style, alignment]| {
                        lcd_advanced_group(style, |ui| {
                            if matches!(kind, 4..=7) {
                                changed |= lcd_sensor_appearance(
                                    ui,
                                    &mut self.lcd_pages[page_index].widgets[index],
                                );
                            } else {
                                self.draw_lcd_widget_options(ui, page_index, index);
                            }
                        });
                        lcd_advanced_group(alignment, |ui| {
                            let widget = &mut self.lcd_pages[page_index].widgets[index];
                            changed |= lcd_widget_edge_alignment(ui, widget);
                        });
                    });
                }
                if changed {
                    self.preview_dirty = true;
                    self.next_widget_refresh = Instant::now();
                    ui.ctx().request_repaint();
                }
            });
    }

    pub(super) fn draw_lcd_widget_options(
        &mut self,
        ui: &mut egui::Ui,
        page_index: usize,
        index: usize,
    ) {
        let widget = &mut self.lcd_pages[page_index].widgets[index];
        if widget.kind == 10 {
            ui.add_space(10.0);
            ui.label(rich_text("Zona 2").size(11.0).color(muted()));
            ui.add_space(4.0);
            let current = zone_offset_minutes(widget);
            let selected = WIDGET_ZONES
                .iter()
                .find(|(minutes, _)| *minutes == current)
                .map_or("UTC", |(_, label)| *label);
            let mut chosen = None;
            egui::ComboBox::from_id_salt("lcd-zone-2")
                .selected_text(rich_text(selected).size(12.0))
                .width(ui.available_width().max(140.0))
                .show_ui(ui, |ui| {
                    for &(minutes, label) in WIDGET_ZONES {
                        if ui
                            .selectable_label(minutes == current, rich_text(label))
                            .clicked()
                        {
                            chosen = Some(minutes);
                        }
                    }
                });
            if let Some(minutes) = chosen {
                widget.param = zone_param(minutes);
                self.preview_dirty = true;
                self.next_widget_refresh = Instant::now();
            }
        }
        let styles = if widget.kind == 12 {
            LCD_PROFILE_STYLES
        } else {
            LCD_TEXT_STYLES
        };
        if let Some(style) = lcd_widget_styles(ui, widget.kind, widget.style, styles) {
            widget.style = style;
            widget.scale = widget.scale.min(max_widget_scale(widget));
            self.preview_dirty = true;
            self.next_widget_refresh = Instant::now();
        }
        if widget.kind == 13 {
            ui.add_space(10.0);
            ui.label(rich_text("Texto").size(11.0).color(muted()));
            ui.add_space(4.0);
            let response = ui.add(
                egui::TextEdit::singleline(&mut widget.text)
                    .font(egui::TextStyle::Button)
                    .char_limit(8)
                    .hint_text(tr_text("HOLA")),
            );
            if response.changed() {
                widget.text.retain(|character| character.is_ascii());
                self.preview_dirty = true;
                self.next_widget_refresh = Instant::now();
            }
            ui.add_space(4.0);
            ui.label(
                rich_text("Hasta 8 caracteres; se dibuja en mayúsculas.")
                    .size(10.5)
                    .color(muted()),
            );
        }
        if widget.kind == 11 {
            ui.add_space(10.0);
            ui.label(rich_text("Opciones").size(11.0).color(muted()));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if align_button(
                    ui,
                    "Segundos",
                    "Mostrar los segundos de la hora UTC",
                    widget.seconds,
                ) {
                    widget.seconds = !widget.seconds;
                    widget.scale = widget.scale.min(max_widget_scale(widget));
                    self.preview_dirty = true;
                    self.next_widget_refresh = Instant::now();
                }
            });
        }
    }
}
