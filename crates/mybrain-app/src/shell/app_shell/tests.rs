//! Unit and headless Rune integration tests for `AppShell` and custom modules.

use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use mybrain_core::settings::AppSettings;
use rune::{Env, Runtime};

use crate::modules::custom::template::{self, ScratchpadConfig, ScratchpadModule};
use crate::shell::app_shell::AppShell;
use crate::theme;

fn temp_app_shell() -> (tempfile::TempDir, AppShell) {
    let tmp = tempfile::tempdir().unwrap();
    let shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
    (tmp, shell)
}

#[test]
fn test_is_reserved_special_folder() {
    let (_tmp, shell) = temp_app_shell();
    assert!(shell.is_reserved_special_folder("Daily"));
    assert!(shell.is_reserved_special_folder("Daily/2026"));
    assert!(shell.is_reserved_special_folder("Quick Notes"));
    assert!(shell.is_reserved_special_folder("Events"));
    assert!(!shell.is_reserved_special_folder("Projects"));
}

#[test]
fn test_is_daily_and_event_isolation() {
    let (_tmp, mut shell) = temp_app_shell();
    let daily_id = NoteId::new("Daily/2026-10-25").unwrap();
    let event_id = NoteId::new("Events/Standup").unwrap();
    let normal_id = NoteId::new("Notes/Hello").unwrap();
    shell.vault.create(daily_id.clone(), "# Daily").unwrap();
    shell
        .vault
        .create(event_id.clone(), "---\ntype: event\ndate: 2026-10-25\n---\n")
        .unwrap();
    shell.vault.create(normal_id.clone(), "# Hello").unwrap();

    assert!(shell.is_daily_note(&daily_id));
    assert!(!shell.is_daily_note(&normal_id));
    assert!(shell.is_event_note(&event_id));
    assert!(!shell.is_event_note(&normal_id));
    assert!(shell.is_daily_or_event_folder("Daily"));
    assert!(shell.is_daily_or_event_folder("Events"));
    assert!(!shell.is_daily_or_event_folder("Notes"));
}

#[test]
fn test_folder_emoji() {
    let (_tmp, mut shell) = temp_app_shell();
    assert_eq!(shell.get_folder_emoji("Projects"), None);
    shell.set_folder_emoji("Projects", Some("🚀"));
    assert_eq!(shell.get_folder_emoji("Projects").as_deref(), Some("🚀"));
    shell.set_folder_emoji("Projects", None);
    assert_eq!(shell.get_folder_emoji("Projects"), None);
}

#[test]
fn test_folder_color() {
    let (_tmp, mut shell) = temp_app_shell();
    assert_eq!(shell.get_folder_color("Projects"), None);
    shell.set_folder_color("Projects", Some("#eb5757"));
    assert_eq!(
        shell.get_folder_color("Projects"),
        Some(theme::rgb(235, 87, 87))
    );
    shell.set_folder_color("Projects", None);
    assert_eq!(shell.get_folder_color("Projects"), None);
}

#[test]
fn test_note_custom_color_and_emoji() {
    let (_tmp, mut shell) = temp_app_shell();
    let note_id = NoteId::new("Projects/Idea").unwrap();
    shell.vault.create(note_id.clone(), "# Idea\n").unwrap();
    shell.set_note_color(&note_id, Some("#2d9cdb"));
    shell.set_note_emoji(&note_id, Some("💡"));
    assert_eq!(
        shell.get_note_color(&note_id),
        Some(theme::rgb(45, 156, 219))
    );
    assert_eq!(shell.get_note_emoji(&note_id).as_deref(), Some("💡"));
}

#[test]
fn test_module_dynamic_enable_disable_and_fallback() {
    let (_tmp, mut shell) = temp_app_shell();
    assert!(shell.modules.is_enabled("core.quick_note"));
    let before = shell.modules.enabled_ribbon_buttons().len();
    shell.toggle_module_enabled("core.quick_note", false);
    assert!(!shell.modules.is_enabled("core.quick_note"));
    assert_eq!(shell.modules.enabled_ribbon_buttons().len(), before - 1);
    shell.toggle_module_enabled("core.quick_note", true);
    assert!(shell.modules.is_enabled("core.quick_note"));
}

