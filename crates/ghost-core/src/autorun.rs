use crate::leftovers;
use crate::models::{AutorunEntry, AutorunSourceKind, ScheduledTaskEntry};
use crate::programs;
use crate::win32::{self, CREATE_NO_WINDOW};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, KEY_WRITE, REG_BINARY};
use winreg::{RegKey, RegValue};

fn snapshot_running_process_names() -> HashSet<String> {
    let mut names = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return names;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                if end > 0 {
                    let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
                    names.insert(name);
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    names
}

pub fn get_autorun_entries() -> Vec<AutorunEntry> {
    let mut list = Vec::new();
    let running_procs = snapshot_running_process_names();

    read_reg_run(
        HKEY_CURRENT_USER,
        KEY_READ | KEY_WOW64_64KEY,
        "HKCU",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        Some(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
        AutorunSourceKind::RegistryCurrentUserRun,
        &running_procs,
        &mut list,
    );
    read_reg_run(
        HKEY_CURRENT_USER,
        KEY_READ | KEY_WOW64_64KEY,
        "HKCU",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        None,
        AutorunSourceKind::RegistryCurrentUserRunOnce,
        &running_procs,
        &mut list,
    );
    read_reg_run(
        HKEY_LOCAL_MACHINE,
        KEY_READ | KEY_WOW64_64KEY,
        "HKLM",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        Some(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"),
        AutorunSourceKind::RegistryLocalMachineRun,
        &running_procs,
        &mut list,
    );
    read_reg_run(
        HKEY_LOCAL_MACHINE,
        KEY_READ | KEY_WOW64_64KEY,
        "HKLM",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        None,
        AutorunSourceKind::RegistryLocalMachineRunOnce,
        &running_procs,
        &mut list,
    );
    read_reg_run(
        HKEY_LOCAL_MACHINE,
        KEY_READ | KEY_WOW64_32KEY,
        "HKLM",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        Some(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32"),
        AutorunSourceKind::RegistryWow6432Run,
        &running_procs,
        &mut list,
    );

    if let Ok(appdata) = std::env::var("APPDATA") {
        let user_startup = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        read_startup_folder(
            &user_startup,
            AutorunSourceKind::StartupFolderUser,
            "User Startup Folder",
            &running_procs,
            &mut list,
        );
    }
    if let Ok(progdata) = std::env::var("PROGRAMDATA") {
        let common_startup = PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs\StartUp");
        read_startup_folder(
            &common_startup,
            AutorunSourceKind::StartupFolderCommon,
            "Common Startup Folder",
            &running_procs,
            &mut list,
        );
    }

    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

/// Add a new startup entry under `HKCU` or `HKLM` `SOFTWARE\Microsoft\Windows\CurrentVersion\Run`.
pub fn add_autorun_entry(name: &str, command: &str, all_users: bool) -> (bool, String) {
    let clean_name = name.trim();
    let clean_cmd = command.trim();
    if clean_name.is_empty() || clean_name.contains('\0') {
        return (false, "Autorun entry name cannot be empty.".into());
    }
    if clean_cmd.is_empty() || clean_cmd.contains('\0') {
        return (false, "Autorun command cannot be empty.".into());
    }

    let hive = if all_users {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };
    let hive_label = if all_users { "HKLM" } else { "HKCU" };
    const RUN_SUBKEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";

    match RegKey::predef(hive).create_subkey_with_flags(RUN_SUBKEY, KEY_WRITE | KEY_WOW64_64KEY) {
        Ok((key, _)) => match key.set_value(clean_name, &clean_cmd) {
            Ok(()) => (true, format!("Added autorun entry '{clean_name}' to {hive_label}\\...\\Run.")),
            Err(e) => (false, format!("Failed to save autorun entry: {e}")),
        },
        Err(e) => (
            false,
            format!("Access denied opening {hive_label}\\...\\Run (Admin required for HKLM): {e}"),
        ),
    }
}

/// Enumerate non-Microsoft Windows Scheduled Tasks via PowerShell (`CREATE_NO_WINDOW`).
pub fn get_scheduled_tasks() -> Vec<ScheduledTaskEntry> {
    const SCRIPT: &str = r#"[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\Microsoft\*' } | ForEach-Object { $act = ($_.Actions | Select-Object -First 1); $actStr = if ($act -and $act.Execute) { "$($act.Execute) $($act.Arguments)".Trim() } else { '' }; $trig = ($_.Triggers | ForEach-Object { $_.CimClass.CimClassName -replace '^MSFT_Task','' -replace 'Trigger$','' } | Select-Object -Unique) -join ', '; [PSCustomObject]@{ TaskName = [string]$_.TaskName; TaskPath = [string]$_.TaskPath; State = [string]$_.State; TriggerSummary = if ($trig) { $trig } else { 'Manual' }; Author = [string]$_.Author; Action = $actStr; Enabled = ($_.State -ne 'Disabled') } } | ConvertTo-Json -Compress"#;

    let Ok(out) = Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SCRIPT])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return Vec::new();
    };

    let items: Vec<&Value> = match &val {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(_) => vec![&val],
        _ => return Vec::new(),
    };

    let mut tasks = Vec::new();
    for el in items {
        let str_field = |k: &str| {
            el.get(k)
                .map(|v| match v {
                    Value::String(s) => s.trim().to_string(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                })
                .unwrap_or_default()
        };
        let task_name = str_field("TaskName");
        let task_path = str_field("TaskPath");
        if task_name.is_empty() || is_protected_task_path(&task_path, &task_name) {
            continue;
        }
        let status = str_field("State");
        let is_enabled = el
            .get("Enabled")
            .and_then(Value::as_bool)
            .unwrap_or(!status.eq_ignore_ascii_case("Disabled"));

        tasks.push(ScheduledTaskEntry {
            task_name,
            task_path,
            status,
            trigger_summary: str_field("TriggerSummary"),
            author: str_field("Author"),
            action: str_field("Action"),
            is_enabled,
        });
    }

    tasks.sort_by_key(|t| (t.task_name.to_lowercase(), t.task_path.to_lowercase()));
    tasks
}

fn format_full_task_name(task_path: &str, task_name: &str) -> String {
    let clean_path = task_path.trim().replace('/', "\\");
    let clean_name = task_name.trim().replace('/', "\\");
    let prefix = if clean_path.is_empty() || clean_path == "\\" {
        "\\".to_string()
    } else {
        let mut p = if clean_path.starts_with('\\') {
            clean_path
        } else {
            format!("\\{clean_path}")
        };
        if !p.ends_with('\\') {
            p.push('\\');
        }
        p
    };
    format!("{prefix}{}", clean_name.trim_start_matches('\\'))
}

fn is_protected_task_path(task_path: &str, task_name: &str) -> bool {
    let trimmed_name = task_name.trim();
    if trimmed_name.is_empty()
        || trimmed_name.contains(['"', '\r', '\n', '\0'])
        || task_path.contains(['"', '\r', '\n', '\0'])
        || trimmed_name.contains("..")
        || task_path.contains("..")
    {
        return true;
    }
    let full = format_full_task_name(task_path, trimmed_name).to_ascii_lowercase();
    full == r"\microsoft" || full.starts_with(r"\microsoft\")
}

/// Enable or disable a non-Microsoft Windows Scheduled Task via `schtasks.exe`.
pub fn set_scheduled_task_enabled(task_path: &str, task_name: &str, enable: bool) -> (bool, String) {
    if is_protected_task_path(task_path, task_name) {
        return (
            false,
            "Refused: Microsoft system scheduled tasks are protected.".into(),
        );
    }
    let full = format_full_task_name(task_path, task_name);
    let flag = if enable { "/ENABLE" } else { "/DISABLE" };
    match Command::new("schtasks.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Change", "/TN", &full, flag])
        .output()
    {
        Ok(out) if out.status.success() => (
            true,
            format!(
                "Scheduled task '{}' {}.",
                task_name.trim(),
                if enable { "enabled" } else { "disabled" }
            ),
        ),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = if err.is_empty() {
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            } else {
                err
            };
            (
                false,
                if msg.is_empty() {
                    "Failed to update scheduled task (Administrator rights may be required).".into()
                } else {
                    msg
                },
            )
        }
        Err(e) => (false, format!("Could not invoke schtasks.exe: {e}")),
    }
}

/// Delete a non-Microsoft Windows Scheduled Task via `schtasks.exe`.
pub fn delete_scheduled_task(task_path: &str, task_name: &str) -> (bool, String) {
    if is_protected_task_path(task_path, task_name) {
        return (
            false,
            "Refused: Microsoft system scheduled tasks are protected.".into(),
        );
    }
    let full = format_full_task_name(task_path, task_name);
    match Command::new("schtasks.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Delete", "/TN", &full, "/F"])
        .output()
    {
        Ok(out) if out.status.success() => (
            true,
            format!("Deleted scheduled task '{}'.", task_name.trim()),
        ),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let msg = if err.is_empty() {
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            } else {
                err
            };
            (
                false,
                if msg.is_empty() {
                    "Failed to delete scheduled task (Administrator rights may be required).".into()
                } else {
                    msg
                },
            )
        }
        Err(e) => (false, format!("Could not invoke schtasks.exe: {e}")),
    }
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

#[allow(clippy::too_many_arguments)]
fn read_reg_run(
    hive: winreg::HKEY,
    flags: u32,
    label: &str,
    sub_path: &str,
    approved_path: Option<&str>,
    kind: AutorunSourceKind,
    running_procs: &HashSet<String>,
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
        let exe_fname = Path::new(&exe)
            .file_name()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let is_running = !exe_fname.is_empty() && running_procs.contains(&exe_fname);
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
            is_running,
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

fn read_startup_folder(
    folder: &Path,
    kind: AutorunSourceKind,
    label: &str,
    running_procs: &HashSet<String>,
    out: &mut Vec<AutorunEntry>,
) {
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
        let stem_exe = Path::new(&clean)
            .file_stem()
            .map(|s| format!("{}.exe", s.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        let is_running = running_procs.contains(&clean.to_lowercase())
            || (!stem_exe.is_empty() && running_procs.contains(&stem_exe));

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
            is_running,
        });
    }
}
