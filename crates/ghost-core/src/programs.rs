use crate::leftovers;
use crate::models::{short_id, InstalledProgram, UninstallHistoryEntry};
use crate::store::AppDataStore;
use crate::system_tools;
use crate::win32;
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
use winreg::RegKey;

pub fn get_installed_programs(
    store: &AppDataStore,
    include_system_components: bool,
    include_updates: bool,
) -> Vec<InstalledProgram> {
    let settings = store.load_settings();
    let traced_names: HashSet<String> = store
        .load_all_traces()
        .into_iter()
        .map(|t| t.program_name.to_lowercase())
        .collect();

    // Only scan the 3 genuine Windows uninstall roots.
    // HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall is NOT WOW64-redirected on Windows.
    let roots = [
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM", true),
        (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY, "HKLM", false),
        (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_64KEY, "HKCU", true),
    ];

    const SUBPATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for (hive, flags, hive_label, view_is_64) in roots {
        let root = RegKey::predef(hive);
        let Ok(uninstall_key) = root.open_subkey_with_flags(SUBPATH, flags) else {
            continue;
        };

        for sub_name in uninstall_key.enum_keys().flatten() {
            let Ok(sub) = uninstall_key.open_subkey_with_flags(&sub_name, flags) else {
                continue;
            };

            let display_name: String = sub.get_value("DisplayName").unwrap_or_default();
            let display_name = display_name.trim().to_string();
            if display_name.is_empty() {
                continue;
            }

            let full_path = if view_is_64 {
                format!(r"{hive_label}\{SUBPATH}\{sub_name}")
            } else {
                format!(r"{hive_label}\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\{sub_name}")
            };

            if !seen.insert(full_path.to_lowercase()) {
                continue;
            }

            let sys_comp: u32 = sub.get_value("SystemComponent").unwrap_or(0);
            let is_system_component = sys_comp == 1;
            let parent_key: String = sub.get_value("ParentKeyName").unwrap_or_default();
            let release_type: String = sub.get_value("ReleaseType").unwrap_or_default();
            let is_update = !parent_key.trim().is_empty()
                || release_type.to_lowercase().contains("update")
                || release_type.to_lowercase().contains("hotfix")
                || (display_name.starts_with("KB")
                    && display_name[2..].chars().next().is_some_and(|c| c.is_ascii_digit()));

            if is_system_component && !include_system_components {
                continue;
            }
            if is_update && !include_updates {
                continue;
            }

            let uninstall_string: String = sub.get_value::<String, _>("UninstallString").unwrap_or_default().trim().to_string();
            let quiet_uninstall_string: String = sub
                .get_value::<String, _>("QuietUninstallString")
                .unwrap_or_default()
                .trim()
                .to_string();
            if uninstall_string.is_empty()
                && quiet_uninstall_string.is_empty()
                && !include_system_components
            {
                continue;
            }

            let publisher: String = sub.get_value("Publisher").unwrap_or_default();
            let version: String = sub.get_value("DisplayVersion").unwrap_or_default();
            let mut location: String = sub
                .get_value::<String, _>("InstallLocation")
                .unwrap_or_default()
                .trim()
                .trim_matches('"')
                .to_string();
            let display_icon: String = sub.get_value("DisplayIcon").unwrap_or_default();
            let modify_path: String = sub.get_value::<String, _>("ModifyPath").unwrap_or_default().trim().to_string();
            let url_info_about: String = sub
                .get_value::<String, _>("URLInfoAbout")
                .unwrap_or_default()
                .trim()
                .to_string();
            let help_link: String = sub.get_value::<String, _>("HelpLink").unwrap_or_default().trim().to_string();
            let comments: String = sub.get_value::<String, _>("Comments").unwrap_or_default().trim().to_string();
            let estimated_size_kb: u64 = sub
                .get_value::<u32, _>("EstimatedSize")
                .map(u64::from)
                .or_else(|_| sub.get_value::<u64, _>("EstimatedSize"))
                .or_else(|_| {
                    sub.get_value::<String, _>("EstimatedSize").and_then(|s| {
                        s.trim()
                            .parse::<u64>()
                            .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidData))
                    })
                })
                .unwrap_or(0);
            let raw_date: String = sub.get_value("InstallDate").unwrap_or_default();
            let install_date = parse_install_date(&raw_date);

            if location.is_empty() && !display_icon.is_empty() {
                location = extract_folder_from_icon(&display_icon);
            }

            let is_broken_entry = is_entry_broken(&location, &uninstall_string, &quiet_uninstall_string);

            // HKCU is not WOW64-redirected, so infer architecture from paths when possible
            let is_64bit = if hive_label == "HKCU" {
                let loc_l = location.to_ascii_lowercase();
                let unins_l = uninstall_string.to_ascii_lowercase();
                let quiet_l = quiet_uninstall_string.to_ascii_lowercase();
                !(loc_l.contains("program files (x86)")
                    || unins_l.contains("program files (x86)")
                    || quiet_l.contains("program files (x86)"))
            } else {
                view_is_64
            };

            let category = settings
                .custom_program_groups
                .get(&display_name)
                .cloned()
                .unwrap_or_else(|| classify_program(&display_name, &publisher, &location));

            let is_traced = traced_names.contains(&display_name.to_lowercase());

            results.push(InstalledProgram {
                id: sub_name,
                display_name,
                publisher: publisher.trim().to_string(),
                version: version.trim().to_string(),
                install_date,
                install_location: location,
                uninstall_string,
                quiet_uninstall_string,
                display_icon: display_icon.trim().to_string(),
                modify_path,
                url_info_about,
                help_link,
                comments,
                is_broken_entry,
                estimated_size_kb,
                registry_key_path: full_path,
                registry_hive: hive_label.to_string(),
                is_64bit,
                is_system_component,
                is_update,
                category,
                is_traced,
                selected: false,
            });
        }
    }

    let mut results = deduplicate_programs(results);
    results.sort_by_key(|a| a.display_name.to_lowercase());
    results
}

