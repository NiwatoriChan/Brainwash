//! Events Agenda workspace module (`core.events`).

mod modals;
mod view;

use std::any::Any;

use chrono::NaiveDate;
use mybrain_core::daily::today;
use mybrain_core::events::{Event, EventDraft, parse_time};
use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;
use rune::{El, TextEdit};

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleViewType, RibbonButton,
    RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub const ID: &str = "core.events";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EventFilter {
    #[default]
    All,
    Upcoming,
    Today,
    Past,
}

impl EventFilter {
    pub fn label(self) -> &'static str {
        match self {
            EventFilter::All => "All",
            EventFilter::Upcoming => "Upcoming",
            EventFilter::Today => "Today",
            EventFilter::Past => "Past",
        }
    }
}

pub struct EventsModule {
    pub filter: EventFilter,
    pub search_query: TextEdit,

    pub show_editor_modal: bool,
    pub editing_event: Option<Event>,
    pub form_title: TextEdit,
    pub form_date: TextEdit,
    pub form_start: TextEdit,
    pub form_end: TextEdit,
    pub form_location: TextEdit,
    pub form_description: TextEdit,
    pub form_recurrence: TextEdit,
    pub form_error: Option<String>,
}

impl Default for EventsModule {
    fn default() -> Self {
        Self::new()
    }
}

impl EventsModule {
    pub fn new() -> Self {
        let d = today();
        Self {
            filter: EventFilter::All,
            search_query: TextEdit::new(""),
            show_editor_modal: false,
            editing_event: None,
            form_title: TextEdit::new(""),
            form_date: TextEdit::new(d.format("%Y-%m-%d").to_string()),
            form_start: TextEdit::new(""),
            form_end: TextEdit::new(""),
            form_location: TextEdit::new(""),
            form_description: TextEdit::new(""),
            form_recurrence: TextEdit::new(""),
            form_error: None,
        }
    }

    pub fn open_new_event(&mut self, date: NaiveDate) {
        self.editing_event = None;
        self.form_title = TextEdit::new("");
        self.form_date = TextEdit::new(date.format("%Y-%m-%d").to_string());
        self.form_start = TextEdit::new("");
        self.form_end = TextEdit::new("");
        self.form_location = TextEdit::new("");
        self.form_description = TextEdit::new("");
        self.form_recurrence = TextEdit::new("");
        self.form_error = None;
        self.show_editor_modal = true;
    }

    pub fn open_edit_event(&mut self, ev: Event) {
        self.form_title = TextEdit::new(ev.title.clone());
        self.form_date = TextEdit::new(ev.date.format("%Y-%m-%d").to_string());
        self.form_start = TextEdit::new(
            ev.start
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_default(),
        );
        self.form_end = TextEdit::new(
            ev.end
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_default(),
        );
        self.form_location = TextEdit::new(ev.location.clone().unwrap_or_default());
        self.form_description = TextEdit::new(ev.description.clone().unwrap_or_default());
        self.form_recurrence = TextEdit::new(ev.recurrence.clone().unwrap_or_default());
        self.form_error = None;
        self.editing_event = Some(ev);
        self.show_editor_modal = true;
    }

    pub(super) fn build_draft_from_form(&self) -> Result<EventDraft, String> {
        let date_str = self.form_date.text.trim();
        let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
            .map_err(|_| "Date must be YYYY-MM-DD".to_string())?;
        let start = parse_time(&self.form_start.text).map_err(|e| e.to_string())?;
        let end = parse_time(&self.form_end.text).map_err(|e| e.to_string())?;

        let mut draft = EventDraft::new(date);
        draft.title = self.form_title.text.trim().to_string();
        draft.start = start;
        draft.end = end;
        draft.location = self.form_location.text.trim().to_string();
        draft.description = self.form_description.text.trim().to_string();
        let rec = self.form_recurrence.text.trim();
        draft.recurrence = (!rec.is_empty()).then(|| rec.to_string());

        if let Some(ref existing) = self.editing_event {
            draft.external_id = existing.external_id.clone();
            draft.calendar_id = existing.calendar_id.clone();
            draft.etag = existing.etag.clone();
            draft.color = existing.color.clone();
            draft.status = existing.status.clone();
        }
        draft.updated = Some(chrono::Utc::now().to_rfc3339());
        draft.validate().map_err(|e| e.to_string())?;
        Ok(draft)
    }
}

impl Module for EventsModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Events Agenda",
            version: "0.2.0",
            description: "Chronological agenda view with event CRUD, recurrence, and Google Calendar sync.",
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
        vec![
            ModuleCommand {
                id: "open_events".into(),
                title: "Open Events & Agenda".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "new_event".into(),
                title: "Create New Event…".into(),
                shortcut: None,
                module_id: ID,
            },
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "open_events" => ctx.activate_module(ID),
            "new_event" => self.open_new_event(today()),
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, _ctx: &mut ModuleContext) {
        if let AppEvent::OpenModal(name) = event {
            if name == "events:new" {
                self.open_new_event(today());
            } else if let Some(date_str) = name.strip_prefix("events:new:") {
                let d = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").unwrap_or_else(|_| today());
                self.open_new_event(d);
            }
        }
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.show_editor_modal {
            self.show_editor_modal = false;
            self.editing_event = None;
            return true;
        }
        false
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

    fn view_overlays(&self, shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
        if let Some(m) = self.render_modal(shell, t) {
            overlays.push(m);
        }
    }
}
