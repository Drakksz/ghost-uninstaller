use crate::models::{format_bytes, OperationResult, TrackCategory, TrackCleanerItem};
use crate::win32::{self, CREATE_NO_WINDOW};
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WOW64_64KEY, KEY_WRITE};
use winreg::RegKey;

#[derive(Clone, Copy)]
enum ChromiumKind {
    Chrome,
    Edge,
    Brave,
    Opera,
    OperaGx,
    Vivaldi,
}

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
        // Windows Privacy & Shell MRU
        mk("win.recent", TrackCategory::Windows, "Explorer", "Recent Documents List", "Shortcuts in Windows Recent Items folder.", None, true),
        mk("win.jumplists", TrackCategory::Windows, "Explorer", "Jump Lists (Taskbar & Start)", "Automatic & Custom Jump List destination histories.", None, true),
        mk("win.runmru", TrackCategory::Windows, "Explorer", "Start Menu Run History", "Win+R dialog command history.", None, true),
        mk("win.typedpaths", TrackCategory::Windows, "Explorer", "Explorer Address Bar History", "TypedPaths registry entries in File Explorer.", None, true),
        mk("win.searchmru", TrackCategory::Windows, "Explorer", "Explorer Search History", "WordWheelQuery search terms.", None, true),
        mk("win.comdlg32", TrackCategory::Windows, "Explorer", "Open/Save Dialog History", "ComDlg32 OpenSavePidlMRU & LastVisitedPidlMRU file dialog history.", None, true),
        mk("win.applets_mru", TrackCategory::Windows, "Explorer", "RegEdit, Paint & WordPad MRU", "RegEdit LastKey and Paint/WordPad recent file lists.", None, true),
        mk("win.clipboard", TrackCategory::Windows, "System", "Clipboard Contents", "Clears active Windows clipboard buffer.", None, false),
        mk("win.dns", TrackCategory::Windows, "Network", "DNS Resolver Cache", "Flushes DNS cache via ipconfig /flushdns.", None, true),
        mk("win.recycle", TrackCategory::Windows, "System", "Empty Recycle Bin", "Permanently empties Windows Recycle Bin.", None, false),
        mk("win.wer", TrackCategory::Windows, "Diagnostics", "Windows Error Reporting Logs", "Archived crash reports in LocalAppData/ProgramData.", None, true),
        // Google Chrome
        mk("br.chrome.cache", TrackCategory::Browser, "Google Chrome", "Chrome Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("chrome.exe"), true),
        mk("br.chrome.history", TrackCategory::Browser, "Google Chrome", "Chrome Browsing & Download History", "SQLite History & Visited Links databases across profiles.", Some("chrome.exe"), false),
        mk("br.chrome.cookies", TrackCategory::Browser, "Google Chrome", "Chrome Cookies", "Saved site cookies & login tokens across profiles.", Some("chrome.exe"), false),
        mk("br.chrome.autofill", TrackCategory::Browser, "Google Chrome", "Chrome Form & Autofill Data", "Web Data autofill entries across profiles.", Some("chrome.exe"), false),
        mk("br.chrome.sessions", TrackCategory::Browser, "Google Chrome", "Chrome Saved Sessions & Tabs", "Open tabs and session restore files in Sessions.", Some("chrome.exe"), false),
        // Microsoft Edge
        mk("br.edge.cache", TrackCategory::Browser, "Microsoft Edge", "Edge Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("msedge.exe"), true),
        mk("br.edge.history", TrackCategory::Browser, "Microsoft Edge", "Edge Browsing History", "SQLite History & Visited Links databases across profiles.", Some("msedge.exe"), false),
        mk("br.edge.cookies", TrackCategory::Browser, "Microsoft Edge", "Edge Cookies", "Saved site cookies & login tokens across profiles.", Some("msedge.exe"), false),
        mk("br.edge.autofill", TrackCategory::Browser, "Microsoft Edge", "Edge Form & Autofill Data", "Web Data autofill entries across profiles.", Some("msedge.exe"), false),
        mk("br.edge.sessions", TrackCategory::Browser, "Microsoft Edge", "Edge Saved Sessions & Tabs", "Open tabs and session restore files in Sessions.", Some("msedge.exe"), false),
        // Brave
        mk("br.brave.cache", TrackCategory::Browser, "Brave", "Brave Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("brave.exe"), true),
        mk("br.brave.history", TrackCategory::Browser, "Brave", "Brave Browsing History", "SQLite History & Visited Links databases across profiles.", Some("brave.exe"), false),
        mk("br.brave.cookies", TrackCategory::Browser, "Brave", "Brave Cookies", "Saved site cookies & login tokens across profiles.", Some("brave.exe"), false),
        mk("br.brave.autofill", TrackCategory::Browser, "Brave", "Brave Form & Autofill Data", "Web Data autofill entries across profiles.", Some("brave.exe"), false),
        mk("br.brave.sessions", TrackCategory::Browser, "Brave", "Brave Saved Sessions & Tabs", "Open tabs and session restore files in Sessions.", Some("brave.exe"), false),
        // Opera
        mk("br.opera.cache", TrackCategory::Browser, "Opera", "Opera Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("opera.exe"), true),
        mk("br.opera.history", TrackCategory::Browser, "Opera", "Opera Browsing History", "SQLite History & Visited Links databases.", Some("opera.exe"), false),
        mk("br.opera.cookies", TrackCategory::Browser, "Opera", "Opera Cookies", "Saved site cookies & login tokens.", Some("opera.exe"), false),
        mk("br.opera.autofill", TrackCategory::Browser, "Opera", "Opera Form & Autofill Data", "Web Data autofill entries.", Some("opera.exe"), false),
        mk("br.opera.sessions", TrackCategory::Browser, "Opera", "Opera Saved Sessions & Tabs", "Open tabs and session restore files in Sessions.", Some("opera.exe"), false),
        // Opera GX
        mk("br.operagx.cache", TrackCategory::Browser, "Opera GX", "Opera GX Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("opera.exe"), true),
        mk("br.operagx.history", TrackCategory::Browser, "Opera GX", "Opera GX Browsing History", "SQLite History & Visited Links databases.", Some("opera.exe"), false),
        mk("br.operagx.cookies", TrackCategory::Browser, "Opera GX", "Opera GX Cookies", "Saved site cookies & login tokens.", Some("opera.exe"), false),
        mk("br.operagx.autofill", TrackCategory::Browser, "Opera GX", "Opera GX Form & Autofill Data", "Web Data autofill entries.", Some("opera.exe"), false),
        mk("br.operagx.sessions", TrackCategory::Browser, "Opera GX", "Opera GX Saved Sessions & Tabs", "Open tabs and session restore files in Sessions.", Some("opera.exe"), false),
        // Vivaldi
        mk("br.vivaldi.cache", TrackCategory::Browser, "Vivaldi", "Vivaldi Cache & Code Cache", "HTTP, GPU, and JS bytecode caches.", Some("vivaldi.exe"), true),
        mk("br.vivaldi.history", TrackCategory::Browser, "Vivaldi", "Vivaldi Browsing History", "SQLite History & Visited Links databases across profiles.", Some("vivaldi.exe"), false),
        mk("br.vivaldi.cookies", TrackCategory::Browser, "Vivaldi", "Vivaldi Cookies", "Saved site cookies & login tokens across profiles.", Some("vivaldi.exe"), false),
        mk("br.vivaldi.autofill", TrackCategory::Browser, "Vivaldi", "Vivaldi Form & Autofill Data", "Web Data autofill entries across profiles.", Some("vivaldi.exe"), false),
        mk("br.vivaldi.sessions", TrackCategory::Browser, "Vivaldi", "Vivaldi Saved Sessions & Tabs", "Open tabs and session restore files in Sessions.", Some("vivaldi.exe"), false),
        // Mozilla Firefox
        mk("br.firefox.cache", TrackCategory::Browser, "Mozilla Firefox", "Firefox Disk Cache (cache2)", "Firefox LocalAppData cache2 entries.", Some("firefox.exe"), true),
        mk("br.firefox.history", TrackCategory::Browser, "Mozilla Firefox", "Firefox Browsing History", "Firefox places.sqlite browsing & download history.", Some("firefox.exe"), false),
        mk("br.firefox.cookies", TrackCategory::Browser, "Mozilla Firefox", "Firefox Cookies", "Firefox cookies.sqlite saved site cookies.", Some("firefox.exe"), false),
        mk("br.firefox.autofill", TrackCategory::Browser, "Mozilla Firefox", "Firefox Form History", "Firefox formhistory.sqlite saved form entries.", Some("firefox.exe"), false),
        mk("br.firefox.sessions", TrackCategory::Browser, "Mozilla Firefox", "Firefox Saved Sessions", "Firefox sessionstore-backups and session restore snapshots.", Some("firefox.exe"), false),
        // Microsoft Office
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

/// Force-close running whitelisted browsers required by currently selected privacy tracks.
/// Returns the number of running browser executables terminated.
pub fn close_running_browsers_for_tracks(items: &[TrackCleanerItem]) -> usize {
    const ALLOWED_BROWSERS: &[&str] = &[
        "chrome.exe",
        "msedge.exe",
        "brave.exe",
        "opera.exe",
        "vivaldi.exe",
        "firefox.exe",
    ];

    let mut targets = HashSet::new();
    for item in items.iter().filter(|i| i.selected) {
        if let Some(ref proc_name) = item.process_name_to_check {
            let lower = proc_name.trim().to_ascii_lowercase();
            if ALLOWED_BROWSERS.contains(&lower.as_str()) {
                targets.insert(lower);
            }
        }
    }

    let mut closed = 0usize;
    for proc_name in targets {
        if !is_process_running(&proc_name) {
            continue;
        }
        if let Ok(out) = Command::new("taskkill.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/F", "/IM", &proc_name])
            .output()
        {
            if out.status.success() {
                closed += 1;
            }
        }
    }
    closed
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
        "win.recent" => recent_folder().map(|d| measure_dir_shallow(&d)).unwrap_or((0, 0)),
        "win.jumplists" => measure_dirs(&jumplist_folders()),
        "win.runmru" => (0, count_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\RunMRU")),
        "win.typedpaths" => (0, count_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths")),
        "win.searchmru" => (0, count_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery")),
        "win.comdlg32" => (0, count_comdlg32_mru()),
        "win.applets_mru" => (0, count_applets_mru()),
        "win.wer" => measure_dirs(&wer_folders()),
        // Chrome
        "br.chrome.cache" => measure_dirs(&chromium_cache_folders(ChromiumKind::Chrome)),
        "br.chrome.history" => measure_files(&chromium_history_files(ChromiumKind::Chrome)),
        "br.chrome.cookies" => measure_files(&chromium_cookie_files(ChromiumKind::Chrome)),
        "br.chrome.autofill" => measure_files(&chromium_autofill_files(ChromiumKind::Chrome)),
        "br.chrome.sessions" => measure_chromium_sessions(ChromiumKind::Chrome),
        // Edge
        "br.edge.cache" => measure_dirs(&chromium_cache_folders(ChromiumKind::Edge)),
        "br.edge.history" => measure_files(&chromium_history_files(ChromiumKind::Edge)),
        "br.edge.cookies" => measure_files(&chromium_cookie_files(ChromiumKind::Edge)),
        "br.edge.autofill" => measure_files(&chromium_autofill_files(ChromiumKind::Edge)),
        "br.edge.sessions" => measure_chromium_sessions(ChromiumKind::Edge),
        // Brave
        "br.brave.cache" => measure_dirs(&chromium_cache_folders(ChromiumKind::Brave)),
        "br.brave.history" => measure_files(&chromium_history_files(ChromiumKind::Brave)),
        "br.brave.cookies" => measure_files(&chromium_cookie_files(ChromiumKind::Brave)),
        "br.brave.autofill" => measure_files(&chromium_autofill_files(ChromiumKind::Brave)),
        "br.brave.sessions" => measure_chromium_sessions(ChromiumKind::Brave),
        // Opera
        "br.opera.cache" => measure_dirs(&chromium_cache_folders(ChromiumKind::Opera)),
        "br.opera.history" => measure_files(&chromium_history_files(ChromiumKind::Opera)),
        "br.opera.cookies" => measure_files(&chromium_cookie_files(ChromiumKind::Opera)),
        "br.opera.autofill" => measure_files(&chromium_autofill_files(ChromiumKind::Opera)),
        "br.opera.sessions" => measure_chromium_sessions(ChromiumKind::Opera),
        // Opera GX
        "br.operagx.cache" => measure_dirs(&chromium_cache_folders(ChromiumKind::OperaGx)),
        "br.operagx.history" => measure_files(&chromium_history_files(ChromiumKind::OperaGx)),
        "br.operagx.cookies" => measure_files(&chromium_cookie_files(ChromiumKind::OperaGx)),
        "br.operagx.autofill" => measure_files(&chromium_autofill_files(ChromiumKind::OperaGx)),
        "br.operagx.sessions" => measure_chromium_sessions(ChromiumKind::OperaGx),
        // Vivaldi
        "br.vivaldi.cache" => measure_dirs(&chromium_cache_folders(ChromiumKind::Vivaldi)),
        "br.vivaldi.history" => measure_files(&chromium_history_files(ChromiumKind::Vivaldi)),
        "br.vivaldi.cookies" => measure_files(&chromium_cookie_files(ChromiumKind::Vivaldi)),
        "br.vivaldi.autofill" => measure_files(&chromium_autofill_files(ChromiumKind::Vivaldi)),
        "br.vivaldi.sessions" => measure_chromium_sessions(ChromiumKind::Vivaldi),
        // Firefox
        "br.firefox.cache" => measure_dirs(&firefox_cache_folders()),
        "br.firefox.history" => measure_files(&firefox_profile_files(&["places.sqlite", "places.sqlite-wal", "places.sqlite-shm"])),
        "br.firefox.cookies" => measure_files(&firefox_profile_files(&["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"])),
        "br.firefox.autofill" => measure_files(&firefox_profile_files(&["formhistory.sqlite", "formhistory.sqlite-wal", "formhistory.sqlite-shm"])),
        "br.firefox.sessions" => measure_firefox_sessions(),
        // Office
        "off.word" => (0, count_office_mru("Word")),
        "off.excel" => (0, count_office_mru("Excel")),
        "off.powerpoint" => (0, count_office_mru("PowerPoint")),
        "off.access" => (0, count_office_mru("Access")),
        _ => (0, 0),
    }
}

fn execute_track_clean(id: &str) -> u64 {
    match id {
        "win.recent" => recent_folder().map(|d| clear_dir_files_shallow(&d)).unwrap_or(0),
        "win.jumplists" => jumplist_folders().iter().map(|d| clear_dir_files(d)).sum(),
        "win.runmru" => clear_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\RunMRU"),
        "win.typedpaths" => clear_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths"),
        "win.searchmru" => clear_reg_values(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery"),
        "win.comdlg32" => clear_comdlg32_mru(),
        "win.applets_mru" => clear_applets_mru(),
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
        // Chrome
        "br.chrome.cache" => chromium_cache_folders(ChromiumKind::Chrome).iter().map(|d| clear_dir_files(d)).sum(),
        "br.chrome.history" => delete_files(&chromium_history_files(ChromiumKind::Chrome)),
        "br.chrome.cookies" => delete_files(&chromium_cookie_files(ChromiumKind::Chrome)),
        "br.chrome.autofill" => delete_files(&chromium_autofill_files(ChromiumKind::Chrome)),
        "br.chrome.sessions" => clear_chromium_sessions(ChromiumKind::Chrome),
        // Edge
        "br.edge.cache" => chromium_cache_folders(ChromiumKind::Edge).iter().map(|d| clear_dir_files(d)).sum(),
        "br.edge.history" => delete_files(&chromium_history_files(ChromiumKind::Edge)),
        "br.edge.cookies" => delete_files(&chromium_cookie_files(ChromiumKind::Edge)),
        "br.edge.autofill" => delete_files(&chromium_autofill_files(ChromiumKind::Edge)),
        "br.edge.sessions" => clear_chromium_sessions(ChromiumKind::Edge),
        // Brave
        "br.brave.cache" => chromium_cache_folders(ChromiumKind::Brave).iter().map(|d| clear_dir_files(d)).sum(),
        "br.brave.history" => delete_files(&chromium_history_files(ChromiumKind::Brave)),
        "br.brave.cookies" => delete_files(&chromium_cookie_files(ChromiumKind::Brave)),
        "br.brave.autofill" => delete_files(&chromium_autofill_files(ChromiumKind::Brave)),
        "br.brave.sessions" => clear_chromium_sessions(ChromiumKind::Brave),
        // Opera
        "br.opera.cache" => chromium_cache_folders(ChromiumKind::Opera).iter().map(|d| clear_dir_files(d)).sum(),
        "br.opera.history" => delete_files(&chromium_history_files(ChromiumKind::Opera)),
        "br.opera.cookies" => delete_files(&chromium_cookie_files(ChromiumKind::Opera)),
        "br.opera.autofill" => delete_files(&chromium_autofill_files(ChromiumKind::Opera)),
        "br.opera.sessions" => clear_chromium_sessions(ChromiumKind::Opera),
        // Opera GX
        "br.operagx.cache" => chromium_cache_folders(ChromiumKind::OperaGx).iter().map(|d| clear_dir_files(d)).sum(),
        "br.operagx.history" => delete_files(&chromium_history_files(ChromiumKind::OperaGx)),
        "br.operagx.cookies" => delete_files(&chromium_cookie_files(ChromiumKind::OperaGx)),
        "br.operagx.autofill" => delete_files(&chromium_autofill_files(ChromiumKind::OperaGx)),
        "br.operagx.sessions" => clear_chromium_sessions(ChromiumKind::OperaGx),
        // Vivaldi
        "br.vivaldi.cache" => chromium_cache_folders(ChromiumKind::Vivaldi).iter().map(|d| clear_dir_files(d)).sum(),
        "br.vivaldi.history" => delete_files(&chromium_history_files(ChromiumKind::Vivaldi)),
        "br.vivaldi.cookies" => delete_files(&chromium_cookie_files(ChromiumKind::Vivaldi)),
        "br.vivaldi.autofill" => delete_files(&chromium_autofill_files(ChromiumKind::Vivaldi)),
        "br.vivaldi.sessions" => clear_chromium_sessions(ChromiumKind::Vivaldi),
        // Firefox
        "br.firefox.cache" => firefox_cache_folders().iter().map(|d| clear_dir_files(d)).sum(),
        "br.firefox.history" => delete_files(&firefox_profile_files(&["places.sqlite", "places.sqlite-wal", "places.sqlite-shm"])),
        "br.firefox.cookies" => delete_files(&firefox_profile_files(&["cookies.sqlite", "cookies.sqlite-wal", "cookies.sqlite-shm"])),
        "br.firefox.autofill" => delete_files(&firefox_profile_files(&["formhistory.sqlite", "formhistory.sqlite-wal", "formhistory.sqlite-shm"])),
        "br.firefox.sessions" => clear_firefox_sessions(),
        // Office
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

fn jumplist_folders() -> Vec<PathBuf> {
    let Some(recent) = recent_folder() else {
        return Vec::new();
    };
    vec![
        recent.join("AutomaticDestinations"),
        recent.join("CustomDestinations"),
    ]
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

fn chromium_profile_dirs(kind: ChromiumKind, for_cache: bool) -> Vec<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").ok().filter(|s| !s.is_empty());
    let roaming = std::env::var("APPDATA").ok().filter(|s| !s.is_empty());

    match kind {
        ChromiumKind::Opera => {
            let mut out = Vec::new();
            if for_cache {
                if let Some(ref l) = local {
                    let p = PathBuf::from(l).join(r"Opera Software\Opera Stable");
                    if p.is_dir() {
                        out.push(p);
                    }
                }
            }
            if let Some(ref r) = roaming {
                let p = PathBuf::from(r).join(r"Opera Software\Opera Stable");
                if p.is_dir() {
                    out.push(p);
                }
            }
            out
        }
        ChromiumKind::OperaGx => {
            let mut out = Vec::new();
            if for_cache {
                if let Some(ref l) = local {
                    let p = PathBuf::from(l).join(r"Opera Software\Opera GX Stable");
                    if p.is_dir() {
                        out.push(p);
                    }
                }
            }
            if let Some(ref r) = roaming {
                let p = PathBuf::from(r).join(r"Opera Software\Opera GX Stable");
                if p.is_dir() {
                    out.push(p);
                }
            }
            out
        }
        ChromiumKind::Chrome | ChromiumKind::Edge | ChromiumKind::Brave | ChromiumKind::Vivaldi => {
            let Some(l) = local else {
                return Vec::new();
            };
            let user_data = match kind {
                ChromiumKind::Chrome => PathBuf::from(l).join(r"Google\Chrome\User Data"),
                ChromiumKind::Edge => PathBuf::from(l).join(r"Microsoft\Edge\User Data"),
                ChromiumKind::Brave => PathBuf::from(l).join(r"BraveSoftware\Brave-Browser\User Data"),
                ChromiumKind::Vivaldi => PathBuf::from(l).join(r"Vivaldi\User Data"),
                _ => unreachable!(),
            };
            let mut profiles = Vec::new();
            if let Ok(entries) = fs::read_dir(&user_data) {
                for e in entries.flatten() {
                    let p = e.path();
                    let name = e.file_name().to_string_lossy().to_string();
                    if p.is_dir() && (name.eq_ignore_ascii_case("Default") || name.starts_with("Profile ")) {
                        profiles.push(p);
                    }
                }
            }
            profiles
        }
    }
}

fn chromium_cache_folders(kind: ChromiumKind) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for p in chromium_profile_dirs(kind, true) {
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
    dirs
}

fn chromium_profile_files(kind: ChromiumKind, rel_paths: &[&str]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for p in chromium_profile_dirs(kind, false) {
        for rel in rel_paths {
            let cand = p.join(rel);
            if cand.is_file() {
                files.push(cand);
            }
        }
    }
    files
}

fn chromium_history_files(kind: ChromiumKind) -> Vec<PathBuf> {
    chromium_profile_files(
        kind,
        &["History", "History-journal", "Visited Links", "Top Sites", "Top Sites-journal"],
    )
}

fn chromium_cookie_files(kind: ChromiumKind) -> Vec<PathBuf> {
    chromium_profile_files(
        kind,
        &[r"Network\Cookies", r"Network\Cookies-journal", "Cookies", "Cookies-journal"],
    )
}

fn chromium_autofill_files(kind: ChromiumKind) -> Vec<PathBuf> {
    chromium_profile_files(kind, &["Web Data", "Web Data-journal"])
}

fn chromium_session_targets(kind: ChromiumKind) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for p in chromium_profile_dirs(kind, false) {
        let sess_dir = p.join("Sessions");
        if sess_dir.is_dir() {
            dirs.push(sess_dir);
        }
        for legacy in ["Current Session", "Current Tabs", "Last Session", "Last Tabs"] {
            let cand = p.join(legacy);
            if cand.is_file() {
                files.push(cand);
            }
        }
    }
    (dirs, files)
}

fn measure_chromium_sessions(kind: ChromiumKind) -> (u64, usize) {
    let (dirs, files) = chromium_session_targets(kind);
    let (db, dc) = measure_dirs(&dirs);
    let (fb, fc) = measure_files(&files);
    (db + fb, dc + fc)
}

fn clear_chromium_sessions(kind: ChromiumKind) -> u64 {
    let (dirs, files) = chromium_session_targets(kind);
    let d_freed: u64 = dirs.iter().map(|d| clear_dir_files(d)).sum();
    let f_freed = delete_files(&files);
    d_freed + f_freed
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

fn firefox_roaming_profile_dirs() -> Vec<PathBuf> {
    let Ok(roaming) = std::env::var("APPDATA") else {
        return Vec::new();
    };
    if roaming.is_empty() {
        return Vec::new();
    }
    let root = PathBuf::from(roaming).join(r"Mozilla\Firefox\Profiles");
    let mut dirs = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            }
        }
    }
    dirs
}

fn firefox_profile_files(names: &[&str]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for p in firefox_roaming_profile_dirs() {
        for n in names {
            let cand = p.join(n);
            if cand.is_file() {
                files.push(cand);
            }
        }
    }
    files
}

fn firefox_session_targets() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for p in firefox_roaming_profile_dirs() {
        let backups = p.join("sessionstore-backups");
        if backups.is_dir() {
            dirs.push(backups);
        }
        let main_sess = p.join("sessionstore.jsonlz4");
        if main_sess.is_file() {
            files.push(main_sess);
        }
    }
    (dirs, files)
}

fn measure_firefox_sessions() -> (u64, usize) {
    let (dirs, files) = firefox_session_targets();
    let (db, dc) = measure_dirs(&dirs);
    let (fb, fc) = measure_files(&files);
    (db + fb, dc + fc)
}

fn clear_firefox_sessions() -> u64 {
    let (dirs, files) = firefox_session_targets();
    let d_freed: u64 = dirs.iter().map(|d| clear_dir_files(d)).sum();
    let f_freed = delete_files(&files);
    d_freed + f_freed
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

fn measure_dir_shallow(dir: &Path) -> (u64, usize) {
    if !dir.is_dir() {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                if let Ok(m) = e.metadata() {
                    bytes += m.len();
                    count += 1;
                }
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

fn clear_dir_files_shallow(dir: &Path) -> u64 {
    if !dir.is_dir() {
        return 0;
    }
    let mut freed = 0u64;
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                let len = e.metadata().map(|m| m.len()).unwrap_or(0);
                if fs::remove_file(&p).is_ok() {
                    freed += len;
                }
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
        .open_subkey_with_flags(sub_path, KEY_READ | KEY_WOW64_64KEY)
        .map(|k| k.enum_values().count())
        .unwrap_or(0)
}

fn clear_reg_values(sub_path: &str) -> u64 {
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(sub_path, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY) {
        let names: Vec<String> = k.enum_values().flatten().map(|(n, _)| n).collect();
        for name in names {
            let _ = k.delete_value(&name);
        }
    }
    0
}

fn count_comdlg32_mru() -> usize {
    const OPEN_SAVE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\OpenSavePidlMRU";
    const LAST_VISITED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\LastVisitedPidlMRU";
    let mut total = count_reg_values(LAST_VISITED);
    if let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(OPEN_SAVE, KEY_READ | KEY_WOW64_64KEY) {
        total += root.enum_values().count();
        for sub_name in root.enum_keys().flatten() {
            if let Ok(sub) = root.open_subkey_with_flags(&sub_name, KEY_READ | KEY_WOW64_64KEY) {
                total += sub.enum_values().count();
            }
        }
    }
    total
}

fn clear_comdlg32_mru() -> u64 {
    const OPEN_SAVE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\OpenSavePidlMRU";
    const LAST_VISITED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ComDlg32\LastVisitedPidlMRU";
    clear_reg_values(LAST_VISITED);
    if let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(OPEN_SAVE, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY) {
        let sub_names: Vec<String> = root.enum_keys().flatten().collect();
        for sub_name in sub_names {
            if let Ok(sub) = root.open_subkey_with_flags(&sub_name, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY) {
                let vals: Vec<String> = sub.enum_values().flatten().map(|(n, _)| n).collect();
                for v in vals {
                    let _ = sub.delete_value(&v);
                }
            }
        }
        let root_vals: Vec<String> = root.enum_values().flatten().map(|(n, _)| n).collect();
        for v in root_vals {
            let _ = root.delete_value(&v);
        }
    }
    0
}

fn count_applets_mru() -> usize {
    const REGEDIT_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Regedit";
    const PAINT_MRU: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Paint\Recent File List";
    const WORDPAD_MRU: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Wordpad\Recent File List";
    let mut total = count_reg_values(PAINT_MRU) + count_reg_values(WORDPAD_MRU);
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(REGEDIT_KEY, KEY_READ | KEY_WOW64_64KEY) {
        if k.get_value::<String, _>("LastKey")
            .ok()
            .is_some_and(|v| !v.trim().is_empty())
        {
            total += 1;
        }
    }
    total
}

fn clear_applets_mru() -> u64 {
    const REGEDIT_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Regedit";
    const PAINT_MRU: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Paint\Recent File List";
    const WORDPAD_MRU: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Wordpad\Recent File List";
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(REGEDIT_KEY, KEY_WRITE | KEY_WOW64_64KEY) {
        let _ = k.delete_value("LastKey");
    }
    clear_reg_values(PAINT_MRU);
    clear_reg_values(WORDPAD_MRU);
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