/// Deduplicate installed program entries by `(normalized_display_name, normalized_version)`
/// as well as `(normalized_display_name, normalized_uninstall_command)`, retaining the richer
/// entry (preferring non-empty install_location, non-zero size, non-empty display_icon, x64 over x86)
/// and backfilling any missing optional fields from the collapsed duplicate.
pub fn deduplicate_programs(list: Vec<InstalledProgram>) -> Vec<InstalledProgram> {
    let mut deduped: Vec<InstalledProgram> = Vec::with_capacity(list.len());
    let mut by_name_ver: HashMap<(String, String), usize> = HashMap::new();
    let mut by_name_cmd: HashMap<(String, String), usize> = HashMap::new();

    for prog in list {
        let norm_name = normalize_text(&prog.display_name);
        let norm_ver = normalize_text(&prog.version);
        let norm_cmd = normalize_uninstall_command(&prog);

        let existing_idx = by_name_ver
            .get(&(norm_name.clone(), norm_ver.clone()))
            .copied()
            .or_else(|| {
                if !norm_cmd.is_empty() {
                    by_name_cmd.get(&(norm_name.clone(), norm_cmd.clone())).copied()
                } else {
                    None
                }
            });

        if let Some(idx) = existing_idx {
            let existing = &mut deduped[idx];
            if is_richer_program(&prog, existing) {
                let loser = std::mem::replace(existing, prog);
                merge_program_metadata(existing, &loser);
            } else {
                merge_program_metadata(existing, &prog);
            }
            by_name_ver.entry((norm_name.clone(), norm_ver)).or_insert(idx);
            if !norm_cmd.is_empty() {
                by_name_cmd.entry((norm_name, norm_cmd)).or_insert(idx);
            }
        } else {
            let idx = deduped.len();
            deduped.push(prog);
            by_name_ver.insert((norm_name.clone(), norm_ver), idx);
            if !norm_cmd.is_empty() {
                by_name_cmd.insert((norm_name, norm_cmd), idx);
            }
        }
    }

    deduped
}