#[test]
fn test_right_panel_toggle_and_connection() {
    let (_tmp, mut shell) = temp_app_shell();
    assert!(shell.active_right_plugin.is_none());
    shell
        .event_bus
        .emit(AppEvent::ToggleRightPanel("core.backlinks".into()));
    shell.process_events();
    assert_eq!(shell.active_right_plugin.as_deref(), Some("core.backlinks"));
    shell
        .event_bus
        .emit(AppEvent::ToggleRightPanel("core.backlinks".into()));
    shell.process_events();
    assert!(shell.active_right_plugin.is_none());
}

#[test]
fn test_session_restore_and_vault_reload() {
    let tmp = tempfile::tempdir().unwrap();
    let note_a = NoteId::new("Notes/Alpha").unwrap();
    {
        let mut shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
        shell
            .vault
            .create(note_a.clone(), "# Alpha\nInitial")
            .unwrap();
        shell
            .event_bus
            .emit(AppEvent::RequestOpenNote(note_a.clone()));
        shell.process_events();
        shell.flush_all_saves();
    }
    let disk_path = tmp.path().join("Notes").join("Alpha.md");
    std::fs::write(&disk_path, "# Alpha\nExternal update").unwrap();

    let mut shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
    assert_eq!(shell.active_note.as_ref(), Some(&note_a));
    shell.reload_vault_from_disk();
    assert!(
        shell
            .vault
            .get(&note_a)
            .unwrap()
            .content
            .contains("External update")
    );
}

#[test]
fn test_flush_all_saves_persists_settings() {
    let (_tmp, mut shell) = temp_app_shell();
    shell.settings.toggle_pin_note("Projects/Important");
    shell.flush_all_saves();
    let loaded = AppSettings::load_from_file(&shell.settings_path);
    assert!(loaded.is_note_pinned("Projects/Important"));
}

