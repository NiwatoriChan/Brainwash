//! Config persistence and sync action handlers for [`GoogleSyncModule`].

use std::fs;
use std::path::Path;

use mybrain_core::daily::DailyNotes;
use mybrain_core::events::EventStore;
use mybrain_core::google_sync::{
    CurlTransport, DEFAULT_REDIRECT_URI, GoogleSyncConfig, build_auth_url, exchange_code,
    export_ics, export_takeout_json, import_ics_into_vault, import_takeout_path, list_calendars,
    refresh_access_token, sync_calendar_with_vault, sync_keep_with_vault,
};
use mybrain_core::quick::QuickNotes;
use rune::TextEdit;

use crate::modules::ModuleContext;
use crate::modules::google_sync::{GoogleSyncModule, ID};

impl GoogleSyncModule {
    /// Loads persisted config from `AppSettings::plugin_configs["core.google_sync"]`.
    pub fn load_config(ctx: &ModuleContext) -> GoogleSyncConfig {
        ctx.config::<GoogleSyncConfig>(ID).unwrap_or_default()
    }

    /// Populates `TextEdit` buffers from persisted config.
    pub fn hydrate_from_config(&mut self, cfg: &GoogleSyncConfig) {
        self.client_id = TextEdit::new(cfg.client_id.clone());
        self.client_secret = TextEdit::new(cfg.client_secret.clone());
        self.access_token = TextEdit::new(cfg.access_token.clone());
        self.refresh_token = TextEdit::new(cfg.refresh_token.clone());
        self.calendar_id = TextEdit::new(cfg.calendar_id.clone());
        self.takeout_path = TextEdit::new(cfg.takeout_path.clone());
        self.ics_path = TextEdit::new(cfg.ics_path.clone());
        self.hydrated = true;
    }

    /// Writes current `TextEdit` form values back into `GoogleSyncConfig` and persists.
    pub fn save_edits_to_config(&mut self, ctx: &mut ModuleContext) -> GoogleSyncConfig {
        let mut cfg = Self::load_config(ctx);
        cfg.client_id = self.client_id.text.trim().to_string();
        cfg.client_secret = self.client_secret.text.trim().to_string();
        cfg.access_token = self.access_token.text.trim().to_string();
        cfg.refresh_token = self.refresh_token.text.trim().to_string();
        let cal = self.calendar_id.text.trim();
        cfg.calendar_id = if cal.is_empty() {
            "primary".into()
        } else {
            cal.to_string()
        };
        cfg.takeout_path = self.takeout_path.text.trim().to_string();
        cfg.ics_path = self.ics_path.text.trim().to_string();
        ctx.set_config(ID, &cfg);
        cfg
    }

    pub fn ensure_hydrated(&mut self, ctx: &ModuleContext) {
        if !self.hydrated {
            let cfg = Self::load_config(ctx);
            self.hydrate_from_config(&cfg);
        }
    }

    pub fn action_generate_auth_url(&mut self, ctx: &mut ModuleContext) {
        let cfg = self.save_edits_to_config(ctx);
        if cfg.client_id.is_empty() {
            self.last_message = Some("Enter your Google OAuth Client ID first.".into());
            self.last_is_error = true;
            return;
        }
        let url = build_auth_url(
            &cfg.client_id,
            DEFAULT_REDIRECT_URI,
            cfg.calendar_enabled,
            cfg.keep_enabled,
        );
        self.generated_auth_url = Some(url);
        self.last_message = Some("OAuth2 consent URL generated. Open it in your browser, then paste the ?code= value below.".into());
        self.last_is_error = false;
    }

