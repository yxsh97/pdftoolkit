#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pdf_ops;
mod pdf_viewer;
mod sys_util;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use pdf_ops::{format_bytes, PageNumFormat, PageNumPosition, PdfMetadataInfo};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tool {
    View,
    Merge,
    Split,
    Rotate,
    DeleteReorder,
    Compress,
    Watermark,
    PageNumbers,
    ExtractText,
    ImagesToPdf,
    Metadata,
    Unlock,
}

impl Tool {
    fn all() -> [Tool; 12] {
        [
            Tool::View,
            Tool::Merge,
            Tool::Split,
            Tool::Rotate,
            Tool::DeleteReorder,
            Tool::Compress,
            Tool::Watermark,
            Tool::PageNumbers,
            Tool::ExtractText,
            Tool::ImagesToPdf,
            Tool::Metadata,
            Tool::Unlock,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            Tool::View => "View PDF",
            Tool::Merge => "Merge PDFs",
            Tool::Split => "Split / Extract",
            Tool::Rotate => "Rotate Pages",
            Tool::DeleteReorder => "Delete & Reorder",
            Tool::Compress => "Compress / Optimize",
            Tool::Watermark => "Watermark",
            Tool::PageNumbers => "Page Numbers",
            Tool::ExtractText => "Extract Text",
            Tool::ImagesToPdf => "Images to PDF",
            Tool::Metadata => "Inspect & Metadata",
            Tool::Unlock => "Unlock PDF",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Tool::View => "Open and read PDF documents offline with page navigation, zoom, and fullscreen view.",
            Tool::Merge => "Combine multiple PDF documents into a single file in your chosen order.",
            Tool::Split => "Extract specific page ranges into a new PDF, or split every page into separate files.",
            Tool::Rotate => "Rotate all pages or specific page ranges by 90°, 180°, or 270° clockwise.",
            Tool::DeleteReorder => "Remove unwanted pages or rearrange pages into any custom order.",
            Tool::Compress => "Prune unused objects and compress PDF streams to reduce file size offline.",
            Tool::Watermark => "Stamp a clean diagonal or header text watermark across selected pages.",
            Tool::PageNumbers => "Add clean page numbers (e.g., Page 1 of 10) to every page.",
            Tool::ExtractText => "Extract readable plain text from any PDF page range to copy or save as .txt.",
            Tool::ImagesToPdf => "Convert PNG, JPEG, or WebP images into a compact, multi-page PDF.",
            Tool::Metadata => "Inspect PDF properties, edit Title/Author/Keywords, or strip all metadata for privacy.",
            Tool::Unlock => "Remove password protection from an encrypted PDF using its password.",
        }
    }
}

#[derive(Clone, Debug)]
struct ToolStatus {
    ok: bool,
    text: String,
    output_path: Option<PathBuf>,
}

enum JobOutcome {
    Message {
        ok: bool,
        text: String,
        output_path: Option<PathBuf>,
    },
    MetadataLoaded(Tool, Result<PdfMetadataInfo, String>),
    TextExtracted(Result<String, String>),
    PageRendered(Result<pdf_viewer::RenderedPage, String>),
}

struct Palette {
    bg: Color32,
    sidebar: Color32,
    card: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    accent_soft: Color32,
    success: Color32,
    danger: Color32,
}

impl Palette {
    fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_rgb(20, 22, 27),
                sidebar: Color32::from_rgb(26, 29, 36),
                card: Color32::from_rgb(31, 35, 43),
                border: Color32::from_rgb(52, 58, 70),
                text: Color32::from_rgb(238, 241, 246),
                muted: Color32::from_rgb(152, 162, 179),
                accent: Color32::from_rgb(59, 130, 246),
                accent_soft: Color32::from_rgba_unmultiplied(59, 130, 246, 38),
                success: Color32::from_rgb(34, 197, 94),
                danger: Color32::from_rgb(244, 63, 94),
            }
        } else {
            Self {
                bg: Color32::from_rgb(246, 248, 251),
                sidebar: Color32::from_rgb(255, 255, 255),
                card: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(222, 228, 237),
                text: Color32::from_rgb(23, 29, 39),
                muted: Color32::from_rgb(100, 113, 132),
                accent: Color32::from_rgb(37, 99, 235),
                accent_soft: Color32::from_rgba_unmultiplied(37, 99, 235, 24),
                success: Color32::from_rgb(22, 163, 74),
                danger: Color32::from_rgb(220, 38, 38),
            }
        }
    }
}

