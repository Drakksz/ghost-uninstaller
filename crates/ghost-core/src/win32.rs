use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use walkdir::WalkDir;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
use winreg::RegKey;

/// Win32 process creation flag to suppress flashing console windows for background tools.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, WAIT_TIMEOUT};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
use windows_sys::Win32::System::RestartManager::{
    RmEndSession, RmGetList, RmRegisterResources, RmStartSession, RM_PROCESS_INFO,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, OpenProcessToken,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{
    ExtractIconExW, SHEmptyRecycleBinW, SHFileOperationW, SHGetFileInfoW, ShellExecuteExW,
    ShellExecuteW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
    SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
    SHERB_NOSOUND, SHFILEINFOW, SHFILEOPSTRUCTW, SHGFI_ICON, SHGFI_LARGEICON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, FindWindowW, GetAncestor, GetCursorPos, GetIconInfo, GetWindowTextW,
    GetWindowThreadProcessId, LoadImageW, WindowFromPoint, GA_ROOT, HICON, ICONINFO, IMAGE_ICON,
    LR_LOADFROMFILE, SW_HIDE, SW_SHOWNORMAL,
};

pub fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn to_wide_double_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain([0, 0]).collect()
}

/// Apply Windows 11 native Obsidian dark titlebar, rounded corners, and subtle wine-red border.
pub fn enable_dark_titlebar(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let dark: i32 = 1;
    let round_corners: i32 = 2; // DWMWCP_ROUND
    let caption_obsidian: u32 = 0x0015_0E0E; // COLORREF 0x00BBGGRR -> #0E0E15
    let border_wine: u32 = 0x0033_166B;      // COLORREF 0x00BBGGRR -> #6B1633
    unsafe {
        let hr = DwmSetWindowAttribute(
            hwnd as HWND,
            20, // DWMWA_USE_IMMERSIVE_DARK_MODE
            &dark as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        if hr != 0 {
            let _ = DwmSetWindowAttribute(
                hwnd as HWND,
                19,
                &dark as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            );
        }
        let _ = DwmSetWindowAttribute(
            hwnd as HWND,
            33, // DWMWA_WINDOW_CORNER_PREFERENCE
            &round_corners as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd as HWND,
            35, // DWMWA_CAPTION_COLOR
            &caption_obsidian as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd as HWND,
            34, // DWMWA_BORDER_COLOR
            &border_wine as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

/// Locate a top-level window by exact title and apply Windows 11 Obsidian Wine-Red DWM chrome.
pub fn apply_win11_chrome_by_title(title: &str) -> bool {
    let wide = to_wide_null(title);
    let hwnd = unsafe { FindWindowW(null(), wide.as_ptr()) };
    if hwnd.is_null() {
        return false;
    }
    enable_dark_titlebar(hwnd as isize);
    true
}

/// Build a lightweight lookup map of Start Menu `.lnk` shortcuts (`normalized_name -> full_path`)
/// once per refresh cycle so programs without `DisplayIcon` or `InstallLocation` still get real icons.
pub fn build_start_menu_shortcut_index() -> HashMap<String, String> {
    let mut index = HashMap::new();
    let mut roots = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(Path::new(&appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        roots.push(Path::new(&progdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }

    for root in roots {
        if !root.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&root).max_depth(3).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let is_lnk = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            if !is_lnk {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = stem.to_ascii_lowercase();
            if lower.contains("uninstall") || lower.contains("readme") || lower.contains("help") {
                continue;
            }
            let norm = normalize_icon_lookup_name(stem);
            if norm.len() >= 2 {
                index
                    .entry(norm)
                    .or_insert_with(|| path.to_string_lossy().to_string());
            }
        }
    }
    index
}

/// Extract a Windows program's real icon as straight RGBA8 bytes (`(width, height, rgba)`).
pub fn extract_program_icon_rgba(
    display_icon: &str,
    install_location: &str,
    uninstall_string: &str,
) -> Option<(u32, u32, Vec<u8>)> {
    extract_program_icon_for_app("", display_icon, install_location, uninstall_string, None)
}

/// Full Revo-grade Windows program icon extractor.
///
/// Resolution priority:
/// 1. Explicit `DisplayIcon` (supporting relative paths resolved against `InstallLocation`
///    and skipping uninstaller executables until primary binaries are checked).
/// 2. Windows Installer (MSI) `ProductIcon` lookup via packed product GUID.
/// 3. Scored binary / `.ico` discovery inside `InstallLocation` (or `DisplayIcon` /
///    `UninstallString` parent directory), checking embedded icons and Squirrel/Unreal/game layouts.
/// 4. Start Menu `.lnk` shortcut index fallback.
/// 5. Last-resort uninstaller binary icon (only when it embeds a real icon).
pub fn extract_program_icon_for_app(
    display_name: &str,
    display_icon: &str,
    install_location: &str,
    uninstall_string: &str,
    shortcut_index: Option<&HashMap<String, String>>,
) -> Option<(u32, u32, Vec<u8>)> {
    let loc = expand_env_vars(install_location.trim().trim_matches('"'));
    let uninst_exe = if !uninstall_string.trim().is_empty() {
        let (exe, _) = crate::programs::split_command_line(uninstall_string);
        expand_env_vars(&exe)
    } else {
        String::new()
    };
    let uninst_parent = safe_parent_scan_dir(&uninst_exe);

    let mut fallback_unins_icon: Option<(String, Option<i32>)> = None;
    let mut extra_scan_dirs: Vec<String> = Vec::new();

    // 1. Explicit DisplayIcon (handles absolute AND relative specs like `logo.ico`)
    if let Some((resolved, idx)) = resolve_display_icon_path(display_icon, &loc, uninst_parent.as_deref()) {
        let lower = resolved.to_ascii_lowercase();
        let fname = file_name_lower(&lower);
        if !is_windows_system_host_binary(&fname) {
            if is_uninstaller_or_updater_exe(&fname) {
                // Defer generic uninstaller DisplayIcon (e.g. Steam\uninstall.exe) until we check
                // its sibling directory for the real main executable (e.g. steam.exe).
                if let Some(dir) = safe_parent_scan_dir(&resolved) {
                    extra_scan_dirs.push(dir);
                }
                fallback_unins_icon = Some((resolved, idx));
            } else if let Some(rgba) = extract_icon_from_file(&resolved, idx) {
                return Some(rgba);
            }
        }
    }

    // 2. MSI ProductIcon lookup (resolves Node.js, Cloudflare WARP, CMake, Epic Games Launcher, etc.)
    if let Some(msi_icon_path) = resolve_msi_product_icon(uninstall_string) {
        if let Some(rgba) = extract_icon_from_file(&msi_icon_path, Some(0)) {
            return Some(rgba);
        }
    }

    // 3. Smart scored scan of InstallLocation and non-system parent directories
    let mut scan_dirs: Vec<String> = Vec::new();
    if !loc.is_empty() && Path::new(&loc).is_dir() {
        scan_dirs.push(loc.clone());
    }
    for d in extra_scan_dirs {
        if !scan_dirs.iter().any(|s| s.eq_ignore_ascii_case(&d)) {
            scan_dirs.push(d);
        }
    }
    if let Some(ref ud) = uninst_parent {
        if !scan_dirs.iter().any(|s| s.eq_ignore_ascii_case(ud)) {
            scan_dirs.push(ud.clone());
        }
    }

    let mut fallback_unins_scan: Option<String> = None;
    for dir_str in &scan_dirs {
        if let Some((best_path, idx)) =
            find_best_icon_in_dir(Path::new(dir_str), display_name, &mut fallback_unins_scan)
        {
            if let Some(rgba) = extract_icon_from_file(&best_path, idx) {
                return Some(rgba);
            }
        }
    }

    // 4. Start Menu .lnk shortcut fallback (for apps with empty/moved InstallLocation)
    if let (Some(idx_map), false) = (shortcut_index, display_name.trim().is_empty()) {
        if let Some(lnk_path) = lookup_shortcut_icon(display_name, idx_map) {
            let wide = to_wide_null(&lnk_path);
            if let Some(rgba) = extract_via_shgetfileinfo(&wide) {
                return Some(rgba);
            }
        }
    }

    // 5. Fallback to deferred DisplayIcon uninstaller, UninstallString binary, or scanned uninstaller
    if let Some((path, idx)) = fallback_unins_icon {
        if let Some(rgba) = extract_icon_from_file(&path, idx) {
            return Some(rgba);
        }
    }

    if !uninst_exe.is_empty() {
        let lower = uninst_exe.to_ascii_lowercase();
        let fname = file_name_lower(&lower);
        let skip_launcher = is_launcher_host_binary(&fname) && !display_name_matches_launcher(display_name, &fname);
        if !is_windows_system_host_binary(&fname)
            && !skip_launcher
            && Path::new(&uninst_exe).is_file()
            && exe_has_embedded_icon(&uninst_exe)
        {
            if let Some(rgba) = extract_icon_from_file(&uninst_exe, Some(0)) {
                return Some(rgba);
            }
        }
    }

    if let Some(u) = fallback_unins_scan {
        if exe_has_embedded_icon(&u) {
            if let Some(rgba) = extract_icon_from_file(&u, Some(0)) {
                return Some(rgba);
            }
        }
    }

    None
}

/// Resolve a `DisplayIcon` registry string (expanding `%VAR%` and joining relative paths like
/// `logo.ico` against `install_location` or `fallback_dir`).
pub fn resolve_display_icon_path(
    display_icon: &str,
    install_location: &str,
    fallback_dir: Option<&str>,
) -> Option<(String, Option<i32>)> {
    let trimmed = display_icon.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (raw_path, idx) = parse_icon_spec(trimmed);
    let expanded = expand_env_vars(&raw_path);
    let p = Path::new(&expanded);
    if p.is_file() {
        let final_idx = if expanded.to_ascii_lowercase().ends_with(".ico") { None } else { idx };
        return Some((expanded, final_idx));
    }
    if p.is_relative() {
        if !install_location.trim().is_empty() {
            let joined = Path::new(install_location.trim().trim_matches('"')).join(&expanded);
            if joined.is_file() {
                let s = joined.to_string_lossy().to_string();
                let final_idx = if s.to_ascii_lowercase().ends_with(".ico") { None } else { idx };
                return Some((s, final_idx));
            }
        }
        if let Some(fb) = fallback_dir {
            let joined = Path::new(fb).join(&expanded);
            if joined.is_file() {
                let s = joined.to_string_lossy().to_string();
                let final_idx = if s.to_ascii_lowercase().ends_with(".ico") { None } else { idx };
                return Some((s, final_idx));
            }
        }
    }
    None
}

/// Convert a standard MSI product GUID (`{16394977-6CA9-462C-99D8-7ABC61F1810B}`) into
/// Windows Installer's compressed 32-hex-character registry key format.
pub fn pack_msi_guid(raw: &str) -> Option<String> {
    let start = raw.find('{')?;
    let end = raw[start..].find('}')? + start;
    let inner = &raw[start + 1..end];
    let parts: Vec<&str> = inner.split('-').collect();
    if parts.len() != 5
        || parts[0].len() != 8
        || parts[1].len() != 4
        || parts[2].len() != 4
        || parts[3].len() != 4
        || parts[4].len() != 12
    {
        return None;
    }
    if !parts.iter().all(|p| p.chars().all(|c| c.is_ascii_hexdigit())) {
        return None;
    }

    let mut out = String::with_capacity(32);
    for g in &parts[0..3] {
        for ch in g.chars().rev() {
            out.push(ch.to_ascii_uppercase());
        }
    }
    for g in &parts[3..5] {
        let bytes = g.as_bytes();
        for pair in bytes.chunks_exact(2) {
            out.push((pair[1] as char).to_ascii_uppercase());
            out.push((pair[0] as char).to_ascii_uppercase());
        }
    }
    Some(out)
}

fn resolve_msi_product_icon(uninstall_string: &str) -> Option<String> {
    let packed = pack_msi_guid(uninstall_string)?;
    let candidates: [(winreg::HKEY, String, &str); 3] = [
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\Classes\Installer\Products\{packed}"),
            "ProductIcon",
        ),
        (
            HKEY_CURRENT_USER,
            format!(r"SOFTWARE\Microsoft\Installer\Products\{packed}"),
            "ProductIcon",
        ),
        (
            HKEY_LOCAL_MACHINE,
            format!(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\UserData\S-1-5-18\Products\{packed}\InstallProperties"
            ),
            "DisplayIcon",
        ),
    ];

    for (hive, sub, val_name) in candidates {
        let root = RegKey::predef(hive);
        if let Ok(key) = root.open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY) {
            if let Ok(raw) = key.get_value::<String, _>(val_name) {
                let (path_str, _) = parse_icon_spec(&raw);
                let expanded = expand_env_vars(&path_str);
                let lower = expanded.to_ascii_lowercase();
                let fname = file_name_lower(&lower);
                if !expanded.is_empty()
                    && !is_windows_system_host_binary(&fname)
                    && Path::new(&expanded).is_file()
                {
                    return Some(expanded);
                }
            }
        }
    }
    None
}

fn extract_icon_from_file(path: &str, icon_index: Option<i32>) -> Option<(u32, u32, Vec<u8>)> {
    let wide_path = to_wide_null(path);
    if is_ico_file(path) {
        if let Some(rgba) = extract_via_loadimage(&wide_path) {
            return Some(rgba);
        }
        if let Some(rgba) = extract_via_extracticon(&wide_path, 0) {
            return Some(rgba);
        }
        return extract_via_shgetfileinfo(&wide_path);
    }

    if let Some(idx) = icon_index {
        if let Some(rgba) = extract_via_extracticon(&wide_path, idx) {
            return Some(rgba);
        }
    }

    // Fallback to index 0 if a non-zero icon index failed
    if icon_index != Some(0) {
        if let Some(rgba) = extract_via_extracticon(&wide_path, 0) {
            return Some(rgba);
        }
    }

    extract_via_shgetfileinfo(&wide_path)
}

fn is_ico_file(path: &str) -> bool {
    if path.to_ascii_lowercase().ends_with(".ico") {
        return true;
    }
    // MSI ProductIcon files (e.g. `C:\Windows\Installer\{GUID}\NodeIcon`) often omit `.ico`.
    if let Ok(mut f) = std::fs::File::open(path) {
        use std::io::Read;
        let mut hdr = [0u8; 4];
        if f.read_exact(&mut hdr).is_ok() {
            return hdr == [0x00, 0x00, 0x01, 0x00];
        }
    }
    false
}

fn exe_has_embedded_icon(path: &str) -> bool {
    let wide = to_wide_null(path);
    let count = unsafe { ExtractIconExW(wide.as_ptr(), -1, null_mut(), null_mut(), 0) };
    count > 0 && count != u32::MAX
}

fn extract_via_loadimage(wide_path: &[u16]) -> Option<(u32, u32, Vec<u8>)> {
    let handle = unsafe {
        LoadImageW(
            null_mut(),
            wide_path.as_ptr(),
            IMAGE_ICON,
            48,
            48,
            LR_LOADFROMFILE,
        )
    };
    if handle.is_null() {
        return None;
    }
    let hicon = handle as HICON;
    let rgba = hicon_to_rgba(hicon);
    unsafe {
        let _ = DestroyIcon(hicon);
    }
    rgba
}

fn extract_via_extracticon(wide_path: &[u16], idx: i32) -> Option<(u32, u32, Vec<u8>)> {
    let mut large: HICON = null_mut();
    let extracted = unsafe { ExtractIconExW(wide_path.as_ptr(), idx, &mut large, null_mut(), 1) };
    if extracted == 0 || large.is_null() {
        return None;
    }
    let rgba = hicon_to_rgba(large);
    unsafe {
        let _ = DestroyIcon(large);
    }
    rgba
}

fn extract_via_shgetfileinfo(wide_path: &[u16]) -> Option<(u32, u32, Vec<u8>)> {
    let mut sfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        SHGetFileInfoW(
            wide_path.as_ptr(),
            0,
            &mut sfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ok == 0 || sfi.hIcon.is_null() {
        return None;
    }
    let rgba = hicon_to_rgba(sfi.hIcon);
    unsafe {
        let _ = DestroyIcon(sfi.hIcon);
    }
    rgba
}

fn file_name_lower(lower_path: &str) -> String {
    Path::new(lower_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(lower_path)
        .to_string()
}

fn is_windows_system_host_binary(lower_fname: &str) -> bool {
    matches!(
        lower_fname,
        "msiexec.exe"
            | "rundll32.exe"
            | "cmd.exe"
            | "powershell.exe"
            | "pwsh.exe"
            | "explorer.exe"
            | "wscript.exe"
            | "cscript.exe"
            | "winget.exe"
    )
}

fn is_launcher_host_binary(lower_fname: &str) -> bool {
    matches!(lower_fname, "steam.exe" | "epicgameslauncher.exe")
}

fn display_name_matches_launcher(display_name: &str, lower_fname: &str) -> bool {
    let dn = display_name.trim().to_ascii_lowercase();
    (lower_fname == "steam.exe" && dn == "steam")
        || (lower_fname == "epicgameslauncher.exe" && dn.contains("epic games launcher"))
}

fn is_uninstaller_or_updater_exe(lower_fname: &str) -> bool {
    lower_fname == "update.exe"
        || lower_fname == "squirrel.exe"
        || lower_fname.contains("unins")
        || lower_fname.contains("uninstal")
        || lower_fname.contains("uninstall")
}

fn is_non_primary_exe(lower_fname: &str) -> bool {
    if lower_fname == "update.exe" || lower_fname == "squirrel.exe" {
        return true;
    }
    const SKIP_FRAGMENTS: &[&str] = &[
        "unins",
        "uninstal",
        "uninstall",
        "crash",
        "reporter",
        "updater",
        "vcredist",
        "vc_redist",
        "dxsetup",
        "dxwebsetup",
        "ueprereq",
        "ue4prereq",
        "prereq",
        "easyanticheat",
        "battleye",
        "crashpad",
        "redist",
        "setup",
        "helper",
        "quicksfv",
        "7za",
        "bootstrap",
        "installer",
        "errorreport",
    ];
    SKIP_FRAGMENTS.iter().any(|frag| lower_fname.contains(frag))
}

fn is_noisy_subdir(lower_name: &str) -> bool {
    matches!(
        lower_name,
        "node_modules"
            | "locales"
            | "resources"
            | "logs"
            | "log"
            | "saves"
            | "screenshots"
            | "cache"
            | "temp"
            | "tmp"
            | "docs"
            | "doc"
            | "help"
            | "_commonredist"
            | "_redist"
            | "redist"
            | "redists"
            | "directx"
            | "vcredist"
            | "soundtracks"
            | "artbook"
            | "packages"
            | "crashreporter"
    )
}

fn safe_parent_scan_dir(exe_path: &str) -> Option<String> {
    let p = Path::new(exe_path);
    let parent = p.parent()?;
    if !parent.is_dir() {
        return None;
    }
    let s = parent.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
    let lower = s.to_ascii_lowercase();
    // Never scan top-level system or generic program roots
    if lower.len() <= 3
        || lower.ends_with(r"\windows")
        || lower.ends_with(r"\windows\system32")
        || lower.ends_with(r"\windows\syswow64")
        || lower.ends_with(r"\program files")
        || lower.ends_with(r"\program files (x86)")
        || lower.ends_with(r"\programdata")
        || lower.ends_with(r"\appdata\local")
        || lower.ends_with(r"\appdata\roaming")
        || lower.ends_with(r"\appdata\local\programs")
        || lower.ends_with(r"\desktop")
    {
        return None;
    }
    Some(s)
}

struct IconCandidate {
    path: String,
    icon_index: Option<i32>,
    score: i32,
}

fn normalize_icon_lookup_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn app_acronym(display_name: &str) -> String {
    display_name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .filter_map(|w| w.chars().next())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn score_icon_candidate(
    file_path: &Path,
    lower_fname: &str,
    is_ico: bool,
    base_tier_score: i32,
    display_name: &str,
    norm_name: &str,
    name_words: &[String],
    acronym: &str,
) -> i32 {
    let mut score = base_tier_score;
    let stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let norm_stem = normalize_icon_lookup_name(&stem);

    if is_ico {
        if matches!(lower_fname, "app.ico" | "icon.ico" | "logo.ico" | "producticon.ico") {
            score += 55;
        } else {
            score += 30;
        }
    }

    if !norm_name.is_empty() && !norm_stem.is_empty() {
        if norm_stem == norm_name {
            score += 100;
        } else if !acronym.is_empty() && acronym.len() >= 2 && norm_stem == acronym {
            // e.g. `GoW.exe` for `God of War`
            score += 85;
        } else if norm_stem.len() >= 4 && (norm_stem.contains(norm_name) || norm_name.contains(&norm_stem)) {
            score += 70;
        } else if name_words
            .iter()
            .any(|w| w.len() >= 3 && (stem.contains(w.as_str()) || w.contains(stem.as_str())))
        {
            score += 55;
        }
    }

    // Slightly prefer the main game/app exe over prelaunchers when both exist (e.g. Cyberpunk2077 vs REDprelauncher)
    if !is_ico && (stem.contains("prelauncher") || (stem.contains("launcher") && !display_name.to_ascii_lowercase().contains("launcher"))) {
        score -= 18;
    }

    if !is_ico {
        if let Ok(meta) = std::fs::metadata(file_path) {
            let mb_bonus = ((meta.len() / (512 * 1024)).min(16)) as i32;
            score += mb_bonus;
        }
    }

    score
}

#[allow(clippy::too_many_arguments)]
fn collect_dir_icon_candidates(
    dir: &Path,
    tier_score: i32,
    budget: &mut usize,
    max_budget: usize,
    display_name: &str,
    norm_name: &str,
    name_words: &[String],
    acronym: &str,
    candidates: &mut Vec<IconCandidate>,
    fallback_unins: &mut Option<String>,
) {
    if *budget >= max_budget || !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if *budget >= max_budget {
            break;
        }
        *budget += 1;
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let fname = e.file_name().to_string_lossy().to_ascii_lowercase();
        if fname.ends_with(".exe") {
            let full = p.to_string_lossy().to_string();
            if is_non_primary_exe(&fname) {
                if fallback_unins.is_none() {
                    *fallback_unins = Some(full);
                }
                continue;
            }
            if !exe_has_embedded_icon(&full) {
                continue;
            }
            let score = score_icon_candidate(
                &p,
                &fname,
                false,
                tier_score,
                display_name,
                norm_name,
                name_words,
                acronym,
            );
            candidates.push(IconCandidate {
                path: full,
                icon_index: Some(0),
                score,
            });
        } else if fname.ends_with(".ico") {
            let full = p.to_string_lossy().to_string();
            let score = score_icon_candidate(
                &p,
                &fname,
                true,
                tier_score,
                display_name,
                norm_name,
                name_words,
                acronym,
            );
            candidates.push(IconCandidate {
                path: full,
                icon_index: None,
                score,
            });
        }
    }
}

fn find_best_icon_in_dir(
    root: &Path,
    display_name: &str,
    fallback_unins: &mut Option<String>,
) -> Option<(String, Option<i32>)> {
    if !root.is_dir() {
        return None;
    }

    const ROOT_MAX_ENTRIES: usize = 160;
    const TOTAL_MAX_ENTRIES: usize = 280;

    let norm_name = normalize_icon_lookup_name(display_name);
    let acronym = app_acronym(display_name);
    let name_words: Vec<String> = display_name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 3)
        .map(|w| w.to_ascii_lowercase())
        .collect();

    let mut budget = 0usize;
    let mut candidates: Vec<IconCandidate> = Vec::new();
    let mut scanned_dirs: HashSet<String> = HashSet::new();

    // 1. Root folder
    scanned_dirs.insert(root.to_string_lossy().to_ascii_lowercase());
    collect_dir_icon_candidates(
        root,
        30,
        &mut budget,
        ROOT_MAX_ENTRIES,
        display_name,
        &norm_name,
        &name_words,
        &acronym,
        &mut candidates,
        fallback_unins,
    );

    // 2. High-value nested binary folders (Cyberpunk 2077 `bin\x64`, Unreal `Binaries\Win64`, Epic, CMake `bin`)
    const PRIORITY_SUBDIRS: &[&str] = &[
        r"bin\x64",
        r"Binaries\Win64",
        r"Launcher\Portal\Binaries\Win64",
        "bin",
        "x64",
        "Win64",
        "Game",
        "app",
    ];
    for rel in PRIORITY_SUBDIRS {
        if budget >= TOTAL_MAX_ENTRIES {
            break;
        }
        let sub = root.join(rel);
        if sub.is_dir() && scanned_dirs.insert(sub.to_string_lossy().to_ascii_lowercase()) {
            collect_dir_icon_candidates(
                &sub,
                28,
                &mut budget,
                TOTAL_MAX_ENTRIES,
                display_name,
                &norm_name,
                &name_words,
                &acronym,
                &mut candidates,
                fallback_unins,
            );
        }
    }

    // 3. 1-level-deep subdirs (including Squirrel `app-*` latest version folder & Unreal `<Proj>\Binaries\Win64`)
    if budget < TOTAL_MAX_ENTRIES {
        if let Ok(entries) = std::fs::read_dir(root) {
            let mut subdirs: Vec<(String, std::path::PathBuf)> = entries
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    if p.is_dir() {
                        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                        Some((name, p))
                    } else {
                        None
                    }
                })
                .collect();

            // Prioritize Squirrel `app-*` folders (reverse-sorted so newest version comes first!)
            subdirs.sort_by(|(a, _), (b, _)| {
                let a_sq = a.starts_with("app-");
                let b_sq = b.starts_with("app-");
                b_sq.cmp(&a_sq).then_with(|| b.cmp(a))
            });

            for (sub_name, sub) in subdirs {
                if budget >= TOTAL_MAX_ENTRIES {
                    break;
                }
                if is_noisy_subdir(&sub_name) {
                    continue;
                }
                let ue_bin = sub.join(r"Binaries\Win64");
                if ue_bin.is_dir() && scanned_dirs.insert(ue_bin.to_string_lossy().to_ascii_lowercase()) {
                    collect_dir_icon_candidates(
                        &ue_bin,
                        26,
                        &mut budget,
                        TOTAL_MAX_ENTRIES,
                        display_name,
                        &norm_name,
                        &name_words,
                        &acronym,
                        &mut candidates,
                        fallback_unins,
                    );
                }
                if scanned_dirs.insert(sub.to_string_lossy().to_ascii_lowercase()) {
                    let tier = if sub_name.starts_with("app-") { 32 } else { 18 };
                    collect_dir_icon_candidates(
                        &sub,
                        tier,
                        &mut budget,
                        TOTAL_MAX_ENTRIES,
                        display_name,
                        &norm_name,
                        &name_words,
                        &acronym,
                        &mut candidates,
                        fallback_unins,
                    );
                }
            }
        }
    }

    candidates
        .into_iter()
        .max_by_key(|c| c.score)
        .map(|c| (c.path, c.icon_index))
}

fn lookup_shortcut_icon(display_name: &str, index: &HashMap<String, String>) -> Option<String> {
    let norm = normalize_icon_lookup_name(display_name);
    if norm.len() < 3 {
        return None;
    }
    if let Some(p) = index.get(&norm) {
        return Some(p.clone());
    }
    // Strip trailing version numbers (e.g. "Java 8 Update 461 (64-bit)" / "App 2.1.0")
    let trimmed: String = display_name
        .split('(')
        .next()
        .unwrap_or(display_name)
        .split_whitespace()
        .take_while(|w| !w.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join(" ");
    let norm_trimmed = normalize_icon_lookup_name(&trimmed);
    if norm_trimmed.len() >= 3 {
        if let Some(p) = index.get(&norm_trimmed) {
            return Some(p.clone());
        }
    }
    None
}

fn parse_icon_spec(raw: &str) -> (String, Option<i32>) {
    let s = raw.trim();
    if let Some(comma) = s.rfind(',') {
        let maybe_idx = s[comma + 1..].trim();
        if let Ok(idx) = maybe_idx.parse::<i32>() {
            let path = s[..comma].trim().trim_matches('"').to_string();
            return (path, Some(idx));
        }
    }
    (s.trim_matches('"').to_string(), Some(0))
}

/// Safely expand one or more Windows `%VAR%` environment variables in a single pass.
pub fn expand_env_vars(input: &str) -> String {
    if !input.contains('%') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty() {
                if let Ok(val) = std::env::var(var_name) {
                    out.push_str(&val);
                    rest = &after_start[end + 1..];
                    continue;
                }
            }
            out.push('%');
            rest = after_start;
        } else {
            out.push('%');
            rest = after_start;
            break;
        }
    }
    out.push_str(rest);
    out
}

fn hicon_to_rgba(hicon: HICON) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut info) == 0 {
            return None;
        }

        let color_bmp = info.hbmColor;
        let mask_bmp = info.hbmMask;
        let target_bmp = if !color_bmp.is_null() { color_bmp } else { mask_bmp };
        if target_bmp.is_null() {
            return None;
        }

        let mut bm: BITMAP = std::mem::zeroed();
        if GetObjectW(
            target_bmp as _,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bm as *mut _ as *mut _,
        ) == 0
        {
            if !color_bmp.is_null() { DeleteObject(color_bmp as _); }
            if !mask_bmp.is_null() { DeleteObject(mask_bmp as _); }
            return None;
        }

        let width = bm.bmWidth.max(1) as u32;
        let height = if color_bmp.is_null() {
            (bm.bmHeight / 2).max(1) as u32
        } else {
            bm.bmHeight.max(1) as u32
        };

        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32), // Top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };

        let screen_dc = GetDC(null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);
        let mut pixels = vec![0u8; (width * height * 4) as usize];

        let ok = if !mem_dc.is_null() && !color_bmp.is_null() {
            GetDIBits(
                mem_dc,
                color_bmp,
                0,
                height,
                pixels.as_mut_ptr() as *mut _,
                &mut bi,
                DIB_RGB_COLORS,
            ) > 0
        } else {
            false
        };

        // Check if color bitmap had zero alpha everywhere (legacy icons use hbmMask for alpha)
        if ok {
            let has_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
            if !has_alpha {
                if !mask_bmp.is_null() {
                    let mut mask_pixels = vec![0u8; (width * height * 4) as usize];
                    if GetDIBits(
                        mem_dc,
                        mask_bmp,
                        0,
                        height,
                        mask_pixels.as_mut_ptr() as *mut _,
                        &mut bi,
                        DIB_RGB_COLORS,
                    ) > 0
                    {
                        for (px, m) in pixels.chunks_exact_mut(4).zip(mask_pixels.chunks_exact(4)) {
                            px[3] = if m[0] == 0 { 255 } else { 0 };
                        }
                    } else {
                        for px in pixels.chunks_exact_mut(4) {
                            px[3] = 255;
                        }
                    }
                } else {
                    for px in pixels.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                }
            }

            // Convert BGRA -> RGBA
            for px in pixels.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
        }

        if !mem_dc.is_null() { let _ = DeleteDC(mem_dc); }
        if !screen_dc.is_null() { let _ = ReleaseDC(null_mut(), screen_dc); }
        if !color_bmp.is_null() { let _ = DeleteObject(color_bmp as _); }
        if !mask_bmp.is_null() { let _ = DeleteObject(mask_bmp as _); }

        if ok {
            Some((width, height, pixels))
        } else {
            None
        }
    }
}

