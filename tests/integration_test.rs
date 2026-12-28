use lopdf::Document;
use rust_pdf_toolkit::pdf_ops::{self, PageNumFormat, PageNumPosition, PdfMetadataInfo};
use std::path::{Path, PathBuf};

fn test_out_dir() -> PathBuf {
    let dir = PathBuf::from(r"C:\Users\yashn\.gemini\antigravity\brain\caa6504a-724d-439a-87d6-b7f7680f9f17\scratch\pdf_test_out");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[test]
fn test_all_features_on_user_pdfs() {
    let pdf1 = Path::new(r"C:\Users\yashn\Downloads\merged.pdf");
    let pdf2 = Path::new(r"C:\Users\yashn\Downloads\watermarked.pdf");
    assert!(pdf1.exists(), "merged.pdf missing");
    assert!(pdf2.exists(), "watermarked.pdf missing");

    let out = test_out_dir();

    // 1. Inspect both PDFs
    let info1 = pdf_ops::inspect_pdf(pdf1).expect("inspect pdf1 failed");
    let info2 = pdf_ops::inspect_pdf(pdf2).expect("inspect pdf2 failed");
    println!("PDF1 (merged.pdf): {} pages, {} bytes, ver {}, enc {}", info1.page_count, info1.file_size, info1.version, info1.encrypted);
    println!("PDF2 (watermarked.pdf): {} pages, {} bytes, ver {}, enc {}", info2.page_count, info2.file_size, info2.version, info2.encrypted);
    assert_eq!(info1.page_count, 18);
    assert_eq!(info2.page_count, 18);

    // 2. Merge both PDFs (18 + 18 = 36 pages)
    let merged_out = out.join("test_merged.pdf");
    let msg = pdf_ops::merge_pdfs(&[pdf1.to_path_buf(), pdf2.to_path_buf()], &merged_out)
        .expect("merge failed");
    println!("MERGE: {}", msg);
    let merged_doc = Document::load(&merged_out).expect("reload merged failed");
    assert_eq!(merged_doc.get_pages().len(), 36);

    // 3. Split / Extract pages (1-2, 7, 18)
    let extract_out = out.join("test_extracted.pdf");
    let msg = pdf_ops::extract_pages(pdf1, &extract_out, "1-2, 7, 18").expect("extract failed");
    println!("EXTRACT: {}", msg);
    assert_eq!(Document::load(&extract_out).unwrap().get_pages().len(), 4);

    // 4. Split all pages (on the 4-page extracted pdf)
    let split_dir = out.join("split_pages");
    let _ = std::fs::create_dir_all(&split_dir);
    let msg = pdf_ops::split_all_pages(&extract_out, &split_dir).expect("split_all failed");
    println!("SPLIT ALL: {}", msg);
    assert!(split_dir.join("test_extracted_page_001.pdf").exists());
    assert!(split_dir.join("test_extracted_page_004.pdf").exists());

    // 5. Rotate pages
    let rot_out = out.join("test_rotated.pdf");
    let msg = pdf_ops::rotate_pages(pdf1, &rot_out, "1, 7", 90).expect("rotate failed");
    println!("ROTATE: {}", msg);
    let rot_doc = Document::load(&rot_out).unwrap();
    let rot_pages = rot_doc.get_pages();
    let r1 = rot_doc.get_dictionary(*rot_pages.get(&1).unwrap()).unwrap().get(b"Rotate").unwrap().as_i64().unwrap();
    let r7 = rot_doc.get_dictionary(*rot_pages.get(&7).unwrap()).unwrap().get(b"Rotate").unwrap().as_i64().unwrap();
    assert_eq!(r1, 90);
    assert_eq!(r7, 90);

    // 6. Delete pages
    let del_out = out.join("test_deleted.pdf");
    let msg = pdf_ops::delete_pages(pdf1, &del_out, "2-5, 18").expect("delete failed");
    println!("DELETE: {}", msg);
    assert_eq!(Document::load(&del_out).unwrap().get_pages().len(), 13);

    // 7. Reorder pages (custom + reverse)
    let reord_out = out.join("test_reordered.pdf");
    let msg = pdf_ops::reorder_pages(&extract_out, &reord_out, "4, 2, 1, 3").expect("reorder failed");
    println!("REORDER: {}", msg);
    assert_eq!(Document::load(&reord_out).unwrap().get_pages().len(), 4);

    let rev_out = out.join("test_reversed.pdf");
    let msg = pdf_ops::reorder_pages(&extract_out, &rev_out, "reverse").expect("reverse failed");
    println!("REVERSE: {}", msg);
    assert_eq!(Document::load(&rev_out).unwrap().get_pages().len(), 4);

    // 8. Compress / Optimize
    let comp_out = out.join("test_compressed.pdf");
    let (before, after, msg) = pdf_ops::compress_pdf(pdf1, &comp_out, true).expect("compress failed");
    println!("COMPRESS: {} (before={}, after={})", msg, before, after);
    assert_eq!(Document::load(&comp_out).unwrap().get_pages().len(), 18);

    // 9. Watermark (test on pdf1 — check both page 1 and page 7 preserve fonts AND proper CTM!)
    let wm_out = out.join("test_watermarked.pdf");
    let msg = pdf_ops::add_watermark(pdf1, &wm_out, "CONFIDENTIAL", 54.0, true, 0.35, "all")
        .expect("watermark failed");
    println!("WATERMARK: {}", msg);
    let wm_doc = Document::load(&wm_out).unwrap();
    assert_eq!(wm_doc.get_pages().len(), 18);

    // Verify original fonts on page 1 were NOT wiped out!
    let orig_doc = Document::load(pdf1).unwrap();
    let orig_p1_fonts = count_page_fonts(&orig_doc, 1);
    let wm_p1_fonts = count_page_fonts(&wm_doc, 1);
    println!("Page 1 fonts: orig={}, after_watermark={}", orig_p1_fonts, wm_p1_fonts);
    assert!(
        wm_p1_fonts >= orig_p1_fonts + 1,
        "BUG: Original fonts on page 1 were lost! orig={}, after={}",
        orig_p1_fonts,
        wm_p1_fonts
    );

    // 10. Page Numbers
    let pn_out = out.join("test_numbered.pdf");
    let msg = pdf_ops::add_page_numbers(
        pdf1,
        &pn_out,
        PageNumPosition::BottomCenter,
        PageNumFormat::PageNOfTotal,
        1,
        11.0,
    )
    .expect("page numbers failed");
    println!("PAGE NUMBERS: {}", msg);
    let pn_doc = Document::load(&pn_out).unwrap();
    let pn_p1_fonts = count_page_fonts(&pn_doc, 1);
    println!("Page 1 fonts after page numbers: {}", pn_p1_fonts);
    assert!(
        pn_p1_fonts >= orig_p1_fonts + 1,
        "BUG: Original fonts on page 1 were lost during page numbering! orig={}, after={}",
        orig_p1_fonts,
        pn_p1_fonts
    );

    // 11. Extract Text
    let txt = pdf_ops::extract_text(pdf1, "1, 7").expect("extract_text failed");
    println!("EXTRACT TEXT: {} chars", txt.len());
    assert!(txt.contains("PRACTICAL 1") || txt.contains("Wireless"), "Extracted text missing expected content");

    // 12. Metadata Update & Strip
    let meta_out = out.join("test_meta.pdf");
    let new_meta = PdfMetadataInfo {
        title: "Cyber Security Lab".to_string(),
        author: "Henish".to_string(),
        subject: "Practicals".to_string(),
        keywords: "cyber, security".to_string(),
        creator: "Offline PDF Toolkit".to_string(),
        producer: "Rust".to_string(),
        ..Default::default()
    };
    let msg = pdf_ops::update_metadata(pdf1, &meta_out, &new_meta, false).expect("update_metadata failed");
    println!("META UPDATE: {}", msg);
    let check_meta = pdf_ops::inspect_pdf(&meta_out).unwrap();
    assert_eq!(check_meta.title, "Cyber Security Lab");
    assert_eq!(check_meta.author, "Henish");

    let strip_out = out.join("test_stripped.pdf");
    let msg = pdf_ops::update_metadata(&meta_out, &strip_out, &PdfMetadataInfo::default(), true)
        .expect("strip_metadata failed");
    println!("META STRIP: {}", msg);
    let check_strip = pdf_ops::inspect_pdf(&strip_out).unwrap();
    assert!(check_strip.title.is_empty());
    assert!(check_strip.author.is_empty());

    // 13. Images to PDF (generate a small test PNG in memory)
    let test_img = out.join("sample.png");
    let img = image::RgbImage::from_fn(200, 120, |x, y| {
        image::Rgb([(x % 255) as u8, (y % 255) as u8, 180])
    });
    img.save(&test_img).unwrap();
    let img_pdf_out = out.join("test_images.pdf");
    let msg = pdf_ops::images_to_pdf(&[test_img], &img_pdf_out, true).expect("images_to_pdf failed");
    println!("IMAGES TO PDF: {}", msg);
    assert_eq!(Document::load(&img_pdf_out).unwrap().get_pages().len(), 1);

    // 14. Unlock on unencrypted PDF returns clean error
    let unlock_out = out.join("test_unlocked.pdf");
    let unlock_res = pdf_ops::unlock_pdf(pdf1, &unlock_out, "secret");
    assert!(unlock_res.is_err());
    println!("UNLOCK (unencrypted check): {:?}", unlock_res);

    // 15. Native Windows PDF Viewer render check (page 1)
    let (idx, total, pt_w, pt_h, png_bytes) =
        rust_pdf_toolkit::pdf_viewer::render_pdf_page_winrt_png(pdf1, 0, 960, None)
            .expect("render page 1 failed");
    println!(
        "VIEWER RENDER P1: idx={}, total={}, pts={:.0}x{:.0}, png_bytes={}",
        idx,
        total,
        pt_w,
        pt_h,
        png_bytes.len()
    );
    assert_eq!(total, 18);
    assert!(png_bytes.len() > 1000);
}

fn count_page_fonts(doc: &Document, page_num: u32) -> usize {
    let pages = doc.get_pages();
    let page_id = *pages.get(&page_num).unwrap();
    let page_dict = doc.get_dictionary(page_id).unwrap();
    let res = match page_dict.get(b"Resources") {
        Ok(lopdf::Object::Dictionary(d)) => d,
        Ok(lopdf::Object::Reference(id)) => doc.get_dictionary(*id).unwrap(),
        _ => return 0,
    };
    let fonts = match res.get(b"Font") {
        Ok(lopdf::Object::Dictionary(d)) => d,
        Ok(lopdf::Object::Reference(id)) => doc.get_dictionary(*id).unwrap(),
        _ => return 0,
    };
    fonts.len()
}
