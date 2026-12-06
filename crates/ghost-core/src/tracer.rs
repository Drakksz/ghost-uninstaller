use crate::leftovers;
use crate::models::{short_id, ConfidenceLevel, LeftoverItem, LeftoverKind, ScanMode, TraceLog};
use crate::store::AppDataStore;
use crate::win32::CREATE_NO_WINDOW;
use chrono::Utc;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
use winreg::RegKey;

pub struct TraceSession {
    pub program_name: String,
    pub installer_path: String,
    pub started_utc: chrono::DateTime<Utc>,
    baseline_reg: HashSet<String>,
    baseline_folders: HashSet<String>,
    roots: Vec<PathBuf>,
    custom_roots_used: bool,
    watched_files: Arc<Mutex<HashSet<String>>>,
    watched_folders: Arc<Mutex<HashSet<String>>>,
    _watchers: Vec<RecommendedWatcher>,
}

pub fn begin_trace(program_name: &str, installer_path: &str, custom_roots: Option<Vec<PathBuf>>) -> TraceSession {
    let custom_roots_used = custom_roots.is_some();
    let roots: Vec<PathBuf> = custom_roots
        .unwrap_or_else(default_monitored_folders)
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();

    let baseline_reg = capture_registry_snapshot();
    let baseline_folders = capture_top_level_folders(&roots);
    let watched_files = Arc::new(Mutex::new(HashSet::new()));
    let watched_folders = Arc::new(Mutex::new(HashSet::new()));
    let mut watchers = Vec::new();

    for root in &roots {
        let wf = Arc::clone(&watched_files);
        let wd = Arc::clone(&watched_folders);
        let is_custom = custom_roots_used;
        if let Ok(mut watcher) = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(ev) = res {
                if matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                    for p in ev.paths {
                        let s = p.to_string_lossy().to_string();
                        if is_noise_path(&s, is_custom) {
                            continue;
                        }
                        if p.is_dir() {
                            if let Ok(mut set) = wd.lock() {
                                set.insert(s);
                            }
                        } else if p.is_file() {
                            if let Ok(mut set) = wf.lock() {
                                set.insert(s);
                            }
                        }
                    }
                }
            }
        }) {
            if watcher.watch(root, RecursiveMode::Recursive).is_ok() {
                watchers.push(watcher);
            }
        }
    }

    let fallback_name = Path::new(installer_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "TracedApp".into());

    TraceSession {
        program_name: if program_name.trim().is_empty() {
            fallback_name
        } else {
            program_name.trim().to_string()
        },
        installer_path: installer_path.to_string(),
        started_utc: Utc::now(),
        baseline_reg,
        baseline_folders,
        roots,
        custom_roots_used,
        watched_files,
        watched_folders,
        _watchers: watchers,
    }
}

