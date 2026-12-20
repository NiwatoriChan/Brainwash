//! Home screen (vault HTML files & bookmarks) and Settings section for HTML Reader.

use rune::{Color, Cursor, El, TextStyle, col, icon, row, text};

use crate::modules::html_reader::ICON_HTML_READER;
use crate::modules::html_reader::state::{HtmlReaderModule, ReaderMode};
use crate::modules::sdk::{self, AppShell, Tokens, theme};

impl HtmlReaderModule {
    pub(super) fn render_home(&self, shell: &AppShell, t: &Tokens) -> El {
        let mut root = col().key("html-reader-home").w_full().gap(18.0);

        root = root.child(
            col()
                .w_full()
                .padding(20.0)
                .gap(10.0)
                .radius(t.radius_lg)
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(icon(&ICON_HTML_READER, 20.0).color(t.accent_text))
                        .child(text("HTML Reader").font(theme::ts_heading()).color(t.text)),
                )
                .child(
                    text("Paste any website URL (https://example.com) or local .html path in the address bar above, or open an .html file from the Explorer.")
                        .font(theme::ts_body())
                        .color(t.text_dim)
                        .wrap(),
                )
                .child(
                    row()
                        .gap(8.0)
                        .child(
                            theme::primary_button(t, "New HTML Page").on_press(
                                sdk::on_module_ctx::<Self>(|m, ctx| m.create_html_file(None, ctx)),
                            ),
                        )
                        .child(
                            theme::secondary_button(t, "Open example.com").on_press(
                                sdk::on_module_ctx::<Self>(|m, ctx| {
                                    m.open_input("https://example.com", ctx);
                                }),
                            ),
                        ),
                ),
        );

        let vault_html_files = shell.vault.list_files_matching(&[".html", ".htm"]);
        let mut files_card = col()
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .radius(t.radius)
            .fill(t.card)
            .border(1.0, t.card_border)
            .child(theme::section_label(t, "Vault HTML Files"));

        if vault_html_files.is_empty() {
            files_card = files_card.child(
                text("No .html or .htm files in this vault yet.")
                    .font(theme::ts_small())
                    .color(t.text_faint),
            );
        } else {
            for rel in vault_html_files {
                let open_rel = rel.clone();
                files_card = files_card.child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .child(icon(&ICON_HTML_READER, 13.0).color(t.accent_text))
                        .child(
                            text(rel)
                                .font(theme::ts_small())
                                .color(t.text)
                                .grow(1.0)
                                .truncate(),
                        )
                        .on_press(sdk::on_module_ctx::<Self>(move |m, ctx| {
                            m.open_vault_file(&open_rel, ctx, true);
                        })),
                );
            }
        }
        root = root.child(files_card);

        let mut bm_card = col()
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .radius(t.radius)
            .fill(t.card)
            .border(1.0, t.card_border)
            .child(theme::section_label(t, "Bookmarks"));

        if self.config.bookmarks.is_empty() {
            bm_card = bm_card.child(
                text("Bookmark any loaded website or .html file using the pin icon in the toolbar.")
                    .font(theme::ts_small())
                    .color(t.text_faint),
            );
        } else {
            for bm in &self.config.bookmarks {
                let open_target = bm.target.clone();
                let remove_target = bm.target.clone();
                bm_card = bm_card.child(
                    row()
                        .w_full()
                        .h(32.0)
                        .px(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .hover(t.hover)
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(8.0)
                                .center_y()
                                .cursor(Cursor::Pointer)
                                .child(
                                    text(bm.title.clone())
                                        .font(theme::ts_small())
                                        .color(t.text)
                                        .truncate(),
                                )
                                .child(
                                    text(bm.target.clone())
                                        .font(theme::ts_caption())
                                        .color(t.text_faint)
                                        .grow(1.0)
                                        .truncate(),
                                )
                                .on_press(sdk::on_module_ctx::<Self>(move |m, ctx| {
                                    m.open_input(&open_target, ctx);
                                })),
                        )
                        .child(
                            theme::icon_button(
                                t,
                                &theme::ICON_CLOSE,
                                11.0,
                                22.0,
                                t.text_faint,
                                "Remove bookmark",
                            )
                            .on_press(sdk::on_module_ctx::<Self>(move |m, ctx| {
                                m.remove_bookmark(&remove_target, ctx);
                            })),
                        ),
                );
            }
        }
        root = root.child(bm_card);

        root
    }

    pub(super) fn render_settings(&self, _shell: &AppShell, t: &Tokens) -> El {
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        text("Default mode")
                            .font(theme::ts_small())
                            .color(t.text_dim)
                            .grow(1.0),
                    )
                    .child(default_mode_btn(
                        "Reader",
                        ReaderMode::Reader,
                        self.config.default_mode,
                        t,
                    ))
                    .child(default_mode_btn(
                        "Full",
                        ReaderMode::Full,
                        self.config.default_mode,
                        t,
                    ))
                    .child(default_mode_btn(
                        "Source",
                        ReaderMode::Source,
                        self.config.default_mode,
                        t,
                    )),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        text("Reader font size")
                            .font(theme::ts_small())
                            .color(t.text_dim)
                            .grow(1.0),
                    )
                    .child(
                        theme::secondary_button(t, "−").on_press(sdk::on_module_ctx::<Self>(
                            |m, ctx| {
                                m.config.reader_font_size =
                                    (m.config.reader_font_size - 1.0).clamp(12.0, 22.0);
                                m.save_config(ctx);
                            },
                        )),
                    )
                    .child(
                        text(format!("{} pt", self.config.reader_font_size.round() as i32))
                            .font(theme::ts_mono(12.0))
                            .color(t.text),
                    )
                    .child(
                        theme::secondary_button(t, "+").on_press(sdk::on_module_ctx::<Self>(
                            |m, ctx| {
                                m.config.reader_font_size =
                                    (m.config.reader_font_size + 1.0).clamp(12.0, 22.0);
                                m.save_config(ctx);
                            },
                        )),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        text(format!("Saved bookmarks: {}", self.config.bookmarks.len()))
                            .font(theme::ts_small())
                            .color(t.text_dim)
                            .grow(1.0),
                    )
                    .child(
                        theme::secondary_button(t, "Clear").on_press(sdk::on_module_ctx::<Self>(
                            |m, ctx| {
                                m.config.bookmarks.clear();
                                m.save_config(ctx);
                            },
                        )),
                    ),
            )
    }
}

fn default_mode_btn(label: &'static str, mode: ReaderMode, current: ReaderMode, t: &Tokens) -> El {
    let active = mode == current;
    row()
        .px(8.0)
        .h(24.0)
        .center()
        .radius(t.radius_sm)
        .fill(if active { t.accent } else { t.field })
        .border(1.0, if active { t.accent } else { t.field_border })
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .child(
            text(label)
                .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                .color(if active { Color::WHITE } else { t.text_dim }),
        )
        .on_press(sdk::on_module_ctx::<HtmlReaderModule>(move |m, ctx| {
            m.config.default_mode = mode;
            m.set_mode(mode, ctx.vault.root());
            m.save_config(ctx);
        }))
}
