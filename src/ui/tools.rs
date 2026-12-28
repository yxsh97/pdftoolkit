use super::{primary_button, section_card, JobOutcome, Palette, PdfToolkitApp};
use eframe::egui::{self, RichText};
use rust_pdf_toolkit::pdf_ops::{
    self, format_bytes, PageNumFormat, PageNumPosition, PdfMetadataInfo,
};

impl PdfToolkitApp {
    pub fn ui_merge(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "PDF Files to Merge", |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.is_busy(), egui::Button::new("+ Add PDFs..."))
                    .clicked()
                {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("PDF Documents", &["pdf"])
                        .pick_files()
                    {
                        self.merge_files.extend(files);
                    }
                }
                if !self.merge_files.is_empty() && ui.button("Clear List").clicked() {
                    self.merge_files.clear();
                    self.banner = None;
                }
                ui.label(
                    RichText::new("Tip: Drag & drop PDFs onto this window to add them.")
                        .size(12.0)
                        .color(pal.muted),
                );
            });

            ui.add_space(10.0);

            if self.merge_files.is_empty() {
                ui.label(RichText::new("No PDFs added yet.").color(pal.muted));
            } else {
                let mut move_up: Option<usize> = None;
                let mut move_down: Option<usize> = None;
                let mut remove_idx: Option<usize> = None;
                let len = self.merge_files.len();

                for (i, path) in self.merge_files.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{}.", i + 1))
                                .monospace()
                                .color(pal.muted),
                        );
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("file.pdf");
                        ui.label(RichText::new(name).color(pal.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() {
                                remove_idx = Some(i);
                            }
                            if ui
                                .add_enabled(i + 1 < len, egui::Button::new("Down").small())
                                .clicked()
                            {
                                move_down = Some(i);
                            }
                            if ui
                                .add_enabled(i > 0, egui::Button::new("Up").small())
                                .clicked()
                            {
                                move_up = Some(i);
                            }
                        });
                    });
                    ui.separator();
                }

                if let Some(i) = move_up {
                    self.merge_files.swap(i, i - 1);
                } else if let Some(i) = move_down {
                    self.merge_files.swap(i, i + 1);
                } else if let Some(i) = remove_idx {
                    self.merge_files.remove(i);
                }
            }
        });

        ui.add_space(12.0);
        let ready = self.merge_files.len() >= 2 && !self.is_busy();
        if primary_button(ui, pal, "Merge & Save PDF...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("merged.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let inputs = self.merge_files.clone();
                self.spawn_job(ctx, true, move || match pdf_ops::merge_pdfs(&inputs, &out) {
                    Ok(msg) => JobOutcome::Message {
                        ok: true,
                        text: msg,
                        output_path: Some(out),
                    },
                    Err(e) => JobOutcome::Message {
                        ok: false,
                        text: e,
                        output_path: None,
                    },
                });
            }
        }
    }

    pub fn ui_split(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Split Options", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut self.split_mode_all,
                    false,
                    "Extract specific pages into 1 PDF",
                );
                ui.add_space(12.0);
                ui.radio_value(
                    &mut self.split_mode_all,
                    true,
                    "Split every page into separate PDFs",
                );
            });

            if !self.split_mode_all {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Pages to extract:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.split_ranges)
                            .hint_text("e.g. 1-3, 5, 8-10")
                            .desired_width(220.0),
                    );
                });
            }
        });

        ui.add_space(12.0);
        let ready = self.active_pdf.is_some() && !self.is_busy();
        let btn_lbl = if self.split_mode_all {
            "Choose Output Folder & Split All..."
        } else {
            "Extract & Save PDF..."
        };
        if primary_button(ui, pal, btn_lbl, ready) {
            let input = self.active_pdf.clone().unwrap();
            if self.split_mode_all {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.spawn_job(ctx, true, move || {
                        match pdf_ops::split_all_pages(&input, &dir) {
                            Ok(msg) => JobOutcome::Message {
                                ok: true,
                                text: msg,
                                output_path: Some(dir),
                            },
                            Err(e) => JobOutcome::Message {
                                ok: false,
                                text: e,
                                output_path: None,
                            },
                        }
                    });
                }
            } else if let Some(out) = rfd::FileDialog::new()
                .set_file_name("extracted.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let ranges = self.split_ranges.clone();
                self.spawn_job(ctx, true, move || {
                    match pdf_ops::extract_pages(&input, &out, &ranges) {
                        Ok(msg) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }

    pub fn ui_rotate(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Rotation Settings", |ui| {
            ui.horizontal(|ui| {
                ui.label("Rotate clockwise by:");
                ui.radio_value(&mut self.rotate_degrees, 90, "90°");
                ui.radio_value(&mut self.rotate_degrees, 180, "180°");
                ui.radio_value(&mut self.rotate_degrees, 270, "270° (90° CCW)");
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Pages:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.rotate_ranges)
                        .hint_text("all or e.g. 1-3, 5")
                        .desired_width(220.0),
                );
            });
        });

        ui.add_space(12.0);
        let ready = self.active_pdf.is_some() && !self.is_busy();
        if primary_button(ui, pal, "Rotate & Save PDF...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("rotated.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.active_pdf.clone().unwrap();
                let ranges = self.rotate_ranges.clone();
                let deg = self.rotate_degrees;
                self.spawn_job(ctx, true, move || {
                    match pdf_ops::rotate_pages(&input, &out, &ranges, deg) {
                        Ok(msg) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }

    pub fn ui_delete_reorder(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Page Operation", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.delete_mode, true, "Delete specific pages");
                ui.add_space(12.0);
                ui.radio_value(&mut self.delete_mode, false, "Reorder pages");
            });
            ui.add_space(8.0);

            if self.delete_mode {
                ui.horizontal(|ui| {
                    ui.label("Pages to delete:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.delete_ranges)
                            .hint_text("e.g. 2, 4-6")
                            .desired_width(240.0),
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label("New page order:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.reorder_spec)
                            .hint_text("e.g. 3, 1, 2 or reverse")
                            .desired_width(240.0),
                    );
                });
            }
        });

        ui.add_space(12.0);
        let ready = self.active_pdf.is_some() && !self.is_busy();
        let lbl = if self.delete_mode {
            "Delete Pages & Save..."
        } else {
            "Reorder Pages & Save..."
        };
        if primary_button(ui, pal, lbl, ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("edited.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.active_pdf.clone().unwrap();
                let is_del = self.delete_mode;
                let del_spec = self.delete_ranges.clone();
                let ord_spec = self.reorder_spec.clone();
                self.spawn_job(ctx, true, move || {
                    let res = if is_del {
                        pdf_ops::delete_pages(&input, &out, &del_spec)
                    } else {
                        pdf_ops::reorder_pages(&input, &out, &ord_spec)
                    };
                    match res {
                        Ok(msg) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }

    pub fn ui_compress(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Optimization Options", |ui| {
            ui.checkbox(
                &mut self.compress_strip_meta,
                "Also strip document metadata (Title, Author, Creator) for privacy & smaller size",
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Losslessly prunes unused PDF objects, removes empty streams, renumbers object tables, and applies Flate compression.",
                )
                .size(12.0)
                .color(pal.muted),
            );
        });

        ui.add_space(12.0);
        let ready = self.active_pdf.is_some() && !self.is_busy();
        if primary_button(ui, pal, "Compress & Save PDF...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("optimized.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.active_pdf.clone().unwrap();
                let strip = self.compress_strip_meta;
                self.spawn_job(ctx, true, move || {
                    match pdf_ops::compress_pdf(&input, &out, strip) {
                        Ok((_, _, msg)) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }

    pub fn ui_watermark(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Watermark Style", |ui| {
            ui.horizontal(|ui| {
                ui.label("Text:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.wm_text)
                        .hint_text("CONFIDENTIAL")
                        .desired_width(240.0),
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Placement:");
                ui.radio_value(&mut self.wm_diagonal, true, "Diagonal Center");
                ui.radio_value(&mut self.wm_diagonal, false, "Top Header");
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Font size:");
                ui.add(egui::Slider::new(&mut self.wm_font_size, 14.0..=96.0).suffix(" pt"));
                ui.add_space(16.0);
                ui.label("Opacity:");
                ui.add(egui::Slider::new(&mut self.wm_opacity, 0.10..=0.85));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Pages:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.wm_ranges)
                        .hint_text("all or e.g. 1-5")
                        .desired_width(200.0),
                );
            });
        });

        ui.add_space(12.0);
        let ready =
            self.active_pdf.is_some() && !self.wm_text.trim().is_empty() && !self.is_busy();
        if primary_button(ui, pal, "Apply Watermark & Save...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("watermarked.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.active_pdf.clone().unwrap();
                let text = self.wm_text.clone();
                let fs = self.wm_font_size;
                let diag = self.wm_diagonal;
                let op = self.wm_opacity;
                let ranges = self.wm_ranges.clone();
                self.spawn_job(ctx, true, move || {
                    match pdf_ops::add_watermark(&input, &out, &text, fs, diag, op, &ranges) {
                        Ok(msg) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }

    pub fn ui_page_numbers(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Page Number Settings", |ui| {
            ui.horizontal(|ui| {
                ui.label("Position:");
                egui::ComboBox::from_id_salt("pn_pos")
                    .selected_text(self.pn_pos.label())
                    .show_ui(ui, |ui| {
                        for p in [
                            PageNumPosition::BottomCenter,
                            PageNumPosition::BottomRight,
                            PageNumPosition::BottomLeft,
                            PageNumPosition::TopRight,
                        ] {
                            ui.selectable_value(&mut self.pn_pos, p, p.label());
                        }
                    });
                ui.add_space(16.0);
                ui.label("Format:");
                egui::ComboBox::from_id_salt("pn_fmt")
                    .selected_text(self.pn_fmt.label())
                    .show_ui(ui, |ui| {
                        for f in [
                            PageNumFormat::PageNOfTotal,
                            PageNumFormat::NumberOfTotal,
                            PageNumFormat::NumberOnly,
                        ] {
                            ui.selectable_value(&mut self.pn_fmt, f, f.label());
                        }
                    });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Start at:");
                ui.add(egui::DragValue::new(&mut self.pn_start).range(1..=9999));
                ui.add_space(16.0);
                ui.label("Font size:");
                ui.add(egui::Slider::new(&mut self.pn_font_size, 8.0..=20.0).suffix(" pt"));
            });
        });

        ui.add_space(12.0);
        let ready = self.active_pdf.is_some() && !self.is_busy();
        if primary_button(ui, pal, "Add Page Numbers & Save...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("numbered.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.active_pdf.clone().unwrap();
                let pos = self.pn_pos;
                let fmt = self.pn_fmt;
                let start = self.pn_start;
                let fs = self.pn_font_size;
                self.spawn_job(ctx, true, move || {
                    match pdf_ops::add_page_numbers(&input, &out, pos, fmt, start, fs) {
                        Ok(msg) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }

    pub fn ui_extract_text(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Extract Text", |ui| {
            ui.horizontal(|ui| {
                ui.label("Pages:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.text_ranges)
                        .hint_text("all or e.g. 1-3")
                        .desired_width(180.0),
                );
                let ready = self.active_pdf.is_some() && !self.is_busy();
                if primary_button(ui, pal, "Extract Text", ready) {
                    let input = self.active_pdf.clone().unwrap();
                    let ranges = self.text_ranges.clone();
                    self.spawn_job(ctx, true, move || {
                        JobOutcome::TextExtracted(pdf_ops::extract_text(&input, &ranges))
                    });
                }

                if !self.extracted_text.is_empty() {
                    if ui.button("Copy").clicked() {
                        ctx.copy_text(self.extracted_text.clone());
                        self.set_banner(true, "Copied extracted text to clipboard.", None);
                    }
                    if ui.button("Save .txt...").clicked() {
                        if let Some(out) = rfd::FileDialog::new()
                            .set_file_name("extracted.txt")
                            .add_filter("Text File", &["txt"])
                            .save_file()
                        {
                            match std::fs::write(&out, &self.extracted_text) {
                                Ok(_) => self.set_banner(
                                    true,
                                    format!("Saved text to {}", out.display()),
                                    Some(out),
                                ),
                                Err(e) => self.set_banner(
                                    false,
                                    format!("Failed to save: {}", e),
                                    None,
                                ),
                            }
                        }
                    }
                }
            });

            if !self.extracted_text.is_empty() {
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.extracted_text)
                                .desired_width(f32::INFINITY)
                                .desired_rows(15)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
            }
        });
    }

    pub fn ui_images_to_pdf(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Select Images (PNG, JPG, WebP)", |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.is_busy(), egui::Button::new("+ Add Images..."))
                    .clicked()
                {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                        .pick_files()
                    {
                        self.image_files.extend(files);
                    }
                }
                if !self.image_files.is_empty() && ui.button("Clear List").clicked() {
                    self.image_files.clear();
                    self.banner = None;
                }
                ui.checkbox(&mut self.images_fit_a4, "Fit each image onto A4 page");
            });

            ui.add_space(8.0);
            if self.image_files.is_empty() {
                ui.label(
                    RichText::new("No images added yet — click Add Images or drag & drop here.")
                        .color(pal.muted),
                );
            } else {
                let mut remove_idx = None;
                for (i, path) in self.image_files.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{}.", i + 1))
                                .monospace()
                                .color(pal.muted),
                        );
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("image");
                        ui.label(RichText::new(name).color(pal.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Remove").clicked() {
                                remove_idx = Some(i);
                            }
                        });
                    });
                    ui.separator();
                }
                if let Some(i) = remove_idx {
                    self.image_files.remove(i);
                }
            }
        });

        ui.add_space(12.0);
        let ready = !self.image_files.is_empty() && !self.is_busy();
        if primary_button(ui, pal, "Create PDF from Images...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("images.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let imgs = self.image_files.clone();
                let fit = self.images_fit_a4;
                self.spawn_job(ctx, true, move || {
                    match pdf_ops::images_to_pdf(&imgs, &out, fit) {
                        Ok(msg) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }

    pub fn ui_metadata(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        if let Some(meta) = &mut self.meta_info {
            section_card(ui, pal, "Document Properties & Metadata", |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Pages:").color(pal.muted));
                    ui.label(RichText::new(meta.page_count.to_string()).strong());
                    ui.add_space(16.0);
                    ui.label(RichText::new("Size:").color(pal.muted));
                    ui.label(RichText::new(format_bytes(meta.file_size)).strong());
                    ui.add_space(16.0);
                    ui.label(RichText::new("PDF Version:").color(pal.muted));
                    ui.label(RichText::new(&meta.version).strong());
                    ui.add_space(16.0);
                    ui.label(RichText::new("Encrypted:").color(pal.muted));
                    ui.label(
                        RichText::new(if meta.encrypted { "Yes" } else { "No" }).strong(),
                    );
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                egui::Grid::new("meta_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Title:");
                        ui.add(egui::TextEdit::singleline(&mut meta.title).desired_width(360.0));
                        ui.end_row();
                        ui.label("Author:");
                        ui.add(egui::TextEdit::singleline(&mut meta.author).desired_width(360.0));
                        ui.end_row();
                        ui.label("Subject:");
                        ui.add(egui::TextEdit::singleline(&mut meta.subject).desired_width(360.0));
                        ui.end_row();
                        ui.label("Keywords:");
                        ui.add(egui::TextEdit::singleline(&mut meta.keywords).desired_width(360.0));
                        ui.end_row();
                        ui.label("Creator:");
                        ui.add(egui::TextEdit::singleline(&mut meta.creator).desired_width(360.0));
                        ui.end_row();
                        ui.label("Producer:");
                        ui.add(egui::TextEdit::singleline(&mut meta.producer).desired_width(360.0));
                        ui.end_row();
                    });
            });

            ui.add_space(12.0);
            let meta_clone = self.meta_info.clone().unwrap();
            let ready = self.active_pdf.is_some() && !self.is_busy();
            ui.horizontal(|ui| {
                if primary_button(ui, pal, "Save Updated Metadata...", ready) {
                    if let Some(out) = rfd::FileDialog::new()
                        .set_file_name("updated_metadata.pdf")
                        .add_filter("PDF Document", &["pdf"])
                        .save_file()
                    {
                        let input = self.active_pdf.clone().unwrap();
                        self.spawn_job(ctx, true, move || {
                            match pdf_ops::update_metadata(&input, &out, &meta_clone, false) {
                                Ok(msg) => JobOutcome::Message {
                                    ok: true,
                                    text: msg,
                                    output_path: Some(out),
                                },
                                Err(e) => JobOutcome::Message {
                                    ok: false,
                                    text: e,
                                    output_path: None,
                                },
                            }
                        });
                    }
                }
                ui.add_space(8.0);
                if ui
                    .add_enabled(ready, egui::Button::new("Strip All Metadata & Save..."))
                    .clicked()
                {
                    if let Some(out) = rfd::FileDialog::new()
                        .set_file_name("clean_no_metadata.pdf")
                        .add_filter("PDF Document", &["pdf"])
                        .save_file()
                    {
                        let input = self.active_pdf.clone().unwrap();
                        let meta_empty = PdfMetadataInfo::default();
                        self.spawn_job(ctx, true, move || {
                            match pdf_ops::update_metadata(&input, &out, &meta_empty, true) {
                                Ok(msg) => JobOutcome::Message {
                                    ok: true,
                                    text: msg,
                                    output_path: Some(out),
                                },
                                Err(e) => JobOutcome::Message {
                                    ok: false,
                                    text: e,
                                    output_path: None,
                                },
                            }
                        });
                    }
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Loading PDF metadata...").color(pal.muted));
            });
        }
    }

    pub fn ui_unlock(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "Enter Password", |ui| {
            ui.horizontal(|ui| {
                ui.label("Password:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.unlock_password)
                        .password(true)
                        .desired_width(240.0),
                );
            });
        });

        ui.add_space(12.0);
        let ready = self.active_pdf.is_some() && !self.is_busy();
        if primary_button(ui, pal, "Unlock & Save PDF...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("unlocked.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.active_pdf.clone().unwrap();
                let pwd = self.unlock_password.clone();
                self.spawn_job(ctx, true, move || {
                    match pdf_ops::unlock_pdf(&input, &out, &pwd) {
                        Ok(msg) => JobOutcome::Message {
                            ok: true,
                            text: msg,
                            output_path: Some(out),
                        },
                        Err(e) => JobOutcome::Message {
                            ok: false,
                            text: e,
                            output_path: None,
                        },
                    }
                });
            }
        }
    }
}
