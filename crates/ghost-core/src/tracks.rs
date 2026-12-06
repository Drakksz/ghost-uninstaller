use crate::models::{format_bytes, OperationResult, TrackCategory, TrackCleanerItem};
use crate::win32::{self, CREATE_NO_WINDOW};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

pub fn build_tracks_catalog() -> Vec<TrackCleanerItem> {
    let mk = |id: &str, cat: TrackCategory, grp: &str, name: &str, desc: &str, proc_chk: Option<&str>, sel: bool| TrackCleanerItem {
        id: id.into(),
        category: cat,
        sub_group: grp.into(),
        name: name.into(),
        description: desc.into(),
        requires_browser_closed: proc_chk.is_some(),
        process_name_to_check: proc_chk.map(str::to_string),
        estimated_bytes: 0,
        item_count: 0,
        selected: sel,
    };

    vec![
        mk("win.recent", TrackCategory::Windows, "Explorer", "Recent Documents List", "Shortcuts in Windows Recent Items folder.", None, true),
        mk("win.runmru", TrackCategory::Windows, "Explorer", "Start Menu Run History", "Win+R dialog command history.", None, true),
        mk("win.typedpaths", TrackCategory::Windows, "Explorer", "Explorer Address Bar History", "TypedPaths registry entries in File Explorer.", None, true),
        mk("win.searchmru", TrackCategory::Windows, "Explorer", "Explorer Search History", "WordWheelQuery search terms.", None, true),
        mk("win.clipboard", TrackCategory::Windows, "System", "Clipboard Contents", "Clears active Windows clipboard buffer.", None, false),
        mk("win.dns", TrackCategory::Windows, "Network", "DNS Resolver Cache", "Flushes DNS cache via ipconfig /flushdns.", None, true),
        mk("win.recycle", TrackCategory::Windows, "System", "Empty Recycle Bin", "Permanently empties Windows Recycle Bin.", None, false),
        mk("win.wer", TrackCategory::Windows, "Diagnostics", "Windows Error Reporting Logs", "Archived crash reports in LocalAppData/ProgramData.", None, true),
        mk("br.chrome.cache", TrackCategory::Browser, "Google Chrome", "Chrome Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("chrome.exe"), true),
        mk("br.chrome.history", TrackCategory::Browser, "Google Chrome", "Chrome Browsing & Download History", "SQLite History database across profiles.", Some("chrome.exe"), false),
        mk("br.edge.cache", TrackCategory::Browser, "Microsoft Edge", "Edge Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("msedge.exe"), true),
        mk("br.edge.history", TrackCategory::Browser, "Microsoft Edge", "Edge Browsing History", "SQLite History database across profiles.", Some("msedge.exe"), false),
        mk("br.brave.cache", TrackCategory::Browser, "Brave", "Brave Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("brave.exe"), true),
        mk("br.firefox.cache", TrackCategory::Browser, "Mozilla Firefox", "Firefox Disk Cache (cache2)", "Firefox LocalAppData cache2 entries.", Some("firefox.exe"), true),
        mk("off.word", TrackCategory::Office, "Microsoft Office", "Microsoft Word MRU", "Recent documents & places in Word (15.0 / 16.0).", None, true),
        mk("off.excel", TrackCategory::Office, "Microsoft Office", "Microsoft Excel MRU", "Recent workbooks in Excel (15.0 / 16.0).", None, true),
        mk("off.powerpoint", TrackCategory::Office, "Microsoft Office", "Microsoft PowerPoint MRU", "Recent presentations in PowerPoint.", None, true),
        mk("off.access", TrackCategory::Office, "Microsoft Office", "Microsoft Access MRU", "Recent databases in Access.", None, true),
    ]
}

pub fn scan_tracks(items: &mut [TrackCleanerItem]) {
    for item in items.iter_mut() {
        let (bytes, count) = measure_track(&item.id);
        item.estimated_bytes = bytes;
        item.item_count = count;
    }
}

pub fn clean_selected_tracks(items: &mut [TrackCleanerItem]) -> OperationResult {
    let mut res = OperationResult {
        success: true,
        ..Default::default()
    };

    for item in items.iter_mut().filter(|i| i.selected) {
        if let Some(ref proc_name) = item.process_name_to_check {
            if is_process_running(proc_name) {
                res.items_failed += 1;
                res.errors.push(format!("Skipped '{}': close {} first.", item.name, item.sub_group));
                continue;
            }
        }
        let freed = execute_track_clean(&item.id);
        res.items_processed += 1;
        res.bytes_freed += freed;
        item.estimated_bytes = 0;
        item.item_count = 0;
    }

    res.success = res.items_failed == 0;
    res.message = format!(
        "Cleaned {} privacy track(s), freed {}.{}",
        res.items_processed,
        format_bytes(res.bytes_freed),
        if res.items_failed > 0 {
            format!(" ({} skipped)", res.items_failed)
        } else {
            String::new()
        }
    );
    res
}

fn measure_track(id: &str) -> (u64, usize) {
    match id {
        "win.recent" => recent_folder().map(|d| measure_dir(&d)).unwrap_or((0, 0)),
        "win.runmru" => (0, count_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\RunMRU")),
        "win.typedpaths" => (0, count_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths")),
        "win.searchmru" => (0, count_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery")),
        "win.wer" => measure_dirs(&wer_folders()),
        "br.chrome.cache" => measure_dirs(&chromium_cache_folders("Google", "Chrome")),
        "br.chrome.history" => measure_files(&chromium_history_files("Google", "Chrome")),
        "br.edge.cache" => measure_dirs(&chromium_cache_folders("Microsoft", "Edge")),
        "br.edge.history" => measure_files(&chromium_history_files("Microsoft", "Edge")),
        "br.brave.cache" => measure_dirs(&chromium_cache_folders("BraveSoftware", "Brave-Browser")),
        "br.firefox.cache" => measure_dirs(&firefox_cache_folders()),
        "off.word" => (0, count_office_mru("Word")),
        "off.excel" => (0, count_office_mru("Excel")),
        "off.powerpoint" => (0, count_office_mru("PowerPoint")),
        "off.access" => (0, count_office_mru("Access")),
        _ => (0, 0),
    }
}

fn execute_track_clean(id: &str) -> u64 {
    match id {
        "win.recent" => recent_folder().map(|d| clear_dir_files(&d)).unwrap_or(0),
        "win.runmru" => clear_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\RunMRU"),
        "win.typedpaths" => clear_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths"),
        "win.searchmru" => clear_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery"),
        "win.clipboard" => {
            let _ = win32::clear_clipboard();
            0
        }
        "win.dns" => {
            let _ = Command::new("ipconfig.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .arg("/flushdns")
                .output();
            0
        }
        "win.recycle" => {
            let _ = win32::empty_recycle_bin();
            0
        }
        "win.wer" => wer_folders().iter().map(|d| clear_dir_files(d)).sum(),
        "br.chrome.cache" => chromium_cache_folders("Google", "Chrome").iter().map(|d| clear_dir_files(d)).sum(),
        "br.chrome.history" => delete_files(&chromium_history_files("Google", "Chrome")),
        "br.edge.cache" => chromium_cache_folders("Microsoft", "Edge").iter().map(|d| clear_dir_files(d)).sum(),
        "br.edge.history" => delete_files(&chromium_history_files("Microsoft", "Edge")),
        "br.brave.cache" => chromium_cache_folders("BraveSoftware", "Brave-Browser").iter().map(|d| clear_dir_files(d)).sum(),
        "br.firefox.cache" => firefox_cache_folders().iter().map(|d| clear_dir_files(d)).sum(),
        "off.word" => clear_office_mru("Word"),
        "off.excel" => clear_office_mru("Excel"),
        "off.powerpoint" => clear_office_mru("PowerPoint"),
        "off.access" => clear_office_mru("Access"),
        _ => 0,
    }
}

fn recent_folder() -> Option<PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .filter(|s| !s.is_empty())
        .map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Recent"))
}

fn wer_folders() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            dirs.push(PathBuf::from(&local).join(r"Microsoft\Windows\WER\ReportArchive"));
            dirs.push(PathBuf::from(&local).join(r"Microsoft\Windows\WER\ReportQueue"));
        }
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        if !pd.is_empty() {
            dirs.push(PathBuf::from(&pd).join(r"Microsoft\Windows\WER\ReportArchive"));
        }
    }
    dirs
}

fn chromium_cache_folders(vendor: &str, product: &str) -> Vec<PathBuf> {
    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return Vec::new();
    };
    if local.is_empty() {
        return Vec::new();
    }
    let user_data = PathBuf::from(local).join(vendor).join(product).join("User Data");
    let mut dirs = Vec::new();
    if let Ok(entries) = fs::read_dir(&user_data) {
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && (name.eq_ignore_ascii_case("Default") || name.starts_with("Profile ")) {
                let cache_data = p.join(r"Cache\Cache_Data");
                if cache_data.is_dir() {
                    dirs.push(cache_data);
                } else {
                    let legacy_cache = p.join("Cache");
                    if legacy_cache.is_dir() {
                        dirs.push(legacy_cache);
                    }
                }
                for sub in ["Code Cache", "GPUCache"] {
                    let cand = p.join(sub);
                    if cand.is_dir() {
                        dirs.push(cand);
                    }
                }
            }
        }
    }
    dirs
}

fn chromium_history_files(vendor: &str, product: &str) -> Vec<PathBuf> {
    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return Vec::new();
    };
    if local.is_empty() {
        return Vec::new();
    }
    let user_data = PathBuf::from(local).join(vendor).join(product).join("User Data");
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(&user_data) {
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && (name.eq_ignore_ascii_case("Default") || name.starts_with("Profile ")) {
                for f in ["History", "History-journal", "Visited Links"] {
                    let cand = p.join(f);
                    if cand.is_file() {
                        files.push(cand);
                    }
                }
            }
        }
    }
    files
}

