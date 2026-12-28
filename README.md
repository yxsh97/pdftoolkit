# Offline PDF Toolkit

A fast, **100% offline**, low-memory Windows PDF reader and editor written in Rust. Zero cloud uploads, zero telemetry, zero external runtime dependencies.

## Download (Windows 10 / 11 64-bit)
Download the standalone **`OfflinePDFToolkit.exe`** (~5 MB) or **`OfflinePDFToolkit-Windows-x64.zip`** (includes optional per-user Start Menu/Desktop installer & right-click *"Open with"* integration) from the [**GitHub Releases**](https://github.com/yxsh97/pdftoolkit/releases) page — no Rust, .NET, WebView2, or VC++ Redistributable required.

## Workflow
1. **Open a PDF** (browse or drag & drop) — or jump straight into **Merge Multiple PDFs** / **Images to PDF**.
2. **Choose an action** from the clean Options Hub.
3. **Run & Save** safely (atomic temp-file write + rename so failed saves never corrupt existing files), then click **← Back to Options** to perform another action on the same PDF.

## Features
- **View PDF**: Native offline Windows PDF rendering (`Windows.Data.Pdf`) inside a short-lived isolated helper subprocess (passwords passed over `stdin`, never CLI args), with instant GPU zoom (`50%`–`250%`, Fit Width), keyboard navigation, and Fullscreen (`F11` / `Esc`).
- **Merge PDFs**: Combine multiple PDFs in custom order while preserving inherited page dimensions, fonts, and rotation.
- **Split / Extract Pages**: Extract page ranges (`1-3, 5, 8-10`) or split every page into separate PDFs (single-load clone for speed).
- **Rotate Pages**: Rotate all or selected pages by `90°`, `180°`, or `270°`.
- **Delete & Reorder**: Delete pages or rearrange into any custom order (`3, 1, 2` or `reverse`), preserving inherited page attributes.
- **Compress / Optimize**: Losslessly prune unused objects, delete empty streams, renumber object tables, apply Flate compression, and optionally strip metadata.
- **Add Watermark**: Semi-transparent diagonal or top-header watermarks with WinAnsi Unicode support and automatic upright alignment on rotated pages.
- **Add Page Numbers**: Stamp `1`, `1 / N`, or `Page 1 of N` at Bottom Center/Right/Left or Top Right with rotation awareness.
- **Extract Text**: Extract plain text from any page range with live preview, clipboard copy, and `.txt` export.
- **Images to PDF**: Convert PNG, JPEG, and WebP images into a compressed multi-page PDF.
- **Inspect & Metadata**: Inspect properties, edit Title/Author/Subject/Keywords/Creator/Producer, or strip all metadata.
- **Unlock PDF**: Decrypt password-protected PDFs.

## Measured Memory Footprint (Windows 11 x64)
| State | Private Working Set (Task Manager) | Total Working Set |
| --- | --- | --- |
| Idle / Options Hub | ~25–35 MB | ~50–85 MB |
| Viewing an 18-page PDF (with zoom) | ~30–40 MB | ~55 MB |
| *Comparison: Adobe Acrobat Reader (same PDF)* | *~990 MB* | — |

*Why it stays low*: PDF documents are never held resident in UI memory; the native Windows Direct2D/WinRT PDF renderer runs inside a short-lived hidden subprocess so its ~200+ MB engine is reclaimed by the OS the instant each page renders; and leaving the viewer frees the active page texture and trims the working set.

## Build & Test from Source
```powershell
cargo test
cargo build --release
.\target\release\rust-pdf-toolkit.exe
```

## License
Released under the [MIT License](LICENSE).
