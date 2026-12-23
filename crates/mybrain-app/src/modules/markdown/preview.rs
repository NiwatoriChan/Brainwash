//! Rich live preview pane for the Markdown module.

use mybrain_core::daily::DailyNotes;
use mybrain_core::events::{Event, EventStore};
use mybrain_core::events_bus::AppEvent;
use mybrain_core::frontmatter::Frontmatter;
use mybrain_core::index::LinkIndex;
use mybrain_core::markdown::{Block, Inline, ListMarker, parse_blocks, parse_inline, toggle_task};
use mybrain_core::note::NoteId;
use rune::{
    Color, Cursor, El, ScrollPos, ScrollSource, ScrollSpec, TextEdit, TextStyle, Tx, col, el, icon,
    row, text,
};
use rune_kit::syntax::{Highlighter, SyntaxTheme};

use crate::modules::markdown::images::parse_html_img;
use crate::modules::markdown::state::{MarkdownModule, ViewMode};
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl MarkdownModule {
    pub(super) fn view_preview_pane(
        &self,
        shell: &AppShell,
        active_id: &NoteId,
        t: &Tokens,
    ) -> El {
        let source = if self.editor_dirty {
            &self.editor.text
        } else {
            shell
                .vault
                .get(active_id)
                .map(|n| n.content.as_str())
                .unwrap_or(&self.editor.text)
        };

        let (fm, body) = Frontmatter::parse(source);
        let blocks = parse_blocks(body);
        let syntax_theme = SyntaxTheme::neutral(t.kind.is_dark());

        let mut content = col()
            .w_full()
            .max_w(theme::READABLE_WIDTH)
            .gap(10.0)
            .pb(48.0);

        if !fm.is_empty() {
            let mut props = col()
                .w_full()
                .padding(12.0)
                .gap(6.0)
                .radius(t.radius)
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(theme::section_label(t, "Properties"));
            for (k, v) in fm.iter() {
                props = props.child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(k.to_string())
                                .font(theme::ts_small())
                                .color(t.text_faint)
                                .w(100.0),
                        )
                        .child(
                            text(v.to_string())
                                .font(theme::ts_small())
                                .color(t.text_dim)
                                .grow(1.0)
                                .wrap(),
                        ),
                );
            }
            content = content.child(props);
        }

        let daily = DailyNotes {
            folder: shell.settings.daily_folder.clone(),
            ..Default::default()
        };
        if let Some(date) = daily.date_of(active_id) {
            let day_events = EventStore::new(&shell.settings.events_folder).on(&shell.vault, date);
            if !day_events.is_empty() {
                let mut ev_card = col()
                    .w_full()
                    .padding(12.0)
                    .gap(6.0)
                    .radius(t.radius)
                    .fill(t.card)
                    .border(1.0, t.warning.alpha(0.35))
                    .child(theme::section_label(t, "Scheduled Events"));
                for ev in day_events {
                    ev_card = ev_card.child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(theme::pill(
                                t,
                                ev.time_label(),
                                t.warning.alpha(0.2),
                                t.warning,
                            ))
                            .child(text(ev.title).font(theme::ts_body()).color(t.text)),
                    );
                }
                content = content.child(ev_card);
            }
        }

        for lb in blocks {
            match lb.block {
                Block::Blank => {}
                Block::Rule => {
                    content = content.child(el().w_full().py(6.0).child(theme::hairline_h(t)));
                }
                Block::Heading { level, text: htxt } => {
                    let sz = match level {
                        1 => 26.0,
                        2 => 21.0,
                        3 => 17.5,
                        4 => 15.0,
                        _ => 13.5,
                    };
                    content = content.child(
                        el().w_full().pt(if level <= 2 { 10.0 } else { 4.0 }).child(
                            self.view_inline_row(shell, htxt, sz, 700.0, t.text, t),
                        ),
                    );
                }
                Block::Paragraph(p) => {
                    if let Some(img) = parse_html_img(p) {
                        content = content.child(
                            row().w_full().py(4.0).child(self.view_image(
                                &img.src,
                                &img.alt,
                                img.width,
                                t,
                            )),
                        );
                    } else {
                        content = content.child(self.view_inline_row(
                            shell,
                            p,
                            shell.settings.editor_font_size,
                            400.0,
                            t.text,
                            t,
                        ));
                    }
                }
                Block::ListItem {
                    indent,
                    marker,
                    text: ltxt,
                } => {
                    let pad_left = (indent as f32) * 18.0;
                    match marker {
                        ListMarker::Task { checked } => {
                            let line_no = lb.line;
                            let id_toggle = active_id.clone();
                            content = content.child(
                                row()
                                    .w_full()
                                    .pl(pad_left)
                                    .gap(8.0)
                                    .items_center()
                                    .child(
                                        row()
                                            .size(
                                                if shell.is_compact_layout() { 20.0 } else { 16.0 },
                                                if shell.is_compact_layout() { 20.0 } else { 16.0 },
                                            )
                                            .center()
                                            .radius(4.0)
                                            .fill(if checked { t.accent } else { t.field })
                                            .border(
                                                1.0,
                                                if checked { t.accent } else { t.field_border },
                                            )
                                            .cursor(Cursor::Pointer)
                                            .children(checked.then(|| {
                                                icon(&theme::ICON_CHECK, 11.0).color(Color::WHITE)
                                            }))
                                            .on_press(move |s: &mut AppShell| {
                                                let updated = s
                                                    .module::<Self>()
                                                    .and_then(|md| toggle_task(&md.editor.text, line_no));
                                                if let Some(text_val) = updated {
                                                    if let Some(md) = s.module_mut::<Self>() {
                                                        md.editor = TextEdit::new(text_val.clone());
                                                    }
                                                    let _ = s.vault.save(&id_toggle, &text_val);
                                                    s.index = LinkIndex::build(&s.vault);
                                                }
                                            }),
                                    )
                                    .child(
                                        el().grow(1.0).min_w(0.0).child(self.view_inline_row(
                                            shell,
                                            ltxt,
                                            shell.settings.editor_font_size,
                                            400.0,
                                            if checked { t.text_faint } else { t.text },
                                            t,
                                        )),
                                    ),
                            );
                        }
                        ListMarker::Bullet => {
                            content = content.child(
                                row()
                                    .w_full()
                                    .pl(pad_left + 4.0)
                                    .gap(8.0)
                                    .items_center()
                                    .child(el().size(5.0, 5.0).radius(2.5).fill(t.accent_text))
                                    .child(
                                        el().grow(1.0).min_w(0.0).child(self.view_inline_row(
                                            shell,
                                            ltxt,
                                            shell.settings.editor_font_size,
                                            400.0,
                                            t.text,
                                            t,
                                        )),
                                    ),
                            );
                        }
                        ListMarker::Ordered(num) => {
                            content = content.child(
                                row()
                                    .w_full()
                                    .pl(pad_left)
                                    .gap(6.0)
                                    .items_center()
                                    .child(
                                        text(num.to_string())
                                            .font(theme::ts_mono(12.5))
                                            .color(t.accent_text),
                                    )
                                    .child(
                                        el().grow(1.0).min_w(0.0).child(self.view_inline_row(
                                            shell,
                                            ltxt,
                                            shell.settings.editor_font_size,
                                            400.0,
                                            t.text,
                                            t,
                                        )),
                                    ),
                            );
                        }
                    }
                }
                Block::Quote(q) => {
                    let (label, body_txt, accent) = if let Some(rest) = q.strip_prefix("[!NOTE]") {
                        (Some("NOTE"), rest.trim(), t.accent)
                    } else if let Some(rest) = q.strip_prefix("[!TIP]") {
                        (Some("TIP"), rest.trim(), t.success)
                    } else if let Some(rest) = q.strip_prefix("[!WARNING]") {
                        (Some("WARNING"), rest.trim(), t.warning)
                    } else if let Some(rest) = q.strip_prefix("[!DANGER]") {
                        (Some("DANGER"), rest.trim(), t.danger)
                    } else {
                        (None, q.as_str(), t.accent)
                    };
                    let mut qc = col()
                        .w_full()
                        .pl(14.0)
                        .pr(12.0)
                        .py(10.0)
                        .gap(4.0)
                        .radius(t.radius_sm)
                        .fill(if label.is_some() {
                            accent.alpha(0.10)
                        } else {
                            t.dock
                        })
                        .border_sides([0.0, 0.0, 0.0, 3.0], accent);
                    if let Some(lbl) = label {
                        qc = qc.child(text(lbl).font(TextStyle::new(11.0, 700.0)).color(accent));
                    }
                    qc = qc.child(
                        text(body_txt.to_string())
                            .font(TextStyle::new(shell.settings.editor_font_size - 0.5, 400.0))
                            .color(t.text_dim)
                            .wrap(),
                    );
                    content = content.child(qc);
                }
                Block::Code { lang, code } => {
                    if lang == "event" {
                        if let Some(note_ref) = shell.vault.get(active_id) {
                            let lines: Vec<&str> = code.lines().collect();
                            if let Some(ev) = Event::parse_block(note_ref, lb.line, &lines) {
                                content = content.child(
                                    col()
                                        .w_full()
                                        .padding(12.0)
                                        .gap(4.0)
                                        .radius(t.radius)
                                        .fill(t.card)
                                        .border(1.0, t.warning.alpha(0.4))
                                        .child(
                                            row()
                                                .gap(8.0)
                                                .center_y()
                                                .child(theme::pill(
                                                    t,
                                                    ev.date.format("%Y-%m-%d").to_string(),
                                                    t.warning.alpha(0.2),
                                                    t.warning,
                                                ))
                                                .child(theme::pill(
                                                    t,
                                                    ev.time_label(),
                                                    t.field,
                                                    t.text_dim,
                                                ))
                                                .child(
                                                    text(ev.title)
                                                        .font(theme::ts_body_bold())
                                                        .color(t.text),
                                                ),
                                        ),
                                );
                                continue;
                            }
                        }
                    }
                    if lang == "query" {
                        content = content.child(self.view_query_card(shell, code.trim(), t));
                        continue;
                    }
                    let ranges = Highlighter::builtin()
                        .highlight((!lang.is_empty()).then_some(lang), &code);
                    let spans = syntax_theme.spans(&ranges, 0);
                    let mut code_box = col()
                        .w_full()
                        .padding(12.0)
                        .gap(6.0)
                        .radius(t.radius)
                        .fill(t.dock)
                        .border(1.0, t.card_border);
                    if !lang.is_empty() {
                        code_box = code_box
                            .child(theme::pill(t, lang, t.field, t.text_faint).self_start());
                    }
                    code_box = code_box.child(
                        text(code.to_string())
                            .font(theme::ts_mono(12.5))
                            .color(t.text)
                            .spans(spans)
                            .wrap(),
                    );
                    content = content.child(code_box);
                }
                Block::Table { headers, rows } => {
                    let mut tbl = col()
                        .w_full()
                        .radius(t.radius)
                        .fill(t.card)
                        .border(1.0, t.card_border);
                    let mut hrow = row()
                        .w_full()
                        .fill(t.field)
                        .border_sides([0.0, 0.0, 1.0, 0.0], t.card_border);
                    for h in headers {
                        hrow = hrow.child(
                            el().grow(1.0).min_w(0.0).px(10.0).py(6.0).child(
                                text(h.to_string())
                                    .font(theme::ts_body_bold())
                                    .color(t.text),
                            ),
                        );
                    }
                    tbl = tbl.child(hrow);
                    for (ri, rcells) in rows.iter().enumerate() {
                        let mut rr = row().w_full().fill(if ri % 2 == 1 {
                            t.dock.alpha(0.5)
                        } else {
                            Color::TRANSPARENT
                        });
                        for c in rcells {
                            rr = rr.child(
                                el().grow(1.0).min_w(0.0).px(10.0).py(6.0).child(
                                    text(c.to_string()).font(theme::ts_small()).color(t.text_dim),
                                ),
                            );
                        }
                        tbl = tbl.child(rr);
                    }
                    content = content.child(tbl);
                }
            }
        }

        col()
            .key("md-preview-scroll")
            .w_full()
            .h_full()
            .min_h(0.0)
            .padding(if shell.is_compact_layout() { 16.0 } else { 28.0 })
            .items_center()
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .on_scroll_offset_state(|s: &mut AppShell, pos: ScrollPos, tx: &mut Tx| {
                if let Some(md) = s.module_mut::<Self>() {
                    md.preview_scroll_max = pos.max[1];
                    if matches!(
                        pos.source,
                        ScrollSource::Direct | ScrollSource::Momentum | ScrollSource::EdgeReturn
                    ) && pos.max[1] > 0.0
                    {
                        let frac = (pos.offset[1] / pos.max[1]).clamp(0.0, 1.0);
                        md.scroll_fraction = frac;
                        if md.view_mode == ViewMode::Split && md.editor_scroll_max > 0.0 {
                            tx.scroll_to_y("md-editor-scroll", frac * md.editor_scroll_max);
                        }
                    }
                }
            })
            .child(content)
    }

    fn view_query_card(&self, shell: &AppShell, query: &str, t: &Tokens) -> El {
        let mut card = col()
            .w_full()
            .padding(12.0)
            .gap(6.0)
            .radius(t.radius)
            .fill(t.card)
            .border(1.0, t.accent_border)
            .child(theme::pill(
                t,
                format!("QUERY · {query}"),
                t.accent_soft,
                t.accent_text,
            ));

        let q = query.to_lowercase();
        if q == "events" {
            for ev in EventStore::new(&shell.settings.events_folder)
                .all(&shell.vault)
                .into_iter()
                .take(8)
            {
                let open_id = ev.id.clone();
                card = card.child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .child(
                            text(ev.date.to_string())
                                .font(theme::ts_mono(11.0))
                                .color(t.warning),
                        )
                        .child(text(ev.title).font(theme::ts_small()).color(t.text))
                        .on_press(move |s: &mut AppShell| {
                            s.event_bus.emit(AppEvent::RequestOpenNote(open_id.clone()));
                            s.process_events();
                        }),
                );
            }
        } else {
            let needle = if q == "todo" || q == "tasks" {
                "- [ ]"
            } else if let Some(s) = q.strip_prefix("search:") {
                s.trim()
            } else {
                query
            };
            let hits = shell.vault.search(needle);
            if hits.is_empty() {
                card = card.child(
                    text("No matching results.")
                        .font(theme::ts_small())
                        .color(t.text_faint),
                );
            } else {
                for hit in hits.into_iter().take(8) {
                    let open_id = hit.id.clone();
                    card = card.child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .cursor(Cursor::Pointer)
                            .child(icon(&theme::ICON_LINK, 11.0).color(t.accent_text))
                            .child(
                                text(hit.id.name().to_string())
                                    .font(theme::ts_small())
                                    .color(t.accent_text),
                            )
                            .on_press(move |s: &mut AppShell| {
                                s.event_bus.emit(AppEvent::RequestOpenNote(open_id.clone()));
                                s.process_events();
                            }),
                    );
                }
            }
        }
        card
    }

    fn view_inline_row(
        &self,
        shell: &AppShell,
        src: &str,
        size: f32,
        weight: f32,
        base_color: Color,
        t: &Tokens,
    ) -> El {
        let parts = parse_inline(src);
        let mut r = row().w_full().gap(4.0).center_y().flex_wrap();
        for part in parts {
            match part {
                Inline::Text(s) => {
                    r = r.child(
                        text(s.to_string())
                            .font(TextStyle::new(size, weight))
                            .color(base_color)
                            .wrap(),
                    );
                }
                Inline::Bold(s) => {
                    r = r.child(
                        text(s.to_string())
                            .font(TextStyle::new(size, 700.0))
                            .color(base_color)
                            .wrap(),
                    );
                }
                Inline::Italic(s) => {
                    r = r.child(
                        text(s.to_string())
                            .font(TextStyle::new(size, weight))
                            .color(t.text_dim)
                            .wrap(),
                    );
                }
                Inline::Strikethrough(s) => {
                    r = r.child(
                        text(s.to_string())
                            .font(TextStyle::new(size, weight))
                            .color(t.text_faint)
                            .wrap(),
                    );
                }
                Inline::Code(s) => {
                    r = r.child(
                        el().px(5.0).py(1.0).radius(4.0).fill(t.field).child(
                            text(s.to_string())
                                .font(theme::ts_mono((size - 1.5).max(10.5)))
                                .color(t.accent_text),
                        ),
                    );
                }
                Inline::Tag(tag) => {
                    r = r.child(theme::pill(
                        t,
                        format!("#{tag}"),
                        t.accent_soft,
                        t.accent_text,
                    ));
                }
                Inline::Url(url) => {
                    r = r.child(
                        text(url.to_string())
                            .font(TextStyle::new(size, weight))
                            .color(t.accent_text),
                    );
                }
                Inline::Link(wl) => {
                    let target_name = wl.target.clone();
                    let label = wl.display_text().to_string();
                    let resolved = shell.vault.resolve_link(&wl.target);
                    let fg = if resolved.is_some() {
                        t.accent_text
                    } else {
                        t.warning
                    };
                    r = r.child(
                        el().px(4.0)
                            .radius(4.0)
                            .fill(fg.alpha(0.12))
                            .cursor(Cursor::Pointer)
                            .child(text(label).font(TextStyle::new(size, 550.0)).color(fg))
                            .on_press(move |s: &mut AppShell| {
                                if let Some(id) = s.vault.resolve_link(&target_name).cloned() {
                                    s.event_bus.emit(AppEvent::RequestOpenNote(id));
                                    s.process_events();
                                } else if let Ok(id) = NoteId::new(&target_name) {
                                    let _ = s
                                        .vault
                                        .create(id.clone(), &format!("# {}\n\n", id.name()));
                                    s.index = LinkIndex::build(&s.vault);
                                    s.event_bus.emit(AppEvent::RequestOpenNote(id));
                                    s.process_events();
                                }
                            }),
                    );
                }
                Inline::Image { alt, url } => {
                    r = r.child(self.view_image(url, alt, None, t));
                }
            }
        }
        r
    }
}
