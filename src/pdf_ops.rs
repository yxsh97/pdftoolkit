use lopdf::{dictionary, Document, Object, ObjectId, Stream, StringFormat};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct PdfMetadataInfo {
    pub file_size: u64,
    pub page_count: usize,
    pub version: String,
    pub encrypted: bool,
    pub title: String,
    pub author: String,
    pub subject: String,
    pub keywords: String,
    pub creator: String,
    pub producer: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNumPosition {
    BottomCenter,
    BottomRight,
    BottomLeft,
    TopRight,
}

impl PageNumPosition {
    pub fn label(self) -> &'static str {
        match self {
            PageNumPosition::BottomCenter => "Bottom Center",
            PageNumPosition::BottomRight => "Bottom Right",
            PageNumPosition::BottomLeft => "Bottom Left",
            PageNumPosition::TopRight => "Top Right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNumFormat {
    NumberOnly,
    NumberOfTotal,
    PageNOfTotal,
}

impl PageNumFormat {
    pub fn label(self) -> &'static str {
        match self {
            PageNumFormat::NumberOnly => "1, 2, 3",
            PageNumFormat::NumberOfTotal => "1 / 10",
            PageNumFormat::PageNOfTotal => "Page 1 of 10",
        }
    }
}

/// Parses a human-friendly page range string like "1-3, 5, 8-10" into sorted 1-based page numbers.
/// If the string is empty or "all", returns all pages `1..=max_pages`.
pub fn parse_page_ranges(spec: &str, max_pages: u32) -> Result<Vec<u32>, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") {
        return Ok((1..=max_pages).collect());
    }

    let mut set = BTreeSet::new();
    for part in trimmed.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = p.split_once('-') {
            let start: u32 = start_s
                .trim()
                .parse()
                .map_err(|_| format!("Invalid page number: '{}'", start_s.trim()))?;
            let end: u32 = end_s
                .trim()
                .parse()
                .map_err(|_| format!("Invalid page number: '{}'", end_s.trim()))?;
            if start == 0 || end == 0 || start > end || end > max_pages {
                return Err(format!(
                    "Page range '{}-{}' is out of bounds (document has {} pages)",
                    start, end, max_pages
                ));
            }
            for n in start..=end {
                set.insert(n);
            }
        } else {
            let n: u32 = p
                .parse()
                .map_err(|_| format!("Invalid page number: '{}'", p))?;
            if n == 0 || n > max_pages {
                return Err(format!(
                    "Page {} is out of bounds (document has {} pages)",
                    n, max_pages
                ));
            }
            set.insert(n);
        }
    }

    if set.is_empty() {
        return Err("No valid pages specified.".to_string());
    }
    Ok(set.into_iter().collect())
}

/// Parses an ordered page sequence (preserving duplicates/custom order) or "reverse".
pub fn parse_page_order(spec: &str, max_pages: u32) -> Result<Vec<u32>, String> {
    let trimmed = spec.trim();
    if trimmed.eq_ignore_ascii_case("reverse") {
        return Ok((1..=max_pages).rev().collect());
    }
    let mut order = Vec::new();
    for part in trimmed.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = p.split_once('-') {
            let start: u32 = start_s
                .trim()
                .parse()
                .map_err(|_| format!("Invalid page number: '{}'", start_s.trim()))?;
            let end: u32 = end_s
                .trim()
                .parse()
                .map_err(|_| format!("Invalid page number: '{}'", end_s.trim()))?;
            if start == 0 || end == 0 || start > max_pages || end > max_pages {
                return Err(format!(
                    "Range '{}-{}' is out of bounds (1..={})",
                    start, end, max_pages
                ));
            }
            if start <= end {
                for n in start..=end {
                    order.push(n);
                }
            } else {
                for n in (end..=start).rev() {
                    order.push(n);
                }
            }
        } else {
            let n: u32 = p
                .parse()
                .map_err(|_| format!("Invalid page number: '{}'", p))?;
            if n == 0 || n > max_pages {
                return Err(format!("Page {} is out of bounds (1..={})", n, max_pages));
            }
            order.push(n);
        }
    }
    if order.is_empty() {
        return Err("Enter a page order like '3, 1, 2' or 'reverse'.".to_string());
    }
    Ok(order)
}

pub fn inspect_pdf(path: &Path) -> Result<PdfMetadataInfo, String> {
    let file_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let doc = Document::load(path).map_err(|e| format!("Failed to read PDF: {}", e))?;

    let mut info = PdfMetadataInfo {
        file_size,
        page_count: doc.get_pages().len(),
        version: doc.version.clone(),
        encrypted: doc.is_encrypted(),
        ..Default::default()
    };

    if let Ok(Object::Reference(info_id)) = doc.trailer.get(b"Info") {
        if let Ok(Object::Dictionary(dict)) = doc.get_object(*info_id) {
            info.title = read_pdf_string(dict, b"Title");
            info.author = read_pdf_string(dict, b"Author");
            info.subject = read_pdf_string(dict, b"Subject");
            info.keywords = read_pdf_string(dict, b"Keywords");
            info.creator = read_pdf_string(dict, b"Creator");
            info.producer = read_pdf_string(dict, b"Producer");
        }
    }

    // `doc` is dropped immediately here so RAM is freed right away
    Ok(info)
}

