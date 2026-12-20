# Custom Modules Guide

Brainwash exposes a standard, zero-`unsafe` Rust Module API (`mybrain_app::module_sdk`) so you can add new views, panels, file types, commands, shortcuts, overlays, and settings without touching `AppShell`, `ModuleRegistry`, or `Explorer`.

See [template.rs](../crates/mybrain-app/src/modules/custom/template.rs) for a complete, unit-tested reference module (`ScratchpadModule`).

---

## Option A: Drop-in Module Inside This Repo

1. Create `crates/mybrain-app/src/modules/custom/my_module/mod.rs` (and split views/state/modals into sibling files as it grows).
2. Implement `Module` from `crate::modules::sdk::*`.
3. Export `pub mod my_module;` in `crates/mybrain-app/src/modules/custom/mod.rs` and add one line to `register_custom_modules`:

```rust
pub fn register_custom_modules(registry: &mut ModuleRegistry, settings: &AppSettings) {
    registry.register(my_module::MyModule::new(), settings);
}
```

## Option B: External Crate / Binary

Add `mybrain-app` as a dependency and launch Brainwash with your own modules:

```rust
use mybrain_app::module_sdk::*;

fn main() {
    mybrain_app::run_app_with_modules(|registry, settings| {
        registry.register(MyModule::new(), settings);
    });
}
```

---

## Standard Module API Checklist

| Capability | Hook / Field | Notes |
|---|---|---|
| Identity & Ribbon | `manifest()` | Return `ModuleManifest` with unique `id`, optional `aliases`, `RibbonButton` (`ModuleIcon::Named` or `ModuleIcon::Svg`), and `default_enabled`. |
| Safe Downcasting | `as_any()` / `as_any_mut()` | Return `self` (used by `ModuleRegistry` and `sdk::*` helpers). |
| Lifecycle | `on_enable` / `on_disable` | Flush unsaved buffers or persist config when disabled. |
| Commands & Shortcuts | `commands()` / `shortcuts()` / `execute_command()` | Declarative `ModuleShortcut` supports `Global` and `WhenActive` scopes. |
| Events & Polling | `on_event` / `on_poll` | `on_poll(t, is_active, ctx)` replaces shell-hardcoded timers. |
| Input & Escape | `on_key` / `dismiss_overlay` | Return `true` when Escape closes a modal/popover/context menu. |
| Custom Vault Files | `manifest().file_handlers` + `open_file` + `create_file_in_folder` + `active_file` | Explorer discovers matching files automatically and routes clicks via `AppEvent::RequestOpenFile`. |
| Explorer Isolation | `reserved_folders` / `hides_note_from_explorer` | Hide module-managed folders/notes from the general tree. |
| Rune UI Views | `view_main`, `view_side_panel`, `view_right_panel`, `view_overlays`, `view_settings` | Use `sdk::bind_text_edit`, `sdk::on_module`, and `sdk::on_module_ctx`. |
| Persistent Config | `ctx.config::<T>(id)` / `ctx.set_config(id, &cfg)` | Stored safely inside `AppSettings::plugin_configs`. |

---

## Rune Callback Helpers

```rust
// Bind a TextEdit directly using Rune's `on_edit_opt`:
text_input(&self.buffer, theme::ts_body())
    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.buffer));

// Mutate module state on press:
theme::secondary_button(t, "Toggle")
    .on_press(sdk::on_module::<Self>(|m| m.enabled = !m.enabled));

// Mutate module state with vault/index/settings/event_bus access:
theme::primary_button(t, "Save")
    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| m.save(ctx)));
```

If you register multiple instances of the same module type, use `bind_text_edit_by_id`, `on_module_by_id`, and `on_module_ctx_by_id`.

---

## Verification

```bash
nix-shell --run "cargo test --workspace"
nix-shell --run "cargo clippy --workspace --all-targets"
```
