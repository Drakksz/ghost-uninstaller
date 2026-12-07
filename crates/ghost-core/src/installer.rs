use crate::system_tools;
use crate::win32::CREATE_NO_WINDOW;
use chrono::Local;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, KEY_WRITE};
use winreg::RegKey;

const UNINSTALL_SUBKEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\GhostUninstaller";

/// Return the default Windows installation folder for Ghost Uninstaller.
/// - `all_users = true`  -> `%ProgramFiles%\Ghost Uninstaller`
/// - `all_users = false` -> `%LocalAppData%\Programs\Ghost Uninstaller`
pub fn default_install_dir(all_users: bool) -> PathBuf {
    if all_users {
        let pf = std::env::var("ProgramFiles")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| r"C:\Program Files".into());
        PathBuf::from(pf).join("Ghost Uninstaller")
    } else {
        let local = std::env::var("LOCALAPPDATA")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| r"C:\Users\Public".into());
        PathBuf::from(local).join("Programs").join("Ghost Uninstaller")
    }
}

/// Create a genuine Windows `.lnk` shell shortcut via PowerShell `WScript.Shell` (no console flash).
pub fn create_shortcut(
    lnk_path: &Path,
    target_exe: &Path,
    working_dir: &Path,
    description: &str,
) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create shortcut folder '{}': {e}", parent.display()))?;
    }

    let esc = |s: &str| s.replace('\'', "''");
    let lnk = esc(&lnk_path.to_string_lossy());
    let target = esc(&target_exe.to_string_lossy());
    let workdir = esc(&working_dir.to_string_lossy());
    let desc = esc(description);

    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{lnk}'); \
         $s.TargetPath = '{target}'; \
         $s.WorkingDirectory = '{workdir}'; \
         $s.Description = '{desc}'; \
         $s.IconLocation = '{target},0'; \
         $s.Save();"
    );

    let out = Command::new("powershell.exe")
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
        .map_err(|e| format!("Failed to invoke PowerShell to create shortcut: {e}"))?;

    if !out.status.success() || !lnk_path.is_file() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Shortcut creation failed for '{}'.", lnk_path.display())
        } else {
            format!("Shortcut creation failed: {stderr}")
        });
    }

    Ok(())
}

/// Register Ghost Uninstaller in Windows Add/Remove Programs (`HKLM` if `all_users`, else `HKCU`).
pub fn register_installed_app(
    install_dir: &Path,
    exe_path: &Path,
    version: &str,
    all_users: bool,
) -> Result<(), String> {
    let hive = if all_users {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };

    let (key, _) = RegKey::predef(hive)
        .create_subkey_with_flags(UNINSTALL_SUBKEY, KEY_WRITE | KEY_WOW64_64KEY)
        .map_err(|e| format!("Failed to open Uninstall registry key (Admin required for All Users): {e}"))?;

    let exe_str = exe_path.to_string_lossy().to_string();
    let dir_str = install_dir.to_string_lossy().to_string();
    let display_icon = format!("{exe_str},0");
    let uninstall_cmd = format!("\"{exe_str}\" --uninstall-self");
    let install_date = Local::now().format("%Y%m%d").to_string();
    let estimated_size_kb: u32 = fs::metadata(exe_path)
        .map(|m| (m.len() / 1024).clamp(1, u32::MAX as u64) as u32)
        .unwrap_or(2048);

    key.set_value("DisplayName", &"Ghost Uninstaller")
        .map_err(|e| format!("Failed writing DisplayName: {e}"))?;
    key.set_value("DisplayIcon", &display_icon)
        .map_err(|e| format!("Failed writing DisplayIcon: {e}"))?;
    key.set_value("DisplayVersion", &version.trim())
        .map_err(|e| format!("Failed writing DisplayVersion: {e}"))?;
    key.set_value("Publisher", &"Drakksz")
        .map_err(|e| format!("Failed writing Publisher: {e}"))?;
    key.set_value("URLInfoAbout", &"https://github.com/Drakksz/ghost-uninstaller")
        .map_err(|e| format!("Failed writing URLInfoAbout: {e}"))?;
    key.set_value("HelpLink", &"https://github.com/Drakksz/ghost-uninstaller/issues")
        .map_err(|e| format!("Failed writing HelpLink: {e}"))?;
    key.set_value("InstallLocation", &dir_str)
        .map_err(|e| format!("Failed writing InstallLocation: {e}"))?;
    key.set_value("InstallDate", &install_date)
        .map_err(|e| format!("Failed writing InstallDate: {e}"))?;
    key.set_value("EstimatedSize", &estimated_size_kb)
        .map_err(|e| format!("Failed writing EstimatedSize: {e}"))?;
    key.set_value("NoModify", &1u32)
        .map_err(|e| format!("Failed writing NoModify: {e}"))?;
    key.set_value("NoRepair", &1u32)
        .map_err(|e| format!("Failed writing NoRepair: {e}"))?;
    key.set_value("UninstallString", &uninstall_cmd)
        .map_err(|e| format!("Failed writing UninstallString: {e}"))?;
    let _ = key.set_value("QuietUninstallString", &uninstall_cmd);

    Ok(())
}

