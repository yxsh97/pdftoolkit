use std::io::Write;
use std::path::Path;

pub struct RenderedPage {
    pub page_index: u32, // 0-based
    pub total_pages: u32,
    pub page_pt_w: f32,  // logical width in 72-DPI PDF points (e.g. 595 for A4)
    pub page_pt_h: f32,  // logical height in 72-DPI PDF points (e.g. 842 for A4)
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Renders a single PDF page in a short-lived hidden subprocess (`--render-page`) so that
/// Windows' heavy WinRT/Direct2D/D3D11 PDF engine (~200+ MB) NEVER loads into the main GUI
/// process and is 100% reclaimed by the OS the instant the page finishes rendering.
#[cfg(target_os = "windows")]
pub fn render_pdf_page(
    path: &Path,
    page_index: u32,
    max_width: u32,
    password: Option<&str>,
) -> Result<RenderedPage, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let exe = std::env::current_exe().map_err(|e| format!("Cannot locate executable: {}", e))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--render-page")
        .arg(path)
        .arg(page_index.to_string())
        .arg(max_width.clamp(480, 1200).to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start PDF render helper: {}", e))?;

    // Send password securely over stdin (never as a CLI argument visible to other processes)
    if let Some(mut stdin) = child.stdin.take() {
        if let Some(pwd) = password.filter(|s| !s.is_empty()) {
            let _ = stdin.write_all(pwd.as_bytes());
        }
        // Drop stdin to signal EOF to the helper
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Failed to wait for PDF render helper: {}", e))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Failed to render PDF page.".to_string()
        } else {
            err
        });
    }

    if out.stdout.len() < 16 {
        return Err("Render helper returned incomplete data.".to_string());
    }

    let safe_idx = u32::from_le_bytes(out.stdout[0..4].try_into().unwrap());
    let total_pages = u32::from_le_bytes(out.stdout[4..8].try_into().unwrap());
    let page_pt_w = f32::from_le_bytes(out.stdout[8..12].try_into().unwrap());
    let page_pt_h = f32::from_le_bytes(out.stdout[12..16].try_into().unwrap());
    let png_bytes = &out.stdout[16..];

    let img = image::load_from_memory(png_bytes)
        .map_err(|e| format!("Failed to decode rendered page: {}", e))?
        .into_rgba8();
    let (w, h) = img.dimensions();

    Ok(RenderedPage {
        page_index: safe_idx,
        total_pages,
        page_pt_w,
        page_pt_h,
        width: w as usize,
        height: h as usize,
        rgba: img.into_raw(),
    })
}

