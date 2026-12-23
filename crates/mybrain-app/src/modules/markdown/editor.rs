//! Markdown source editor pane with smart list continuation and wiki-link autocomplete.

use mybrain_core::links::open_link_at;
use mybrain_core::note::NoteId;
use rune::{Cursor, El, Key, KeyEvent, ScrollPos, ScrollSource, ScrollSpec, TextStyle, Tx, col, icon, row, text, text_input};

use crate::modules::markdown::state::{MarkdownModule, ViewMode};
use crate::modules::markdown::syntax::{compute_smart_list_continuation, highlight_markdown_spans};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl MarkdownModule {
    pub(super) fn view_editor_pane(&self, shell: &AppShell, t: &Tokens) -> El {
        let font_size = shell.settings.editor_font_size.clamp(11.0, 24.0);
        let spans = highlight_markdown_spans(&self.editor.text, t);
        let caret = self.editor.range().0;
        let autocomplete = open_link_at(&self.editor.text, caret).map(|(_start, query)| {
            let query = query.to_string();
            let matches: Vec<NoteId> = if query.trim().is_empty() {
                shell.vault.notes().take(8).map(|n| n.id.clone()).collect()
            } else {
                shell
                    .vault
                    .search(&query)
                    .into_iter()
                    .take(8)
                    .map(|h| h.id)
                    .collect()
            };
            (query, matches)
        });

        let mut pane = col()
            .key("md-editor-scroll")
            .w_full()
            .h_full()
            .min_h(0.0)
            .padding(if shell.is_compact_layout() { 16.0 } else { 24.0 })
            .items_center()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .on_scroll_offset_state(|s: &mut AppShell, pos: ScrollPos, tx: &mut Tx| {
                if let Some(md) = s.module_mut::<Self>() {
                    md.editor_scroll_max = pos.max[1];
                    if matches!(
                        pos.source,
                        ScrollSource::Direct | ScrollSource::Momentum | ScrollSource::EdgeReturn
                    ) && pos.max[1] > 0.0
                    {
                        let frac = (pos.offset[1] / pos.max[1]).clamp(0.0, 1.0);
                        md.scroll_fraction = frac;
                        if md.view_mode == ViewMode::Split && md.preview_scroll_max > 0.0 {
                            tx.scroll_to_y("md-preview-scroll", frac * md.preview_scroll_max);
                        }
                    }
                }
            })
            .child(
                col()
                    .w_full()
                    .max_w(theme::READABLE_WIDTH)
                    .min_h(320.0)
                    .pb(48.0)
                    .child(
                        text_input(&self.editor, TextStyle::new(font_size, 400.0).mono())
                            .key("md-editor-input")
                            .return_inserts_newline(true)
                            .w_full()
                            .min_h(320.0)
                            .color(t.text)
                            .spans(spans)
                            .placeholder("Start writing Markdown…", t.text_faint)
                            .label("Markdown editor")
                            .on_input_key(|s: &mut AppShell, ev: &KeyEvent, _| {
                                if ev.key == Key::Enter && !ev.mods.shift && !ev.mods.cmd {
                                    if let Some(md) = s.module_mut::<Self>() {
                                        let caret = md.editor.range().0;
                                        if let Some((prefix, remove_len)) =
                                            compute_smart_list_continuation(&md.editor.text, caret)
                                        {
                                            if remove_len > 0 {
                                                let start = caret.saturating_sub(remove_len);
                                                md.editor.set_selection(start, caret);
                                            }
                                            md.editor.insert(&prefix);
                                            md.mark_dirty();
                                            return true;
                                        }
                                    }
                                }
                                false
                            })
                            .on_edit_opt(|s: &mut AppShell| {
                                let md = s.module_mut::<Self>()?;
                                md.editor_dirty = true;
                                md.last_edit_at = Some(std::time::Instant::now());
                                Some(&mut md.editor)
                            })
                            .on_secondary_press(|s: &mut AppShell, p, _| {
                                if let Some(md) = s.module_mut::<Self>() {
                                    md.open_popover = None;
                                    md.context_menu = Some([p.x, p.y]);
                                }
                            }),
                    ),
            );

        if let Some((query, matches)) = autocomplete {
            if !matches.is_empty() {
                let mut ac = col()
                    .key("md-wikilink-ac")
                    .w_full()
                    .max_w(320.0)
                    .padding(6.0)
                    .gap(2.0)
                    .radius(t.radius)
                    .fill(t.card)
                    .border(1.0, t.accent_border);
                for id in matches {
                    let insert_name = id.name().to_string();
                    let q_len = query.len();
                    ac = ac.child(
                        row()
                            .w_full()
                            .px(8.0)
                            .h(26.0)
                            .gap(6.0)
                            .center_y()
                            .radius(4.0)
                            .hover(t.accent_soft)
                            .cursor(Cursor::Pointer)
                            .child(icon(&theme::ICON_LINK, 11.5).color(t.accent_text))
                            .child(text(insert_name.clone()).font(theme::ts_small()).color(t.text))
                            .on_press(sdk::on_module::<Self>(move |md| {
                                let caret = md.editor.range().0;
                                let start = caret.saturating_sub(q_len);
                                md.editor.set_selection(start, caret);
                                md.editor.insert(&format!("{insert_name}]]"));
                                md.mark_dirty();
                            })),
                    );
                }
                pane = pane.child(ac);
            }
        }

        pane
    }
}