struct PdfToolkitApp {
    tool: Tool,
    dark_mode: bool,

    // Per-tool isolated single-PDF input (selecting a PDF in one tool never affects other tools)
    tool_inputs: HashMap<Tool, PathBuf>,
    tool_pages: HashMap<Tool, usize>,

    // Merge / Images multi-file lists
    merge_files: Vec<PathBuf>,
    image_files: Vec<PathBuf>,
    images_fit_a4: bool,

    // Split
    split_mode_all: bool,
    split_ranges: String,

    // Rotate
    rotate_ranges: String,
    rotate_degrees: i64,

    // Delete & Reorder
    delete_mode: bool,
    delete_ranges: String,
    reorder_spec: String,

    // Compress
    compress_strip_meta: bool,

    // Watermark
    wm_text: String,
    wm_font_size: f32,
    wm_diagonal: bool,
    wm_shade: f32,
    wm_ranges: String,

    // Page Numbers
    pn_pos: PageNumPosition,
    pn_fmt: PageNumFormat,
    pn_start: u32,
    pn_font_size: f32,

    // Extract Text
    text_ranges: String,
    extracted_text: String,

    // Metadata
    meta_info: Option<PdfMetadataInfo>,

    // Unlock
    unlock_password: String,

    // Built-in PDF Viewer (only 1 rendered page texture in memory at a time)
    viewer_page: u32, // 0-based
    viewer_total_pages: u32,
    viewer_zoom: f32,
    viewer_fit_width: bool,
    viewer_page_input: String,
    viewer_password: String,
    viewer_texture: Option<egui::TextureHandle>,
    viewer_page_dims: [f32; 2],
    viewer_needs_render: bool,
    viewer_fullscreen: bool,

    // Background worker & per-tool status (completely isolated per feature)
    job_rx: Option<Receiver<JobOutcome>>,
    job_tool: Option<Tool>,
    tool_status: HashMap<Tool, ToolStatus>,

    // Lazy RAM readout (updated only every ~2s on interaction / repaint, zero idle polling)
    ram_mb: f64,
    last_ram_check: Instant,
}

impl Default for PdfToolkitApp {
    fn default() -> Self {
        let initial_cli_pdf = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|p| p.is_file() && is_pdf(p));

        let has_cli = initial_cli_pdf.is_some();

        let mut tool_inputs = HashMap::new();
        if let Some(cli_pdf) = initial_cli_pdf {
            tool_inputs.insert(Tool::View, cli_pdf);
        }

        Self {
            tool: Tool::View,
            dark_mode: sys_util::load_dark_mode(),
            tool_inputs,
            tool_pages: HashMap::new(),
            merge_files: Vec::new(),
            image_files: Vec::new(),
            images_fit_a4: true,
            split_mode_all: false,
            split_ranges: "1-3".to_string(),
            rotate_ranges: "all".to_string(),
            rotate_degrees: 90,
            delete_mode: true,
            delete_ranges: "1".to_string(),
            reorder_spec: "reverse".to_string(),
            compress_strip_meta: false,
            wm_text: "CONFIDENTIAL".to_string(),
            wm_font_size: 48.0,
            wm_diagonal: true,
            wm_shade: 0.25,
            wm_ranges: "all".to_string(),
            pn_pos: PageNumPosition::BottomCenter,
            pn_fmt: PageNumFormat::PageNOfTotal,
            pn_start: 1,
            pn_font_size: 11.0,
            text_ranges: "all".to_string(),
            extracted_text: String::new(),
            meta_info: None,
            unlock_password: String::new(),
            viewer_page: 0,
            viewer_total_pages: 0,
            viewer_zoom: 1.0,
            viewer_fit_width: true,
            viewer_page_input: "1".to_string(),
            viewer_password: String::new(),
            viewer_texture: None,
            viewer_page_dims: [0.0, 0.0],
            viewer_needs_render: has_cli,
            viewer_fullscreen: false,
            job_rx: None,
            job_tool: None,
            tool_status: HashMap::new(),
            ram_mb: sys_util::current_ram_mb(),
            last_ram_check: Instant::now(),
        }
    }
}

