//! Main application shell coordinating vault, index, settings, event bus, and modules (Rune).
//!
//! `AppShell` contains **zero** hardcoded concrete module types. All feature views,
//! background timers, shortcuts, file handlers, overlays, and reserved folders are
//! routed dynamically through [`ModuleRegistry`].

mod events;
mod input;
#[cfg(test)]
mod tests;
mod view;

pub use view::{UI_SCALE_MAX, UI_SCALE_MIN, sanitize_ui_scale};

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use mybrain_core::daily::DailyNotes;
use mybrain_core::events_bus::{AppEvent, EventBus};
use mybrain_core::index::LinkIndex;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;
use rune::Color;

use crate::modules::{Module, ModuleContext, ModuleRegistry, ModuleViewType};
use crate::shell::command_palette::CommandPaletteState;
use crate::shell::dialogs::DialogsState;
use crate::shell::settings_modal::SettingsModalState;
use crate::shell::vault_switcher::VaultSwitcherState;
use crate::theme::{self, ThemeKind};

pub const STATUS_TTL: std::time::Duration = std::time::Duration::from_secs(4);

pub struct AppShell {
    pub vault: Vault,
    pub index: LinkIndex,
    pub settings: AppSettings,
    pub settings_path: PathBuf,
    pub theme_kind: ThemeKind,
    pub event_bus: EventBus,
    pub modules: ModuleRegistry,

    pub active_main_plugin: Option<String>,
    pub active_side_plugin: Option<String>,
    pub active_right_plugin: Option<String>,
    pub active_note: Option<NoteId>,

    pub side_panel_width: f32,
    pub right_panel_width: f32,
    pub(super) side_resize_start: f32,
    pub(super) right_resize_start: f32,
    /// Tracks whether the most recent frame rendered in compact/mobile layout (`width < 760`).
    pub compact_layout: AtomicBool,
    /// Last effective zoom factor passed to `cx.zoom(...)` (stored as `f32::to_bits`).
    pub(super) applied_zoom: AtomicU32,

    pub status: Option<(String, Instant)>,

    // Core shell dialogs & modals
    pub command_palette_state: CommandPaletteState,
    pub vault_switcher_state: VaultSwitcherState,
    pub settings_modal_state: SettingsModalState,
    pub show_settings_dialog: bool,
    pub dialogs_state: DialogsState,
}

impl AppShell {
    /// Opens a vault using the default built-in + custom modules.
    pub fn new(vault_path: PathBuf) -> Result<Self, mybrain_core::Error> {
        Self::new_with_modules(vault_path, |_, _| {})
    }

