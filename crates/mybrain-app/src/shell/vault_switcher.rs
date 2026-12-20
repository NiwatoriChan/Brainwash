//! Vault switcher modal dialog (Rune declarative view).

use std::path::PathBuf;

use rune::{Cursor, El, TextEdit, col, el, icon, row, text, text_input};

use crate::shell::AppShell;
use crate::theme::{self, Tokens};

pub struct VaultSwitcherState {
    pub is_open: bool,
    pub input_path: TextEdit,
}

impl Default for VaultSwitcherState {
    fn default() -> Self {
        Self {
            is_open: false,
            input_path: TextEdit::new(""),
        }
    }
}

pub fn view_vault_switcher(shell: &AppShell, t: &Tokens) -> Option<El> {
    if !shell.vault_switcher_state.is_open {
        return None;
    }

    let current_path = shell.vault.root().display().to_string();

    let header = row()
        .w_full()
        .center_y()
        .child(
            text("Vault Switcher")
                .font(theme::ts_heading())
                .color(t.text)
                .grow(1.0),
        )
        .child(
            theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close")
                .on_press(|s: &mut AppShell| {
                    s.vault_switcher_state.is_open = false;
                    s.vault_switcher_state.input_path.text.clear();
                }),
        );

    let current_card = row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(icon(&theme::ICON_FOLDER, 14.0).color(t.accent_text))
        .child(
            text(current_path.clone())
                .font(theme::ts_mono(12.0))
                .color(t.text)
                .grow(1.0)
                .truncate(),
        );

    let open_row = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .h(32.0)
                .px(10.0)
                .center_y()
                .radius(t.radius_sm)
                .fill(t.field)
                .border(1.0, t.field_border)
                .child(
                    text_input(&shell.vault_switcher_state.input_path, theme::ts_mono(12.5))
                        .key("vault-path-input")
                        .single_line()
                        .w_full()
                        .color(t.text)
                        .placeholder("/path/to/notes/folder", t.text_faint)
                        .label("Vault path")
                        .on_edit(|s: &mut AppShell| &mut s.vault_switcher_state.input_path),
                ),
        )
        .child(
            theme::primary_button(t, "Open").on_press(|s: &mut AppShell| {
                let raw = s.vault_switcher_state.input_path.text.trim().to_string();
                if !raw.is_empty() {
                    let _ = s.switch_vault(PathBuf::from(raw));
                    s.vault_switcher_state.is_open = false;
                    s.vault_switcher_state.input_path.text.clear();
                }
            }),
        );

    let mut content = col()
        .w_full()
        .gap(12.0)
        .child(header)
        .child(theme::hairline_h(t))
        .child(col().w_full().gap(6.0).child(theme::section_label(t, "Current Vault")).child(current_card))
        .child(col().w_full().gap(6.0).child(theme::section_label(t, "Open Folder as Vault")).child(open_row));

    if !shell.settings.recent_vaults.is_empty() {
        let mut recent_list = col()
            .w_full()
            .padding(6.0)
            .gap(2.0)
            .radius(t.radius)
            .fill(t.dock)
            .border(1.0, t.card_border);

        for recent in &shell.settings.recent_vaults {
            let is_current = recent == &current_path;
            let folder_name = PathBuf::from(recent)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| recent.clone());
            let recent_owned = recent.clone();

            recent_list = recent_list.child(
                row()
                    .w_full()
                    .px(8.0)
                    .h(30.0)
                    .gap(8.0)
                    .center_y()
                    .radius(t.radius_sm)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .child(
                        icon(
                            if is_current {
                                &theme::ICON_CHECK
                            } else {
                                &theme::ICON_FOLDER
                            },
                            13.0,
                        )
                        .color(if is_current { t.success } else { t.text_dim }),
                    )
                    .child(
                        text(folder_name)
                            .font(theme::ts_body_bold())
                            .color(if is_current { t.accent_text } else { t.text }),
                    )
                    .child(
                        text(recent.clone())
                            .font(theme::ts_small())
                            .color(t.text_faint)
                            .grow(1.0)
                            .truncate(),
                    )
                    .on_press(move |s: &mut AppShell| {
                        if !is_current {
                            let _ = s.switch_vault(PathBuf::from(&recent_owned));
                        }
                        s.vault_switcher_state.is_open = false;
                        s.vault_switcher_state.input_path.text.clear();
                    }),
            );
        }

        content = content.child(
            col()
                .w_full()
                .gap(6.0)
                .child(theme::section_label(t, "Recent Vaults"))
                .child(recent_list),
        );
    }

    Some(theme::modal_overlay(
        "vault-switcher-modal",
        500.0,
        t,
        content,
        |s: &mut AppShell| {
            s.vault_switcher_state.is_open = false;
            s.vault_switcher_state.input_path.text.clear();
        },
    ))
}
