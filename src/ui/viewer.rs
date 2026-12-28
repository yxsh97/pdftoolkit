use super::{Palette, PdfToolkitApp};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

impl PdfToolkitApp {
    pub fn ui_view_pdf(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        if self.active_pdf.is_some()
            && self.viewer_total_pages > 0
            && !self.is_busy()
            && !ctx.wants_keyboard_input()
        {
            let prev = ctx.input(|i| {
                i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp)
            });
            let next = ctx.input(|i| {
                i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::PageDown)
            });
            if prev && self.viewer_page > 0 {
                self.viewer_page -= 1;
                self.request_viewer_render(ctx);
            } else if next && self.viewer_page + 1 < self.viewer_total_pages {
                self.viewer_page += 1;
                self.request_viewer_render(ctx);
            }
        }

        // Viewer Toolbar
        egui::Frame::NONE
            .fill(pal.card)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.viewer_total_pages > 0 {
                        let can_prev = self.viewer_page > 0 && !self.is_busy();
                        let can_next =
                            self.viewer_page + 1 < self.viewer_total_pages && !self.is_busy();

                        if ui
                            .add_enabled(can_prev, egui::Button::new("◀ Prev").small())
                            .clicked()
                        {
                            self.viewer_page -= 1;
                            self.request_viewer_render(ctx);
                        }

                        let page_edit = ui.add(
                            egui::TextEdit::singleline(&mut self.viewer_page_input)
                                .desired_width(38.0)
                                .horizontal_align(egui::Align::Center),
                        );
                        if page_edit.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
                            if let Ok(num) = self.viewer_page_input.trim().parse::<u32>() {
                                if num >= 1 && num <= self.viewer_total_pages {
                                    self.viewer_page = num - 1;
                                    self.request_viewer_render(ctx);
                                } else {
                                    self.viewer_page_input = (self.viewer_page + 1).to_string();
                                }
                            } else {
                                self.viewer_page_input = (self.viewer_page + 1).to_string();
                            }
                        }
                        ui.label(
                            RichText::new(format!("/ {}", self.viewer_total_pages))
                                .color(pal.muted),
                        );

                        if ui
                            .add_enabled(can_next, egui::Button::new("Next ▶").small())
                            .clicked()
                        {
                            self.viewer_page += 1;
                            self.request_viewer_render(ctx);
                        }

                        ui.separator();

                        if ui
                            .add_enabled(
                                self.viewer_zoom > 0.55 && !self.is_busy(),
                                egui::Button::new("−").small(),
                            )
                            .clicked()
                        {
                            self.viewer_fit_width = false;
                            self.viewer_zoom = ((self.viewer_zoom - 0.25) * 4.0).round() / 4.0;
                            self.viewer_zoom = self.viewer_zoom.clamp(0.5, 2.5);
                        }
                        ui.label(
                            RichText::new(format!("{:.0}%", self.viewer_zoom * 100.0))
                                .monospace()
                                .size(12.0)
                                .color(pal.text),
                        );
                        if ui
                            .add_enabled(
                                self.viewer_zoom < 2.45 && !self.is_busy(),
                                egui::Button::new("+").small(),
                            )
                            .clicked()
                        {
                            self.viewer_fit_width = false;
                            self.viewer_zoom = ((self.viewer_zoom + 0.25) * 4.0).round() / 4.0;
                            self.viewer_zoom = self.viewer_zoom.clamp(0.5, 2.5);
                        }

                        ui.checkbox(&mut self.viewer_fit_width, "Fit Width");
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let fs_label = if self.viewer_fullscreen {
                            "Exit Fullscreen (Esc)"
                        } else {
                            "Fullscreen (F11)"
                        };
                        if ui.small_button(fs_label).clicked() {
                            self.viewer_fullscreen = !self.viewer_fullscreen;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                                self.viewer_fullscreen,
                            ));
                        }
                    });
                });

                let needs_pwd = self
                    .banner
                    .as_ref()
                    .map(|s| !s.ok && s.text.to_lowercase().contains("password"))
                    .unwrap_or(false);
                if needs_pwd {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("PDF Password:");
                        let pw_edit = ui.add(
                            egui::TextEdit::singleline(&mut self.viewer_password)
                                .password(true)
                                .desired_width(180.0),
                        );
                        let enter = pw_edit.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.button("Open with Password").clicked() || enter {
                            self.request_viewer_render(ctx);
                        }
                    });
                }
            });

        ui.add_space(10.0);

        // Page Canvas
        let canvas_h = ui.available_height().max(260.0);
        egui::Frame::NONE
            .fill(if self.dark_mode {
                Color32::from_rgb(15, 17, 21)
            } else {
                Color32::from_rgb(232, 236, 243)
            })
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), canvas_h - 24.0));

                if let Some(tex) = &self.viewer_texture {
                    let [pt_w, pt_h] = self.viewer_page_dims;
                    let avail_w = (ui.available_width() - 18.0).max(200.0);
                    let display_size = if self.viewer_fit_width && pt_w > 0.0 {
                        let scale = avail_w / pt_w;
                        Vec2::new(pt_w * scale, pt_h * scale)
                    } else {
                        Vec2::new(pt_w * self.viewer_zoom, pt_h * self.viewer_zoom)
                    };

                    let left_pad = ((avail_w - display_size.x) * 0.5).max(0.0);

                    egui::ScrollArea::both()
                        .id_salt("pdf_viewer_canvas_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if left_pad > 0.0 {
                                    ui.add_space(left_pad);
                                }
                                egui::Frame::NONE
                                    .fill(Color32::WHITE)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(0, 0, 0, 50),
                                    ))
                                    .show(ui, |ui| {
                                        ui.image((tex.id(), display_size));
                                    });
                            });
                        });
                } else if self.is_busy() {
                    ui.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Rendering page...").color(pal.muted));
                        });
                    });
                }
            });
    }
}