impl PdfToolkitApp {
    fn is_busy(&self) -> bool {
        self.job_rx.is_some()
    }

    fn is_current_tool_busy(&self) -> bool {
        self.job_rx.is_some() && self.job_tool == Some(self.tool)
    }

    fn set_tool_status(&mut self, tool: Tool, ok: bool, text: String, output_path: Option<PathBuf>) {
        self.tool_status.insert(
            tool,
            ToolStatus {
                ok,
                text,
                output_path,
            },
        );
    }

    fn spawn_job<F>(&mut self, ctx: &egui::Context, f: F)
    where
        F: FnOnce() -> JobOutcome + Send + 'static,
    {
        self.spawn_job_for(ctx, self.tool, true, f);
    }

    fn spawn_job_for<F>(&mut self, ctx: &egui::Context, target_tool: Tool, show_progress: bool, f: F)
    where
        F: FnOnce() -> JobOutcome + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.job_rx = Some(rx);
        self.job_tool = Some(target_tool);
        if show_progress {
            self.set_tool_status(target_tool, true, "Processing offline...".to_string(), None);
        }

        std::thread::spawn(move || {
            let outcome = f();
            let _ = tx.send(outcome);
            ctx_clone.request_repaint();
        });
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.job_rx {
            if let Ok(outcome) = rx.try_recv() {
                let finished_tool = self.job_tool.unwrap_or(self.tool);
                self.job_rx = None;
                self.job_tool = None;
                self.ram_mb = sys_util::current_ram_mb();
                self.last_ram_check = Instant::now();

                match outcome {
                    JobOutcome::Message {
                        ok,
                        text,
                        output_path,
                    } => {
                        self.set_tool_status(finished_tool, ok, text, output_path);
                    }
                    JobOutcome::MetadataLoaded(target_tool, res) => match res {
                        Ok(info) => {
                            self.tool_pages.insert(target_tool, info.page_count);
                            if target_tool == Tool::Metadata {
                                self.meta_info = Some(info);
                            }
                            // Page count is already displayed inline in the file card — no noisy banner needed
                            self.tool_status.remove(&target_tool);
                        }
                        Err(e) => {
                            self.set_tool_status(target_tool, false, e, None);
                        }
                    },
                    JobOutcome::TextExtracted(res) => match res {
                        Ok(txt) => {
                            let chars = txt.chars().count();
                            self.extracted_text = txt;
                            self.set_tool_status(
                                finished_tool,
                                true,
                                format!("Extracted {} characters.", chars),
                                None,
                            );
                        }
                        Err(e) => {
                            self.set_tool_status(finished_tool, false, e, None);
                        }
                    },
                    JobOutcome::PageRendered(res) => match res {
                        Ok(page) => {
                            self.viewer_page = page.page_index;
                            self.viewer_total_pages = page.total_pages;
                            self.tool_pages
                                .insert(Tool::View, page.total_pages as usize);
                            self.viewer_page_input = (page.page_index + 1).to_string();
                            self.viewer_page_dims = [page.page_pt_w, page.page_pt_h];
                            let color_img = egui::ColorImage::from_rgba_unmultiplied(
                                [page.width, page.height],
                                &page.rgba,
                            );
                            // Replace texture handle directly so previous page GPU/RAM memory is freed
                            self.viewer_texture = Some(ctx.load_texture(
                                "pdf_viewer_page",
                                color_img,
                                egui::TextureOptions::LINEAR,
                            ));
                            self.tool_status.remove(&Tool::View);
                            sys_util::trim_working_set();
                            self.ram_mb = sys_util::current_ram_mb();
                        }
                        Err(e) => {
                            self.set_tool_status(Tool::View, false, e, None);
                        }
                    },
                }
            }
        }
    }

    fn current_input(&self) -> Option<&PathBuf> {
        self.tool_inputs.get(&self.tool)
    }

    fn current_input_cloned(&self) -> Option<PathBuf> {
        self.tool_inputs.get(&self.tool).cloned()
    }

    fn current_pages(&self) -> Option<usize> {
        self.tool_pages.get(&self.tool).copied()
    }

    fn remove_current_input(&mut self) {
        let tool = self.tool;
        self.tool_inputs.remove(&tool);
        self.tool_pages.remove(&tool);
        match tool {
            Tool::View => {
                self.viewer_page = 0;
                self.viewer_total_pages = 0;
                self.viewer_page_input = "1".to_string();
                self.viewer_password.clear();
                self.viewer_texture = None;
                self.viewer_page_dims = [0.0, 0.0];
                self.viewer_needs_render = false;
                sys_util::trim_working_set();
                self.ram_mb = sys_util::current_ram_mb();
            }
            Tool::Metadata => {
                self.meta_info = None;
            }
            Tool::ExtractText => {
                self.extracted_text.clear();
            }
            Tool::Unlock => {
                self.unlock_password.clear();
            }
            _ => {}
        }
        self.tool_status.remove(&tool);
    }

    fn request_viewer_render(&mut self, ctx: &egui::Context) {
        let Some(path) = self.tool_inputs.get(&Tool::View).cloned() else {
            return;
        };
        if self.is_busy() {
            self.viewer_needs_render = true;
            return;
        }
        self.viewer_needs_render = false;
        let page_idx = self.viewer_page;
        let pwd = if self.viewer_password.is_empty() {
            None
        } else {
            Some(self.viewer_password.clone())
        };
        // Render at crisp fixed 960px width in an isolated helper process (~5 MB texture, 0 Direct2D RAM in main app)
        self.spawn_job_for(ctx, Tool::View, false, move || {
            JobOutcome::PageRendered(pdf_viewer::render_pdf_page(
                &path,
                page_idx,
                960,
                pwd.as_deref(),
            ))
        });
    }

    fn set_single_input(&mut self, ctx: &egui::Context, path: PathBuf) {
        let tool = self.tool;
        self.tool_inputs.insert(tool, path.clone());
        self.tool_pages.remove(&tool);
        self.tool_status.remove(&tool);

        if tool == Tool::View {
            self.viewer_page = 0;
            self.viewer_total_pages = 0;
            self.viewer_page_input = "1".to_string();
            self.viewer_password.clear();
            self.viewer_texture = None;
            self.request_viewer_render(ctx);
        } else {
            if tool == Tool::Metadata {
                self.meta_info = None;
            } else if tool == Tool::ExtractText {
                self.extracted_text.clear();
            } else if tool == Tool::Unlock {
                self.unlock_password.clear();
            }
            self.spawn_job_for(ctx, tool, false, move || {
                JobOutcome::MetadataLoaded(tool, pdf_ops::inspect_pdf(&path))
            });
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }

        match self.tool {
            Tool::Merge => {
                let mut added = 0;
                for p in dropped {
                    if is_pdf(&p) {
                        self.merge_files.push(p);
                        added += 1;
                    }
                }
                if added == 0 {
                    self.set_tool_status(
                        Tool::Merge,
                        false,
                        "Please drop .pdf files to merge.".to_string(),
                        None,
                    );
                } else {
                    self.tool_status.remove(&Tool::Merge);
                }
            }
            Tool::ImagesToPdf => {
                let mut added = 0;
                for p in dropped {
                    if is_image(&p) {
                        self.image_files.push(p);
                        added += 1;
                    }
                }
                if added == 0 {
                    self.set_tool_status(
                        Tool::ImagesToPdf,
                        false,
                        "Please drop PNG, JPG, or WebP images.".to_string(),
                        None,
                    );
                } else {
                    self.tool_status.remove(&Tool::ImagesToPdf);
                }
            }
            cur_tool => {
                if let Some(first_pdf) = dropped.into_iter().find(|p| is_pdf(p)) {
                    self.set_single_input(ctx, first_pdf);
                } else {
                    self.set_tool_status(
                        cur_tool,
                        false,
                        "Please drop a .pdf file here.".to_string(),
                        None,
                    );
                }
            }
        }
    }
}

