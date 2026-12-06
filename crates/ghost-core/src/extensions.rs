use crate::leftovers;
use crate::models::{BrowserExtension, OperationResult};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub fn scan_all_extensions() -> Vec<BrowserExtension> {
    let mut results = Vec::new();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let roaming = std::env::var("APPDATA").unwrap_or_default();

    let chromium = [
        ("Google Chrome", PathBuf::from(&local).join(r"Google\Chrome\User Data")),
        ("Microsoft Edge", PathBuf::from(&local).join(r"Microsoft\Edge\User Data")),
        ("Brave", PathBuf::from(&local).join(r"BraveSoftware\Brave-Browser\User Data")),
        ("Vivaldi", PathBuf::from(&local).join(r"Vivaldi\User Data")),
        ("Opera", PathBuf::from(&roaming).join(r"Opera Software\Opera Stable")),
        ("Opera GX", PathBuf::from(&roaming).join(r"Opera Software\Opera GX Stable")),
    ];

    for (browser, root) in chromium {
        if root.is_dir() {
            scan_chromium(browser, &root, &mut results);
        }
    }

    let ff_root = PathBuf::from(&roaming).join(r"Mozilla\Firefox\Profiles");
    if ff_root.is_dir() {
        scan_firefox(&ff_root, &mut results);
    }

    results.sort_by(|a, b| {
        a.browser
            .to_lowercase()
            .cmp(&b.browser.to_lowercase())
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    results
}

pub fn remove_extension(ext: &BrowserExtension, send_to_recycle_bin: bool) -> OperationResult {
    let mut res = OperationResult::default();
    if ext.path.is_empty() {
        res.message = "Extension path is empty.".into();
        return res;
    }
    let p = Path::new(&ext.path);
    if leftovers::is_protected_folder_path(p, &[]) {
        res.items_failed = 1;
        res.message = format!("Refused protected system path: {}", ext.path);
        return res;
    }
    if !p.exists() {
        res.success = true;
        res.message = "Extension artifact already removed.".into();
        return res;
    }
    if leftovers::try_delete_path(p, p.is_dir(), send_to_recycle_bin) {
        res.success = true;
        res.items_processed = 1;
        res.message = format!("Removed '{}' from {} ({}).", ext.name, ext.browser, ext.profile);
    } else {
        res.items_failed = 1;
        res.message = format!("Could not remove '{}'. Close {} first and retry.", ext.name, ext.browser);
    }
    res
}

fn scan_chromium(browser: &str, user_data: &Path, out: &mut Vec<BrowserExtension>) {
    let mut profiles = Vec::new();
    if user_data.join("Extensions").is_dir() {
        profiles.push(user_data.to_path_buf());
    } else if let Ok(entries) = fs::read_dir(user_data) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                let name = e.file_name().to_string_lossy().to_string();
                if (name.eq_ignore_ascii_case("Default") || name.starts_with("Profile "))
                    && p.join("Extensions").is_dir()
                {
                    profiles.push(p);
                }
            }
        }
    }

    for profile_dir in profiles {
        let profile_name = profile_dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Default".into());
        let ext_root = profile_dir.join("Extensions");
        let Ok(ids) = fs::read_dir(&ext_root) else { continue };
        for id_entry in ids.flatten() {
            let ext_dir = id_entry.path();
            if !ext_dir.is_dir() {
                continue;
            }
            let ext_id = id_entry.file_name().to_string_lossy().to_string();
            if ext_id.eq_ignore_ascii_case("Temp") {
                continue;
            }
            let mut versions: Vec<PathBuf> = fs::read_dir(&ext_dir)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            versions.sort_by(|a, b| compare_version_paths(a, b));
            let Some(latest) = versions.pop() else { continue };
            let manifest = latest.join("manifest.json");
            let Ok(txt) = fs::read_to_string(&manifest) else { continue };
            let Ok(doc) = serde_json::from_str::<Value>(txt.trim_start_matches('\u{feff}')) else { continue };

            let raw_name = doc.get("name").and_then(Value::as_str).unwrap_or("");
            let raw_desc = doc.get("description").and_then(Value::as_str).unwrap_or("");
            let version = doc.get("version").and_then(Value::as_str).unwrap_or("").to_string();

            let resolved_name = resolve_chromium_msg(&latest, raw_name);
            let resolved_desc = resolve_chromium_msg(&latest, raw_desc);

            out.push(BrowserExtension {
                browser: browser.to_string(),
                profile: profile_name.clone(),
                id: ext_id.clone(),
                name: if resolved_name.is_empty() { ext_id } else { resolved_name },
                version,
                description: resolved_desc,
                path: ext_dir.to_string_lossy().to_string(),
                is_enabled: true,
            });
        }
    }
}