fn firefox_cache_folders() -> Vec<PathBuf> {
    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return Vec::new();
    };
    if local.is_empty() {
        return Vec::new();
    }
    let root = PathBuf::from(local).join(r"Mozilla\Firefox\Profiles");
    let mut dirs = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for e in entries.flatten() {
            let c2 = e.path().join("cache2");
            if c2.is_dir() {
                dirs.push(c2);
            }
        }
    }
    dirs
}

fn measure_dirs(dirs: &[PathBuf]) -> (u64, usize) {
    let mut bytes = 0;
    let mut count = 0;
    for d in dirs {
        let (b, c) = measure_dir(d);
        bytes += b;
        count += c;
    }
    (bytes, count)
}

fn measure_dir(dir: &Path) -> (u64, usize) {
    if !dir.is_dir() {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut count = 0usize;
    for entry in WalkDir::new(dir).into_iter().flatten() {
        if count > 10_000 {
            break;
        }
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                bytes += m.len();
                count += 1;
            }
        }
    }
    (bytes, count)
}

fn measure_files(files: &[PathBuf]) -> (u64, usize) {
    let mut bytes = 0;
    let mut count = 0;
    for f in files {
        if let Ok(m) = fs::metadata(f) {
            bytes += m.len();
            count += 1;
        }
    }
    (bytes, count)
}

