//! Connections & Backlinks right-side inspector module (`core.backlinks`).

mod view;

use std::any::Any;

use rune::{El, KeyEvent};

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleManifest, ModuleShortcut, ModuleViewType,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub const ID: &str = "core.backlinks";

pub struct BacklinksModule;

impl Default for BacklinksModule {
    fn default() -> Self {
        Self::new()
    }
}

impl BacklinksModule {
    pub fn new() -> Self {
        Self
    }
}

impl Module for BacklinksModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Connections & Backlinks",
            version: "0.2.0",
            description: "Inspect incoming backlinks, outgoing wiki-links, and create unresolved notes.",
            view_type: ModuleViewType::RightPanel,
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
            id: "toggle_backlinks".into(),
            title: "Toggle Connections & Backlinks".into(),
            shortcut: Some("Ctrl+Shift+B".into()),
            module_id: ID,
        }]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![ModuleShortcut::cmd_shift('b', "toggle_backlinks")]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        if command_id == "toggle_backlinks" {
            ctx.toggle_right_panel(ID);
        }
    }

    fn on_key(&mut self, _ev: &KeyEvent, _is_active: bool, _ctx: &mut ModuleContext) -> bool {
        false
    }

    fn view_right_panel(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_right_panel(shell, t))
    }
}