fn scan_firefox(profiles_root: &Path, out: &mut Vec<BrowserExtension>) {
    let Ok(profiles) = fs::read_dir(profiles_root) else { return };
    for entry in profiles.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let ext_json = p.join("extensions.json");
        let Ok(txt) = fs::read_to_string(&ext_json) else { continue };
        let Ok(doc) = serde_json::from_str::<Value>(&txt) else { continue };
        let Some(addons) = doc.get("addons").and_then(Value::as_array) else { continue };
        let profile = entry.file_name().to_string_lossy().to_string();

        for addon in addons {
            if addon.get("type").and_then(Value::as_str) != Some("extension") {
                continue;
            }
            let id = addon.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let version = addon.get("version").and_then(Value::as_str).unwrap_or("").to_string();
            let path = addon.get("path").and_then(Value::as_str).unwrap_or("").to_string();
            let active = addon.get("active").and_then(Value::as_bool).unwrap_or(false);
            let name = addon
                .get("defaultLocale")
                .and_then(|l| l.get("name"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(&id)
                .to_string();
            let desc = addon
                .get("defaultLocale")
                .and_then(|l| l.get("description"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();

            out.push(BrowserExtension {
                browser: "Mozilla Firefox".into(),
                profile: profile.clone(),
                id,
                name,
                version,
                description: desc,
                path,
                is_enabled: active,
            });
        }
    }
}

fn resolve_chromium_msg(version_dir: &Path, raw: &str) -> String {
    if !raw.starts_with("__MSG_") || !raw.ends_with("__") || raw.len() <= 8 {
        return raw.to_string();
    }
    let key = &raw[6..raw.len() - 2];
    let locales_dir = version_dir.join("_locales");
    let candidates = [
        locales_dir.join("en").join("messages.json"),
        locales_dir.join("en_US").join("messages.json"),
        locales_dir.join("en_GB").join("messages.json"),
    ];
    let mut chosen = candidates.into_iter().find(|p| p.is_file());
    if chosen.is_none() && locales_dir.is_dir() {
        if let Ok(dirs) = fs::read_dir(&locales_dir) {
            for d in dirs.flatten() {
                let f = d.path().join("messages.json");
                if f.is_file() {
                    chosen = Some(f);
                    break;
                }
            }
        }
    }
    let Some(msg_file) = chosen else {
        return raw.to_string();
    };
    let Ok(txt) = fs::read_to_string(&msg_file) else {
        return raw.to_string();
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(txt.trim_start_matches('\u{feff}')) else {
        return raw.to_string();
    };
    for (k, v) in map {
        if k.eq_ignore_ascii_case(key) {
            if let Some(m) = v.get("message").and_then(Value::as_str) {
                return m.to_string();
            }
        }
    }
    raw.to_string()
}

fn compare_version_paths(a: &Path, b: &Path) -> std::cmp::Ordering {
    let parse = |p: &Path| -> Vec<u64> {
        p.file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
            .split(|c: char| !c.is_ascii_digit())
            .filter(|seg| !seg.is_empty())
            .filter_map(|seg| seg.parse::<u64>().ok())
            .collect()
    };
    parse(a).cmp(&parse(b)).then_with(|| a.cmp(b))
}
