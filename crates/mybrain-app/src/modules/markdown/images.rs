//! Non-blocking background image loader, HTML `<img>` parser, and preview image widget.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use mybrain_core::markdown::{Block, Inline, parse_blocks, parse_inline};
use mybrain_core::note::NoteId;
use rune::{El, Pixels, el};

use crate::modules::markdown::state::MarkdownModule;
use crate::theme::{self, Tokens};

pub(super) enum LoadedImage {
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

pub(super) struct HtmlImg {
    pub(super) src: String,
    pub(super) alt: String,
    pub(super) width: Option<f32>,
}

impl MarkdownModule {
    pub fn poll_loaded_images(&mut self) -> bool {
        let items: Vec<LoadedImage> = {
            let Ok(mut q) = self.loaded_queue.lock() else {
                return false;
            };
            if q.is_empty() {
                return false;
            }
            std::mem::take(&mut *q)
        };

        let mut changed = false;
        for msg in items {
            match msg {
                LoadedImage::Ok {
                    url,
                    width,
                    height,
                    rgba,
                } => {
                    self.loading_images.remove(&url);
                    self.image_cache
                        .insert(url, (Pixels::from_rgba(width, height, rgba), width, height));
                    changed = true;
                }
                LoadedImage::Err { url } => {
                    self.loading_images.remove(&url);
                    self.missing_images.insert(url);
                    changed = true;
                }
            }
        }
        changed
    }

    pub fn ensure_images_loaded(&mut self, vault_root: &Path) {
        let mut urls: Vec<String> = Vec::new();
        let collect = |txt: &str, out: &mut Vec<String>| {
            if let Some(img) = parse_html_img(txt) {
                out.push(img.src);
            } else {
                for part in parse_inline(txt) {
                    if let Inline::Image { url, .. } = part {
                        out.push(url.to_string());
                    }
                }
            }
        };
        for lb in parse_blocks(&self.editor.text) {
            match lb.block {
                Block::Paragraph(p) => collect(p, &mut urls),
                Block::Heading { text: txt, .. } | Block::ListItem { text: txt, .. } => {
                    collect(txt, &mut urls);
                }
                Block::Quote(txt) => collect(&txt, &mut urls),
                _ => {}
            }
        }
        for url in urls {
            if self.image_cache.contains_key(&url)
                || self.loading_images.contains(&url)
                || self.missing_images.contains(&url)
            {
                continue;
            }
            self.loading_images.insert(url.clone());
            let queue = Arc::clone(&self.loaded_queue);
            let root = vault_root.to_path_buf();
            let note_id = self.active_note.clone();
            std::thread::spawn(move || {
                let res = load_image_rgba(&root, note_id.as_ref(), &url);
                let msg = match res {
                    Some((width, height, rgba)) => LoadedImage::Ok {
                        url,
                        width,
                        height,
                        rgba,
                    },
                    None => LoadedImage::Err { url },
                };
                if let Ok(mut q) = queue.lock() {
                    q.push(msg);
                }
            });
        }
    }

