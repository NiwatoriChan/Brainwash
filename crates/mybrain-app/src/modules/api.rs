//! Standard Module API definitions for Brainwash.
//!
//! Every built-in and custom feature module implements [`Module`], declares its metadata
//! and capabilities through [`ModuleManifest`], and interacts with the shell and vault
//! through [`ModuleContext`] and [`AppEvent`].

use std::any::Any;

use mybrain_core::events_bus::{AppEvent, EventBus};
use mybrain_core::index::LinkIndex;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;
use rune::{El, Icon, Key, KeyEvent};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::shell::AppShell;
use crate::theme::{self, ThemeKind, Tokens};

/// Placement slot on the vertical left icon ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonSlot {
    Top,
    Bottom,
}

/// Primary presentation surface for a module's UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleViewType {
    /// Renders in the central workspace area (e.g. Markdown Editor, Graph, Daily, Canvas).
    MainWorkspace,
    /// Renders inside the collapsible left sidebar panel next to the ribbon (e.g. File Explorer).
    SidePanel,
    /// Renders inside the collapsible right panel (e.g. Connections & Backlinks).
    RightPanel,
    /// Renders as a floating modal dialog overlay (e.g. Emoji Picker).
    ModalOverlay,
    /// Headless or background service.
    Background,
}

impl ModuleViewType {
    pub fn badge(self) -> &'static str {
        match self {
            ModuleViewType::MainWorkspace => "Workspace",
            ModuleViewType::SidePanel => "Left Panel",
            ModuleViewType::RightPanel => "Right Panel",
            ModuleViewType::ModalOverlay => "Modal",
            ModuleViewType::Background => "Background",
        }
    }
}

/// Icon reference usable by both built-in and custom modules.
#[derive(Debug, Clone, Copy)]
pub enum ModuleIcon {
    /// Named theme icon resolved via [`crate::theme::ribbon_icon`].
    Named(&'static str),
    /// Direct static SVG [`rune::Icon`] supplied by the module.
    Svg(&'static Icon),
}

impl ModuleIcon {
    pub fn resolve(self) -> &'static Icon {
        match self {
            ModuleIcon::Named(name) => theme::ribbon_icon(name),
            ModuleIcon::Svg(ic) => ic,
        }
    }
}

/// Ribbon button configuration provided by a module.
#[derive(Debug, Clone, Copy)]
pub struct RibbonButton {
    pub icon: ModuleIcon,
    pub tooltip: &'static str,
    pub slot: RibbonSlot,
    pub view_type: ModuleViewType,
    pub priority: u8,
}

/// Vault file-type handler declared by a module so Explorer and `AppEvent::RequestOpenFile`
/// can discover, display, create, and open module-owned files without hardcoding them.
#[derive(Debug, Clone, Copy)]
pub struct FileHandler {
    /// Case-insensitive filename suffixes (e.g. `&[".canvas"]`, `&[".drawing", ".drawing.json"]`).
    pub extensions: &'static [&'static str],
    /// Short badge label shown in Explorer rows (e.g. `"canvas"`, `"draw"`).
    pub badge: &'static str,
    /// Icon rendered in Explorer rows and optional create buttons.
    pub icon: ModuleIcon,
    /// Optional label for the Explorer folder context menu (e.g. `Some("New canvas")`).
    pub create_label: Option<&'static str>,
    /// Optional command ID triggered by a quick-create button in the Explorer header.
    pub header_create_command: Option<&'static str>,
    /// Tooltip for the Explorer header quick-create button.
    pub header_create_tooltip: Option<&'static str>,
}

impl FileHandler {
    /// Returns `true` if `rel_path` ends with one of this handler's extensions (case-insensitive).
    pub fn matches_path(&self, rel_path: &str) -> bool {
        let lower = rel_path.to_ascii_lowercase();
        self.extensions
            .iter()
            .any(|ext| lower.ends_with(&ext.to_ascii_lowercase()))
    }
}

/// Static metadata and capability descriptor for a [`Module`].
#[derive(Debug, Clone, Copy)]
pub struct ModuleManifest {
    pub id: &'static str,
    pub aliases: &'static [&'static str],
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub view_type: ModuleViewType,
    pub ribbon_button: Option<RibbonButton>,
    pub file_handlers: &'static [FileHandler],
    pub default_enabled: bool,
}

/// Command Palette action contributed by a module.
#[derive(Debug, Clone)]
pub struct ModuleCommand {
    pub id: String,
    pub title: String,
    pub shortcut: Option<String>,
    pub module_id: &'static str,
}