pub fn update_metadata(
    input: &Path,
    output: &Path,
    meta: &PdfMetadataInfo,
    strip_all: bool,
) -> Result<String, String> {
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;

    if strip_all {
        doc.trailer.remove(b"Info");
        doc.prune_objects();
        save_document_atomic(&mut doc, output)?;
        return Ok(format!(
            "Stripped all metadata and saved to {}",
            output.display()
        ));
    }

    let info_id = if let Ok(Object::Reference(id)) = doc.trailer.get(b"Info") {
        *id
    } else {
        let id = doc.add_object(Object::Dictionary(lopdf::Dictionary::new()));
        doc.trailer.set("Info", Object::Reference(id));
        id
    };

    if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(info_id) {
        set_or_remove_str(dict, "Title", &meta.title);
        set_or_remove_str(dict, "Author", &meta.author);
        set_or_remove_str(dict, "Subject", &meta.subject);
        set_or_remove_str(dict, "Keywords", &meta.keywords);
        set_or_remove_str(dict, "Creator", &meta.creator);
        set_or_remove_str(dict, "Producer", &meta.producer);
    }

    save_document_atomic(&mut doc, output)?;
    Ok(format!("Updated metadata and saved to {}", output.display()))
}

/// Merges multiple PDF files sequentially, dropping each source document as soon as its objects are moved.
pub fn merge_pdfs(inputs: &[PathBuf], output: &Path) -> Result<String, String> {
    if inputs.len() < 2 {
        return Err("Select at least 2 PDF files to merge.".to_string());
    }

    let mut max_id: u32 = 1;
    let mut all_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut all_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut combined = Document::with_version("1.5");
    let mut total_pages: usize = 0;

    for path in inputs {
        let mut doc = Document::load(path)
            .map_err(|e| format!("Failed to load '{}': {}", path.display(), e))?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let pages = doc.get_pages();
        total_pages += pages.len();
        for (_, page_id) in pages {
            if let Ok(mut page_obj) = doc.get_object(page_id).cloned() {
                // Materialize inherited MediaBox / Resources from parent /Pages before reparenting
                materialize_inherited_page_attrs(&doc, page_id, &mut page_obj);
                all_pages.insert(page_id, page_obj);
            }
        }
        all_objects.extend(doc.objects);
        // `doc` is dropped here before the next file is loaded!
    }

    let mut catalog_id: Option<ObjectId> = None;
    let mut pages_id: Option<ObjectId> = None;

    for (object_id, object) in all_objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                if catalog_id.is_none() {
                    catalog_id = Some(object_id);
                    combined.objects.insert(object_id, object);
                }
            }
            b"Pages" => {
                if pages_id.is_none() {
                    pages_id = Some(object_id);
                    combined.objects.insert(object_id, object);
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                combined.objects.insert(object_id, object);
            }
        }
    }

    let pages_root = pages_id.unwrap_or_else(|| {
        let id = (max_id, 0);
        max_id += 1;
        combined.objects.insert(
            id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => Vec::<Object>::new(),
                "Count" => 0,
            }),
        );
        id
    });

    let catalog_root = catalog_id.unwrap_or_else(|| {
        let id = (max_id, 0);
        max_id += 1;
        combined.objects.insert(
            id,
            Object::Dictionary(dictionary! {
                "Type" => "Catalog",
                "Pages" => Object::Reference(pages_root),
            }),
        );
        id
    });

    let mut kids: Vec<Object> = Vec::with_capacity(all_pages.len());
    for (page_id, mut page_obj) in all_pages {
        if let Ok(dict) = page_obj.as_dict_mut() {
            dict.set("Parent", Object::Reference(pages_root));
        }
        combined.objects.insert(page_id, page_obj);
        kids.push(Object::Reference(page_id));
    }

    if let Ok(Object::Dictionary(pages_dict)) = combined.get_object_mut(pages_root) {
        pages_dict.set("Count", kids.len() as i64);
        pages_dict.set("Kids", Object::Array(kids));
    }

    if let Ok(Object::Dictionary(cat_dict)) = combined.get_object_mut(catalog_root) {
        cat_dict.set("Pages", Object::Reference(pages_root));
    }

    combined.trailer.set("Root", Object::Reference(catalog_root));
    combined.max_id = max_id;
    combined.renumber_objects();
    combined.compress();
    save_document_atomic(&mut combined, output)?;

    Ok(format!(
        "Merged {} files ({} pages) into {}",
        inputs.len(),
        total_pages,
        output.display()
    ))
}

