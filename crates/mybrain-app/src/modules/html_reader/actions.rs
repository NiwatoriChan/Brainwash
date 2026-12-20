//! Bookmarks, external launch, vault clipping/file creation, and async image loading.

use std::path::Path;
use std::sync::Arc;

use chrono::Local;
use mybrain_core::note::NoteId;
use rune::Pixels;

use crate::modules::ModuleContext;
use crate::modules::html_reader::loader::{self, LoadedImage, load_image_rgba};
use crate::modules::html_reader::parser::{HtmlBlock, HtmlInline, document_to_markdown};
use crate::modules::html_reader::state::{Bookmark, HtmlReaderModule, HtmlSource};
use crate::modules::html_reader::url::sanitize_title_for_file;

impl HtmlReaderModule {
    pub fn is_bookmarked(&self) -> bool {
        let Some(target) = self.current_bookmark_target() else {
            return false;
        };
        self.config.bookmarks.iter().any(|b| b.target == target)
    }

    fn current_bookmark_target(&self) -> Option<String> {
        self.effective_url
            .clone()
            .or_else(|| self.source.as_ref().map(HtmlSource::display_target))
    }

    pub fn toggle_bookmark(&mut self, ctx: &mut ModuleContext) {
        let Some(target) = self.current_bookmark_target() else {
            return;
        };
        if let Some(pos) = self.config.bookmarks.iter().position(|b| b.target == target) {
            self.config.bookmarks.remove(pos);
            ctx.toast("Removed bookmark");
        } else {
            let title = self
                .document
                .as_ref()
                .map(|d| d.title.clone())
                .unwrap_or_else(|| target.clone());
            self.config.bookmarks.push(Bookmark { title, target });
            ctx.toast("Saved bookmark");
        }
        self.save_config(ctx);
    }

    pub fn remove_bookmark(&mut self, target: &str, ctx: &mut ModuleContext) {
        let before = self.config.bookmarks.len();
        self.config.bookmarks.retain(|b| b.target != target);
        if self.config.bookmarks.len() != before {
            self.save_config(ctx);
        }
    }

    pub fn open_external(&self) {
        if let Some(target) = self.current_bookmark_target() {
            loader::open_in_system_browser(&target);
        }
    }

    pub fn save_as_markdown_note(&mut self, ctx: &mut ModuleContext) {
        let Some(doc) = self.document.as_ref() else {
            ctx.toast("No HTML page loaded to save");
            return;
        };
        let stem = sanitize_title_for_file(&doc.title);
        let note_id = resolve_unique_note_id(ctx, "Web Clips", &stem);
        let src_str = self.current_bookmark_target().unwrap_or_default();
        let clipped_at = Local::now().format("%Y-%m-%d %H:%M").to_string();
        let safe_title = doc.title.replace('"', "'");
        let md_body = document_to_markdown(doc);
        let content = format!(
            "---\ntitle: \"{safe_title}\"\nsource: \"{src_str}\"\nclipped_at: \"{clipped_at}\"\n---\n\n{md_body}\n"
        );
        match ctx.vault.create(note_id.clone(), &content) {
            Ok(_) => {
                ctx.rebuild_index();
                ctx.open_note(note_id.clone());
                ctx.activate_module("core.markdown");
                ctx.toast(format!("Clipped to {}", note_id.as_str()));
            }
            Err(e) => {
                ctx.toast(format!("Failed to save clip: {e}"));
            }
        }
    }

