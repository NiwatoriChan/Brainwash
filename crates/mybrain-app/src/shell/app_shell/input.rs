//! Keyboard routing and periodic background polling for `AppShell`.

use rune::{Key, KeyEvent, Tx};

use crate::modules::{ActiveModules, ModuleContext};
use crate::shell::app_shell::{AppShell, STATUS_TTL};
use crate::shell::command_palette;

impl AppShell {
    pub fn on_key_capture(&mut self, ev: &KeyEvent, _tx: &mut Tx) -> bool {
        if command_palette::handle_key(self, ev) {
            return true;
        }

        if ev.key == Key::Escape {
            if self.dialogs_state.new_file_menu.is_some() {
                self.dialogs_state.new_file_menu = None;
                return true;
            }
            if self.show_settings_dialog {
                self.show_settings_dialog = false;
                self.settings_modal_state.pending_ui_scale = None;
                return true;
            }
            if self.vault_switcher_state.is_open {
                self.vault_switcher_state.is_open = false;
                return true;
            }
            if self.dialogs_state.show_new_note
                || self.dialogs_state.show_rename_note
                || self.dialogs_state.show_new_folder
                || self.dialogs_state.show_custom_color
            {
                self.dialogs_state.show_new_note = false;
                self.dialogs_state.show_rename_note = false;
                self.dialogs_state.show_new_folder = false;
                self.dialogs_state.show_custom_color = false;
                return true;
            }
            if self.modules.dismiss_any_overlay() {
                return true;
            }
            if self.is_compact_layout() {
                if self.active_right_plugin.is_some() {
                    self.active_right_plugin = None;
                    return true;
                }
                if self.active_side_plugin.is_some() {
                    self.active_side_plugin = None;
                    return true;
                }
            }
        }

        // Core shell shortcuts
        if ev.mods.cmd {
            if ev.is_command('p') {
                self.command_palette_state.is_open = !self.command_palette_state.is_open;
                if self.command_palette_state.is_open {
                    self.command_palette_state.query.focused = true;
                }
                return true;
            }
            if ev.is_command('n') {
                self.dialogs_state.show_new_note = true;
                self.dialogs_state.new_note_title.focused = true;
                return true;
            }
            if ev.is_command(',') {
                self.settings_modal_state.sync_from_settings(&self.settings);
                self.show_settings_dialog = true;
                return true;
            }
            if ev.is_command('o') {
                self.vault_switcher_state.is_open = true;
                self.vault_switcher_state.input_path.focused = true;
                return true;
            }
            if ev.is_command('r') && ev.mods.shift {
                self.reload_vault_from_disk();
                return true;
            }
        }

        // Delegate all module shortcuts and custom key hooks dynamically
        let active = ActiveModules {
            main: self.active_main_plugin.as_deref(),
            side: self.active_side_plugin.as_deref(),
            right: self.active_right_plugin.as_deref(),
        };
        let mut ctx = ModuleContext {
            vault: &mut self.vault,
            index: &mut self.index,
            settings: &mut self.settings,
            theme_kind: &mut self.theme_kind,
            event_bus: &mut self.event_bus,
            active_note: &mut self.active_note,
        };
        let handled = self.modules.handle_key(ev, active, &mut ctx);
        if !self.event_bus.is_empty() {
            self.process_events();
        }
        handled
    }

    pub fn poll(&mut self, t: f32) -> bool {
        let mut changed = false;

        if !self.event_bus.is_empty() {
            self.process_events();
            changed = true;
        }

        if let Some((_, at)) = &self.status {
            if at.elapsed() >= STATUS_TTL {
                self.status = None;
                changed = true;
            }
        }

        let active = ActiveModules {
            main: self.active_main_plugin.as_deref(),
            side: self.active_side_plugin.as_deref(),
            right: self.active_right_plugin.as_deref(),
        };
        let mut ctx = ModuleContext {
            vault: &mut self.vault,
            index: &mut self.index,
            settings: &mut self.settings,
            theme_kind: &mut self.theme_kind,
            event_bus: &mut self.event_bus,
            active_note: &mut self.active_note,
        };
        if self.modules.poll_all(t, active, &mut ctx) {
            changed = true;
        }

        if !self.event_bus.is_empty() {
            self.process_events();
            changed = true;
        }

        changed
    }
}