/// Entry point executed ONLY inside the short-lived `--render-page` helper subprocess.
/// Writes a 16-byte header (`page_index`, `total_pages`, `page_pt_w`, `page_pt_h`) + PNG bytes
/// to stdout and exits immediately so the OS frees 100% of Direct2D/WinRT memory.
#[cfg(target_os = "windows")]
pub fn run_render_helper_cli(args: &[std::ffi::OsString]) -> Result<(), String> {
    if args.len() < 3 {
        return Err("Missing render arguments.".to_string());
    }
    let path = Path::new(&args[0]);
    let page_index: u32 = args[1]
        .to_string_lossy()
        .parse()
        .map_err(|_| "Invalid page index".to_string())?;
    let max_w: u32 = args[2]
        .to_string_lossy()
        .parse()
        .map_err(|_| "Invalid width".to_string())?;

    // Read optional password securely from stdin instead of command-line args
    let mut pwd_buf = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin().lock(), &mut pwd_buf);
    let password = if pwd_buf.is_empty() {
        None
    } else {
        Some(pwd_buf)
    };

    let (safe_idx, total_pages, page_pt_w, page_pt_h, png_bytes) =
        render_pdf_page_winrt_png(path, page_index, max_w, password.as_deref())?;

    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(&safe_idx.to_le_bytes())
        .map_err(|e| e.to_string())?;
    stdout
        .write_all(&total_pages.to_le_bytes())
        .map_err(|e| e.to_string())?;
    stdout
        .write_all(&page_pt_w.to_le_bytes())
        .map_err(|e| e.to_string())?;
    stdout
        .write_all(&page_pt_h.to_le_bytes())
        .map_err(|e| e.to_string())?;
    stdout.write_all(&png_bytes).map_err(|e| e.to_string())?;
    stdout.flush().map_err(|e| e.to_string())?;
    drop(stdout);

    // Exit immediately with code 0 after flushing stdout so Windows.Data.Pdf.dll's
    // WinRT DLL_PROCESS_DETACH teardown doesn't trigger a spurious 0xC0000409 fail-fast.
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        TerminateProcess(GetCurrentProcess(), 0);
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn render_pdf_page_winrt_png(
    path: &Path,
    page_index: u32,
    max_width: u32,
    password: Option<&str>,
) -> Result<(u32, u32, f32, f32, Vec<u8>), String> {
    use windows::core::HSTRING;
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};

    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = abs.to_string_lossy();
    let clean_path = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);
    let hpath = HSTRING::from(clean_path);

    let file = StorageFile::GetFileFromPathAsync(&hpath)
        .map_err(|e| format!("Cannot open file: {}", e))?
        .get()
        .map_err(|e| format!("Cannot access file: {}", e))?;

    let doc = if let Some(pwd) = password.filter(|s| !s.is_empty()) {
        let hpwd = HSTRING::from(pwd);
        PdfDocument::LoadFromFileWithPasswordAsync(&file, &hpwd)
            .map_err(|e| format!("Failed to load PDF: {}", e))?
            .get()
            .map_err(|e| format!("Failed to open PDF (wrong password?): {}", e))?
    } else {
        PdfDocument::LoadFromFileAsync(&file)
            .map_err(|e| format!("Failed to load PDF: {}", e))?
            .get()
            .map_err(|e| format!("Failed to open PDF (may be password-protected): {}", e))?
    };

    let total_pages = doc
        .PageCount()
        .map_err(|e| format!("Cannot read page count: {}", e))?;
    if total_pages == 0 {
        return Err("PDF has no pages.".to_string());
    }

    let safe_idx = page_index.min(total_pages - 1);
    let page = doc
        .GetPage(safe_idx)
        .map_err(|e| format!("Cannot load page {}: {}", safe_idx + 1, e))?;

    let page_size = page
        .Size()
        .map_err(|e| format!("Cannot read page size: {}", e))?;

    // WinRT page.Size() is in 96-DPI DIPs; convert to 72-DPI PDF points
    let page_pt_w = (page_size.Width * 0.75).max(100.0);
    let page_pt_h = (page_size.Height * 0.75).max(100.0);
    let aspect = page_pt_h / page_pt_w;

    let target_w = max_width.clamp(480, 1200);
    let target_h = ((target_w as f32 * aspect).round() as u32).clamp(480, 1800);

    let options = PdfPageRenderOptions::new()
        .map_err(|e| format!("Failed to create render options: {}", e))?;
    let _ = options.SetDestinationWidth(target_w);
    let _ = options.SetDestinationHeight(target_h);

    let stream = InMemoryRandomAccessStream::new()
        .map_err(|e| format!("Failed to create memory stream: {}", e))?;

    page.RenderWithOptionsToStreamAsync(&stream, &options)
        .map_err(|e| format!("Failed to render page: {}", e))?
        .get()
        .map_err(|e| format!("Page render failed: {}", e))?;

    let size = stream
        .Size()
        .map_err(|e| format!("Failed to query stream size: {}", e))? as u32;
    stream
        .Seek(0)
        .map_err(|e| format!("Failed to seek stream: {}", e))?;

    let input_stream = stream
        .GetInputStreamAt(0)
        .map_err(|e| format!("Failed to get input stream: {}", e))?;
    let reader = DataReader::CreateDataReader(&input_stream)
        .map_err(|e| format!("Failed to create DataReader: {}", e))?;
    reader
        .LoadAsync(size)
        .map_err(|e| format!("Failed to load rendered bytes: {}", e))?
        .get()
        .map_err(|e| format!("Failed to read rendered bytes: {}", e))?;

    let mut bytes = vec![0u8; size as usize];
    reader
        .ReadBytes(&mut bytes)
        .map_err(|e| format!("Failed to copy rendered bytes: {}", e))?;

    let _ = page.Close();

    Ok((safe_idx, total_pages, page_pt_w, page_pt_h, bytes))
}

#[cfg(not(target_os = "windows"))]
pub fn render_pdf_page(
    _path: &Path,
    _page_index: u32,
    _max_width: u32,
    _password: Option<&str>,
) -> Result<RenderedPage, String> {
    Err("Native PDF rendering is only supported on Windows.".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn run_render_helper_cli(_args: &[std::ffi::OsString]) -> Result<(), String> {
    Err("Unsupported platform".to_string())
}
