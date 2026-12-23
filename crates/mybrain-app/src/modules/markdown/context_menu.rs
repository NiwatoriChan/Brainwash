//! Right-click copy/paste context menu for the Markdown editor.

use rune::{El, Tx, el};

use crate::modules::markdown::state::MarkdownModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl MarkdownModule {
    pub(super) fn render_context_menu(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        let pos = self.context_menu?;
        let (sel_start, sel_end) = self.editor.range();
        let has_selection = sel_start < sel_end;

        let mut cut_item = theme::context_menu_item(t, Some(&theme::ICON_CUT), "Cut", false)
            .key("md-ctx-cut");
        if has_selection {
            cut_item = cut_item.on_press(|s: &mut AppShell, tx: &mut Tx| {
                if let Some(md) = s.module_mut::<Self>() {
                    let (a, b) = md.editor.range();
                    if a < b {
                        let selected = md.editor.text[a..b].to_string();
                        tx.copy(selected);
                        md.editor.undo_group(|e| {
                            e.insert("");
                        });
                        md.mark_dirty();
                    }
                    md.editor.focused = true;
                    md.context_menu = None;
                }
            });
        } else {
            cut_item = cut_item.opacity(0.45);
        }

        let mut copy_item = theme::context_menu_item(t, Some(&theme::ICON_COPY), "Copy", false)
            .key("md-ctx-copy");
        if has_selection {
            copy_item = copy_item.on_press(|s: &mut AppShell, tx: &mut Tx| {
                if let Some(md) = s.module_mut::<Self>() {
                    let (a, b) = md.editor.range();
                    if a < b {
                        let selected = md.editor.text[a..b].to_string();
                        tx.copy(selected);
                    }
                    md.editor.focused = true;
                    md.context_menu = None;
                }
            });
        } else {
            copy_item = copy_item.opacity(0.45);
        }

        let paste_item = theme::context_menu_item(t, Some(&theme::ICON_PASTE), "Paste", false)
            .key("md-ctx-paste")
            .on_press(|s: &mut AppShell, tx: &mut Tx| {
                if let Some(md) = s.module_mut::<Self>() {
                    md.context_menu = None;
                }
                tx.read_clipboard::<AppShell>(|s, content, _| {
                    let pasted = content.text();
                    if !pasted.is_empty() {
                        if let Some(md) = s.module_mut::<Self>() {
                            md.editor.paste(pasted);
                            md.editor.focused = true;
                            md.mark_dirty();
                        }
                    }
                });
            });

        let select_all_item =
            theme::context_menu_item(t, Some(&theme::ICON_SELECT_ALL), "Select All", false)
                .key("md-ctx-select-all")
                .on_press(sdk::on_module::<Self>(|md| {
                    let len = md.editor.text.len();
                    md.editor.set_selection(0, len);
                    md.editor.focused = true;
                    md.context_menu = None;
                }));

        let items = vec![
            cut_item,
            copy_item,
            paste_item,
            el().w_full().py(2.0).px(4.0).child(theme::hairline_h(t)),
            select_all_item,
        ];

        Some(
            el().key("md-ctx-backdrop")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(sdk::on_module::<Self>(|md| md.context_menu = None))
                .child(theme::context_menu_shell("md-ctx-menu", pos, t, items)),
        )
    }
}
