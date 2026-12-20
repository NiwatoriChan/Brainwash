//! Quick Capture (`Ctrl+Q`) and Edit Quick Note modal overlays.

use mybrain_core::quick::QuickNotes;
use rune::{El, Key, KeyEvent, col, el, icon, row, text, text_input};

use crate::modules::quick_note::QuickNoteModule;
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
                                .label("Body")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.edit_body)),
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
                                if let Some(note) = ctx.vault.get(&edit_id_save) {
                                    let (mut fm, _) =
                                        mybrain_core::frontmatter::Frontmatter::parse(&note.content);
                                    let title = m.edit_title.text.trim().to_string();
                                    if !title.is_empty() {
                                        fm.set("title", &title);
                                    }
                                    fm.set(
                                        "pinned",
                                        if m.edit_pinned { "true" } else { "false" },
                                    );
                                    fm.set("color", &m.edit_color);
                                    let out = format!("{}{}", fm.render(), m.edit_body.text);
                                    let _ = ctx.vault.save(&edit_id_save, &out);
                                    ctx.rebuild_index();
                                }
                                m.edit_note = None;
                            }),
                        )),
                );
            return Some(theme::modal_overlay(
                "quick-edit-modal",
                460.0,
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
