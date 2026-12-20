use crate::leftovers;
use crate::models::{format_bytes, JunkCategorySummary, JunkFileItem, JunkScanReport, OperationResult};
use crate::win32;
use chrono::{DateTime, Local};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

const PER_TARGET_MAX_FILES: usize = 100_000;

struct JunkScanTarget {
    folder: PathBuf,
    category: &'static str,
    patterns: Option<Vec<String>>,
    max_depth: Option<usize>,
    min_age_secs: Option<u64>,
}

fn category_root_hint(category: &str) -> String {
    match category {
        "User Temp" => r"%TEMP%".into(),
        "Windows Temp" => r"%WINDIR%\Temp".into(),
        "Windows Update Cache" => r"%WINDIR%\SoftwareDistribution\Download".into(),
        "Delivery Optimization" => r"Windows\DeliveryOptimization\Cache".into(),
        "GPU Shader Cache" => r"D3DSCache / NVIDIA / AMD / Intel".into(),
        "Crash Dumps" => r"CrashDumps / Minidump / Memory.dmp".into(),
        "Error Reporting" => r"Microsoft\Windows\WER".into(),
        "Windows Logs & Cache" => r"INetCache / Windows\Logs\CBS".into(),
        "Thumbnail Cache" => r"Windows\Explorer\thumbcache_*.db".into(),
        "Downloads (Pattern Match)" => r"%USERPROFILE%\Downloads".into(),
        "Custom Folder" => "Custom Folders".into(),
        other => other.to_string(),
    }
}

fn is_prunable_temp_cache_category(category: &str) -> bool {
    matches!(
        category,
        "User Temp"
            | "Windows Temp"
            | "Windows Update Cache"
            | "Delivery Optimization"
            | "GPU Shader Cache"
            | "Crash Dumps"
            | "Error Reporting"
            | "Windows Logs & Cache"
    )
}

fn normalize_path_lower(path: &Path) -> String {
    let mut s = path.to_string_lossy().replace('/', "\\");
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_string();
    }
    s.trim_end_matches('\\').to_lowercase()
}

fn safe_temp_cache_roots() -> Vec<String> {
    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let program_data = std::env::var("PROGRAMDATA").unwrap_or_default();

    let mut roots = vec![
        std::env::temp_dir(),
        PathBuf::from(&win_dir).join("Temp"),
        PathBuf::from(&win_dir).join(r"SoftwareDistribution\Download"),
        PathBuf::from(&win_dir).join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache"),
        PathBuf::from(&win_dir).join("Minidump"),
        PathBuf::from(&win_dir).join(r"Logs\CBS"),
    ];

    if !program_data.trim().is_empty() {
        roots.push(PathBuf::from(&program_data).join(r"Microsoft\Windows\DeliveryOptimization\Cache"));
        roots.push(PathBuf::from(&program_data).join(r"Microsoft\Windows\WER"));
    }

    if !local.trim().is_empty() {
        roots.push(PathBuf::from(&local).join("D3DSCache"));
        roots.push(PathBuf::from(&local).join(r"NVIDIA\DXCache"));
        roots.push(PathBuf::from(&local).join(r"NVIDIA\GLCache"));
        roots.push(PathBuf::from(&local).join(r"AMD\DxCache"));
        roots.push(PathBuf::from(&local).join(r"Intel\ShaderCache"));
        roots.push(PathBuf::from(&local).join("CrashDumps"));
        roots.push(PathBuf::from(&local).join(r"Microsoft\Windows\WER"));
        roots.push(PathBuf::from(&local).join(r"Microsoft\Windows\INetCache"));
    }

    roots
        .into_iter()
        .map(|p| normalize_path_lower(&p))
        .filter(|s| s.len() > 3)
        .collect()
}

