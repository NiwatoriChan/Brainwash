//! Event bus processing, vault switching, reloading, and flush coordination for `AppShell`.

use std::path::PathBuf;

use mybrain_core::events_bus::AppEvent;
use mybrain_core::index::LinkIndex;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;

use crate::modules::ModuleContext;
use crate::shell::app_shell::AppShell;
use crate::theme::ThemeKind;

impl AppShell {
    /// Ask all enabled modules to flush dirty buffers and persist settings to disk.
    pub fn flush_all_saves(&mut self) {
        let event = AppEvent::FlushPendingSaves;
        let mut ctx = ModuleContext {
            vault: &mut self.vault,
            index: &mut self.index,
            settings: &mut self.settings,
            theme_kind: &mut self.theme_kind,
            event_bus: &mut self.event_bus,
            active_note: &mut self.active_note,
        };
        self.modules.dispatch_event(&event, &mut ctx);
        let _ = self.settings.save_to_file(&self.settings_path);
    }

    /// Flush dirty edits, reload notes from disk, rebuild the link index, and notify modules.
    pub fn reload_vault_from_disk(&mut self) {
        self.flush_all_saves();
        if let Err(e) = self.vault.reload() {
            self.set_status(format!("Reload failed: {e}"));
            return;
        }
        self.index = LinkIndex::build(&self.vault);
        let event = AppEvent::VaultReloaded;
        let mut ctx = ModuleContext {
            vault: &mut self.vault,
            index: &mut self.index,
            settings: &mut self.settings,
            theme_kind: &mut self.theme_kind,
            event_bus: &mut self.event_bus,
            active_note: &mut self.active_note,
        };
        self.modules.dispatch_event(&event, &mut ctx);
        self.set_status("Vault reloaded from disk");
    }

    pub fn switch_vault(&mut self, new_root: PathBuf) -> Result<(), mybrain_core::Error> {
        self.flush_all_saves();
        let mut new_vault = Vault::open(&new_root)?;
        if new_vault.is_empty() {
            let welcome_id = NoteId::new("Welcome to Brainwash")?;
            let _ = new_vault.create(
                welcome_id,
                "# Welcome to Brainwash\nYour fresh new modular vault.",
            );
        }
        self.index = LinkIndex::build(&new_vault);
        let new_settings_path = new_root.join(".mybrain").join("settings.json");
        let mut new_settings = AppSettings::load_from_file(&new_settings_path);
        for old_recent in &self.settings.recent_vaults {
            if !new_settings.recent_vaults.contains(old_recent)
                && new_settings.recent_vaults.len() < 10
            {
                new_settings.recent_vaults.push(old_recent.clone());
            }
        }
        new_settings.record_recent_vault(&new_root.display().to_string());
        self.settings = new_settings;
        self.theme_kind = ThemeKind::from_str_or_default(&self.settings.theme);
        self.settings_modal_state.sync_from_settings(&self.settings);
        self.vault = new_vault;
        self.settings_path = new_settings_path;
        let _ = self.settings.save_to_file(&self.settings_path);
        crate::platform::save_last_vault(&new_root);
        self.active_note = None;
        let reload_ev = AppEvent::VaultReloaded;
        let mut ctx = ModuleContext {
            vault: &mut self.vault,
            index: &mut self.index,
            settings: &mut self.settings,
            theme_kind: &mut self.theme_kind,
            event_bus: &mut self.event_bus,
            active_note: &mut self.active_note,
        };
        self.modules.dispatch_event(&reload_ev, &mut ctx);
        self.set_status("Switched vault");
        Ok(())
    }