pub fn extract_pages(input: &Path, output: &Path, range_spec: &str) -> Result<String, String> {
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let total = doc.get_pages().len() as u32;
    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }

    let keep: BTreeSet<u32> = parse_page_ranges(range_spec, total)?.into_iter().collect();
    let to_delete: Vec<u32> = (1..=total).filter(|p| !keep.contains(p)).collect();

    if !to_delete.is_empty() {
        doc.delete_pages(&to_delete);
    }
    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();
    save_document_atomic(&mut doc, output)?;

    Ok(format!(
        "Extracted {} page(s) to {}",
        keep.len(),
        output.display()
    ))
}

pub fn split_all_pages(input: &Path, output_dir: &Path) -> Result<String, String> {
    // Load once and clone per page instead of re-reading and re-parsing from disk N times
    let source = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let total = source.get_pages().len() as u32;

    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document");

    for page_num in 1..=total {
        let mut doc = source.clone();
        let to_delete: Vec<u32> = (1..=total).filter(|&p| p != page_num).collect();
        if !to_delete.is_empty() {
            doc.delete_pages(&to_delete);
        }
        doc.prune_objects();
        doc.renumber_objects();
        let out_path = output_dir.join(format!("{}_page_{:03}.pdf", stem, page_num));
        save_document_atomic(&mut doc, &out_path)
            .map_err(|e| format!("Failed to save page {}: {}", page_num, e))?;
    }

    Ok(format!(
        "Split {} pages into {}",
        total,
        output_dir.display()
    ))
}

pub fn rotate_pages(
    input: &Path,
    output: &Path,
    range_spec: &str,
    degrees_cw: i64,
) -> Result<String, String> {
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }

    let targets = parse_page_ranges(range_spec, total)?;
    for p in &targets {
        if let Some(&page_id) = pages.get(p) {
            if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
                let current = dict
                    .get(b"Rotate")
                    .ok()
                    .and_then(|o| o.as_i64().ok())
                    .unwrap_or(0);
                let next = (current + degrees_cw).rem_euclid(360);
                dict.set("Rotate", Object::Integer(next));
            }
        }
    }

    save_document_atomic(&mut doc, output)?;

    Ok(format!(
        "Rotated {} page(s) by {}° and saved to {}",
        targets.len(),
        degrees_cw,
        output.display()
    ))
}

pub fn delete_pages(input: &Path, output: &Path, range_spec: &str) -> Result<String, String> {
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let total = doc.get_pages().len() as u32;
    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }

    let to_delete = parse_page_ranges(range_spec, total)?;
    if to_delete.len() as u32 >= total {
        return Err("Cannot delete every page in the document.".to_string());
    }

    doc.delete_pages(&to_delete);
    doc.prune_objects();
    doc.renumber_objects();
    save_document_atomic(&mut doc, output)?;

    Ok(format!(
        "Deleted {} page(s). Remaining: {} page(s) saved to {}",
        to_delete.len(),
        total as usize - to_delete.len(),
        output.display()
    ))
}

pub fn reorder_pages(input: &Path, output: &Path, order_spec: &str) -> Result<String, String> {
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }

    let order = parse_page_order(order_spec, total)?;

    // Locate the root /Pages dictionary from the catalog
    let root_id = doc
        .trailer
        .get(b"Root")
        .and_then(|o| o.as_reference())
        .map_err(|_| "Invalid PDF catalog".to_string())?;
    let pages_root_id = doc
        .get_dictionary(root_id)
        .and_then(|d| d.get(b"Pages"))
        .and_then(|o| o.as_reference())
        .map_err(|_| "Invalid PDF Pages tree".to_string())?;

    let mut new_kids: Vec<Object> = Vec::with_capacity(order.len());
    for page_num in &order {
        if let Some(&orig_id) = pages.get(page_num) {
            if let Ok(mut page_obj) = doc.get_object(orig_id).cloned() {
                // Materialize inherited MediaBox / Resources / Rotate before reparenting
                materialize_inherited_page_attrs(&doc, orig_id, &mut page_obj);
                if let Ok(d) = page_obj.as_dict_mut() {
                    d.set("Parent", Object::Reference(pages_root_id));
                }
                let cloned_id = doc.add_object(page_obj);
                new_kids.push(Object::Reference(cloned_id));
            }
        }
    }

    if let Ok(Object::Dictionary(pages_dict)) = doc.get_object_mut(pages_root_id) {
        pages_dict.set("Kids", Object::Array(new_kids));
        pages_dict.set("Count", order.len() as i64);
    }

    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();
    save_document_atomic(&mut doc, output)?;

    Ok(format!(
        "Reordered {} page(s) and saved to {}",
        order.len(),
        output.display()
    ))
}

