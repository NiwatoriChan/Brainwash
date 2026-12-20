//! Curated Emoji & Icon Picker modal module (`core.emoji`).

pub mod data;
mod view;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use rune::{El, TextEdit};

use crate::modules::{Module, ModuleCommand, ModuleContext, ModuleManifest, ModuleViewType};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub use data::{EMOJI_CATEGORIES, EMOJI_DATABASE, EmojiDef, EmojiPickerTarget};

pub const ID: &str = "core.emoji";

pub struct EmojiModule {
    pub search_query: TextEdit,
    pub target: Option<EmojiPickerTarget>,
    pub selected_category: &'static str,
}

impl Default for EmojiModule {
    fn default() -> Self {
        Self::new()
    }
}

impl EmojiModule {
    pub fn new() -> Self {
        Self {
            search_query: TextEdit::new(""),
            target: None,
            selected_category: "All",
        }
    }
}

impl Module for EmojiModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Emoji & Icon Picker",
            version: "0.2.0",
            description: "Searchable icon catalog for notes, folders, and inline insertion.",
            view_type: ModuleViewType::ModalOverlay,
            ribbon_button: None,
            file_handlers: &[],
            default_enabled: true,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![ModuleCommand {
            id: "insert_emoji".into(),
            title: "Insert Emoji / Icon…".into(),
            shortcut: None,
            module_id: ID,
        }]
    }

    fn execute_command(&mut self, command_id: &str, _ctx: &mut ModuleContext) {
        if command_id == "insert_emoji" {
            self.target = Some(EmojiPickerTarget::InsertText);
            self.search_query.focused = true;
        }
    }

    fn on_event(&mut self, event: &AppEvent, _ctx: &mut ModuleContext) {
        if let AppEvent::OpenModal(name) = event {
            if name == "emoji_picker" {
                self.target = Some(EmojiPickerTarget::InsertText);
                self.search_query.focused = true;
            } else if let Some(note_id) = name.strip_prefix("emoji_note:") {
                if let Ok(id) = NoteId::new(note_id) {
                    self.target = Some(EmojiPickerTarget::Note(id));
                    self.search_query.focused = true;
                }
            } else if let Some(folder) = name.strip_prefix("emoji_folder:") {
                self.target = Some(EmojiPickerTarget::Folder(folder.to_string()));
                self.search_query.focused = true;
            }
        }
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.target.is_some() {
            self.target = None;
            true
        } else {
            false
        }
    }

    fn view_overlays(&self, shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
        if let Some(m) = self.render_modal(shell, t) {
            overlays.push(m);
        }
    }
}
