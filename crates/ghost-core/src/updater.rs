use crate::win32::to_wide_null;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP, WINHTTP_QUERY_CONTENT_LENGTH,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

pub const GITHUB_OWNER: &str = "Drakksz";
pub const GITHUB_REPO: &str = "ghost-uninstaller";
pub const GITHUB_REPO_URL: &str = "https://github.com/Drakksz/ghost-uninstaller";
pub const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/Drakksz/ghost-uninstaller/releases/latest";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub html_url: String,
    pub notes: String,
    pub published_at: String,
    pub asset_name: String,
    pub download_url: String,
    pub asset_size_bytes: u64,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UpdateCheckOutcome {
    UpToDate { current: String, latest: String },
    UpdateAvailable(ReleaseInfo),
    NoReleaseYet,
}

#[derive(Debug, Deserialize)]
struct GhReleasePayload {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAssetPayload>,
}

#[derive(Debug, Deserialize)]
struct GhAssetPayload {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Remove `.old` / `.new` staging artifacts left behind after a completed self-update.
pub fn cleanup_stale_update_file() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let old_path = append_extension(&exe, "old");
    if old_path.is_file() {
        let _ = fs::remove_file(&old_path);
    }
    let new_path = append_extension(&exe, "new");
    if new_path.is_file() {
        let _ = fs::remove_file(&new_path);
    }
}

/// Parse semantic version strings such as `"v1.2.3"`, `"1.2.3"`, or `"v1.2.3-rc1"`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn has_prerelease_tag(raw: &str) -> bool {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    without_build.contains('-')
}

/// Return `true` when `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => {
            if lat != cur {
                lat > cur
            } else {
                // Same major.minor.patch: stable release is newer than a pre-release, never vice-versa
                has_prerelease_tag(current) && !has_prerelease_tag(latest)
            }
        }
        _ => false,
    }
}

