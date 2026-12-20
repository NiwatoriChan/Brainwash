//! Dynamic, type-safe module registry with zero `unsafe` code.

use std::any::TypeId;
use std::collections::HashMap;

use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use mybrain_core::vault::Vault;
use rune::{El, KeyEvent};

use crate::modules::api::{
    ActiveModules, FileHandler, Module, ModuleCommand, ModuleContext, ModuleInfo, ModuleManifest,
    ModuleViewType, RibbonButton, ShortcutScope,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

struct ModuleEntry {
    module: Box<dyn Module>,
    manifest: ModuleManifest,
    enabled: bool,
}

/// Dynamic registry storing all built-in and custom Brainwash modules.
///
/// Modules are indexed by canonical ID, legacy aliases (declared in [`ModuleManifest::aliases`]),
/// and concrete [`TypeId`] for safe, zero-`unsafe` downcasting.
pub struct ModuleRegistry {
    entries: Vec<ModuleEntry>,
    id_index: HashMap<String, usize>,
    type_index: HashMap<TypeId, usize>,
    aliases: HashMap<String, String>,
}

impl Default for ModuleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ModuleRegistry {
    /// Creates an empty module registry.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            id_index: HashMap::new(),
            type_index: HashMap::new(),
            aliases: HashMap::new(),
        }
    }

    /// Registers a concrete module using `settings` to determine its initial enabled state.
    pub fn register<M: Module + 'static>(&mut self, module: M, settings: &AppSettings) {
        self.register_boxed(Box::new(module), TypeId::of::<M>(), settings);
    }

    /// Registers a pre-boxed module with an explicit `TypeId`.
    pub fn register_boxed(
        &mut self,
        module: Box<dyn Module>,
        type_id: TypeId,
        settings: &AppSettings,
    ) {
        let manifest = module.manifest();
        if let Some(&existing_idx) = self.id_index.get(manifest.id) {
            let entry = &mut self.entries[existing_idx];
            entry.module = module;
            entry.manifest = manifest;
            entry.enabled = initial_enabled(&manifest, settings);
            self.type_index.entry(type_id).or_insert(existing_idx);
            for alias in manifest.aliases {
                self.aliases
                    .insert((*alias).to_string(), manifest.id.to_string());
            }
            return;
        }

        let enabled = initial_enabled(&manifest, settings);
        let idx = self.entries.len();
        self.entries.push(ModuleEntry {
            module,
            manifest,
            enabled,
        });
        self.id_index.insert(manifest.id.to_string(), idx);
        self.type_index.entry(type_id).or_insert(idx);
        for alias in manifest.aliases {
            self.aliases
                .insert((*alias).to_string(), manifest.id.to_string());
        }
    }

    /// Resolves a canonical ID or legacy alias to the module's canonical ID.
    pub fn canonical_id(&self, id: &str) -> Option<&'static str> {
        self.resolve_index(id).map(|idx| self.entries[idx].manifest.id)
    }

    fn resolve_index(&self, id: &str) -> Option<usize> {
        if let Some(&idx) = self.id_index.get(id) {
            return Some(idx);
        }
        let canonical = self.aliases.get(id)?;
        self.id_index.get(canonical).copied()
    }

    /// Returns `true` if the module identified by `id` (or alias) is registered and enabled.
    pub fn is_enabled(&self, id: &str) -> bool {
        self.resolve_index(id)
            .is_some_and(|idx| self.entries[idx].enabled)
    }

    /// Enables a module dynamically, syncs canonical ID + aliases to `AppSettings`,
    /// and invokes its [`Module::on_enable`] lifecycle hook.
    pub fn enable(&mut self, id: &str, ctx: &mut ModuleContext) {
        let Some(idx) = self.resolve_index(id) else {
            return;
        };
        if self.entries[idx].enabled {
            return;
        }
        let entry = &mut self.entries[idx];
        entry.enabled = true;
        ctx.settings.set_plugin_enabled(entry.manifest.id, true);
        for alias in entry.manifest.aliases {
            ctx.settings.set_plugin_enabled(alias, true);
        }
        entry.module.on_enable(ctx);
    }

    /// Disables a module dynamically, invokes [`Module::on_disable`] to flush dirty state,
    /// and syncs canonical ID + aliases to `AppSettings`.
    pub fn disable(&mut self, id: &str, ctx: &mut ModuleContext) {
        let Some(idx) = self.resolve_index(id) else {
            return;
        };
        if !self.entries[idx].enabled {
            return;
        }
        let entry = &mut self.entries[idx];
        entry.module.on_disable(ctx);
        entry.enabled = false;
        ctx.settings.set_plugin_enabled(entry.manifest.id, false);
        for alias in entry.manifest.aliases {
            ctx.settings.set_plugin_enabled(alias, false);
        }
    }

    /// Looks up a registered module by concrete type.
    pub fn get_typed<M: Module + 'static>(&self) -> Option<&M> {
        let &idx = self.type_index.get(&TypeId::of::<M>())?;
        self.entries[idx].module.as_any().downcast_ref::<M>()
    }

    /// Mutably looks up a registered module by concrete type.
    pub fn get_typed_mut<M: Module + 'static>(&mut self) -> Option<&mut M> {
        let &idx = self.type_index.get(&TypeId::of::<M>())?;
        self.entries[idx].module.as_any_mut().downcast_mut::<M>()
    }

    /// Looks up a registered module by ID (or alias) and downcasts to `M`.
    pub fn get_typed_by_id<M: Module + 'static>(&self, id: &str) -> Option<&M> {
        let idx = self.resolve_index(id)?;
        self.entries[idx].module.as_any().downcast_ref::<M>()
    }

    /// Mutably looks up a registered module by ID (or alias) and downcasts to `M`.
    pub fn get_typed_by_id_mut<M: Module + 'static>(&mut self, id: &str) -> Option<&mut M> {
        let idx = self.resolve_index(id)?;
        self.entries[idx].module.as_any_mut().downcast_mut::<M>()
    }

    /// Dispatches an [`AppEvent`] to all enabled modules.
    pub fn dispatch_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        for entry in &mut self.entries {
            if entry.enabled {
                entry.module.on_event(event, ctx);
            }
        }
    }

    /// Calls [`Module::on_poll`] on all enabled modules, passing whether each is active.
    pub fn poll_all(&mut self, t: f32, active: ActiveModules<'_>, ctx: &mut ModuleContext) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            if entry.enabled {
                let is_active = active.is_active(entry.manifest.id);
                if entry.module.on_poll(t, is_active, ctx) {
                    changed = true;
                }
            }
        }
        changed
    }

    /// Handles a key event across enabled modules:
    /// 1. Active modules' `WhenActive` shortcuts, then active modules' `on_key(ev, true, ctx)`.
    /// 2. All enabled modules' `Global` shortcuts, then inactive enabled modules' `on_key(ev, false, ctx)`.
    pub fn handle_key(
        &mut self,
        ev: &KeyEvent,
        active: ActiveModules<'_>,
        ctx: &mut ModuleContext,
    ) -> bool {
        // Pass 1: active modules take precedence for WhenActive shortcuts and key hooks.
        for entry in &mut self.entries {
            if !entry.enabled || !active.is_active(entry.manifest.id) {
                continue;
            }
            if let Some(cmd_id) = entry
                .module
                .shortcuts()
                .into_iter()
                .find(|s| s.scope == ShortcutScope::WhenActive && s.matches(ev))
                .map(|s| s.command_id)
            {
                entry.module.execute_command(cmd_id, ctx);
                return true;
            }
            if entry.module.on_key(ev, true, ctx) {
                return true;
            }
        }

        // Pass 2: global shortcuts and background key hooks.
        for entry in &mut self.entries {
            if !entry.enabled {
                continue;
            }
            if let Some(cmd_id) = entry
                .module
                .shortcuts()
                .into_iter()
                .find(|s| s.scope == ShortcutScope::Global && s.matches(ev))
                .map(|s| s.command_id)
            {
                entry.module.execute_command(cmd_id, ctx);
                return true;
            }
            if !active.is_active(entry.manifest.id) && entry.module.on_key(ev, false, ctx) {
                return true;
            }
        }

        false
    }

    /// Attempts to dismiss an open overlay/popover across enabled modules.
    pub fn dismiss_any_overlay(&mut self) -> bool {
        for entry in &mut self.entries {
            if entry.enabled && entry.module.dismiss_overlay() {
                return true;
            }
        }
        false
    }

    /// Renders the main workspace view for `id` if registered and enabled.
    pub fn view_main(&self, id: &str, shell: &AppShell, t: &Tokens) -> Option<El> {
        let idx = self.resolve_index(id)?;
        let entry = &self.entries[idx];
        if !entry.enabled {
            return None;
        }
        entry.module.view_main(shell, t)
    }

    /// Renders the left side panel view for `id` if registered and enabled.
    pub fn view_side_panel(&self, id: &str, shell: &AppShell, t: &Tokens) -> Option<El> {
        let idx = self.resolve_index(id)?;
        let entry = &self.entries[idx];
        if !entry.enabled {
            return None;
        }
        entry.module.view_side_panel(shell, t)
    }

    /// Renders the right panel view for `id` if registered and enabled.
    pub fn view_right_panel(&self, id: &str, shell: &AppShell, t: &Tokens) -> Option<El> {
        let idx = self.resolve_index(id)?;
        let entry = &self.entries[idx];
        if !entry.enabled {
            return None;
        }
        entry.module.view_right_panel(shell, t)
    }

    /// Collects root-level overlays (modals, popovers, context menus) from all enabled modules.
    pub fn collect_overlays(&self, shell: &AppShell, t: &Tokens, out: &mut Vec<El>) {
        for entry in &self.entries {
            if entry.enabled {
                entry.module.view_overlays(shell, t, out);
            }
        }
    }

    /// Renders optional inline settings UI for an enabled module inside the Settings modal.
    pub fn view_settings_for(&self, id: &str, shell: &AppShell, t: &Tokens) -> Option<El> {
        let idx = self.resolve_index(id)?;
        let entry = &self.entries[idx];
        if !entry.enabled {
            return None;
        }
        entry.module.view_settings(shell, t)
    }

    /// Returns all `(module_id, FileHandler)` declarations from enabled modules.
    pub fn enabled_file_handlers(&self) -> Vec<(&'static str, FileHandler)> {
        let mut out = Vec::new();
        for entry in &self.entries {
            if entry.enabled {
                for handler in entry.manifest.file_handlers {
                    out.push((entry.manifest.id, *handler));
                }
            }
        }
        out
    }

    /// Opens a vault file using the first enabled module that handles its extension.
    /// Returns the handling module's canonical ID if opened.
    pub fn open_file(&mut self, rel_path: &str, ctx: &mut ModuleContext) -> Option<&'static str> {
        for entry in &mut self.entries {
            if !entry.enabled {
                continue;
            }
            if entry
                .manifest
                .file_handlers
                .iter()
                .any(|h| h.matches_path(rel_path))
                && entry.module.open_file(rel_path, ctx)
            {
                return Some(entry.manifest.id);
            }
        }
        None
    }

    /// Invokes [`Module::create_file_in_folder`] on the target enabled module.
    pub fn create_file_in_folder(
        &mut self,
        module_id: &str,
        folder: Option<&str>,
        ctx: &mut ModuleContext,
    ) {
        let Some(idx) = self.resolve_index(module_id) else {
            return;
        };
        if !self.entries[idx].enabled {
            return;
        }
        self.entries[idx].module.create_file_in_folder(folder, ctx);
    }

    /// Returns the currently open file path reported by `module_id`, if enabled.
    pub fn active_file_for(&self, module_id: &str) -> Option<&str> {
        let idx = self.resolve_index(module_id)?;
        let entry = &self.entries[idx];
        if !entry.enabled {
            return None;
        }
        entry.module.active_file()
    }

    /// Collects all reserved top-level folders declared by enabled modules.
    pub fn reserved_folders(&self, settings: &AppSettings) -> Vec<String> {
        let mut out = Vec::new();
        for entry in &self.entries {
            if entry.enabled {
                out.extend(entry.module.reserved_folders(settings));
            }
        }
        out
    }

    /// Returns `true` if any enabled module claims ownership of `id` and hides it from Explorer.
    pub fn hides_note_from_explorer(
        &self,
        id: &NoteId,
        vault: &Vault,
        settings: &AppSettings,
    ) -> bool {
        self.entries
            .iter()
            .any(|e| e.enabled && e.module.hides_note_from_explorer(id, vault, settings))
    }

    /// Returns all ribbon buttons for currently enabled modules, sorted by priority.
    pub fn enabled_ribbon_buttons(&self) -> Vec<(&'static str, RibbonButton)> {
        let mut buttons: Vec<(&'static str, RibbonButton)> = self
            .entries
            .iter()
            .filter(|e| e.enabled)
            .filter_map(|e| e.manifest.ribbon_button.map(|btn| (e.manifest.id, btn)))
            .collect();
        buttons.sort_by_key(|(_, b)| b.priority);
        buttons
    }

    /// Returns all Command Palette commands contributed by currently enabled modules.
    pub fn enabled_commands(&self) -> Vec<ModuleCommand> {
        let mut cmds = Vec::new();
        for entry in &self.entries {
            if entry.enabled {
                cmds.extend(entry.module.commands());
            }
        }
        cmds
    }

    /// Executes a command on the target enabled module (supports aliases).
    pub fn execute_command(&mut self, module_id: &str, command_id: &str, ctx: &mut ModuleContext) {
        let Some(idx) = self.resolve_index(module_id) else {
            return;
        };
        if !self.entries[idx].enabled {
            return;
        }
        self.entries[idx].module.execute_command(command_id, ctx);
    }

    /// Returns metadata summaries for all registered modules for display in Settings.
    pub fn modules_info(&self) -> Vec<ModuleInfo> {
        self.entries
            .iter()
            .map(|e| ModuleInfo {
                id: e.manifest.id,
                name: e.manifest.name,
                version: e.manifest.version,
                description: e.manifest.description,
                view_type: e.manifest.view_type,
                enabled: e.enabled,
            })
            .collect()
    }

    /// Returns the canonical ID of the first enabled module matching `view_type`.
    pub fn first_enabled_with_view(&self, view_type: ModuleViewType) -> Option<&'static str> {
        self.entries
            .iter()
            .find(|e| e.enabled && e.manifest.view_type == view_type)
            .map(|e| e.manifest.id)
    }
}

