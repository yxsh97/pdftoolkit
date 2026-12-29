use super::components::{pill_badge, shiny_button, spotlight_card, spotlight_hero_box};
use super::{Palette, PdfToolkitApp, Tool};
use eframe::egui::{self, RichText, Vec2};

impl PdfToolkitApp {
    /// Screen 1: Clean React Bits-inspired hero screen — Open a PDF first, then options appear.
    pub fn ui_home(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        let avail_h = ui.available_height();
        let top_space = ((avail_h - 420.0) * 0.30).max(16.0);
        ui.add_space(top_space);

        ui.vertical_centered(|ui| {
            let box_w = ui.available_width().min(620.0);

            spotlight_hero_box(ui, pal, self.dark_mode, box_w, |ui| {
                ui.vertical_centered(|ui| {
                    pill_badge(ui, "100% OFFLINE  •  NATIVE", pal.accent, self.dark_mode);
                    ui.add_space(14.0);

                    ui.label(
                        RichText::new("Open a PDF to get started")
                            .strong()
                            .size(26.0)
                            .color(pal.text),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Select or drag & drop a PDF file — all tools will appear once your PDF is open.",
                        )
                        .size(13.5)
                        .color(pal.muted),
                    );
                    ui.add_space(24.0);

                    if shiny_button(ui, pal, "Open PDF File...", !self.is_busy(), 210.0) {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("PDF Documents", &["pdf"])
                            .pick_file()
                        {
                            self.open_pdf(ctx, p);
                        }
                    }
                });
            });

            ui.add_space(28.0);
            ui.label(
                RichText::new("Or start a multi-file workflow directly:")
                    .size(12.5)
                    .color(pal.muted),
            );
            ui.add_space(14.0);

            let gap = 18.0;
            let half = (box_w - gap) * 0.5;
            ui.allocate_ui_with_layout(
                Vec2::new(box_w, 114.0),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if spotlight_card(
                        ui,
                        pal,
                        self.dark_mode,
                        "home_merge",
                        Vec2::new(half, 108.0),
                        Tool::Merge.accent(self.dark_mode),
                        "COMBINE",
                        "Merge Multiple PDFs",
                        "Combine several PDF files in any custom order.",
                        false,
                    ) {
                        self.merge_files.clear();
                        self.enter_tool(ctx, Tool::Merge);
                    }

                    if spotlight_card(
                        ui,
                        pal,
                        self.dark_mode,
                        "home_images",
                        Vec2::new(half, 108.0),
                        Tool::ImagesToPdf.accent(self.dark_mode),
                        "CREATE",
                        "Images to PDF",
                        "Turn PNG, JPG, or WebP images into a clean PDF.",
                        false,
                    ) {
                        self.enter_tool(ctx, Tool::ImagesToPdf);
                    }
                },
            );
        });
    }

    /// Screen 2: Spacious React Bits Spotlight Bento Grid — shown after a PDF is opened,
    /// and returned to on Back.
    pub fn ui_action_hub(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("What would you like to do with this PDF?")
                        .strong()
                        .size(22.0)
                        .color(pal.text),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Pick an action below. Press Back anytime to return to these options.",
                    )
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

        ui.add_space(22.0);

        // Generous breathing room between every option card (explicit rows for exact 3-col fit)
        let avail_w = (ui.available_width() - 12.0).max(260.0);
        let cols: usize = if avail_w >= 820.0 {
            3
        } else if avail_w >= 520.0 {
            2
        } else {
            1
        };
        let gap = 16.0;
        let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(200.0);
        let card_h = 112.0;

        let mut chosen_tool: Option<Tool> = None;
        let actions = Tool::pdf_actions();

        egui::ScrollArea::vertical()
            .id_salt("action_hub_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (row_idx, row) in actions.chunks(cols).enumerate() {
                    if row_idx > 0 {
                        ui.add_space(gap);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &tool in row {
                            let is_primary = tool == Tool::View;
                            if spotlight_card(
                                ui,
                                pal,
                                self.dark_mode,
                                ("action_card", tool),
                                Vec2::new(card_w, card_h),
                                tool.accent(self.dark_mode),
                                tool.badge(),
                                tool.label(),
                                tool.short_desc(),
                                is_primary,
                            ) {
                                chosen_tool = Some(tool);
                            }
                        }
                    });
                }
                ui.add_space(16.0);
            });

        if let Some(t) = chosen_tool {
            self.enter_tool(ctx, t);
        }
    }
}