    /// Opens a vault and invokes `register_extra` to register additional custom modules.
    pub fn new_with_modules(
        vault_path: PathBuf,
        register_extra: impl FnOnce(&mut ModuleRegistry, &AppSettings),
    ) -> Result<Self, mybrain_core::Error> {
        let vault = Vault::open(&vault_path)?;
        let index = LinkIndex::build(&vault);
        let settings_path = vault_path.join(".mybrain").join("settings.json");
        let settings = AppSettings::load_from_file(&settings_path);
        let theme_kind = ThemeKind::from_str_or_default(&settings.theme);
        let event_bus = EventBus::new();
        let mut modules = ModuleRegistry::with_defaults(&settings);
        register_extra(&mut modules, &settings);

        let active_main = if modules.is_enabled("core.markdown") {
            Some("core.markdown".to_string())
        } else {
            modules
                .first_enabled_with_view(ModuleViewType::MainWorkspace)
                .map(ToString::to_string)
        };

        let active_side = if cfg!(target_os = "android") {
            None
        } else if modules.is_enabled("core.explorer") {
            Some("core.explorer".to_string())
        } else {
            modules
                .first_enabled_with_view(ModuleViewType::SidePanel)
                .map(ToString::to_string)
        };

        let mut settings_modal_state = SettingsModalState::default();
        settings_modal_state.sync_from_settings(&settings);

        let mut shell = Self {
            vault,
            index,
            settings,
            settings_path,
            theme_kind,
            event_bus,
            modules,
            active_main_plugin: active_main,
            active_side_plugin: active_side,
            active_right_plugin: None,
            active_note: None,
            side_panel_width: 260.0,
            right_panel_width: 280.0,
            side_resize_start: 260.0,
            right_resize_start: 280.0,
            compact_layout: AtomicBool::new(cfg!(target_os = "android")),
            applied_zoom: AtomicU32::new(1.0_f32.to_bits()),
            status: None,
            command_palette_state: CommandPaletteState::default(),
            vault_switcher_state: VaultSwitcherState::default(),
            settings_modal_state,
            show_settings_dialog: false,
            dialogs_state: DialogsState::default(),
        };

        // Restore previously open tabs and active note if they still exist in the vault.
        let saved_tabs = shell.settings.last_open_tabs.clone();
        let saved_active = shell.settings.last_active_note.clone();
        for tab in &saved_tabs {
            if let Ok(id) = NoteId::new(tab) {
                if shell.vault.contains(&id) {
                    shell.event_bus.emit(AppEvent::RequestOpenNote(id));
                }
            }
        }
        if let Some(ref active) = saved_active {
            if let Ok(id) = NoteId::new(active) {
                if shell.vault.contains(&id) {
                    shell.event_bus.emit(AppEvent::RequestOpenNote(id));
                }
            }
        }
        if !shell.event_bus.is_empty() {
            shell.process_events();
        }

        Ok(shell)
    }

    /// Returns `true` when the shell is currently rendering in compact/mobile layout.
    pub fn is_compact_layout(&self) -> bool {
        self.compact_layout.load(Ordering::Relaxed)
    }