    pub(super) fn view_image(
        &self,
        url: &str,
        alt: &str,
        max_width: Option<f32>,
        t: &Tokens,
    ) -> El {
        if let Some((px, w, h)) = self.image_cache.get(url) {
            let max_w = max_width
                .unwrap_or(theme::READABLE_WIDTH - 48.0)
                .clamp(40.0, theme::READABLE_WIDTH - 48.0);
            let max_h = 600.0_f32;
            let mut disp_w = *w as f32;
            let mut disp_h = *h as f32;
            if disp_w > max_w && disp_w > 0.0 {
                let s = max_w / disp_w;
                disp_w *= s;
                disp_h *= s;
            }
            if disp_h > max_h && disp_h > 0.0 {
                let s = max_h / disp_h;
                disp_w *= s;
                disp_h *= s;
            }
            return el()
                .w(disp_w.max(1.0))
                .h(disp_h.max(1.0))
                .radius(t.radius_sm)
                .clip_rounded(t.radius_sm)
                .border(1.0, t.card_border)
                .pixels(px);
        }

        if self.loading_images.contains(url) {
            let label = if !alt.is_empty() {
                format!("Loading {alt}…")
            } else {
                "Loading image…".to_string()
            };
            return theme::pill(t, label, t.field, t.text_faint);
        }

        let label = if !alt.is_empty() {
            format!("🖼 {alt}")
        } else {
            format!("🖼 {url}")
        };
        theme::pill(t, label, t.field, t.text_dim)
    }
}

pub(super) fn parse_html_img(line: &str) -> Option<HtmlImg> {
    let trimmed = line.trim();
    if trimmed.len() < 7 || !trimmed.ends_with('>') {
        return None;
    }
    let lower_head: String = trimmed.chars().take(5).collect::<String>().to_ascii_lowercase();
    if !lower_head.starts_with("<img") {
        return None;
    }
    let after_tag = trimmed.chars().nth(4)?;
    if !after_tag.is_ascii_whitespace() && after_tag != '/' {
        return None;
    }
    let src = extract_html_attr(trimmed, "src")?;
    let alt = extract_html_attr(trimmed, "alt").unwrap_or_default();
    let width = extract_html_attr(trimmed, "width")
        .and_then(|w| w.trim_end_matches("px").trim().parse::<f32>().ok())
        .filter(|&w| w > 0.0);
    Some(HtmlImg { src, alt, width })
}

fn extract_html_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let orig = tag.as_bytes();
    let nbytes = name.as_bytes();
    let mut i = 0;
    while i + nbytes.len() + 1 < bytes.len() {
        if bytes[i..i + nbytes.len()] == *nbytes {
            let before_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
            if before_ok {
                let mut j = i + nbytes.len();
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'=' {
                    j += 1;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j >= orig.len() {
                        return None;
                    }
                    if orig[j] == b'"' || orig[j] == b'\'' {
                        let quote = orig[j];
                        let start = j + 1;
                        let end = orig[start..].iter().position(|&b| b == quote)?;
                        return Some(tag[start..start + end].to_string());
                    } else {
                        let start = j;
                        let end = orig[start..]
                            .iter()
                            .position(|&b| b.is_ascii_whitespace() || b == b'>' || b == b'/')
                            .unwrap_or(orig.len() - start);
                        return Some(tag[start..start + end].to_string());
                    }
                }
            }
        }
        i += 1;
    }
    None
}

pub(super) fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn resolve_image_path(
    vault_root: &Path,
    active_note: Option<&NoteId>,
    url: &str,
) -> Option<PathBuf> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("data:")
        || trimmed.starts_with(":/")
    {
        return None;
    }

    let stripped = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    let decoded = percent_decode(stripped);

    let mut candidates = vec![vault_root.join(stripped), vault_root.join(&decoded)];

    if let Some(note_id) = active_note {
        let note_path = vault_root.join(format!("{}.md", note_id.as_str()));
        if let Some(parent) = note_path.parent() {
            candidates.push(parent.join(stripped));
            candidates.push(parent.join(&decoded));
        }
    }

    let direct = PathBuf::from(&decoded);
    if direct.is_absolute() {
        candidates.push(direct);
    }

    candidates.into_iter().find(|p| p.is_file())
}

fn fnv1a_64(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn fetch_remote_image(url: &str) -> Option<PathBuf> {
    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("brainwash")
        .join("images");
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

fn load_image_rgba(
    vault_root: &Path,
    active_note: Option<&NoteId>,
    url: &str,
) -> Option<(u32, u32, Vec<u8>)> {
    let trimmed = url.trim();
    let path = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let base = trimmed.split('?').next().unwrap_or(trimmed);
        if base.to_ascii_lowercase().ends_with(".svg") {
            return None;
        }
        fetch_remote_image(trimmed)?
    } else {
        resolve_image_path(vault_root, active_note, trimmed)?
    };

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "svg" {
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