impl eframe::App for PdfToolkitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_job(ctx);
        self.handle_dropped_files(ctx);

        // Trigger deferred page render when entering View PDF or after startup CLI arg
        if self.tool == Tool::View
            && self.viewer_needs_render
            && self.tool_inputs.contains_key(&Tool::View)
            && !self.is_busy()
        {
            self.request_viewer_render(ctx);
        }

        // Update RAM readout lazily (only when UI repaints and at least 2s passed)
        if self.last_ram_check.elapsed() >= Duration::from_secs(2) {
            self.ram_mb = sys_util::current_ram_mb();
            self.last_ram_check = Instant::now();
        }

        // Fullscreen shortcuts in View PDF (F11 toggles, Escape exits)
        if self.tool == Tool::View {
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

        let pal = Palette::from_dark(self.dark_mode);
        apply_visuals(ctx, self.dark_mode, &pal);

        let in_fullscreen_viewer = self.tool == Tool::View && self.viewer_fullscreen;

        // Left Sidebar (hidden in View PDF fullscreen mode)
        if !in_fullscreen_viewer {
        egui::SidePanel::left("toolkit_sidebar")
            .resizable(false)
            .exact_width(228.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.sidebar)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(Margin::symmetric(12, 14)),
            )
            .show(ctx, |ui| {
                ui.label(RichText::new("PDF Toolkit").strong().size(19.0).color(pal.text));
                ui.label(
                    RichText::new("100% Offline")
                        .size(11.5)
                        .color(pal.muted),
                );
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 86.0).max(160.0))
                    .show(ui, |ui| {
                        for t in Tool::all() {
                            let active = self.tool == t;
                            let btn = egui::Button::new(
                                RichText::new(t.label())
                                    .size(13.5)
                                    .strong()
                                    .color(if active { pal.accent } else { pal.text }),
                            )
                            .fill(if active {
                                pal.accent_soft
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(ui.available_width(), 32.0));

                            if ui.add(btn).clicked() {
                                if self.tool == Tool::View && t != Tool::View {
                                    // Free rendered page texture when leaving the viewer
                                    self.viewer_texture = None;
                                    self.viewer_needs_render =
                                        self.tool_inputs.contains_key(&Tool::View);
                                    sys_util::trim_working_set();
                                    self.ram_mb = sys_util::current_ram_mb();
                                }
                                self.tool = t;
                            }
                            ui.add_space(2.0);
                        }
                    });

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("RAM: {:.1} MB", self.ram_mb))
                                .size(11.5)
                                .monospace()
                                .color(pal.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let lbl = if self.dark_mode { "Light" } else { "Dark" };
                            if ui.small_button(lbl).clicked() {
                                self.dark_mode = !self.dark_mode;
                                sys_util::save_dark_mode(self.dark_mode);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.separator();
                });
            });
        }

        // Main Workspace Panel
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(pal.bg)
                    .inner_margin(if in_fullscreen_viewer {
                        Margin::symmetric(14, 10)
                    } else {
                        Margin::symmetric(24, 20)
                    }),
            )
            .show(ctx, |ui| {
                // Header (hidden in View PDF fullscreen mode to maximize reading space)
                if !in_fullscreen_viewer {
                    ui.label(
                        RichText::new(self.tool.label())
                            .strong()
                            .size(22.0)
                            .color(pal.text),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(self.tool.description())
                            .size(13.0)
                            .color(pal.muted),
                    );
                    ui.add_space(14.0);
                }

                // Per-tool Status / Result Banner (never leaks across tools)
                if let Some(st) = self.tool_status.get(&self.tool).cloned() {
                    let tool_busy = self.is_current_tool_busy();
                    let banner_col = if tool_busy {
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
                                if tool_busy {
                                    ui.spinner();
                                }
                                ui.label(RichText::new(&st.text).color(banner_col).size(13.0));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if !tool_busy && ui.small_button("×").clicked() {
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
                        self.tool_status.remove(&self.tool);
                    }
                    ui.add_space(12.0);
                }

                // Tool Body
                if self.tool == Tool::View {
                    self.ui_view_pdf(ctx, ui, &pal);
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt(("tool_scroll", self.tool))
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.tool {
                            Tool::View => {}
                            Tool::Merge => self.ui_merge(ctx, ui, &pal),
                            Tool::Split => self.ui_split(ctx, ui, &pal),
                            Tool::Rotate => self.ui_rotate(ctx, ui, &pal),
                            Tool::DeleteReorder => self.ui_delete_reorder(ctx, ui, &pal),
                            Tool::Compress => self.ui_compress(ctx, ui, &pal),
                            Tool::Watermark => self.ui_watermark(ctx, ui, &pal),
                            Tool::PageNumbers => self.ui_page_numbers(ctx, ui, &pal),
                            Tool::ExtractText => self.ui_extract_text(ctx, ui, &pal),
                            Tool::ImagesToPdf => self.ui_images_to_pdf(ctx, ui, &pal),
                            Tool::Metadata => self.ui_metadata(ctx, ui, &pal),
                            Tool::Unlock => self.ui_unlock(ctx, ui, &pal),
                        });
                }
            });
    }
}

