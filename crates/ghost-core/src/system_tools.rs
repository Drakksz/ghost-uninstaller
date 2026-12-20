use crate::models::{format_bytes, short_id, BackupRecord, HunterTargetInfo, InstalledProgram, WindowsToolItem};
use crate::store::{sanitize_filename, AppDataStore};
use crate::win32::{self, CREATE_NO_WINDOW};
use chrono::{Local, Utc};
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, KEY_WOW64_64KEY, KEY_WRITE};
use winreg::RegKey;

pub fn export_registry_backup(
    store: &AppDataStore,
    registry_key_path: &str,
    description: &str,
) -> (bool, Option<BackupRecord>, String) {
    let safe = sanitize_filename(description);
    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let file_path = store.backups_dir.join(format!("{stamp}_{safe}.reg"));
    let file_str = file_path.to_string_lossy().to_string();

    let out = Command::new("reg.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["export", registry_key_path, &file_str, "/y"])
        .output();

    match out {
        Ok(o) if o.status.success() && file_path.is_file() => {
            let size = fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);
            let rec = BackupRecord {
                id: short_id(),
                created_utc: Utc::now(),
                kind: "RegistryBackup".into(),
                description: description.to_string(),
                file_path: file_str,
                source_key_path: registry_key_path.to_string(),
                size_bytes: size,
            };
            let mut list = store.load_backups();
            list.insert(0, rec.clone());
            store.save_backups(&list);
            (true, Some(rec), format!("Registry backup created ({}).", format_bytes(size)))
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            (false, None, if err.is_empty() { "Registry export failed.".into() } else { err })
        }
        Err(e) => (false, None, format!("Could not invoke reg.exe: {e}")),
    }
}

