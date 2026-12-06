use crate::leftovers;
use crate::models::{format_bytes, short_id, OperationResult, ShredAlgorithm};
use crate::win32;
use rand::RngCore;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use walkdir::WalkDir;

pub fn shred_paths<F>(
    paths: &[PathBuf],
    algorithm: ShredAlgorithm,
    cancel: Option<&AtomicBool>,
    mut on_progress: F,
) -> OperationResult
where
    F: FnMut(String, f32),
{
    let mut result = OperationResult {
        success: true,
        ..Default::default()
    };

    let mut files = Vec::new();
    let mut folders = Vec::new();

    for p in paths {
        if leftovers::is_protected_folder_path(p, &[]) {
            result.items_failed += 1;
            result.errors.push(format!("Refused protected system path: {}", p.display()));
            continue;
        }
        if p.is_file() {
            files.push(p.clone());
        } else if p.is_dir() {
            folders.push(p.clone());
            for e in WalkDir::new(p).into_iter().flatten() {
                if e.file_type().is_file() {
                    files.push(e.path().to_path_buf());
                }
            }
        }
    }

    let total = files.len().max(1);
    for (idx, file) in files.iter().enumerate() {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            result.success = false;
            result.message = "Shredding canceled by user.".into();
            return result;
        }

        let name = file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        on_progress(format!("Shredding {name} ({})...", algorithm.label()), (idx as f32 / total as f32) * 100.0);

        match shred_single_file(file, algorithm) {
            Ok(bytes) => {
                result.items_processed += 1;
                result.bytes_freed += bytes;
            }
            Err(e) => {
                result.items_failed += 1;
                result.errors.push(format!("{}: {e}", file.display()));
            }
        }
    }

    folders.sort_by_key(|b| std::cmp::Reverse(b.as_os_str().len()));
    for folder in folders {
        if folder.is_dir() {
            if let Err(e) = fs::remove_dir_all(&folder) {
                result.items_failed += 1;
                result.errors.push(format!("Folder cleanup failed ({}): {e}", folder.display()));
            }
        }
    }

    on_progress("Shredding complete.".into(), 100.0);
    result.success = result.items_failed == 0;
    result.message = format!(
        "Securely shredded {} file(s) ({}) using {}.",
        result.items_processed,
        format_bytes(result.bytes_freed),
        algorithm.label()
    );
    result
}

pub fn shred_single_file(path: &Path, algorithm: ShredAlgorithm) -> Result<u64, String> {
    if leftovers::is_protected_folder_path(path, &[]) {
        return Err(format!("Refused protected system path: {}", path.display()));
    }
    if !path.is_file() {
        return Ok(0);
    }

    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }

    let length = fs::metadata(path).map_err(|e| e.to_string())?.len();
    let pass_patterns: Vec<Option<u8>> = match algorithm {
        ShredAlgorithm::SingleZero => vec![Some(0x00)],
        ShredAlgorithm::DoD3Pass => vec![Some(0x00), Some(0xFF), None],
        ShredAlgorithm::DoD7Pass => vec![Some(0x00), Some(0xFF), None, Some(0x96), Some(0x00), Some(0xFF), None],
    };

    if length > 0 {
        let mut f = OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 65_536];
        let mut rng = rand::thread_rng();

        for pass in pass_patterns {
            f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            if let Some(byte) = pass {
                buf.fill(byte);
            }
            let mut remaining = length;
            while remaining > 0 {
                let chunk = remaining.min(buf.len() as u64) as usize;
                if pass.is_none() {
                    rng.fill_bytes(&mut buf[..chunk]);
                }
                f.write_all(&buf[..chunk]).map_err(|e| e.to_string())?;
                remaining -= chunk as u64;
            }
            f.sync_all().map_err(|e| e.to_string())?;
        }
        f.set_len(0).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }

    // Rename to obfuscated temp name before unlink to scrub MFT filename metadata
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let obfuscated = parent.join(format!("~gh_{}.tmp", short_id()));
    let final_target = if fs::rename(path, &obfuscated).is_ok() {
        obfuscated
    } else {
        path.to_path_buf()
    };

    fs::remove_file(&final_target).map_err(|e| e.to_string())?;
    Ok(length)
}

