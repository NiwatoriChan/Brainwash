//! Google Sync module (`core.google_sync`): Google Calendar & Google Keep synchronization.

mod actions;
mod view;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use mybrain_core::google_sync::GoogleCalendarInfo;
use rune::{El, TextEdit};

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleViewType, RibbonButton,
    RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub const ID: &str = "core.google_sync";

pub struct GoogleSyncModule {
    pub(super) hydrated: bool,
    pub client_id: TextEdit,
    pub client_secret: TextEdit,
    pub access_token: TextEdit,
    pub refresh_token: TextEdit,
    pub auth_code: TextEdit,
    pub calendar_id: TextEdit,
    pub takeout_path: TextEdit,
    pub ics_path: TextEdit,

    pub generated_auth_url: Option<String>,
    pub calendars: Vec<GoogleCalendarInfo>,
    pub last_message: Option<String>,
    pub last_is_error: bool,
}

impl Default for GoogleSyncModule {
    fn default() -> Self {
        Self::new()
    }
}

impl GoogleSyncModule {
    pub fn new() -> Self {
        Self {
            hydrated: false,
            client_id: TextEdit::new(""),
            client_secret: TextEdit::new(""),
            access_token: TextEdit::new(""),
            refresh_token: TextEdit::new(""),
            auth_code: TextEdit::new(""),
            calendar_id: TextEdit::new("primary"),
            takeout_path: TextEdit::new(""),
            ics_path: TextEdit::new(""),
            generated_auth_url: None,
            calendars: Vec::new(),
            last_message: None,
            last_is_error: false,
        }
    }
}

impl Module for GoogleSyncModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Google Sync",
            version: "0.2.0",
            description: "Sync Events with Google Calendar (REST API v3 & .ics) and Quick Notes with Google Keep (API v1 & Takeout JSON).",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Named("sync"),
                tooltip: "Google Sync (Calendar & Keep)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 80,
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

    fn on_enable(&mut self, ctx: &mut ModuleContext) {
        let cfg = Self::load_config(ctx);
        self.hydrate_from_config(&cfg);
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![
            ModuleCommand {
                id: "open_google_sync".into(),
                title: "Open Google Sync Dashboard".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "sync_calendar".into(),
                title: "Sync Google Calendar Now".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "sync_keep".into(),
                title: "Sync Google Keep Quick Notes Now".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "sync_all".into(),
                title: "Sync All Google Services".into(),
                shortcut: None,
                module_id: ID,
            },
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "open_google_sync" => {
                self.ensure_hydrated(ctx);
                ctx.activate_module(ID);
            }
            "sync_calendar" => self.action_sync_calendar(ctx),
            "sync_keep" => self.action_sync_keep(ctx),
            "sync_all" => {
                self.action_sync_calendar(ctx);
                self.action_sync_keep(ctx);
            }
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        match event {
            AppEvent::OpenModal(name) if name == "google_sync:sync_calendar" => {
                self.action_sync_calendar(ctx);
            }
            AppEvent::OpenModal(name) if name == "google_sync:sync_keep" => {
                self.action_sync_keep(ctx);
            }
            AppEvent::OpenModal(name) if name == "google_sync:open" => {
                self.ensure_hydrated(ctx);
                ctx.activate_module(ID);
            }
            AppEvent::ActivatePlugin(id) if id == ID => {
                self.ensure_hydrated(ctx);
            }
            _ => {}
        }
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }

    fn view_settings(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_settings_panel(shell, t))
    }
}