/// Parse a `SHA256SUMS.txt` file and extract the expected 64-char hex digest for `asset_name`.
pub fn parse_sha256sums_for_asset(checksums_text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    if target.is_empty() {
        return None;
    }
    for line in checksums_text.trim_start_matches('\u{feff}').lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some(ws_idx) = trimmed.find(char::is_whitespace) else {
            continue;
        };
        let hash = &trimmed[..ws_idx];
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let raw_name = trimmed[ws_idx..]
            .trim()
            .trim_start_matches('*')
            .trim()
            .trim_matches('"');
        if raw_name.is_empty() {
            continue;
        }
        let stripped = raw_name
            .trim_start_matches("./")
            .trim_start_matches(r".\");
        let leaf = stripped
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(stripped)
            .to_ascii_lowercase();
        if leaf == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn is_valid_dns_subdomain(host: &str, root_domain: &str) -> bool {
    let suffix = format!(".{root_domain}");
    let Some(prefix) = host.strip_suffix(&suffix) else {
        return false;
    };
    if prefix.is_empty() {
        return false;
    }
    prefix.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

/// Verify that a download URL strictly uses HTTPS on port 443 and points to an official GitHub domain.
pub fn is_trusted_github_https_url(url: &str) -> bool {
    let Ok((host, port, _)) = parse_https_url(url) else {
        return false;
    };
    if port != 443 {
        return false;
    }
    let h = host.to_ascii_lowercase();
    h == "github.com"
        || h == "api.github.com"
        || is_valid_dns_subdomain(&h, "githubusercontent.com")
}

/// Check GitHub Releases API for the latest published release of Ghost Uninstaller.
pub fn check_latest_release() -> Result<UpdateCheckOutcome, String> {
    let (status, bytes) = winhttp_get_bytes(
        GITHUB_RELEASES_API,
        "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n",
        |_, _| {},
    )?;

    if status == 404 {
        return Ok(UpdateCheckOutcome::NoReleaseYet);
    }
    if !(200..300).contains(&status) {
        return Err(format!("GitHub API returned HTTP {status}."));
    }

    let payload: GhReleasePayload =
        serde_json::from_slice(&bytes).map_err(|e| format!("Failed to parse GitHub release JSON: {e}"))?;

    if payload.draft || payload.prerelease {
        return Ok(UpdateCheckOutcome::NoReleaseYet);
    }

    let latest_clean = payload.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    if !is_newer_version(CURRENT_VERSION, &latest_clean) {
        return Ok(UpdateCheckOutcome::UpToDate {
            current: CURRENT_VERSION.to_string(),
            latest: latest_clean,
        });
    }

    // Prefer exact standalone binary `ghost-uninstaller.exe`, falling back to any `.exe` asset.
    let exe_asset = payload
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("ghost-uninstaller.exe"))
        .or_else(|| {
            payload
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .ok_or_else(|| "Latest GitHub release has no Windows .exe asset attached.".to_string())?;

    let checksums_url = payload
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n == "sha256sums.txt" || n.contains("sha256")
        })
        .map(|a| a.browser_download_url.clone());

    Ok(UpdateCheckOutcome::UpdateAvailable(ReleaseInfo {
        tag_name: payload.tag_name,
        version: latest_clean,
        html_url: payload.html_url,
        notes: payload.body,
        published_at: payload.published_at,
        asset_name: exe_asset.name.clone(),
        download_url: exe_asset.browser_download_url.clone(),
        asset_size_bytes: exe_asset.size,
        checksums_url,
    }))
}

/// Download the release `.exe`, verify PE header & SHA-256 checksum (when published),
/// atomically swap the running executable on Windows, and launch the updated binary.
pub fn download_and_apply_update<F>(release: &ReleaseInfo, mut on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(u64, u64),
{
    if !is_trusted_github_https_url(&release.download_url) {
        return Err("Refused untrusted update download URL (HTTPS GitHub host required).".into());
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Could not determine current executable path: {e}"))?;
    let new_exe = append_extension(&current_exe, "new");
    let old_exe = append_extension(&current_exe, "old");

    // 1. Download new binary via WinHTTP HTTPS with live byte progress
    let expected_total = release.asset_size_bytes;
    let (status, bin_bytes) = winhttp_get_bytes(
        &release.download_url,
        "Accept: application/octet-stream\r\n",
        |done, total| {
            let denom = if total > 0 { total } else { expected_total };
            on_progress(done, denom);
        },
    )?;

    if !(200..300).contains(&status) {
        return Err(format!("Download failed with HTTP {status}."));
    }
    if bin_bytes.len() < 256 * 1024 || !is_valid_windows_pe(&bin_bytes) {
        return Err("Downloaded update failed Windows PE executable validation.".into());
    }

    // 2. Cryptographic SHA-256 verification against published SHA256SUMS.txt (fail-closed when published)
    if let Some(ref csum_url) = release.checksums_url {
        if !is_trusted_github_https_url(csum_url) {
            return Err("Refused untrusted SHA256SUMS URL.".into());
        }
        let (cs_status, cs_bytes) = winhttp_get_bytes(csum_url, "Accept: text/plain\r\n", |_, _| {})?;
        if !(200..300).contains(&cs_status) {
            return Err(format!(
                "Failed to fetch SHA256SUMS.txt for integrity verification (HTTP {cs_status})."
            ));
        }
        let text = String::from_utf8_lossy(&cs_bytes);
        let expected_hash = parse_sha256sums_for_asset(&text, &release.asset_name).ok_or_else(|| {
            format!(
                "SHA256SUMS.txt did not contain a valid digest for '{}'.",
                release.asset_name
            )
        })?;
        let actual_hash = sha256_hex(&bin_bytes);
        if actual_hash != expected_hash {
            return Err(format!(
                "SHA-256 integrity mismatch! Expected {expected_hash}, got {actual_hash}."
            ));
        }
    }

    // 3. Stage to `.new` beside the current executable
    {
        let write_res = (|| -> Result<(), String> {
            let mut f = File::create(&new_exe)
                .map_err(|e| format!("Could not write staged update file (check folder permissions): {e}"))?;
            f.write_all(&bin_bytes)
                .map_err(|e| format!("Failed writing staged update binary: {e}"))?;
            f.sync_all()
                .map_err(|e| format!("Failed flushing staged update binary to disk: {e}"))?;
            Ok(())
        })();
        if let Err(err) = write_res {
            let _ = fs::remove_file(&new_exe);
            return Err(err);
        }
    }

    // 4. Atomic Windows self-swap (running PE can be renamed, then new PE takes its place)
    if old_exe.exists() {
        let _ = fs::remove_file(&old_exe);
    }
    if let Err(e) = fs::rename(&current_exe, &old_exe) {
        let _ = fs::remove_file(&new_exe);
        return Err(format!("Could not stage running binary for replacement: {e}"));
    }
    if let Err(e) = fs::rename(&new_exe, &current_exe) {
        // Automatic rollback so user is never left without a binary
        let _ = fs::rename(&old_exe, &current_exe);
        let _ = fs::remove_file(&new_exe);
        return Err(format!("Could not finalize updated binary (rolled back safely): {e}"));
    }

    // 5. Launch the newly installed Ghost Uninstaller
    Command::new(&current_exe)
        .spawn()
        .map_err(|e| format!("Updated successfully, but failed to relaunch automatically: {e}"))?;

    Ok(current_exe)
}

fn is_valid_windows_pe(bytes: &[u8]) -> bool {
    if bytes.len() < 64 || &bytes[0..2] != b"MZ" {
        return false;
    }
    let pe_offset = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    pe_offset.checked_add(4).is_some_and(|end| end <= bytes.len())
        && &bytes[pe_offset..pe_offset + 4] == b"PE\0\0"
}

fn append_extension(path: &Path, ext_suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".");
    os.push(ext_suffix);
    PathBuf::from(os)
}

fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
    let trimmed = url.trim();
    if trimmed.len() < 8 || !trimmed[..8].eq_ignore_ascii_case("https://") {
        return Err("Only HTTPS URLs are permitted for updates.".to_string());
    }
    let rest = &trimmed[8..];

    // Split authority at the earliest '/', '?', or '#' delimiter
    let (authority, raw_tail) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    // Reject userinfo (`@`), backslashes, whitespace, and control characters in authority
    if authority.is_empty()
        || authority.contains('@')
        || authority.contains('\\')
        || authority.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("Invalid authority in HTTPS URL.".into());
    }

    // Strip client-side `#fragment` and ensure request target starts with '/'
    let tail_no_frag = raw_tail.split('#').next().unwrap_or("");
    let path_and_query = if tail_no_frag.is_empty() {
        "/".to_string()
    } else if tail_no_frag.starts_with('?') {
        format!("/{tail_no_frag}")
    } else {
        tail_no_frag.to_string()
    };

    if path_and_query.chars().any(|c| c.is_control()) {
        return Err("Invalid control characters in HTTPS URL path.".into());
    }

    let (host, port) = if let Some(after_open) = authority.strip_prefix('[') {
        // Bracketed IPv6 literal: `[::1]` or `[::1]:443`
        let Some(close_idx) = after_open.find(']') else {
            return Err("Malformed IPv6 host in HTTPS URL.".into());
        };
        let ipv6_host = &after_open[..close_idx];
        let trailing = &after_open[close_idx + 1..];
        if ipv6_host.is_empty()
            || !ipv6_host.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return Err("Invalid IPv6 address in HTTPS URL.".into());
        }
        let port = if trailing.is_empty() {
            443u16
        } else if let Some(p_str) = trailing.strip_prefix(':') {
            let p = p_str
                .parse::<u16>()
                .map_err(|_| format!("Invalid port in URL: {p_str}"))?;
            if p == 0 {
                return Err("Invalid port 0 in URL.".into());
            }
            p
        } else {
            return Err("Invalid characters after IPv6 host in HTTPS URL.".into());
        };
        (format!("[{ipv6_host}]"), port)
    } else {
        match authority.split_once(':') {
            Some((h, p_str)) => {
                if h.is_empty() || p_str.contains(':') {
                    return Err("Invalid host or port in HTTPS URL.".into());
                }
                let p = p_str
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid port in URL: {p_str}"))?;
                if p == 0 {
                    return Err("Invalid port 0 in URL.".into());
                }
                (h.to_string(), p)
            }
            None => (authority.to_string(), 443u16),
        }
    };

    if host.is_empty() {
        return Err("Empty host in HTTPS URL.".into());
    }
    if !host.starts_with('[')
        && !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err("Invalid host characters in HTTPS URL.".into());
    }

    Ok((host, port, path_and_query))
}

