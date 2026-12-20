//! Declarative Rune UI layout for the HTML Reader toolbar and main body container.

use rune::{Color, Cursor, El, Key, KeyEvent, ScrollSpec, TextStyle, col, icon, row, text, text_input};

use crate::modules::html_reader::ICON_HTML_READER;
use crate::modules::html_reader::state::{HtmlReaderModule, HtmlSource, ReaderMode};
use crate::modules::sdk::{self, AppShell, Tokens, theme};

impl HtmlReaderModule {
    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let toolbar = self.render_toolbar(t);
        let body = self.render_body(shell, t);

        col()
            .key("html-reader-root")
            .w_full()
            .h_full()
            .min_h(0.0)
            .fill(t.canvas)
            .child(toolbar)
            .child(body)
    }

    fn render_toolbar(&self, t: &Tokens) -> El {
        let back_fg = if self.can_go_back() {
            t.text_dim
        } else {
            t.text_faint.alpha(0.45)
        };
        let fwd_fg = if self.can_go_forward() {
            t.text_dim
        } else {
            t.text_faint.alpha(0.45)
        };
        let has_source = self.source.is_some();

        let address_bar = row()
            .grow(1.0)
            .min_w(140.0)
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(t.radius_sm)
            .fill(t.field)
            .border(1.0, t.field_border)
            .child(icon(&ICON_HTML_READER, 13.0).color(t.text_faint))
            .child(
                text_input(&self.url_input, theme::ts_small())
                    .key("html-reader-url-input")
                    .single_line()
                    .grow(1.0)
                    .color(t.text)
                    .placeholder("Enter https://… URL or path to .html file", t.text_faint)
                    .label("Website URL or HTML file path")
                    .on_input_key(|s: &mut AppShell, ev: &KeyEvent, _| {
                        if ev.key == Key::Enter {
                            let input = s
                                .module::<Self>()
                                .map(|m| m.url_input.text.clone())
                                .unwrap_or_default();
                            s.with_module_mut::<Self, _>(|m, ctx| m.open_input(&input, ctx));
                            return true;
                        }
                        false
                    })
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.url_input)),
            );

        let mode_bar = row()
            .gap(2.0)
            .padding(2.0)
            .radius(t.radius_sm)
            .fill(t.dock)
            .border(1.0, t.card_border)
            .child(mode_chip(
                "html-reader-mode-reader",
                "Reader",
                self.mode == ReaderMode::Reader,
                ReaderMode::Reader,
                t,
            ))
            .child(mode_chip(
                "html-reader-mode-full",
                "Full",
                self.mode == ReaderMode::Full,
                ReaderMode::Full,
                t,
            ))
            .child(mode_chip(
                "html-reader-mode-source",
                "Source",
                self.mode == ReaderMode::Source,
                ReaderMode::Source,
                t,
            ));

        let mut bar = row()
            .w_full()
            .h(44.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .fill(t.chrome)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_ARROW_LEFT,
                    13.0,
                    26.0,
                    back_fg,
                    "Back (Alt+Left)",
                )
                .on_press(sdk::on_module_ctx::<Self>(|m, ctx| m.go_back(ctx))),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_ARROW_RIGHT,
                    13.0,
                    26.0,
                    fwd_fg,
                    "Forward (Alt+Right)",
                )
                .on_press(sdk::on_module_ctx::<Self>(|m, ctx| m.go_forward(ctx))),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_REDO,
                    13.0,
                    26.0,
                    if has_source {
                        t.text_dim
                    } else {
                        t.text_faint.alpha(0.45)
                    },
                    "Reload (Ctrl+R)",
                )
                .on_press(sdk::on_module_ctx::<Self>(|m, ctx| m.reload(ctx))),
            )
            .child(address_bar)
            .child(
                theme::primary_button(t, "Go")
                    .key("html-reader-go-btn")
                    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                        let input = m.url_input.text.clone();
                        m.open_input(&input, ctx);
                    })),
            )
            .child(mode_bar);

        if self.document.is_some() {
            let bookmarked = self.is_bookmarked();
            bar = bar
                .child(
                    theme::icon_button(
                        t,
                        &theme::ICON_PIN,
                        13.0,
                        26.0,
                        if bookmarked { t.accent_text } else { t.text_dim },
                        "Toggle bookmark",
                    )
                    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| m.toggle_bookmark(ctx))),
                )
                .child(
                    theme::secondary_button(t, "Save Note")
                        .key("html-reader-save-note-btn")
                        .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                            m.save_as_markdown_note(ctx);
                        })),
                );
            if matches!(self.source, Some(HtmlSource::Url(_))) {
                bar = bar.child(
                    theme::secondary_button(t, "Save .html")
                        .key("html-reader-save-html-btn")
                        .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                            m.save_html_to_vault(ctx);
                        })),
                );
            }
            bar = bar.child(
                theme::icon_button(
                    t,
                    &theme::ICON_OPEN_EXTERNAL,
                    13.0,
                    26.0,
                    t.text_dim,
                    "Open in system browser",
                )
                .on_press(sdk::on_module::<Self>(|m| m.open_external())),
            );
        }

        bar
    }

    fn render_body(&self, shell: &AppShell, t: &Tokens) -> El {
        let mut content = col()
            .w_full()
            .max_w(theme::READABLE_WIDTH)
            .gap(12.0)
            .pb(48.0);

        if self.loading {
            let target = self
                .loading_target
                .clone()
                .unwrap_or_else(|| "page".to_string());
            content = content.child(
                row()
                    .key("html-reader-loading")
                    .w_full()
                    .padding(14.0)
                    .gap(10.0)
                    .center_y()
                    .radius(t.radius)
                    .fill(t.card)
                    .border(1.0, t.accent_border)
                    .child(
                        text(format!("Loading {target}…"))
                            .font(theme::ts_body())
                            .color(t.text)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(
                        theme::secondary_button(t, "Cancel")
                            .on_press(sdk::on_module::<Self>(|m| m.cancel_loading())),
                    ),
            );
        }

        if let Some(err) = &self.error {
            content = content.child(
                row()
                    .key("html-reader-error")
                    .w_full()
                    .padding(14.0)
                    .gap(10.0)
                    .center_y()
                    .radius(t.radius)
                    .fill(t.danger.alpha(0.10))
                    .border(1.0, t.danger.alpha(0.45))
                    .child(
                        text(err.clone())
                            .font(theme::ts_small())
                            .color(t.danger)
                            .grow(1.0)
                            .wrap(),
                    )
                    .child(
                        theme::secondary_button(t, "Retry").on_press(sdk::on_module_ctx::<Self>(
                            |m, ctx| {
                                let input = m.url_input.text.clone();
                                m.open_input(&input, ctx);
                            },
                        )),
                    ),
            );
        }

        if let Some(doc) = self.document.as_ref() {
            if self.mode == ReaderMode::Source {
                content = content.child(self.render_source_view(t));
            } else {
                content = content.child(self.render_article_header(doc, t));
                for block in &doc.blocks {
                    content = content.child(self.render_block(block, t));
                }
            }
        } else if !self.loading {
            content = content.child(self.render_home(shell, t));
        }

        col()
            .key("html-reader-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(28.0)
            .items_center()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(content)
    }
}

fn mode_chip(
    key: &'static str,
    label: &'static str,
    active: bool,
    mode: ReaderMode,
    t: &Tokens,
) -> El {
    row()
        .key(key)
        .px(8.0)
        .h(24.0)
        .center()
        .radius(t.radius_sm)
        .fill(if active { t.accent } else { Color::TRANSPARENT })
        .hover(if active {
            t.accent.alpha(0.9)
        } else {
            t.hover
        })
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .child(
            text(label)
                .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                .color(if active { Color::WHITE } else { t.text_dim }),
        )
        .on_press(sdk::on_module_ctx::<HtmlReaderModule>(move |m, ctx| {
            m.set_mode(mode, ctx.vault.root());
        }))
}