    pub fn save_html_to_vault(&mut self, ctx: &mut ModuleContext) {
        if self.raw_html.is_empty() {
            ctx.toast("No HTML content to save");
            return;
        }
        let raw_title = self
            .document
            .as_ref()
            .map(|d| d.title.as_str())
            .unwrap_or("Web Clip");
        let stem = sanitize_title_for_file(raw_title);
        let rel = resolve_unique_vault_file(ctx.vault.root(), "Web Clips", &stem, "html");
        let abs = ctx.vault.root().join(&rel);
        if let Some(parent) = abs.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&abs, self.raw_html.as_bytes()) {
            Ok(()) => ctx.toast(format!("Saved {rel}")),
            Err(e) => ctx.toast(format!("Failed to save HTML: {e}")),
        }
    }

    pub fn create_html_file(&mut self, folder: Option<&str>, ctx: &mut ModuleContext) {
        let base_folder = folder.unwrap_or("");
        let rel = resolve_unique_vault_file(ctx.vault.root(), base_folder, "Untitled", "html");
        let abs = ctx.vault.root().join(&rel);
        if let Some(parent) = abs.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let starter = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Untitled HTML Page</title>
</head>
<body>
  <article>
    <h1>Untitled HTML Page</h1>
    <p>Edit this file in your editor, then click Reload in Brainwash HTML Reader to view your changes.</p>
  </article>
</body>
</html>
"#;
        match std::fs::write(&abs, starter.as_bytes()) {
            Ok(()) => {
                self.open_vault_file(&rel, ctx, true);
                ctx.toast(format!("Created {rel}"));
            }
            Err(e) => ctx.toast(format!("Failed to create HTML file: {e}")),
        }
    }

    pub(super) fn clear_image_state(&mut self) {
        self.image_cache.clear();
        self.loading_images.clear();
        self.missing_images.clear();
    }

    pub fn ensure_images_loaded(&mut self, vault_root: &Path) {
        let Some(doc) = self.document.as_ref() else {
            return;
        };
        let mut urls: Vec<String> = Vec::new();
        for block in &doc.blocks {
            match block {
                HtmlBlock::Image { src, .. } => urls.push(src.clone()),
                HtmlBlock::Heading { inlines, .. }
                | HtmlBlock::Paragraph(inlines)
                | HtmlBlock::Quote(inlines) => collect_inline_images(inlines, &mut urls),
                HtmlBlock::List { items, .. } => {
                    for item in items {
                        collect_inline_images(&item.inlines, &mut urls);
                    }
                }
                _ => {}
            }
        }

        let local_base = self
            .source
            .as_ref()
            .and_then(|s| s.local_base_dir(vault_root));

        for url in urls.into_iter().take(48) {
            if self.image_cache.contains_key(&url)
                || self.loading_images.contains(&url)
                || self.missing_images.contains(&url)
            {
                continue;
            }
            self.loading_images.insert(url.clone());
            let queue = Arc::clone(&self.image_queue);
            let root = vault_root.to_path_buf();
            let base_dir = local_base.clone();
            std::thread::spawn(move || {
                let res = load_image_rgba(&root, base_dir.as_deref(), &url);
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

    pub fn poll_loaded_images(&mut self) -> bool {
        let items: Vec<LoadedImage> = {
            let Ok(mut q) = self.image_queue.lock() else {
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
}

fn collect_inline_images(inlines: &[HtmlInline], out: &mut Vec<String>) {
    for part in inlines {
        if let HtmlInline::Image { src, .. } = part {
            out.push(src.clone());
        }
    }
}

fn resolve_unique_note_id(ctx: &ModuleContext, folder: &str, stem: &str) -> NoteId {
    let base = format!("{folder}/{stem}");
    if let Ok(id) = NoteId::new(&base) {
        if !ctx.vault.contains(&id) {
            return id;
        }
    }
    for n in 2..1000 {
        let candidate = format!("{folder}/{stem} {n}");
        if let Ok(id) = NoteId::new(&candidate) {
            if !ctx.vault.contains(&id) {
                return id;
            }
        }
    }
    NoteId::new("Web Clips/Web Clip").unwrap()
}

fn resolve_unique_vault_file(vault_root: &Path, folder: &str, stem: &str, ext: &str) -> String {
    let prefix = if folder.trim().is_empty() {
        String::new()
    } else {
        format!("{}/", folder.trim_matches('/'))
    };
    let first = format!("{prefix}{stem}.{ext}");
    if !vault_root.join(&first).exists() {
        return first;
    }
    for n in 2..1000 {
        let candidate = format!("{prefix}{stem} {n}.{ext}");
        if !vault_root.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{prefix}{stem}-{}.{ext}", std::process::id())
}
