//! State, configuration, navigation history, and async fetch polling for HTML Reader.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mybrain_core::settings::AppSettings;
use rune::{Pixels, TextEdit};
use serde::{Deserialize, Serialize};

use crate::modules::ModuleContext;
use crate::modules::html_reader::ID;
use crate::modules::html_reader::loader::{self, FetchResult, LoadedImage, fetch_url_blocking, read_local_html};
use crate::modules::html_reader::parser::{HtmlDocument, parse_html};
use crate::modules::html_reader::url::{InputTarget, classify_input, resolve_local_href, resolve_url};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReaderMode {
    Reader,
    Full,
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HtmlSource {
    Url(String),
    VaultFile(String),
    LocalFile(PathBuf),
}

impl HtmlSource {
    pub fn display_target(&self) -> String {
        match self {
            HtmlSource::Url(u) => u.clone(),
            HtmlSource::VaultFile(rel) => rel.clone(),
            HtmlSource::LocalFile(p) => p.display().to_string(),
        }
    }

    pub fn base_url(&self) -> Option<&str> {
        match self {
            HtmlSource::Url(u) => Some(u.as_str()),
            HtmlSource::VaultFile(_) | HtmlSource::LocalFile(_) => None,
        }
    }

    pub fn local_base_dir(&self, vault_root: &Path) -> Option<PathBuf> {
        match self {
            HtmlSource::Url(_) => None,
            HtmlSource::VaultFile(rel) => vault_root.join(rel).parent().map(Path::to_path_buf),
            HtmlSource::LocalFile(p) => p.parent().map(Path::to_path_buf),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HtmlReaderConfig {
    pub default_mode: ReaderMode,
    pub reader_font_size: f32,
    pub bookmarks: Vec<Bookmark>,
}

impl Default for HtmlReaderConfig {
    fn default() -> Self {
        Self {
            default_mode: ReaderMode::Reader,
            reader_font_size: 15.0,
            bookmarks: Vec::new(),
        }
    }
}

pub struct HtmlReaderModule {
    pub url_input: TextEdit,
    pub source: Option<HtmlSource>,
    pub effective_url: Option<String>,
    pub raw_html: String,
    pub document: Option<HtmlDocument>,
    pub mode: ReaderMode,
    pub loading: bool,
    pub loading_target: Option<String>,
    pub error: Option<String>,
    pub history: Vec<HtmlSource>,
    pub history_idx: usize,
    pub config: HtmlReaderConfig,
    pub(super) active_request_id: u64,
    pub(super) pending_push_history: bool,
    pub(super) fetch_queue: Arc<Mutex<Vec<FetchResult>>>,
    pub(super) image_cache: HashMap<String, (Pixels, u32, u32)>,
    pub(super) loading_images: HashSet<String>,
    pub(super) missing_images: HashSet<String>,
    pub(super) image_queue: Arc<Mutex<Vec<LoadedImage>>>,
}

impl Default for HtmlReaderModule {
    fn default() -> Self {
        Self::new()
    }
}

impl HtmlReaderModule {
    pub fn new() -> Self {
        Self {
            url_input: TextEdit::new(""),
            source: None,
            effective_url: None,
            raw_html: String::new(),
            document: None,
            mode: ReaderMode::Reader,
            loading: false,
            loading_target: None,
            error: None,
            history: Vec::new(),
            history_idx: 0,
            config: HtmlReaderConfig::default(),
            active_request_id: 0,
            pending_push_history: false,
            fetch_queue: Arc::new(Mutex::new(Vec::new())),
            image_cache: HashMap::new(),
            loading_images: HashSet::new(),
            missing_images: HashSet::new(),
            image_queue: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn from_settings(settings: &AppSettings) -> Self {
        let mut module = Self::new();
        module.load_config(settings);
        module
    }

    pub fn load_config(&mut self, settings: &AppSettings) {
        if let Some(val) = settings.plugin_configs.get(ID) {
            if let Ok(cfg) = serde_json::from_value::<HtmlReaderConfig>(val.clone()) {
                self.mode = cfg.default_mode;
                self.config = cfg;
                self.config.reader_font_size = self.config.reader_font_size.clamp(12.0, 22.0);
            }
        }
    }

    pub fn save_config(&self, ctx: &mut ModuleContext) {
        ctx.set_config(ID, &self.config);
    }

    pub fn open_input(&mut self, raw: &str, ctx: &mut ModuleContext) {
        let target = classify_input(raw, ctx.vault.root());
        match target {
            InputTarget::Url(url) => {
                self.open_url(url, true);
                ctx.activate_module(ID);
            }
            InputTarget::VaultFile(rel) => {
                self.open_vault_file(&rel, ctx, true);
            }
            InputTarget::LocalFile(path) => {
                self.open_local_file(path, ctx, true);
            }
            InputTarget::Unsupported(msg) => {
                self.error = Some(msg);
                ctx.activate_module(ID);
            }
        }
    }

    pub fn open_url(&mut self, url: String, push_history: bool) {
        self.active_request_id = self.active_request_id.wrapping_add(1);
        let request_id = self.active_request_id;
        self.pending_push_history = push_history;
        self.loading = true;
        self.loading_target = Some(url.clone());
        self.error = None;
        self.url_input = TextEdit::new(url.clone());

        let queue = Arc::clone(&self.fetch_queue);
        let source = HtmlSource::Url(url.clone());
        std::thread::spawn(move || {
            let outcome = fetch_url_blocking(&url);
            let msg = match outcome {
                Ok((html, eff_url)) => FetchResult {
                    request_id,
                    source,
                    effective_url: Some(eff_url),
                    result: Ok(html),
                },
                Err(err) => FetchResult {
                    request_id,
                    source,
                    effective_url: None,
                    result: Err(err),
                },
            };
            if let Ok(mut q) = queue.lock() {
                q.push(msg);
            }
        });
    }

    pub fn open_vault_file(
        &mut self,
        rel_path: &str,
        ctx: &mut ModuleContext,
        push_history: bool,
    ) -> bool {
        let normalized = rel_path.replace('\\', "/");
        let abs = ctx.vault.root().join(&normalized);
        match read_local_html(&abs) {
            Ok(html) => {
                let src = HtmlSource::VaultFile(normalized.clone());
                self.apply_loaded_document(src, None, html, push_history, ctx.vault.root());
                ctx.activate_module(ID);
                true
            }
            Err(err) => {
                self.loading = false;
                self.loading_target = None;
                self.error = Some(err);
                self.url_input = TextEdit::new(normalized);
                ctx.activate_module(ID);
                false
            }
        }
    }

    pub fn open_local_file(
        &mut self,
        path: PathBuf,
        ctx: &mut ModuleContext,
        push_history: bool,
    ) -> bool {
        let display = path.display().to_string();
        match read_local_html(&path) {
            Ok(html) => {
                let src = HtmlSource::LocalFile(path);
                self.apply_loaded_document(src, None, html, push_history, ctx.vault.root());
                ctx.activate_module(ID);
                true
            }
            Err(err) => {
                self.loading = false;
                self.loading_target = None;
                self.error = Some(err);
                self.url_input = TextEdit::new(display);
                ctx.activate_module(ID);
                false
            }
        }
    }

    fn apply_loaded_document(
        &mut self,
        source: HtmlSource,
        effective_url: Option<String>,
        html: String,
        push_history: bool,
        vault_root: &Path,
    ) {
        self.loading = false;
        self.loading_target = None;
        self.error = None;
        self.raw_html = html;
        let display = effective_url
            .clone()
            .unwrap_or_else(|| source.display_target());
        self.url_input = TextEdit::new(display);
        self.effective_url = effective_url;
        self.source = Some(source.clone());
        if push_history {
            self.push_history(source);
        }
        self.clear_image_state();
        self.reparse_document();
        self.ensure_images_loaded(vault_root);
    }

    fn push_history(&mut self, source: HtmlSource) {
        if !self.history.is_empty() && self.history.get(self.history_idx) == Some(&source) {
            return;
        }
        if !self.history.is_empty() && self.history_idx + 1 < self.history.len() {
            self.history.truncate(self.history_idx + 1);
        }
        self.history.push(source);
        self.history_idx = self.history.len().saturating_sub(1);
    }

    pub fn reparse_document(&mut self) {
        if self.source.is_none() && self.raw_html.is_empty() {
            self.document = None;
            return;
        }
        let reader_mode = self.mode == ReaderMode::Reader;
        let base = self
            .effective_url
            .as_deref()
            .or_else(|| self.source.as_ref().and_then(HtmlSource::base_url));
        self.document = Some(parse_html(&self.raw_html, base, reader_mode));
    }

    pub fn set_mode(&mut self, mode: ReaderMode, vault_root: &Path) {
        if self.mode == mode {
            return;
        }
        let needs_reparse = matches!(
            (self.mode, mode),
            (ReaderMode::Reader, ReaderMode::Full)
                | (ReaderMode::Full, ReaderMode::Reader)
                | (ReaderMode::Source, ReaderMode::Reader)
                | (ReaderMode::Source, ReaderMode::Full)
        );
        self.mode = mode;
        if needs_reparse && !self.raw_html.is_empty() {
            self.reparse_document();
            self.ensure_images_loaded(vault_root);
        }
    }

    pub fn cycle_mode(&mut self, vault_root: &Path) {
        let next = match self.mode {
            ReaderMode::Reader => ReaderMode::Full,
            ReaderMode::Full => ReaderMode::Source,
            ReaderMode::Source => ReaderMode::Reader,
        };
        self.set_mode(next, vault_root);
    }

    pub fn cancel_loading(&mut self) {
        self.active_request_id = self.active_request_id.wrapping_add(1);
        self.loading = false;
        self.loading_target = None;
    }

    pub fn follow_link(&mut self, href: &str, ctx: &mut ModuleContext) {
        let trimmed = href.trim();
        if trimmed.is_empty() {
            return;
        }
        if trimmed.starts_with('#') {
            ctx.toast(format!("Anchor link: {trimmed}"));
            return;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("javascript:")
            || lower.starts_with("vbscript:")
            || lower.starts_with("data:")
        {
            ctx.toast("Blocked unsafe link scheme");
            return;
        }
        if lower.starts_with("mailto:") || lower.starts_with("tel:") {
            loader::open_in_system_browser(trimmed);
            return;
        }
        if lower.starts_with("http://") || lower.starts_with("https://") {
            self.open_url(trimmed.to_string(), true);
            return;
        }

        match self.source.clone() {
            Some(HtmlSource::Url(base)) => {
                let effective = self.effective_url.as_deref().unwrap_or(&base);
                let resolved = resolve_url(effective, trimmed);
                self.open_url(resolved, true);
            }
            Some(HtmlSource::VaultFile(rel)) => {
                let current_abs = ctx.vault.root().join(&rel);
                let target_abs = resolve_local_href(&current_abs, trimmed);
                if let Ok(vault_rel) = target_abs.strip_prefix(ctx.vault.root()) {
                    let rel_str = vault_rel.to_string_lossy().replace('\\', "/");
                    self.open_vault_file(&rel_str, ctx, true);
                } else {
                    self.open_local_file(target_abs, ctx, true);
                }
            }
            Some(HtmlSource::LocalFile(current_abs)) => {
                let target_abs = resolve_local_href(&current_abs, trimmed);
                if let Ok(vault_rel) = target_abs.strip_prefix(ctx.vault.root()) {
                    let rel_str = vault_rel.to_string_lossy().replace('\\', "/");
                    self.open_vault_file(&rel_str, ctx, true);
                } else {
                    self.open_local_file(target_abs, ctx, true);
                }
            }
            None => self.open_input(trimmed, ctx),
        }
    }

    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty() && self.history_idx > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.history_idx + 1 < self.history.len()
    }

    pub fn go_back(&mut self, ctx: &mut ModuleContext) {
        if !self.can_go_back() {
            return;
        }
        self.history_idx -= 1;
        let target = self.history[self.history_idx].clone();
        self.load_source(target, ctx, false);
    }

    pub fn go_forward(&mut self, ctx: &mut ModuleContext) {
        if !self.can_go_forward() {
            return;
        }
        self.history_idx += 1;
        let target = self.history[self.history_idx].clone();
        self.load_source(target, ctx, false);
    }

    pub fn reload(&mut self, ctx: &mut ModuleContext) {
        if let Some(src) = self.source.clone() {
            self.load_source(src, ctx, false);
        }
    }

    fn load_source(&mut self, src: HtmlSource, ctx: &mut ModuleContext, push_history: bool) {
        match src {
            HtmlSource::Url(u) => self.open_url(u, push_history),
            HtmlSource::VaultFile(rel) => {
                self.open_vault_file(&rel, ctx, push_history);
            }
            HtmlSource::LocalFile(path) => {
                self.open_local_file(path, ctx, push_history);
            }
        }
    }

    pub fn poll_fetch_results(&mut self, ctx: &mut ModuleContext) -> bool {
        let items: Vec<FetchResult> = {
            let Ok(mut q) = self.fetch_queue.lock() else {
                return false;
            };
            if q.is_empty() {
                return false;
            }
            std::mem::take(&mut *q)
        };

        let mut changed = false;
        for msg in items {
            if msg.request_id != self.active_request_id {
                continue;
            }
            changed = true;
            match msg.result {
                Ok(html) => {
                    let push = self.pending_push_history;
                    self.pending_push_history = false;
                    self.apply_loaded_document(
                        msg.source,
                        msg.effective_url,
                        html,
                        push,
                        ctx.vault.root(),
                    );
                }
                Err(err) => {
                    self.loading = false;
                    self.loading_target = None;
                    self.error = Some(err);
                }
            }
        }
        changed
    }
}
