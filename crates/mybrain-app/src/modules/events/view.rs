//! Declarative Rune view for the Events Agenda workspace.

use mybrain_core::daily::today;
use mybrain_core::events::EventStore;
use mybrain_core::events_bus::AppEvent;
use rune::{Cursor, El, ScrollSpec, TextStyle, col, row, text};

use crate::modules::events::EventsModule;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl EventsModule {
    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let store = EventStore::new(&shell.settings.events_folder);
        let events = store.all(&shell.vault);
        let current_day = today();

        let header = row()
            .w_full()
            .pb(12.0)
            .center_y()
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(text("Events & Agenda").font(theme::ts_heading()).color(t.text))
                    .child(
                        text(format!("{} scheduled events across vault", events.len()))
                            .font(theme::ts_small())
                            .color(t.text_dim),
                    ),
            )
            .child(
                theme::secondary_button(t, "Calendar View →").on_press(|s: &mut AppShell| {
                    s.event_bus
                        .emit(AppEvent::ActivatePlugin("core.daily".into()));
                    s.process_events();
                }),
            );

        let mut list = col().w_full().gap(10.0).max_w(theme::READABLE_WIDTH);
        if events.is_empty() {
            list = list.child(
                col()
                    .w_full()
                    .padding(24.0)
                    .gap(6.0)
                    .radius(t.radius)
                    .fill(t.card)
                    .border(1.0, t.card_border)
                    .child(text("No events yet").font(theme::ts_title()).color(t.text))
                    .child(
                        text("Add frontmatter (`type: event`, `date: YYYY-MM-DD`) or a ```event fenced block to any note.")
                            .font(theme::ts_body())
                            .color(t.text_dim)
                            .wrap(),
                    ),
            );
        } else {
            for ev in events {
                let note_id = ev.id.clone();
                let is_today = ev.date == current_day;
                let is_past = ev.date < current_day;
                let date_str = ev.date.format("%a, %b %d, %Y").to_string();
                let ev_date = ev.date;
                let open_id = note_id.clone();

                let mut meta = row().gap(8.0).center_y().flex_wrap();
                meta = meta.child(
                    theme::pill(
                        t,
                        date_str,
                        if is_today {
                            t.accent.alpha(0.24)
                        } else {
                            t.field
                        },
                        if is_today {
                            t.accent_text
                        } else {
                            t.text_dim
                        },
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppShell| {
                        s.event_bus.emit(AppEvent::RequestOpenDaily(ev_date));
                        s.process_events();
                    }),
                );

                meta = meta.child(theme::pill(
                    t,
                    ev.time_label(),
                    t.warning.alpha(0.18),
                    t.warning,
                ));

                if let Some(loc) = ev.location {
                    meta = meta.child(theme::pill(t, format!("📍 {loc}"), t.field, t.text_dim));
                }

                let mut card = col()
                    .w_full()
                    .padding(14.0)
                    .gap(6.0)
                    .radius(t.radius)
                    .fill(t.card)
                    .border(
                        1.0,
                        if is_today {
                            t.accent_border
                        } else {
                            t.card_border
                        },
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(
                                text(ev.title)
                                    .font(TextStyle::new(14.5, 600.0))
                                    .color(if is_past { t.text_dim } else { t.text })
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .child(
                                theme::ghost_button(t, "Open Note →", t.accent_text).on_press(
                                    move |s: &mut AppShell| {
                                        s.event_bus.emit(AppEvent::RequestOpenNote(open_id.clone()));
                                        s.process_events();
                                    },
                                ),
                            ),
                    )
                    .child(meta);

                if let Some(desc) = ev.description.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    card = card.child(
                        text(desc.to_string())
                            .font(theme::ts_body())
                            .color(t.text_dim)
                            .wrap(),
                    );
                }

                card = card.child(
                    text(format!("in [[{}]]", note_id.as_str()))
                        .font(theme::ts_small())
                        .color(t.text_faint),
                );

                list = list.child(card);
            }
        }

        col()
            .key("events-scroll")
            .w_full()
            .h_full()
            .min_h(0.0)
            .padding(24.0)
            .items_center()
            .scroll(ScrollSpec { stick_bottom: false })
            .child(
                col()
                    .w_full()
                    .max_w(theme::READABLE_WIDTH)
                    .gap(12.0)
                    .child(header)
                    .child(list),
            )
    }
}
