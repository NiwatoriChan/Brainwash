//! Quick Capture (`Ctrl+Q`) and Edit Quick Note modal overlays.

use mybrain_core::quick::{QuickNotes, parse_labels};
use rune::{Color, Cursor, El, Key, KeyEvent, col, el, icon, row, text, text_input};

use crate::modules::quick_note::QuickNoteModule;
use crate::modules::quick_note::colors::QUICK_COLORS;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl QuickNoteModule {
    pub(super) fn render_modal(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        if self.show_quick_capture_modal {
            let header = row()
                .w_full()
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .grow(1.0)
                        .child(icon(&theme::ICON_BOLT, 15.0).color(t.accent_text))
                        .child(text("Quick Capture").font(theme::ts_heading()).color(t.text)),
                )
                .child(
                    theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close")
                        .on_press(sdk::on_module::<Self>(|m| {
                            m.show_quick_capture_modal = false;
                        })),
                );

            let editor = el()
                .w_full()
                .min_h(110.0)
                .padding(10.0)
                .radius(t.radius_sm)
                .fill(t.field)
                .border(1.0, t.field_border)
                .child(
                    text_input(&self.quick_capture_buffer, theme::ts_body())
                        .key("quick-capture-input")
                        .return_inserts_newline(true)
                        .w_full()
                        .min_h(90.0)
                        .color(t.text)
                        .placeholder("Capture a fleeting thought… (Ctrl+Enter saves)", t.text_faint)
                        .label("Quick capture note")
                        .on_input_key(|s: &mut AppShell, ev: &KeyEvent, _| {
                            if ev.key == Key::Enter && ev.mods.cmd {
                                save_quick_capture(s);
                                return true;
                            }
                            false
                        })
                        .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.quick_capture_buffer)),
                );

            let actions = row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(
                    theme::secondary_button(t, "Cancel").on_press(sdk::on_module::<Self>(|m| {
                        m.show_quick_capture_modal = false;
                    })),
                )
                .child(theme::primary_button(t, "Capture").on_press(save_quick_capture));

            return Some(theme::modal_overlay(
                "quick-capture-modal",
                460.0,
                t,
                col().w_full().gap(12.0).child(header).child(editor).child(actions),
                sdk::on_module::<Self>(|m| m.show_quick_capture_modal = false),
            ));
        }

        if let Some(ref edit_id) = self.edit_note {
            let edit_id_save = edit_id.clone();

            let mut swatches = row().gap(5.0).center_y().grow(1.0).flex_wrap();
            for qc in QUICK_COLORS {
                let active = self.edit_color == qc.id;
                let cid = qc.id;
                swatches = swatches.child(
                    el().size(16.0, 16.0)
                        .radius(8.0)
                        .fill(theme::rgb(qc.dot_rgb[0], qc.dot_rgb[1], qc.dot_rgb[2]))
                        .border(
                            if active { 2.0 } else { 1.0 },
                            if active { t.text } else { Color::TRANSPARENT },
                        )
                        .cursor(Cursor::Pointer)
                        .on_press(sdk::on_module::<Self>(move |m| {
                            m.edit_color = cid.to_string();
                        })),
                );
            }

            let content = col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text("Edit Quick Note")
                                .font(theme::ts_heading())
                                .color(t.text)
                                .grow(1.0),
                        )
                        .child(
                            theme::icon_button(
                                t,
                                &theme::ICON_CLOSE,
                                14.0,
                                26.0,
                                t.text_dim,
                                "Close",
                            )
                            .on_press(sdk::on_module::<Self>(|m| m.edit_note = None)),
                        ),
                )
                .child(
                    el().w_full()
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .border(1.0, t.field_border)
                        .child(
                            text_input(&self.edit_title, theme::ts_title())
                                .key("qn-edit-title")
                                .single_line()
                                .w_full()
                                .color(t.text)
                                .placeholder("Title", t.text_faint)
                                .label("Title")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.edit_title)),
                        ),
                )
                .child(
                    el().w_full()
                        .min_h(120.0)
                        .padding(10.0)
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .border(1.0, t.field_border)
                        .child(
                            text_input(&self.edit_body, theme::ts_body())
                                .key("qn-edit-body")
                                .return_inserts_newline(true)
                                .w_full()
                                .min_h(100.0)
                                .color(t.text)
                                .placeholder("Body (use '- [ ] item' for checklists)…", t.text_faint)
                                .label("Body")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.edit_body)),
                        ),
                )
                .child(
                    el().w_full()
                        .h(32.0)
                        .px(10.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .border(1.0, t.field_border)
                        .child(
                            text_input(&self.edit_labels, theme::ts_small())
                                .key("qn-edit-labels")
                                .single_line()
                                .w_full()
                                .color(t.text)
                                .placeholder("Labels (comma-separated, e.g. work, ideas)", t.text_faint)
                                .label("Labels")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.edit_labels)),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(swatches)
                        .child(
                            theme::secondary_button(
                                t,
                                if self.edit_pinned { "Pinned" } else { "Pin" },
                            )
                            .on_press(sdk::on_module::<Self>(|m| {
                                m.edit_pinned = !m.edit_pinned;
                                if m.edit_pinned {
                                    m.edit_archived = false;
                                }
                            })),
                        )
                        .child(
                            theme::secondary_button(
                                t,
                                if self.edit_archived {
                                    "Unarchive"
                                } else {
                                    "Archive"
                                },
                            )
                            .on_press(sdk::on_module::<Self>(|m| {
                                m.edit_archived = !m.edit_archived;
                                if m.edit_archived {
                                    m.edit_pinned = false;
                                }
                            })),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            theme::secondary_button(t, "Cancel")
                                .on_press(sdk::on_module::<Self>(|m| m.edit_note = None)),
                        )
                        .child(theme::primary_button(t, "Save").on_press(
                            sdk::on_module_ctx::<Self>(move |m, ctx| {
                                let qn = QuickNotes::default();
                                let labels = parse_labels(&m.edit_labels.text);
                                let _ = qn.update_note(
                                    ctx.vault,
                                    &edit_id_save,
                                    &m.edit_title.text,
                                    &m.edit_body.text,
                                    m.edit_pinned,
                                    m.edit_archived,
                                    &m.edit_color,
                                    &labels,
                                );
                                ctx.rebuild_index();
                                ctx.toast("Quick note updated");
                                m.edit_note = None;
                            }),
                        )),
                );
            return Some(theme::modal_overlay(
                "quick-edit-modal",
                480.0,
                t,
                content,
                sdk::on_module::<Self>(|m| m.edit_note = None),
            ));
        }

        None
    }
}

fn save_quick_capture(s: &mut AppShell) {
    s.with_module_mut::<QuickNoteModule, _>(|m, ctx| {
        let text_val = m.quick_capture_buffer.text.trim().to_string();
        if !text_val.is_empty() {
            let qn = QuickNotes::default();
            let daily = mybrain_core::daily::DailyNotes {
                folder: ctx.settings.daily_folder.clone(),
                ..Default::default()
            };
            let now = chrono::Local::now().naive_local();
            if qn.capture(ctx.vault, &daily, &text_val, now).is_ok() {
                ctx.rebuild_index();
                ctx.toast("Captured quick note & logged to today's daily note");
            }
        }
        m.quick_capture_buffer.text.clear();
        m.show_quick_capture_modal = false;
    });
}
