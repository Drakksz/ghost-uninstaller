use crate::leftovers;
use crate::models::{format_bytes, JunkFileItem, OperationResult};
use chrono::{DateTime, Local};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

pub fn scan_junk_files(
    custom_patterns: &[String],
    extra_folders: &[PathBuf],
    excluded_folders: &[String],
) -> Vec<JunkFileItem> {
    let cleaned_custom: Vec<String> = custom_patterns
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let has_custom = !cleaned_custom.is_empty();
    let patterns: Vec<String> = if has_custom {
        cleaned_custom
    } else {
        vec![
            "*.tmp".into(),
            "*.temp".into(),
            "*.bak".into(),
            "*.old".into(),
            "*.dmp".into(),
            "*.chk".into(),
            "Thumbs.db".into(),
        ]
    };

    // Never allow overly broad patterns (like `*`, `*.*`, or `*.pdf`) to match normal files in Downloads
    let safe_downloads_patterns: Vec<String> = patterns
        .iter()
        .filter(|p| {
            !wildcard_match("__safe_probe__.pdf", p)
                && !wildcard_match("__safe_probe__.docx", p)
                && !wildcard_match("__safe_probe__.zip", p)
                && !wildcard_match("__safe_probe__.exe", p)
                && !wildcard_match("__safe_probe__.jpg", p)
        })
        .cloned()
        .collect();

    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let user_profile = std::env::var("USERPROFILE").unwrap_or_default();

    let temp_pattern_filter = if has_custom { Some(patterns.clone()) } else { None };

    struct JunkScanTarget {
        folder: PathBuf,
        category: &'static str,
        patterns: Option<Vec<String>>,
        max_depth: Option<usize>,
    }

    let mut targets: Vec<JunkScanTarget> = vec![
        JunkScanTarget { folder: std::env::temp_dir(), category: "User Temp", patterns: temp_pattern_filter.clone(), max_depth: None },
        JunkScanTarget { folder: PathBuf::from(&win_dir).join("Temp"), category: "Windows Temp", patterns: temp_pattern_filter, max_depth: None },
        JunkScanTarget { folder: PathBuf::from(&local).join("CrashDumps"), category: "Crash Dumps", patterns: None, max_depth: None },
        JunkScanTarget { folder: PathBuf::from(&local).join("D3DSCache"), category: "DirectX Shader Cache", patterns: None, max_depth: None },
        JunkScanTarget { folder: PathBuf::from(&win_dir).join(r"SoftwareDistribution\Download"), category: "Windows Update Cache", patterns: None, max_depth: None },
        JunkScanTarget {
            folder: PathBuf::from(&local).join(r"Microsoft\Windows\Explorer"),
            category: "Thumbnail Cache",
            patterns: Some(vec!["thumbcache_*.db".into(), "iconcache_*.db".into()]),
            max_depth: None,
        },
    ];

    if !user_profile.is_empty() && !safe_downloads_patterns.is_empty() {
        let downloads_dir = PathBuf::from(&user_profile).join("Downloads");
        if downloads_dir.is_dir() {
            targets.push(JunkScanTarget {
                folder: downloads_dir,
                category: "Downloads (Pattern Match)",
                patterns: Some(safe_downloads_patterns),
                max_depth: Some(2),
            });
        }
    }

    for f in extra_folders {
        if f.is_dir() {
            targets.push(JunkScanTarget {
                folder: f.clone(),
                category: "Custom Folder",
                patterns: Some(patterns.clone()),
                max_depth: None,
            });
        }
    }

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let now = SystemTime::now();

    for JunkScanTarget { folder, category, patterns: maybe_patterns, max_depth } in targets {
        if !folder.is_dir() {
            continue;
        }
        let mut count = 0usize;
        let walker = match max_depth {
            Some(d) => WalkDir::new(&folder).max_depth(d),
            None => WalkDir::new(&folder),
        };
        for entry in walker.into_iter().flatten() {
            if count >= 4000 {
                break;
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path();
            let pstr = p.to_string_lossy().to_string();
            let pstr_l = pstr.to_lowercase();
            if excluded_folders.iter().any(|ex| {
                let ex_l = ex.trim_end_matches(['\\', '/']).to_lowercase();
                !ex_l.is_empty() && (pstr_l == ex_l || pstr_l.starts_with(&format!(r"{ex_l}\")))
            }) {
                continue;
            }
            let fname = entry.file_name().to_string_lossy();
            if fname.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            if let Some(ref pats) = maybe_patterns {
                if !matches_any_wildcard(&fname, pats) {
                    continue;
                }
            }
            if !seen.insert(pstr.to_lowercase()) {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                // Skip active temp files modified within the last 60s
                if category.contains("Temp") {
                    if let Ok(modified) = meta.modified() {
                        if let Ok(age) = now.duration_since(modified) {
                            if age.as_secs() < 60 {
                                continue;
                            }
                        }
                    }
                }
                let modified_str = meta
                    .modified()
                    .ok()
                    .map(|st| {
                        let dt: DateTime<Local> = st.into();
                        dt.format("%Y-%m-%d %H:%M").to_string()
                    })
                    .unwrap_or_else(|| "—".into());

                items.push(JunkFileItem {
                    path: pstr,
                    category: category.to_string(),
                    size_bytes: meta.len(),
                    last_modified: modified_str,
                    selected: true,
                });
                count += 1;
            }
        }
    }

    items.sort_by_key(|b| std::cmp::Reverse(b.size_bytes));
    items
}

pub fn clean_junk_files(items: &[JunkFileItem], send_to_recycle_bin: bool) -> OperationResult {
    let mut result = OperationResult {
        success: true,
        ..Default::default()
    };

    for item in items.iter().filter(|i| i.selected) {
        let p = Path::new(&item.path);
        if !p.exists() {
            result.items_processed += 1;
            continue;
        }
        if leftovers::try_delete_path(p, false, send_to_recycle_bin) {
            result.items_processed += 1;
            result.bytes_freed += item.size_bytes;
        } else {
            result.items_failed += 1;
            result.errors.push(format!("In use or denied: {}", item.path));
        }
    }

    result.success = result.items_failed == 0;
    result.message = format!(
        "Cleaned {} junk file(s), freed {}.{}",
        result.items_processed,
        format_bytes(result.bytes_freed),
        if result.items_failed > 0 {
            format!(" ({} skipped/in-use)", result.items_failed)
        } else {
            String::new()
        }
    );
    result
}

pub fn matches_any_wildcard(text: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| wildcard_match(text, p))
}

pub fn wildcard_match(text: &str, pattern: &str) -> bool {
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    if p == ['*'] || p == ['*', '.', '*'] {
        return true;
    }

    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            ti += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            pi += 1;
            star_ti = ti;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}

pub fn delete_empty_dir_safe(dir: &Path) {
    let _ = fs::remove_dir(dir);
}