    /// Borrow a registered module immutably by concrete type.
    pub fn module<M: Module + 'static>(&self) -> Option<&M> {
        self.modules.get_typed::<M>()
    }

    /// Borrow a registered module mutably by concrete type.
    pub fn module_mut<M: Module + 'static>(&mut self) -> Option<&mut M> {
        self.modules.get_typed_mut::<M>()
    }

    /// Borrow a registered module immutably by ID/alias and concrete type.
    pub fn module_by_id<M: Module + 'static>(&self, id: &str) -> Option<&M> {
        self.modules.get_typed_by_id::<M>(id)
    }

    /// Borrow a registered module mutably by ID/alias and concrete type.
    pub fn module_by_id_mut<M: Module + 'static>(&mut self, id: &str) -> Option<&mut M> {
        self.modules.get_typed_by_id_mut::<M>(id)
    }

    /// Run a closure with mutable access to the registry and a [`ModuleContext`],
    /// then automatically process any emitted events.
    pub fn with_module_ctx<R>(
        &mut self,
        f: impl FnOnce(&mut ModuleRegistry, &mut ModuleContext) -> R,
    ) -> R {
        let mut ctx = ModuleContext {
            vault: &mut self.vault,
            index: &mut self.index,
            settings: &mut self.settings,
            theme_kind: &mut self.theme_kind,
            event_bus: &mut self.event_bus,
            active_note: &mut self.active_note,
        };
        let out = f(&mut self.modules, &mut ctx);
        if !self.event_bus.is_empty() {
            self.process_events();
        }
        out
    }

    /// Run a closure with mutable access to module `M` and a [`ModuleContext`],
    /// draining emitted events afterward.
    pub fn with_module_mut<M: Module + 'static, R>(
        &mut self,
        f: impl FnOnce(&mut M, &mut ModuleContext) -> R,
    ) -> Option<R> {
        let out = self.with_module_ctx(|reg, ctx| reg.get_typed_mut::<M>().map(|m| f(m, ctx)));
        out
    }

    /// Run a closure with mutable access to module `M` selected by ID/alias
    /// and a [`ModuleContext`], draining emitted events afterward.
    pub fn with_module_by_id_mut<M: Module + 'static, R>(
        &mut self,
        id: &str,
        f: impl FnOnce(&mut M, &mut ModuleContext) -> R,
    ) -> Option<R> {
        self.with_module_ctx(|reg, ctx| reg.get_typed_by_id_mut::<M>(id).map(|m| f(m, ctx)))
    }

    pub fn execute_module_command(&mut self, module_id: &str, command_id: &str) {
        self.with_module_ctx(|reg, ctx| reg.execute_command(module_id, command_id, ctx));
    }

    pub fn toggle_module_enabled(&mut self, module_id: &str, enable: bool) {
        let canonical = self
            .modules
            .canonical_id(module_id)
            .map(ToString::to_string);
        let mut ctx = ModuleContext {
            vault: &mut self.vault,
            index: &mut self.index,
            settings: &mut self.settings,
            theme_kind: &mut self.theme_kind,
            event_bus: &mut self.event_bus,
            active_note: &mut self.active_note,
        };
        if enable {
            self.modules.enable(module_id, &mut ctx);
        } else {
            self.modules.disable(module_id, &mut ctx);
            if let Some(ref cid) = canonical {
                if self.active_main_plugin.as_deref() == Some(cid.as_str()) {
                    self.active_main_plugin = None;
                }
                if self.active_side_plugin.as_deref() == Some(cid.as_str()) {
                    self.active_side_plugin = None;
                }
                if self.active_right_plugin.as_deref() == Some(cid.as_str()) {
                    self.active_right_plugin = None;
                }
            }
        }
        let _ = self.settings.save_to_file(&self.settings_path);
        if !self.event_bus.is_empty() {
            self.process_events();
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), Instant::now()));
    }

    pub fn active_status(&self) -> Option<&str> {
        self.status.as_ref().and_then(|(msg, at)| {
            if at.elapsed() < STATUS_TTL {
                Some(msg.as_str())
            } else {
                None
            }
        })
    }

    /// Returns `true` if `folder` matches or sits inside any folder reserved by an enabled module.
    pub fn is_reserved_special_folder(&self, folder: &str) -> bool {
        let clean = folder.trim().trim_matches('/').to_lowercase();
        for reserved in self.modules.reserved_folders(&self.settings) {
            let r = reserved.trim().trim_matches('/').to_lowercase();
            if !r.is_empty() && (clean == r || clean.starts_with(&format!("{r}/"))) {
                return true;
            }
        }
        false
    }

    pub fn is_daily_note(&self, id: &NoteId) -> bool {
        let daily = DailyNotes {
            folder: self.settings.daily_folder.clone(),
            ..Default::default()
        };
        daily.date_of(id).is_some()
    }

    pub fn is_event_note(&self, id: &NoteId) -> bool {
        id.as_str()
            .starts_with(&format!("{}/", self.settings.events_folder))
            || self
                .vault
                .get(id)
                .is_some_and(|n| mybrain_core::Event::from_note(n).is_some())
    }

    pub fn is_daily_or_event_folder(&self, folder: &str) -> bool {
        let clean = folder.trim().trim_matches('/');
        let daily = self.settings.daily_folder.trim().trim_matches('/');
        let events = self.settings.events_folder.trim().trim_matches('/');

        clean.eq_ignore_ascii_case(daily)
            || clean
                .to_lowercase()
                .starts_with(&format!("{}/", daily.to_lowercase()))
            || clean.eq_ignore_ascii_case(events)
            || clean
                .to_lowercase()
                .starts_with(&format!("{}/", events.to_lowercase()))
    }

    pub fn get_folder_emoji(&self, folder: &str) -> Option<String> {
        let clean = folder.trim_end_matches('/');
        self.settings.folder_emojis.get(clean).cloned()
    }

    pub fn set_folder_emoji(&mut self, folder: &str, emoji: Option<&str>) {
        let clean = folder.trim_end_matches('/').to_string();
        if let Some(e) = emoji {
            self.settings.folder_emojis.insert(clean, e.to_string());
        } else {
            self.settings.folder_emojis.remove(&clean);
        }
        let _ = self.settings.save_to_file(&self.settings_path);
    }

    pub fn get_folder_color(&self, folder: &str) -> Option<Color> {
        let clean = folder.trim_end_matches('/');
        self.settings
            .folder_colors
            .get(clean)
            .and_then(|c| theme::parse_color_str(c))
    }

    pub fn get_folder_color_name(&self, folder: &str) -> Option<String> {
        let clean = folder.trim_end_matches('/');
        self.settings.folder_colors.get(clean).cloned()
    }

    pub fn set_folder_color(&mut self, folder: &str, color: Option<&str>) {
        let clean = folder.trim_end_matches('/').to_string();
        if let Some(c) = color {
            self.settings.folder_colors.insert(clean, c.to_string());
        } else {
            self.settings.folder_colors.remove(&clean);
        }
        let _ = self.settings.save_to_file(&self.settings_path);
    }

    pub fn get_note_color(&self, id: &NoteId) -> Option<Color> {
        let note = self.vault.get(id)?;
        let fm = note.frontmatter();
        let color_val = fm.get("color")?;
        theme::parse_color_str(color_val)
    }

    pub fn get_note_color_name(&self, id: &NoteId) -> Option<String> {
        let note = self.vault.get(id)?;
        let fm = note.frontmatter();
        fm.get("color").map(ToString::to_string)
    }

    pub fn set_note_color(&mut self, id: &NoteId, color: Option<&str>) {
        if let Some(note) = self.vault.get(id) {
            let (mut fm, body) = mybrain_core::frontmatter::Frontmatter::parse(&note.content);
            if let Some(c) = color {
                fm.set("color", c.trim());
            } else {
                fm.remove("color");
            }
            let new_content = if fm.is_empty() {
                body.trim_start_matches('\n').to_string()
            } else {
                format!("{}{}", fm.render(), body.trim_start_matches('\n'))
            };
            let _ = self.vault.save(id, &new_content);
            self.index = LinkIndex::build(&self.vault);
            self.event_bus.emit(AppEvent::NoteModified(id.clone()));
            self.process_events();
        }
    }

    pub fn get_note_emoji(&self, id: &NoteId) -> Option<String> {
        let note = self.vault.get(id)?;
        let fm = note.frontmatter();
        if let Some(icon) = fm.get("icon") {
            return Some(icon.to_string());
        }
        theme::split_leading_emoji(id.name()).map(|(e, _)| e.to_string())
    }

    pub fn set_note_emoji(&mut self, id: &NoteId, emoji: Option<&str>) {
        if let Some(note) = self.vault.get(id) {
            let (mut fm, body) = mybrain_core::frontmatter::Frontmatter::parse(&note.content);
            if let Some(e) = emoji {
                fm.set("icon", e.trim());
            } else {
                fm.remove("icon");
            }
            let new_content = if fm.is_empty() {
                body.trim_start_matches('\n').to_string()
            } else {
                format!("{}{}", fm.render(), body.trim_start_matches('\n'))
            };
            let _ = self.vault.save(id, &new_content);
            self.index = LinkIndex::build(&self.vault);
            self.event_bus.emit(AppEvent::NoteModified(id.clone()));
            self.process_events();
        }
    }

    pub fn create_folder(
        &mut self,
        parent: Option<&str>,
        name: &str,
    ) -> Result<(), mybrain_core::Error> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(mybrain_core::Error::InvalidName(
                "Folder name cannot be empty".into(),
            ));
        }
        if let Some(p) = parent {
            if self.is_reserved_special_folder(p) {
                return Err(mybrain_core::Error::InvalidName(
                    "Cannot create subfolders inside reserved module folders".into(),
                ));
            }
        }
        let rel = match parent {
            Some(p) if !p.is_empty() => format!("{p}/{clean}"),
            _ => clean.to_owned(),
        };
        if self.is_reserved_special_folder(&rel) {
            return Err(mybrain_core::Error::InvalidName(
                "Cannot create folder with reserved name".into(),
            ));
        }
        self.vault.create_folder(&rel)?;
        Ok(())
    }
}
