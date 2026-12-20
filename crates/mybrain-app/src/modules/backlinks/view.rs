//! Declarative Rune view for the Connections & Backlinks right panel.

use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use rune::{Cursor, El, ScrollSpec, TextStyle, col, el, icon, row, text};

use crate::modules::backlinks::BacklinksModule;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl BacklinksModule {
    pub(super) fn render_right_panel(&self, shell: &AppShell, t: &Tokens) -> El {
        let header = row()
            .w_full()
            .h(34.0)
            .px(12.0)
            .center_y()
            .child(
                text("CONNECTIONS")
                    .font(theme::ts_caption())
                    .color(t.text_faint)
                    .grow(1.0),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_CLOSE,
                    12.5,
                    22.0,
                    t.text_dim,
                    "Close panel (Ctrl+Shift+B)",
                )
                .on_press(|s: &mut AppShell| {
                    s.active_right_plugin = None;
                }),
            );

        let Some(active_id) = shell.active_note.as_ref() else {
            return col()
                .w_full()
                .h_full()
                .child(header)
                .child(
                    col().w_full().grow(1.0).center().padding(16.0).child(
                        text("Open a note to inspect incoming backlinks and outgoing links.")
                            .font(theme::ts_small())
                            .color(t.text_faint)
                            .wrap(),
                    ),
                );
        };

        let backlinks = shell.index.backlinks(active_id);
        let outgoing = shell.index.outgoing(active_id);

        let mut body = col()
            .key("backlinks-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(10.0)
            .pb(14.0)
            .gap(12.0)
            .scroll(ScrollSpec { stick_bottom: false });

        let mut inc_col = col().w_full().gap(6.0).child(theme::section_label(
            t,
            &format!("Incoming ({})", backlinks.len()),
        ));
        if backlinks.is_empty() {
            inc_col = inc_col.child(
                text("No notes link here yet.")
                    .font(theme::ts_small())
                    .color(t.text_faint),
            );
        } else {
            for bl in backlinks {
                let dot = shell
                    .get_note_color(&bl.source)
                    .unwrap_or_else(|| theme::note_kind_color(bl.source.as_str(), t));
                let target = bl.source.clone();
                let mut card = col()
                    .w_full()
                    .padding(10.0)
                    .gap(4.0)
                    .radius(t.radius_sm)
                    .fill(t.card)
                    .border(1.0, t.card_border)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .center_y()
                            .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
                            .child(
                                text(bl.source.name().to_string())
                                    .font(theme::ts_body_bold())
                                    .color(t.accent_text)
                                    .grow(1.0)
                                    .truncate(),
                            ),
                    );
                if !bl.context.trim().is_empty() {
                    card = card.child(
                        text(bl.context.trim().to_string())
                            .font(TextStyle::new(11.0, 400.0))
                            .color(t.text_dim)
                            .wrap(),
                    );
                }
                inc_col = inc_col.child(card.on_press(move |s: &mut AppShell| {
                    s.event_bus.emit(AppEvent::RequestOpenNote(target.clone()));
                    s.process_events();
                }));
            }
        }
        body = body.child(inc_col);

        let mut out_col = col().w_full().gap(6.0).child(theme::section_label(
            t,
            &format!("Outgoing ({})", outgoing.len()),
        ));
        if outgoing.is_empty() {
            out_col = out_col.child(
                text("No outgoing [[wiki-links]].")
                    .font(theme::ts_small())
                    .color(t.text_faint),
            );
        } else {
            for out_link in outgoing {
                if let Some(ref resolved) = out_link.resolved {
                    let target = resolved.clone();
                    out_col = out_col.child(
                        row()
                            .w_full()
                            .px(10.0)
                            .h(30.0)
                            .gap(6.0)
                            .center_y()
                            .radius(t.radius_sm)
                            .fill(t.card)
                            .border(1.0, t.card_border)
                            .hover(t.hover)
                            .cursor(Cursor::Pointer)
                            .child(icon(&theme::ICON_LINK, 12.0).color(t.accent_text))
                            .child(
                                text(resolved.name().to_string())
                                    .font(theme::ts_body())
                                    .color(t.text)
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .on_press(move |s: &mut AppShell| {
                                s.event_bus.emit(AppEvent::RequestOpenNote(target.clone()));
                                s.process_events();
                            }),
                    );
                } else {
                    let missing_name = out_link.link.target.clone();
                    let create_name = missing_name.clone();
                    out_col = out_col.child(
                        row()
                            .w_full()
                            .px(10.0)
                            .h(30.0)
                            .gap(6.0)
                            .center_y()
                            .radius(t.radius_sm)
                            .fill(t.card)
                            .border(1.0, t.warning.alpha(0.35))
                            .child(
                                text(missing_name)
                                    .font(theme::ts_body())
                                    .color(t.warning)
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .child(
                                theme::pill(t, "+ Create", t.accent_soft, t.accent_text)
                                    .cursor(Cursor::Pointer)
                                    .on_press(move |s: &mut AppShell| {
                                        if let Ok(id) = NoteId::new(&create_name) {
                                            let _ = s.vault.create(
                                                id.clone(),
                                                &format!("# {}\n\n", id.name()),
                                            );
                                            s.index =
                                                mybrain_core::index::LinkIndex::build(&s.vault);
                                            s.event_bus.emit(AppEvent::RequestOpenNote(id));
                                            s.process_events();
                                        }
                                    }),
                            ),
                    );
                }
            }
        }
        body = body.child(out_col);

        col().w_full().h_full().min_h(0.0).child(header).child(body)
    }
}
