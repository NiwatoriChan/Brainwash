//! Interactive 2D Knowledge Graph module (`core.graph`).

mod physics;
mod quadtree;
mod state;
mod view;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use rune::El;

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleShortcut,
    ModuleViewType, RibbonButton, RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub use state::{GraphEdge, GraphModule, GraphNode};

pub const ID: &str = "core.graph";

impl Module for GraphModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Knowledge Graph",
            version: "0.2.0",
            description: "Force-directed 2D graph visualizing wiki-link connections across your vault.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Named("graph"),
                tooltip: "Graph View (Ctrl+3)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 60,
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
        vec![ModuleCommand {
            id: "open_graph".into(),
            title: "Open Knowledge Graph".into(),
            shortcut: Some("Ctrl+3".into()),
            module_id: ID,
        }]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![ModuleShortcut::cmd('3', "open_graph")]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        if command_id == "open_graph" {
            ctx.activate_module(ID);
        }
    }

    fn on_event(&mut self, event: &AppEvent, _ctx: &mut ModuleContext) {
        if matches!(
            event,
            AppEvent::NoteModified(_)
                | AppEvent::NoteSaved(_)
                | AppEvent::NoteDeleted(_)
                | AppEvent::NoteRenamed { .. }
                | AppEvent::VaultReloaded
        ) {
            self.initialized = false;
            self.settled = false;
        }
    }

    fn on_poll(&mut self, _t: f32, is_active: bool, _ctx: &mut ModuleContext) -> bool {
        if is_active {
            self.tick_physics()
        } else {
            false
        }
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }
}
