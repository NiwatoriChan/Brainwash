//! Events Agenda workspace module (`core.events`).

mod view;

use std::any::Any;

use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;
use rune::El;

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleViewType, RibbonButton,
    RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub const ID: &str = "core.events";

pub struct EventsModule;

impl Default for EventsModule {
    fn default() -> Self {
        Self::new()
    }
}

impl EventsModule {
    pub fn new() -> Self {
        Self
    }
}

impl Module for EventsModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Events Agenda",
            version: "0.2.0",
            description: "Chronological agenda view of events stored in Markdown frontmatter and event blocks.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Named("events"),
                tooltip: "Events & Agenda",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 70,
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
            id: "open_events".into(),
            title: "Open Events & Agenda".into(),
            shortcut: None,
            module_id: ID,
        }]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        if command_id == "open_events" {
            ctx.activate_module(ID);
        }
    }

    fn reserved_folders(&self, settings: &AppSettings) -> Vec<String> {
        vec![settings.events_folder.clone(), "events".to_string()]
    }

    fn hides_note_from_explorer(
        &self,
        id: &NoteId,
        vault: &Vault,
        settings: &AppSettings,
    ) -> bool {
        id.as_str()
            .starts_with(&format!("{}/", settings.events_folder))
            || vault
                .get(id)
                .is_some_and(|n| mybrain_core::Event::from_note(n).is_some())
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }
}