fn is_safe_self_uninstall_dir(dir: &Path) -> bool {
    let Some(leaf) = dir.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if !leaf.eq_ignore_ascii_case("Ghost Uninstaller") {
        return false;
    }

    let norm = dir.to_string_lossy().replace('/', "\\");
    if norm.len() <= 3
        || norm.contains(['"', '&', '|', '^', '\r', '\n', '\0'])
    {
        return false;
    }

    let lower = norm.to_lowercase();
    let win_dir = std::env::var("WINDIR")
        .unwrap_or_else(|_| r"C:\Windows".into())
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase();
    if lower == win_dir || lower.starts_with(&format!(r"{win_dir}\")) {
        return false;
    }
    if lower.contains(r"\target\release") || lower.contains(r"\target\debug") {
        return false;
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        let desktop = PathBuf::from(up)
            .join("Desktop")
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        if lower == desktop {
            return false;
        }
    }

    true
}

/// Cleanly uninstall Ghost Uninstaller itself: removes shortcuts, Explorer context menus,
/// Add/Remove Programs entries, and schedules detached removal of the `Ghost Uninstaller` install folder.
pub fn uninstall_self() -> Result<String, String> {
    // 1. Remove Desktop shortcuts (per-user & public if accessible)
    for var in ["USERPROFILE", "PUBLIC"] {
        if let Ok(base) = std::env::var(var) {
            if !base.trim().is_empty() {
                let lnk = PathBuf::from(base).join("Desktop").join("Ghost Uninstaller.lnk");
                if lnk.is_file() {
                    let _ = fs::remove_file(&lnk);
                }
            }
        }
    }

    // 2. Remove Start Menu shortcut folders (per-user & common if accessible)
    for var in ["APPDATA", "PROGRAMDATA"] {
        if let Ok(base) = std::env::var(var) {
            if !base.trim().is_empty() {
                let sm_dir = PathBuf::from(base)
                    .join(r"Microsoft\Windows\Start Menu\Programs\Ghost Uninstaller");
                if sm_dir.is_dir() {
                    let _ = fs::remove_dir_all(&sm_dir);
                }
            }
        }
    }

    // 3. Remove Explorer right-click context menu entries
    let _ = system_tools::set_shell_context_menu(false, "");

    // 4. Remove Add/Remove Programs entries from HKCU and HKLM (if accessible)
    const UNINSTALL_PARENT: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Ok(parent) =
            RegKey::predef(hive).open_subkey_with_flags(UNINSTALL_PARENT, KEY_WRITE | KEY_WOW64_64KEY)
        {
            let _ = parent.delete_subkey_all("GhostUninstaller");
        }
    }

    // 5. Schedule detached self-folder cleanup ONLY when running inside a dedicated `Ghost Uninstaller` folder
    let mut scheduled_dir_cleanup = false;
    if let Ok(exe) = std::env::current_exe() {
        if let Some(install_dir) = exe.parent() {
            if is_safe_self_uninstall_dir(install_dir) {
                let dir_str = install_dir.to_string_lossy().replace('/', "\\");
                let _ = Command::new("cmd.exe")
                    .creation_flags(CREATE_NO_WINDOW)
                    .raw_arg(format!(
                        "/C ping 127.0.0.1 -n 3 >NUL & rmdir /S /Q \"{dir_str}\""
                    ))
                    .spawn();
                scheduled_dir_cleanup = true;
            }
        }
    }

    if scheduled_dir_cleanup {
        Ok("Ghost Uninstaller uninstalled cleanly; installation folder removal scheduled.".into())
    } else {
        Ok("Ghost Uninstaller shortcuts, context menus, and registry entries removed.".into())
    }
}