pub fn compress_pdf(
    input: &Path,
    output: &Path,
    strip_metadata: bool,
) -> Result<(u64, u64, String), String> {
    let before = fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;

    if strip_metadata {
        doc.trailer.remove(b"Info");
    }

    doc.prune_objects();
    doc.delete_zero_length_streams();
    doc.renumber_objects();
    doc.compress();
    save_document_atomic(&mut doc, output)?;

    let after = fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    let pct = if before > 0 {
        (1.0 - (after as f64 / before as f64)) * 100.0
    } else {
        0.0
    };

    let msg = format!(
        "Optimized PDF: {} -> {} ({:+.1}% change) saved to {}",
        format_bytes(before),
        format_bytes(after),
        -pct,
        output.display()
    );
    Ok((before, after, msg))
}

pub fn add_watermark(
    input: &Path,
    output: &Path,
    text: &str,
    font_size: f32,
    diagonal: bool,
    opacity: f32,
    range_spec: &str,
) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Enter watermark text first.".to_string());
    }

    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }
    let targets = parse_page_ranges(range_spec, total)?;

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    });

    let alpha = opacity.clamp(0.08, 0.90);
    let gs_id = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => alpha,
        "CA" => alpha,
    });

    // Shared q / Q state-isolation streams so existing page CTMs (e.g., flipped Y-axis)
    // never invert or shift our watermark.
    let q_id = doc.add_object(Object::Stream(Stream::new(dictionary! {}, b"q\n".to_vec())));
    let cap_q_id = doc.add_object(Object::Stream(Stream::new(dictionary! {}, b"\nQ\n".to_vec())));

    let escaped = encode_pdf_winansi(text);

    for p in &targets {
        if let Some(&page_id) = pages.get(p) {
            let (raw_w, raw_h) = get_page_size(&doc, page_id);
            let rot = get_page_rotation(&doc, page_id);
            let (vis_w, vis_h, rot_cm) = upright_transform(raw_w, raw_h, rot);

            ensure_page_resource(&mut doc, page_id, "Font", "F_TK_WM", font_id);
            ensure_page_resource(&mut doc, page_id, "ExtGState", "GS_TK_WM", gs_id);

            let approx_text_w = text.chars().count() as f32 * font_size * 0.58;
            let content = if diagonal {
                let cos45 = 0.7071_f32;
                let sin45 = 0.7071_f32;
                let cx =
                    (vis_w * 0.5) - (approx_text_w * 0.5 * cos45) + (font_size * 0.25 * sin45);
                let cy =
                    (vis_h * 0.5) - (approx_text_w * 0.5 * sin45) - (font_size * 0.25 * cos45);
                format!(
                    "q\n{rcm}/GS_TK_WM gs\n0.35 0.35 0.35 rg\nBT\n/F_TK_WM {fs:.1} Tf\n{c:.4} {s:.4} {ns:.4} {c:.4} {x:.2} {y:.2} Tm\n({txt}) Tj\nET\nQ\n",
                    rcm = rot_cm,
                    fs = font_size,
                    c = cos45,
                    s = sin45,
                    ns = -sin45,
                    x = cx,
                    y = cy,
                    txt = escaped
                )
            } else {
                let x = ((vis_w - approx_text_w) * 0.5).max(24.0);
                let y = vis_h - font_size - 28.0;
                format!(
                    "q\n{rcm}/GS_TK_WM gs\n0.35 0.35 0.35 rg\nBT\n/F_TK_WM {fs:.1} Tf\n1 0 0 1 {x:.2} {y:.2} Tm\n({txt}) Tj\nET\nQ\n",
                    rcm = rot_cm,
                    fs = font_size,
                    x = x,
                    y = y,
                    txt = escaped
                )
            };

            append_page_content_isolated(&mut doc, page_id, q_id, cap_q_id, content.into_bytes());
        }
    }

    doc.compress();
    save_document_atomic(&mut doc, output)?;

    Ok(format!(
        "Added watermark '{}' to {} page(s): {}",
        text,
        targets.len(),
        output.display()
    ))
}