/// Key matcher for a declarative [`ModuleShortcut`].
#[derive(Debug, Clone, PartialEq)]
pub enum ShortcutKey {
    /// Platform command character matched via `KeyEvent::is_command`.
    Command(char),
    /// Non-character key matched directly against `ev.key`.
    Special(Key),
}

/// Determines when a declarative [`ModuleShortcut`] fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutScope {
    /// Fires whenever the module is enabled.
    Global,
    /// Fires only when the module is currently active in the shell.
    WhenActive,
}

/// Declarative keyboard shortcut bound to a module command ID.
#[derive(Debug, Clone)]
pub struct ModuleShortcut {
    pub key: ShortcutKey,
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub command_id: &'static str,
    pub scope: ShortcutScope,
}

impl ModuleShortcut {
    /// Shortcut matching `Ctrl+<c>` / `Cmd+<c>`.
    pub const fn cmd(c: char, command_id: &'static str) -> Self {
        Self {
            key: ShortcutKey::Command(c),
            cmd: true,
            shift: false,
            alt: false,
            command_id,
            scope: ShortcutScope::Global,
        }
    }

    /// Shortcut matching `Ctrl+Shift+<c>` / `Cmd+Shift+<c>`.
    pub const fn cmd_shift(c: char, command_id: &'static str) -> Self {
        Self {
            key: ShortcutKey::Command(c),
            cmd: true,
            shift: true,
            alt: false,
            command_id,
            scope: ShortcutScope::Global,
        }
    }

    /// Shortcut matching `Alt+<key>`.
    pub const fn alt_special(key: Key, command_id: &'static str) -> Self {
        Self {
            key: ShortcutKey::Special(key),
            cmd: false,
            shift: false,
            alt: true,
            command_id,
            scope: ShortcutScope::Global,
        }
    }

    /// Shortcut matching `Ctrl+<key>` / `Cmd+<key>`.
    pub const fn cmd_special(key: Key, command_id: &'static str) -> Self {
        Self {
            key: ShortcutKey::Special(key),
            cmd: true,
            shift: false,
            alt: false,
            command_id,
            scope: ShortcutScope::Global,
        }
    }

    /// Restrict this shortcut so it fires only when the module is active.
    pub const fn when_active(mut self) -> Self {
        self.scope = ShortcutScope::WhenActive;
        self
    }

    /// Returns `true` if `ev` matches this shortcut's key and modifiers.
    pub fn matches(&self, ev: &KeyEvent) -> bool {
        if ev.mods.cmd != self.cmd || ev.mods.shift != self.shift || ev.mods.alt != self.alt {
            return false;
        }
        match &self.key {
            ShortcutKey::Command(c) => ev.is_command(*c),
            ShortcutKey::Special(k) => &ev.key == k,
        }
    }
}

/// Summary metadata for display in Settings and diagnostics.
#[derive(Clone, Debug)]
pub struct ModuleInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub view_type: ModuleViewType,
    pub enabled: bool,
}

/// Currently active module IDs in each shell slot.
#[derive(Clone, Copy, Debug, Default)]
pub struct ActiveModules<'a> {
    pub main: Option<&'a str>,
    pub side: Option<&'a str>,
    pub right: Option<&'a str>,
}

impl<'a> ActiveModules<'a> {
    pub fn is_active(&self, id: &str) -> bool {
        self.main == Some(id) || self.side == Some(id) || self.right == Some(id)
    }
}

/// Execution context passed to modules during lifecycle, command, event, poll, and key hooks.
pub struct ModuleContext<'a> {
    pub vault: &'a mut Vault,
    pub index: &'a mut LinkIndex,
    pub settings: &'a mut AppSettings,
    pub theme_kind: &'a mut ThemeKind,
    pub event_bus: &'a mut EventBus,
    pub active_note: &'a mut Option<NoteId>,
}

impl<'a> ModuleContext<'a> {
    /// Emit an application event onto the decoupled message bus.
    pub fn emit(&mut self, event: AppEvent) {
        self.event_bus.emit(event);
    }

    /// Display a transient status toast in the shell status bar.
    pub fn toast(&mut self, message: impl Into<String>) {
        self.event_bus.emit(AppEvent::StatusMessage(message.into()));
    }

    /// Request opening a note in the note editor module.
    pub fn open_note(&mut self, note_id: NoteId) {
        self.event_bus.emit(AppEvent::RequestOpenNote(note_id));
    }

    /// Request opening a non-Markdown vault file handled by a registered module.
    pub fn open_file(&mut self, rel_path: impl Into<String>) {
        self.event_bus
            .emit(AppEvent::RequestOpenFile(rel_path.into()));
    }

    /// Request opening a modal overlay by name/payload.
    pub fn open_modal(&mut self, name: impl Into<String>) {
        self.event_bus.emit(AppEvent::OpenModal(name.into()));
    }

