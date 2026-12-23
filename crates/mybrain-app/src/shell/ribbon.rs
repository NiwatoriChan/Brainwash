//! Permanent vertical left icon ribbon bar (desktop) and horizontal bottom bar (compact/mobile).

use rune::{Color, Cursor, El, Icon, col, el, icon, row};

use crate::modules::{ModuleViewType, RibbonSlot};
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

/// Render the permanent, non-collapsible 44pt vertical ribbon on the left edge of the window.
pub fn view_ribbon(shell: &AppShell, t: &Tokens) -> El {
    let top_buttons: Vec<_> = shell
        .modules
        .enabled_ribbon_buttons()
        .into_iter()
        .filter(|(_, b)| b.slot == RibbonSlot::Top)
        .collect();

    let mut bar = col()
        .key("shell-ribbon")
        .w(44.0)
        .h_full()
        .py(8.0)
        .gap(6.0)
        .items_center()
        .fill(t.dock)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.separator);

    for (id, btn) in top_buttons {
        bar = bar.child(build_module_button(shell, id, btn, false, t));
    }

    bar = bar
        .child(el().grow(1.0))
        .child(el().w(24.0).h(1.0).fill(t.separator))
        .child(command_palette_button(shell, false, t))
        .child(vault_switcher_button(shell, false, t))
        .child(settings_button(shell, false, t));

    bar
}

/// Render a touch-friendly horizontal bottom navigation ribbon for narrow / mobile viewports.
pub fn view_ribbon_compact(shell: &AppShell, t: &Tokens) -> El {
    let top_buttons: Vec<_> = shell
        .modules
        .enabled_ribbon_buttons()
        .into_iter()
        .filter(|(_, b)| b.slot == RibbonSlot::Top)
        .collect();

    let mut strip = row()
        .px(8.0)
        .h(56.0)
        .gap(4.0)
        .center_y();

    for (id, btn) in top_buttons {
        strip = strip.child(build_module_button(shell, id, btn, true, t));
    }

    strip = strip
        .child(el().w(1.0).h(24.0).mx(2.0).fill(t.separator))
        .child(command_palette_button(shell, true, t))
        .child(vault_switcher_button(shell, true, t))
        .child(settings_button(shell, true, t));

    row()
        .key("shell-ribbon")
        .w_full()
        .h(56.0)
        .scroll_x()
        .fill(t.dock)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
        .child(strip)
}

fn build_module_button(
    shell: &AppShell,
    id: &'static str,
    btn: crate::modules::RibbonButton,
    compact: bool,
    t: &Tokens,
) -> El {
    let is_active = match btn.view_type {
        ModuleViewType::MainWorkspace => shell.active_main_plugin.as_deref() == Some(id),
        ModuleViewType::SidePanel => shell.active_side_plugin.as_deref() == Some(id),
        ModuleViewType::RightPanel => shell.active_right_plugin.as_deref() == Some(id),
        _ => false,
    };
    let ic = btn.icon.resolve();
    let view_type = btn.view_type;
    let module_id = id;
    let key = format!("ribbon-{id}");

    ribbon_icon_button(&key, ic, btn.tooltip, is_active, compact, t).on_press(
        move |s: &mut AppShell| match view_type {
            ModuleViewType::SidePanel => {
                if s.active_side_plugin.as_deref() == Some(module_id) {
                    s.active_side_plugin = None;
                } else {
                    s.active_side_plugin = Some(module_id.to_string());
                    if s.is_compact_layout() {
                        s.active_right_plugin = None;
                    }
                }
            }
            ModuleViewType::RightPanel => {
                if s.active_right_plugin.as_deref() == Some(module_id) {
                    s.active_right_plugin = None;
                } else {
                    s.active_right_plugin = Some(module_id.to_string());
                    if s.is_compact_layout() {
                        s.active_side_plugin = None;
                    }
                }
            }
            ModuleViewType::MainWorkspace => {
                s.active_main_plugin = Some(module_id.to_string());
                if s.is_compact_layout() {
                    s.active_side_plugin = None;
                    s.active_right_plugin = None;
                }
            }
            ModuleViewType::ModalOverlay => {
                s.event_bus
                    .emit(mybrain_core::events_bus::AppEvent::OpenModal(
                        module_id.to_string(),
                    ));
                s.process_events();
            }
            ModuleViewType::Background => {}
        },
    )
}

fn command_palette_button(shell: &AppShell, compact: bool, t: &Tokens) -> El {
    ribbon_icon_button(
        "ribbon-command-palette",
        &theme::ICON_SEARCH,
        "Command Palette (Ctrl+P)",
        shell.command_palette_state.is_open,
        compact,
        t,
    )
    .on_press(|s: &mut AppShell| {
        s.command_palette_state.is_open = !s.command_palette_state.is_open;
        if s.command_palette_state.is_open {
            s.command_palette_state.query.focused = true;
        }
    })
}

fn vault_switcher_button(shell: &AppShell, compact: bool, t: &Tokens) -> El {
    ribbon_icon_button(
        "ribbon-vault-switcher",
        &theme::ICON_VAULT,
        "Switch Vault (Ctrl+O)",
        shell.vault_switcher_state.is_open,
        compact,
        t,
    )
    .on_press(|s: &mut AppShell| {
        s.vault_switcher_state.is_open = true;
        s.vault_switcher_state.input_path.focused = true;
    })
}

fn settings_button(shell: &AppShell, compact: bool, t: &Tokens) -> El {
    ribbon_icon_button(
        "ribbon-settings",
        &theme::ICON_GEAR,
        "Settings & Plugins (Ctrl+,)",
        shell.show_settings_dialog,
        compact,
        t,
    )
    .on_press(|s: &mut AppShell| {
        s.settings_modal_state.sync_from_settings(&s.settings);
        s.show_settings_dialog = true;
    })
}

fn ribbon_icon_button(
    key: &str,
    ic: &'static Icon,
    tooltip: &'static str,
    is_active: bool,
    compact: bool,
    t: &Tokens,
) -> El {
    let fg = if is_active {
        t.accent_text
    } else {
        t.text_dim
    };
    let (w, h, icon_sz) = if compact {
        (44.0, 44.0, 21.0)
    } else {
        (34.0, 34.0, 17.0)
    };
    let mut btn = row()
        .key(key.to_string())
        .size(w, h)
        .center()
        .radius(t.radius_sm)
        .fill(if is_active {
            t.accent.alpha(0.20)
        } else {
            Color::TRANSPARENT
        })
        .hover(if is_active {
            t.accent.alpha(0.28)
        } else {
            t.hover
        })
        .press(t.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .child(icon(ic, icon_sz).color(fg));

    if is_active {
        if compact {
            btn = btn.child(
                el().absolute(10.0, h - 3.0)
                    .size(24.0, 3.0)
                    .radius(1.5)
                    .fill(t.accent),
            );
        } else {
            btn = btn.child(
                el().absolute(-5.0, 6.0)
                    .size(3.0, 22.0)
                    .radius(1.5)
                    .fill(t.accent),
            );
        }
    }

    btn
}
