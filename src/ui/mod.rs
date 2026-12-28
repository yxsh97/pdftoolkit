pub mod components;
pub mod home;
pub mod tools;
pub mod viewer;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};
use rust_pdf_toolkit::pdf_ops::{self, PageNumFormat, PageNumPosition, PdfMetadataInfo};
use rust_pdf_toolkit::{pdf_viewer, sys_util};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    View,
    Split,
    Rotate,
    DeleteReorder,
    Compress,
    Watermark,
    PageNumbers,
    ExtractText,
    Metadata,
    Unlock,
    Merge,
    ImagesToPdf,
}

impl Tool {
    /// Tools shown on the Options Hub after a PDF is opened.
    pub fn pdf_actions() -> [Tool; 11] {
        [
            Tool::View,
            Tool::Split,
            Tool::Rotate,
            Tool::DeleteReorder,
            Tool::Compress,
            Tool::Watermark,
            Tool::PageNumbers,
            Tool::ExtractText,
            Tool::Metadata,
            Tool::Unlock,
            Tool::Merge,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::View => "View PDF",
            Tool::Split => "Split / Extract Pages",
            Tool::Rotate => "Rotate Pages",
            Tool::DeleteReorder => "Delete & Reorder",
            Tool::Compress => "Compress / Optimize",
            Tool::Watermark => "Add Watermark",
            Tool::PageNumbers => "Add Page Numbers",
            Tool::ExtractText => "Extract Text",
            Tool::Metadata => "Inspect & Metadata",
            Tool::Unlock => "Unlock PDF",
            Tool::Merge => "Merge with More PDFs",
            Tool::ImagesToPdf => "Images to PDF",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            Tool::View => "Read pages, zoom smoothly, or open fullscreen.",
            Tool::Split => "Extract page ranges or split every page into separate PDFs.",
            Tool::Rotate => "Rotate all or selected pages by 90°, 180°, or 270°.",
            Tool::DeleteReorder => "Remove unwanted pages or rearrange page order.",
            Tool::Compress => "Reduce file size by pruning unused objects and compressing streams.",
            Tool::Watermark => "Stamp a translucent diagonal or header text watermark.",
            Tool::PageNumbers => "Stamp page numbers (e.g. Page 1 of 10) on every page.",
            Tool::ExtractText => "Extract plain text to copy or save as a .txt file.",
            Tool::Metadata => "View properties, edit Title/Author, or strip metadata.",
            Tool::Unlock => "Remove password protection using the document password.",
            Tool::Merge => "Combine this PDF with additional PDF files in any order.",
            Tool::ImagesToPdf => "Convert PNG, JPG, or WebP images into a multi-page PDF.",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Tool::View => "READER",
            Tool::Split | Tool::Rotate | Tool::DeleteReorder => "PAGES",
            Tool::Compress => "OPTIMIZE",
            Tool::Watermark | Tool::PageNumbers => "STAMP",
            Tool::ExtractText => "TEXT",
            Tool::Metadata => "INFO",
            Tool::Unlock => "SECURITY",
            Tool::Merge => "COMBINE",
            Tool::ImagesToPdf => "CREATE",
        }
    }