/// Returns true if the current process runs with Administrator elevation.
pub fn is_administrator() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut out_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut out_len,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

/// Relaunch current executable with UAC elevation prompt (`runas`).
pub fn restart_elevated(args: &str) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = to_wide_null("runas");
    let file = to_wide_null(&exe.to_string_lossy());
    let params = to_wide_null(args);
    unsafe {
        let hinst = ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        );
        (hinst as isize) > 32
    }
}

/// Run the current executable elevated via UAC (`runas`, hidden window) and wait up to 60s for its exit code.
pub fn run_self_elevated_and_wait(args: &str) -> Result<u32, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Could not resolve current executable path: {e}"))?;
    let verb = to_wide_null("runas");
    let file = to_wide_null(&exe.to_string_lossy());
    let params = to_wide_null(args);

    unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_HIDE;

        if ShellExecuteExW(&mut sei) == 0 {
            return Err("UAC elevation was canceled or denied by Windows.".into());
        }

        if sei.hProcess.is_null() {
            return Ok(0);
        }

        let wait_status = WaitForSingleObject(sei.hProcess, 60_000);
        let mut exit_code: u32 = 1;
        let got_code = GetExitCodeProcess(sei.hProcess, &mut exit_code) != 0;
        CloseHandle(sei.hProcess);

        if wait_status == WAIT_TIMEOUT {
            return Err("Elevated helper timed out after 60 seconds.".into());
        }
        if !got_code {
            return Err("Could not query exit code of elevated helper.".into());
        }
        Ok(exit_code)
    }
}

