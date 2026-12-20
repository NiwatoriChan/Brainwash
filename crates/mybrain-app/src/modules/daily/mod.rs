//! Daily Notes & Monthly Calendar workspace module (`core.daily`).

mod view;

use std::any::Any;

use chrono::{Datelike, NaiveDate};
use mybrain_core::daily::{DailyNotes, today};
use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;
use rune::El;

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleShortcut,
    ModuleViewType, RibbonButton, RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub const ID: &str = "core.daily";

pub struct DailyModule {
    pub selected_date: NaiveDate,
    pub view_date: NaiveDate,
}

impl Default for DailyModule {
    fn default() -> Self {
        Self::new()
    }
}

impl DailyModule {
    pub fn new() -> Self {
        let now = today();
        Self {
            selected_date: now,
            view_date: NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap_or(now),
        }
    }

    pub(super) fn step_month(&mut self, delta: i32) {
        let mut y = self.view_date.year();
        let mut m = self.view_date.month() as i32 + delta;
        while m < 1 {
            m += 12;
            y -= 1;
        }
        while m > 12 {
            m -= 12;
            y += 1;
        }
        if let Some(d) = NaiveDate::from_ymd_opt(y, m as u32, 1) {
            self.view_date = d;
        }
    }

    pub fn open_date_note(s: &mut AppShell, date: NaiveDate) {
        let daily = DailyNotes {
            folder: s.settings.daily_folder.clone(),
            ..Default::default()
        };
        match daily.open_or_create(&mut s.vault, date) {
            Ok(id) => {
                s.index = mybrain_core::index::LinkIndex::build(&s.vault);
                s.event_bus.emit(AppEvent::RequestOpenNote(id));
                s.process_events();
            }
            Err(e) => s.set_status(format!("Daily note error: {e}")),
        }
    }
}

impl Module for DailyModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Daily Notes",
            version: "0.2.0",
            description: "Monthly calendar view and daily journal generator with template expansion.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Named("calendar"),
                tooltip: "Calendar View (Ctrl+2)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 40,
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
                id: "open_today".into(),
                title: "Open Today's Daily Note".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "open_calendar".into(),
                title: "Open Daily Calendar".into(),
                shortcut: Some("Ctrl+2".into()),
                module_id: ID,
            },
        ]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![ModuleShortcut::cmd('2', "open_calendar")]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "open_today" => {
                let d = today();
                self.selected_date = d;
                self.view_date = NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d);
                ctx.emit(AppEvent::RequestOpenDaily(d));
            }
            "open_calendar" => ctx.activate_module(ID),
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        if let AppEvent::RequestOpenDaily(date) = event {
            self.selected_date = *date;
            self.view_date =
                NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(*date);
            ctx.activate_module(ID);
        }
    }

    fn reserved_folders(&self, settings: &AppSettings) -> Vec<String> {
        vec![settings.daily_folder.clone()]
    }

    fn hides_note_from_explorer(
        &self,
        id: &NoteId,
        _vault: &Vault,
        settings: &AppSettings,
    ) -> bool {
        let daily = DailyNotes {
            folder: settings.daily_folder.clone(),
            ..Default::default()
        };
        daily.date_of(id).is_some()
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }
}