pub fn add_page_numbers(
    input: &Path,
    output: &Path,
    position: PageNumPosition,
    format: PageNumFormat,
    start_num: u32,
    font_size: f32,
) -> Result<String, String> {
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });

    let q_id = doc.add_object(Object::Stream(Stream::new(dictionary! {}, b"q\n".to_vec())));
    let cap_q_id = doc.add_object(Object::Stream(Stream::new(dictionary! {}, b"\nQ\n".to_vec())));

    for (idx, (_, &page_id)) in pages.iter().enumerate() {
        let num = start_num + idx as u32;
        let display_total = start_num + total - 1;
        let label = match format {
            PageNumFormat::NumberOnly => format!("{}", num),
            PageNumFormat::NumberOfTotal => format!("{} / {}", num, display_total),
            PageNumFormat::PageNOfTotal => format!("Page {} of {}", num, display_total),
        };

        let (raw_w, raw_h) = get_page_size(&doc, page_id);
        let rot = get_page_rotation(&doc, page_id);
        let (vis_w, vis_h, rot_cm) = upright_transform(raw_w, raw_h, rot);

        ensure_page_resource(&mut doc, page_id, "Font", "F_TK_PN", font_id);

        let approx_w = label.chars().count() as f32 * font_size * 0.52;
        let margin = 28.0;
        let (x, y) = match position {
            PageNumPosition::BottomCenter => ((vis_w - approx_w) * 0.5, margin),
            PageNumPosition::BottomRight => ((vis_w - approx_w - margin).max(margin), margin),
            PageNumPosition::BottomLeft => (margin, margin),
            PageNumPosition::TopRight => (
                (vis_w - approx_w - margin).max(margin),
                (vis_h - margin - font_size).max(margin),
            ),
        };

        let content = format!(
            "q\n{rcm}0.25 0.25 0.25 rg\nBT\n/F_TK_PN {fs:.1} Tf\n1 0 0 1 {x:.2} {y:.2} Tm\n({txt}) Tj\nET\nQ\n",
            rcm = rot_cm,
            fs = font_size,
            x = x,
            y = y,
            txt = encode_pdf_winansi(&label)
        );
        append_page_content_isolated(&mut doc, page_id, q_id, cap_q_id, content.into_bytes());
    }

    doc.compress();
    save_document_atomic(&mut doc, output)?;

    Ok(format!(
        "Stamped page numbers on {} page(s): {}",
        total,
        output.display()
    ))
}

pub fn extract_text(input: &Path, range_spec: &str) -> Result<String, String> {
    let doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    let total = doc.get_pages().len() as u32;
    if total == 0 {
        return Err("PDF has no pages.".to_string());
    }
    let pages = parse_page_ranges(range_spec, total)?;
    let text = doc
        .extract_text(&pages)
        .map_err(|e| format!("Text extraction failed: {}", e))?;
    Ok(text)
}

/// Converts PNG/JPEG/WebP images into a clean, compressed PDF — decoding one image at a time
/// so peak memory stays low even for large photo batches.
pub fn images_to_pdf(images: &[PathBuf], output: &Path, fit_a4: bool) -> Result<String, String> {
    if images.is_empty() {
        return Err("Select at least one image (PNG, JPG, or WebP).".to_string());
    }

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids: Vec<Object> = Vec::with_capacity(images.len());

    for img_path in images {
        let dyn_img = image::open(img_path)
            .map_err(|e| format!("Failed to open '{}': {}", img_path.display(), e))?;
        let rgb = dyn_img.to_rgb8();
        let (img_w, img_h) = rgb.dimensions();
        let raw_bytes = rgb.into_raw();
        drop(dyn_img); // drop decoded DynamicImage immediately

        let mut img_stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => img_w as i64,
                "Height" => img_h as i64,
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
            },
            raw_bytes,
        );
        let _ = img_stream.compress();
        let img_id = doc.add_object(Object::Stream(img_stream));

        let (page_w, page_h, draw_w, draw_h, offset_x, offset_y) = if fit_a4 {
            let a4_w = 595.28_f32;
            let a4_h = 841.89_f32;
            let margin = 24.0_f32;
            let max_w = a4_w - margin * 2.0;
            let max_h = a4_h - margin * 2.0;
            let scale = (max_w / img_w as f32).min(max_h / img_h as f32);
            let dw = img_w as f32 * scale;
            let dh = img_h as f32 * scale;
            (a4_w, a4_h, dw, dh, (a4_w - dw) * 0.5, (a4_h - dh) * 0.5)
        } else {
            let pw = img_w as f32 * 0.75;
            let ph = img_h as f32 * 0.75;
            (pw, ph, pw, ph, 0.0, 0.0)
        };

        let content_str = format!(
            "q\n{dw:.2} 0 0 {dh:.2} {ox:.2} {oy:.2} cm\n/Im0 Do\nQ\n",
            dw = draw_w,
            dh = draw_h,
            ox = offset_x,
            oy = offset_y
        );
        let mut content_stream = Stream::new(dictionary! {}, content_str.into_bytes());
        let _ = content_stream.compress();
        let content_id = doc.add_object(Object::Stream(content_stream));

        let resources = dictionary! {
            "XObject" => dictionary! {
                "Im0" => Object::Reference(img_id),
            },
        };

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => resources,
            "Contents" => Object::Reference(content_id),
        });
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => images.len() as i64,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    doc.trailer.set("Root", Object::Reference(catalog_id));
    save_document_atomic(&mut doc, output)?;

    Ok(format!(
        "Created PDF from {} image(s): {}",
        images.len(),
        output.display()
    ))
}