fn initial_enabled(manifest: &ModuleManifest, settings: &AppSettings) -> bool {
    let mut saw_setting = false;
    let mut all_true = true;

    if let Some(&val) = settings.enabled_plugins.get(manifest.id) {
        saw_setting = true;
        all_true &= val;
    }
    for alias in manifest.aliases {
        if let Some(&val) = settings.enabled_plugins.get(*alias) {
            saw_setting = true;
            all_true &= val;
        }
    }

    if saw_setting {
        all_true
    } else {
        manifest.default_enabled
    }
}

#[cfg(test)]
mod tests {
    use std::any::Any;

    use mybrain_core::events_bus::EventBus;
    use mybrain_core::index::LinkIndex;
    use rune::Key;

    use super::*;
    use crate::modules::api::{ModuleIcon, ModuleShortcut};
    use crate::theme::ThemeKind;

    const TEST_HANDLERS: &[FileHandler] = &[FileHandler {
        extensions: &[".demo"],
        badge: "demo",
        icon: ModuleIcon::Named("notes"),
        create_label: Some("New demo"),
        header_create_command: None,
        header_create_tooltip: None,
    }];

    struct MockModule {
        id: &'static str,
        aliases: &'static [&'static str],
        enabled_calls: usize,
        disabled_calls: usize,
        last_cmd: Option<String>,
        opened_file: Option<String>,
        overlay_open: bool,
        global_key: bool,
    }

    impl MockModule {
        fn new(id: &'static str, aliases: &'static [&'static str], global_key: bool) -> Self {
            Self {
                id,
                aliases,
                enabled_calls: 0,
                disabled_calls: 0,
                last_cmd: None,
                opened_file: None,
                overlay_open: false,
                global_key,
            }
        }
    }

    impl Module for MockModule {
        fn manifest(&self) -> ModuleManifest {
            ModuleManifest {
                id: self.id,
                aliases: self.aliases,
                name: self.id,
                version: "1.0.0",
                description: "mock",
                view_type: ModuleViewType::MainWorkspace,
                ribbon_button: None,
                file_handlers: if self.global_key { &[] } else { TEST_HANDLERS },
                default_enabled: true,
            }
        }
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
        fn on_enable(&mut self, _ctx: &mut ModuleContext) {
            self.enabled_calls += 1;
        }
        fn on_disable(&mut self, _ctx: &mut ModuleContext) {
            self.disabled_calls += 1;
        }
        fn shortcuts(&self) -> Vec<ModuleShortcut> {
            if self.global_key {
                vec![ModuleShortcut::cmd('k', "global_k")]
            } else {
                vec![ModuleShortcut::cmd('k', "active_k").when_active()]
            }
        }
        fn execute_command(&mut self, command_id: &str, _ctx: &mut ModuleContext) {
            self.last_cmd = Some(command_id.to_string());
        }
        fn dismiss_overlay(&mut self) -> bool {
            if self.overlay_open {
                self.overlay_open = false;
                true
            } else {
                false
            }
        }
        fn open_file(&mut self, rel_path: &str, _ctx: &mut ModuleContext) -> bool {
            self.opened_file = Some(rel_path.to_string());
            true
        }
        fn active_file(&self) -> Option<&str> {
            self.opened_file.as_deref()
        }
        fn reserved_folders(&self, _settings: &AppSettings) -> Vec<String> {
            if self.global_key {
                vec![]
            } else {
                vec!["DemoFolder".to_string()]
            }
        }
    }

    struct GlobalMock(MockModule);
    impl Module for GlobalMock {
        fn manifest(&self) -> ModuleManifest {
            self.0.manifest()
        }
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
        fn shortcuts(&self) -> Vec<ModuleShortcut> {
            self.0.shortcuts()
        }
        fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
            self.0.execute_command(command_id, ctx);
        }
    }

    fn make_ctx<R>(
        dir: &std::path::Path,
        settings: &mut AppSettings,
        f: impl FnOnce(&mut ModuleContext) -> R,
    ) -> R {
        let mut vault = Vault::open(dir).unwrap();
        let mut index = LinkIndex::build(&vault);
        let mut theme_kind = ThemeKind::Studio;
        let mut event_bus = EventBus::new();
        let mut active_note = None;
        let mut ctx = ModuleContext {
            vault: &mut vault,
            index: &mut index,
            settings,
            theme_kind: &mut theme_kind,
            event_bus: &mut event_bus,
            active_note: &mut active_note,
        };
        f(&mut ctx)
    }

    #[test]
    fn registry_aliases_enable_disable_and_typed_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = AppSettings::default();
        settings.set_plugin_enabled("legacy.mock", false);

        let mut reg = ModuleRegistry::new();
        reg.register(MockModule::new("test.mock", &["legacy.mock"], false), &settings);
        assert_eq!(reg.canonical_id("legacy.mock"), Some("test.mock"));
        assert!(!reg.is_enabled("test.mock"));
        assert!(!reg.is_enabled("legacy.mock"));

        make_ctx(dir.path(), &mut settings, |ctx| {
            reg.enable("legacy.mock", ctx);
            assert!(reg.is_enabled("test.mock"));
            assert_eq!(reg.get_typed::<MockModule>().unwrap().enabled_calls, 1);
            assert_eq!(ctx.settings.enabled_plugins.get("test.mock"), Some(&true));
            assert_eq!(ctx.settings.enabled_plugins.get("legacy.mock"), Some(&true));

            reg.disable("test.mock", ctx);
            assert!(!reg.is_enabled("test.mock"));
            assert_eq!(reg.get_typed::<MockModule>().unwrap().disabled_calls, 1);
            assert_eq!(ctx.settings.enabled_plugins.get("legacy.mock"), Some(&false));
        });
    }

    #[test]
    fn registry_shortcut_precedence_and_file_routing() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = AppSettings::default();
        let mut reg = ModuleRegistry::new();
        reg.register(GlobalMock(MockModule::new("test.global", &[], true)), &settings);
        reg.register(MockModule::new("test.active", &[], false), &settings);

        let ev = KeyEvent {
            key: Key::Command('k'),
            mods: rune::Mods {
                cmd: true,
                shift: false,
                alt: false,
                ..Default::default()
            },
        };

        make_ctx(dir.path(), &mut settings, |ctx| {
            let active = ActiveModules {
                main: Some("test.active"),
                ..Default::default()
            };
            assert!(reg.handle_key(&ev, active, ctx));
            assert_eq!(
                reg.get_typed::<MockModule>().unwrap().last_cmd.as_deref(),
                Some("active_k")
            );
            assert!(reg.get_typed::<GlobalMock>().unwrap().0.last_cmd.is_none());

            assert!(reg.handle_key(&ev, ActiveModules::default(), ctx));
            assert_eq!(
                reg.get_typed::<GlobalMock>().unwrap().0.last_cmd.as_deref(),
                Some("global_k")
            );

            assert_eq!(reg.open_file("folder/a.DEMO", ctx), Some("test.active"));
            assert_eq!(reg.active_file_for("test.active"), Some("folder/a.DEMO"));
            assert_eq!(reg.reserved_folders(ctx.settings), vec!["DemoFolder".to_string()]);
        });

        reg.get_typed_mut::<MockModule>().unwrap().overlay_open = true;
        assert!(reg.dismiss_any_overlay());
        assert!(!reg.dismiss_any_overlay());
    }
}