fn is_forbidden_installer_cache(path_lower: &str) -> bool {
    path_lower.contains(r"\package cache\") || path_lower.contains(r"\$patchcache$\")
}

/// Scan Windows Temp, Update, Delivery Optimization, GPU Shader, Crash Dump, WER, Log/Cache,
/// Thumbnail, pattern-matched Downloads, and custom folders, returning a full aggregated report.
pub fn scan_junk_report(
    custom_patterns: &[String],
    extra_folders: &[PathBuf],
    excluded_folders: &[String],
) -> JunkScanReport {
    let cleaned_custom: Vec<String> = custom_patterns
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let patterns: Vec<String> = if !cleaned_custom.is_empty() {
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

    // Never allow overly broad patterns (like `*`, `*.*`, or `*.pdf`) to match normal user files in Downloads
    let safe_downloads_patterns: Vec<String> = patterns
        .iter()
        .filter(|p| {
            !wildcard_match("__safe_probe__.pdf", p)
                && !wildcard_match("__safe_probe__.docx", p)
                && !wildcard_match("__safe_probe__.zip", p)
                && !wildcard_match("__safe_probe__.exe", p)
                && !wildcard_match("__safe_probe__.msi", p)
                && !wildcard_match("__safe_probe__.jpg", p)
                && !wildcard_match("__safe_probe__.png", p)
                && !wildcard_match("__safe_probe__.mp4", p)
                && !wildcard_match("__safe_probe__.7z", p)
        })
        .cloned()
        .collect();

    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let program_data = std::env::var("PROGRAMDATA").unwrap_or_default();
    let user_profile = std::env::var("USERPROFILE").unwrap_or_default();

    let mut targets: Vec<JunkScanTarget> = vec![
        // 1. User Temp — scan ALL files older than 60s (never restrict by custom_patterns)
        JunkScanTarget {
            folder: std::env::temp_dir(),
            category: "User Temp",
            patterns: None,
            max_depth: None,
            min_age_secs: Some(60),
        },
        // 2. Windows Temp — scan ALL files older than 60s
        JunkScanTarget {
            folder: PathBuf::from(&win_dir).join("Temp"),
            category: "Windows Temp",
            patterns: None,
            max_depth: None,
            min_age_secs: Some(60),
        },
        // 3. Windows Update Cache
        JunkScanTarget {
            folder: PathBuf::from(&win_dir).join(r"SoftwareDistribution\Download"),
            category: "Windows Update Cache",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        },
        // 4. Delivery Optimization (NetworkService)
        JunkScanTarget {
            folder: PathBuf::from(&win_dir)
                .join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache"),
            category: "Delivery Optimization",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        },
        // 6. Crash Dumps (Kernel Minidump)
        JunkScanTarget {
            folder: PathBuf::from(&win_dir).join("Minidump"),
            category: "Crash Dumps",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        },
        // 8. Windows Logs & Cache (CBS logs/cabs older than 24h)
        JunkScanTarget {
            folder: PathBuf::from(&win_dir).join(r"Logs\CBS"),
            category: "Windows Logs & Cache",
            patterns: Some(vec!["*.cab".into(), "*.log".into()]),
            max_depth: None,
            min_age_secs: Some(24 * 3600),
        },
    ];

    if !program_data.trim().is_empty() {
        // 4. Delivery Optimization (ProgramData)
        targets.push(JunkScanTarget {
            folder: PathBuf::from(&program_data).join(r"Microsoft\Windows\DeliveryOptimization\Cache"),
            category: "Delivery Optimization",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        });
        // 7. Error Reporting (System WER)
        targets.push(JunkScanTarget {
            folder: PathBuf::from(&program_data).join(r"Microsoft\Windows\WER"),
            category: "Error Reporting",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        });
    }

    if !local.trim().is_empty() {
        // 5. GPU Shader Caches (DirectX, NVIDIA, AMD, Intel)
        for rel in [
            "D3DSCache",
            r"NVIDIA\DXCache",
            r"NVIDIA\GLCache",
            r"AMD\DxCache",
            r"Intel\ShaderCache",
        ] {
            targets.push(JunkScanTarget {
                folder: PathBuf::from(&local).join(rel),
                category: "GPU Shader Cache",
                patterns: None,
                max_depth: None,
                min_age_secs: None,
            });
        }
        // 6. Crash Dumps (User CrashDumps)
        targets.push(JunkScanTarget {
            folder: PathBuf::from(&local).join("CrashDumps"),
            category: "Crash Dumps",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        });
        // 7. Error Reporting (User WER)
        targets.push(JunkScanTarget {
            folder: PathBuf::from(&local).join(r"Microsoft\Windows\WER"),
            category: "Error Reporting",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        });
        // 8. Windows Logs & Cache (INetCache)
        targets.push(JunkScanTarget {
            folder: PathBuf::from(&local).join(r"Microsoft\Windows\INetCache"),
            category: "Windows Logs & Cache",
            patterns: None,
            max_depth: None,
            min_age_secs: None,
        });
        // 9. Thumbnail Cache
        targets.push(JunkScanTarget {
            folder: PathBuf::from(&local).join(r"Microsoft\Windows\Explorer"),
            category: "Thumbnail Cache",
            patterns: Some(vec!["thumbcache_*.db".into(), "iconcache_*.db".into()]),
            max_depth: None,
            min_age_secs: None,
        });
    }

    // 10. Downloads (Pattern Match) — strictly bounded to depth <= 2 and safe junk patterns only
    if !user_profile.trim().is_empty() && !safe_downloads_patterns.is_empty() {
        let downloads_dir = PathBuf::from(&user_profile).join("Downloads");
        if downloads_dir.is_dir() {
            targets.push(JunkScanTarget {
                folder: downloads_dir,
                category: "Downloads (Pattern Match)",
                patterns: Some(safe_downloads_patterns),
                max_depth: Some(2),
                min_age_secs: None,
            });
        }
    }

    // 11. Custom Folders
    for f in extra_folders {
        if f.is_dir() {
            targets.push(JunkScanTarget {
                folder: f.clone(),
                category: "Custom Folder",
                patterns: Some(patterns.clone()),
                max_depth: None,
                min_age_secs: None,
            });
        }
    }

    let normalized_exclusions: Vec<String> = excluded_folders
        .iter()
        .map(|ex| ex.trim().replace('/', "\\").trim_end_matches('\\').to_lowercase())
        .filter(|ex| !ex.is_empty())
        .collect();

    let is_excluded = |path_lower: &str| -> bool {
        is_forbidden_installer_cache(path_lower)
            || normalized_exclusions
                .iter()
                .any(|ex| path_lower == ex || path_lower.starts_with(&format!(r"{ex}\")))
    };

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let now = SystemTime::now();

    // Check %WINDIR%\Memory.dmp standalone kernel dump file if present
    let memory_dmp = PathBuf::from(&win_dir).join("Memory.dmp");
    if memory_dmp.is_file() {
        let pstr = memory_dmp.to_string_lossy().to_string();
        let pstr_l = pstr.replace('/', "\\").to_lowercase();
        if !is_excluded(&pstr_l) && seen.insert(pstr_l) {
            if let Ok(meta) = fs::metadata(&memory_dmp) {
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
                    category: "Crash Dumps".into(),
                    size_bytes: meta.len(),
                    last_modified: modified_str,
                    selected: true,
                });
            }
        }
    }

    for JunkScanTarget {
        folder,
        category,
        patterns: maybe_patterns,
        max_depth,
        min_age_secs,
    } in targets
    {
        if !folder.is_dir() {
            continue;
        }
        let folder_l = normalize_path_lower(&folder);
        if is_excluded(&folder_l) {
            continue;
        }
        let mut count = 0usize;
        let walker = match max_depth {
            Some(d) => WalkDir::new(&folder).max_depth(d),
            None => WalkDir::new(&folder),
        };
        for entry in walker
            .into_iter()
            .filter_entry(|e| !is_excluded(&normalize_path_lower(e.path())))
            .flatten()
        {
            if count >= PER_TARGET_MAX_FILES {
                break;
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path();
            let pstr = p.to_string_lossy().to_string();
            let pstr_l = pstr.replace('/', "\\").to_lowercase();
            if is_excluded(&pstr_l) {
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
            if !seen.insert(pstr_l) {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if let Some(min_age) = min_age_secs {
                    if let Ok(modified) = meta.modified() {
                        if let Ok(age) = now.duration_since(modified) {
                            if age.as_secs() < min_age {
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

    build_report_from_items(items)
}

/// Aggregate a flat list of `JunkFileItem`s into a size-sorted `JunkScanReport` with per-category totals.
pub fn build_report_from_items(mut items: Vec<JunkFileItem>) -> JunkScanReport {
    items.sort_by_key(|b| std::cmp::Reverse(b.size_bytes));

    let mut cat_map: HashMap<String, (usize, u64, bool)> = HashMap::new();
    let mut total_bytes: u64 = 0;

    for item in &items {
        total_bytes = total_bytes.saturating_add(item.size_bytes);
        let entry = cat_map.entry(item.category.clone()).or_insert((0, 0, false));
        entry.0 += 1;
        entry.1 = entry.1.saturating_add(item.size_bytes);
        entry.2 |= item.selected;
    }

    let mut categories: Vec<JunkCategorySummary> = cat_map
        .into_iter()
        .map(|(category, (file_count, bytes, selected))| JunkCategorySummary {
            root_hint: category_root_hint(&category),
            category,
            file_count,
            total_bytes: bytes,
            selected,
        })
        .collect();
    categories.sort_by_key(|c| (std::cmp::Reverse(c.total_bytes), c.category.to_lowercase()));

    let total_files = items.len();
    JunkScanReport {
        categories,
        items,
        total_files,
        total_bytes,
    }
}

pub fn scan_junk_files(
    custom_patterns: &[String],
    extra_folders: &[PathBuf],
    excluded_folders: &[String],
) -> Vec<JunkFileItem> {
    scan_junk_report(custom_patterns, extra_folders, excluded_folders).items
}

/// Delete selected junk files with throttled progress callbacks, bottom-up empty Temp/Cache
/// subdirectory pruning (never removing root Temp/Cache folders), and optional Recycle Bin emptying.
pub fn clean_junk_files_with_progress<F>(
    items: &[JunkFileItem],
    send_to_recycle_bin: bool,
    empty_recycle_bin: bool,
    mut on_progress: F,
) -> OperationResult
where
    F: FnMut(String, f32),
{
    let mut result = OperationResult {
        success: true,
        ..Default::default()
    };

    let selected: Vec<&JunkFileItem> = items.iter().filter(|i| i.selected).collect();
    let total = selected.len();
    let safe_roots = safe_temp_cache_roots();
    let mut candidate_dirs: HashSet<PathBuf> = HashSet::new();

    for (idx, item) in selected.iter().enumerate() {
        let p = Path::new(&item.path);
        let mut deleted = false;
        if !p.exists() {
            result.items_processed += 1;
            deleted = true;
        } else if leftovers::try_delete_path(p, false, send_to_recycle_bin) {
            result.items_processed += 1;
            result.bytes_freed = result.bytes_freed.saturating_add(item.size_bytes);
            deleted = true;
        } else {
            result.items_failed += 1;
            if result.errors.len() < 200 {
                result.errors.push(format!("In use or denied: {}", item.path));
            }
        }

        if deleted && is_prunable_temp_cache_category(&item.category) {
            let mut cur = p.parent();
            while let Some(dir) = cur {
                let dir_norm = normalize_path_lower(dir);
                let matching_root = safe_roots
                    .iter()
                    .find(|root| dir_norm != **root && dir_norm.starts_with(&format!(r"{root}\")));
                if matching_root.is_some() {
                    candidate_dirs.insert(dir.to_path_buf());
                    cur = dir.parent();
                } else {
                    break;
                }
            }
        }

        let done = idx + 1;
        if done == 1 || done.is_multiple_of(100) || done == total {
            let pct = if total == 0 {
                100.0
            } else {
                (done as f32 / total as f32) * 100.0
            };
            on_progress(
                format!(
                    "Cleaning junk ({done}/{total}) — {} freed",
                    format_bytes(result.bytes_freed)
                ),
                pct,
            );
        }
    }

    // Bottom-up sweep to remove now-empty leftover subdirectories inside safe Temp/Cache roots
    if !candidate_dirs.is_empty() {
        let mut dirs: Vec<PathBuf> = candidate_dirs.into_iter().collect();
        dirs.sort_by_key(|d| std::cmp::Reverse(d.as_os_str().len()));
        for dir in dirs {
            delete_empty_dir_safe(&dir);
        }
    }

    let recycle_note = if empty_recycle_bin {
        if win32::empty_recycle_bin() {
            " Recycle Bin emptied."
        } else {
            " Recycle Bin cleanup skipped."
        }
    } else {
        ""
    };

    result.success = result.items_failed == 0;
    result.message = format!(
        "Cleaned {} junk file(s), freed {}.{}{}",
        result.items_processed,
        format_bytes(result.bytes_freed),
        if result.items_failed > 0 {
            format!(" ({} skipped/in-use)", result.items_failed)
        } else {
            String::new()
        },
        recycle_note
    );

    on_progress(result.message.clone(), 100.0);
    result
}

pub fn clean_junk_files(items: &[JunkFileItem], send_to_recycle_bin: bool) -> OperationResult {
    clean_junk_files_with_progress(items, send_to_recycle_bin, false, |_, _| {})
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