pub fn unlock_pdf(input: &Path, output: &Path, password: &str) -> Result<String, String> {
    let mut doc = Document::load(input).map_err(|e| format!("Failed to load PDF: {}", e))?;
    if !doc.is_encrypted() {
        return Err("This PDF is not encrypted.".to_string());
    }
    doc.decrypt(password)
        .map_err(|e| format!("Failed to unlock PDF (check password): {:?}", e))?;
    save_document_atomic(&mut doc, output)?;
    Ok(format!("Unlocked PDF saved to {}", output.display()))
}

// --- Helpers ---

/// Safely saves a PDF by writing to a sibling temp file first and then atomically
/// replacing `output`, so a failed save can never corrupt or destroy an existing file.
fn save_document_atomic(doc: &mut Document, output: &Path) -> Result<(), String> {
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    let file_name = output
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output.pdf");
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let tmp_path = parent.join(format!(".{}.{}.{}.tmp", file_name, pid, nanos));

    if let Err(e) = doc.save(&tmp_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to save PDF: {}", e));
    }

    if let Err(e) = atomic_replace_file(&tmp_path, output) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to finalize saved PDF: {}", e));
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn atomic_replace_file(src: &Path, dst: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let src_w: Vec<u16> = src.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst_w: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();
    let ok = unsafe {
        MoveFileExW(
            src_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error().to_string())
    }
}

#[cfg(not(target_os = "windows"))]
fn atomic_replace_file(src: &Path, dst: &Path) -> Result<(), String> {
    fs::rename(src, dst).map_err(|e| e.to_string())
}

/// Encodes text for a PDF Type1 font with `/Encoding /WinAnsiEncoding` (Windows-1252).
/// Preserves Latin-1 accented characters and common punctuation (€, £, ©, ®, ™, –, —, •)
/// using octal escapes instead of turning non-ASCII characters into spaces.
fn encode_pdf_winansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for ch in s.chars() {
        let byte: Option<u8> = match ch {
            '(' => {
                out.push_str("\\(");
                continue;
            }
            ')' => {
                out.push_str("\\)");
                continue;
            }
            '\\' => {
                out.push_str("\\\\");
                continue;
            }
            c if (0x20..=0x7E).contains(&(c as u32)) => {
                out.push(c);
                continue;
            }
            // Latin-1 Supplement (0xA0..=0xFF) maps 1:1 in WinAnsiEncoding
            c if (0xA0..=0xFF).contains(&(c as u32)) => Some(c as u8),
            // Windows-1252 / WinAnsi special characters (0x80..=0x9F)
            '€' => Some(0x80),
            '‚' => Some(0x82),
            'ƒ' => Some(0x83),
            '„' => Some(0x84),
            '…' => Some(0x85),
            '†' => Some(0x86),
            '‡' => Some(0x87),
            'ˆ' => Some(0x88),
            '‰' => Some(0x89),
            'Š' => Some(0x8A),
            '‹' => Some(0x8B),
            'Œ' => Some(0x8C),
            'Ž' => Some(0x8E),
            '‘' => Some(0x91),
            '’' => Some(0x92),
            '“' => Some(0x93),
            '”' => Some(0x94),
            '•' => Some(0x95),
            '–' => Some(0x96),
            '—' => Some(0x97),
            '˜' => Some(0x98),
            '™' => Some(0x99),
            'š' => Some(0x9A),
            '›' => Some(0x9B),
            'œ' => Some(0x9C),
            'ž' => Some(0x9E),
            'Ÿ' => Some(0x9F),
            _ => None,
        };

        if let Some(b) = byte {
            out.push_str(&format!("\\{:03o}", b));
        } else {
            out.push('?');
        }
    }
    out
}

/// Reads effective page `/Rotate` (0, 90, 180, or 270 clockwise), including inheritance from parent `/Pages`.
fn get_page_rotation(doc: &Document, page_id: ObjectId) -> i64 {
    let mut cur = Some(page_id);
    let mut depth = 0;
    while let Some(id) = cur {
        if depth > 16 {
            break;
        }
        depth += 1;
        let Ok(dict) = doc.get_dictionary(id) else {
            break;
        };
        if let Ok(rot) = dict.get(b"Rotate").and_then(|o| o.as_i64()) {
            return rot.rem_euclid(360);
        }
        cur = dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
    }
    0
}

/// Returns `(visual_width, visual_height, cm_prefix)` so an overlay drawn in upright
/// visual coordinates `(0..visual_width, 0..visual_height)` renders upright on a page
/// rotated by `rot` degrees clockwise.
fn upright_transform(w: f32, h: f32, rot: i64) -> (f32, f32, String) {
    match rot.rem_euclid(360) {
        90 => (h, w, format!("0 -1 1 0 0 {:.2} cm\n", h)),
        180 => (w, h, format!("-1 0 0 -1 {:.2} {:.2} cm\n", w, h)),
        270 => (h, w, format!("0 1 -1 0 {:.2} 0 cm\n", w)),
        _ => (w, h, String::new()),
    }
}

