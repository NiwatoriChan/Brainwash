//! Article header, syntax-highlighted HTML source view, block/inline renderers, and images.

use rune::{Color, Cursor, El, TextStyle, col, el, row, text};
use rune_kit::syntax::{Highlighter, SyntaxTheme};

use crate::modules::html_reader::parser::{HtmlBlock, HtmlDocument, HtmlInline};
use crate::modules::html_reader::state::{HtmlReaderModule, HtmlSource, ReaderMode};
use crate::modules::html_reader::url::extract_domain;
use crate::modules::sdk::{self, Tokens, theme};

const SOURCE_HIGHLIGHT_LIMIT: usize = 40 * 1024;

impl HtmlReaderModule {
    pub(super) fn render_article_header(&self, doc: &HtmlDocument, t: &Tokens) -> El {
        let source_label = match (&self.source, &self.effective_url) {
            (_, Some(eff)) => extract_domain(eff).unwrap_or_else(|| eff.clone()),
            (Some(HtmlSource::Url(u)), None) => extract_domain(u).unwrap_or_else(|| u.clone()),
            (Some(HtmlSource::VaultFile(rel)), None) => rel.clone(),
            (Some(HtmlSource::LocalFile(p)), None) => p.display().to_string(),
            (None, None) => "Local HTML".to_string(),
        };
        let read_mins = ((doc.word_count as f32) / 200.0).ceil().max(1.0) as usize;

        let mut header = col()
            .key("html-reader-article-header")
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .radius(t.radius)
            .fill(t.card)
            .border(1.0, t.card_border)
            .child(
                text(doc.title.clone())
                    .font(TextStyle::new(24.0, 700.0))
                    .color(t.text)
                    .wrap(),
            )
            .child(
                row()
                    .gap(6.0)
                    .flex_wrap()
                    .child(theme::pill(t, source_label, t.accent_soft, t.accent_text))
                    .child(theme::pill(
                        t,
                        format!("{} words · {} min read", doc.word_count, read_mins),
                        t.field,
                        t.text_dim,
                    ))
                    .child(theme::pill(
                        t,
                        match self.mode {
                            ReaderMode::Reader => "Reader Mode",
                            ReaderMode::Full => "Full Page",
                            ReaderMode::Source => "Source",
                        },
                        t.field,
                        t.text_faint,
                    )),
            );

        if let Some(desc) = &doc.description {
            header = header.child(
                text(desc.clone())
                    .font(theme::ts_small())
                    .color(t.text_dim)
                    .wrap(),
            );
        }
        if doc.truncated {
            header = header.child(theme::pill(
                t,
                "Large page truncated to first 600 blocks for responsiveness",
                t.warning.alpha(0.18),
                t.warning,
            ));
        }
        header
    }

    pub(super) fn render_source_view(&self, t: &Tokens) -> El {
        let mut card = col()
            .key("html-reader-source-view")
            .w_full()
            .padding(14.0)
            .gap(8.0)
            .radius(t.radius)
            .fill(t.dock)
            .border(1.0, t.card_border)
            .child(theme::pill(t, "HTML SOURCE", t.field, t.text_faint).self_start());

        if self.raw_html.len() <= SOURCE_HIGHLIGHT_LIMIT {
            let syntax_theme = SyntaxTheme::neutral(t.kind.is_dark());
            let ranges = Highlighter::builtin().highlight(Some("html"), &self.raw_html);
            let spans = syntax_theme.spans(&ranges, 0);
            card = card.child(
                text(self.raw_html.clone())
                    .font(theme::ts_mono(12.0))
                    .color(t.text)
                    .spans(spans)
                    .wrap(),
            );
        } else {
            let truncated = self
                .raw_html
                .chars()
                .take(SOURCE_HIGHLIGHT_LIMIT)
                .collect::<String>();
            card = card
                .child(theme::pill(
                    t,
                    format!("Showing first 40 KB of {} KB", self.raw_html.len() / 1024),
                    t.warning.alpha(0.18),
                    t.warning,
                ))
                .child(
                    text(truncated)
                        .font(theme::ts_mono(12.0))
                        .color(t.text)
                        .wrap(),
                );
        }
        card
    }