/// Launch a Windows executable or shell target via `ShellExecuteW` (`open` verb, UAC-aware).
pub fn shell_open(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return false;
    }
    let verb = to_wide_null("open");
    let file = to_wide_null(trimmed);
    unsafe {
        let hinst = ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
        (hinst as isize) > 32
    }
}

/// Inspect the window directly beneath the mouse cursor (Hunter Mode).
pub fn inspect_window_at_cursor() -> (isize, u32, String, String) {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return (0, 0, String::new(), String::new());
        }
        let mut hwnd = WindowFromPoint(pt);
        if hwnd.is_null() {
            return (0, 0, String::new(), String::new());
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        if !root.is_null() {
            hwnd = root;
        }

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);

        let mut title_buf = vec![0u16; 512];
        let len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        let title = if len > 0 {
            String::from_utf16_lossy(&title_buf[..len as usize])
        } else {
            String::new()
        };

        let exe = get_process_exe_path(pid);
        (hwnd as isize, pid, title, exe)
    }
}

pub fn get_process_exe_path(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(h);
        if ok != 0 && size > 0 {
            String::from_utf16_lossy(&buf[..size as usize])
        } else {
            String::new()
        }
    }
}

pub fn terminate_process(pid: u32) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return Err(format!("Cannot open PID {pid} for termination (access denied)."));
        }
        let ok = TerminateProcess(h, 1);
        CloseHandle(h);
        if ok != 0 {
            Ok(())
        } else {
            Err(format!("Failed to terminate PID {pid}."))
        }
    }
}

