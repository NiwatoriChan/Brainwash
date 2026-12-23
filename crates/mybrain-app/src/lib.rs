//! Brainwash desktop library & Module SDK (`mybrain_app`).
//!
//! External crates can build custom Brainwash binaries by implementing
//! [`module_sdk::Module`] and launching with [`run_app_with_modules`].

#![forbid(unsafe_code)]

pub mod modules;
pub mod platform;
pub mod shell;
pub mod theme;

pub use modules::sdk as module_sdk;

use std::path::PathBuf;
use std::sync::OnceLock;

use mybrain_core::canvas::CanvasFile;
use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
#[cfg(not(target_os = "android"))]
use rune::Titlebar;
use rune::{App, AppSpec, CloseResponse, QuitResponse};

use crate::modules::ModuleRegistry;
use crate::modules::canvas::CanvasModule;
use crate::modules::graph::GraphModule;
use crate::modules::markdown::{MarkdownModule, ViewMode};
use crate::shell::AppShell;

type ExtraModuleRegistrar = Box<dyn Fn(&mut ModuleRegistry, &AppSettings) + Send + Sync>;

static EXTRA_MODULES: OnceLock<ExtraModuleRegistrar> = OnceLock::new();

fn determine_vault_dir() -> PathBuf {
    let args = rune::extra_args();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--vault" {
            if let Some(p) = args.get(i + 1) {
                return PathBuf::from(p);
            }
            i += 2;
            continue;
        } else if !args[i].starts_with('-') {
            return PathBuf::from(&args[i]);
        }
        i += 1;
    }

    if let Some(cfg) = platform::last_vault_config_path() {
        if let Ok(content) = std::fs::read_to_string(cfg) {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if p.exists() && p.is_dir() {
                    return p;
                }
            }
        }
    }

    platform::default_vault_dir()
}

fn seed_demo_vault_if_empty(s: &mut AppShell) {
    if !s.vault.is_empty() {
        return;
    }
    let welcome = NoteId::new("Welcome to Brainwash").unwrap();
    let _ = s.vault.create(
        welcome.clone(),
        "---\ncolor: #8b7cf6\nicon: 🧠\ntags: [welcome, rust]\n---\n\n# Welcome to Brainwash\n\nA blazing-fast, local-first knowledge base powered by **Rune**.\n\n- [x] Port core shell & themes to Rune\n- [ ] Explore [[Knowledge Graph]] and [[Daily/2026-12-18]]\n- [ ] Try `Ctrl+P` for the Command Palette\n\n> [!TIP]\n> Press `Ctrl+E` to switch between Edit, Split, and Preview modes.\n\n```rust\nfn main() {\n    println!(\"Hello, Rune!\");\n}\n```\n",
    );
    let graph_note = NoteId::new("Knowledge Graph").unwrap();
    let _ = s.vault.create(
        graph_note.clone(),
        "# Knowledge Graph\n\nLinks connect [[Welcome to Brainwash]] with [[Projects/Rune Port]].\n",
    );
    let proj_note = NoteId::new("Projects/Rune Port").unwrap();
    let _ = s.vault.create(
        proj_note.clone(),
        "---\ncolor: #2d9cdb\nicon: 🚀\n---\n\n# Rune Port\n\nMigrating Brainwash from egui to `anomalyco/rune`.\n\nSee [[Welcome to Brainwash]] and [[Knowledge Graph]].\n",
    );
    let _ = s.vault.create(
        NoteId::new("Events/Release Review").unwrap(),
        "---\ntype: event\ndate: 2026-12-18\nstart: 14:00\nend: 15:00\nlocation: Studio\n---\n\n# Release Review\n\nFinal visual audit of Rune snapshots.\n",
    );
    let mut canvas = CanvasFile::new();
    canvas.add_text_node(
        "Core Ideas\n[[Welcome to Brainwash]]",
        -140.0,
        -40.0,
        220.0,
        110.0,
    );
    canvas.add_text_node(
        "Rune Renderer\nGPU-accelerated UI",
        140.0,
        40.0,
        220.0,
        110.0,
    );
    let _ = s.vault.save_canvas("Overview.canvas", &canvas);

    s.index = mybrain_core::index::LinkIndex::build(&s.vault);
    s.settings.toggle_pin_note("Welcome to Brainwash");
    s.event_bus.emit(AppEvent::RequestOpenNote(welcome));
    s.process_events();
}