    pub(super) fn render_block(&self, block: &HtmlBlock, t: &Tokens) -> El {
        let base_sz = self.config.reader_font_size;
        match block {
            HtmlBlock::Heading { level, inlines } => {
                let sz = match level {
                    1 => base_sz + 10.0,
                    2 => base_sz + 6.0,
                    3 => base_sz + 3.0,
                    4 => base_sz + 1.0,
                    _ => base_sz,
                };
                el().w_full()
                    .pt(if *level <= 2 { 10.0 } else { 4.0 })
                    .child(self.render_inlines(inlines, sz, 700.0, t.text, t))
            }
            HtmlBlock::Paragraph(inlines) => {
                self.render_inlines(inlines, base_sz, 400.0, t.text, t)
            }
            HtmlBlock::Quote(inlines) => col()
                .w_full()
                .pl(14.0)
                .pr(12.0)
                .py(10.0)
                .radius(t.radius_sm)
                .fill(t.dock)
                .border_sides([0.0, 0.0, 0.0, 3.0], t.accent)
                .child(self.render_inlines(
                    inlines,
                    (base_sz - 0.5).max(12.0),
                    400.0,
                    t.text_dim,
                    t,
                )),
            HtmlBlock::List { ordered, items } => {
                let mut list = col().w_full().gap(4.0);
                for (i, item) in items.iter().enumerate() {
                    let pad = (item.indent as f32) * 18.0;
                    let marker = if *ordered {
                        text(format!("{}.", i + 1))
                            .font(theme::ts_mono((base_sz - 2.0).max(11.0)))
                            .color(t.accent_text)
                    } else {
                        el().size(5.0, 5.0).radius(2.5).fill(t.accent_text)
                    };
                    list = list.child(
                        row()
                            .w_full()
                            .pl(pad + 4.0)
                            .gap(8.0)
                            .items_center()
                            .child(marker)
                            .child(el().grow(1.0).min_w(0.0).child(self.render_inlines(
                                &item.inlines,
                                base_sz,
                                400.0,
                                t.text,
                                t,
                            ))),
                    );
                }
                list
            }
            HtmlBlock::Code { lang, code } => {
                let syntax_theme = SyntaxTheme::neutral(t.kind.is_dark());
                let ranges = Highlighter::builtin().highlight(lang.as_deref(), code);
                let spans = syntax_theme.spans(&ranges, 0);
                let mut box_el = col()
                    .w_full()
                    .padding(12.0)
                    .gap(6.0)
                    .radius(t.radius)
                    .fill(t.dock)
                    .border(1.0, t.card_border);
                if let Some(l) = lang {
                    box_el = box_el
                        .child(theme::pill(t, l.clone(), t.field, t.text_faint).self_start());
                }
                box_el.child(
                    text(code.clone())
                        .font(theme::ts_mono(12.5))
                        .color(t.text)
                        .spans(spans)
                        .wrap(),
                )
            }
            HtmlBlock::Image {
                src,
                alt,
                caption,
                width,
            } => {
                let mut fig = col().w_full().gap(6.0).py(4.0);
                fig = fig.child(self.render_image(src, alt, *width, t));
                if let Some(cap) = caption {
                    if !cap.trim().is_empty() {
                        fig = fig.child(
                            text(cap.clone())
                                .font(theme::ts_caption())
                                .color(t.text_faint)
                                .wrap(),
                        );
                    }
                }
                fig
            }
            HtmlBlock::Table { headers, rows } => {
                let mut tbl = col()
                    .w_full()
                    .radius(t.radius)
                    .fill(t.card)
                    .border(1.0, t.card_border);
                if !headers.is_empty() {
                    let mut hrow = row()
                        .w_full()
                        .fill(t.field)
                        .border_sides([0.0, 0.0, 1.0, 0.0], t.card_border);
                    for h in headers {
                        hrow = hrow.child(
                            el().grow(1.0).min_w(0.0).px(10.0).py(6.0).child(
                                text(h.clone())
                                    .font(theme::ts_body_bold())
                                    .color(t.text)
                                    .wrap(),
                            ),
                        );
                    }
                    tbl = tbl.child(hrow);
                }
                for (ri, rcells) in rows.iter().enumerate() {
                    let mut rr = row().w_full().fill(if ri % 2 == 1 {
                        t.dock.alpha(0.5)
                    } else {
                        Color::TRANSPARENT
                    });
                    for c in rcells {
                        rr = rr.child(
                            el().grow(1.0).min_w(0.0).px(10.0).py(6.0).child(
                                text(c.clone())
                                    .font(theme::ts_small())
                                    .color(t.text_dim)
                                    .wrap(),
                            ),
                        );
                    }
                    tbl = tbl.child(rr);
                }
                tbl
            }
            HtmlBlock::Rule => el().w_full().py(6.0).child(theme::hairline_h(t)),
        }
    }

