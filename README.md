# Offline PDF Toolkit

A fast, 100% offline Windows PDF toolkit written in Rust with a clean native UI and minimal memory usage.

## Features
- **View PDF**: Native offline PDF reader (Windows `Windows.Data.Pdf` in an isolated helper process) with page navigation, instant zoom (`50%`–`250%`, Fit Width), fullscreen mode (`F11` / `Esc`), password support, and CLI "Open with" support.
- **Merge PDFs**: Combine multiple PDFs in custom order.
- **Split / Extract**: Extract page ranges (`1-3, 5, 8-10`) or split every page into separate PDFs.
- **Rotate Pages**: Rotate all or selected pages by `90°`, `180°`, or `270°`.
- **Delete & Reorder**: Remove unwanted pages or reorder (`3, 1, 2` / `reverse`).
- **Compress / Optimize**: Losslessly prune unused objects, compress streams, and optionally strip metadata.
- **Watermark**: Semi-transparent diagonal or header text watermarks with customizable font size and opacity.
- **Page Numbers**: Stamp `1`, `1 / N`, or `Page 1 of N` at configurable positions.
- **Extract Text**: Extract plain text with preview, clipboard copy, and `.txt` export.
- **Images to PDF**: Convert PNG, JPEG, and WebP images into a compressed multi-page PDF.
- **Inspect & Metadata**: View PDF properties, edit metadata fields, or strip all metadata for privacy.
- **Unlock PDF**: Decrypt password-protected PDFs.

## Build & Run
```powershell
cargo build --release
.\target\release\rust-pdf-toolkit.exe
```

## Run Tests
```powershell
cargo test
```