fn init_shell() -> AppShell {
    let headless = rune::is_headless();
    let has_explicit_vault = !rune::extra_args().is_empty();
    let vault_dir = if headless && !has_explicit_vault {
        let dir = std::env::temp_dir().join(format!("brainwash-headless-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    } else {
        let dir = determine_vault_dir();
        if !headless {
            platform::save_last_vault(&dir);
        }
        dir
    };

    let mut shell = match AppShell::new_with_modules(vault_dir.clone(), |reg, settings| {
        if let Some(extra) = EXTRA_MODULES.get() {
            extra(reg, settings);
        }
    }) {
        Ok(s) => s,
        Err(e) => {
            log::error!("Failed to initialize vault at {}: {e}", vault_dir.display());
            eprintln!("Failed to initialize vault at {}: {e}", vault_dir.display());
            std::process::exit(1);
        }
    };

    if (headless && !has_explicit_vault) || (cfg!(target_os = "android") && shell.vault.is_empty()) {
        seed_demo_vault_if_empty(&mut shell);
    }
    shell
}

/// Launches Brainwash with all built-in modules plus any custom modules registered
/// in `src/modules/custom/mod.rs`.
pub fn run_app() {
    let _ = env_logger::try_init();

    let initial_size = if cfg!(target_os = "android") {
        (412.0, 915.0)
    } else {
        (1280.0, 820.0)
    };
    let min_size = if cfg!(target_os = "android") {
        None
    } else {
        Some((760.0, 480.0))
    };

    let spec = AppSpec::<AppShell> {
        min_size,
        poll: Some(|s: &mut AppShell, t: f64, _tx| s.poll(t as f32)),
        scenes: &[
            ("default", |_| {}),
            ("light", |s: &mut AppShell| {
                s.theme_kind = theme::ThemeKind::StudioLight;
            }),
            ("split", |s: &mut AppShell| {
                s.active_main_plugin = Some("core.markdown".into());
                if let Some(md) = s.module_mut::<MarkdownModule>() {
                    md.view_mode = ViewMode::Split;
                }
            }),
            ("daily", |s: &mut AppShell| {
                s.active_main_plugin = Some("core.daily".into());
            }),
            ("graph", |s: &mut AppShell| {
                s.active_main_plugin = Some("core.graph".into());
                s.with_module_mut::<GraphModule, _>(|g, ctx| {
                    g.ensure_initialized(ctx.vault, ctx.index);
                    let steps = if g.nodes.len() > 200 { 15 } else { 80 };
                    for _ in 0..steps {
                        g.tick_physics();
                    }
                });
            }),
            ("drawing", |s: &mut AppShell| {
                s.active_main_plugin = Some("core.drawing".into());
            }),
            ("canvas", |s: &mut AppShell| {
                s.active_main_plugin = Some("core.canvas".into());
                s.with_module_mut::<CanvasModule, _>(|c, ctx| {
                    c.open_canvas("Overview.canvas", ctx);
                });
            }),
            ("quick", |s: &mut AppShell| {
                s.active_main_plugin = Some("core.quick_note".into());
            }),
            ("events", |s: &mut AppShell| {
                s.active_main_plugin = Some("core.events".into());
            }),
            ("settings", |s: &mut AppShell| {
                s.settings_modal_state.sync_from_settings(&s.settings);
                s.show_settings_dialog = true;
            }),
            ("palette", |s: &mut AppShell| {
                s.command_palette_state.is_open = true;
            }),
        ],
        ..AppSpec::new("Brainwash", initial_size, init_shell, AppShell::view)
    };

    let app = App::new(spec);
    #[cfg(not(target_os = "android"))]
    let app = app.titlebar(Titlebar::new(44.0));

    app.on_key_capture(AppShell::on_key_capture)
        .on_visibility(|s: &mut AppShell, visible, _tx| {
            if !visible {
                s.flush_all_saves();
            }
        })
        .on_close_request(|s: &mut AppShell, _tx| {
            s.flush_all_saves();
            CloseResponse::Close
        })
        .on_quit_request(|s: &mut AppShell, _tx| {
            s.flush_all_saves();
            QuitResponse::Quit
        })
        .run();
}

/// Launches Brainwash with additional custom modules supplied by an external crate/binary.
pub fn run_app_with_modules(
    register_extra: impl Fn(&mut ModuleRegistry, &AppSettings) + Send + Sync + 'static,
) {
    let _ = EXTRA_MODULES.set(Box::new(register_extra));
    run_app();
}
