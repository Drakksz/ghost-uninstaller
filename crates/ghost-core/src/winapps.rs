use crate::leftovers;
use crate::models::WindowsAppPackage;
use crate::win32::{self, CREATE_NO_WINDOW};
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

pub fn get_windows_apps(include_frameworks: bool, include_non_removable: bool) -> Vec<WindowsAppPackage> {
    const SCRIPT: &str = "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-AppxPackage | Select-Object Name,PackageFullName,PackageFamilyName,Publisher,Version,Architecture,InstallLocation,IsFramework,NonRemovable,SignatureKind | ConvertTo-Json -Compress";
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
    let Ok(val) = serde_json::from_str::<Value>(text.trim()) else {
        return Vec::new();
    };

    let items: Vec<&Value> = match &val {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(_) => vec![&val],
        _ => return Vec::new(),
    };

    let mut list = Vec::new();
    for el in items {
        let is_framework = el.get("IsFramework").and_then(Value::as_bool).unwrap_or(false);
        let non_removable = el.get("NonRemovable").and_then(Value::as_bool).unwrap_or(false);
        if is_framework && !include_frameworks {
            continue;
        }
        if non_removable && !include_non_removable {
            continue;
        }

        let str_field = |k: &str| {
            el.get(k)
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                })
                .unwrap_or_default()
        };

        let raw_pub = str_field("Publisher");
        let publisher = clean_publisher(&raw_pub);

        list.push(WindowsAppPackage {
            name: str_field("Name"),
            package_full_name: str_field("PackageFullName"),
            package_family_name: str_field("PackageFamilyName"),
            publisher,
            version: str_field("Version"),
            architecture: str_field("Architecture"),
            install_location: str_field("InstallLocation"),
            is_framework,
            non_removable,
            signature_kind: str_field("SignatureKind"),
            selected: false,
        });
    }

    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

pub fn remove_windows_app(app: &WindowsAppPackage, remove_app_data: bool) -> (bool, String) {
    if app.non_removable {
        return (false, format!("'{}' is marked NonRemovable by Windows.", app.name));
    }

    let escaped = app.package_full_name.replace('\'', "''");
    let script = format!("Remove-AppxPackage -Package '{escaped}' -ErrorAction Stop");
    let Ok(out) = Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .output()
    else {
        return (false, "Failed to invoke PowerShell.".into());
    };

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return (
            false,
            if err.is_empty() {
                "Failed to remove Windows App.".into()
            } else {
                err
            },
        );
    }

    if remove_app_data
        && !app.package_family_name.is_empty()
        && !app.package_family_name.contains(['\\', '/'])
        && !app.package_family_name.contains("..")
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let pkg_dir = PathBuf::from(local).join("Packages").join(&app.package_family_name);
            if pkg_dir.is_dir() && !leftovers::is_protected_folder_path(&pkg_dir, &[]) {
                let _ = leftovers::try_delete_path(&pkg_dir, true, true);
            }
        }
    }

    (true, format!("Removed Windows App '{}'.", app.name))
}

/// Reset a Windows Store / UWP app to its default state via `Reset-AppxPackage` (no console flash).
pub fn reset_windows_app(app: &WindowsAppPackage) -> (bool, String) {
    let pkg = app.package_full_name.trim();
    if pkg.is_empty() {
        return (false, "PackageFullName is empty.".into());
    }
    let escaped = pkg.replace('\'', "''");
    let script = format!("Reset-AppxPackage -Package '{escaped}' -ErrorAction Stop");
    let Ok(out) = Command::new("powershell.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .output()
    else {
        return (false, "Failed to invoke PowerShell.".into());
    };

    if out.status.success() {
        (true, format!("Reset Windows App '{}' to factory defaults.", app.name))
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        (
            false,
            if err.is_empty() {
                format!("Failed to reset Windows App '{}'.", app.name)
            } else {
                err
            },
        )
    }
}

/// Clear and reset the Microsoft Store cache using `wsreset.exe`.
pub fn reset_microsoft_store() -> (bool, String) {
    match Command::new("wsreset.exe").spawn() {
        Ok(_) => (true, "Launched Microsoft Store cache reset (wsreset.exe).".into()),
        Err(e) => (false, format!("Could not launch wsreset.exe: {e}")),
    }
}

/// Open a Windows App's product page in Microsoft Store via `ms-windows-store://pdp/?PFN=<pfn>`.
pub fn open_in_microsoft_store(app: &WindowsAppPackage) -> bool {
    let pfn = app.package_family_name.trim();
    if pfn.is_empty()
        || !pfn
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return false;
    }
    win32::shell_open(&format!("ms-windows-store://pdp/?PFN={pfn}"))
}

/// Sequentially remove a batch of Windows Apps and return `(ok_count, fail_count, summary)`.
pub fn remove_windows_apps_batch(apps: &[WindowsAppPackage], delete_data: bool) -> (usize, usize, String) {
    let mut ok_count = 0usize;
    let mut fail_count = 0usize;
    let mut first_error: Option<String> = None;

    for app in apps {
        let (ok, msg) = remove_windows_app(app, delete_data);
        if ok {
            ok_count += 1;
        } else {
            fail_count += 1;
            if first_error.is_none() {
                first_error = Some(msg);
            }
        }
    }

    let summary = if fail_count == 0 {
        format!("Removed {ok_count} Windows App(s).")
    } else {
        format!(
            "Removed {ok_count} Windows App(s), {fail_count} failed ({}).",
            first_error.unwrap_or_else(|| "see logs".into())
        )
    };
    (ok_count, fail_count, summary)
}

fn clean_publisher(raw: &str) -> String {
    if raw.len() >= 3 && raw[..3].eq_ignore_ascii_case("cn=") {
        let rest = &raw[3..];
        match rest.find(',') {
            Some(i) => rest[..i].trim().to_string(),
            None => rest.trim().to_string(),
        }
    } else {
        raw.to_string()
    }
}