pub fn finalize_trace(store: &AppDataStore, session: TraceSession) -> Result<TraceLog, String> {
    drop(session._watchers);

    let post_reg = capture_registry_snapshot();
    let mut added_reg: Vec<String> = post_reg
        .into_iter()
        .filter(|k| !session.baseline_reg.contains(k))
        .collect();
    added_reg.sort();

    let post_folders = capture_top_level_folders(&session.roots);
    let mut added_folder_set: HashSet<String> = post_folders
        .into_iter()
        .filter(|f| !session.baseline_folders.contains(f))
        .collect();

    if let Ok(guard) = session.watched_folders.lock() {
        for f in guard.iter() {
            let p = Path::new(f);
            if p.is_dir() && !leftovers::is_protected_folder_path(p, &[]) {
                added_folder_set.insert(f.clone());
            }
        }
    }

    let mut added_folders: Vec<String> = added_folder_set
        .into_iter()
        .filter(|f| !is_noise_path(f, session.custom_roots_used))
        .collect();
    added_folders.sort();

    let mut added_files: Vec<String> = session
        .watched_files
        .lock()
        .map(|g| {
            g.iter()
                .filter(|f| Path::new(f).is_file() && !is_noise_path(f, session.custom_roots_used))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    added_files.sort();

    let log = TraceLog {
        id: short_id(),
        program_name: session.program_name,
        installer_path: session.installer_path,
        started_utc: session.started_utc,
        completed_utc: Utc::now(),
        added_files,
        added_folders,
        added_registry_keys: added_reg,
    };

    store.save_trace(&log)?;
    Ok(log)
}

pub fn run_installer_and_trace(store: &AppDataStore, program_name: &str, installer_path: &str) -> Result<TraceLog, String> {
    if !Path::new(installer_path).is_file() {
        return Err(format!("Installer file not found: {installer_path}"));
    }

    let session = begin_trace(program_name, installer_path, None);

    let status = Command::new("cmd")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/C", "start", "/WAIT", "", installer_path])
        .status()
        .map_err(|e| format!("Could not launch installer: {e}"))?;

    if !status.success() {
        // Still finalize snapshot because partial installs leave artifacts
    }

    std::thread::sleep(Duration::from_millis(1200));
    finalize_trace(store, session)
}

pub fn trace_to_leftovers(log: &TraceLog) -> Vec<LeftoverItem> {
    let mut items = Vec::new();
    for key in &log.added_registry_keys {
        if leftovers::registry_key_exists(key) {
            items.push(LeftoverItem {
                kind: LeftoverKind::RegistryKey,
                path: key.clone(),
                detail: format!("Traced registry key ({})", log.program_name),
                size_bytes: 0,
                confidence: ConfidenceLevel::High,
                discovered_in_mode: ScanMode::Safe,
                is_locked: false,
                locking_processes: Vec::new(),
                selected: true,
            });
        }
    }
    for file in &log.added_files {
        let p = Path::new(file);
        if p.is_file() {
            let size = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            items.push(LeftoverItem {
                kind: LeftoverKind::File,
                path: file.clone(),
                detail: format!("Traced file ({})", log.program_name),
                size_bytes: size,
                confidence: ConfidenceLevel::High,
                discovered_in_mode: ScanMode::Safe,
                is_locked: false,
                locking_processes: Vec::new(),
                selected: true,
            });
        }
    }
    for folder in &log.added_folders {
        let p = Path::new(folder);
        if p.is_dir() {
            items.push(LeftoverItem {
                kind: LeftoverKind::Folder,
                path: folder.clone(),
                detail: format!("Traced folder ({})", log.program_name),
                size_bytes: leftovers::compute_dir_size_bounded(p),
                confidence: ConfidenceLevel::High,
                discovered_in_mode: ScanMode::Safe,
                is_locked: false,
                locking_processes: Vec::new(),
                selected: true,
            });
        }
    }
    items
}

fn is_noise_path(path: &str, custom_roots_used: bool) -> bool {
    let l = path.to_lowercase();
    l.contains(r"\ghostdata\")
        || l.contains(r"\ghostuninstaller\")
        || (!custom_roots_used && l.contains(r"\appdata\local\temp\"))
        || l.contains(r"\cache\")
        || l.ends_with(".tmp")
}

fn default_monitored_folders() -> Vec<PathBuf> {
    let mut list = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "PROGRAMDATA", "APPDATA", "LOCALAPPDATA"] {
        if let Ok(v) = std::env::var(var) {
            list.push(PathBuf::from(v));
        }
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        list.push(PathBuf::from(up).join("Desktop"));
    }
    list
}

fn capture_top_level_folders(roots: &[PathBuf]) -> HashSet<String> {
    let mut set = HashSet::new();
    for root in roots {
        if let Ok(entries) = fs::read_dir(root) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    set.insert(p.to_string_lossy().to_string());
                }
            }
        }
    }
    set
}

fn capture_registry_snapshot() -> HashSet<String> {
    let mut keys = HashSet::new();
    let targets = [
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM", r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_64KEY, "HKCU", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_64KEY, "HKCU", "SOFTWARE"),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM", "SOFTWARE"),
        (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_64KEY, "HKCU", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM", r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"),
    ];

    for (hive, flags, label, sub) in targets {
        if let Ok(k) = RegKey::predef(hive).open_subkey_with_flags(sub, flags) {
            for name in k.enum_keys().flatten() {
                keys.insert(format!(r"{label}\{sub}\{name}"));
            }
        }
    }
    keys
}
