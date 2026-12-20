use crate::models::{
    format_bytes, ConfidenceLevel, InstalledProgram, LeftoverItem, LeftoverKind, OperationResult,
    ScanMode,
};
use crate::win32;
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;
use winreg::enums::{
    HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, KEY_WRITE,
};
use winreg::RegKey;

const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "app", "application", "software", "program", "programs", "files",
    "inc", "llc", "ltd", "corp", "corporation", "company", "technologies", "technology",
    "systems", "system", "windows", "microsoft", "common", "shared", "runtime", "redistributable",
    "pro", "plus", "free", "lite", "portable", "edition", "version", "update", "setup", "installer",
    "x64", "x86", "win64", "win32", "64-bit", "32-bit", "desktop", "client", "service", "helper",
    "tool", "tools", "manager", "studio", "suite", "package", "driver", "drivers", "official",
    "light", "dark", "server", "online", "game", "games", "world", "auto", "fast", "easy",
    "smart", "super", "ultra", "mega", "mini", "micro", "open", "blue", "red", "black", "white",
    "gold", "silver", "core", "base", "data", "code", "play", "player", "live", "real", "true",
    "main", "home", "pack", "mod", "mods", "test", "beta", "demo", "alpha", "copy", "copia",
    "old", "new", "backup", "custom", "extra", "basic", "standard", "classic", "modern",
    "special", "ultimate", "premium", "enterprise", "community", "personal", "express", "otc",
    "bin", "binaries", "win64", "release", "build", "launcher", "proxy", "web", "browser",
];

/// Multi-product vendor root names that host many unrelated applications.
/// Ghost Uninstaller NEVER proposes deleting a folder or registry key whose leaf is one of these
/// vendor roots — it only searches *inside* them for the exact target product name (just like Revo).
const MULTI_PRODUCT_VENDORS: &[&str] = &[
    "google", "microsoft", "adobe", "valve", "steam", "riot games", "autodesk", "jetbrains",
    "nvidia", "nvidia corporation", "amd", "advanced micro devices", "intel", "mozilla", "apple",
    "oracle", "meta", "electronic arts", "ea", "ubisoft", "epic games", "blizzard",
    "blizzard entertainment", "corsair", "logitech", "razer", "asus", "dell", "hp", "lenovo",
    "samsung", "realtek", "brave", "bravesoftware", "opera", "opera software", "vivaldi",
    "github", "vmware", "docker", "python", "nodejs", "rustup", "cargo", "dotnet", "java",
    "chrome", "edge", "firefox", "chromium",
];

const PROTECTED_FOLDER_NAMES: &[&str] = &[
    "windows", "system32", "syswow64", "winsxs", "program files", "program files (x86)",
    "programdata", "users", "microsoft", "appdata", "local", "roaming", "locallow",
    "temp", "packages", "common files", "windowsapps", "desktop", "documents", "downloads",
    "start menu", "ghost-uninstaller", "ghostdata", "application", "user data", "default",
];

const PROTECTED_REG_PREFIXES: &[&str] = &[
    r"HKLM\SOFTWARE\Microsoft",
    r"HKCU\SOFTWARE\Microsoft",
    r"HKLM\SOFTWARE\WOW6432Node\Microsoft",
    r"HKLM\SYSTEM\CurrentControlSet\Control",
    r"HKLM\SOFTWARE\Classes\CLSID",
    r"HKLM\SOFTWARE\Classes\DXImageTransform",
    r"HKLM\SOFTWARE\Policies",
    r"HKCU\SOFTWARE\Policies",
    r"HKLM\SOFTWARE\WOW6432Node\Policies",
    r"HKCR\CLSID",
    r"HKCR\Interface",
    r"HKCR\TypeLib",
];

/// Full Revo-grade scan context including peer installed apps and uninstall string metadata.
#[derive(Debug, Clone)]
pub struct ScanContext {
    pub program_name: String,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub registry_key_path: Option<String>,
    pub uninstall_string: Option<String>,
    pub other_installed_programs: Vec<InstalledProgram>,
    pub mode: ScanMode,
    pub custom_excluded_folders: Vec<String>,
    pub custom_excluded_registry: Vec<String>,
}

/// Detect whether an app entry is a Chromium/Edge PWA shortcut (e.g., Chrome "Gemini" web app)
/// whose `InstallLocation` belongs to the host browser rather than a standalone installation.
pub fn is_browser_web_app(uninstall_string: Option<&str>, install_location: Option<&str>) -> bool {
    if let Some(u) = uninstall_string {
        let ul = u.to_lowercase();
        if ul.contains("--uninstall-app-id=")
            || ul.contains("chrome_proxy.exe")
            || ul.contains("msedge_proxy.exe")
            || ul.contains("brave_proxy.exe")
        {
            return true;
        }
    }
    if let Some(loc) = install_location {
        let ll = loc.to_lowercase();
        if ll.contains(r"\google\chrome\application")
            || ll.contains(r"\microsoft\edge\application")
            || ll.contains(r"\brave-browser\application")
            || ll.contains(r"\vivaldi\application")
        {
            return true;
        }
    }
    false
}

