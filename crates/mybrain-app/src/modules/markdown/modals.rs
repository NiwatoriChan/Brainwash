//! Insert Image and Insert Table modal dialogs for the Markdown module.

use rune::{El, col, el, row, text, text_input};

use crate::modules::markdown::state::MarkdownModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl MarkdownModule {
    pub(super) fn render_modals(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        if self.show_insert_image_dialog {
            let content = col()
                .w_full()
                .gap(12.0)
                .child(text("Insert Image").font(theme::ts_heading()).color(t.text))
                .child(
                    el().w_full()
                        .h(32.0)
                        .px(10.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .border(1.0, t.field_border)
                        .child(
                            text_input(&self.insert_image_alt, theme::ts_body())
                                .key("md-img-alt")
                                .single_line()
                                .w_full()
                                .color(t.text)
                                .placeholder("Alt text", t.text_faint)
                                .label("Image alt")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| {
                                    &mut m.insert_image_alt
                                })),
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
                            text_input(&self.insert_image_url, theme::ts_mono(12.0))
                                .key("md-img-url")
                                .single_line()
                                .w_full()
                                .color(t.text)
                                .placeholder("https://example.com/image.png", t.text_faint)
                                .label("Image URL")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| {
                                    &mut m.insert_image_url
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
                                .on_press(sdk::on_module::<Self>(|m| {
                                    m.show_insert_image_dialog = false;
                                })),
                        )
                        .child(
                            theme::primary_button(t, "Insert").on_press(sdk::on_module::<Self>(
                                |m| {
                                    let alt = m.insert_image_alt.text.clone();
                                    let url = m.insert_image_url.text.clone();
                                    m.insert_image(&alt, &url);
                                    m.insert_image_alt.text.clear();
                                    m.insert_image_url.text.clear();
                                    m.show_insert_image_dialog = false;
                                },
                            )),
                        ),
                );
            return Some(theme::modal_overlay(
                "md-insert-image-modal",
                400.0,
                t,
                content,
                sdk::on_module::<Self>(|m| m.show_insert_image_dialog = false),
            ));
        }

        if self.show_insert_table_dialog {
            let content = col()
                .w_full()
                .gap(12.0)
                .child(text("Insert Table").font(theme::ts_heading()).color(t.text))
                .child(
                    row()
                        .gap(16.0)
                        .center_y()
                        .child(
                            text(format!("Columns: {}", self.insert_table_cols))
                                .font(theme::ts_body())
                                .color(t.text),
                        )
                        .child(
                            theme::secondary_button(t, "−").on_press(sdk::on_module::<Self>(|m| {
                                m.insert_table_cols = m.insert_table_cols.saturating_sub(1).max(1);
                            })),
                        )
                        .child(
                            theme::secondary_button(t, "+").on_press(sdk::on_module::<Self>(|m| {
                                m.insert_table_cols = (m.insert_table_cols + 1).min(10);
                            })),
                        ),
                )
                .child(
                    row()
                        .gap(16.0)
                        .center_y()
                        .child(
                            text(format!("Rows: {}", self.insert_table_rows))
                                .font(theme::ts_body())
                                .color(t.text),
                        )
                        .child(
                            theme::secondary_button(t, "−").on_press(sdk::on_module::<Self>(|m| {
                                m.insert_table_rows = m.insert_table_rows.saturating_sub(1).max(1);
                            })),
                        )
                        .child(
                            theme::secondary_button(t, "+").on_press(sdk::on_module::<Self>(|m| {
                                m.insert_table_rows = (m.insert_table_rows + 1).min(30);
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
                                .on_press(sdk::on_module::<Self>(|m| {
                                    m.show_insert_table_dialog = false;
                                })),
                        )
                        .child(
                            theme::primary_button(t, "Insert Table").on_press(
                                sdk::on_module::<Self>(|m| {
                                    let c = m.insert_table_cols;
                                    let r = m.insert_table_rows;
                                    m.insert_table(c, r);
                                    m.show_insert_table_dialog = false;
                                }),
                            ),
                        ),
                );
            return Some(theme::modal_overlay(
                "md-insert-table-modal",
                360.0,
                t,
                content,
                sdk::on_module::<Self>(|m| m.show_insert_table_dialog = false),
            ));
        }

        None
    }
}