    pub fn accent(self, dark_mode: bool) -> Color32 {
        if dark_mode {
            match self {
                Tool::View => Color32::from_rgb(59, 130, 246),
                Tool::Split | Tool::Rotate | Tool::DeleteReorder => Color32::from_rgb(56, 189, 248),
                Tool::Compress => Color32::from_rgb(52, 211, 153),
                Tool::Watermark | Tool::PageNumbers => Color32::from_rgb(167, 139, 250),
                Tool::ExtractText => Color32::from_rgb(251, 191, 36),
                Tool::Metadata => Color32::from_rgb(148, 163, 184),
                Tool::Unlock => Color32::from_rgb(251, 113, 133),
                Tool::Merge | Tool::ImagesToPdf => Color32::from_rgb(129, 140, 248),
            }
        } else {
            match self {
                Tool::View => Color32::from_rgb(37, 99, 235),
                Tool::Split | Tool::Rotate | Tool::DeleteReorder => Color32::from_rgb(2, 132, 199),
                Tool::Compress => Color32::from_rgb(5, 150, 105),
                Tool::Watermark | Tool::PageNumbers => Color32::from_rgb(124, 58, 237),
                Tool::ExtractText => Color32::from_rgb(217, 119, 6),
                Tool::Metadata => Color32::from_rgb(71, 85, 105),
                Tool::Unlock => Color32::from_rgb(225, 29, 72),
                Tool::Merge | Tool::ImagesToPdf => Color32::from_rgb(79, 70, 229),
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    ActionHub,
    ToolView(Tool),
}

#[derive(Clone, Debug)]
pub struct StatusBanner {
    pub ok: bool,
    pub text: String,
    pub output_path: Option<PathBuf>,
}

pub enum JobOutcome {
    Message {
        ok: bool,
        text: String,
        output_path: Option<PathBuf>,
    },
    MetadataLoaded(Result<PdfMetadataInfo, String>),
    TextExtracted(Result<String, String>),
    PageRendered(Result<pdf_viewer::RenderedPage, String>),
}

pub struct Palette {
    pub bg: Color32,
    pub header: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub danger: Color32,
}

impl Palette {
    pub fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_rgb(20, 22, 27),
                header: Color32::from_rgb(26, 29, 36),
                card: Color32::from_rgb(31, 35, 43),
                card_hover: Color32::from_rgb(39, 44, 55),
                border: Color32::from_rgb(52, 58, 70),
                text: Color32::from_rgb(238, 241, 246),
                muted: Color32::from_rgb(152, 162, 179),
                accent: Color32::from_rgb(59, 130, 246),
                accent_soft: Color32::from_rgba_unmultiplied(59, 130, 246, 36),
                success: Color32::from_rgb(34, 197, 94),
                danger: Color32::from_rgb(244, 63, 94),
            }
        } else {
            Self {
                bg: Color32::from_rgb(246, 248, 251),
                header: Color32::from_rgb(255, 255, 255),
                card: Color32::from_rgb(255, 255, 255),
                card_hover: Color32::from_rgb(241, 245, 252),
                border: Color32::from_rgb(220, 226, 236),
                text: Color32::from_rgb(23, 29, 39),
                muted: Color32::from_rgb(100, 113, 132),
                accent: Color32::from_rgb(37, 99, 235),
                accent_soft: Color32::from_rgba_unmultiplied(37, 99, 235, 22),
                success: Color32::from_rgb(22, 163, 74),
                danger: Color32::from_rgb(220, 38, 38),
            }
        }
    }
}

pub struct PdfToolkitApp {
    pub screen: Screen,
    pub dark_mode: bool,

    // Currently opened PDF
    pub active_pdf: Option<PathBuf>,
    pub active_pdf_pages: Option<usize>,
    pub active_pdf_size: Option<u64>,
    pub needs_initial_inspect: bool,

    // Multi-file tools
    pub merge_files: Vec<PathBuf>,
    pub image_files: Vec<PathBuf>,
    pub images_fit_a4: bool,

    // Split
    pub split_mode_all: bool,
    pub split_ranges: String,

    // Rotate
    pub rotate_ranges: String,
    pub rotate_degrees: i64,

    // Delete & Reorder
    pub delete_mode: bool,
    pub delete_ranges: String,
    pub reorder_spec: String,

    // Compress
    pub compress_strip_meta: bool,

    // Watermark
    pub wm_text: String,
    pub wm_font_size: f32,
    pub wm_diagonal: bool,
    pub wm_opacity: f32,
    pub wm_ranges: String,

    // Page Numbers
    pub pn_pos: PageNumPosition,
    pub pn_fmt: PageNumFormat,
    pub pn_start: u32,
    pub pn_font_size: f32,

    // Extract Text
    pub text_ranges: String,
    pub extracted_text: String,

    // Metadata
    pub meta_info: Option<PdfMetadataInfo>,

    // Unlock
    pub unlock_password: String,

    // Built-in PDF Viewer
    pub viewer_page: u32,
    pub viewer_total_pages: u32,
    pub viewer_zoom: f32,
    pub viewer_fit_width: bool,
    pub viewer_page_input: String,
    pub viewer_password: String,
    pub viewer_texture: Option<egui::TextureHandle>,
    pub viewer_page_dims: [f32; 2],
    pub viewer_needs_render: bool,
    pub viewer_fullscreen: bool,

    // Background worker & current-screen banner
    pub job_rx: Option<Receiver<JobOutcome>>,
    pub banner: Option<StatusBanner>,