/// Extract Chromium PWA `--uninstall-app-id=<id>` if present so we can target ONLY that web app.
pub fn extract_pwa_app_id(uninstall_string: Option<&str>) -> Option<String> {
    let u = uninstall_string?;
    let lower = u.to_lowercase();
    let needle = "--uninstall-app-id=";
    let pos = lower.find(needle)?;
    let rest = &u[pos + needle.len()..];
    let id: String = rest
        .trim_start_matches('"')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if id.len() >= 8 { Some(id) } else { None }
}

/// Extract high-precision product tokens for leftover matching.
///
/// Crucially (matching Revo Uninstaller Pro's design):
/// - NEVER emits the bare `publisher` as a standalone search token (prevents uninstalling
///   "Gemini" by publisher "Google" from targeting Chrome or `C:\Program Files\Google`!).
/// - NEVER emits multi-product vendor names (`google`, `microsoft`, `adobe`, `chrome`, etc.).
/// - Uses `install_location` leaf ONLY when it is NOT a shared browser/vendor directory.
pub fn extract_search_tokens(
    program_name: &str,
    _publisher: Option<&str>,
    install_location: Option<&str>,
) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut seen = HashSet::new();

    let mut add = |raw: &str| {
        let cleaned = raw.trim();
        if cleaned.len() < 3 {
            return;
        }
        let lower = cleaned.to_lowercase();
        if STOP_WORDS.contains(&lower.as_str())
            || MULTI_PRODUCT_VENDORS.contains(&lower.as_str())
            || PROTECTED_FOLDER_NAMES.contains(&lower.as_str())
        {
            return;
        }
        if cleaned.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '_')) {
            return;
        }
        if seen.insert(lower) {
            tokens.push(cleaned.to_string());
        }
    };

    // 1. Cleaned full product name (e.g. "PhantomApp Pro 4.2.1 (64-bit)" -> "PhantomApp")
    let base_name = strip_noise_and_versions(program_name);
    if base_name.len() >= 3 {
        add(&base_name);
    }

    // 2. Distinctive folder name from install_location (only if NOT a shared browser/vendor dir)
    if let Some(loc) = install_location {
        if !is_browser_web_app(None, Some(loc)) {
            if let Some(folder) = Path::new(loc.trim_end_matches(['\\', '/'])).file_name() {
                let f = folder.to_string_lossy();
                add(&f);
            }
        }
    }

    // 3. Distinctive individual words (>= 5 chars) when multi-word product name has specific terms
    for part in base_name.split([' ', '(', ')', '[', ']', '/', '\\', ',', ';', ':']) {
        if part.len() >= 5 {
            add(part);
        }
    }

    tokens
}

/// Legacy signature kept for backward compatibility (delegates to `scan_leftovers_with_context`).
pub fn scan_leftovers(
    program_name: &str,
    publisher: Option<&str>,
    install_location: Option<&str>,
    registry_key_path: Option<&str>,
    mode: ScanMode,
    custom_excluded_folders: &[String],
    custom_excluded_registry: &[String],
) -> Vec<LeftoverItem> {
    scan_leftovers_with_context(&ScanContext {
        program_name: program_name.to_string(),
        publisher: publisher.map(str::to_string),
        install_location: install_location.map(str::to_string),
        registry_key_path: registry_key_path.map(str::to_string),
        uninstall_string: None,
        other_installed_programs: Vec::new(),
        mode,
        custom_excluded_folders: custom_excluded_folders.to_vec(),
        custom_excluded_registry: custom_excluded_registry.to_vec(),
    })
}

