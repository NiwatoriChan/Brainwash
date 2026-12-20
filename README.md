# Brainwash

**Brainwash** (`mybrain`) v0.2.0 is a fast, local-first personal knowledge base, vector drawing & PDF annotation notebook, and interactive knowledge graph built in **100% safe Rust** (`unsafe_code = "forbid"`) with [Rune](https://github.com/anomalyco/rune) (`rune` + `rune-kit`).

## Highlights

- **Native GPU-Accelerated UI**: Powered by Rune with no Electron or web-engine overhead.
- **Standard Zero-`unsafe` Module Architecture**: Every feature implements the `Module` trait and registers dynamically in `ModuleRegistry` — toggle modules on or off at runtime without restarting.
- **Local-First, Obsidian-Compatible Vaults**: Plain `.md`, `.canvas`, and `.drawing`/`.noteful` files you can sync, back up, or version-control with Git or open directly in Obsidian.
- **Three-Pane Shell & 5 Themes**: Always-visible left ribbon, collapsible explorer and connections panels, Command Palette, Vault Switcher, and curated themes.

---

## Built-in Modules

| Module | ID | Surface | Description |
|---|---|---|---|
| **File Explorer** | `core.explorer` | Left Side Panel | Hierarchical folder/note/file tree, real-time search, pinned notes, custom folder/note emojis & colors, context menus, and dynamic discovery of module-registered file types. |
| **Markdown Notes** | `core.markdown` | Main Workspace | Multi-tab editor with Edit / Split / Preview modes (`Ctrl+E`), syntax highlighting, interactive preview checkboxes, `[[wiki link]]` autocomplete, vault-wide link rewriting on rename, formatting/table/image toolbar, embedded images, and navigation history (`Alt+←` / `Alt+→`). |
| **Drawing Documents** | `core.drawing` *(alias: `core.noteful`)* | Main Workspace | Multi-layer vector inking (pen, highlighter, shapes, eraser, pressure sensitivity & Wacom stylus barrel-button support), configurable paper templates, night mode, PDF import & page background annotation (uses `poppler-utils` when available), and active-recall Study Tapes (cover/reveal). |
| **Visual Canvas** | `core.canvas` | Main Workspace | Infinite 2D whiteboard compatible with Obsidian JSON Canvas (`.canvas`) featuring cards, colors, and directional edges. |
| **Knowledge Graph** | `core.graph` | Main Workspace | 2D force-directed physics graph with Barnes-Hut quadtree optimization, cursor-centered zoom/pan, node color-coding, hover tooltips, and click-to-open. |
| **Daily Notes** | `core.daily` | Main Workspace | Calendar and day-by-day journal (`Daily/YYYY-MM-DD.md`) with template expansion (`{{date}}`, `{{date:FORMAT}}`, `{{title}}`) and day navigation. |
| **Quick Note Capture** | `core.quick_note` | Main Workspace & Modal | Masonry card grid and floating Quick Capture modal (`Ctrl+Q`) that saves to `Quick Notes/` and logs backlinks into today's Daily Note. |
| **Events Agenda** | `core.events` | Main Workspace | Calendar agenda powered by Markdown frontmatter (`type: event`, `date`, `start`, `end`, `location`) and embedded note event objects. |
| **HTML Reader** | `core.html_reader` *(aliases: `core.web`, `core.html`)* | Main Workspace | Open live websites (HTTP/HTTPS URLs) and local or vault `.html`/`.htm` files in Reader, Full, or Source mode with history, bookmarks, image loading, and one-click clipping to Markdown notes. |
| **Connections & Backlinks** | `core.backlinks` | Right Side Panel | Live incoming backlinks with context snippets, outgoing links, and unresolved links with one-click note creation (`Ctrl+Shift+B`). |
| **Emoji & Icon Picker** | `core.emoji` | Modal Overlay | Searchable, categorized emoji and color picker for notes and folders. |

---

## Shell & Themes

- **Permanent Left Ribbon**: Instant switching across top-level workspaces, plus quick access to Command Palette (`Ctrl+P`), Vault Switcher (`Ctrl+O`), and Settings / runtime Module Manager (`Ctrl+,`).
- **Collapsible Three-Pane Layout**: Resizable left explorer sidebar, central workspace, and right connections inspector.
- **Built-in Themes**: `Studio (Dark)` *(default)*, `Studio (Light)`, `Pro (Charcoal)`, `Solarized Dark`, and `Adwaita Dark`.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+P` | Command Palette |
| `Ctrl+O` | Switch / Open Vault |
| `Ctrl+N` | Create New Note |
| `Ctrl+,` | Preferences & Module Manager |
| `Ctrl+Shift+R` | Reload Vault from Disk |
| `Ctrl+B` or `Ctrl+\` | Toggle Left Sidebar (File Explorer) |
| `Ctrl+Shift+B` | Toggle Right Panel (Connections & Backlinks) |
| `Ctrl+1` | Markdown Notes workspace |
| `Ctrl+2` | Daily Notes workspace |
| `Ctrl+3` | Knowledge Graph workspace |
| `Ctrl+4` | Drawing Documents workspace |
| `Ctrl+5` | HTML Reader workspace |
| `Ctrl+Q` | Quick Capture modal |
| `Ctrl+E` | Toggle Markdown view mode (Edit / Split / Preview) |
| `Ctrl+S` | Save current note |
| `Ctrl+W` | Close active editor tab |
| `Ctrl+Tab` | Cycle editor tabs |
| `Alt+←` / `Alt+→` | Navigate note history backward / forward |
| `Escape` | Close active modal, palette, overlay, or dialog |

---

## Getting Started

### Prerequisites

- **Rust `1.88+`** (or **Nix / NixOS** using the provided `shell.nix`)
- Runtime graphics libraries (`libGL`, Vulkan, Wayland / X11, fontconfig)
- Optional: **`poppler-utils`** for PDF page inspection and rendering in Drawing Documents (included in `shell.nix`)

### Run with `run.sh`

`run.sh` automatically enters `nix-shell` when needed on NixOS / Linux:

```bash
./run.sh                         # Build release binary if missing, then launch
./run.sh --build                 # Rebuild release binary and launch
./run.sh --dev                   # Run debug build via cargo run
./run.sh /path/to/vault          # Open a specific vault (positional arg)
./run.sh --vault /path/to/vault  # Open a specific vault (--vault flag)
```

### Linux Desktop Integration

Install a release wrapper (`~/.local/bin/brainwash`) and desktop entry (`~/.local/share/applications/brainwash.desktop`):

```bash
./install-desktop.sh
```

### Development & Verification

On NixOS, run Cargo commands inside `nix-shell`:

```bash
nix-shell --run "cargo test --workspace"
nix-shell --run "cargo clippy --workspace --all-targets"
nix-shell --run "cargo build -p mybrain-app --bin brainwash"
```

The workspace ships **100 automated tests** (`54` in `mybrain-core` and `46` in `mybrain-app`).

---

## Architecture & Custom Modules

```text
mybrain/
├── Cargo.toml                  # Workspace config (unsafe_code = "forbid", clippy::all = "warn")
├── shell.nix                   # NixOS dev shell with Rust, graphics libs, and poppler-utils
├── run.sh                      # Fast launcher (--dev, --build, vault path args)
├── install-desktop.sh          # Linux launcher & .desktop installer
├── AGENTS.md                   # Canonical guidelines for coding agents
├── GEMINI.md / CLAUDE.md       # Pointers to AGENTS.md
├── docs/
│   └── CUSTOM_MODULES.md       # Guide for authoring custom modules
└── crates/
    ├── mybrain-core/           # Pure domain engine (notes, links, index, vault, drawing, events, settings)
    └── mybrain-app/            # Library (`mybrain_app`) + `brainwash` binary (Rune frontend)
        └── src/
            ├── lib.rs          # Library entry point & `run_app_with_modules` SDK hook
            ├── main.rs         # Thin binary calling `mybrain_app::run_app()`
            ├── theme/          # Design system (colors, tokens, icons, widgets)
            ├── shell/          # Decoupled UI shell (app_shell/, ribbon, command_palette, settings_modal, dialogs, vault_switcher)
            └── modules/        # Multi-file modules + standard API
                ├── api.rs      # `Module` trait, manifest, commands, shortcuts, context
                ├── registry.rs # Dynamic zero-`unsafe` `ModuleRegistry`
                ├── sdk.rs      # Rune callback helpers (`bind_text_edit`, `on_module`, `on_module_ctx`)
                ├── custom/     # Drop-in custom modules + `template.rs` reference
                └── {explorer,markdown,drawing,canvas,graph,daily,quick_note,events,html_reader,backlinks,emoji}/
```

### Extending Brainwash with Custom Modules

You can add new views, side panels, vault file types, commands, shortcuts, overlays, and settings without modifying `AppShell`, `ModuleRegistry`, or `Explorer`:

1. **Drop-in module inside this repo**: add your module under `crates/mybrain-app/src/modules/custom/<name>/` (see `template.rs`) and register it with one line in `register_custom_modules` (`crates/mybrain-app/src/modules/custom/mod.rs`).
2. **External crate / binary**: depend on `mybrain-app`, import `mybrain_app::module_sdk::*`, and call:

```rust
use mybrain_app::module_sdk::*;

fn main() {
    mybrain_app::run_app_with_modules(|registry, settings| {
        registry.register(MyModule::new(), settings);
    });
}
```

See [docs/CUSTOM_MODULES.md](docs/CUSTOM_MODULES.md) for the full API checklist and [AGENTS.md](AGENTS.md) for architecture rules.

---

## Vault Storage

- **Default vault location**: `~/BrainwashVault/` (last opened vault is persisted in `~/.config/brainwash/last_vault.txt`).
- **Per-vault settings**: `.mybrain/settings.json` (theme, enabled modules, module configs, pinned notes, folder icons/colors, open tabs).
- **File formats**: standard `.md`, `.canvas`, and `.drawing`/`.noteful` files — fully portable across Git, sync tools, and Obsidian.

---

## License

MIT