    fn render_inlines(
        &self,
        inlines: &[HtmlInline],
        size: f32,
        weight: f32,
        base_color: Color,
        t: &Tokens,
    ) -> El {
        let mut r = row().w_full().gap(4.0).center_y().flex_wrap();
        for part in inlines {
            match part {
                HtmlInline::Text(s) => {
                    r = r.child(
                        text(s.clone())
                            .font(TextStyle::new(size, weight))
                            .color(base_color)
                            .wrap(),
                    );
                }
                HtmlInline::Bold(s) => {
                    r = r.child(
                        text(s.clone())
                            .font(TextStyle::new(size, 700.0))
                            .color(base_color)
                            .wrap(),
                    );
                }
                HtmlInline::Italic(s) => {
                    r = r.child(
                        text(s.clone())
                            .font(TextStyle::new(size, weight))
                            .color(t.text_dim)
                            .wrap(),
                    );
                }
                HtmlInline::Strike(s) => {
                    r = r.child(
                        text(s.clone())
                            .font(TextStyle::new(size, weight))
                            .color(t.text_faint)
                            .wrap(),
                    );
                }
                HtmlInline::Mark(s) => {
                    r = r.child(
                        el().px(4.0)
                            .py(1.0)
                            .radius(4.0)
                            .fill(t.warning.alpha(0.22))
                            .child(
                                text(s.clone())
                                    .font(TextStyle::new(size, weight))
                                    .color(t.text)
                                    .wrap(),
                            ),
                    );
                }
                HtmlInline::Code(s) => {
                    r = r.child(
                        el().px(5.0).py(1.0).radius(4.0).fill(t.field).child(
                            text(s.clone())
                                .font(theme::ts_mono((size - 1.5).max(10.5)))
                                .color(t.accent_text),
                        ),
                    );
                }
                HtmlInline::Link { label, href } => {
                    let href_owned = href.clone();
                    r = r.child(
                        el().px(4.0)
                            .radius(4.0)
                            .fill(t.accent.alpha(0.12))
                            .hover(t.accent.alpha(0.22))
                            .cursor(Cursor::Pointer)
                            .help(href.clone())
                            .child(
                                text(label.clone())
                                    .font(TextStyle::new(size, 550.0))
                                    .color(t.accent_text)
                                    .wrap(),
                            )
                            .on_press(sdk::on_module_ctx::<Self>(move |m, ctx| {
                                m.follow_link(&href_owned, ctx);
                            })),
                    );
                }
                HtmlInline::Image { src, alt } => {
                    r = r.child(self.render_image(src, alt, None, t));
                }
            }
        }
        r
    }

    fn render_image(&self, src: &str, alt: &str, max_width: Option<f32>, t: &Tokens) -> El {
        if let Some((px, w, h)) = self.image_cache.get(src) {
            let max_w = max_width
                .unwrap_or(theme::READABLE_WIDTH - 48.0)
                .clamp(40.0, theme::READABLE_WIDTH - 48.0);
            let max_h = 600.0_f32;
            let mut disp_w = *w as f32;
            let mut disp_h = *h as f32;
            if disp_w > max_w && disp_w > 0.0 {
                let s = max_w / disp_w;
                disp_w *= s;
                disp_h *= s;
            }
            if disp_h > max_h && disp_h > 0.0 {
                let s = max_h / disp_h;
                disp_w *= s;
                disp_h *= s;
            }
            return el()
                .w(disp_w.max(1.0))
                .h(disp_h.max(1.0))
                .radius(t.radius_sm)
                .clip_rounded(t.radius_sm)
                .border(1.0, t.card_border)
                .pixels(px);
        }

        if self.loading_images.contains(src) {
            let label = if alt.is_empty() {
                "Loading image…".to_string()
            } else {
                format!("Loading {alt}…")
            };
            return theme::pill(t, label, t.field, t.text_faint);
        }

        let label = if alt.is_empty() {
            format!("Image: {src}")
        } else {
            format!("Image: {alt}")
        };
        theme::pill(t, label, t.field, t.text_dim)
    }
}