/// Detect running processes locking a file via Windows Restart Manager (`rstrtmgr.dll`).
pub fn get_locking_processes(file_path: &str) -> Vec<String> {
    if file_path.is_empty() || !Path::new(file_path).is_file() {
        return Vec::new();
    }

    let mut result = Vec::new();
    unsafe {
        let mut handle: u32 = 0;
        let mut session_key = [0u16; 33];
        if RmStartSession(&mut handle, 0, session_key.as_mut_ptr()) != 0 {
            return result;
        }

        let wide_path = to_wide_null(file_path);
        let files = [wide_path.as_ptr()];
        if RmRegisterResources(handle, 1, files.as_ptr(), 0, null(), 0, null()) == 0 {
            let mut needed: u32 = 0;
            let mut count: u32 = 0;
            let mut reasons: u32 = 0;
            let status = RmGetList(handle, &mut needed, &mut count, null_mut(), &mut reasons);
            if status == 234 && needed > 0 {
                let mut infos: Vec<RM_PROCESS_INFO> = vec![std::mem::zeroed(); needed as usize];
                count = needed;
                if RmGetList(handle, &mut needed, &mut count, infos.as_mut_ptr(), &mut reasons) == 0 {
                    for info in infos.iter().take(count as usize) {
                        let end = info
                            .strAppName
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(info.strAppName.len());
                        let name = String::from_utf16_lossy(&info.strAppName[..end]);
                        let pid = info.Process.dwProcessId;
                        if name.trim().is_empty() {
                            result.push(format!("PID {pid}"));
                        } else {
                            result.push(format!("{name} ({pid})"));
                        }
                    }
                }
            }
        }

        let _ = RmEndSession(handle);
    }

    result
}