fn normalize_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn normalize_uninstall_command(p: &InstalledProgram) -> String {
    let raw = if !p.uninstall_string.trim().is_empty() {
        p.uninstall_string.as_str()
    } else {
        p.quiet_uninstall_string.as_str()
    };
    raw.trim()
        .replace('"', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn program_richness_score(p: &InstalledProgram) -> (u32, u64) {
    let mut score = 0u32;
    if !p.install_location.trim().is_empty() {
        score += 100;
    }
    if p.estimated_size_kb > 0 {
        score += 50;
    }
    if !p.display_icon.trim().is_empty() {
        score += 40;
    }
    if !p.is_broken_entry {
        score += 30;
    }
    if p.is_64bit {
        score += 20;
    }
    if !p.version.trim().is_empty() {
        score += 10;
    }
    if !p.publisher.trim().is_empty() {
        score += 10;
    }
    if !p.uninstall_string.trim().is_empty() {
        score += 10;
    }
    if !p.quiet_uninstall_string.trim().is_empty() {
        score += 5;
    }
    if !p.modify_path.trim().is_empty() {
        score += 3;
    }
    if !p.url_info_about.trim().is_empty() {
        score += 2;
    }
    if !p.help_link.trim().is_empty() {
        score += 1;
    }
    if !p.comments.trim().is_empty() {
        score += 1;
    }
    if p.install_date.is_some() {
        score += 5;
    }
    if p.is_traced {
        score += 5;
    }
    (score, p.estimated_size_kb)
}

fn is_richer_program(candidate: &InstalledProgram, existing: &InstalledProgram) -> bool {
    program_richness_score(candidate) > program_richness_score(existing)
}

fn merge_program_metadata(winner: &mut InstalledProgram, loser: &InstalledProgram) {
    if winner.install_location.trim().is_empty() && !loser.install_location.trim().is_empty() {
        winner.install_location = loser.install_location.clone();
    }
    if winner.estimated_size_kb == 0 && loser.estimated_size_kb > 0 {
        winner.estimated_size_kb = loser.estimated_size_kb;
    }
    if winner.display_icon.trim().is_empty() && !loser.display_icon.trim().is_empty() {
        winner.display_icon = loser.display_icon.clone();
    }
    if winner.modify_path.trim().is_empty() && !loser.modify_path.trim().is_empty() {
        winner.modify_path = loser.modify_path.clone();
    }
    if winner.url_info_about.trim().is_empty() && !loser.url_info_about.trim().is_empty() {
        winner.url_info_about = loser.url_info_about.clone();
    }
    if winner.help_link.trim().is_empty() && !loser.help_link.trim().is_empty() {
        winner.help_link = loser.help_link.clone();
    }
    if winner.comments.trim().is_empty() && !loser.comments.trim().is_empty() {
        winner.comments = loser.comments.clone();
    }
    if winner.publisher.trim().is_empty() && !loser.publisher.trim().is_empty() {
        winner.publisher = loser.publisher.clone();
    }
    if winner.version.trim().is_empty() && !loser.version.trim().is_empty() {
        winner.version = loser.version.clone();
    }
    if winner.install_date.is_none() && loser.install_date.is_some() {
        winner.install_date = loser.install_date.clone();
    }
    if winner.uninstall_string.trim().is_empty() && !loser.uninstall_string.trim().is_empty() {
        winner.uninstall_string = loser.uninstall_string.clone();
    }
    if winner.quiet_uninstall_string.trim().is_empty() && !loser.quiet_uninstall_string.trim().is_empty() {
        winner.quiet_uninstall_string = loser.quiet_uninstall_string.clone();
    }
    winner.is_broken_entry &= loser.is_broken_entry;
    winner.is_traced |= loser.is_traced;
}

/// Detect orphaned/broken Uninstall entries where neither the install folder nor the registered
/// uninstaller binary still exists on disk (never flags Windows/package-manager hosts).
pub fn is_entry_broken(
    install_location: &str,
    uninstall_string: &str,
    quiet_uninstall_string: &str,
) -> bool {
    let is_host_cmd = |raw_cmd: &str| -> bool {
        let (raw_exe, _) = split_command_line(raw_cmd);
        let expanded = win32::expand_env_vars(&raw_exe);
        let leaf = Path::new(&expanded)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&expanded)
            .to_ascii_lowercase();
        matches!(
            leaf.as_str(),
            "msiexec.exe"
                | "msiexec"
                | "winget.exe"
                | "winget"
                | "rundll32.exe"
                | "rundll32"
                | "cmd.exe"
                | "cmd"
                | "powershell.exe"
                | "powershell"
                | "pwsh.exe"
                | "pwsh"
                | "steam.exe"
                | "steam"
        )
    };

    if (!uninstall_string.trim().is_empty() && is_host_cmd(uninstall_string))
        || (!quiet_uninstall_string.trim().is_empty() && is_host_cmd(quiet_uninstall_string))
    {
        return false;
    }

    let loc = win32::expand_env_vars(install_location.trim().trim_matches('"'));
    let (raw_unins_exe, _) = split_command_line(uninstall_string);
    let unins_exe = win32::expand_env_vars(&raw_unins_exe);
    let (raw_quiet_exe, _) = split_command_line(quiet_uninstall_string);
    let quiet_exe = win32::expand_env_vars(&raw_quiet_exe);

    if loc.is_empty() && unins_exe.is_empty() && quiet_exe.is_empty() {
        return false;
    }

    let dir_exists = !loc.is_empty() && Path::new(&loc).is_dir();
    let exe_exists = (!unins_exe.is_empty() && Path::new(&unins_exe).is_file())
        || (!quiet_exe.is_empty() && Path::new(&quiet_exe).is_file());

    !dir_exists && !exe_exists
}

/// Launch the program's registered `ModifyPath` installer/repair wizard (detached so the UI stays responsive).
pub fn run_modify_or_repair(program: &InstalledProgram) -> (bool, String) {
    let raw = program.modify_path.trim();
    if raw.is_empty() {
        return (
            false,
            format!("No Modify/Repair command registered for '{}'.", program.display_name),
        );
    }

    let (raw_exe, args) = split_command_line(raw);
    let exe = win32::expand_env_vars(&raw_exe);
    if exe.is_empty() {
        return (false, "Unable to parse Modify/Repair command.".into());
    }

    let mut cmd = Command::new(&exe);
    if !args.is_empty() {
        cmd.raw_arg(&args);
    }

    match cmd.spawn() {
        Ok(_) => (
            true,
            format!("Launched Modify/Repair for '{}'.", program.display_name),
        ),
        Err(e) => (
            false,
            format!("Failed to launch Modify/Repair '{}': {e}", exe),
        ),
    }
}

fn is_hklm_registry_path(reg_path: &str) -> bool {
    let upper = reg_path.trim().to_ascii_uppercase();
    upper.starts_with(r"HKLM\") || upper.starts_with(r"HKEY_LOCAL_MACHINE\")
}

fn record_removed_entry_history(store: &AppDataStore, program: &InstalledProgram, reg_path: &str, backed_up: bool) {
    store.append_history(UninstallHistoryEntry {
        id: short_id(),
        timestamp_utc: Utc::now(),
        program_name: program.display_name.clone(),
        publisher: program.publisher.clone(),
        action_type: "RemoveRegistryEntry".into(),
        leftovers_removed: 1,
        bytes_freed: 0,
        notes: if backed_up {
            format!("Removed Uninstall registry entry ({reg_path}); .reg backup saved.")
        } else {
            format!("Removed Uninstall registry entry ({reg_path}).")
        },
    });
}

fn elevated_delete_hklm_uninstall_keys(keys: &[&str]) -> Result<(), String> {
    if keys.is_empty() {
        return Ok(());
    }
    let manifest_path = std::env::temp_dir().join(format!("ghost_del_keys_{}.txt", short_id()));
    let content = keys.join("\n");
    std::fs::write(&manifest_path, content)
        .map_err(|e| format!("Could not write elevated delete manifest: {e}"))?;

    let args = format!("--elevated-delete-uninstall-keys \"{}\"", manifest_path.display());
    let res = win32::run_self_elevated_and_wait(&args);
    let _ = std::fs::remove_file(&manifest_path);

    res.map(|_| ())
}

/// Headless elevated worker: deletes ONLY validated direct Uninstall registry entries listed
/// (one per line) in `manifest_path`, removes the manifest file afterward, and returns `0` if
/// every listed entry was deleted (or already absent), or the count of failed/refused lines.
pub fn run_elevated_uninstall_key_delete_manifest(manifest_path: &Path) -> u32 {
    let raw = match std::fs::read_to_string(manifest_path) {
        Ok(content) => content,
        Err(_) => {
            let _ = std::fs::remove_file(manifest_path);
            return 1;
        }
    };

    let mut failures: u32 = 0;
    for line in raw.trim_start_matches('\u{feff}').lines() {
        let key_path = line.trim();
        if key_path.is_empty() {
            continue;
        }
        if !leftovers::is_direct_uninstall_entry(key_path) {
            failures = failures.saturating_add(1);
            continue;
        }
        if !leftovers::registry_key_exists(key_path) {
            continue;
        }
        if !leftovers::delete_registry_key(key_path) || leftovers::registry_key_exists(key_path) {
            failures = failures.saturating_add(1);
        }
    }

    let _ = std::fs::remove_file(manifest_path);
    failures
}

/// Safely remove ONLY a program's direct Uninstall registry key (useful for broken/orphaned entries),
/// automatically exporting a `.reg` safety backup, elevating once via UAC if needed for HKLM keys,
/// and recording an audit history entry upon verified deletion.
pub fn remove_uninstall_entry_only(store: &AppDataStore, program: &InstalledProgram) -> (bool, String) {
    let reg_path = program.registry_key_path.trim();
    if reg_path.is_empty() || !leftovers::is_direct_uninstall_entry(reg_path) {
        return (
            false,
            format!("Refused to delete non-Uninstall or protected registry key: '{reg_path}'."),
        );
    }

    let (backed_up, _, backup_msg) = system_tools::export_registry_backup(
        store,
        reg_path,
        &format!("RemovedEntry_{}", program.display_name),
    );

    let mut deleted = leftovers::delete_registry_key(reg_path) && !leftovers::registry_key_exists(reg_path);
    let mut uac_error: Option<String> = None;

    if !deleted && is_hklm_registry_path(reg_path) && !win32::is_administrator() {
        match elevated_delete_hklm_uninstall_keys(&[reg_path]) {
            Ok(()) => {
                deleted = !leftovers::registry_key_exists(reg_path);
            }
            Err(e) => {
                uac_error = Some(e);
            }
        }
    }

    if !deleted {
        let reason = uac_error
            .unwrap_or_else(|| "Administrator rights may be required.".into());
        return (
            false,
            format!(
                "Could not remove Uninstall entry '{}' ({reason}) {}",
                program.display_name,
                if backed_up { backup_msg } else { String::new() }
            )
            .trim()
            .to_string(),
        );
    }

    record_removed_entry_history(store, program, reg_path, backed_up);

    (
        true,
        format!(
            "Removed Uninstall entry for '{}'{}",
            program.display_name,
            if backed_up {
                " (safety .reg backup saved)."
            } else {
                "."
            }
        ),
    )
}

/// Batch-remove all broken/orphaned Uninstall entries in `programs` (each backed up to `.reg` first),
/// using a single UAC elevation helper for any HKLM keys when running as a Standard User.
pub fn remove_broken_entries_batch(
    store: &AppDataStore,
    programs: &[InstalledProgram],
) -> (usize, usize, String) {
    let broken: Vec<&InstalledProgram> = programs.iter().filter(|p| p.is_broken_entry).collect();
    if broken.is_empty() {
        return (0, 0, "No broken Uninstall entries to clean.".into());
    }

    let mut removed = 0usize;
    let mut failed = 0usize;
    let mut pending_hklm: Vec<(&InstalledProgram, bool)> = Vec::new();

    for prog in broken {
        let reg_path = prog.registry_key_path.trim();
        if reg_path.is_empty() || !leftovers::is_direct_uninstall_entry(reg_path) {
            failed += 1;
            continue;
        }

        let (backed_up, _, _) = system_tools::export_registry_backup(
            store,
            reg_path,
            &format!("RemovedEntry_{}", prog.display_name),
        );

        let deleted = leftovers::delete_registry_key(reg_path) && !leftovers::registry_key_exists(reg_path);
        if deleted {
            record_removed_entry_history(store, prog, reg_path, backed_up);
            removed += 1;
        } else if is_hklm_registry_path(reg_path) && !win32::is_administrator() {
            pending_hklm.push((prog, backed_up));
        } else {
            failed += 1;
        }
    }

    let mut uac_error: Option<String> = None;
    if !pending_hklm.is_empty() {
        let keys: Vec<&str> = pending_hklm
            .iter()
            .map(|(p, _)| p.registry_key_path.trim())
            .collect();
        if let Err(e) = elevated_delete_hklm_uninstall_keys(&keys) {
            uac_error = Some(e);
        }

        for (prog, backed_up) in pending_hklm {
            let reg_path = prog.registry_key_path.trim();
            if !leftovers::registry_key_exists(reg_path) {
                record_removed_entry_history(store, prog, reg_path, backed_up);
                removed += 1;
            } else {
                failed += 1;
            }
        }
    }

    let summary = if failed == 0 {
        format!("Removed {removed} broken Uninstall entry(ies) (safety .reg backups saved).")
    } else if let Some(err) = uac_error {
        format!("Removed {removed} broken Uninstall entry(ies), {failed} failed ({err}).")
    } else {
        format!(
            "Removed {removed} broken Uninstall entry(ies), {failed} failed (Administrator elevation may be required for HKLM keys)."
        )
    };
    (removed, failed, summary)
}

pub fn run_builtin_uninstaller(program: &InstalledProgram, silent: bool) -> (bool, i32, String) {
    let raw = if silent && !program.quiet_uninstall_string.is_empty() {
        program.quiet_uninstall_string.as_str()
    } else if !program.uninstall_string.is_empty() {
        program.uninstall_string.as_str()
    } else {
        program.quiet_uninstall_string.as_str()
    };

    if raw.trim().is_empty() {
        return (
            false,
            -1,
            "No built-in uninstaller registered. Use Forced Uninstall to scan leftovers.".into(),
        );
    }

    let (raw_exe, mut args) = split_command_line(raw);
    let exe = win32::expand_env_vars(&raw_exe);
    if exe.is_empty() {
        return (false, -1, "Unable to parse uninstall command.".into());
    }

    if exe.to_ascii_lowercase().contains("msiexec") {
        args = args.replace("/I", "/X").replace("/i", "/X");
        if silent && !args.to_ascii_lowercase().contains("/qn") {
            args.push_str(" /qn /norestart");
        }
    }

    let mut cmd = Command::new(&exe);
    if !args.is_empty() {
        cmd.raw_arg(&args);
    }

    match cmd.status() {
        Ok(status) => {
            let code = status.code().unwrap_or(-1);
            let ok = matches!(code, 0 | 3010 | 1641);
            let msg = match code {
                0 => "Built-in uninstaller completed successfully.".into(),
                3010 | 1641 => "Uninstaller completed (system restart recommended).".into(),
                1602 => "Uninstaller was canceled by user.".into(),
                c => format!("Uninstaller exited with code {c}."),
            };
            (ok, code, msg)
        }
        Err(e) => (false, -1, format!("Failed to start uninstaller '{exe}': {e}")),
    }
}

pub fn split_command_line(cmd: &str) -> (String, String) {
    let s = cmd.trim();
    if s.is_empty() {
        return (String::new(), String::new());
    }
    if let Some(rest) = s.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (rest[..end].to_string(), rest[end + 1..].trim().to_string());
        }
    }
    // Use to_ascii_lowercase so byte indices map 1-to-1 onto `s` even with non-ASCII UTF-8 paths
    let lower = s.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(rel) = lower[search_from..].find(".exe") {
        let end = search_from + rel + 4;
        let next_is_boundary = s[end..].chars().next().is_none_or(|c| c.is_whitespace() || c == '"');
        if next_is_boundary {
            return (s[..end].trim().to_string(), s[end..].trim().to_string());
        }
        search_from = end;
    }
    if let Some(sp) = s.find(' ') {
        return (s[..sp].to_string(), s[sp + 1..].trim().to_string());
    }
    (s.to_string(), String::new())
}