pub fn wipe_free_space<F>(
    drive_root: &str,
    max_megabytes: Option<u64>,
    use_random: bool,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> OperationResult
where
    F: FnMut(String, f32),
{
    let mut result = OperationResult::default();
    let Some((avail, _)) = win32::drive_free_space(drive_root) else {
        result.message = format!("Drive {drive_root} is not ready.");
        return result;
    };

    const SAFETY_RESERVE: u64 = 256 * 1024 * 1024;
    let safe_avail = avail.saturating_sub(SAFETY_RESERVE);
    let target_bytes = match max_megabytes {
        Some(mb) if mb > 0 => safe_avail.min(mb.saturating_mul(1024 * 1024)),
        _ => safe_avail,
    };

    if target_bytes == 0 {
        result.message = "Insufficient free space headroom on selected drive.".into();
        return result;
    }

    let wipe_dir = PathBuf::from(drive_root).join(format!(".ghost_evidence_wipe_{}", short_id()));
    if let Err(e) = fs::create_dir_all(&wipe_dir) {
        result.message = format!("Could not create wipe folder on {drive_root}: {e}");
        return result;
    }

    let mut written_total: u64 = 0;
    let mut buf = vec![0u8; 1024 * 1024]; // 1 MB chunk
    let mut rng = rand::thread_rng();
    const MAX_CHUNK_FILE: u64 = 512 * 1024 * 1024;
    let mut idx = 0u32;

    let mut aborted = false;
    let mut write_err: Option<String> = None;

    while written_total < target_bytes {
        if cancel.load(Ordering::Relaxed) {
            aborted = true;
            break;
        }
        let temp_file = wipe_dir.join(format!("wipe_{idx:04}.bin"));
        idx += 1;
        let file_target = MAX_CHUNK_FILE.min(target_bytes - written_total);
        let mut file_written = 0u64;

        match fs::File::create(&temp_file) {
            Ok(mut f) => {
                while file_written < file_target {
                    if cancel.load(Ordering::Relaxed) {
                        aborted = true;
                        break;
                    }
                    let chunk = (file_target - file_written).min(buf.len() as u64) as usize;
                    if use_random {
                        rng.fill_bytes(&mut buf[..chunk]);
                    }
                    if let Err(e) = f.write_all(&buf[..chunk]) {
                        write_err = Some(e.to_string());
                        break;
                    }
                    file_written += chunk as u64;
                    written_total += chunk as u64;

                    if written_total.is_multiple_of(16 * 1024 * 1024) || written_total >= target_bytes {
                        let pct = (written_total as f32 / target_bytes as f32) * 100.0;
                        on_progress(
                            format!(
                                "Overwriting free space on {drive_root}: {} / {}",
                                format_bytes(written_total),
                                format_bytes(target_bytes)
                            ),
                            pct,
                        );
                    }
                }
                let _ = f.sync_all();
                if aborted || write_err.is_some() {
                    break;
                }
            }
            Err(e) => {
                write_err = Some(e.to_string());
                break;
            }
        }
    }

    // Always clean up temporary wipe blocks even on cancel/error
    on_progress("Cleaning up temporary wipe blocks...".into(), 100.0);
    let _ = fs::remove_dir_all(&wipe_dir);

    result.bytes_freed = written_total;
    if aborted {
        result.success = false;
        result.message = format!(
            "Evidence wipe canceled after {}. Temporary wipe blocks cleaned.",
            format_bytes(written_total)
        );
    } else if let Some(err) = write_err {
        result.success = false;
        result.message = format!("Wipe stopped after {}: {err}", format_bytes(written_total));
    } else {
        result.success = true;
        result.message = format!("Wiped {} of unallocated free space on {drive_root}.", format_bytes(written_total));
    }
    result
}