    pub fn action_exchange_code(&mut self, ctx: &mut ModuleContext) {
        let mut cfg = self.save_edits_to_config(ctx);
        let code = self.auth_code.text.trim().to_string();
        let transport = CurlTransport;
        match exchange_code(
            &transport,
            &cfg.client_id,
            &cfg.client_secret,
            &code,
            DEFAULT_REDIRECT_URI,
        ) {
            Ok(tok) => {
                cfg.access_token = tok.access_token;
                if let Some(rt) = tok.refresh_token {
                    cfg.refresh_token = rt;
                }
                cfg.push_log("OAuth2 authorization code exchanged for tokens");
                self.access_token = TextEdit::new(cfg.access_token.clone());
                self.refresh_token = TextEdit::new(cfg.refresh_token.clone());
                self.auth_code.text.clear();
                ctx.set_config(ID, &cfg);
                self.last_message = Some("Connected! Google OAuth2 tokens saved.".into());
                self.last_is_error = false;
                ctx.toast("Google account connected");
            }
            Err(e) => {
                cfg.push_log(format!("OAuth2 exchange error: {e}"));
                ctx.set_config(ID, &cfg);
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
            }
        }
    }

    pub fn action_refresh_token(&mut self, ctx: &mut ModuleContext) {
        let mut cfg = self.save_edits_to_config(ctx);
        let transport = CurlTransport;
        match refresh_access_token(
            &transport,
            &cfg.client_id,
            &cfg.client_secret,
            &cfg.refresh_token,
        ) {
            Ok(tok) => {
                cfg.access_token = tok.access_token;
                self.access_token = TextEdit::new(cfg.access_token.clone());
                cfg.push_log("Refreshed Google OAuth2 access token");
                ctx.set_config(ID, &cfg);
                self.last_message = Some("Access token refreshed.".into());
                self.last_is_error = false;
                ctx.toast("Google access token refreshed");
            }
            Err(e) => {
                cfg.push_log(format!("Token refresh error: {e}"));
                ctx.set_config(ID, &cfg);
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
            }
        }
    }

    pub fn action_fetch_calendars(&mut self, ctx: &mut ModuleContext) {
        let mut cfg = self.save_edits_to_config(ctx);
        let transport = CurlTransport;
        match list_calendars(&transport, &cfg.access_token) {
            Ok(cals) => {
                let count = cals.len();
                self.calendars = cals;
                cfg.push_log(format!("Loaded {count} Google Calendar(s)"));
                ctx.set_config(ID, &cfg);
                self.last_message = Some(format!("Loaded {count} calendars from Google."));
                self.last_is_error = false;
            }
            Err(e) => {
                cfg.push_log(format!("List calendars error: {e}"));
                ctx.set_config(ID, &cfg);
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
            }
        }
    }

    pub fn action_sync_calendar(&mut self, ctx: &mut ModuleContext) {
        self.ensure_hydrated(ctx);
        let mut cfg = self.save_edits_to_config(ctx);
        let transport = CurlTransport;
        let events_folder = ctx.settings.events_folder.clone();
        match sync_calendar_with_vault(&transport, ctx.vault, &events_folder, &mut cfg) {
            Ok(sum) => {
                ctx.rebuild_index();
                ctx.set_config(ID, &cfg);
                let msg = sum.format_short("Google Calendar synced");
                self.last_message = Some(msg.clone());
                self.last_is_error = false;
                ctx.toast(msg);
            }
            Err(e) => {
                cfg.push_log(format!("Calendar sync error: {e}"));
                ctx.set_config(ID, &cfg);
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
                ctx.toast(format!("Calendar sync failed: {e}"));
            }
        }
    }

    pub fn action_sync_keep(&mut self, ctx: &mut ModuleContext) {
        self.ensure_hydrated(ctx);
        let mut cfg = self.save_edits_to_config(ctx);
        let transport = CurlTransport;
        let daily = DailyNotes {
            folder: ctx.settings.daily_folder.clone(),
            ..Default::default()
        };
        match sync_keep_with_vault(&transport, ctx.vault, &daily, &mut cfg) {
            Ok(sum) => {
                ctx.rebuild_index();
                ctx.set_config(ID, &cfg);
                let msg = sum.format_short("Google Keep synced");
                self.last_message = Some(msg.clone());
                self.last_is_error = false;
                ctx.toast(msg);
            }
            Err(e) => {
                cfg.push_log(format!("Keep sync error: {e}"));
                ctx.set_config(ID, &cfg);
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
                ctx.toast(format!("Keep sync failed: {e}"));
            }
        }
    }