pub fn restore_registry_backup(record: &BackupRecord) -> (bool, String) {
    if !Path::new(&record.file_path).is_file() {
        return (false, "Backup .reg file no longer exists on disk.".into());
    }
    match Command::new("reg.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["import", &record.file_path])
        .output()
    {
        Ok(o) if o.status.success() => (true, format!("Restored backup '{}'.", record.description)),
        Ok(o) => (false, format!("Restore failed: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => (false, format!("Restore error: {e}")),
    }
}

pub fn delete_backup(store: &AppDataStore, record: &BackupRecord) -> bool {
    let mut list = store.load_backups();
    list.retain(|b| b.id != record.id);
    store.save_backups(&list);
    if !record.file_path.is_empty() && Path::new(&record.file_path).is_file() {
        let _ = fs::remove_file(&record.file_path);
    }
    true
}

pub fn create_restore_point(store: &AppDataStore, description: &str) -> (bool, String) {
    let (ok, msg) = win32::create_system_restore_point(description);
    if ok {
        let mut list = store.load_backups();
        list.insert(
            0,
            BackupRecord {
                id: short_id(),
                created_utc: Utc::now(),
                kind: "SystemRestorePoint".into(),
                description: description.to_string(),
                file_path: String::new(),
                source_key_path: String::new(),
                size_bytes: 0,
            },
        );
        store.save_backups(&list);
    }
    (ok, msg)
}

/// Register/unregister HKCU Explorer right-click context menus (no Admin or COM DLL required).
pub fn set_shell_context_menu(enabled: bool, exe_path: &str) -> (bool, String) {
    const SHRED_KEY: &str = r"Software\Classes\*\shell\GhostUninstallerShred";
    const FORCE_DIR_KEY: &str = r"Software\Classes\Directory\shell\GhostUninstallerForce";
    const TRACE_EXE_KEY: &str = r"Software\Classes\exefile\shell\GhostUninstallerTrace";

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let exe_trimmed = exe_path.trim();
        if exe_trimmed.is_empty() {
            return (false, "Cannot register context menu: executable path is empty.".into());
        }
        let write_verb = |key_path: &str, label: &str, cmd: String| -> Result<(), String> {
            let (k, _) = hkcu.create_subkey_with_flags(key_path, KEY_WRITE).map_err(|e| e.to_string())?;
            k.set_value("", &label).map_err(|e| e.to_string())?;
            let _ = k.set_value("Icon", &exe_trimmed);
            let (cmd_k, _) = k.create_subkey_with_flags("command", KEY_WRITE).map_err(|e| e.to_string())?;
            cmd_k.set_value("", &cmd).map_err(|e| e.to_string())?;
            Ok(())
        };

        if let Err(e) = write_verb(SHRED_KEY, "Shred with Ghost Uninstaller", format!("\"{exe_trimmed}\" --shred \"%1\""))
            .and_then(|_| write_verb(FORCE_DIR_KEY, "Forced Uninstall folder (Ghost Uninstaller)", format!("\"{exe_trimmed}\" --force-uninstall \"%1\"")))
            .and_then(|_| write_verb(TRACE_EXE_KEY, "Install & Trace with Ghost Uninstaller", format!("\"{exe_trimmed}\" --trace \"%1\"")))
        {
            return (false, format!("Context menu registration failed: {e}"));
        }
        (true, "Explorer right-click context menus registered for current user.".into())
    } else {
        let _ = hkcu.delete_subkey_all(SHRED_KEY);
        let _ = hkcu.delete_subkey_all(FORCE_DIR_KEY);
        let _ = hkcu.delete_subkey_all(TRACE_EXE_KEY);
        (true, "Explorer context menus removed.".into())
    }
}

pub fn inspect_hunter_target(programs: &[InstalledProgram]) -> HunterTargetInfo {
    let (hwnd, pid, title, exe_path) = win32::inspect_window_at_cursor();
    let proc_name = Path::new(&exe_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    let matched = if !exe_path.is_empty() {
        let exe_lower = exe_path.to_lowercase();
        let file_name = Path::new(&exe_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        programs
            .iter()
            .find(|p| {
                let loc = p.install_location.trim().trim_end_matches(['\\', '/']).to_lowercase();
                !loc.is_empty() && (exe_lower == loc || exe_lower.starts_with(&format!(r"{loc}\")))
            })
            .or_else(|| {
                if !file_name.is_empty() {
                    programs
                        .iter()
                        .find(|p| p.display_icon.to_lowercase().contains(&file_name))
                } else {
                    None
                }
            })
            .or_else(|| {
                if proc_name.len() >= 4 {
                    let pl = proc_name.to_lowercase();
                    programs.iter().find(|p| p.display_name.to_lowercase().contains(&pl))
                } else {
                    None
                }
            })
            .cloned()
    } else {
        None
    };

    HunterTargetInfo {
        hwnd,
        process_id: pid,
        process_name: proc_name,
        executable_path: exe_path,
        window_title: title,
        matched_program: matched,
    }
}

pub fn windows_tools_catalog() -> Vec<WindowsToolItem> {
    vec![
        WindowsToolItem { id: "restore", name: "System Restore", category: "Recovery", description: "Restore Windows system files & settings to a previous restore point.", command: "rstrui.exe", args: "", icon: "SR", icon_id: "restore" },
        WindowsToolItem { id: "registry", name: "Registry Editor", category: "System", description: "Inspect and manage Windows Registry hives directly.", command: "regedit.exe", args: "", icon: "RG", icon_id: "registry" },
        WindowsToolItem { id: "taskmgr", name: "Task Manager", category: "Diagnostics", description: "Monitor live processes, GPU/CPU load, and startup impact.", command: "taskmgr.exe", args: "", icon: "TM", icon_id: "taskmgr" },
        WindowsToolItem { id: "services", name: "Services", category: "System", description: "Configure Windows background services and startup types.", command: "cmd.exe", args: "/C start services.msc", icon: "SV", icon_id: "services" },
        WindowsToolItem { id: "events", name: "Event Viewer", category: "Diagnostics", description: "Inspect Windows Application, Security, and System event logs.", command: "cmd.exe", args: "/C start eventvwr.msc", icon: "EV", icon_id: "events" },
        WindowsToolItem { id: "resmon", name: "Resource Monitor", category: "Diagnostics", description: "Real-time CPU, disk I/O, network sockets, and locked file handles.", command: "resmon.exe", args: "", icon: "RM", icon_id: "resmon" },
        WindowsToolItem { id: "perfmon", name: "Performance Monitor", category: "Diagnostics", description: "System performance counters and diagnostic traces.", command: "perfmon.exe", args: "", icon: "PM", icon_id: "perfmon" },
        WindowsToolItem { id: "diskclean", name: "Disk Cleanup", category: "Storage", description: "Native Windows temporary & WinSxS cleanup utility.", command: "cleanmgr.exe", args: "", icon: "DC", icon_id: "diskclean" },
        WindowsToolItem { id: "diskmgmt", name: "Disk Management", category: "Storage", description: "Manage partitions, drives, and storage volumes.", command: "cmd.exe", args: "/C start diskmgmt.msc", icon: "DM", icon_id: "diskmgmt" },
        WindowsToolItem { id: "device", name: "Device Manager", category: "Hardware", description: "Inspect hardware devices and installed driver versions.", command: "cmd.exe", args: "/C start devmgmt.msc", icon: "DV", icon_id: "device" },
        WindowsToolItem { id: "sysinfo", name: "System Information", category: "Diagnostics", description: "Complete hardware, BIOS, environment, and OS summary.", command: "msinfo32.exe", args: "", icon: "SI", icon_id: "sysinfo" },
        WindowsToolItem { id: "scheduler", name: "Task Scheduler", category: "System", description: "Audit and manage scheduled background automation tasks.", command: "cmd.exe", args: "/C start taskschd.msc", icon: "TS", icon_id: "scheduler" },
        WindowsToolItem { id: "sysprops", name: "System Properties", category: "System", description: "Environment variables, performance profiles, and System Protection.", command: "cmd.exe", args: "/C start sysdm.cpl", icon: "SP", icon_id: "sysprops" },
        WindowsToolItem { id: "network", name: "Network Connections", category: "Network", description: "Inspect network adapters, VPN interfaces, and DNS configuration.", command: "cmd.exe", args: "/C start ncpa.cpl", icon: "NC", icon_id: "network" },
        WindowsToolItem { id: "firewall", name: "Windows Firewall", category: "Security", description: "Advanced inbound and outbound Windows Defender Firewall rules.", command: "cmd.exe", args: "/C start wf.msc", icon: "FW", icon_id: "firewall" },
        WindowsToolItem { id: "appwiz", name: "Programs & Features", category: "System", description: "Classic Windows Control Panel uninstall applet.", command: "cmd.exe", args: "/C start appwiz.cpl", icon: "PF", icon_id: "appwiz" },
        WindowsToolItem { id: "powershell", name: "PowerShell", category: "Shell", description: "Open Windows PowerShell command-line terminal.", command: "powershell.exe", args: "", icon: ">_", icon_id: "powershell" },
        WindowsToolItem { id: "security", name: "Windows Security", category: "Security", description: "Open Windows Defender Security Center dashboard.", command: "cmd.exe", args: "/C start windowsdefender:", icon: "WS", icon_id: "security" },
    ]
}

pub fn launch_windows_tool(tool: &WindowsToolItem) -> (bool, String) {
    let mut cmd = Command::new(tool.command);
    if tool.command.eq_ignore_ascii_case("cmd.exe") {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if !tool.args.is_empty() {
        cmd.args(tool.args.split_whitespace());
    }
    match cmd.spawn() {
        Ok(_) => (true, format!("Launched {}.", tool.name)),
        Err(e) => (false, format!("Could not launch {}: {e}", tool.name)),
    }
}

pub fn open_in_explorer(path: &str, select_file: bool) {
    if select_file {
        let _ = Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{path}\""))
            .spawn();
    } else {
        let _ = Command::new("explorer.exe").arg(path).spawn();
    }
}

/// Jump directly to a Windows Registry key in `regedit.exe` by updating `LastKey` first.
/// Automatically strips trailing `::value_name` when given a registry value artifact path.
pub fn open_in_regedit(reg_path: &str) -> (bool, String) {
    let key_only = reg_path
        .rsplit_once("::")
        .map(|(k, _)| k)
        .unwrap_or(reg_path);
    let trimmed = key_only.trim().trim_end_matches('\\');
    if trimmed.is_empty() {
        return (false, "Registry path is empty.".into());
    }

    let expanded = if let Some((root, rest)) = trimmed.split_once('\\') {
        let full_hive = match root.to_ascii_uppercase().as_str() {
            "HKLM" | "HKEY_LOCAL_MACHINE" => "HKEY_LOCAL_MACHINE",
            "HKCU" | "HKEY_CURRENT_USER" => "HKEY_CURRENT_USER",
            "HKCR" | "HKEY_CLASSES_ROOT" => "HKEY_CLASSES_ROOT",
            "HKU" | "HKEY_USERS" => "HKEY_USERS",
            _ => root,
        };
        format!(r"{full_hive}\{rest}")
    } else {
        match trimmed.to_ascii_uppercase().as_str() {
            "HKLM" => "HKEY_LOCAL_MACHINE".into(),
            "HKCU" => "HKEY_CURRENT_USER".into(),
            "HKCR" => "HKEY_CLASSES_ROOT".into(),
            "HKU" => "HKEY_USERS".into(),
            _ => trimmed.to_string(),
        }
    };

    const REGEDIT_APPLET_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Regedit";
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey_with_flags(REGEDIT_APPLET_KEY, KEY_WRITE | KEY_WOW64_64KEY) {
        let last_key = format!(r"Computer\{expanded}");
        let _ = key.set_value("LastKey", &last_key);
    }

    if win32::shell_open("regedit.exe") {
        (true, format!("Opened Registry Editor at {expanded}."))
    } else {
        (false, "Could not launch Registry Editor (regedit.exe).".into())
    }
}

/// Strictly validate an external HTTP/HTTPS URL before passing to the Windows shell.
pub fn is_safe_web_url(url: &str) -> bool {
    let trimmed = url.trim();
    let rest = if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    if rest.is_empty() || rest.starts_with('/') {
        return false;
    }
    !trimmed.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '&' | '|' | '^' | '"' | '\'' | '`' | '<' | '>' | ';')
    })
}

/// Safely open an `http://` or `https://` URL in the default browser (blocks shell injection & non-HTTP schemes).
pub fn open_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !is_safe_web_url(trimmed) {
        return false;
    }
    Command::new("cmd.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/C", "start", "", trimmed])
        .spawn()
        .is_ok()
}

/// Percent-encode a search query safely for use in `https://www.google.com/search?q=...`.
pub fn encode_url_query(query: &str) -> String {
    let mut out = String::with_capacity(query.len());
    for byte in query.trim().as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            b' ' => out.push('+'),
            b => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

/// Open a Google web search for `query` in the default browser.
pub fn open_web_search(query: &str) -> bool {
    let encoded = encode_url_query(query);
    if encoded.is_empty() {
        return false;
    }
    open_url(&format!("https://www.google.com/search?q={encoded}"))
}

/// Export up to 32 distinct Windows Registry keys as `.reg` safety backups and return the count backed up.
pub fn export_multiple_registry_backups(store: &AppDataStore, reg_paths: &[String], label: &str) -> usize {
    let mut seen = HashSet::new();
    let mut backed_up = 0usize;

    for raw in reg_paths {
        if backed_up >= 32 {
            break;
        }
        let key_path = raw.trim().trim_end_matches('\\');
        if key_path.is_empty() || !seen.insert(key_path.to_lowercase()) {
            continue;
        }
        let leaf = key_path.rsplit('\\').next().unwrap_or("key");
        let desc = format!("{label}_{:02}_{leaf}", backed_up + 1);
        let (ok, _, _) = export_registry_backup(store, key_path, &desc);
        if ok {
            backed_up += 1;
        }
    }

    backed_up
}
