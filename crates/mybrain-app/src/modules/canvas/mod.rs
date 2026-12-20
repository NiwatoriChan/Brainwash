//! Obsidian-compatible 2D Visual Canvas editor module (`core.canvas`).

mod modals;
mod state;
mod view;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use rune::El;

use crate::modules::{
    FileHandler, Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleViewType,
};
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

pub use state::CanvasModule;

pub const ID: &str = "core.canvas";

const FILE_HANDLERS: &[FileHandler] = &[FileHandler {
    extensions: &[".canvas"],
    badge: "canvas",
    icon: ModuleIcon::Svg(&theme::ICON_CANVAS),
    create_label: Some("New canvas"),
    header_create_command: None,
    header_create_tooltip: None,
}];

impl Module for CanvasModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Visual Canvas",
            version: "0.2.0",
            description: "Infinite 2D whiteboard compatible with Obsidian JSON Canvas (.canvas).",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: None,
            file_handlers: FILE_HANDLERS,
            default_enabled: true,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_disable(&mut self, ctx: &mut ModuleContext) {
        if self.dirty {
            self.save_canvas(ctx);
        }
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![
            ModuleCommand {
                id: "open_canvas".into(),
                title: "Open Visual Canvas".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "new_canvas".into(),
                title: "New Visual Canvas".into(),
                shortcut: None,
                module_id: ID,
            },
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "open_canvas" => ctx.activate_module(ID),
            "new_canvas" => {
                let _ = self.create_canvas(None, "Untitled", ctx);
            }
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        if let AppEvent::RequestOpenCanvas(path) = event {
            self.open_canvas(path, ctx);
        }
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.note_picker_open {
            self.note_picker_open = false;
            true
        } else {
            false
        }
    }

    fn open_file(&mut self, rel_path: &str, ctx: &mut ModuleContext) -> bool {
        self.open_canvas(rel_path, ctx)
    }

    fn create_file_in_folder(&mut self, folder: Option<&str>, ctx: &mut ModuleContext) {
        let _ = self.create_canvas(folder, "Untitled", ctx);
    }

    fn active_file(&self) -> Option<&str> {
        self.active_path.as_deref()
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