    /// Request activating a main workspace module by ID.
    pub fn activate_module(&mut self, module_id: &str) {
        self.event_bus
            .emit(AppEvent::ActivatePlugin(module_id.to_string()));
    }

    /// Request toggling a left side panel module.
    pub fn toggle_side_panel(&mut self, module_id: &str) {
        self.event_bus
            .emit(AppEvent::ToggleSidePanel(module_id.to_string()));
    }

    /// Request toggling a right panel module.
    pub fn toggle_right_panel(&mut self, module_id: &str) {
        self.event_bus
            .emit(AppEvent::ToggleRightPanel(module_id.to_string()));
    }

    /// Request persisting `AppSettings` to disk.
    pub fn save_settings(&mut self) {
        self.event_bus.emit(AppEvent::SaveSettings);
    }

    /// Returns the currently active note ID, if any.
    pub fn active_note(&self) -> Option<&NoteId> {
        self.active_note.as_ref()
    }

    /// Updates the shell's active note pointer.
    pub fn set_active_note(&mut self, note_id: Option<NoteId>) {
        *self.active_note = note_id;
    }

    /// Rebuilds the vault link index after vault mutations.
    pub fn rebuild_index(&mut self) {
        *self.index = LinkIndex::build(self.vault);
    }

    /// Deserializes typed per-module configuration from `AppSettings::plugin_configs`.
    pub fn config<T: DeserializeOwned>(&self, module_id: &str) -> Option<T> {
        let val = self.settings.plugin_configs.get(module_id)?.clone();
        serde_json::from_value(val).ok()
    }

    /// Serializes typed per-module configuration into `AppSettings::plugin_configs`
    /// and schedules settings persistence.
    pub fn set_config<T: Serialize>(&mut self, module_id: &str, value: &T) {
        if let Ok(json) = serde_json::to_value(value) {
            self.settings
                .plugin_configs
                .insert(module_id.to_string(), json);
            self.save_settings();
        }
    }
}

/// Standard trait implemented by every built-in and custom Brainwash module.
///
/// Only [`manifest`](Self::manifest), [`as_any`](Self::as_any), and
/// [`as_any_mut`](Self::as_any_mut) are required; all lifecycle, command,
/// event, polling, key, file-handler, and view hooks have sensible defaults.
pub trait Module: Any + Send + Sync {
    // --- Identity & downcasting ---
    fn manifest(&self) -> ModuleManifest;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;

    // --- Lifecycle ---
    fn on_enable(&mut self, _ctx: &mut ModuleContext) {}
    fn on_disable(&mut self, _ctx: &mut ModuleContext) {}

    // --- Commands & shortcuts ---
    fn commands(&self) -> Vec<ModuleCommand> {
        Vec::new()
    }
    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        Vec::new()
    }
    fn execute_command(&mut self, _command_id: &str, _ctx: &mut ModuleContext) {}

    // --- Events, polling & input ---
    fn on_event(&mut self, _event: &AppEvent, _ctx: &mut ModuleContext) {}
    fn on_poll(&mut self, _t: f32, _is_active: bool, _ctx: &mut ModuleContext) -> bool {
        false
    }
    fn on_key(&mut self, _ev: &KeyEvent, _is_active: bool, _ctx: &mut ModuleContext) -> bool {
        false
    }
    fn dismiss_overlay(&mut self) -> bool {
        false
    }

    // --- Vault file & Explorer integration ---
    fn open_file(&mut self, _rel_path: &str, _ctx: &mut ModuleContext) -> bool {
        false
    }
    fn create_file_in_folder(&mut self, _folder: Option<&str>, _ctx: &mut ModuleContext) {}
    fn active_file(&self) -> Option<&str> {
        None
    }
    fn reserved_folders(&self, _settings: &AppSettings) -> Vec<String> {
        Vec::new()
    }
    fn hides_note_from_explorer(
        &self,
        _id: &NoteId,
        _vault: &Vault,
        _settings: &AppSettings,
    ) -> bool {
        false
    }

    // --- Declarative Rune views ---
    fn view_main(&self, _shell: &AppShell, _t: &Tokens) -> Option<El> {
        None
    }
    fn view_side_panel(&self, _shell: &AppShell, _t: &Tokens) -> Option<El> {
        None
    }
    fn view_right_panel(&self, _shell: &AppShell, _t: &Tokens) -> Option<El> {
        None
    }
    fn view_overlays(&self, _shell: &AppShell, _t: &Tokens, _overlays: &mut Vec<El>) {}
    fn view_settings(&self, _shell: &AppShell, _t: &Tokens) -> Option<El> {
        None
    }
}
