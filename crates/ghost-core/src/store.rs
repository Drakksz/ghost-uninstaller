use crate::models::{AppSettings, BackupRecord, TraceLog, UninstallHistoryEntry};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppDataStore {
    pub root_dir: PathBuf,
    pub traces_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub settings_path: PathBuf,
    pub history_path: PathBuf,
    pub backups_index_path: PathBuf,
}

impl AppDataStore {
    pub fn new(custom_root: Option<PathBuf>) -> Self {
        let root_dir = custom_root.unwrap_or_else(Self::resolve_portable_or_local);
        let traces_dir = root_dir.join("Traces");
        let backups_dir = root_dir.join("Backups");
        let settings_path = root_dir.join("settings.json");
        let history_path = root_dir.join("history.json");
        let backups_index_path = backups_dir.join("backups.json");

        let _ = fs::create_dir_all(&root_dir);
        let _ = fs::create_dir_all(&traces_dir);
        let _ = fs::create_dir_all(&backups_dir);

        Self {
            root_dir,
            traces_dir,
            backups_dir,
            settings_path,
            history_path,
            backups_index_path,
        }
    }

    fn resolve_portable_or_local() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let candidate = dir.join("GhostData");
                if fs::create_dir_all(&candidate).is_ok() {
                    let probe = candidate.join(".write_probe");
                    if fs::write(&probe, b"ok").is_ok() {
                        let _ = fs::remove_file(&probe);
                        return candidate;
                    }
                }
            }
        }
        let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
        PathBuf::from(local).join("GhostUninstaller").join("Data")
    }

    pub fn load_settings(&self) -> AppSettings {
        fs::read_to_string(&self.settings_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
        fs::write(&self.settings_path, json).map_err(|e| e.to_string())
    }

    pub fn load_history(&self) -> Vec<UninstallHistoryEntry> {
        fs::read_to_string(&self.history_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn append_history(&self, entry: UninstallHistoryEntry) {
        let mut list = self.load_history();
        list.insert(0, entry);
        list.truncate(1000);
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            let _ = fs::write(&self.history_path, json);
        }
    }

    pub fn clear_history(&self) {
        let _ = fs::write(&self.history_path, "[]");
    }

    pub fn load_backups(&self) -> Vec<BackupRecord> {
        fs::read_to_string(&self.backups_index_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_backups(&self, records: &[BackupRecord]) {
        if let Ok(json) = serde_json::to_string_pretty(records) {
            let _ = fs::write(&self.backups_index_path, json);
        }
    }

    pub fn load_all_traces(&self) -> Vec<TraceLog> {
        let mut list = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.traces_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.to_string_lossy().ends_with(".tracelog.json") {
                    if let Ok(txt) = fs::read_to_string(&p) {
                        if let Ok(log) = serde_json::from_str::<TraceLog>(&txt) {
                            list.push(log);
                        }
                    }
                }
            }
        }
        list.sort_by_key(|b| std::cmp::Reverse(b.completed_utc));
        list
    }

    pub fn save_trace(&self, log: &TraceLog) -> Result<PathBuf, String> {
        let safe = sanitize_filename(if log.program_name.trim().is_empty() {
            &log.id
        } else {
            &log.program_name
        });
        let path = self.traces_dir.join(format!("{safe}_{}.tracelog.json", log.id));
        let json = serde_json::to_string_pretty(log).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub fn delete_trace(&self, trace_id: &str) -> bool {
        if let Ok(entries) = fs::read_dir(&self.traces_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.to_string_lossy().ends_with(&format!("_{trace_id}.tracelog.json")) {
                    return fs::remove_file(p).is_ok();
                }
            }
        }
        false
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "item".into()
    } else {
        trimmed.chars().take(48).collect()
    }
}

pub fn ensure_parent(path: &Path) {
    if let Some(p) = path.parent() {
        let _ = fs::create_dir_all(p);
    }
}