#[test]
fn test_rune_headless_layout_and_shortcuts() {
    let (_tmp, shell) = temp_app_shell();
    let env = Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut rt = Runtime::new(shell, AppShell::view, (1280.0, 820.0), env);
    rt.frame(0.0);

    for key in [
        "shell-top-bar",
        "shell-ribbon",
        "shell-side-panel",
        "shell-main-workspace",
        "shell-status-bar",
    ] {
        let _rect = rt
            .presented(key)
            .unwrap_or_else(|| panic!("missing element {key}"));
    }

    let (sx, sy) = rt.find("top-bar-search-trigger").expect("search trigger");
    rt.pointer_down(sx, sy);
    rt.pointer_up(sx, sy);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.command_palette_state.is_open);
    assert!(rt.presented("command-palette-card").is_some());

    let mut rt2 = Runtime::new(
        AppShell::new(_tmp.path().to_path_buf()).unwrap(),
        AppShell::view,
        (1280.0, 820.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt2.frame(0.0);
    let (bx, by) = rt2
        .find("top-bar-backlinks-toggle")
        .expect("backlinks toggle");
    rt2.pointer_down(bx, by);
    rt2.pointer_up(bx, by);
    rt2.frame(1.0 / 60.0);
    assert!(rt2.presented("shell-right-panel").is_some());

    for (btn_key, expected_el) in [
        ("ribbon-core.daily", "daily-scroll"),
        ("ribbon-core.graph", "graph-canvas"),
        ("ribbon-core.drawing", "drawing-stage"),
        ("ribbon-core.quick_note", "quick-scroll"),
        ("ribbon-core.events", "events-scroll"),
    ] {
        let (rx, ry) = rt2
            .find(btn_key)
            .unwrap_or_else(|| panic!("missing {btn_key}"));
        rt2.pointer_down(rx, ry);
        rt2.pointer_up(rx, ry);
        rt2.frame(1.0 / 60.0);
        assert!(
            rt2.presented(expected_el).is_some(),
            "expected {expected_el} after clicking {btn_key}"
        );
    }
}

#[test]
fn test_custom_module_full_sdk_lifecycle() {
    let tmp = tempfile::tempdir().unwrap();
    let scratch_path = tmp.path().join("demo.scratch");
    std::fs::write(&scratch_path, "Initial scratch").unwrap();

    let shell = AppShell::new_with_modules(tmp.path().to_path_buf(), |reg, settings| {
        reg.register(ScratchpadModule::new(), settings);
    })
    .unwrap();

    let mut rt = Runtime::new(
        shell,
        AppShell::view,
        (1280.0, 820.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);

    // 1. Custom module ribbon button appears and Explorer discovers `.scratch` files.
    let (rx, ry) = rt
        .find("ribbon-custom.scratchpad")
        .expect("custom ribbon button");
    assert!(rt.presented("file-demo.scratch").is_some());

    // 2. Clicking the custom ribbon button opens the custom workspace view.
    rt.pointer_down(rx, ry);
    rt.pointer_up(rx, ry);
    rt.frame(1.0 / 60.0);
    assert!(rt.presented("scratchpad-root").is_some());
    assert!(rt.presented("scratchpad-input").is_some());

    // 3. `on_poll` fires while active.
    let before_ticks = rt.state.module::<ScratchpadModule>().unwrap().poll_ticks;
    rt.state.poll(0.1);
    let after_ticks = rt.state.module::<ScratchpadModule>().unwrap().poll_ticks;
    assert_eq!(after_ticks, before_ticks + 1);

    // 4. `AppEvent::RequestOpenFile` routes `.scratch` directly to the custom module.
    rt.state
        .event_bus
        .emit(AppEvent::RequestOpenFile("demo.scratch".into()));
    rt.state.process_events();
    assert_eq!(
        rt.state
            .module::<ScratchpadModule>()
            .unwrap()
            .buffer
            .text,
        "Initial scratch"
    );

    // 5. Clicking Help invokes `sdk::on_module`, shows overlay, and `dismiss_overlay()` closes it.
    let (hx, hy) = rt.find("scratchpad-help-btn").expect("help button");
    rt.pointer_down(hx, hy);
    rt.pointer_up(hx, hy);
    rt.frame(2.0 / 60.0);
    assert!(
        rt.state
            .module::<ScratchpadModule>()
            .unwrap()
            .show_help_modal
    );
    assert!(rt.presented("scratchpad-help-modal").is_some());
    assert!(rt.state.modules.dismiss_any_overlay());
    assert!(
        !rt.state
            .module::<ScratchpadModule>()
            .unwrap()
            .show_help_modal
    );

    // 6. Typed config persists via `ModuleContext::set_config` on disable and reloads on enable.
    rt.state
        .module_mut::<ScratchpadModule>()
        .unwrap()
        .config
        .default_header = "My Notes".into();
    rt.state.toggle_module_enabled(template::ID, false);
    assert!(!rt.state.modules.is_enabled(template::ID));
    let persisted: ScratchpadConfig = serde_json::from_value(
        rt.state
            .settings
            .plugin_configs
            .get(template::ID)
            .cloned()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(persisted.default_header, "My Notes");

    rt.state.toggle_module_enabled(template::ID, true);
    assert!(rt.state.modules.is_enabled(template::ID));
    assert_eq!(
        rt.state
            .module::<ScratchpadModule>()
            .unwrap()
            .config
            .default_header,
        "My Notes"
    );
}

#[test]
fn test_uniform_new_file_menu_lists_all_available_file_types() {
    let tmp = tempfile::tempdir().unwrap();
    let shell = AppShell::new_with_modules(tmp.path().to_path_buf(), |reg, settings| {
        reg.register(ScratchpadModule::new(), settings);
    })
    .unwrap();

    let mut rt = Runtime::new(
        shell,
        AppShell::view,
        (1280.0, 820.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);

    let (ex, ey) = rt.find("explorer-new-btn").expect("explorer + button");
    rt.pointer_down(ex, ey);
    rt.pointer_up(ex, ey);
    rt.frame(2.0 / 60.0);

    for key in [
        "new-file-menu",
        "new-file-note",
        "new-file-core.canvas",
        "new-file-core.drawing",
        "new-file-custom.scratchpad",
        "new-file-folder",
    ] {
        assert!(
            rt.presented(key).is_some(),
            "expected {key} in uniform new file menu"
        );
    }

    let (cx, cy) = rt
        .find("new-file-core.canvas")
        .expect("new canvas menu item");
    rt.pointer_down(cx, cy);
    rt.pointer_up(cx, cy);
    rt.frame(2.0 / 60.0);
    assert!(rt.state.dialogs_state.new_file_menu.is_none());
    assert!(tmp.path().join("Untitled.canvas").is_file());
    assert_eq!(
        rt.state.active_main_plugin.as_deref(),
        Some("core.canvas")
    );

    // Open via explorer + and dismiss by clicking the backdrop.
    let (ex_b, ey_b) = rt.find("explorer-new-btn").expect("explorer + button");
    rt.pointer_down(ex_b, ey_b);
    rt.pointer_up(ex_b, ey_b);
    rt.frame(2.0 / 60.0);
    assert!(rt.presented("new-file-menu").is_some());
    rt.pointer_down(700.0, 500.0);
    rt.pointer_up(700.0, 500.0);
    rt.frame(2.0 / 60.0);
    assert!(rt.state.dialogs_state.new_file_menu.is_none());
    assert!(rt.find("new-file-menu").is_none());

    let (tx, ty) = rt.find("top-bar-new-btn").expect("top bar + New button");
    rt.pointer_down(tx, ty);
    rt.pointer_up(tx, ty);
    rt.frame(2.0 / 60.0);
    assert!(rt.presented("new-file-menu").is_some());

    let (dx, dy) = rt
        .find("new-file-core.drawing")
        .expect("new drawing menu item");
    rt.pointer_down(dx, dy);
    rt.pointer_up(dx, dy);
    rt.frame(2.0 / 60.0);
    assert!(rt.state.dialogs_state.new_file_menu.is_none());
    assert!(rt.presented("drawing-new-modal").is_some());
    assert_eq!(
        rt.state.active_main_plugin.as_deref(),
        Some("core.drawing")
    );

    // Escape dismisses the open drawing modal in state.
    let esc = rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    };
    let mut dummy_tx = rune::Tx::default();
    assert!(rt.state.on_key_capture(&esc, &mut dummy_tx));
    assert!(!rt.state.modules.dismiss_any_overlay());

    // Escape also dismisses an open new_file_menu in state.
    crate::shell::new_file_menu::open_or_toggle(
        &mut rt.state,
        crate::shell::new_file_menu::NewFileMenuAnchor::ExplorerHeader,
        None,
    );
    assert!(rt.state.dialogs_state.new_file_menu.is_some());
    assert!(rt.state.on_key_capture(&esc, &mut dummy_tx));
    assert!(rt.state.dialogs_state.new_file_menu.is_none());
}

#[test]
fn test_mobile_compact_layout_safe_area_drawers_and_back_navigation() {
    let tmp = tempfile::tempdir().unwrap();
    let mut shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
    let note_id = NoteId::new("Mobile Note").unwrap();
    shell.vault.create(note_id.clone(), "# Mobile\nHello Android").unwrap();
    shell.active_side_plugin = None;

    let mut rt = Runtime::new(
        shell,
        AppShell::view,
        (390.0, 844.0),
        Env {
            system_dark: true,
            scale: 3.0,
        },
    );
    rt.set_safe_area([44.0, 0.0, 28.0, 0.0]);
    rt.frame(0.0);

    assert!(rt.state.is_compact_layout());
    assert!(rt.presented("shell-top-bar").is_some());
    assert!(rt.presented("shell-main-workspace").is_some());
    assert!(rt.presented("shell-ribbon").is_some());
    assert!(rt.presented("shell-side-panel").is_none());

    // Open Explorer slide-over drawer from compact top bar toggle.
    let (ex, ey) = rt
        .find("top-bar-explorer-toggle")
        .expect("compact explorer toggle");
    rt.pointer_down(ex, ey);
    rt.pointer_up(ex, ey);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.active_side_plugin.as_deref(), Some("core.explorer"));
    assert!(rt.presented("shell-side-panel").is_some());

    // Android Back (Key::Escape) closes the open slide-over drawer.
    let esc = rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    };
    let mut dummy_tx = rune::Tx::default();
    assert!(rt.state.on_key_capture(&esc, &mut dummy_tx));
    assert!(rt.state.active_side_plugin.is_none());

    // Re-open side drawer, then emit RequestOpenNote: compact layout auto-closes drawer.
    rt.state.active_side_plugin = Some("core.explorer".into());
    rt.state.event_bus.emit(AppEvent::RequestOpenNote(note_id.clone()));
    rt.state.process_events();
    assert!(rt.state.active_side_plugin.is_none());
    assert_eq!(rt.state.active_note.as_ref(), Some(&note_id));

    // When soft keyboard appears, bottom ribbon yields vertical space to the workspace.
    let ([_, _, _, ws_h_before], _) = rt
        .presented("shell-main-workspace")
        .expect("main workspace before keyboard");
    rt.set_keyboard_inset(280.0);
    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("shell-ribbon").is_none());
    let ([_, _, _, ws_h_with_kb], _) = rt
        .presented("shell-main-workspace")
        .expect("main workspace with keyboard");
    assert!(
        (ws_h_with_kb - 468.0).abs() < 2.0 && ws_h_with_kb < ws_h_before - 150.0,
        "expected workspace height to settle at ~468 above 280dp soft keyboard ({ws_h_before} -> {ws_h_with_kb})"
    );

    // Dismissing keyboard restores compact bottom ribbon and workspace switching works.
    rt.set_keyboard_inset(0.0);
    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.find("shell-ribbon").is_some());

    let (dx, dy) = rt.find("ribbon-core.daily").expect("compact daily button");
    rt.pointer_down(dx, dy);
    rt.pointer_up(dx, dy);
    rt.frame(4.0 / 60.0);
    assert_eq!(rt.state.active_main_plugin.as_deref(), Some("core.daily"));
    assert!(rt.presented("daily-scroll").is_some());
}

