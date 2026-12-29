# Offline PDF Toolkit

A fast, **100% offline**, low-memory Windows PDF reader and editor written in Rust. Zero cloud uploads, zero telemetry, and zero external runtime dependencies.

## Download (Windows 10 / 11 64-bit)
Download the latest standalone **`OfflinePDFToolkit.exe`** (~5 MB) or **`OfflinePDFToolkit-Windows-x64.zip`** (includes optional per-user Start Menu/Desktop installer & right-click *"Open with"* integration) from the [**Latest GitHub Release**](https://github.com/yxsh97/pdftoolkit/releases/latest).

No Rust, .NET, WebView2, or Visual C++ Redistributable required.

## Screenshots

| Home Screen (Open PDF) | Options Hub (3-Column Spotlight Grid) |
| --- | --- |
| ![Home Screen](docs/screenshots/home.png) | ![Options Hub](docs/screenshots/action-hub.png) |

## Workflow & UI
1. **Open a PDF** (browse or drag & drop) — or jump straight into **Merge Multiple PDFs** / **Images to PDF**.
2. **Choose an action** from the spacious **Options Hub** featuring native Rust React Bits–inspired **Spotlight Cards** (cursor-following radial glow, color-coded category pills) and **Shiny Buttons**.
3. **Run & Save**, then click **← Back to Options** to perform another action on the same PDF, or **Close** to switch files.
4. **Light / Dark Theme**: Remembers your last selected theme automatically across restarts.

## Features
- **View PDF**: Native offline Windows PDF rendering (`Windows.Data.Pdf`) inside a short-lived isolated helper subprocess, with instant GPU zoom (`50%`–`250%`, Fit Width), keyboard navigation (`Left`/`Right`, `PageUp`/`PageDown`), Fullscreen (`F11` / `Esc`), and password support.
- **Merge PDFs**: Combine multiple PDFs in custom order while preserving inherited page dimensions, fonts, and rotation.
- **Split / Extract Pages**: Extract page ranges (`1-3, 5, 8-10`) or split every page into separate PDFs (single-load clone for speed).
- **Rotate Pages**: Rotate all or selected pages by `90°`, `180°`, or `270°`.
- **Delete & Reorder**: Delete pages or rearrange into any custom order (`3, 1, 2` or `reverse`), preserving inherited page attributes.
- **Compress / Optimize**: Losslessly prune unused objects, delete empty streams, renumber object tables, apply Flate compression, and optionally strip metadata.
- **Add Watermark**: Semi-transparent diagonal or top-header watermarks with WinAnsi Unicode support (`é`, `€`, `©`, `—`, etc.) and automatic upright alignment on `90°`/`180°`/`270°` rotated pages.
- **Add Page Numbers**: Stamp `1`, `1 / N`, or `Page 1 of N` at Bottom Center/Right/Left or Top Right with rotation awareness.
- **Extract Text**: Extract plain text from any page range with live preview, clipboard copy, and `.txt` export.
- **Images to PDF**: Convert PNG, JPEG, and WebP images into a compressed multi-page PDF.
- **Inspect & Metadata**: Inspect properties, edit Title/Author/Subject/Keywords/Creator/Producer, or strip all metadata.
- **Unlock PDF**: Decrypt password-protected PDFs.

## Security & Reliability
- **100% Local**: No network access or external services.
- **Safe Password Handling**: Viewer passwords are piped to the isolated render helper over `stdin` rather than command-line arguments.
- **Atomic Saves**: Every write operation saves to a sibling temporary file first and atomically replaces the destination (`MoveFileExW` on Windows), so a failed save never corrupts an existing PDF.

## Measured Memory Footprint (Windows 11 x64)
| State | Private Working Set (Task Manager) | Total Working Set |
| --- | --- | --- |
| Idle / Options Hub | ~25–35 MB | ~50–90 MB |
| Viewing an 18-page PDF (with zoom) | ~30–40 MB | ~55 MB |
| *Comparison: Adobe Acrobat Reader (same PDF)* | *~990 MB* | — |

*Why it stays low*: Parsed PDF documents are never held resident in UI memory; the native Windows Direct2D/WinRT PDF renderer runs in a short-lived hidden subprocess so its ~200+ MB engine is reclaimed by the OS immediately after each page renders; and leaving the viewer frees the page texture and trims the working set.

## Project Structure
```text
src/
├── lib.rs             # Core library exports
├── main.rs            # Application shell, window setup, and --render-page helper entry
├── pdf_ops.rs         # Offline PDF manipulation engine (lopdf + atomic saves)
├── pdf_viewer.rs      # Isolated Windows.Data.Pdf page renderer
├── sys_util.rs        # Private working-set RAM meter, theme persistence, Explorer reveal
└── ui/
    ├── mod.rs         # App state, palette, shared layout helpers
    ├── components.rs  # Native SpotlightCard, ShinyButton, and PillBadge components
    ├── home.rs        # Home Open screen & Action Hub bento grid
    ├── viewer.rs      # Built-in PDF viewer screen
    └── tools.rs       # All 11 PDF tool screens
tests/
└── integration_test.rs # Self-contained portable integration tests
```

## Build & Test from Source
```powershell
cargo test
cargo build --release
.\target\release\rust-pdf-toolkit.exe
```

## License
Released under the [MIT License](LICENSE).
