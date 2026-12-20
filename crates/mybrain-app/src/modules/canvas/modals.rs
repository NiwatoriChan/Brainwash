//! Note picker modal overlay for the Visual Canvas module.

use mybrain_core::note::NoteId;
use rune::{Cursor, El, ScrollSpec, col, el, row, text, text_input};

use crate::modules::canvas::CanvasModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl CanvasModule {
    pub(super) fn render_modal(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        if !self.note_picker_open {
            return None;
        }
        let q = self.note_picker_query.text.trim();
        let hits: Vec<NoteId> = if q.is_empty() {
            shell.vault.notes().take(15).map(|n| n.id.clone()).collect()
        } else {
            shell
                .vault
                .search(q)
                .into_iter()
                .take(15)
                .map(|h| h.id)
                .collect()
        };

        let mut list = col()
            .w_full()
            .max_h(280.0)
            .min_h(0.0)
            .gap(4.0)
            .scroll(ScrollSpec { stick_bottom: false });
        for id in hits {
            let file_path = id.relative_path().to_string_lossy().into_owned();
            list = list.child(
                row()
                    .w_full()
                    .px(10.0)
                    .h(30.0)
                    .center_y()
                    .radius(t.radius_sm)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .child(
                        text(id.as_str().to_string())
                            .font(theme::ts_body())
                            .color(t.text),
                    )
                    .on_press(sdk::on_module_ctx::<Self>(move |m, ctx| {
                        if let Some(ref mut doc) = m.doc {
                            doc.add_file_node(
                                &file_path,
                                -m.pan[0] - 100.0,
                                -m.pan[1] - 50.0,
                                220.0,
                                120.0,
                            );
                            m.dirty = true;
                        }
                        m.save_canvas(ctx);
                        m.note_picker_open = false;
                        m.note_picker_query.text.clear();
                    })),
            );
        }

        let content = col()
            .w_full()
            .gap(10.0)
            .child(
                text("Add Note to Canvas")
                    .font(theme::ts_heading())
                    .color(t.text),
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
                        text_input(&self.note_picker_query, theme::ts_body())
                            .key("canvas-note-picker")
                            .single_line()
                            .w_full()
                            .color(t.text)
                            .placeholder("Search notes…", t.text_faint)
                            .label("Search notes for canvas")
                            .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.note_picker_query)),
                    ),
            )
            .child(list);

        Some(theme::modal_overlay(
            "canvas-note-picker-modal",
            420.0,
            t,
            content,
            sdk::on_module::<Self>(|m| m.note_picker_open = false),
        ))
    }
}
