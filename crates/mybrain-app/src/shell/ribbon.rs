//! Permanent vertical left icon ribbon bar (Rune declarative view).

use rune::{Color, Cursor, El, Icon, col, el, icon, row};

use crate::modules::{ModuleViewType, RibbonSlot};
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

/// Render the permanent, non-collapsible 44pt vertical ribbon on the left edge of the window.
pub fn view_ribbon(shell: &AppShell, t: &Tokens) -> El {
    let buttons = shell.modules.enabled_ribbon_buttons();
    let top_buttons: Vec<_> = buttons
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

        bar = bar.child(
            ribbon_icon_button(&key, ic, btn.tooltip, is_active, t).on_press(
                move |s: &mut AppShell| match view_type {
                    ModuleViewType::SidePanel => {
                        if s.active_side_plugin.as_deref() == Some(module_id) {
                            s.active_side_plugin = None;
                        } else {
                            s.active_side_plugin = Some(module_id.to_string());
                        }
                    }
                    ModuleViewType::RightPanel => {
                        if s.active_right_plugin.as_deref() == Some(module_id) {
                            s.active_right_plugin = None;
                        } else {
                            s.active_right_plugin = Some(module_id.to_string());
                        }
                    }
                    ModuleViewType::MainWorkspace => {
                        s.active_main_plugin = Some(module_id.to_string());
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
            ),
        );
    }

    bar = bar
        .child(el().grow(1.0))
        .child(el().w(24.0).h(1.0).fill(t.separator))
        .child(
            ribbon_icon_button(
                "ribbon-command-palette",
                &theme::ICON_SEARCH,
                "Command Palette (Ctrl+P)",
                shell.command_palette_state.is_open,
                t,
            )
            .on_press(|s: &mut AppShell| {
                s.command_palette_state.is_open = !s.command_palette_state.is_open;
                if s.command_palette_state.is_open {
                    s.command_palette_state.query.focused = true;
                }
            }),
        )
        .child(
            ribbon_icon_button(
                "ribbon-vault-switcher",
                &theme::ICON_VAULT,
                "Switch Vault (Ctrl+O)",
                shell.vault_switcher_state.is_open,
                t,
            )
            .on_press(|s: &mut AppShell| {
                s.vault_switcher_state.is_open = true;
                s.vault_switcher_state.input_path.focused = true;
            }),
        )
        .child(
            ribbon_icon_button(
                "ribbon-settings",
                &theme::ICON_GEAR,
                "Settings & Plugins (Ctrl+,)",
                shell.show_settings_dialog,
                t,
            )
            .on_press(|s: &mut AppShell| {
                s.show_settings_dialog = true;
            }),
        );

    bar
}

fn ribbon_icon_button(
    key: &str,
    ic: &'static Icon,
    tooltip: &'static str,
    is_active: bool,
    t: &Tokens,
) -> El {
    let fg = if is_active {
        t.accent_text
    } else {
        t.text_dim
    };
    let mut btn = row()
        .key(key.to_string())
        .size(34.0, 34.0)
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
        .child(icon(ic, 17.0).color(fg));

    if is_active {
        btn = btn.child(
            el().absolute(-5.0, 6.0)
                .size(3.0, 22.0)
                .radius(1.5)
                .fill(t.accent),
        );
    }

    btn
}