/// Move a file or folder to the Windows Recycle Bin safely via `SHFileOperationW`.
pub fn send_to_recycle_bin(path: &str) -> bool {
    let normalized = path.replace('/', "\\");
    let wide = to_wide_double_null(&normalized);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: null_mut(),
        wFunc: FO_DELETE,
        pFrom: wide.as_ptr(),
        pTo: null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: null_mut(),
        lpszProgressTitle: null(),
    };
    unsafe { SHFileOperationW(&mut op) == 0 && op.fAnyOperationsAborted == 0 }
}

pub fn empty_recycle_bin() -> bool {
    unsafe {
        let hr = SHEmptyRecycleBinW(
            null_mut(),
            null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        );
        hr == 0 || hr == -2147418113 // E_UNEXPECTED when already empty
    }
}

pub fn schedule_delete_on_reboot(path: &str) -> bool {
    let wide = to_wide_null(path);
    unsafe { MoveFileExW(wide.as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT) != 0 }
}

pub fn clear_clipboard() -> bool {
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return false;
        }
        let ok = EmptyClipboard() != 0;
        let _ = CloseClipboard();
        ok
    }
}

/// Create a Windows System Restore Point via PowerShell `Checkpoint-Computer` (requires Admin).
pub fn create_system_restore_point(description: &str) -> (bool, String) {
    if !is_administrator() {
        return (
            false,
            "Administrator privileges are required to create a System Restore Point.".into(),
        );
    }
    let escaped = description.replace('\'', "''");
    let script = format!(
        "Checkpoint-Computer -Description '{escaped}' -RestorePointType 'APPLICATION_UNINSTALL' -ErrorAction Stop"
    );
    match std::process::Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .output()
    {
        Ok(out) if out.status.success() => (true, format!("System Restore Point created: {description}")),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            (
                false,
                if err.is_empty() {
                    "System Restore Point creation failed (check System Protection on C:).".into()
                } else {
                    err
                },
            )
        }
        Err(e) => (false, format!("PowerShell unavailable: {e}")),
    }
}

/// Query free disk space on a drive root (e.g., `C:\`) via `GetDiskFreeSpaceExW`.
pub fn drive_free_space(drive_root: &str) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide = to_wide_null(drive_root);
    let mut free_avail: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;
    unsafe {
        if GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_avail,
            &mut total_bytes,
            &mut total_free,
        ) != 0
        {
            Some((free_avail, total_bytes))
        } else {
            None
        }
    }
}

/// List ready fixed/removable Windows logical drive roots (e.g., `C:\`, `D:\`).
pub fn list_available_drives() -> Vec<(String, u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    for i in 0..26u8 {
        if (mask & (1 << i)) != 0 {
            let letter = (b'A' + i) as char;
            let root = format!("{letter}:\\");
            let wide = to_wide_null(&root);
            let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
            // 2 = DRIVE_REMOVABLE, 3 = DRIVE_FIXED
            if dtype == 2 || dtype == 3 {
                if let Some((free, total)) = drive_free_space(&root) {
                    drives.push((root, free, total));
                }
            }
        }
    }
    drives
}
