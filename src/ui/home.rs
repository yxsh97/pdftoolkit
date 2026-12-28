use super::{primary_button, Palette, PdfToolkitApp, Tool};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke, Vec2};

impl PdfToolkitApp {
    /// Screen 1: Clean landing page — Open a PDF first, then options appear.
    pub fn ui_home(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        let avail_h = ui.available_height();
        let top_space = ((avail_h - 360.0) * 0.35).max(16.0);
        ui.add_space(top_space);

        ui.vertical_centered(|ui| {
            let box_w = ui.available_width().min(560.0);

            egui::Frame::NONE
                .fill(pal.card)
                .stroke(Stroke::new(1.5_f32, pal.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::symmetric(32, 34))
                .show(ui, |ui| {
                    ui.set_width(box_w - 64.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Open a PDF to get started")
                                .strong()
                                .size(24.0)
                                .color(pal.text),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Select or drag & drop a PDF file — all tools will appear once your PDF is open.",
                            )
                            .size(13.5)
                            .color(pal.muted),
                        );
                        ui.add_space(22.0);

                        if primary_button(ui, pal, "Open PDF File...", !self.is_busy()) {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("PDF Documents", &["pdf"])
                                .pick_file()
                            {
                                self.open_pdf(ctx, p);
                            }
                        }
                    });
                });

            ui.add_space(22.0);
            ui.label(
                RichText::new("Or start without opening a single PDF:")
                    .size(12.5)
                    .color(pal.muted),
            );
            ui.add_space(10.0);

            ui.allocate_ui_with_layout(
                Vec2::new(box_w, 40.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let half = (box_w - 12.0) * 0.5;
                    let merge_btn = egui::Button::new(
                        RichText::new("Merge Multiple PDFs").strong().color(pal.text),
                    )
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(10))
                    .min_size(Vec2::new(half, 38.0));
                    if ui.add(merge_btn).clicked() {
                        self.merge_files.clear();
                        self.enter_tool(ctx, Tool::Merge);
                    }

                    ui.add_space(12.0);

                    let img_btn = egui::Button::new(
                        RichText::new("Images to PDF").strong().color(pal.text),
                    )
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(10))
                    .min_size(Vec2::new(half, 38.0));
                    if ui.add(img_btn).clicked() {
                        self.enter_tool(ctx, Tool::ImagesToPdf);
                    }
                },
            );
        });
    }

    /// Screen 2: Options Hub — shown after a PDF is opened, and returned to on Back.
    pub fn ui_action_hub(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("What would you like to do with this PDF?")
                        .strong()
                        .size(21.0)
                        .color(pal.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("Choose an action below. You can press Back anytime to return to these options.")
                        .size(13.0)
                        .color(pal.muted),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(!self.is_busy(), egui::Button::new("Open Another PDF..."))
                    .clicked()
                {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF Documents", &["pdf"])
                        .pick_file()
                    {
                        self.open_pdf(ctx, p);
                    }
                }
            });
        });

        ui.add_space(16.0);

        let avail_w = ui.available_width();
        let cols: usize = if avail_w >= 860.0 {
            3
        } else if avail_w >= 540.0 {
            2
        } else {
            1
        };
        let gap = 12.0;
        let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(200.0);
        let card_h = 84.0;

        let mut chosen_tool: Option<Tool> = None;

        egui::ScrollArea::vertical()
            .id_salt("action_hub_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("action_hub_grid")
                    .spacing([gap, gap])
                    .show(ui, |ui| {
                        for (idx, tool) in Tool::pdf_actions().into_iter().enumerate() {
                            let is_primary = tool == Tool::View;
                            let _ = ui.allocate_ui_with_layout(
                                Vec2::new(card_w, card_h),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    let rect = ui.max_rect();
                                    let interact = ui.interact(
                                        rect,
                                        ui.id().with(("action_card", tool)),
                                        egui::Sense::click(),
                                    );
                                    let hovered = interact.hovered();
                                    let fill = if hovered {
                                        pal.card_hover
                                    } else if is_primary {
                                        pal.accent_soft
                                    } else {
                                        pal.card
                                    };
                                    let border = if hovered || is_primary {
                                        pal.accent
                                    } else {
                                        pal.border
                                    };

                                    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(10),
                                        Stroke::new(
                                            if hovered || is_primary { 1.3_f32 } else { 1.0_f32 },
                                            border,
                                        ),
                                        egui::StrokeKind::Inside,
                                    );

                                    let inner = rect.shrink2(Vec2::new(14.0, 12.0));
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new().max_rect(inner),
                                        |ui| {
                                            ui.label(
                                                RichText::new(tool.label())
                                                    .strong()
                                                    .size(14.5)
                                                    .color(if is_primary {
                                                        pal.accent
                                                    } else {
                                                        pal.text
                                                    }),
                                            );
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(tool.short_desc())
                                                    .size(12.0)
                                                    .color(pal.muted),
                                            );
                                        },
                                    );

                                    if interact.clicked() {
                                        chosen_tool = Some(tool);
                                    }
                                },
                            );
                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });

        if let Some(t) = chosen_tool {
            self.enter_tool(ctx, t);
        }
    }
}