pub fn export_programs(programs: &[InstalledProgram], format: &str) -> Result<String, String> {
    match format.to_lowercase().as_str() {
        "json" => serde_json::to_string_pretty(programs).map_err(|e| e.to_string()),
        "csv" => {
            let mut out = String::from("DisplayName,Publisher,Version,InstallDate,Size,Arch,Category,InstallLocation\n");
            for p in programs {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{}\n",
                    csv_escape(&p.display_name),
                    csv_escape(&p.publisher),
                    csv_escape(&p.version),
                    csv_escape(p.install_date.as_deref().unwrap_or("—")),
                    csv_escape(&p.size_display()),
                    p.arch_display(),
                    csv_escape(&p.category),
                    csv_escape(&p.install_location),
                ));
            }
            Ok(out)
        }
        "html" => {
            let mut out = String::from(
                "<!DOCTYPE html><html lang='en'><head><meta charset='utf-8'><title>Ghost Uninstaller — Installed Programs</title>\
                 <style>body{background:#090B10;color:#EDF2F7;font-family:Segoe UI,sans-serif;padding:24px;}h1{color:#A78BFA;}\
                 table{width:100%;border-collapse:collapse;background:#131823;}th,td{padding:10px;border-bottom:1px solid #242E42;text-align:left;font-size:13px;}\
                 th{background:#1A2130;color:#38BDF8;}</style></head><body>",
            );
            out.push_str(&format!(
                "<h1>Ghost Uninstaller — Installed Programs ({})</h1><table><thead><tr>\
                 <th>Name</th><th>Publisher</th><th>Version</th><th>Installed</th><th>Size</th><th>Category</th><th>Location</th>\
                 </tr></thead><tbody>",
                programs.len()
            ));
            for p in programs {
                out.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    html_escape(&p.display_name),
                    html_escape(&p.publisher),
                    html_escape(&p.version),
                    html_escape(p.install_date.as_deref().unwrap_or("—")),
                    html_escape(&p.size_display()),
                    html_escape(&p.category),
                    html_escape(&p.install_location),
                ));
            }
            out.push_str("</tbody></table></body></html>");
            Ok(out)
        }
        other => Err(format!("Unsupported export format: {other}")),
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn parse_install_date(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8]));
    }
    if s.len() == 10
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && s.bytes().enumerate().all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return Some(s.to_string());
    }
    None
}

