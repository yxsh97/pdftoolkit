#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};
use rust_pdf_toolkit::pdf_ops::{self, format_bytes};
use rust_pdf_toolkit::{pdf_viewer, sys_util};
use std::path::PathBuf;
use std::time::Duration;
use ui::{apply_visuals, JobOutcome, Palette, PdfToolkitApp, Screen, Tool};

impl eframe::App for PdfToolkitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_job(ctx);
        self.handle_dropped_files(ctx);

        if self.needs_initial_inspect && !self.is_busy() {
            self.needs_initial_inspect = false;
            if let Some(path) = self.active_pdf.clone() {
                self.spawn_job(ctx, false, move || {
                    JobOutcome::MetadataLoaded(pdf_ops::inspect_pdf(&path))
                });
            }
        }

        if self.screen == Screen::ToolView(Tool::View)
            && self.viewer_needs_render
            && self.active_pdf.is_some()
            && !self.is_busy()
        {
            self.request_viewer_render(ctx);
        }

        if self.screen == Screen::ToolView(Tool::View) {
            let toggle_fs = ctx.input(|i| i.key_pressed(egui::Key::F11));
            let esc_fs = self.viewer_fullscreen && ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if toggle_fs {
                self.viewer_fullscreen = !self.viewer_fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.viewer_fullscreen));
            } else if esc_fs {
                self.viewer_fullscreen = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
        } else if self.viewer_fullscreen {
            self.viewer_fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }

        if self.last_ram_check.elapsed() >= Duration::from_secs(2) {
            self.ram_mb = sys_util::current_ram_mb();
            self.last_ram_check = std::time::Instant::now();
        }

        let pal = Palette::from_dark(self.dark_mode);
        apply_visuals(ctx, self.dark_mode, &pal);

        let in_fullscreen_viewer =
            self.screen == Screen::ToolView(Tool::View) && self.viewer_fullscreen;

        if !in_fullscreen_viewer {
            egui::TopBottomPanel::top("top_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(pal.header)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .inner_margin(Margin::symmetric(18, 10)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if let Screen::ToolView(_) = self.screen {
                            let back_lbl = if self.active_pdf.is_some() {
                                "← Back to Options"
                            } else {
                                "← Back"
                            };
                            let back_btn = egui::Button::new(
                                RichText::new(back_lbl).strong().color(pal.accent),
                            )
                            .fill(pal.accent_soft)
                            .stroke(Stroke::new(1.0_f32, pal.accent))
                            .corner_radius(CornerRadius::same(7));
                            if ui.add_enabled(!self.is_busy(), back_btn).clicked() {
                                self.go_back(ctx);
                            }
                            ui.add_space(10.0);
                        }

                        ui.label(
                            RichText::new("Offline PDF Toolkit")
                                .strong()
                                .size(16.5)
                                .color(pal.text),
                        );

                        if let Some(pdf_path) = self.active_pdf.clone() {
                            ui.add_space(12.0);
                            let name = pdf_path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("PDF");
                            let meta_bits = match (self.active_pdf_pages, self.active_pdf_size) {
                                (Some(pg), Some(sz)) => {
                                    format!("{}  •  {} pages  •  {}", name, pg, format_bytes(sz))
                                }
                                (Some(pg), None) => format!("{}  •  {} pages", name, pg),
                                (None, Some(sz)) => format!("{}  •  {}", name, format_bytes(sz)),
                                _ => name.to_string(),
                            };

                            egui::Frame::NONE
                                .fill(pal.card_hover)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(10, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(meta_bits).size(12.5).color(pal.text),
                                        );
                                        if ui
                                            .add_enabled(
                                                !self.is_busy(),
                                                egui::Button::new(
                                                    RichText::new("Close")
                                                        .size(11.5)
                                                        .color(pal.danger),
                                                )
                                                .small(),
                                            )
                                            .clicked()
                                        {
                                            self.close_pdf(ctx);
                                        }
                                    });
                                });
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let theme_lbl = if self.dark_mode { "Light" } else { "Dark" };
                            if ui.small_button(theme_lbl).clicked() {
                                self.dark_mode = !self.dark_mode;
                                sys_util::save_dark_mode(self.dark_mode);
                            }
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(format!("RAM: {:.1} MB", self.ram_mb))
                                    .size(11.5)
                                    .monospace()
                                    .color(pal.muted),
                            );
                        });
                    });
                });
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg)
                    .inner_margin(if in_fullscreen_viewer {
                        Margin::symmetric(14, 10)
                    } else {
                        Margin::symmetric(28, 22)
                    }),
            )
            .show(ctx, |ui| {
                if let Some(st) = self.banner.clone() {
                    let busy = self.is_busy();
                    let banner_col = if busy {
                        pal.accent
                    } else if st.ok {
                        pal.success
                    } else {
                        pal.danger
                    };
                    let mut dismiss = false;
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(
                            banner_col.r(),
                            banner_col.g(),
                            banner_col.b(),
                            22,
                        ))
                        .stroke(Stroke::new(1.0_f32, banner_col))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if busy {
                                    ui.spinner();
                                }
                                ui.label(RichText::new(&st.text).color(banner_col).size(13.0));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if !busy && ui.small_button("×").clicked() {
                                            dismiss = true;
                                        }
                                        if let Some(out) = st.output_path.clone() {
                                            if ui.small_button("Open in Explorer").clicked() {
                                                sys_util::reveal_in_explorer(&out);
                                            }
                                        }
                                    },
                                );
                            });
                        });
                    if dismiss {
                        self.banner = None;
                    }
                    ui.add_space(12.0);
                }

                match self.screen {
                    Screen::Home => self.ui_home(ctx, ui, &pal),
                    Screen::ActionHub => self.ui_action_hub(ctx, ui, &pal),
                    Screen::ToolView(tool) => {
                        if tool == Tool::View {
                            self.ui_view_pdf(ctx, ui, &pal);
                        } else {
                            ui.label(
                                RichText::new(tool.label())
                                    .strong()
                                    .size(21.0)
                                    .color(pal.text),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(tool.short_desc())
                                    .size(13.0)
                                    .color(pal.muted),
                            );
                            ui.add_space(14.0);

                            egui::ScrollArea::vertical()
                                .id_salt(("tool_scroll", tool))
                                .auto_shrink([false, false])
                                .show(ui, |ui| match tool {
                                    Tool::View => {}
                                    Tool::Split => self.ui_split(ctx, ui, &pal),
                                    Tool::Rotate => self.ui_rotate(ctx, ui, &pal),
                                    Tool::DeleteReorder => self.ui_delete_reorder(ctx, ui, &pal),
                                    Tool::Compress => self.ui_compress(ctx, ui, &pal),
                                    Tool::Watermark => self.ui_watermark(ctx, ui, &pal),
                                    Tool::PageNumbers => self.ui_page_numbers(ctx, ui, &pal),
                                    Tool::ExtractText => self.ui_extract_text(ctx, ui, &pal),
                                    Tool::Metadata => self.ui_metadata(ctx, ui, &pal),
                                    Tool::Unlock => self.ui_unlock(ctx, ui, &pal),
                                    Tool::Merge => self.ui_merge(ctx, ui, &pal),
                                    Tool::ImagesToPdf => self.ui_images_to_pdf(ctx, ui, &pal),
                                });
                        }
                    }
                }
            });
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).and_then(|s| s.to_str()) == Some("--render-page") {
        match pdf_viewer::run_render_helper_cli(&args[2..]) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Offline PDF Toolkit")
        .with_inner_size([980.0, 660.0])
        .with_min_inner_size([740.0, 520.0]);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: false,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "Offline PDF Toolkit",
        options,
        Box::new(|_cc| Ok(Box::new(PdfToolkitApp::default()))),
    ) {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let log_dir = PathBuf::from(appdata).join("rust-pdf-toolkit");
            let _ = std::fs::create_dir_all(&log_dir);
            let _ = std::fs::write(log_dir.join("last_error.log"), format!("{:?}\n", err));
        }
        return Err(err);
    }
    Ok(())
}
