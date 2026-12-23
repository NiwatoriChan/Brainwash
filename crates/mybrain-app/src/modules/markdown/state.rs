//! Core state, tab management, autosave, and editing operations for Markdown Notes.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use mybrain_core::index::LinkIndex;
use mybrain_core::note::NoteId;
use mybrain_core::vault::Vault;
use rune::{Pixels, TextEdit};

use crate::modules::markdown::images::LoadedImage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ViewMode {
    PreviewOnly,
    EditOnly,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkdownPopover {
    Headings,
    Table,
    Query,
    Callout,
    MoreMenu,
}

pub struct MarkdownModule {
    pub active_note: Option<NoteId>,
    pub open_tabs: Vec<NoteId>,
    pub editor: TextEdit,
    pub editor_dirty: bool,
    pub last_edit_at: Option<std::time::Instant>,
    pub view_mode: ViewMode,
    pub history: Vec<NoteId>,
    pub history_idx: usize,
    pub open_popover: Option<MarkdownPopover>,
    pub context_menu: Option<[f32; 2]>,

    pub show_insert_image_dialog: bool,
    pub insert_image_alt: TextEdit,
    pub insert_image_url: TextEdit,

    pub show_insert_table_dialog: bool,
    pub insert_table_cols: usize,
    pub insert_table_rows: usize,

    pub scroll_fraction: f32,
    pub editor_scroll_max: f32,
    pub preview_scroll_max: f32,

    pub(super) image_cache: HashMap<String, (Pixels, u32, u32)>,
    pub(super) loading_images: HashSet<String>,
    pub(super) missing_images: HashSet<String>,
    pub(super) loaded_queue: Arc<Mutex<Vec<LoadedImage>>>,
}

impl Default for MarkdownModule {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkdownModule {
    pub fn new() -> Self {
        Self {
            active_note: None,
            open_tabs: Vec::new(),
            editor: TextEdit::new(""),
            editor_dirty: false,
            last_edit_at: None,
            view_mode: ViewMode::PreviewOnly,
            history: Vec::new(),
            history_idx: 0,
            open_popover: None,
            context_menu: None,
            show_insert_image_dialog: false,
            insert_image_alt: TextEdit::new(""),
            insert_image_url: TextEdit::new(""),
            show_insert_table_dialog: false,
            insert_table_cols: 3,
            insert_table_rows: 3,
            scroll_fraction: 0.0,
            editor_scroll_max: 0.0,
            preview_scroll_max: 0.0,
            image_cache: HashMap::new(),
            loading_images: HashSet::new(),
            missing_images: HashSet::new(),
            loaded_queue: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn mark_dirty(&mut self) {
        self.editor_dirty = true;
        self.last_edit_at = Some(std::time::Instant::now());
    }

    pub fn sync_session_to_settings(&self, settings: &mut mybrain_core::settings::AppSettings) {
        settings.last_open_tabs = self
            .open_tabs
            .iter()
            .map(|id| id.as_str().to_string())
            .collect();
        settings.last_active_note = self.active_note.as_ref().map(|id| id.as_str().to_string());
    }

    pub fn save_current(&mut self, vault: &mut Vault, index: &mut LinkIndex) {
        if let Some(ref id) = self.active_note {
            if self.editor_dirty && vault.save(id, &self.editor.text).is_ok() {
                self.editor_dirty = false;
                self.last_edit_at = None;
                *index = LinkIndex::build(vault);
            }
        }
        self.ensure_images_loaded(vault.root());
    }

    pub fn open_note(
        &mut self,
        id: NoteId,
        vault: &mut Vault,
        index: &mut LinkIndex,
        push_history: bool,
    ) {
        if self.active_note.as_ref() == Some(&id) {
            return;
        }
        self.save_current(vault, index);

        if let Some(note) = vault.get(&id) {
            self.editor = TextEdit::new(note.content.clone());
            self.editor_dirty = false;
            self.last_edit_at = None;
            self.scroll_fraction = 0.0;
            self.editor_scroll_max = 0.0;
            self.preview_scroll_max = 0.0;
            self.active_note = Some(id.clone());
            if !self.open_tabs.contains(&id) {
                self.open_tabs.push(id.clone());
            }
            if push_history {
                if self.history_idx + 1 < self.history.len() {
                    self.history.truncate(self.history_idx + 1);
                }
                if self.history.last() != Some(&id) {
                    self.history.push(id);
                    self.history_idx = self.history.len() - 1;
                }
            }
            self.ensure_images_loaded(vault.root());
        }
    }

    pub fn close_tab(&mut self, id: &NoteId, vault: &mut Vault, index: &mut LinkIndex) {
        if self.active_note.as_ref() == Some(id) {
            self.save_current(vault, index);
        }
        if let Some(pos) = self.open_tabs.iter().position(|t| t == id) {
            self.open_tabs.remove(pos);
            if self.active_note.as_ref() == Some(id) {
                let next = self
                    .open_tabs
                    .get(pos.min(self.open_tabs.len().saturating_sub(1)))
                    .cloned();
                self.active_note = None;
                self.editor = TextEdit::new("");
                self.editor_dirty = false;
                if let Some(n) = next {
                    self.open_note(n, vault, index, false);
                }
            }
        }
    }

    pub fn cycle_tab(&mut self, vault: &mut Vault, index: &mut LinkIndex) {
        if self.open_tabs.len() <= 1 {
            return;
        }
        let cur = self
            .active_note
            .as_ref()
            .and_then(|id| self.open_tabs.iter().position(|t| t == id))
            .unwrap_or(0);
        let next_id = self.open_tabs[(cur + 1) % self.open_tabs.len()].clone();
        self.open_note(next_id, vault, index, true);
    }

    pub fn apply_inline_format(&mut self, prefix: &str, suffix: &str, placeholder: &str) {
        let (start, end) = self.editor.range();
        let selected = if start < end {
            self.editor.text[start..end].to_string()
        } else {
            placeholder.to_string()
        };
        let replacement = format!("{prefix}{selected}{suffix}");
        self.editor.undo_group(|e| {
            e.insert(&replacement);
        });
        self.mark_dirty();
    }

    pub fn insert_at_cursor(&mut self, snippet: &str) {
        self.editor.insert(snippet);
        self.mark_dirty();
    }

    pub fn insert_table(&mut self, cols: usize, rows: usize) {
        let cols = cols.clamp(1, 10);
        let rows = rows.clamp(1, 30);
        let mut md = String::from("\n|");
        for c in 1..=cols {
            md.push_str(&format!(" Header {c} |"));
        }
        md.push_str("\n|");
        for _ in 0..cols {
            md.push_str(" --- |");
        }
        for r in 1..=rows {
            md.push_str("\n|");
            for c in 1..=cols {
                md.push_str(&format!(" R{r}C{c} |"));
            }
        }
        md.push('\n');
        self.insert_at_cursor(&md);
    }

    pub fn insert_image(&mut self, alt: &str, url: &str) {
        let a = if alt.trim().is_empty() {
            "image"
        } else {
            alt.trim()
        };
        let u = url.trim();
        if !u.is_empty() {
            self.insert_at_cursor(&format!("![{a}]({u})"));
        }
    }
}