    pub fn action_import_ics(&mut self, ctx: &mut ModuleContext) {
        let mut cfg = self.save_edits_to_config(ctx);
        let path_str = cfg.ics_path.clone();
        if path_str.is_empty() {
            self.last_message = Some("Enter a path to an .ics file to import.".into());
            self.last_is_error = true;
            return;
        }
        let path = Path::new(&path_str);
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                self.last_message = Some(format!("Failed to read .ics file: {e}"));
                self.last_is_error = true;
                return;
            }
        };
        let events_folder = ctx.settings.events_folder.clone();
        match import_ics_into_vault(&content, ctx.vault, &events_folder) {
            Ok(sum) => {
                ctx.rebuild_index();
                let msg = sum.format_short("Imported .ics");
                cfg.push_log(msg.clone());
                ctx.set_config(ID, &cfg);
                self.last_message = Some(msg.clone());
                self.last_is_error = false;
                ctx.toast(msg);
            }
            Err(e) => {
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
            }
        }
    }

    pub fn action_export_ics(&mut self, ctx: &mut ModuleContext) {
        let mut cfg = self.save_edits_to_config(ctx);
        let path_str = cfg.ics_path.clone();
        if path_str.is_empty() {
            self.last_message = Some("Enter a destination path for the .ics export.".into());
            self.last_is_error = true;
            return;
        }
        let store = EventStore::new(&ctx.settings.events_folder);
        let events = store.all(ctx.vault);
        let ics = export_ics(&events);
        match fs::write(&path_str, ics) {
            Ok(()) => {
                let msg = format!("Exported {} events to {path_str}", events.len());
                cfg.push_log(msg.clone());
                ctx.set_config(ID, &cfg);
                self.last_message = Some(msg.clone());
                self.last_is_error = false;
                ctx.toast(msg);
            }
            Err(e) => {
                self.last_message = Some(format!("Failed to write .ics file: {e}"));
                self.last_is_error = true;
            }
        }
    }

    pub fn action_import_takeout(&mut self, ctx: &mut ModuleContext) {
        let mut cfg = self.save_edits_to_config(ctx);
        let path_str = cfg.takeout_path.clone();
        if path_str.is_empty() {
            self.last_message = Some("Enter a path to a Google Takeout Keep folder or .json file.".into());
            self.last_is_error = true;
            return;
        }
        let daily = DailyNotes {
            folder: ctx.settings.daily_folder.clone(),
            ..Default::default()
        };
        let qn_folder = cfg.quick_notes_folder.clone();
        match import_takeout_path(Path::new(&path_str), ctx.vault, &daily, &qn_folder) {
            Ok(sum) => {
                ctx.rebuild_index();
                let msg = sum.format_short("Imported Keep Takeout");
                cfg.push_log(msg.clone());
                ctx.set_config(ID, &cfg);
                self.last_message = Some(msg.clone());
                self.last_is_error = false;
                ctx.toast(msg);
            }
            Err(e) => {
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
            }
        }
    }

    pub fn action_export_takeout(&mut self, ctx: &mut ModuleContext) {
        let mut cfg = self.save_edits_to_config(ctx);
        let path_str = cfg.takeout_path.clone();
        if path_str.is_empty() {
            self.last_message = Some("Enter a destination .json file path for the Keep export.".into());
            self.last_is_error = true;
            return;
        }
        let qn = QuickNotes {
            folder: cfg.quick_notes_folder.clone(),
            log_to_daily: false,
        };
        let notes = qn.all(ctx.vault);
        match export_takeout_json(&notes) {
            Ok(json) => match fs::write(&path_str, json) {
                Ok(()) => {
                    let msg = format!("Exported {} quick notes to {path_str}", notes.len());
                    cfg.push_log(msg.clone());
                    ctx.set_config(ID, &cfg);
                    self.last_message = Some(msg.clone());
                    self.last_is_error = false;
                    ctx.toast(msg);
                }
                Err(e) => {
                    self.last_message = Some(format!("Failed to write Keep JSON: {e}"));
                    self.last_is_error = true;
                }
            },
            Err(e) => {
                self.last_message = Some(e.to_string());
                self.last_is_error = true;
            }
        }
    }
}