    // Lazy RAM readout
    pub ram_mb: f64,
    pub last_ram_check: Instant,
}

impl Default for PdfToolkitApp {
    fn default() -> Self {
        let initial_cli_pdf = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|p| p.is_file() && is_pdf(p));

        let has_cli = initial_cli_pdf.is_some();
        let cli_size = initial_cli_pdf
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok().map(|m| m.len()));

        Self {
            screen: if has_cli {
                Screen::ActionHub
            } else {
                Screen::Home
            },
            dark_mode: sys_util::load_dark_mode(),
            active_pdf: initial_cli_pdf,
            active_pdf_pages: None,
            active_pdf_size: cli_size,
            needs_initial_inspect: has_cli,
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
            wm_opacity: 0.25,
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
            viewer_needs_render: false,
            viewer_fullscreen: false,
            job_rx: None,
            banner: None,
            ram_mb: sys_util::current_ram_mb(),
            last_ram_check: Instant::now(),
        }
    }
}

impl PdfToolkitApp {
    pub fn is_busy(&self) -> bool {
        self.job_rx.is_some()
    }

    pub fn set_banner(&mut self, ok: bool, text: impl Into<String>, output_path: Option<PathBuf>) {
        self.banner = Some(StatusBanner {
            ok,
            text: text.into(),
            output_path,
        });
    }

    pub fn spawn_job<F>(&mut self, ctx: &egui::Context, show_progress: bool, f: F)
    where
        F: FnOnce() -> JobOutcome + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.job_rx = Some(rx);
        if show_progress {
            self.set_banner(true, "Processing offline...", None);
        }