/// Revo-grade precision leftover scanner with sibling-app collision protection, vendor-root shields,
/// and browser PWA awareness.
pub fn scan_leftovers_with_context(ctx: &ScanContext) -> Vec<LeftoverItem> {
    let mut results = Vec::new();
    let mut seen = HashSet::new();

    let is_pwa = is_browser_web_app(ctx.uninstall_string.as_deref(), ctx.install_location.as_deref());
    let pwa_id = extract_pwa_app_id(ctx.uninstall_string.as_deref());

    // Build peer-app exclusion index: NEVER delete any folder or registry key owned by or parent of
    // another still-installed program!
    let target_name_l = ctx.program_name.trim().to_lowercase();
    let target_reg_l = ctx
        .registry_key_path
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_lowercase();

    let peer_folders: Vec<String> = ctx
        .other_installed_programs
        .iter()
        .filter(|p| {
            p.display_name.trim().to_lowercase() != target_name_l
                && (target_reg_l.is_empty() || p.registry_key_path.to_lowercase() != target_reg_l)
        })
        .filter_map(|p| {
            let loc = p.install_location.trim().trim_end_matches(['\\', '/']);
            if loc.len() > 3 { Some(loc.to_lowercase()) } else { None }
        })
        .collect();

    let peer_reg_keys: Vec<String> = ctx
        .other_installed_programs
        .iter()
        .filter(|p| {
            p.display_name.trim().to_lowercase() != target_name_l
                && (target_reg_l.is_empty() || p.registry_key_path.to_lowercase() != target_reg_l)
        })
        .map(|p| p.registry_key_path.to_lowercase())
        .collect();

    let tokens = extract_search_tokens(
        &ctx.program_name,
        ctx.publisher.as_deref(),
        if is_pwa { None } else { ctx.install_location.as_deref() },
    );

    // Safe: primary product name only (1 token); Moderate: up to 2 primary tokens; Advanced: all
    let primary_tokens: Vec<String> = match ctx.mode {
        ScanMode::Safe => tokens.iter().take(1).cloned().collect(),
        ScanMode::Moderate => tokens.iter().take(2).cloned().collect(),
        ScanMode::Advanced => tokens.clone(),
    };

    // 1. Original uninstall registry key (if still present after built-in uninstaller)
    if let Some(ref reg_path) = ctx.registry_key_path {
        if !reg_path.is_empty() && registry_key_exists(reg_path) && seen.insert(reg_path.to_lowercase()) {
            results.push(LeftoverItem {
                kind: LeftoverKind::RegistryKey,
                path: reg_path.clone(),
                detail: "Residual Uninstall registry entry".into(),
                size_bytes: 0,
                confidence: ConfidenceLevel::High,
                discovered_in_mode: ScanMode::Safe,
                is_locked: false,
                locking_processes: Vec::new(),
                selected: true,
            });
        }
    }

    // 2. Original install location (ONLY if NOT a browser PWA and NOT shared with another installed app!)
    if !is_pwa {
        if let Some(ref loc) = ctx.install_location {
            let p = Path::new(loc);
            if !loc.is_empty()
                && p.is_dir()
                && !is_protected_folder_path(p, &ctx.custom_excluded_folders)
                && !is_vendor_root_folder(p)
                && !collides_with_peer_folder(loc, &peer_folders)
                && seen.insert(loc.to_lowercase())
            {
                results.push(LeftoverItem {
                    kind: LeftoverKind::Folder,
                    path: loc.clone(),
                    detail: "Residual installation directory".into(),
                    size_bytes: compute_dir_size_bounded(p),
                    confidence: ConfidenceLevel::High,
                    discovered_in_mode: ScanMode::Safe,
                    is_locked: false,
                    locking_processes: Vec::new(),
                    selected: true,
                });
            }
        }
    }

    // 3. If Browser PWA: scan ONLY its dedicated Chromium `Web Applications\_crx_<id>` folder & shortcuts!
    if is_pwa {
        if let Some(ref id) = pwa_id {
            scan_pwa_web_application_dirs(id, &mut seen, &mut results);
        }
        // Also scan Start Menu & Desktop shortcuts matching exact PWA name
        for shortcut_root in build_shortcut_roots() {
            if shortcut_root.is_dir() {
                scan_dir_root(
                    &shortcut_root,
                    3,
                    &primary_tokens,
                    ConfidenceLevel::High,
                    ctx.mode,
                    &ctx.custom_excluded_folders,
                    &peer_folders,
                    &mut seen,
                    &mut results,
                );
            }
        }
    } else {
        // 4. Standard Win32/MSI Filesystem scan
        for (root, max_depth, conf) in build_fs_roots(ctx.mode, ctx.publisher.as_deref()) {
            if !root.is_dir() {
                continue;
            }
            scan_dir_root(
                &root,
                max_depth,
                &primary_tokens,
                conf,
                ctx.mode,
                &ctx.custom_excluded_folders,
                &peer_folders,
                &mut seen,
                &mut results,
            );
        }

        // 5. Standard Win32/MSI Registry scan (uses Publisher ONLY as a parent container to look INSIDE!)
        for (hive, flags, label, sub, max_depth, conf) in build_reg_roots(ctx.mode, ctx.publisher.as_deref()) {
            scan_reg_root(
                hive,
                flags,
                label,
                &sub,
                max_depth,
                &primary_tokens,
                conf,
                ctx.mode,
                &ctx.custom_excluded_registry,
                &peer_reg_keys,
                &mut seen,
                &mut results,
            );
        }
    }

    // 6. Restart Manager lock check on discovered files (bounded to 100 files)
    let mut checked = 0;
    for item in &mut results {
        if item.kind == LeftoverKind::File && checked < 100 {
            let lockers = win32::get_locking_processes(&item.path);
            if !lockers.is_empty() {
                item.is_locked = true;
                item.locking_processes = lockers;
            }
            checked += 1;
        }
    }

    results.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then(a.confidence.cmp(&b.confidence))
            .then(a.path.to_lowercase().cmp(&b.path.to_lowercase()))
    });

    results
}

fn scan_pwa_web_application_dirs(
    app_id: &str,
    seen: &mut HashSet<String>,
    results: &mut Vec<LeftoverItem>,
) {
    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return;
    };
    let browser_ud = [
        PathBuf::from(&local).join(r"Google\Chrome\User Data"),
        PathBuf::from(&local).join(r"Microsoft\Edge\User Data"),
        PathBuf::from(&local).join(r"BraveSoftware\Brave-Browser\User Data"),
    ];
    let target_folder_name = format!("_crx_{app_id}");

    for ud in browser_ud {
        let Ok(profiles) = fs::read_dir(&ud) else { continue };
        for prof in profiles.flatten() {
            let p = prof.path();
            if !p.is_dir() {
                continue;
            }
            let web_app_dir = p.join("Web Applications").join(&target_folder_name);
            if web_app_dir.is_dir() {
                let pstr = web_app_dir.to_string_lossy().to_string();
                if seen.insert(pstr.to_lowercase()) {
                    results.push(LeftoverItem {
                        kind: LeftoverKind::Folder,
                        path: pstr,
                        detail: "Browser Web App (PWA) profile assets".into(),
                        size_bytes: compute_dir_size_bounded(&web_app_dir),
                        confidence: ConfidenceLevel::High,
                        discovered_in_mode: ScanMode::Safe,
                        is_locked: false,
                        locking_processes: Vec::new(),
                        selected: true,
                    });
                }
            }
        }
    }
}