fn read_pdf_string(dict: &lopdf::Dictionary, key: &[u8]) -> String {
    match dict.get(key) {
        Ok(Object::String(bytes, _)) => String::from_utf8_lossy(bytes).into_owned(),
        _ => String::new(),
    }
}

fn set_or_remove_str(dict: &mut lopdf::Dictionary, key: &str, val: &str) {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        dict.remove(key.as_bytes());
    } else {
        dict.set(
            key,
            Object::String(trimmed.as_bytes().to_vec(), StringFormat::Literal),
        );
    }
}

fn get_page_size(doc: &Document, page_id: ObjectId) -> (f32, f32) {
    if let Ok(dict) = doc.get_dictionary(page_id) {
        if let Some(sz) = parse_mediabox(doc, dict) {
            return sz;
        }
        if let Ok(Object::Reference(parent_id)) = dict.get(b"Parent") {
            if let Ok(pdict) = doc.get_dictionary(*parent_id) {
                if let Some(sz) = parse_mediabox(doc, pdict) {
                    return sz;
                }
            }
        }
    }
    (595.28, 841.89) // Standard A4 fallback
}

fn parse_mediabox(doc: &Document, dict: &lopdf::Dictionary) -> Option<(f32, f32)> {
    let mb = dict.get(b"MediaBox").ok()?;
    let arr = match mb {
        Object::Array(a) => a,
        Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok()?,
        _ => return None,
    };
    if arr.len() < 4 {
        return None;
    }
    let to_f32 = |o: &Object| -> f32 {
        match o {
            Object::Integer(i) => *i as f32,
            Object::Real(r) => *r,
            _ => 0.0,
        }
    };
    let x0 = to_f32(&arr[0]);
    let y0 = to_f32(&arr[1]);
    let x1 = to_f32(&arr[2]);
    let y1 = to_f32(&arr[3]);
    let w = (x1 - x0).abs();
    let h = (y1 - y0).abs();
    if w > 10.0 && h > 10.0 {
        Some((w, h))
    } else {
        None
    }
}

/// Copies inherited /MediaBox, /Resources, and /Rotate from ancestor /Pages nodes onto a page
/// so reparenting during merge or reorder never loses fonts, dimensions, or orientation.
fn materialize_inherited_page_attrs(doc: &Document, page_id: ObjectId, page_obj: &mut Object) {
    let Ok(page_dict) = page_obj.as_dict_mut() else {
        return;
    };
    let need_mb = !page_dict.has(b"MediaBox");
    let need_res = !page_dict.has(b"Resources");
    let need_rot = !page_dict.has(b"Rotate");
    if !need_mb && !need_res && !need_rot {
        return;
    }

    let mut cur_parent = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Parent").ok())
        .and_then(|o| o.as_reference().ok());

    let mut found_mb: Option<Object> = None;
    let mut found_res: Option<Object> = None;
    let mut found_rot: Option<Object> = None;
    let mut depth = 0;

    while let Some(pid) = cur_parent {
        if depth > 16 {
            break;
        }
        depth += 1;
        let Ok(pdict) = doc.get_dictionary(pid) else {
            break;
        };
        if need_mb && found_mb.is_none() {
            if let Ok(mb) = pdict.get(b"MediaBox") {
                found_mb = Some(mb.clone());
            }
        }
        if need_res && found_res.is_none() {
            if let Ok(res) = pdict.get(b"Resources") {
                found_res = Some(res.clone());
            }
        }
        if need_rot && found_rot.is_none() {
            if let Ok(rot) = pdict.get(b"Rotate") {
                found_rot = Some(rot.clone());
            }
        }
        if (!need_mb || found_mb.is_some())
            && (!need_res || found_res.is_some())
            && (!need_rot || found_rot.is_some())
        {
            break;
        }
        cur_parent = pdict
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }

    if let Some(mb) = found_mb {
        page_dict.set("MediaBox", mb);
    }
    if let Some(res) = found_res {
        page_dict.set("Resources", res);
    }
    if let Some(rot) = found_rot {
        page_dict.set("Rotate", rot);
    }
}

