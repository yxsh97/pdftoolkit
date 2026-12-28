use lopdf::{dictionary, Document, Object, Stream};
use rust_pdf_toolkit::pdf_ops::{self, PageNumFormat, PageNumPosition, PdfMetadataInfo};
use std::path::{Path, PathBuf};

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rust_pdf_toolkit_test_{}_{}_{}",
        label,
        std::process::id(),
        nanos
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Generates a valid multi-page PDF with inherited /MediaBox and /Resources on the
/// parent /Pages node (to test inheritance preservation during Merge & Reorder)
/// and an optional 90-degree rotated page.
fn generate_sample_pdf(path: &Path, page_count: u32, rotate_last_90: bool) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let shared_resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => Object::Reference(font_id),
        },
    });

    let mut kids = Vec::new();
    for i in 1..=page_count {
        let content_bytes = format!(
            "BT\n/F1 18 Tf\n72 740 Td\n(Sample Document Page {}) Tj\nET\n",
            i
        )
        .into_bytes();
        let content_id = doc.add_object(Object::Stream(Stream::new(dictionary! {}, content_bytes)));

        let mut page_dict = dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "Contents" => Object::Reference(content_id),
        };
        if rotate_last_90 && i == page_count {
            page_dict.set("Rotate", Object::Integer(90));
        }
        // Intentionally omit MediaBox and Resources on individual pages so they inherit from /Pages
        let page_id = doc.add_object(Object::Dictionary(page_dict));
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => page_count as i64,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => Object::Reference(shared_resources_id),
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    doc.trailer.set("Root", Object::Reference(catalog_id));
    doc.save(path).expect("save generated sample PDF");
}