pub fn delete_leftovers(
    items: &[LeftoverItem],
    send_to_recycle_bin: bool,
    schedule_reboot_for_locked: bool,
) -> OperationResult {
    let mut result = OperationResult {
        success: true,
        ..Default::default()
    };

    let mut selected: Vec<&LeftoverItem> = items.iter().filter(|i| i.selected).collect();
    selected.sort_by(|a, b| {
        let rank = |k: LeftoverKind| match k {
            LeftoverKind::RegistryValue => 0,
            LeftoverKind::RegistryKey => 1,
            LeftoverKind::File => 2,
            LeftoverKind::Folder => 3,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then(b.path.len().cmp(&a.path.len()))
    });

    for item in selected {
        match item.kind {
            LeftoverKind::RegistryKey => {
                if !is_direct_uninstall_entry(&item.path)
                    && (is_protected_registry_path(&item.path, &[]) || is_vendor_root_reg_path(&item.path))
                {
                    result.items_failed += 1;
                    result.errors.push(format!("Refused protected registry key: {}", item.path));
                    continue;
                }
                if delete_registry_key(&item.path) {
                    result.items_processed += 1;
                } else {
                    result.items_failed += 1;
                    result.errors.push(format!("Could not delete registry key: {}", item.path));
                }
            }
            LeftoverKind::RegistryValue => {
                let key_part = item.path.rsplit_once("::").map(|(k, _)| k).unwrap_or(&item.path);
                if is_protected_registry_path(key_part, &[]) {
                    result.items_failed += 1;
                    result.errors.push(format!("Refused protected registry value: {}", item.path));
                    continue;
                }
                if delete_registry_value(&item.path) {
                    result.items_processed += 1;
                } else {
                    result.items_failed += 1;
                    result.errors.push(format!("Could not delete registry value: {}", item.path));
                }
            }
            LeftoverKind::File => {
                let p = Path::new(&item.path);
                if !p.exists() {
                    result.items_processed += 1;
                    continue;
                }
                if is_protected_folder_path(p, &[]) {
                    result.items_failed += 1;
                    result.errors.push(format!("Refused protected file: {}", item.path));
                    continue;
                }
                if try_delete_path(p, false, send_to_recycle_bin) {
                    result.items_processed += 1;
                    result.bytes_freed += item.size_bytes;
                } else if schedule_reboot_for_locked && win32::schedule_delete_on_reboot(&item.path) {
                    result.scheduled_for_reboot += 1;
                } else {
                    result.items_failed += 1;
                    result.errors.push(format!("Could not delete file: {}", item.path));
                }
            }
            LeftoverKind::Folder => {
                let p = Path::new(&item.path);
                if !p.exists() {
                    result.items_processed += 1;
                    continue;
                }
                if is_protected_folder_path(p, &[]) || is_vendor_root_folder(p) {
                    result.items_failed += 1;
                    result.errors.push(format!("Refused protected folder: {}", item.path));
                    continue;
                }
                if try_delete_path(p, true, send_to_recycle_bin) {
                    result.items_processed += 1;
                    result.bytes_freed += item.size_bytes;
                } else if schedule_reboot_for_locked && win32::schedule_delete_on_reboot(&item.path) {
                    result.scheduled_for_reboot += 1;
                } else {
                    result.items_failed += 1;
                    result.errors.push(format!("Could not delete folder: {}", item.path));
                }
            }
        }
    }

    result.success = result.items_failed == 0;
    result.message = format!(
        "Removed {} item(s), freed {}{}{}.",
        result.items_processed,
        format_bytes(result.bytes_freed),
        if result.scheduled_for_reboot > 0 {
            format!(", {} scheduled on reboot", result.scheduled_for_reboot)
        } else {
            String::new()
        },
        if result.items_failed > 0 {
            format!(", {} failed", result.items_failed)
        } else {
            String::new()
        }
    );
    result
}

#[allow(clippy::permissions_set_readonly_false)]
pub fn try_delete_path(path: &Path, is_folder: bool, send_to_recycle_bin: bool) -> bool {
    if send_to_recycle_bin && win32::send_to_recycle_bin(&path.to_string_lossy()) {
        return true;
    }
    if is_folder {
        clear_readonly_recursive(path);
        fs::remove_dir_all(path).is_ok()
    } else {
        if let Ok(meta) = fs::metadata(path) {
            let mut perms = meta.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = fs::set_permissions(path, perms);
            }
        }
        fs::remove_file(path).is_ok()
    }
}