fn extract_folder_from_icon(icon: &str) -> String {
    let cleaned = icon.trim();
    let without_idx = match cleaned.rfind(',') {
        Some(i) if cleaned[i + 1..].trim().parse::<i32>().is_ok() => cleaned[..i].trim().trim_matches('"'),
        _ => cleaned.trim_matches('"'),
    };
    let expanded = win32::expand_env_vars(without_idx);
    let p = Path::new(&expanded);
    if let Some(parent) = p.parent() {
        if parent.is_dir() && !leftovers::is_protected_folder_path(parent, &[]) {
            return parent.to_string_lossy().to_string();
        }
    }
    String::new()
}

pub fn classify_program(name: &str, publisher: &str, location: &str) -> String {
    let c = format!("{name} {publisher} {location}").to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| c.contains(k));
    if has(&["steam", "epic games", "ubisoft", "riot", "ea app", "battle.net", "gog", "minecraft", "roblox", "xbox", "game"]) {
        "Games".into()
    } else if has(&["chrome", "firefox", "edge", "brave", "opera", "vivaldi", "discord", "telegram", "slack", "zoom", "teams", "vpn", "torrent"]) {
        "Internet".into()
    } else if has(&["vlc", "obs", "spotify", "audacity", "blender", "photoshop", "gimp", "ffmpeg", "handbrake", "media", "audio", "video"]) {
        "Multimedia".into()
    } else if has(&["visual studio", "vscode", "python", "node.js", "git", "docker", "rust", "dotnet", ".net", "jetbrains", "sdk", "jdk", "cmake", "llvm", "postman"]) {
        "Development".into()
    } else if has(&["7-zip", "winrar", "notepad++", "everything", "powertoys", "hwinfo", "cpu-z", "gpu-z", "driver", "cleaner", "backup", "utility", "runtime", "redistributable"]) {
        "Utilities".into()
    } else {
        "Other".into()
    }
}
