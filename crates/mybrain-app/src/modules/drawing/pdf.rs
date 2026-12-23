//! PDF inspection and page rasterization helpers for the Drawing module.

use std::path::{Path, PathBuf};
use std::process::Command;

use mybrain_core::drawing::PdfBackground;
use rune::Pixels;

use crate::modules::drawing::state::DrawingModule;
use crate::modules::drawing::stroke::rand_id;

impl DrawingModule {
    pub(super) fn ensure_pdf_pixels(&mut self, vault_root: &Path, bg: &PdfBackground) {
        let key = (bg.pdf_path.clone(), bg.page_number);
        if self.pdf_cache.contains_key(&key) {
            return;
        }
        let abs = if Path::new(&bg.pdf_path).is_absolute() {
            PathBuf::from(&bg.pdf_path)
        } else {
            vault_root.join(&bg.pdf_path)
        };
        if let Some(px) = render_pdf_page_pixels(&abs, bg.page_number) {
            self.pdf_cache.insert(key, px);
        }
    }
}

/// Inspect a PDF file for `(page_count, width_pt, height_pt)` using `pdfinfo` with pure-Rust fallback.
pub fn inspect_pdf_file(path: &Path) -> Option<(usize, f32, f32)> {
    if let Ok(out) = Command::new("pdfinfo").arg(path).output() {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let mut pages = 0usize;
            let mut w = 612.0_f32;
            let mut h = 792.0_f32;
            for line in stdout.lines() {
                if let Some(rest) = line.strip_prefix("Pages:") {
                    pages = rest.trim().parse().unwrap_or(0);
                } else if let Some(rest) = line.strip_prefix("Page size:") {
                    let parts: Vec<&str> = rest.split_whitespace().collect();
                    if parts.len() >= 3 && parts[1] == "x" {
                        w = parts[0].parse().unwrap_or(612.0);
                        h = parts[2].parse().unwrap_or(792.0);
                    }
                }
            }
            if pages > 0 {
                return Some((pages, w, h));
            }
        }
    }
    inspect_pdf_fallback(path)
}

pub fn inspect_pdf_fallback(path: &Path) -> Option<(usize, f32, f32)> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut pages = 0usize;
    if let Some(pos) = text.find("/Count ") {
        let digits: String = text[pos + 7..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        pages = digits.parse().unwrap_or(0);
    }
    let mut w = 612.0_f32;
    let mut h = 792.0_f32;
    if let Some(pos) = text.find("/MediaBox") {
        if let (Some(lb), Some(rb)) = (text[pos..].find('['), text[pos..].find(']')) {
            let inner = &text[pos + lb + 1..pos + rb];
            let nums: Vec<f32> = inner
                .split_whitespace()
                .filter_map(|s| s.parse().ok())
                .collect();
            if nums.len() >= 4 {
                w = (nums[2] - nums[0]).abs().max(100.0);
                h = (nums[3] - nums[1]).abs().max(100.0);
            }
        }
    }
    (pages > 0).then_some((pages, w, h))
}

fn render_pdf_page_pixels(path: &Path, page_number: usize) -> Option<Pixels> {
    let cache_dir = crate::platform::cache_dir().join("pdf");
    let _ = std::fs::create_dir_all(&cache_dir);
    let tmp = cache_dir.join(format!(
        "bw-pdf-{}-{}-{}",
        std::process::id(),
        page_number,
        rand_id()
    ));
    let status = Command::new("pdftoppm")
        .args(["-png", "-singlefile", "-r", "150", "-f"])
        .arg(page_number.to_string())
        .arg("-l")
        .arg(page_number.to_string())
        .arg(path)
        .arg(&tmp)
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    let png_path = tmp.with_extension("png");
    let img = image::open(&png_path).ok()?.to_rgba8();
    let _ = std::fs::remove_file(&png_path);
    let (w, h) = img.dimensions();
    Some(Pixels::from_rgba(w, h, img.into_raw()))
}