#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly_recursive(dir: &Path) {
    for entry in WalkDir::new(dir).into_iter().flatten() {
        if let Ok(meta) = entry.metadata() {
            let mut perms = meta.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = fs::set_permissions(entry.path(), perms);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scan_dir_root(
    root: &Path,
    max_depth: usize,
    tokens: &[String],
    conf: ConfidenceLevel,
    mode: ScanMode,
    excluded: &[String],
    peer_folders: &[String],
    seen: &mut HashSet<String>,
    results: &mut Vec<LeftoverItem>,
) {
    #[allow(clippy::too_many_arguments)]
    fn walk(
        dir: &Path,
        root_name: &str,
        is_shortcut_root: bool,
        depth: usize,
        max_depth: usize,
        tokens: &[String],
        conf: ConfidenceLevel,
        mode: ScanMode,
        excluded: &[String],
        peer_folders: &[String],
        seen: &mut HashSet<String>,
        results: &mut Vec<LeftoverItem>,
    ) {
        if depth > max_depth {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let name_l = name.to_lowercase();

            if path.is_dir() {
                let is_protected = PROTECTED_FOLDER_NAMES.contains(&name_l.as_str())
                    || is_protected_folder_path(&path, excluded);

                // We can traverse INSIDE Start Menu\Programs or Vendor folders (e.g. Google\)
                // to find a child product folder, WITHOUT ever proposing the vendor folder itself!
                let is_vendor_dir = MULTI_PRODUCT_VENDORS.contains(&name_l.as_str());
                let pstr = path.to_string_lossy().to_string();
                let collides_peer = collides_with_peer_folder(&pstr, peer_folders);

                if !is_protected && !is_vendor_dir && !collides_peer {
                    if let Some(match_conf) = match_quality(&name, tokens, mode) {
                        let effective_conf = match_conf.max(conf); // Enum High < Medium < Low
                        if seen.insert(pstr.to_lowercase()) {
                            results.push(LeftoverItem {
                                kind: LeftoverKind::Folder,
                                path: pstr,
                                detail: format!("Matched folder under {root_name}"),
                                size_bytes: compute_dir_size_bounded(&path),
                                confidence: effective_conf,
                                discovered_in_mode: mode,
                                is_locked: false,
                                locking_processes: Vec::new(),
                                selected: effective_conf == ConfidenceLevel::High,
                            });
                        }
                        continue;
                    }
                }

                if depth < max_depth && (!is_protected || is_shortcut_root) {
                    walk(
                        &path,
                        root_name,
                        is_shortcut_root,
                        depth + 1,
                        max_depth,
                        tokens,
                        conf,
                        mode,
                        excluded,
                        peer_folders,
                        seen,
                        results,
                    );
                }
            } else if (is_shortcut_root && (name_l.ends_with(".lnk") || name_l.ends_with(".url")))
                || (depth == 1 && mode == ScanMode::Advanced)
            {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if let Some(match_conf) = match_quality(&stem, tokens, if is_shortcut_root { ScanMode::Moderate } else { mode }) {
                    let pstr = path.to_string_lossy().to_string();
                    if !is_protected_folder_path(&path, excluded) && seen.insert(pstr.to_lowercase()) {
                        let len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                        let effective_conf = match_conf.max(conf);
                        results.push(LeftoverItem {
                            kind: LeftoverKind::File,
                            path: pstr,
                            detail: format!("Matched file in {root_name}"),
                            size_bytes: len,
                            confidence: effective_conf,
                            discovered_in_mode: mode,
                            is_locked: false,
                            locking_processes: Vec::new(),
                            selected: effective_conf == ConfidenceLevel::High,
                        });
                    }
                }
            }
        }
    }

    let root_name = root.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let rl = root_name.to_lowercase();
    let is_shortcut_root = rl.contains("start menu") || rl.contains("desktop");
    walk(
        root,
        &root_name,
        is_shortcut_root,
        1,
        max_depth,
        tokens,
        conf,
        mode,
        excluded,
        peer_folders,
        seen,
        results,
    );
}

#[allow(clippy::too_many_arguments)]
fn scan_reg_root(
    hive: winreg::HKEY,
    flags: u32,
    label: &str,
    sub_path: &str,
    max_depth: usize,
    tokens: &[String],
    conf: ConfidenceLevel,
    mode: ScanMode,
    excluded: &[String],
    peer_reg_keys: &[String],
    seen: &mut HashSet<String>,
    results: &mut Vec<LeftoverItem>,
) {
    let root = RegKey::predef(hive);
    let key = if sub_path.is_empty() {
        root
    } else {
        match root.open_subkey_with_flags(sub_path, flags) {
            Ok(k) => k,
            Err(_) => return,
        }
    };

    #[allow(clippy::too_many_arguments)]
    fn walk_key(
        key: &RegKey,
        flags: u32,
        prefix: &str,
        root_sub: &str,
        depth: usize,
        max_depth: usize,
        tokens: &[String],
        conf: ConfidenceLevel,
        mode: ScanMode,
        excluded: &[String],
        peer_reg_keys: &[String],
        seen: &mut HashSet<String>,
        results: &mut Vec<LeftoverItem>,
    ) {
        if depth > max_depth {
            return;
        }
        for name in key.enum_keys().flatten() {
            let child_path = format!(r"{prefix}\{name}");
            if is_protected_registry_path(&child_path, excluded) {
                continue;
            }
            let name_l = name.to_lowercase();
            let is_vendor_key = MULTI_PRODUCT_VENDORS.contains(&name_l.as_str());
            let collides_peer = peer_reg_keys
                .iter()
                .any(|pr| pr == &child_path.to_lowercase() || pr.starts_with(&format!(r"{}\", child_path.to_lowercase())));

            if !is_vendor_key && !collides_peer {
                if let Some(match_conf) = match_quality(&name, tokens, mode) {
                    let effective_conf = match_conf.max(conf);
                    if seen.insert(child_path.to_lowercase()) {
                        results.push(LeftoverItem {
                            kind: LeftoverKind::RegistryKey,
                            path: child_path,
                            detail: format!("Matched registry key under {root_sub}"),
                            size_bytes: 0,
                            confidence: effective_conf,
                            discovered_in_mode: mode,
                            is_locked: false,
                            locking_processes: Vec::new(),
                            selected: effective_conf == ConfidenceLevel::High,
                        });
                    }
                    continue;
                }
            }

            if depth < max_depth {
                if let Ok(sub) = key.open_subkey_with_flags(&name, flags) {
                    walk_key(
                        &sub,
                        flags,
                        &child_path,
                        root_sub,
                        depth + 1,
                        max_depth,
                        tokens,
                        conf,
                        mode,
                        excluded,
                        peer_reg_keys,
                        seen,
                        results,
                    );
                }
            }
        }
    }

    let full_prefix = if sub_path.is_empty() {
        label.to_string()
    } else {
        format!(r"{label}\{sub_path}")
    };
    walk_key(
        &key,
        flags,
        &full_prefix,
        sub_path,
        1,
        max_depth,
        tokens,
        conf,
        mode,
        excluded,
        peer_reg_keys,
        seen,
        results,
    );
}

fn build_shortcut_roots() -> Vec<PathBuf> {
    let env_path = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut roots = Vec::new();
    if let Some(p) = env_path("APPDATA") {
        roots.push(p.join(r"Microsoft\Windows\Start Menu"));
    }
    if let Some(p) = env_path("PROGRAMDATA") {
        roots.push(p.join(r"Microsoft\Windows\Start Menu"));
    }
    if let Some(p) = env_path("USERPROFILE") {
        roots.push(p.join("Desktop"));
    }
    roots
}

fn build_fs_roots(mode: ScanMode, publisher: Option<&str>) -> Vec<(PathBuf, usize, ConfidenceLevel)> {
    let env_path = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut roots = Vec::new();
    let pub_dir_hint = publisher
        .map(strip_noise_and_versions)
        .filter(|s| s.len() >= 3 && !PROTECTED_FOLDER_NAMES.contains(&s.to_lowercase().as_str()));

    if let Some(p) = env_path("APPDATA") {
        roots.push((p.clone(), 2, ConfidenceLevel::High));
        roots.push((p.join(r"Microsoft\Windows\Start Menu"), 3, ConfidenceLevel::High));
        if let Some(ref pub_name) = pub_dir_hint {
            let sub = p.join(pub_name);
            if sub.is_dir() {
                roots.push((sub, 1, ConfidenceLevel::High));
            }
        }
    }
    if let Some(p) = env_path("LOCALAPPDATA") {
        roots.push((p.clone(), 2, ConfidenceLevel::High));
        if let Some(ref pub_name) = pub_dir_hint {
            let sub = p.join(pub_name);
            if sub.is_dir() {
                roots.push((sub, 1, ConfidenceLevel::High));
            }
        }
    }
    if let Some(p) = env_path("PROGRAMDATA") {
        roots.push((p.clone(), 2, ConfidenceLevel::High));
        roots.push((p.join(r"Microsoft\Windows\Start Menu"), 3, ConfidenceLevel::High));
    }
    if let Some(p) = env_path("USERPROFILE") {
        roots.push((p.join("Desktop"), 1, ConfidenceLevel::High));
        if matches!(mode, ScanMode::Moderate | ScanMode::Advanced) {
            roots.push((p.join(r"AppData\LocalLow"), 2, ConfidenceLevel::Medium));
        }
        if mode == ScanMode::Advanced {
            roots.push((p.join("Documents"), 1, ConfidenceLevel::Low));
        }
    }
    if matches!(mode, ScanMode::Moderate | ScanMode::Advanced) {
        if let Some(p) = env_path("ProgramFiles") {
            roots.push((p, 2, ConfidenceLevel::High));
        }
        if let Some(p) = env_path("ProgramFiles(x86)") {
            roots.push((p, 2, ConfidenceLevel::High));
        }
    }
    if mode == ScanMode::Advanced {
        roots.push((std::env::temp_dir(), 1, ConfidenceLevel::Medium));
    }

    roots
}

fn build_reg_roots(
    mode: ScanMode,
    publisher: Option<&str>,
) -> Vec<(winreg::HKEY, u32, &'static str, String, usize, ConfidenceLevel)> {
    let mut roots = vec![
        (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_64KEY, "HKCU", "SOFTWARE".into(), 2, ConfidenceLevel::High),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM", "SOFTWARE".into(), 2, ConfidenceLevel::High),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM", r"SOFTWARE\WOW6432Node".into(), 2, ConfidenceLevel::High),
    ];

    // If publisher is known (e.g. "Adobe"), also inspect directly INSIDE `SOFTWARE\<Publisher>`
    // without ever proposing `SOFTWARE\<Publisher>` itself!
    if let Some(pub_raw) = publisher {
        let clean_pub = strip_noise_and_versions(pub_raw);
        if clean_pub.len() >= 3 && !clean_pub.eq_ignore_ascii_case("microsoft") {
            roots.push((
                HKEY_CURRENT_USER,
                KEY_READ | KEY_WOW64_64KEY,
                "HKCU",
                format!(r"SOFTWARE\{clean_pub}"),
                1,
                ConfidenceLevel::High,
            ));
            roots.push((
                HKEY_LOCAL_MACHINE,
                KEY_READ | KEY_WOW64_64KEY,
                "HKLM",
                format!(r"SOFTWARE\{clean_pub}"),
                1,
                ConfidenceLevel::High,
            ));
        }
    }

    if matches!(mode, ScanMode::Moderate | ScanMode::Advanced) {
        roots.push((
            HKEY_LOCAL_MACHINE,
            KEY_READ | KEY_WOW64_64KEY,
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths".into(),
            1,
            ConfidenceLevel::High,
        ));
        roots.push((
            HKEY_CURRENT_USER,
            KEY_READ | KEY_WOW64_64KEY,
            "HKCU",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths".into(),
            1,
            ConfidenceLevel::High,
        ));
    }
    if mode == ScanMode::Advanced {
        roots.push((HKEY_CLASSES_ROOT, KEY_READ, "HKCR", String::new(), 1, ConfidenceLevel::Low));
        roots.push((
            HKEY_LOCAL_MACHINE,
            KEY_READ | KEY_WOW64_64KEY,
            "HKLM",
            r"SYSTEM\CurrentControlSet\Services".into(),
            1,
            ConfidenceLevel::Low,
        ));
    }
    roots
}

/// Evaluate match precision (Revo-style Safe / Moderate / Advanced).
fn match_quality(candidate: &str, tokens: &[String], mode: ScanMode) -> Option<ConfidenceLevel> {
    let cand = candidate.trim();
    if cand.len() < 3 {
        return None;
    }
    let cand_l = cand.to_lowercase();

    for (idx, tok) in tokens.iter().enumerate() {
        let tl = tok.to_lowercase();
        if cand_l == tl {
            return Some(if idx == 0 { ConfidenceLevel::High } else { ConfidenceLevel::Medium });
        }

        // Word-boundary match: token is preceded and followed by start/end or non-alphanumeric separator
        if matches!(mode, ScanMode::Moderate | ScanMode::Advanced) && tl.len() >= 4 && contains_whole_word(&cand_l, &tl) {
            return Some(if idx == 0 { ConfidenceLevel::High } else { ConfidenceLevel::Medium });
        }

        // Broad substring only in Advanced mode (unchecked by default -> Medium/Low)
        if mode == ScanMode::Advanced && tl.len() >= 5 && cand_l.contains(&tl) {
            return Some(ConfidenceLevel::Low);
        }
    }
    None
}

/// Returns true if `needle` appears in `haystack` bounded by non-alphanumeric characters or string edges.
fn contains_whole_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0usize;
    while let Some(rel) = haystack[start..].find(needle) {
        let abs = start + rel;
        let end = abs + needle.len();
        let left_ok = abs == 0
            || !haystack[..abs]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        let right_ok = end == haystack.len()
            || !haystack[end..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
        if left_ok && right_ok {
            return true;
        }
        start = abs + haystack[abs..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

pub fn matches_any_token(candidate: &str, tokens: &[String], strict: bool) -> bool {
    let mode = if strict { ScanMode::Moderate } else { ScanMode::Advanced };
    match_quality(candidate, tokens, mode).is_some()
}

pub fn is_vendor_root_folder(path: &Path) -> bool {
    let Some(leaf) = path.file_name().map(|s| s.to_string_lossy().to_lowercase()) else {
        return false;
    };
    MULTI_PRODUCT_VENDORS.contains(&leaf.as_str())
}

pub fn is_vendor_root_reg_path(full_path: &str) -> bool {
    let Some(leaf) = full_path.rsplit('\\').next() else {
        return false;
    };
    MULTI_PRODUCT_VENDORS.contains(&leaf.to_lowercase().as_str())
}

fn collides_with_peer_folder(candidate: &str, peer_folders: &[String]) -> bool {
    let norm = candidate.trim_end_matches(['\\', '/']).to_lowercase();
    let norm_prefix = format!(r"{norm}\");
    peer_folders.iter().any(|peer| {
        // Candidate IS a peer app's folder, OR candidate is a PARENT of a peer app's folder (e.g. C:\Program Files\Google)!
        peer == &norm || peer.starts_with(&norm_prefix)
    })
}

fn normalize_fs_path_str(raw: &str) -> String {
    let mut s = raw.trim().replace('/', "\\");
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_string();
    }
    s.trim_end_matches('\\').to_lowercase()
}

pub fn is_protected_folder_path(path: &Path, custom_exclusions: &[String]) -> bool {
    let norm = normalize_fs_path_str(&path.to_string_lossy());
    if norm.len() <= 3 {
        return true;
    }

    let win_dir = normalize_fs_path_str(&std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()));
    if norm == win_dir || norm.starts_with(&format!(r"{win_dir}\")) {
        return true;
    }

    let critical_vars = [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "PROGRAMDATA",
        "APPDATA",
        "LOCALAPPDATA",
        "USERPROFILE",
    ];
    for var in critical_vars {
        if let Ok(val) = std::env::var(var) {
            let v = normalize_fs_path_str(&val);
            if !v.is_empty() && norm == v {
                return true;
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let exe_dir = normalize_fs_path_str(&dir.to_string_lossy());
            if !exe_dir.is_empty() && (norm == exe_dir || norm.starts_with(&format!(r"{exe_dir}\"))) {
                return true;
            }
        }
    }

    for excl in custom_exclusions {
        let e = normalize_fs_path_str(excl);
        if !e.is_empty() && (norm == e || norm.starts_with(&format!(r"{e}\"))) {
            return true;
        }
    }

    false
}

fn normalize_registry_hive(full_path: &str) -> String {
    let trimmed = full_path.trim().trim_end_matches('\\');
    if let Some((root, rest)) = trimmed.split_once('\\') {
        let short = match root.to_ascii_uppercase().as_str() {
            "HKEY_LOCAL_MACHINE" | "HKLM" => "HKLM",
            "HKEY_CURRENT_USER" | "HKCU" => "HKCU",
            "HKEY_CLASSES_ROOT" | "HKCR" => "HKCR",
            "HKEY_USERS" | "HKU" => "HKU",
            _ => return trimmed.to_lowercase(),
        };
        format!(r"{short}\{rest}").to_lowercase()
    } else {
        trimmed.to_lowercase()
    }
}

pub fn is_direct_uninstall_entry(full_path: &str) -> bool {
    let norm = normalize_registry_hive(full_path);
    const UNINSTALL_PREFIXES: &[&str] = &[
        r"hklm\software\microsoft\windows\currentversion\uninstall\",
        r"hklm\software\wow6432node\microsoft\windows\currentversion\uninstall\",
        r"hkcu\software\microsoft\windows\currentversion\uninstall\",
    ];
    UNINSTALL_PREFIXES.iter().any(|prefix| {
        norm.strip_prefix(prefix)
            .is_some_and(|leaf| !leaf.is_empty() && !leaf.contains('\\'))
    })
}

pub fn is_protected_registry_path(full_path: &str, custom_exclusions: &[String]) -> bool {
    let norm = normalize_registry_hive(full_path);
    for p in PROTECTED_REG_PREFIXES {
        let pl = p.to_lowercase();
        if norm == pl || norm.starts_with(&format!(r"{pl}\")) || norm.starts_with(&format!("{pl}.")) {
            return true;
        }
    }
    if norm.contains(r"\dximagetransform.") || norm.starts_with(r"hkcr\dximagetransform.") {
        return true;
    }
    for e in custom_exclusions {
        let el = normalize_registry_hive(e);
        if !el.is_empty() && (norm == el || norm.starts_with(&format!(r"{el}\"))) {
            return true;
        }
    }
    false
}

pub fn registry_key_exists(full_path: &str) -> bool {
    let Some((hive, sub)) = parse_registry_path(full_path) else {
        return false;
    };
    RegKey::predef(hive)
        .open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY)
        .is_ok()
}

pub fn delete_registry_key(full_path: &str) -> bool {
    let Some((hive, sub)) = parse_registry_path(full_path) else {
        return false;
    };
    let Some(pos) = sub.rfind('\\') else {
        return false;
    };
    let parent_path = &sub[..pos];
    let child_name = &sub[pos + 1..];
    if child_name.is_empty() {
        return false;
    }

    let direct_ok = match RegKey::predef(hive)
        .open_subkey_with_flags(parent_path, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY)
    {
        Ok(parent) => parent.delete_subkey_all(child_name).is_ok(),
        Err(_) => false,
    };

    if direct_ok && !registry_key_exists(full_path) {
        return true;
    }

    let short_hive = match hive {
        HKEY_LOCAL_MACHINE => "HKLM",
        HKEY_CURRENT_USER => "HKCU",
        HKEY_CLASSES_ROOT => "HKCR",
        _ => return false,
    };
    let normalized_full = format!(r"{short_hive}\{sub}");
    let _ = Command::new("reg.exe")
        .creation_flags(win32::CREATE_NO_WINDOW)
        .args(["delete", &normalized_full, "/f", "/reg:64"])
        .output();

    !registry_key_exists(full_path)
}

pub fn delete_registry_value(full_path_with_val: &str) -> bool {
    let Some((key_path, val_name)) = full_path_with_val.rsplit_once("::") else {
        return false;
    };
    let Some((hive, sub)) = parse_registry_path(key_path) else {
        return false;
    };
    match RegKey::predef(hive).open_subkey_with_flags(&sub, KEY_WRITE | KEY_WOW64_64KEY) {
        Ok(k) => k.delete_value(val_name).is_ok(),
        Err(_) => false,
    }
}

pub fn parse_registry_path(full_path: &str) -> Option<(winreg::HKEY, String)> {
    let (root, sub) = full_path.split_once('\\')?;
    let hive = match root.to_uppercase().as_str() {
        "HKLM" | "HKEY_LOCAL_MACHINE" => HKEY_LOCAL_MACHINE,
        "HKCU" | "HKEY_CURRENT_USER" => HKEY_CURRENT_USER,
        "HKCR" | "HKEY_CLASSES_ROOT" => HKEY_CLASSES_ROOT,
        _ => return None,
    };
    Some((hive, sub.trim_matches('\\').to_string()))
}

fn strip_noise_and_versions(input: &str) -> String {
    input
        .split_whitespace()
        .filter(|part| {
            let trimmed = part.trim_matches(|c| matches!(c, 'v' | 'V' | '(' | ')' | '[' | ']'));
            if trimmed.is_empty() {
                return false;
            }
            if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
                && trimmed.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-')
            {
                return false;
            }
            let lower = trimmed.to_lowercase();
            !STOP_WORDS.contains(&lower.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn compute_dir_size_bounded(dir: &Path) -> u64 {
    let mut total = 0u64;
    for (idx, entry) in WalkDir::new(dir).into_iter().flatten().enumerate() {
        if idx > 5000 {
            break;
        }
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}