#[test]
fn test_all_pdf_operations_portable() {
    let dir = make_temp_dir("full_suite");
    let pdf_a = dir.join("sample_a.pdf");
    let pdf_b = dir.join("sample_b.pdf");

    generate_sample_pdf(&pdf_a, 4, true); // 4 pages, page 4 rotated 90 deg
    generate_sample_pdf(&pdf_b, 3, false); // 3 pages

    // 1. Inspect
    let info_a = pdf_ops::inspect_pdf(&pdf_a).expect("inspect A");
    assert_eq!(info_a.page_count, 4);
    assert!(!info_a.encrypted);

    // 2. Merge (4 + 3 = 7 pages) & verify inherited MediaBox/Resources were materialized
    let merged = dir.join("merged.pdf");
    pdf_ops::merge_pdfs(&[pdf_a.clone(), pdf_b.clone()], &merged).expect("merge");
    let merged_doc = Document::load(&merged).expect("load merged");
    assert_eq!(merged_doc.get_pages().len(), 7);
    for (_, &pid) in merged_doc.get_pages().iter() {
        let pdict = merged_doc.get_dictionary(pid).unwrap();
        assert!(pdict.has(b"MediaBox"), "merged page missing MediaBox");
        assert!(pdict.has(b"Resources"), "merged page missing Resources");
    }

    // 3. Extract pages (1-2, 4)
    let extracted = dir.join("extracted.pdf");
    pdf_ops::extract_pages(&pdf_a, &extracted, "1-2, 4").expect("extract");
    assert_eq!(Document::load(&extracted).unwrap().get_pages().len(), 3);

    // 4. Split all pages (single-load clone)
    let split_dir = dir.join("split");
    std::fs::create_dir_all(&split_dir).unwrap();
    pdf_ops::split_all_pages(&pdf_a, &split_dir).expect("split_all");
    for n in 1..=4 {
        let p = split_dir.join(format!("sample_a_page_{:03}.pdf", n));
        assert!(p.exists(), "missing split page {}", n);
        assert_eq!(Document::load(&p).unwrap().get_pages().len(), 1);
    }

    // 5. Rotate pages
    let rotated = dir.join("rotated.pdf");
    pdf_ops::rotate_pages(&pdf_a, &rotated, "1, 4", 90).expect("rotate");
    let rot_doc = Document::load(&rotated).unwrap();
    let rot_pages = rot_doc.get_pages();
    let r1 = rot_doc
        .get_dictionary(*rot_pages.get(&1).unwrap())
        .unwrap()
        .get(b"Rotate")
        .unwrap()
        .as_i64()
        .unwrap();
    let r4 = rot_doc
        .get_dictionary(*rot_pages.get(&4).unwrap())
        .unwrap()
        .get(b"Rotate")
        .unwrap()
        .as_i64()
        .unwrap();
    assert_eq!(r1, 90);
    assert_eq!(r4, 180); // was 90, rotated +90 -> 180

    // 6. Delete pages
    let deleted = dir.join("deleted.pdf");
    pdf_ops::delete_pages(&pdf_a, &deleted, "2-3").expect("delete");
    assert_eq!(Document::load(&deleted).unwrap().get_pages().len(), 2);

    // 7. Reorder pages — verify inherited MediaBox & Resources survive reparenting!
    let reordered = dir.join("reordered.pdf");
    pdf_ops::reorder_pages(&pdf_a, &reordered, "4, 2, 1, 3").expect("reorder");
    let reord_doc = Document::load(&reordered).unwrap();
    assert_eq!(reord_doc.get_pages().len(), 4);
    for (_, &pid) in reord_doc.get_pages().iter() {
        let pdict = reord_doc.get_dictionary(pid).unwrap();
        assert!(pdict.has(b"MediaBox"), "reordered page lost MediaBox");
        assert!(pdict.has(b"Resources"), "reordered page lost Resources");
    }

    // 8. Compress / Optimize (also test atomic overwrite of an existing destination)
    let compressed = dir.join("compressed.pdf");
    pdf_ops::compress_pdf(&merged, &compressed, true).expect("compress 1");
    pdf_ops::compress_pdf(&merged, &compressed, true).expect("compress atomic overwrite");
    assert_eq!(Document::load(&compressed).unwrap().get_pages().len(), 7);
    // Ensure no leftover .tmp files remain in dir
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        assert!(
            !entry.file_name().to_string_lossy().ends_with(".tmp"),
            "leftover temp file found: {:?}",
            entry.path()
        );
    }

    // 9. Watermark with non-ASCII WinAnsi text on rotated + unrotated pages
    let watermarked = dir.join("watermarked.pdf");
    pdf_ops::add_watermark(
        &pdf_a,
        &watermarked,
        "CONFIDENTIAL © 2026 — Café €99",
        42.0,
        true,
        0.25,
        "all",
    )
    .expect("watermark");
    let wm_doc = Document::load(&watermarked).unwrap();
    assert_eq!(wm_doc.get_pages().len(), 4);
    // Verify original F1 font AND new F_TK_WM font both exist on page 1
    let p1_id = *wm_doc.get_pages().get(&1).unwrap();
    let res_obj = wm_doc.get_dictionary(p1_id).unwrap().get(b"Resources").unwrap();
    let res_dict = match res_obj {
        Object::Dictionary(d) => d,
        Object::Reference(id) => wm_doc.get_dictionary(*id).unwrap(),
        _ => panic!("unexpected Resources type"),
    };
    let fonts_dict = match res_dict.get(b"Font").unwrap() {
        Object::Dictionary(d) => d,
        Object::Reference(id) => wm_doc.get_dictionary(*id).unwrap(),
        _ => panic!("unexpected Font type"),
    };
    assert!(fonts_dict.has(b"F1"), "original font F1 was lost!");
    assert!(fonts_dict.has(b"F_TK_WM"), "watermark font F_TK_WM missing!");

    // 10. Page Numbers (including on rotated page 4)
    let numbered = dir.join("numbered.pdf");
    pdf_ops::add_page_numbers(
        &pdf_a,
        &numbered,
        PageNumPosition::BottomCenter,
        PageNumFormat::PageNOfTotal,
        1,
        11.0,
    )
    .expect("page numbers");
    assert_eq!(Document::load(&numbered).unwrap().get_pages().len(), 4);

    // 11. Extract Text
    let txt = pdf_ops::extract_text(&pdf_a, "1, 2").expect("extract text");
    assert!(txt.contains("Sample Document Page 1"));
    assert!(txt.contains("Sample Document Page 2"));

    // 12. Metadata Update & Strip
    let meta_pdf = dir.join("meta.pdf");
    let meta = PdfMetadataInfo {
        title: "Offline Toolkit Test".to_string(),
        author: "CI Runner".to_string(),
        subject: "Verification".to_string(),
        keywords: "rust, pdf".to_string(),
        creator: "Offline PDF Toolkit".to_string(),
        producer: "Rust".to_string(),
        ..Default::default()
    };
    pdf_ops::update_metadata(&pdf_a, &meta_pdf, &meta, false).expect("update metadata");
    let loaded_meta = pdf_ops::inspect_pdf(&meta_pdf).unwrap();
    assert_eq!(loaded_meta.title, "Offline Toolkit Test");
    assert_eq!(loaded_meta.author, "CI Runner");

    let stripped_pdf = dir.join("stripped.pdf");
    pdf_ops::update_metadata(&meta_pdf, &stripped_pdf, &PdfMetadataInfo::default(), true)
        .expect("strip metadata");
    let loaded_stripped = pdf_ops::inspect_pdf(&stripped_pdf).unwrap();
    assert!(loaded_stripped.title.is_empty());
    assert!(loaded_stripped.author.is_empty());

    // 13. Images to PDF
    let img_path = dir.join("sample.png");
    let img = image::RgbImage::from_fn(160, 120, |x, y| {
        image::Rgb([(x % 255) as u8, (y % 255) as u8, 200])
    });
    img.save(&img_path).unwrap();
    let img_pdf = dir.join("images.pdf");
    pdf_ops::images_to_pdf(&[img_path], &img_pdf, true).expect("images_to_pdf");
    assert_eq!(Document::load(&img_pdf).unwrap().get_pages().len(), 1);

    // 14. Unlock on unencrypted PDF returns clean error
    let unlocked = dir.join("unlocked.pdf");
    assert!(pdf_ops::unlock_pdf(&pdf_a, &unlocked, "secret").is_err());

    // 15. Windows native WinRT PDF renderer smoke test
    #[cfg(target_os = "windows")]
    {
        let (idx, total, pt_w, pt_h, png) =
            rust_pdf_toolkit::pdf_viewer::render_pdf_page_winrt_png(&pdf_a, 0, 800, None)
                .expect("WinRT render page 1");
        assert_eq!(idx, 0);
        assert_eq!(total, 4);
        assert!(pt_w > 500.0 && pt_h > 700.0);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}