struct WinHttpHandle(*mut core::ffi::c_void);
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn winhttp_get_bytes<F>(url: &str, extra_headers: &str, mut on_progress: F) -> Result<(u32, Vec<u8>), String>
where
    F: FnMut(u64, u64),
{
    let (host, port, path_query) = parse_https_url(url)?;

    let user_agent = to_wide_null(&format!("GhostUninstaller/{CURRENT_VERSION}"));
    let mut session = WinHttpHandle(unsafe {
        WinHttpOpen(
            user_agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        )
    });
    if session.0.is_null() {
        session = WinHttpHandle(unsafe {
            WinHttpOpen(
                user_agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                null(),
                null(),
                0,
            )
        });
    }
    if session.0.is_null() {
        return Err("WinHttpOpen failed — check Windows network stack.".into());
    }

    unsafe {
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
    }

    let wide_host = to_wide_null(&host);
    let conn = WinHttpHandle(unsafe { WinHttpConnect(session.0, wide_host.as_ptr(), port, 0) });
    if conn.0.is_null() {
        return Err(format!("Could not connect to {host}."));
    }

    let wide_verb = to_wide_null("GET");
    let wide_path = to_wide_null(&path_query);
    let req = WinHttpHandle(unsafe {
        WinHttpOpenRequest(
            conn.0,
            wide_verb.as_ptr(),
            wide_path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if req.0.is_null() {
        return Err("WinHttpOpenRequest failed.".into());
    }

    // Explicitly disallow HTTPS -> HTTP downgrade redirects
    let redirect_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
    unsafe {
        WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &redirect_policy as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }

    if !extra_headers.is_empty() {
        let wide_hdrs = to_wide_null(extra_headers);
        unsafe {
            WinHttpAddRequestHeaders(
                req.0,
                wide_hdrs.as_ptr(),
                u32::MAX,
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            );
        }
    }

    let sent = unsafe { WinHttpSendRequest(req.0, null(), 0, null_mut(), 0, 0, 0) };
    if sent == 0 {
        return Err("Network request failed (offline or blocked by firewall).".into());
    }

    let recvd = unsafe { WinHttpReceiveResponse(req.0, null_mut()) };
    if recvd == 0 {
        return Err("Did not receive HTTPS response from GitHub.".into());
    }

    let mut status_code: u32 = 0;
    let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
    let has_status = unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut _,
            &mut status_len,
            null_mut(),
        ) != 0
    };
    if !has_status {
        return Err("Failed to read HTTP status code from response.".into());
    }

    const MAX_DOWNLOAD_BYTES: usize = 64 * 1024 * 1024;

    let mut content_len: u32 = 0;
    let mut cl_size: u32 = std::mem::size_of::<u32>() as u32;
    let has_cl = unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut content_len as *mut u32 as *mut _,
            &mut cl_size,
            null_mut(),
        ) != 0
    };
    let total_bytes = if has_cl { content_len as u64 } else { 0 };
    if total_bytes > MAX_DOWNLOAD_BYTES as u64 {
        return Err("Response Content-Length exceeded 64 MB safety limit.".into());
    }

    let mut body = Vec::with_capacity((total_bytes as usize).min(16 * 1024 * 1024));
    let mut chunk = vec![0u8; 65_536];

    loop {
        let mut avail: u32 = 0;
        if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
            return Err("Connection interrupted while reading response.".into());
        }
        if avail == 0 {
            break;
        }
        if body.len().saturating_add(avail as usize) > MAX_DOWNLOAD_BYTES {
            return Err("Response exceeded 64 MB safety limit.".into());
        }

        let to_read = (avail as usize).min(chunk.len());
        let mut read_now: u32 = 0;
        let ok = unsafe {
            WinHttpReadData(
                req.0,
                chunk.as_mut_ptr() as *mut _,
                to_read as u32,
                &mut read_now,
            )
        };
        if ok == 0 {
            return Err("Failed while streaming update payload.".into());
        }
        if read_now == 0 {
            break;
        }
        if body.len().saturating_add(read_now as usize) > MAX_DOWNLOAD_BYTES {
            return Err("Response exceeded 64 MB safety limit.".into());
        }
        body.extend_from_slice(&chunk[..read_now as usize]);
        on_progress(body.len() as u64, total_bytes);
    }

    Ok((status_code, body))
}

/// Pure-Rust FIPS 180-4 SHA-256 lowercase hex digest (zero external crates, zero input copy).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let compress = |h: &mut [u32; 8], block: &[u8]| {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    };

    let chunks = data.chunks_exact(64);
    let rem = chunks.remainder();
    for block in chunks {
        compress(&mut h, block);
    }

    // Pad remainder into 1 or 2 final 64-byte blocks on the stack
    let mut tail = [0u8; 128];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;
    let total_tail_len = if rem.len() < 56 { 64 } else { 128 };
    let bit_len = (data.len() as u64).wrapping_mul(8);
    tail[total_tail_len - 8..total_tail_len].copy_from_slice(&bit_len.to_be_bytes());

    for block in tail[..total_tail_len].chunks_exact(64) {
        compress(&mut h, block);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}
