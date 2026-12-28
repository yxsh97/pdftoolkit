/// Lightweight helper to query the current process Private Working Set RAM in MB
/// (the exact metric Windows Task Manager shows in its Memory column),
/// with fallback to total WorkingSetSize on older Windows versions.
#[cfg(target_os = "windows")]
pub fn current_ram_mb() -> f64 {
    use std::mem::size_of;
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    #[repr(C)]
    struct ProcessMemoryCountersEx2 {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
        private_working_set_size: usize,
        shared_commit_usage: u64,
    }

    unsafe {
        let proc = GetCurrentProcess();
        let mut pmc2: ProcessMemoryCountersEx2 = std::mem::zeroed();
        pmc2.cb = size_of::<ProcessMemoryCountersEx2>() as u32;
        if K32GetProcessMemoryInfo(
            proc,
            &mut pmc2 as *mut ProcessMemoryCountersEx2 as *mut PROCESS_MEMORY_COUNTERS,
            pmc2.cb,
        ) != 0
            && pmc2.private_working_set_size > 0
        {
            return pmc2.private_working_set_size as f64 / (1024.0 * 1024.0);
        }

        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(proc, &mut pmc, pmc.cb) != 0 {
            pmc.WorkingSetSize as f64 / (1024.0 * 1024.0)
        } else {
            0.0
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn current_ram_mb() -> f64 {
    0.0
}

/// Hints Windows to trim unused pages from the current process working set
/// after dropping large temporary buffers or closing a PDF page.
#[cfg(target_os = "windows")]
pub fn trim_working_set() {
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

#[cfg(not(target_os = "windows"))]
pub fn trim_working_set() {}

/// Opens Windows Explorer with the specified file or folder selected.
#[cfg(target_os = "windows")]
pub fn reveal_in_explorer(path: &std::path::Path) {
    let arg = if path.is_dir() {
        path.to_string_lossy().into_owned()
    } else {
        format!("/select,{}", path.to_string_lossy())
    };
    let _ = std::process::Command::new("explorer.exe").arg(arg).spawn();
}

#[cfg(not(target_os = "windows"))]
pub fn reveal_in_explorer(_path: &std::path::Path) {}

fn settings_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .or_else(|| std::env::var_os("HOME"))?;
    Some(
        std::path::PathBuf::from(base)
            .join("rust-pdf-toolkit")
            .join("settings.txt"),
    )
}

/// Loads the last saved theme preference (defaults to Light mode if not saved yet).
pub fn load_dark_mode() -> bool {
    let Some(path) = settings_path() else {
        return false;
    };
    std::fs::read_to_string(path)
        .map(|s| s.lines().any(|l| l.trim().eq_ignore_ascii_case("theme=dark")))
        .unwrap_or(false)
}

/// Persists the current theme preference so the app reopens in the same mode.
pub fn save_dark_mode(dark: bool) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let content = if dark { "theme=dark\n" } else { "theme=light\n" };
    let _ = std::fs::write(path, content);
}
