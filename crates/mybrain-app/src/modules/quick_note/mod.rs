//! Quick Notes masonry card grid & Ctrl+Q capture modal module (`core.quick_note`).

pub mod colors;
mod modals;
mod view;

use std::any::Any;

use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;
use rune::{El, TextEdit};

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleShortcut,
    ModuleViewType, RibbonButton, RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub use colors::{QUICK_COLORS, QuickColorDef};

pub const ID: &str = "core.quick_note";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuickTab {
    #[default]
    Notes,
    Archived,
}

pub struct QuickNoteModule {
    pub composer_title: TextEdit,
    pub composer_body: TextEdit,
    pub composer_labels: TextEdit,
    pub composer_expanded: bool,
    pub composer_pinned: bool,
    pub composer_color: String,

    pub search_query: TextEdit,
    pub active_tab: QuickTab,
    pub active_label: Option<String>,

    pub edit_note: Option<NoteId>,
    pub edit_title: TextEdit,
    pub edit_body: TextEdit,
    pub edit_labels: TextEdit,
    pub edit_pinned: bool,
    pub edit_archived: bool,
    pub edit_color: String,

    pub show_quick_capture_modal: bool,
    pub quick_capture_buffer: TextEdit,
}

impl Default for QuickNoteModule {
    fn default() -> Self {
        Self::new()
    }
}

impl QuickNoteModule {
    pub fn new() -> Self {
        Self {
            composer_title: TextEdit::new(""),
            composer_body: TextEdit::new(""),
            composer_labels: TextEdit::new(""),
            composer_expanded: false,
            composer_pinned: false,
            composer_color: "default".into(),
            search_query: TextEdit::new(""),
            active_tab: QuickTab::Notes,
            active_label: None,
            edit_note: None,
            edit_title: TextEdit::new(""),
            edit_body: TextEdit::new(""),
            edit_labels: TextEdit::new(""),
            edit_pinned: false,
            edit_archived: false,
            edit_color: "default".into(),
            show_quick_capture_modal: false,
            quick_capture_buffer: TextEdit::new(""),
        }
    }
}

impl Module for QuickNoteModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Quick Notes",
            version: "0.2.0",
            description: "Google Keep-style cards with labels, archive, checklists, colors, Keep sync, and Ctrl+Q capture.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Named("quick_note"),
                tooltip: "Quick Notes (Ctrl+Q)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 30,
            }),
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
        vec![
            ModuleCommand {
                id: "open_quick_notes".into(),
                title: "Open Quick Notes".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "quick_capture".into(),
                title: "Quick Capture Thought…".into(),
                shortcut: Some("Ctrl+Q".into()),
                module_id: ID,
            },
        ]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![ModuleShortcut::cmd('q', "quick_capture")]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "open_quick_notes" => ctx.activate_module(ID),
            "quick_capture" => {
                self.show_quick_capture_modal = true;
                self.quick_capture_buffer.focused = true;
            }
            _ => {}
        }
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.show_quick_capture_modal {
            self.show_quick_capture_modal = false;
            return true;
        }
        if self.edit_note.is_some() {
            self.edit_note = None;
            return true;
        }
        false
    }

    fn reserved_folders(&self, _settings: &AppSettings) -> Vec<String> {
        vec!["Quick Notes".to_string(), "quick".to_string()]
    }

    fn hides_note_from_explorer(
        &self,
        id: &NoteId,
        _vault: &Vault,
        _settings: &AppSettings,
    ) -> bool {
        id.as_str().starts_with("Quick Notes/")
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }

    fn view_overlays(&self, shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
        if let Some(m) = self.render_modal(shell, t) {
            overlays.push(m);
        }
    }
}