impl PdfToolkitApp {
    fn ui_view_pdf(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        // Keyboard navigation (Left/Right/PageUp/PageDown) when no text field has focus
        if self.current_input().is_some()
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

        // Viewer Toolbar Card
        egui::Frame::NONE
            .fill(pal.card)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!self.is_busy(), egui::Button::new("Open PDF..."))
                        .clicked()
                    {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("PDF Documents", &["pdf"])
                            .pick_file()
                        {
                            self.set_single_input(ctx, p);
                        }
                    }

                    let mut remove_clicked = false;
                    if let Some(p) = self.current_input() {
                        let name = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("PDF");
                        ui.label(RichText::new(name).strong().color(pal.text));
                        if ui
                            .add_enabled(!self.is_busy(), egui::Button::new("Remove").small())
                            .clicked()
                        {
                            remove_clicked = true;
                        }
                    } else {
                        ui.label(
                            RichText::new("Open or drag & drop a PDF to view it here")
                                .color(pal.muted),
                        );
                    }
                    if remove_clicked {
                        self.remove_current_input();
                    }

                    if self.viewer_total_pages > 0 {
                        ui.separator();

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

                // Optional password prompt if opening an encrypted PDF failed in View PDF
                let needs_pwd = self
                    .tool_status
                    .get(&Tool::View)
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

        // Page Viewport Canvas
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

                    // Center horizontally ONLY when the page is narrower than the viewport;
                    // when wider, anchor at left=0 so horizontal scrolling reaches both edges cleanly.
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
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(40.0);
                            ui.label(
                                RichText::new("No PDF Open")
                                    .strong()
                                    .size(16.0)
                                    .color(pal.text),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "Click 'Open PDF...' above or drag & drop any PDF file onto this window.",
                                )
                                .color(pal.muted),
                            );
                        });
                    });
                }
            });
    }

    fn ui_single_input_card(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        let mut remove_clicked = false;
        section_card(ui, pal, "1. Select PDF File", |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.is_busy(), egui::Button::new("Browse PDF..."))
                    .clicked()
                {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF Documents", &["pdf"])
                        .pick_file()
                    {
                        self.set_single_input(ctx, p);
                    }
                }
                ui.add_space(8.0);
                if let Some(p) = self.current_input() {
                    let name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Selected PDF");
                    let pages_txt = self
                        .current_pages()
                        .map(|n| format!("  ({} pages)", n))
                        .unwrap_or_default();
                    ui.label(
                        RichText::new(format!("{}{}", name, pages_txt))
                            .strong()
                            .color(pal.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(!self.is_busy(), egui::Button::new("Remove").small())
                            .clicked()
                        {
                            remove_clicked = true;
                        }
                    });
                } else {
                    ui.label(
                        RichText::new("No file selected — click Browse or drag & drop a PDF here.")
                            .color(pal.muted),
                    );
                }
            });
        });
        if remove_clicked {
            self.remove_current_input();
        }
        ui.add_space(12.0);
    }

    fn ui_merge(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "1. Add & Order PDF Files", |ui| {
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
                    self.tool_status.remove(&Tool::Merge);
                }
                ui.label(
                    RichText::new("Tip: You can also drag & drop PDFs onto this window.")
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
                self.spawn_job(ctx, move || match pdf_ops::merge_pdfs(&inputs, &out) {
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

    fn ui_split(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Split Options", |ui| {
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
        let ready = self.current_input().is_some() && !self.is_busy();
        let btn_lbl = if self.split_mode_all {
            "Choose Output Folder & Split All..."
        } else {
            "Extract & Save PDF..."
        };
        if primary_button(ui, pal, btn_lbl, ready) {
            let input = self.current_input_cloned().unwrap();
            if self.split_mode_all {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.spawn_job(ctx, move || match pdf_ops::split_all_pages(&input, &dir) {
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
                    });
                }
            } else if let Some(out) = rfd::FileDialog::new()
                .set_file_name("extracted.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let ranges = self.split_ranges.clone();
                self.spawn_job(ctx, move || {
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

    fn ui_rotate(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Rotation Settings", |ui| {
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
        let ready = self.current_input().is_some() && !self.is_busy();
        if primary_button(ui, pal, "Rotate & Save PDF...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("rotated.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.current_input_cloned().unwrap();
                let ranges = self.rotate_ranges.clone();
                let deg = self.rotate_degrees;
                self.spawn_job(ctx, move || {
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

    fn ui_delete_reorder(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Page Operation", |ui| {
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
        let ready = self.current_input().is_some() && !self.is_busy();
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
                let input = self.current_input_cloned().unwrap();
                let is_del = self.delete_mode;
                let del_spec = self.delete_ranges.clone();
                let ord_spec = self.reorder_spec.clone();
                self.spawn_job(ctx, move || {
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

    fn ui_compress(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Optimization Options", |ui| {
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
        let ready = self.current_input().is_some() && !self.is_busy();
        if primary_button(ui, pal, "Compress & Save PDF...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("optimized.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.current_input_cloned().unwrap();
                let strip = self.compress_strip_meta;
                self.spawn_job(ctx, move || {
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

    fn ui_watermark(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Watermark Style", |ui| {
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
                ui.add(egui::Slider::new(&mut self.wm_shade, 0.10..=0.85));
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
        let ready = self.current_input().is_some() && !self.wm_text.trim().is_empty() && !self.is_busy();
        if primary_button(ui, pal, "Apply Watermark & Save...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("watermarked.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.current_input_cloned().unwrap();
                let text = self.wm_text.clone();
                let fs = self.wm_font_size;
                let diag = self.wm_diagonal;
                let shade = self.wm_shade;
                let ranges = self.wm_ranges.clone();
                self.spawn_job(ctx, move || {
                    match pdf_ops::add_watermark(&input, &out, &text, fs, diag, shade, &ranges) {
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

    fn ui_page_numbers(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Page Number Settings", |ui| {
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
        let ready = self.current_input().is_some() && !self.is_busy();
        if primary_button(ui, pal, "Add Page Numbers & Save...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("numbered.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.current_input_cloned().unwrap();
                let pos = self.pn_pos;
                let fmt = self.pn_fmt;
                let start = self.pn_start;
                let fs = self.pn_font_size;
                self.spawn_job(ctx, move || {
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

    fn ui_extract_text(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Extract Text", |ui| {
            ui.horizontal(|ui| {
                ui.label("Pages:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.text_ranges)
                        .hint_text("all or e.g. 1-3")
                        .desired_width(180.0),
                );
                let ready = self.current_input().is_some() && !self.is_busy();
                if primary_button(ui, pal, "Extract Text", ready) {
                    let input = self.current_input_cloned().unwrap();
                    let ranges = self.text_ranges.clone();
                    self.spawn_job(ctx, move || {
                        JobOutcome::TextExtracted(pdf_ops::extract_text(&input, &ranges))
                    });
                }

                if !self.extracted_text.is_empty() {
                    if ui.button("Copy").clicked() {
                        ctx.copy_text(self.extracted_text.clone());
                        self.set_tool_status(
                            Tool::ExtractText,
                            true,
                            "Copied extracted text to clipboard.".to_string(),
                            None,
                        );
                    }
                    if ui.button("Save .txt...").clicked() {
                        if let Some(out) = rfd::FileDialog::new()
                            .set_file_name("extracted.txt")
                            .add_filter("Text File", &["txt"])
                            .save_file()
                        {
                            match std::fs::write(&out, &self.extracted_text) {
                                Ok(_) => {
                                    self.set_tool_status(
                                        Tool::ExtractText,
                                        true,
                                        format!("Saved text to {}", out.display()),
                                        Some(out),
                                    );
                                }
                                Err(e) => {
                                    self.set_tool_status(
                                        Tool::ExtractText,
                                        false,
                                        format!("Failed to save: {}", e),
                                        None,
                                    );
                                }
                            }
                        }
                    }
                }
            });

            if !self.extracted_text.is_empty() {
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.extracted_text)
                                .desired_width(f32::INFINITY)
                                .desired_rows(14)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
            }
        });
    }

    fn ui_images_to_pdf(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        section_card(ui, pal, "1. Select Images (PNG, JPG, WebP)", |ui| {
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
                    self.tool_status.remove(&Tool::ImagesToPdf);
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
                        ui.label(RichText::new(format!("{}.", i + 1)).monospace().color(pal.muted));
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
                self.spawn_job(ctx, move || match pdf_ops::images_to_pdf(&imgs, &out, fit) {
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

    fn ui_metadata(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        if self.current_input().is_some() {
            if let Some(meta) = &mut self.meta_info {
            section_card(ui, pal, "2. Document Properties & Metadata", |ui| {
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
            let ready = self.current_input().is_some() && !self.is_busy();
            ui.horizontal(|ui| {
                if primary_button(ui, pal, "Save Updated Metadata...", ready) {
                    if let Some(out) = rfd::FileDialog::new()
                        .set_file_name("updated_metadata.pdf")
                        .add_filter("PDF Document", &["pdf"])
                        .save_file()
                    {
                        let input = self.current_input_cloned().unwrap();
                        self.spawn_job(ctx, move || {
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
                        let input = self.current_input_cloned().unwrap();
                        let meta_empty = PdfMetadataInfo::default();
                        self.spawn_job(ctx, move || {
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
            }
        }
    }

    fn ui_unlock(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, pal: &Palette) {
        self.ui_single_input_card(ctx, ui, pal);

        section_card(ui, pal, "2. Enter Password", |ui| {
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
        let ready = self.current_input().is_some() && !self.is_busy();
        if primary_button(ui, pal, "Unlock & Save PDF...", ready) {
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("unlocked.pdf")
                .add_filter("PDF Document", &["pdf"])
                .save_file()
            {
                let input = self.current_input_cloned().unwrap();
                let pwd = self.unlock_password.clone();
                self.spawn_job(ctx, move || match pdf_ops::unlock_pdf(&input, &out, &pwd) {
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
}

fn section_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(14.0).color(pal.text));
            ui.add_space(8.0);
            add_contents(ui);
        });
}

fn primary_button(ui: &mut egui::Ui, pal: &Palette, label: &str, enabled: bool) -> bool {
    let btn = egui::Button::new(
        RichText::new(label)
            .strong()
            .size(13.5)
            .color(if enabled { Color32::WHITE } else { pal.muted }),
    )
    .fill(if enabled { pal.accent } else { pal.card })
    .stroke(Stroke::new(
        1.0_f32,
        if enabled { pal.accent } else { pal.border },
    ))
    .corner_radius(CornerRadius::same(8))
    .min_size(Vec2::new(150.0, 34.0));

    ui.add_enabled(enabled, btn).clicked()
}

fn apply_visuals(ctx: &egui::Context, dark: bool, pal: &Palette) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = pal.bg;
    visuals.panel_fill = pal.bg;
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);
    visuals.selection.bg_fill = pal.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent);
    ctx.set_visuals(visuals);
}

fn is_pdf(p: &std::path::Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

fn is_image(p: &std::path::Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
        .unwrap_or(false)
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
    // Internal short-lived helper mode: renders 1 PDF page and exits immediately so
    // Windows' WinRT/Direct2D PDF engine never bloats the main GUI process RAM.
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
        .with_min_inner_size([760.0, 520.0]);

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