/// Safely inserts a resource entry (e.g., Font or ExtGState) into a page's /Resources
/// WITHOUT clobbering indirect /Font or /ExtGState references or inherited /Resources.
fn ensure_page_resource(
    doc: &mut Document,
    page_id: ObjectId,
    category: &str,
    entry_name: &str,
    entry_id: ObjectId,
) {
    // 1. Check if the page has /Resources (inline or indirect)
    let page_res_val = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Resources").ok())
        .cloned();

    // If the page lacks /Resources, check parent /Pages for inherited /Resources
    let effective_res = match page_res_val {
        Some(v) => Some(v),
        None => {
            let mut cur_parent = doc
                .get_dictionary(page_id)
                .ok()
                .and_then(|d| d.get(b"Parent").ok())
                .and_then(|o| o.as_reference().ok());
            let mut inherited = None;
            let mut depth = 0;
            while let Some(pid) = cur_parent {
                if depth > 16 {
                    break;
                }
                depth += 1;
                let Ok(pdict) = doc.get_dictionary(pid) else {
                    break;
                };
                if let Ok(r) = pdict.get(b"Resources") {
                    inherited = Some(r.clone());
                    break;
                }
                cur_parent = pdict
                    .get(b"Parent")
                    .ok()
                    .and_then(|o| o.as_reference().ok());
            }
            if let Some(ref inh) = inherited {
                if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
                    page_dict.set("Resources", inh.clone());
                }
            }
            inherited
        }
    };

    // 2. Determine whether /Resources is an indirect reference or inline dictionary
    match effective_res {
        Some(Object::Reference(res_id)) => {
            // Check if category inside referenced /Resources is itself an indirect reference
            let cat_ref = doc
                .get_dictionary(res_id)
                .ok()
                .and_then(|d| d.get(category.as_bytes()).ok())
                .and_then(|o| o.as_reference().ok());

            if let Some(cat_id) = cat_ref {
                if let Ok(Object::Dictionary(cat_dict)) = doc.get_object_mut(cat_id) {
                    cat_dict.set(entry_name, Object::Reference(entry_id));
                    return;
                }
            }

            if let Ok(Object::Dictionary(res_dict)) = doc.get_object_mut(res_id) {
                insert_into_inline_category(res_dict, category, entry_name, entry_id);
            }
        }
        Some(Object::Dictionary(_)) => {
            // Check if category inside inline /Resources is an indirect reference
            let cat_ref = doc
                .get_dictionary(page_id)
                .ok()
                .and_then(|pd| pd.get(b"Resources").ok())
                .and_then(|r| r.as_dict().ok())
                .and_then(|rd| rd.get(category.as_bytes()).ok())
                .and_then(|o| o.as_reference().ok());

            if let Some(cat_id) = cat_ref {
                if let Ok(Object::Dictionary(cat_dict)) = doc.get_object_mut(cat_id) {
                    cat_dict.set(entry_name, Object::Reference(entry_id));
                    return;
                }
            }

            if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
                if let Ok(Object::Dictionary(res_dict)) = page_dict.get_mut(b"Resources") {
                    insert_into_inline_category(res_dict, category, entry_name, entry_id);
                }
            }
        }
        _ => {
            // Page had no /Resources anywhere — create one cleanly
            let mut res_dict = lopdf::Dictionary::new();
            insert_into_inline_category(&mut res_dict, category, entry_name, entry_id);
            if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
                page_dict.set("Resources", Object::Dictionary(res_dict));
            }
        }
    }
}

fn insert_into_inline_category(
    res_dict: &mut lopdf::Dictionary,
    category: &str,
    entry_name: &str,
    entry_id: ObjectId,
) {
    if let Ok(Object::Dictionary(cat_dict)) = res_dict.get_mut(category.as_bytes()) {
        cat_dict.set(entry_name, Object::Reference(entry_id));
    } else {
        res_dict.set(
            category,
            Object::Dictionary(dictionary! {
                entry_name => Object::Reference(entry_id),
            }),
        );
    }
}

/// Wraps existing page /Contents in `q ... Q` before appending overlay bytes so
/// any leftover CTM (like flipped Y-axis from Chrome/Skia/Google Docs) is completely reset.
fn append_page_content_isolated(
    doc: &mut Document,
    page_id: ObjectId,
    q_id: ObjectId,
    cap_q_id: ObjectId,
    bytes: Vec<u8>,
) {
    let mut stream = Stream::new(dictionary! {}, bytes);
    let _ = stream.compress();
    let new_stream_id = doc.add_object(Object::Stream(stream));

    if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
        match page_dict.get(b"Contents").cloned() {
            Ok(Object::Reference(existing_id)) => {
                page_dict.set(
                    "Contents",
                    Object::Array(vec![
                        Object::Reference(q_id),
                        Object::Reference(existing_id),
                        Object::Reference(cap_q_id),
                        Object::Reference(new_stream_id),
                    ]),
                );
            }
            Ok(Object::Array(existing_arr)) => {
                let mut wrapped = Vec::with_capacity(existing_arr.len() + 3);
                wrapped.push(Object::Reference(q_id));
                wrapped.extend(existing_arr);
                wrapped.push(Object::Reference(cap_q_id));
                wrapped.push(Object::Reference(new_stream_id));
                page_dict.set("Contents", Object::Array(wrapped));
            }
            _ => {
                page_dict.set("Contents", Object::Reference(new_stream_id));
            }
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}