    pub fn process_events(&mut self) {
        let mut guard = 0;
        while !self.event_bus.is_empty() && guard < 16 {
            guard += 1;
            let events = self.event_bus.drain();
            for event in events {
                let mut already_dispatched = false;
                match &event {
                    AppEvent::ActivatePlugin(id) => {
                        if let Some(cid) = self.modules.canonical_id(id) {
                            if self.modules.is_enabled(cid) {
                                self.active_main_plugin = Some(cid.to_string());
                                if self.is_compact_layout() {
                                    self.active_side_plugin = None;
                                    self.active_right_plugin = None;
                                }
                            }
                        }
                    }
                    AppEvent::ToggleSidePanel(id) => {
                        if let Some(cid) = self.modules.canonical_id(id) {
                            if self.active_side_plugin.as_deref() == Some(cid) {
                                self.active_side_plugin = None;
                            } else if self.modules.is_enabled(cid) {
                                self.active_side_plugin = Some(cid.to_string());
                            }
                        }
                    }
                    AppEvent::ToggleRightPanel(id) => {
                        if let Some(cid) = self.modules.canonical_id(id) {
                            if self.active_right_plugin.as_deref() == Some(cid) {
                                self.active_right_plugin = None;
                            } else if self.modules.is_enabled(cid) {
                                self.active_right_plugin = Some(cid.to_string());
                            }
                        }
                    }
                    AppEvent::OpenModal(name) => {
                        if name == "settings" {
                            self.settings_modal_state.sync_from_settings(&self.settings);
                            self.show_settings_dialog = true;
                        } else if name == "vault_switcher" {
                            self.vault_switcher_state.is_open = true;
                            self.vault_switcher_state.input_path.focused = true;
                        } else if name == "command_palette" {
                            self.command_palette_state.is_open = true;
                            self.command_palette_state.query.focused = true;
                        } else if name == "new_note" {
                            self.dialogs_state.show_new_note = true;
                            self.dialogs_state.new_note_title.focused = true;
                        } else if let Some(rest) = name.strip_prefix("new_folder") {
                            let parent = rest
                                .strip_prefix(':')
                                .filter(|s| !s.is_empty())
                                .map(ToString::to_string);
                            self.dialogs_state.new_folder_parent = parent;
                            self.dialogs_state.show_new_folder = true;
                            self.dialogs_state.new_folder_name.focused = true;
                        }
                    }
                    AppEvent::RequestNewNote(folder) => {
                        self.dialogs_state.new_note_folder = folder.clone();
                        self.dialogs_state.show_new_note = true;
                        self.dialogs_state.new_note_title.focused = true;
                    }
                    AppEvent::StatusMessage(msg) => {
                        if let Some(emoji) = msg.strip_prefix("EMOJI_NEW_NOTE:") {
                            self.dialogs_state.new_note_emoji = Some(emoji.to_string());
                        } else if let Some(emoji) = msg.strip_prefix("EMOJI_NEW_FOLDER:") {
                            self.dialogs_state.new_folder_emoji = Some(emoji.to_string());
                        } else if let Some(target) = msg.strip_prefix("RENAME_NOTE:") {
                            if let Ok(id) = NoteId::new(target) {
                                self.dialogs_state.rename_target = Some(id.clone());
                                self.dialogs_state.rename_new_name =
                                    rune::TextEdit::new(id.as_str().to_string());
                                self.dialogs_state.rename_new_name.focused = true;
                                self.dialogs_state.show_rename_note = true;
                            }
                        } else {
                            self.set_status(msg.clone());
                        }
                    }
                    AppEvent::RequestOpenNote(id) => {
                        self.active_note = Some(id.clone());
                        if self.is_compact_layout() {
                            self.active_side_plugin = None;
                            self.active_right_plugin = None;
                        }
                    }
                    AppEvent::RequestOpenFile(path) => {
                        let mut ctx = ModuleContext {
                            vault: &mut self.vault,
                            index: &mut self.index,
                            settings: &mut self.settings,
                            theme_kind: &mut self.theme_kind,
                            event_bus: &mut self.event_bus,
                            active_note: &mut self.active_note,
                        };
                        if let Some(mod_id) = self.modules.open_file(path, &mut ctx) {
                            self.active_main_plugin = Some(mod_id.to_string());
                            if self.is_compact_layout() {
                                self.active_side_plugin = None;
                                self.active_right_plugin = None;
                            }
                            already_dispatched = true;
                        }
                    }
                    AppEvent::NoteDeleted(id) => {
                        if self.active_note.as_ref() == Some(id) {
                            self.active_note = None;
                        }
                        let before = self.settings.pinned_notes.len();
                        self.settings.pinned_notes.retain(|p| p != id.as_str());
                        if self.settings.pinned_notes.len() != before {
                            let _ = self.settings.save_to_file(&self.settings_path);
                        }
                    }
                    AppEvent::NoteRenamed { old, new } => {
                        if self.active_note.as_ref() == Some(old) {
                            self.active_note = Some(new.clone());
                        }
                        let mut changed = false;
                        for p in &mut self.settings.pinned_notes {
                            if p == old.as_str() {
                                *p = new.as_str().to_string();
                                changed = true;
                            }
                        }
                        if changed {
                            let _ = self.settings.save_to_file(&self.settings_path);
                        }
                    }
                    AppEvent::SaveSettings => {
                        let _ = self.settings.save_to_file(&self.settings_path);
                    }
                    _ => {}
                }

                if !already_dispatched {
                    let mut ctx = ModuleContext {
                        vault: &mut self.vault,
                        index: &mut self.index,
                        settings: &mut self.settings,
                        theme_kind: &mut self.theme_kind,
                        event_bus: &mut self.event_bus,
                        active_note: &mut self.active_note,
                    };
                    self.modules.dispatch_event(&event, &mut ctx);
                }
            }
        }
    }
}