fn clear_dir_files(dir: &Path) -> u64 {
    if !dir.is_dir() {
        return 0;
    }
    let mut freed = 0u64;
    for entry in WalkDir::new(dir).into_iter().flatten() {
        if entry.file_type().is_file() {
            let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if fs::remove_file(entry.path()).is_ok() {
                freed += len;
            }
        }
    }
    freed
}

fn delete_files(files: &[PathBuf]) -> u64 {
    let mut freed = 0u64;
    for f in files {
        let len = fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        if fs::remove_file(f).is_ok() {
            freed += len;
        }
    }
    freed
}

fn count_reg_values(sub_path: &str) -> usize {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(sub_path, KEY_READ)
        .map(|k| k.enum_values().count())
        .unwrap_or(0)
}

fn clear_reg_values(sub_path: &str) -> u64 {
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(sub_path, KEY_READ | KEY_WRITE) {
        let names: Vec<String> = k.enum_values().flatten().map(|(n, _)| n).collect();
        for name in names {
            let _ = k.delete_value(&name);
        }
    }
    0
}

fn count_office_mru(app: &str) -> usize {
    let mut total = 0;
    for ver in ["16.0", "15.0"] {
        total += count_reg_values(&format!(r"SOFTWARE\Microsoft\Office\{ver}\{app}\File MRU"));
        total += count_reg_values(&format!(r"SOFTWARE\Microsoft\Office\{ver}\{app}\Place MRU"));
    }
    total
}

fn clear_office_mru(app: &str) -> u64 {
    for ver in ["16.0", "15.0"] {
        clear_reg_values(&format!(r"SOFTWARE\Microsoft\Office\{ver}\{app}\File MRU"));
        clear_reg_values(&format!(r"SOFTWARE\Microsoft\Office\{ver}\{app}\Place MRU"));
    }
    0
}

fn is_process_running(image_name: &str) -> bool {
    Command::new("tasklist")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/FI", &format!("IMAGENAME eq {image_name}"), "/NH"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&image_name.to_lowercase()))
        .unwrap_or(false)
}
