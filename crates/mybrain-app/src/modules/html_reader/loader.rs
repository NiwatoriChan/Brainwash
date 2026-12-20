//! Non-blocking HTTP/HTTPS fetcher, local `.html` reader, and image loader.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::modules::html_reader::state::HtmlSource;
use crate::modules::html_reader::url::percent_decode;

const MAX_HTML_BYTES: u64 = 5 * 1024 * 1024;
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct FetchResult {
    pub request_id: u64,
    pub source: HtmlSource,
    pub effective_url: Option<String>,
    pub result: Result<String, String>,
}

pub enum LoadedImage {
    Ok {
        url: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    Err {
        url: String,
    },
}

/// Fetches an HTTP or HTTPS URL using `curl` (with `wget` fallback), returning `(html, effective_url)`.
pub fn fetch_url_blocking(url: &str) -> Result<(String, String), String> {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(format!("Only http:// and https:// URLs are supported: {url}"));
    }

    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = std::env::temp_dir().join(format!("bw-html-{}-{seq}.tmp", std::process::id()));

    let curl_res = Command::new("curl")
        .args([
            "-sSL",
            "--max-time",
            "20",
            "--max-redirs",
            "8",
            "--max-filesize",
            "5242880",
            "-A",
            "Mozilla/5.0 (X11; Linux x86_64) Brainwash/0.2",
            "-H",
            "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            "-w",
            "%{http_code}\n%{url_effective}\n%{content_type}",
            "-o",
        ])
        .arg(&tmp_path)
        .arg(url)
        .output();

    match curl_res {
        Ok(out) => {
            let body_res = read_capped_file(&tmp_path);
            let _ = std::fs::remove_file(&tmp_path);

            let meta = String::from_utf8_lossy(&out.stdout);
            let mut lines = meta.lines();
            let http_code: u16 = lines
                .next()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            let effective_url = lines
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(url)
                .to_string();

            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(if stderr.is_empty() {
                    format!("Failed to fetch {url} (curl exited with {})", out.status)
                } else {
                    format!("Failed to fetch {url}: {stderr}")
                });
            }
            if http_code >= 400 {
                return Err(format!("HTTP {http_code} fetching {effective_url}"));
            }
            let html = body_res?;
            Ok((html, effective_url))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let _ = std::fs::remove_file(&tmp_path);
            fetch_url_wget(url)
        }
        Err(err) => {
            let _ = std::fs::remove_file(&tmp_path);
            Err(format!("Could not invoke curl: {err}"))
        }
    }
}

fn fetch_url_wget(url: &str) -> Result<(String, String), String> {
    let out = Command::new("wget")
        .args([
            "-qO-",
            "--timeout=20",
            "--max-redirect=8",
            "-U",
            "Mozilla/5.0 Brainwash/0.2",
        ])
        .arg(url)
        .output()
        .map_err(|e| format!("Neither curl nor wget is available: {e}"))?;

    if !out.status.success() {
        return Err(format!("Failed to fetch {url} (wget exited with {})", out.status));
    }
    let slice = if out.stdout.len() as u64 > MAX_HTML_BYTES {
        &out.stdout[..MAX_HTML_BYTES as usize]
    } else {
        &out.stdout
    };
    Ok((String::from_utf8_lossy(slice).into_owned(), url.to_string()))
}

/// Reads a local `.html` file up to 5 MiB.
pub fn read_local_html(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    read_capped_file(path)
}

fn read_capped_file(path: &Path) -> Result<String, String> {
    let file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mut buf = Vec::new();
    file.take(MAX_HTML_BYTES)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Loads and decodes a remote or local image referenced by an HTML page into RGBA pixels.
pub fn load_image_rgba(
    vault_root: &Path,
    local_base_dir: Option<&Path>,
    src: &str,
) -> Option<(u32, u32, Vec<u8>)> {
    let trimmed = src.trim();
    if trimmed.is_empty() || trimmed.to_ascii_lowercase().starts_with("data:") {
        return None;
    }

    let path = if trimmed.to_ascii_lowercase().starts_with("http://")
        || trimmed.to_ascii_lowercase().starts_with("https://")
    {
        let base = trimmed.split('?').next().unwrap_or(trimmed);
        if base.to_ascii_lowercase().ends_with(".svg") {
            return None;
        }
        fetch_remote_image(trimmed)?
    } else {
        resolve_local_image(vault_root, local_base_dir, trimmed)?
    };

    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        return None;
    }

    let img = image::ImageReader::open(&path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;

    const MAX_DIM: u32 = 1600;
    let img = if img.width() > MAX_DIM {
        let nh = ((img.height() as f64) * (MAX_DIM as f64 / img.width() as f64))
            .round()
            .max(1.0) as u32;
        img.resize_exact(MAX_DIM, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };

    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some((w, h, rgba.into_raw()))
}

fn resolve_local_image(
    vault_root: &Path,
    local_base_dir: Option<&Path>,
    src: &str,
) -> Option<PathBuf> {
    let stripped = src.strip_prefix("file://").unwrap_or(src);
    let stripped = stripped.split(['?', '#']).next().unwrap_or(stripped);
    let decoded = percent_decode(stripped);

    let mut candidates = Vec::new();
    if let Some(dir) = local_base_dir {
        candidates.push(dir.join(stripped));
        candidates.push(dir.join(&decoded));
    }
    candidates.push(vault_root.join(stripped));
    candidates.push(vault_root.join(&decoded));
    let direct = PathBuf::from(&decoded);
    if direct.is_absolute() {
        candidates.push(direct);
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn fetch_remote_image(url: &str) -> Option<PathBuf> {
    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("brainwash")
        .join("html_images");
    std::fs::create_dir_all(&cache_dir).ok()?;

    let hash = fnv1a_64(url);
    let cache_path = cache_dir.join(format!("{hash:016x}"));
    if cache_path
        .metadata()
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
    {
        return Some(cache_path);
    }

    let tmp_path = cache_dir.join(format!("{hash:016x}.{}.part", std::process::id()));
    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "15",
            "-A",
            "Mozilla/5.0 Brainwash/0.2",
            "-o",
        ])
        .arg(&tmp_path)
        .arg(url)
        .status()
        .ok()?;
    if !status.success() {
        let _ = std::fs::remove_file(&tmp_path);
        return None;
    }
    if std::fs::rename(&tmp_path, &cache_path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return None;
    }
    Some(cache_path)
}

fn fnv1a_64(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Opens a URL or local file path in the user's default system browser without blocking.
pub fn open_in_system_browser(target: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = Command::new(opener).arg(target).spawn();
}
