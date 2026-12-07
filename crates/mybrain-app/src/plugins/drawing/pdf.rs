//! PDF inspection, background rasterization, texture caching, and PDF import helpers.

use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui::{self, pos2, Align2, Color32, CornerRadius, FontId, Rect, Stroke};
use mybrain_core::drawing::{NotefulDocument, PdfBackground};

use crate::plugins::PluginContext;

use super::DrawingPlugin;

const MAX_PDF_CACHE_TEXTURES: usize = 24;

impl DrawingPlugin {
    /// Inspect a PDF file to extract total page count and dimensions (width, height in points).
    pub fn inspect_pdf_file(path: &Path) -> (usize, [f32; 2]) {
        // 1. Try running pdfinfo
        if let Ok(output) = Command::new("pdfinfo").arg(path).output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                let mut page_count: usize = 1;
                let mut dimensions: [f32; 2] = [595.0, 842.0];

                for line in text.lines() {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("Pages:") {
                        if let Ok(cnt) = rest.trim().parse::<usize>() {
                            page_count = cnt.max(1);
                        }
                    } else if let Some(rest) = trimmed.strip_prefix("Page size:") {
                        let parts: Vec<&str> = rest.split_whitespace().collect();
                        if parts.len() >= 3 && parts[1] == "x" {
                            if let (Ok(w), Ok(h)) = (parts[0].parse::<f32>(), parts[2].parse::<f32>()) {
                                dimensions = [w.max(100.0), h.max(100.0)];
                            }
                        }
                    }
                }
                return (page_count, dimensions);
            }
        }

        // 2. Pure-Rust fallback: parse PDF markers
        if let Ok(bytes) = std::fs::read(path) {
            let content = String::from_utf8_lossy(&bytes);
            let mut page_count = 1;
            let mut dimensions = [595.0, 842.0];

            if let Some(idx) = content.find("/Count ") {
                let after = &content[idx + 7..];
                let num_str: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(cnt) = num_str.parse::<usize>() {
                    if cnt > 0 {
                        page_count = cnt;
                    }
                }
            } else {
                let page_markers = content
                    .match_indices("/Type /Page")
                    .filter(|(i, _)| !content[*i..].starts_with("/Type /Pages"))
                    .count();
                if page_markers > 0 {
                    page_count = page_markers;
                }
            }

            if let Some(idx) = content.find("/MediaBox") {
                if let Some(start_bracket) = content[idx..].find('[') {
                    if let Some(end_bracket) = content[idx + start_bracket..].find(']') {
                        let box_str =
                            &content[idx + start_bracket + 1..idx + start_bracket + end_bracket];
                        let nums: Vec<f32> = box_str
                            .split_whitespace()
                            .filter_map(|s| s.parse::<f32>().ok())
                            .collect();
                        if nums.len() == 4 {
                            let w = (nums[2] - nums[0]).abs();
                            let h = (nums[3] - nums[1]).abs();
                            if w > 50.0 && h > 50.0 {
                                dimensions = [w, h];
                            }
                        }
                    }
                }
            }

            return (page_count, dimensions);
        }

        (1, [595.0, 842.0])
    }

    /// Rasterize a PDF page into raw RGBA bytes `(width, height, pixels)` using `pdftoppm`.
    pub(super) fn rasterize_pdf_page_rgba(
        abs_pdf_path: &Path,
        page_number: usize,
    ) -> Option<(usize, usize, Vec<u8>)> {
        use std::time::SystemTime;

        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp_stem = format!("brainwash_pdf_{}_{}_{}", std::process::id(), page_number, nanos);
        let temp_dir = std::env::temp_dir();
        let temp_prefix = temp_dir.join(&temp_stem);
        let expected_png = temp_dir.join(format!("{}.png", temp_stem));

        let output = Command::new("pdftoppm")
            .arg("-png")
            .arg("-singlefile")
            .arg("-r")
            .arg("150")
            .arg("-f")
            .arg(page_number.to_string())
            .arg("-l")
            .arg(page_number.to_string())
            .arg(abs_pdf_path)
            .arg(&temp_prefix)
            .output();

        if let Ok(out) = output {
            if out.status.success() && expected_png.exists() {
                if let Ok(bytes) = std::fs::read(&expected_png) {
                    let _ = std::fs::remove_file(&expected_png);
                    if let Ok(dynamic_img) = image::load_from_memory(&bytes) {
                        let rgba = dynamic_img.to_rgba8();
                        let (w, h) = rgba.dimensions();
                        return Some((w as usize, h as usize, rgba.into_raw()));
                    }
                }
            }
        }

        if expected_png.exists() {
            let _ = std::fs::remove_file(&expected_png);
        }
        None
    }

    /// Rasterize a specific PDF page synchronously to an egui texture using `pdftoppm`.
    pub fn rasterize_pdf_page(
        ctx: &egui::Context,
        abs_pdf_path: &Path,
        page_number: usize,
    ) -> Option<egui::TextureHandle> {
        let (w, h, raw) = Self::rasterize_pdf_page_rgba(abs_pdf_path, page_number)?;
        let color_img = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
        Some(ctx.load_texture(
            format!("pdf_tex_{}_{}", abs_pdf_path.display(), page_number),
            color_img,
            egui::TextureOptions::LINEAR,
        ))
    }

    /// Drain completed background PDF rasterizations into the bounded texture cache,
    /// and kick off a background worker if the active page needs rendering.
    pub(super) fn poll_and_request_pdf_texture(
        &mut self,
        egui_ctx: &egui::Context,
        ctx: &PluginContext,
    ) {
        // 1. Drain completed jobs
        let mut completed = Vec::new();
        if let Ok(rx) = self.pdf_rx.lock() {
            while let Ok(msg) = rx.try_recv() {
                completed.push(msg);
            }
        }

        for (key, res) in completed {
            self.pdf_pending.remove(&key);
            if let Some((w, h, raw)) = res {
                let color_img = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
                let tex = egui_ctx.load_texture(
                    format!("pdf_tex_{}_{}", key.0, key.1),
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                self.insert_pdf_texture(key, tex);
            } else {
                self.pdf_failed.insert(key);
            }
        }

        // 2. Request active page if not cached / pending / failed
        if let Some(pdf_bg) = self
            .doc
            .pages
            .get(self.active_page_idx)
            .and_then(|p| p.pdf_background.as_ref())
        {
            let key = (pdf_bg.pdf_path.clone(), pdf_bg.page_number);
            if self.pdf_texture_cache.contains_key(&key) {
                self.touch_pdf_lru(&key);
                return;
            }
            if self.pdf_pending.contains(&key) || self.pdf_failed.contains(&key) {
                return;
            }

            let abs_pdf_path = if Path::new(&pdf_bg.pdf_path).is_absolute() {
                PathBuf::from(&pdf_bg.pdf_path)
            } else {
                ctx.vault.root().join(&pdf_bg.pdf_path)
            };

            if !abs_pdf_path.exists() {
                self.pdf_failed.insert(key);
                return;
            }

            self.pdf_pending.insert(key.clone());
            let tx = self.pdf_tx.clone();
            let page_num = pdf_bg.page_number;
            let ctx_clone = egui_ctx.clone();
            std::thread::spawn(move || {
                let rgba = Self::rasterize_pdf_page_rgba(&abs_pdf_path, page_num);
                let _ = tx.send((key, rgba));
                ctx_clone.request_repaint();
            });
        }
    }

    fn touch_pdf_lru(&mut self, key: &(String, usize)) {
        if let Some(pos) = self.pdf_lru_order.iter().position(|k| k == key) {
            self.pdf_lru_order.remove(pos);
        }
        self.pdf_lru_order.push_back(key.clone());
    }

    fn insert_pdf_texture(&mut self, key: (String, usize), tex: egui::TextureHandle) {
        if let Entry::Occupied(mut occ) = self.pdf_texture_cache.entry(key.clone()) {
            occ.insert(tex);
            self.touch_pdf_lru(&key);
            return;
        }
        while self.pdf_texture_cache.len() >= MAX_PDF_CACHE_TEXTURES {
            if let Some(oldest) = self.pdf_lru_order.pop_front() {
                self.pdf_texture_cache.remove(&oldest);
            } else {
                break;
            }
        }
        self.pdf_texture_cache.insert(key.clone(), tex);
        self.pdf_lru_order.push_back(key);
    }

    /// Render clean vector placeholder for a PDF page while rendering or when `pdftoppm` is unavailable.
    pub(super) fn draw_pdf_fallback_background(
        painter: &egui::Painter,
        rect: Rect,
        pdf_bg: &PdfBackground,
        zoom: f32,
        night_mode: bool,
        is_pending: bool,
    ) {
        let text_color = if night_mode {
            Color32::from_rgb(200, 205, 215)
        } else {
            Color32::from_rgb(50, 55, 65)
        };
        let line_color = if night_mode {
            Color32::from_rgb(45, 50, 60)
        } else {
            Color32::from_rgb(225, 230, 238)
        };
        let header_bg = if night_mode {
            Color32::from_rgb(30, 34, 42)
        } else {
            Color32::from_rgb(240, 243, 248)
        };

        // Header band
        let header_h = 36.0 * zoom;
        let header_rect = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.min.y + header_h));
        painter.rect_filled(header_rect, CornerRadius::same(4), header_bg);
        painter.line_segment(
            [header_rect.left_bottom(), header_rect.right_bottom()],
            Stroke::new(1.0, line_color),
        );

        // Document title & page counter
        painter.text(
            pos2(rect.min.x + 16.0 * zoom, rect.min.y + header_h * 0.5),
            Align2::LEFT_CENTER,
            format!("📄 {} — Page {} of {}", pdf_bg.title, pdf_bg.page_number, pdf_bg.total_pages),
            FontId::proportional(12.0 * zoom),
            text_color,
        );

        // Document margins & simulated text baseline guides
        let margin_x = 40.0 * zoom;
        let mut y = rect.min.y + header_h + 30.0 * zoom;
        while y < rect.max.y - 40.0 * zoom {
            painter.line_segment(
                [pos2(rect.min.x + margin_x, y), pos2(rect.max.x - margin_x, y)],
                Stroke::new(0.5, line_color),
            );
            y += 24.0 * zoom;
        }

        let subtitle = if is_pending {
            "Rendering PDF page…"
        } else {
            "(Vector annotation canvas)"
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("PDF Document: {}\n{}", pdf_bg.title, subtitle),
            FontId::proportional(14.0 * zoom),
            if night_mode {
                Color32::from_rgb(70, 75, 85)
            } else {
                Color32::from_rgb(180, 185, 195)
            },
        );
    }

    /// Import a PDF file into Drawing Documents:
    /// Either creates a new drawing notebook (1 drawing page per PDF page)
    /// or appends the PDF pages to the currently active drawing notebook.
    pub fn import_pdf(
        &mut self,
        pdf_path_or_rel: &str,
        as_new_doc: bool,
        ctx: &mut PluginContext,
    ) -> Result<String, String> {
        let clean_path = pdf_path_or_rel.trim();
        if clean_path.is_empty() {
            return Err("Please specify a PDF file path".to_string());
        }

        let abs_path = if Path::new(clean_path).is_absolute() {
            PathBuf::from(clean_path)
        } else {
            ctx.vault.root().join(clean_path)
        };

        if !abs_path.exists() {
            return Err(format!("PDF file not found: {}", abs_path.display()));
        }

        // Determine vault-relative path and title
        let (vault_rel_path, title) = if let Ok(rel) = abs_path.strip_prefix(ctx.vault.root()) {
            let rel_str = rel.to_string_lossy().to_string();
            let title = abs_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("PDF Document")
                .to_string();
            (rel_str, title)
        } else {
            let file_name = abs_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("document.pdf");
            let target_dir = ctx.vault.root().join("PDFs");
            let _ = std::fs::create_dir_all(&target_dir);
            let target_path = target_dir.join(file_name);
            if let Err(e) = std::fs::copy(&abs_path, &target_path) {
                return Err(format!("Failed to copy PDF into vault: {e}"));
            }
            let rel_str = format!("PDFs/{}", file_name);
            let title = abs_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("PDF Document")
                .to_string();
            (rel_str, title)
        };

        let (page_count, size) = Self::inspect_pdf_file(&abs_path);

        if as_new_doc || self.active_path.is_none() {
            let doc = NotefulDocument::create_from_pdf(&title, &vault_rel_path, page_count, size);
            let safe_title = title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
            let drawing_rel_path =
                unique_drawing_path(ctx.vault.root(), &format!("Notebooks/{safe_title}.drawing"));
            ctx.vault
                .save_drawing(&drawing_rel_path, &doc)
                .map_err(|e| e.to_string())?;
            self.open_notebook(&drawing_rel_path, ctx);
            ctx.toast(format!("Imported PDF '{}' ({} pages)", title, page_count));
            Ok(drawing_rel_path)
        } else {
            self.push_undo_snapshot();
            let added = self.doc.append_pdf_pages(&vault_rel_path, page_count, size);
            self.dirty = true;
            self.save_notebook(ctx);
            ctx.toast(format!("Appended {} PDF pages to '{}'", added, self.doc.title));
            Ok(self.active_path.clone().unwrap_or_default())
        }
    }
}

pub(super) fn unique_drawing_path(vault_root: &Path, initial_rel: &str) -> String {
    let p = vault_root.join(initial_rel);
    if !p.exists() {
        return initial_rel.to_string();
    }
    let parent = Path::new(initial_rel).parent().unwrap_or_else(|| Path::new(""));
    let stem = Path::new(initial_rel)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Notebook");
    let ext = Path::new(initial_rel)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("drawing");

    let mut counter = 2;
    loop {
        let candidate = if parent.as_os_str().is_empty() {
            format!("{stem} {counter}.{ext}")
        } else {
            format!("{}/{stem} {counter}.{ext}", parent.display())
        };
        if !vault_root.join(&candidate).exists() {
            return candidate;
        }
        counter += 1;
    }
}
