//! Unified dynamic "New File" menu shared by all `+` buttons in the shell and modules.
//!
//! Entries are discovered strictly from [`crate::modules::ModuleRegistry::enabled_file_handlers`]
//! so custom and built-in file types appear uniformly with zero hardcoding.

use rune::{Cursor, El, TextStyle, col, el, icon, row, text};

use crate::shell::AppShell;
use crate::theme::{self, Tokens};

/// Visual anchor indicating which `+` trigger opened the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewFileMenuAnchor {
    TopBar,
    ExplorerHeader,
    TabsBar,
}

/// Open state for the unified New File menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFileMenuState {
    pub anchor: NewFileMenuAnchor,
    pub folder: Option<String>,
}

/// Toggle the menu at `anchor` for `folder`, or move/open it if closed or anchored elsewhere.
pub fn open_or_toggle(shell: &mut AppShell, anchor: NewFileMenuAnchor, folder: Option<String>) {
    let same = shell
        .dialogs_state
        .new_file_menu
        .as_ref()
        .is_some_and(|st| st.anchor == anchor && st.folder == folder);
    shell.dialogs_state.new_file_menu = if same {
        None
    } else {
        Some(NewFileMenuState { anchor, folder })
    };
}

/// Render the New File menu overlay when open.
pub fn view_new_file_menu(shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
    let Some(state) = shell.dialogs_state.new_file_menu.as_ref() else {
        return;
    };
    let target_folder = state.folder.clone();

    let mut card = col()
        .key("new-file-menu")
        .min_w(215.0)
        .padding(4.0)
        .gap(2.0)
        .radius(t.radius)
        .fill(t.card)
        .border(1.0, t.card_border)
        .shadow(8.0, 24.0, t.shadow)
        .role("menu");

    card = if shell.is_compact_layout() {
        card.absolute(0.0, 56.0)
            .pin(None, Some(56.0), Some(12.0), None)
    } else {
        match state.anchor {
            NewFileMenuAnchor::TopBar => card
                .absolute(0.0, 48.0)
                .pin(None, Some(48.0), Some(84.0), None),
            NewFileMenuAnchor::ExplorerHeader => {
                card.absolute((44.0 + shell.side_panel_width - 210.0).max(52.0), 80.0)
            }
            NewFileMenuAnchor::TabsBar => {
                let x = if shell.active_side_plugin.is_some() {
                    44.0 + shell.side_panel_width + 16.0
                } else {
                    56.0
                };
                card.absolute(x, 80.0)
            }
        }
    };

    card = card.child(
        el().w_full()
            .px(8.0)
            .pt(4.0)
            .pb(2.0)
            .child(theme::section_label(t, "New file")),
    );

    let note_folder = target_folder.clone();
    card = card.child(
        menu_item(t, &theme::ICON_NOTE, "New note", ".md")
            .key("new-file-note")
            .on_press(move |s: &mut AppShell| {
                s.dialogs_state.new_file_menu = None;
                s.dialogs_state.new_note_folder = note_folder.clone();
                s.dialogs_state.show_new_note = true;
                s.dialogs_state.new_note_title.focused = true;
            }),
    );

    for (module_id, handler) in shell.modules.enabled_file_handlers() {
        let Some(label) = handler.create_label.or(handler.header_create_tooltip) else {
            continue;
        };
        let ext_hint = handler.extensions.first().copied().unwrap_or(handler.badge);
        let mod_id = module_id;
        let has_create_label = handler.create_label.is_some();
        let fallback_cmd = handler.header_create_command;
        let folder = target_folder.clone();

        card = card.child(
            menu_item(t, handler.icon.resolve(), label, ext_hint)
                .key(format!("new-file-{module_id}"))
                .on_press(move |s: &mut AppShell| {
                    s.dialogs_state.new_file_menu = None;
                    if has_create_label {
                        let f = folder.clone();
                        s.with_module_ctx(|reg, ctx| {
                            reg.create_file_in_folder(mod_id, f.as_deref(), ctx);
                        });
                    } else if let Some(cmd_id) = fallback_cmd {
                        s.execute_module_command(mod_id, cmd_id);
                    }
                }),
        );
    }

    let folder_parent = target_folder;
    card = card
        .child(el().w_full().py(3.0).child(theme::hairline_h(t)))
        .child(
            menu_item(t, &theme::ICON_FOLDER, "New folder", "")
                .key("new-file-folder")
                .on_press(move |s: &mut AppShell| {
                    s.dialogs_state.new_file_menu = None;
                    s.dialogs_state.new_folder_parent = folder_parent.clone();
                    s.dialogs_state.show_new_folder = true;
                    s.dialogs_state.new_folder_name.focused = true;
                }),
        );

    overlays.push(
        el().key("new-file-menu-backdrop")
            .role("none")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_press(|s: &mut AppShell| {
                s.dialogs_state.new_file_menu = None;
            })
            .on_secondary_press(|s: &mut AppShell, _, _| {
                s.dialogs_state.new_file_menu = None;
            }),
    );
    overlays.push(card);
}

fn menu_item(t: &Tokens, ic: &'static rune::Icon, label: &str, ext: &str) -> El {
    let mut r = row()
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(t.radius_sm)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("menuitem")
        .label(label.to_string())
        .child(icon(ic, 13.0).color(t.text_dim))
        .child(
            text(label)
                .font(TextStyle::new(12.5, 450.0))
                .color(t.text)
                .grow(1.0)
                .truncate(),
        );
    if !ext.is_empty() {
        r = r.child(text(ext).font(theme::ts_mono(10.5)).color(t.text_faint));
    }
    r
}