        std::thread::spawn(move || {
            let outcome = f();
            let _ = tx.send(outcome);
            ctx_clone.request_repaint();
        });
    }

    pub fn open_pdf(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.active_pdf_size = std::fs::metadata(&path).ok().map(|m| m.len());
        self.active_pdf = Some(path.clone());
        self.active_pdf_pages = None;
        self.needs_initial_inspect = false;

        self.meta_info = None;
        self.extracted_text.clear();
        self.unlock_password.clear();
        self.viewer_page = 0;
        self.viewer_total_pages = 0;
        self.viewer_page_input = "1".to_string();
        self.viewer_password.clear();
        self.viewer_texture = None;
        self.viewer_page_dims = [0.0, 0.0];
        self.viewer_needs_render = false;
        self.banner = None;

        self.screen = Screen::ActionHub;

        self.spawn_job(ctx, false, move || {
            JobOutcome::MetadataLoaded(pdf_ops::inspect_pdf(&path))
        });
    }

    pub fn close_pdf(&mut self, ctx: &egui::Context) {
        if self.viewer_fullscreen {
            self.viewer_fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        self.active_pdf = None;
        self.active_pdf_pages = None;
        self.active_pdf_size = None;
        self.meta_info = None;
        self.extracted_text.clear();
        self.unlock_password.clear();
        self.viewer_texture = None;
        self.viewer_total_pages = 0;
        self.viewer_page = 0;
        self.viewer_needs_render = false;
        self.banner = None;
        self.screen = Screen::Home;
        sys_util::trim_working_set();
        self.ram_mb = sys_util::current_ram_mb();
    }

    pub fn enter_tool(&mut self, ctx: &egui::Context, tool: Tool) {
        self.banner = None;
        match tool {
            Tool::View => {
                self.viewer_needs_render = true;
            }
            Tool::Merge => {
                if let Some(p) = self.active_pdf.clone() {
                    if !self.merge_files.contains(&p) {
                        self.merge_files.insert(0, p);
                    }
                }
            }
            Tool::Metadata => {
                if self.meta_info.is_none() {
                    if let Some(p) = self.active_pdf.clone() {
                        self.spawn_job(ctx, false, move || {
                            JobOutcome::MetadataLoaded(pdf_ops::inspect_pdf(&p))
                        });
                    }
                }
            }
            _ => {}
        }
        self.screen = Screen::ToolView(tool);
    }

    pub fn go_back(&mut self, ctx: &egui::Context) {
        if self.viewer_fullscreen {
            self.viewer_fullscreen = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        if self.viewer_texture.is_some() {
            self.viewer_texture = None;
            sys_util::trim_working_set();
            self.ram_mb = sys_util::current_ram_mb();
        }
        self.viewer_needs_render = false;
        self.banner = None;

        if self.active_pdf.is_some() {
            self.screen = Screen::ActionHub;
        } else {
            self.screen = Screen::Home;
        }
    }

    pub fn request_viewer_render(&mut self, ctx: &egui::Context) {
        let Some(path) = self.active_pdf.clone() else {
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
        self.spawn_job(ctx, false, move || {
            JobOutcome::PageRendered(pdf_viewer::render_pdf_page(
                &path,
                page_idx,
                960,
                pwd.as_deref(),
            ))
        });
    }

    pub fn poll_job(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.job_rx {
            if let Ok(outcome) = rx.try_recv() {
                self.job_rx = None;
                self.ram_mb = sys_util::current_ram_mb();
                self.last_ram_check = Instant::now();

                match outcome {
                    JobOutcome::Message {
                        ok,
                        text,
                        output_path,
                    } => {
                        self.set_banner(ok, text, output_path);
                    }
                    JobOutcome::MetadataLoaded(res) => match res {
                        Ok(info) => {
                            self.active_pdf_pages = Some(info.page_count);
                            self.active_pdf_size = Some(info.file_size);
                            self.meta_info = Some(info);
                        }
                        Err(e) => {
                            self.set_banner(false, e, None);
                        }
                    },
                    JobOutcome::TextExtracted(res) => match res {
                        Ok(txt) => {
                            let chars = txt.chars().count();
                            self.extracted_text = txt;
                            self.set_banner(true, format!("Extracted {} characters.", chars), None);
                        }
                        Err(e) => {
                            self.set_banner(false, e, None);
                        }
                    },
                    JobOutcome::PageRendered(res) => match res {
                        Ok(page) => {
                            self.viewer_page = page.page_index;
                            self.viewer_total_pages = page.total_pages;
                            self.active_pdf_pages = Some(page.total_pages as usize);
                            self.viewer_page_input = (page.page_index + 1).to_string();
                            self.viewer_page_dims = [page.page_pt_w, page.page_pt_h];
                            let color_img = egui::ColorImage::from_rgba_unmultiplied(
                                [page.width, page.height],
                                &page.rgba,
                            );
                            self.viewer_texture = Some(ctx.load_texture(
                                "pdf_viewer_page",
                                color_img,
                                egui::TextureOptions::LINEAR,
                            ));
                            self.banner = None;
                            sys_util::trim_working_set();
                            self.ram_mb = sys_util::current_ram_mb();
                        }
                        Err(e) => {
                            self.set_banner(false, e, None);
                        }
                    },
                }
            }
        }
    }

    pub fn handle_dropped_files(&mut self, ctx: &egui::Context) {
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

        match self.screen {
            Screen::ToolView(Tool::Merge) => {
                let mut added = 0;
                for p in dropped {
                    if is_pdf(&p) {
                        self.merge_files.push(p);
                        added += 1;
                    }
                }
                if added == 0 {
                    self.set_banner(false, "Please drop .pdf files to merge.", None);
                } else {
                    self.banner = None;
                }
            }
            Screen::ToolView(Tool::ImagesToPdf) => {
                let mut added = 0;
                for p in dropped {
                    if is_image(&p) {
                        self.image_files.push(p);
                        added += 1;
                    }
                }
                if added == 0 {
                    self.set_banner(false, "Please drop PNG, JPG, or WebP images.", None);
                } else {
                    self.banner = None;
                }
            }
            _ => {
                if let Some(first_pdf) = dropped.into_iter().find(|p| is_pdf(p)) {
                    self.open_pdf(ctx, first_pdf);
                } else {
                    self.set_banner(false, "Please drop a .pdf file.", None);
                }
            }
        }
    }
}

pub fn section_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(14.5).color(pal.text));
            ui.add_space(10.0);
            add_contents(ui);
        });
}

pub fn primary_button(ui: &mut egui::Ui, pal: &Palette, label: &str, enabled: bool) -> bool {
    components::shiny_button(ui, pal, label, enabled, 185.0)
}

pub fn apply_visuals(ctx: &egui::Context, dark: bool, pal: &Palette) {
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

pub fn is_pdf(p: &std::path::Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

pub fn is_image(p: &std::path::Path) -> bool {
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