#[test]
fn test_extreme_ui_scale_remains_usable_and_modal_cards_do_not_overlap() {
    let tmp = tempfile::tempdir().unwrap();
    let mut shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
    // Simulate a previously saved extreme scale from the old slider range (1.80).
    shell.settings.ui_scale = 1.80;
    shell.show_settings_dialog = true;

    let mut rt = Runtime::new(
        shell,
        AppShell::view,
        (390.0, 844.0),
        Env {
            system_dark: true,
            scale: 3.0,
        },
    );
    rt.set_safe_area([44.0, 0.0, 28.0, 0.0]);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }

    let zoom = rt.zoom();
    assert!(
        zoom <= (390.0 / 280.0) + 0.02,
        "expected safe zoom cap on 390pt screen, got {zoom}"
    );
    let logical_w = 390.0 / zoom;
    let logical_h = 844.0 / zoom;
    let sa_top = 44.0 / zoom;
    let sa_bottom = 28.0 / zoom;

    let ([mx, my, mw, mh], _) = rt.presented("settings-modal").expect("settings modal");
    assert!(mx >= -0.5 && mx + mw <= logical_w + 0.5, "modal X out of bounds: {mx}..{} vs {logical_w}", mx + mw);
    assert!(
        my >= sa_top - 1.0 && my + mh <= logical_h - sa_bottom + 1.0,
        "modal Y escaped safe area: {my}..{} vs {sa_top}..{}",
        my + mh,
        logical_h - sa_bottom
    );

    let ([_, _, _, scroll_h], _) = rt.presented("settings-scroll").expect("settings scroll");
    assert!(scroll_h >= 120.0, "settings scroll viewport collapsed: h={scroll_h}");

    let (cx, cy) = rt.find("settings-close-btn").expect("close button reachable");
    assert!(cx >= 0.0 && cx <= logical_w && cy >= sa_top - 1.0 && cy <= logical_h - sa_bottom + 1.0);

    // Every section card in General tab must be stacked cleanly with zero vertical overlap.
    let card_keys = [
        "settings-card-appearance",
        "settings-card-typography",
        "settings-card-saving",
        "settings-card-palette",
        "settings-card-folders",
    ];
    let mut prev_bottom = f32::NEG_INFINITY;
    for k in card_keys {
        let ([_, y, _, h], _) = rt.presented(k).unwrap_or_else(|| panic!("missing {k}"));
        assert!(
            y >= prev_bottom - 0.5,
            "card {k} overlaps previous card: y={y} < prev_bottom={prev_bottom}"
        );
        prev_bottom = y + h;
    }

    // Reset button recovers UI scale back to 1.0 immediately.
    let (rx, ry) = rt.find("ui-scale-reset").expect("reset button");
    rt.pointer_down(rx, ry);
    rt.pointer_up(rx, ry);
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
    assert!((rt.state.settings.ui_scale - 1.0).abs() < 1e-4);
    assert!((rt.zoom() - 1.0).abs() < 1e-4);
}
