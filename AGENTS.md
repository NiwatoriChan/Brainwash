# Agent Guidelines for Brainwash (`mybrain`)

These rules are mandatory for every coding agent working in this repository.

## 1. Environment & Verification Commands
- This repository is developed on NixOS with dependencies declared in `shell.nix`. Always run Cargo commands inside `nix-shell`:
  - `nix-shell --run "cargo test --workspace"`
  - `nix-shell --run "cargo clippy --workspace --all-targets"`
  - `nix-shell --run "cargo build -p mybrain-app --bin brainwash"`
- The workspace sets `unsafe_code = "forbid"` and `clippy::all = "warn"`. Never introduce `unsafe` code or leave compiler/clippy warnings unaddressed.

## 2. Standard Module API (Zero Hardcoding)
- Every feature lives in `crates/mybrain-app/src/modules/<name>/` and implements `crate::modules::Module`.
- **Never** hardcode concrete module types, concrete struct fields, or manual `match id` dispatch tables inside:
  - `ModuleRegistry` (`src/modules/registry.rs`)
  - `AppShell` (`src/shell/app_shell/`)
  - `Explorer` (`src/modules/explorer/`)
  - `ribbon.rs`, `command_palette.rs`, or `settings_modal.rs`
- Always declare capabilities through the standard `Module` API:
  - Metadata, aliases, ribbon button, and vault file handlers: `Module::manifest()` (`ModuleManifest`, `RibbonButton`, `ModuleIcon`, `FileHandler`)
  - Command Palette actions & keyboard bindings: `commands()`, `shortcuts()` (`ModuleShortcut` with `ShortcutScope::Global` or `WhenActive`), `execute_command()`
  - Lifecycle: `on_enable()`, `on_disable()` (flush dirty buffers / persist config here)
  - Runtime loops & input: `on_event()`, `on_poll(t, is_active, ctx)`, `on_key(ev, is_active, ctx)`, `dismiss_overlay()` (Escape dismissal)
  - Vault & Explorer integration: `open_file()`, `create_file_in_folder()`, `active_file()`, `reserved_folders()`, `hides_note_from_explorer()`
  - UI surfaces: `view_main()`, `view_side_panel()`, `view_right_panel()`, `view_overlays()`, `view_settings()`
  - Per-module persistent config: `ModuleContext::config::<T>(id)` / `ModuleContext::set_config::<T>(id, &value)` (backed by `AppSettings::plugin_configs`)
- Use `crate::modules::sdk` helpers in Rune UI callbacks:
  - `El::on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.field))`
  - `sdk::on_module::<Self>(|m| ...)`
  - `sdk::on_module_ctx::<Self>(|m, ctx| ...)`
  - (Use `*_by_id` variants when registering multiple instances of the same module type.)
- Never hold a mutable borrow of `self.modules` while constructing `ModuleContext`; borrow `vault`, `index`, `settings`, `theme_kind`, `event_bus`, and `active_note` disjointly (or use `AppShell::with_module_ctx` / `with_module_mut`).

## 3. Adding Custom Modules
- Drop custom modules into `crates/mybrain-app/src/modules/custom/<module_name>/` and register them with **one line** in `crates/mybrain-app/src/modules/custom/mod.rs` (`register_custom_modules`).
- External crates/binaries can depend on `mybrain_app`, import `mybrain_app::module_sdk::*`, and call `mybrain_app::run_app_with_modules(...)`.
- Reference template: `crates/mybrain-app/src/modules/custom/template.rs`. Guide: `docs/CUSTOM_MODULES.md`.

## 4. Multi-File Architecture & File Size Discipline
- Keep modules, shell, and theme split into cohesive, single-responsibility files (~100–450 lines each). Do not let a single file grow back into a monolith (1,000+ lines).
- Standard module layout:
  - `mod.rs`: `pub const ID`, public re-exports, `impl Module`, and unit tests.
  - Dedicated submodules for state/domain logic, views, modals, and helpers (e.g. `state.rs`, `view.rs`, `modals.rs`, `physics.rs`, `syntax.rs`).
- Keep `crates/mybrain-app/src/theme/` split (`colors.rs`, `tokens.rs`, `icons.rs`, `widgets.rs`) and `crates/mybrain-app/src/shell/app_shell/` split (`mod.rs`, `events.rs`, `input.rs`, `view.rs`, `tests.rs`).

## 5. Library vs Binary `TypeId` Rule
- `crates/mybrain-app` exposes `[lib]` (`src/lib.rs`) alongside `[[bin]]` (`src/main.rs`).
- **Never** declare `mod modules;`, `mod shell;`, or `mod theme;` inside `src/main.rs`! Always call into `mybrain_app::*` so every module type has exactly one `TypeId` across the binary and library.

## 6. Backward Compatibility
- Preserve `AppSettings` JSON field names (`enabled_plugins`, `plugin_configs`, `daily_folder`, `events_folder`, etc.).
- Preserve all canonical built-in module IDs (`core.explorer`, `core.markdown`, `core.quick_note`, `core.daily`, `core.canvas`, `core.drawing`, `core.graph`, `core.events`, `core.html_reader`, `core.backlinks`, `core.emoji`) and legacy aliases (`core.noteful` -> `core.drawing`).
- Preserve existing Rune element keys (`shell-*`, `ribbon-core.*`, `daily-scroll`, `graph-canvas`, `drawing-stage`, `quick-scroll`, `events-scroll`, etc.) used by headless UI tests.
