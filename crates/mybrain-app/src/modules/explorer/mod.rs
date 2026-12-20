//! File Explorer sidebar module (`core.explorer`).

mod context_menu;
mod tree;
mod view;

use std::any::Any;
use std::collections::HashSet;

use mybrain_core::events_bus::AppEvent;
use rune::{El, TextEdit};

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleShortcut,
    ModuleViewType, RibbonButton, RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub use tree::{DraggedNote, ExplorerContextMenu, ExplorerContextTarget};

pub const ID: &str = "core.explorer";

pub struct ExplorerModule {
    pub search_query: TextEdit,
    pub expanded_folders: HashSet<String>,
    pub context_menu: Option<ExplorerContextMenu>,
}

impl Default for ExplorerModule {
    fn default() -> Self {
        Self::new()
    }
}

impl ExplorerModule {
    pub fn new() -> Self {
        Self {
            search_query: TextEdit::new(""),
            expanded_folders: HashSet::new(),
            context_menu: None,
        }
    }
}

impl Module for ExplorerModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "File Explorer",
            version: "0.2.0",
            description: "Hierarchical vault tree with full-text search, pinned notes, and dynamic module files.",
            view_type: ModuleViewType::SidePanel,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Named("folder"),
                tooltip: "File Explorer (Ctrl+B)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::SidePanel,
                priority: 10,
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
                id: "toggle_sidebar".into(),
                title: "Toggle File Explorer".into(),
                shortcut: Some("Ctrl+B".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "new_note".into(),
                title: "New Note".into(),
                shortcut: Some("Ctrl+N".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "new_folder".into(),
                title: "New Folder".into(),
                shortcut: None,
                module_id: ID,
            },
        ]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![
            ModuleShortcut::cmd('b', "toggle_sidebar"),
            ModuleShortcut::cmd('\\', "toggle_sidebar"),
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "toggle_sidebar" => ctx.toggle_side_panel(ID),
            "new_note" => ctx.emit(AppEvent::RequestNewNote(None)),
            "new_folder" => ctx.emit(AppEvent::OpenModal("new_folder".into())),
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, _ctx: &mut ModuleContext) {
        if let AppEvent::RequestOpenNote(id) = event {
            if let Some(folder) = id.folder() {
                let mut acc = String::new();
                for part in folder.split('/').filter(|p| !p.is_empty()) {
                    if !acc.is_empty() {
                        acc.push('/');
                    }
                    acc.push_str(part);
                    self.expanded_folders.insert(acc.clone());
                }
            }
        }
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.context_menu.is_some() {
            self.context_menu = None;
            true
        } else {
            false
        }
    }

    fn view_side_panel(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_side_panel(shell, t))
    }

    fn view_overlays(&self, shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
        if let Some(cm) = self.render_context_menu(shell, t) {
            overlays.push(cm);
        }
    }
}
