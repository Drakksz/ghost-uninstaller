use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    En,
    PtBr,
}

impl Language {
    pub fn code(&self) -> &'static str {
        match self {
            Language::En => "EN",
            Language::PtBr => "PT-BR",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Language::En => "English",
            Language::PtBr => "Português (BR)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScanMode {
    Safe,
    Moderate,
    Advanced,
}

impl ScanMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ScanMode::Safe => "Safe",
            ScanMode::Moderate => "Moderate",
            ScanMode::Advanced => "Advanced",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LeftoverKind {
    RegistryKey,
    RegistryValue,
    File,
    Folder,
}

impl LeftoverKind {
    pub fn label(&self) -> &'static str {
        match self {
            LeftoverKind::RegistryKey => "REG KEY",
            LeftoverKind::RegistryValue => "REG VAL",
            LeftoverKind::File => "FILE",
            LeftoverKind::Folder => "FOLDER",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConfidenceLevel {
    High,
    Medium,
    Low,
}

impl ConfidenceLevel {
    pub fn label(&self) -> &'static str {
        match self {
            ConfidenceLevel::High => "High",
            ConfidenceLevel::Medium => "Medium",
            ConfidenceLevel::Low => "Low",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShredAlgorithm {
    SingleZero,
    DoD3Pass,
    DoD7Pass,
}

impl ShredAlgorithm {
    pub fn label(&self) -> &'static str {
        match self {
            ShredAlgorithm::SingleZero => "1-Pass Zero Fill (Fast)",
            ShredAlgorithm::DoD3Pass => "3-Pass DoD 5220.22-M (E)",
            ShredAlgorithm::DoD7Pass => "7-Pass DoD 5220.22-M (ECE)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutorunSourceKind {
    RegistryCurrentUserRun,
    RegistryCurrentUserRunOnce,
    RegistryLocalMachineRun,
    RegistryLocalMachineRunOnce,
    RegistryWow6432Run,
    StartupFolderUser,
    StartupFolderCommon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackCategory {
    Windows,
    Browser,
    Office,
}

impl TrackCategory {
    pub fn label(&self) -> &'static str {
        match self {
            TrackCategory::Windows => "Windows",
            TrackCategory::Browser => "Browser",
            TrackCategory::Office => "Office",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledProgram {
    pub id: String,
    pub display_name: String,
    pub publisher: String,
    pub version: String,
    pub install_date: Option<String>,
    pub install_location: String,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
    pub display_icon: String,
    #[serde(default)]
    pub modify_path: String,
    #[serde(default)]
    pub url_info_about: String,
    #[serde(default)]
    pub help_link: String,
    #[serde(default)]
    pub comments: String,
    #[serde(default)]
    pub is_broken_entry: bool,
    pub estimated_size_kb: u64,
    pub registry_key_path: String,
    pub registry_hive: String,
    pub is_64bit: bool,
    pub is_system_component: bool,
    pub is_update: bool,
    pub category: String,
    pub is_traced: bool,
    #[serde(skip)]
    pub selected: bool,
}

impl InstalledProgram {
    pub fn size_display(&self) -> String {
        if self.estimated_size_kb == 0 {
            "—".to_string()
        } else {
            format_bytes(self.estimated_size_kb.saturating_mul(1024))
        }
    }

    pub fn arch_display(&self) -> &'static str {
        if self.is_64bit { "x64" } else { "x86" }
    }

    pub fn is_recently_installed(&self) -> bool {
        let Some(ref date_str) = self.install_date else {
            return false;
        };
        if let Ok(dt) = chrono::NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
            let today = Utc::now().date_naive();
            return (today - dt).num_days().abs() <= 14;
        }
        false
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowsAppPackage {
    pub name: String,
    pub package_full_name: String,
    pub package_family_name: String,
    pub publisher: String,
    pub version: String,
    pub architecture: String,
    pub install_location: String,
    pub is_framework: bool,
    pub non_removable: bool,
    pub signature_kind: String,
    #[serde(skip)]
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserExtension {
    pub browser: String,
    pub profile: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: String,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutorunEntry {
    pub name: String,
    pub command: String,
    pub executable_path: String,
    pub location_display: String,
    pub registry_hive: String,
    pub key_path: String,
    pub value_name: String,
    pub startup_file_path: String,
    pub source_kind: AutorunSourceKind,
    pub is_enabled: bool,
    pub file_exists: bool,
    #[serde(default)]
    pub is_running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTaskEntry {
    pub task_name: String,
    pub task_path: String,
    pub status: String,
    pub trigger_summary: String,
    pub author: String,
    pub action: String,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeftoverItem {
    pub kind: LeftoverKind,
    pub path: String,
    pub detail: String,
    pub size_bytes: u64,
    pub confidence: ConfidenceLevel,
    pub discovered_in_mode: ScanMode,
    pub is_locked: bool,
    pub locking_processes: Vec<String>,
    pub selected: bool,
}

impl LeftoverItem {
    pub fn size_display(&self) -> String {
        match self.kind {
            LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => "—".to_string(),
            _ => format_bytes(self.size_bytes),
        }
    }

    pub fn lock_display(&self) -> String {
        if self.is_locked && !self.locking_processes.is_empty() {
            format!("Locked ({})", self.locking_processes.iter().take(2).cloned().collect::<Vec<_>>().join(", "))
        } else {
            "Ready".to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JunkFileItem {
    pub path: String,
    pub category: String,
    pub size_bytes: u64,
    pub last_modified: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JunkCategorySummary {
    pub category: String,
    pub root_hint: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub selected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JunkScanReport {
    pub categories: Vec<JunkCategorySummary>,
    pub items: Vec<JunkFileItem>,
    pub total_files: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackCleanerItem {
    pub id: String,
    pub category: TrackCategory,
    pub sub_group: String,
    pub name: String,
    pub description: String,
    pub requires_browser_closed: bool,
    pub process_name_to_check: Option<String>,
    pub estimated_bytes: u64,
    pub item_count: usize,
    pub selected: bool,
}

impl TrackCleanerItem {
    pub fn detected_display(&self) -> String {
        if self.estimated_bytes > 0 {
            format_bytes(self.estimated_bytes)
        } else if self.item_count > 0 {
            format!("{} entries", self.item_count)
        } else {
            "0 B".to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceLog {
    pub id: String,
    pub program_name: String,
    pub installer_path: String,
    pub started_utc: DateTime<Utc>,
    pub completed_utc: DateTime<Utc>,
    pub added_files: Vec<String>,
    pub added_folders: Vec<String>,
    pub added_registry_keys: Vec<String>,
}

impl TraceLog {
    pub fn total_artifacts(&self) -> usize {
        self.added_files.len() + self.added_folders.len() + self.added_registry_keys.len()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: String,
    pub created_utc: DateTime<Utc>,
    pub kind: String,
    pub description: String,
    pub file_path: String,
    pub source_key_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallHistoryEntry {
    pub id: String,
    pub timestamp_utc: DateTime<Utc>,
    pub program_name: String,
    pub publisher: String,
    pub action_type: String,
    pub leftovers_removed: usize,
    pub bytes_freed: u64,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct HunterTargetInfo {
    pub hwnd: isize,
    pub process_id: u32,
    pub process_name: String,
    pub executable_path: String,
    pub window_title: String,
    pub matched_program: Option<InstalledProgram>,
}

#[derive(Debug, Clone)]
pub struct WindowsToolItem {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub command: &'static str,
    pub args: &'static str,
    pub icon: &'static str,
    pub icon_id: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    #[serde(default)]
    pub language: Language,
    pub portable_mode: bool,
    pub create_restore_point_before_uninstall: bool,
    pub create_registry_backup_before_uninstall: bool,
    pub default_scan_mode: ScanMode,
    pub send_leftovers_to_recycle_bin: bool,
    pub show_system_components: bool,
    pub show_system_updates: bool,
    pub shell_context_menu_enabled: bool,
    pub auto_check_updates: bool,
    pub custom_excluded_folders: Vec<String>,
    pub custom_excluded_registry_paths: Vec<String>,
    pub custom_junk_patterns: Vec<String>,
    pub custom_program_groups: HashMap<String, String>,
    #[serde(default)]
    pub custom_group_names: Vec<String>,
    #[serde(default)]
    pub hidden_programs: Vec<String>,
    #[serde(default)]
    pub program_notes: HashMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::En,
            portable_mode: true,
            create_restore_point_before_uninstall: false,
            create_registry_backup_before_uninstall: true,
            default_scan_mode: ScanMode::Moderate,
            send_leftovers_to_recycle_bin: true,
            show_system_components: false,
            show_system_updates: false,
            shell_context_menu_enabled: false,
            auto_check_updates: true,
            custom_excluded_folders: Vec::new(),
            custom_excluded_registry_paths: Vec::new(),
            custom_junk_patterns: vec![
                "*.tmp".into(),
                "*.temp".into(),
                "*.bak".into(),
                "*.old".into(),
                "*.dmp".into(),
                "*.chk".into(),
                "Thumbs.db".into(),
            ],
            custom_program_groups: HashMap::new(),
            custom_group_names: Vec::new(),
            hidden_programs: Vec::new(),
            program_notes: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OperationResult {
    pub success: bool,
    pub items_processed: usize,
    pub items_failed: usize,
    pub scheduled_for_reboot: usize,
    pub bytes_freed: u64,
    pub message: String,
    pub errors: Vec<String>,
    #[serde(default)]
    pub failed_paths: Vec<String>,
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.2} {}", UNITS[idx])
    }
}

pub fn short_id() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    format!("{:012x}", rng.gen::<u64>() & 0xFFFF_FFFF_FFFF)
}
