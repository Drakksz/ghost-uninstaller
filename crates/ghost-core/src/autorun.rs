use crate::leftovers;
use crate::models::{AutorunEntry, AutorunSourceKind};
use crate::programs;
use crate::win32;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, KEY_WRITE, REG_BINARY};
use winreg::{RegKey, RegValue};

pub fn get_autorun_entries() -> Vec<AutorunEntry> {
    let mut list = Vec::new();

    read_reg_run(
        HKEY_CURRENT_USER,
        KEY_READ | KEY_WOW64_64KEY,
        "HKCU",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        Some(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
        AutorunSourceKind::RegistryCurrentUserRun,
        &mut list,
    );
    read_reg_run(
        HKEY_CURRENT_USER,
        KEY_READ | KEY_WOW64_64KEY,
        "HKCU",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        None,
        AutorunSourceKind::RegistryCurrentUserRunOnce,
        &mut list,
    );
    read_reg_run(
        HKEY_LOCAL_MACHINE,
        KEY_READ | KEY_WOW64_64KEY,
        "HKLM",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        Some(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
        AutorunSourceKind::RegistryLocalMachineRun,
        &mut list,
    );
    read_reg_run(
        HKEY_LOCAL_MACHINE,
        KEY_READ | KEY_WOW64_64KEY,
        "HKLM",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        None,
        AutorunSourceKind::RegistryLocalMachineRunOnce,
        &mut list,
    );
    read_reg_run(
        HKEY_LOCAL_MACHINE,
        KEY_READ | KEY_WOW64_32KEY,
        "HKLM",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        Some(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32"),
        AutorunSourceKind::RegistryWow6432Run,
        &mut list,
    );

    if let Ok(appdata) = std::env::var("APPDATA") {
        let user_startup = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        read_startup_folder(&user_startup, AutorunSourceKind::StartupFolderUser, "User Startup Folder", &mut list);
    }
    if let Ok(progdata) = std::env::var("PROGRAMDATA") {
        let common_startup = PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs\StartUp");
        read_startup_folder(&common_startup, AutorunSourceKind::StartupFolderCommon, "Common Startup Folder", &mut list);
    }

    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

pub fn set_entry_enabled(entry: &mut AutorunEntry, enabled: bool) -> (bool, String) {
    match entry.source_kind {
        AutorunSourceKind::StartupFolderUser | AutorunSourceKind::StartupFolderCommon => {
            if entry.startup_file_path.is_empty() {
                return (false, "Missing startup file path.".into());
            }
            let current = entry.startup_file_path.clone();
            let has_disabled_suffix = current.len() >= 9 && current[current.len() - 9..].eq_ignore_ascii_case(".disabled");
            let target = if enabled {
                if has_disabled_suffix {
                    current[..current.len() - 9].to_string()
                } else {
                    current.clone()
                }
            } else if has_disabled_suffix {
                current.clone()
            } else {
                format!("{current}.disabled")
            };
            if current != target {
                if let Err(e) = fs::rename(&current, &target) {
                    return (false, format!("Failed to rename startup item: {e}"));
                }
                entry.startup_file_path = target.clone();
                entry.command = target.clone();
                entry.executable_path = target;
            }
            entry.is_enabled = enabled;
            (true, format!("'{}' {}.", entry.name, if enabled { "enabled" } else { "disabled" }))
        }
        AutorunSourceKind::RegistryCurrentUserRun
        | AutorunSourceKind::RegistryLocalMachineRun
        | AutorunSourceKind::RegistryWow6432Run => {
            let (hive, approved_sub) = match entry.source_kind {
                AutorunSourceKind::RegistryCurrentUserRun => (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
                AutorunSourceKind::RegistryLocalMachineRun => (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
                _ => (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32"),
            };
            match RegKey::predef(hive).create_subkey_with_flags(approved_sub, KEY_WRITE | KEY_WOW64_64KEY) {
                Ok((key, _)) => {
                    let mut bytes = [0u8; 12];
                    bytes[0] = if enabled { 0x02 } else { 0x03 };
                    let val = RegValue {
                        vtype: REG_BINARY,
                        bytes: bytes.to_vec(),
                    };
                    if let Err(e) = key.set_raw_value(&entry.value_name, &val) {
                        return (false, format!("Failed to update StartupApproved (Admin required for HKLM): {e}"));
                    }
                    entry.is_enabled = enabled;
                    (true, format!("'{}' {} via StartupApproved.", entry.name, if enabled { "enabled" } else { "disabled" }))
                }
                Err(e) => (false, format!("Access denied updating startup state (try Administrator mode): {e}")),
            }
        }
        _ => (false, "RunOnce entries cannot be toggled; delete the entry instead.".into()),
    }
}

pub fn delete_entry(entry: &AutorunEntry) -> (bool, String) {
    match entry.source_kind {
        AutorunSourceKind::StartupFolderUser | AutorunSourceKind::StartupFolderCommon => {
            let p = Path::new(&entry.startup_file_path);
            if p.exists() && !leftovers::try_delete_path(p, false, true) {
                return (false, format!("Failed to remove startup file '{}'.", entry.startup_file_path));
            }
            (true, format!("Removed startup shortcut '{}'.", entry.name))
        }
        _ => {
            let hive = if entry.registry_hive.eq_ignore_ascii_case("HKLM") {
                HKEY_LOCAL_MACHINE
            } else {
                HKEY_CURRENT_USER
            };
            let flags = if entry.source_kind == AutorunSourceKind::RegistryWow6432Run {
                KEY_WRITE | KEY_WOW64_32KEY
            } else {
                KEY_WRITE | KEY_WOW64_64KEY
            };
            match RegKey::predef(hive).open_subkey_with_flags(&entry.key_path, flags) {
                Ok(key) => match key.delete_value(&entry.value_name) {
                    Ok(()) => (true, format!("Removed autorun entry '{}'.", entry.name)),
                    Err(e) => (false, format!("Failed to delete value: {e}")),
                },
                Err(e) => (false, format!("Access denied (try Administrator mode): {e}")),
            }
        }
    }
}

/// Disable all currently enabled Windows autorun entries matching `exe_path` (full path or filename stem).
pub fn disable_by_executable(exe_path: &str) -> (bool, String) {
    let target_norm = win32::expand_env_vars(exe_path.trim().trim_matches('"'))
        .replace('/', "\\")
        .to_lowercase();
    if target_norm.is_empty() {
        return (false, "No executable path provided.".into());
    }

    let target_stem = Path::new(&target_norm)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let label = Path::new(&target_norm)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| target_norm.clone());

    let mut entries = get_autorun_entries();
    let mut matched = 0usize;
    let mut disabled = 0usize;
    let mut first_error: Option<String> = None;

    for entry in &mut entries {
        if !entry.is_enabled {
            continue;
        }
        let entry_exe = entry.executable_path.trim().replace('/', "\\").to_lowercase();
        let entry_cmd = entry.command.to_lowercase();
        let entry_stem = Path::new(&entry_exe)
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let entry_name_stem = Path::new(&entry.name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_else(|| entry.name.to_lowercase());

        let is_match = (!entry_exe.is_empty() && entry_exe == target_norm)
            || entry_cmd.contains(&target_norm)
            || (target_stem.len() >= 3 && (entry_stem == target_stem || entry_name_stem == target_stem));

        if is_match {
            matched += 1;
            let (ok, msg) = set_entry_enabled(entry, false);
            if ok {
                disabled += 1;
            } else if first_error.is_none() {
                first_error = Some(msg);
            }
        }
    }

    if matched == 0 {
        return (false, format!("No enabled autorun entries matched '{label}'."));
    }
    if disabled == matched {
        (true, format!("Disabled {disabled} autorun entry(ies) for '{label}'."))
    } else if disabled > 0 {
        (
            true,
            format!(
                "Disabled {disabled}/{matched} autorun entry(ies) for '{label}' ({}).",
                first_error.unwrap_or_else(|| "some required Administrator rights".into())
            ),
        )
    } else {
        (
            false,
            first_error.unwrap_or_else(|| format!("Failed to disable autorun entries for '{label}'.")),
        )
    }
}

fn read_reg_run(
    hive: winreg::HKEY,
    flags: u32,
    label: &str,
    sub_path: &str,
    approved_path: Option<&str>,
    kind: AutorunSourceKind,
    out: &mut Vec<AutorunEntry>,
) {
    let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(sub_path, flags) else {
        return;
    };
    let disabled = read_disabled_names(hive, approved_path);

    for (val_name, _val_res) in key.enum_values().flatten() {
        let cmd = key.get_value::<String, _>(&val_name).unwrap_or_default();
        let cmd = cmd.trim().to_string();
        if cmd.is_empty() {
            continue;
        }
        let (raw_exe, _) = programs::split_command_line(&cmd);
        let exe = win32::expand_env_vars(&raw_exe);
        let exists = !exe.is_empty() && Path::new(&exe).exists();
        let display_loc = if kind == AutorunSourceKind::RegistryWow6432Run {
            format!(r"{label}\WOW6432Node\...\Run")
        } else {
            let leaf = sub_path.rsplit('\\').next().unwrap_or("Run");
            format!(r"{label}\...\{leaf}")
        };

        out.push(AutorunEntry {
            name: val_name.clone(),
            command: cmd,
            executable_path: exe,
            location_display: display_loc,
            registry_hive: label.to_string(),
            key_path: sub_path.to_string(),
            value_name: val_name.clone(),
            startup_file_path: String::new(),
            source_kind: kind,
            is_enabled: !disabled.contains(&val_name.to_lowercase()),
            file_exists: exists,
        });
    }
}

fn read_disabled_names(hive: winreg::HKEY, approved_path: Option<&str>) -> HashSet<String> {
    let mut set = HashSet::new();
    let Some(path) = approved_path else { return set };
    if let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_READ | KEY_WOW64_64KEY) {
        for (name, val) in key.enum_values().flatten() {
            if let Some(&first) = val.bytes.first() {
                if (first & 0x01) == 1 {
                    set.insert(name.to_lowercase());
                }
            }
        }
    }
    set
}

fn read_startup_folder(folder: &Path, kind: AutorunSourceKind, label: &str, out: &mut Vec<AutorunEntry>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let fname = e.file_name().to_string_lossy().to_string();
        if fname.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let disabled = fname.len() >= 9 && fname[fname.len() - 9..].eq_ignore_ascii_case(".disabled");
        let clean = if disabled {
            fname[..fname.len() - 9].to_string()
        } else {
            fname
        };
        let pstr = p.to_string_lossy().to_string();
        out.push(AutorunEntry {
            name: clean,
            command: pstr.clone(),
            executable_path: pstr.clone(),
            location_display: label.to_string(),
            registry_hive: String::new(),
            key_path: String::new(),
            value_name: String::new(),
            startup_file_path: pstr,
            source_kind: kind,
            is_enabled: !disabled,
            file_exists: true,
        });
    }
}
