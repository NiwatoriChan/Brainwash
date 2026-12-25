//! Declarative Rune view for the Events Agenda workspace.

use mybrain_core::daily::today;
use mybrain_core::events::EventStore;
use mybrain_core::events_bus::AppEvent;
use rune::{Cursor, El, ScrollSpec, TextStyle, col, icon, row, text, text_input};

use crate::modules::events::{EventFilter, EventsModule};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl EventsModule {
    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let store = EventStore::new(&shell.settings.events_folder);
        let all_events = store.all(&shell.vault);
        let current_day = today();
        let q = self.search_query.text.trim().to_lowercase();

        let events: Vec<_> = all_events
            .iter()
            .filter(|ev| match self.filter {
                EventFilter::All => true,
                EventFilter::Today => ev.date == current_day,
                EventFilter::Upcoming => ev.date >= current_day,
                EventFilter::Past => ev.date < current_day,
            })
            .filter(|ev| {
                q.is_empty()
                    || ev.title.to_lowercase().contains(&q)
                    || ev
                        .location
                        .as_deref()
                        .is_some_and(|l| l.to_lowercase().contains(&q))
                    || ev
                        .description
                        .as_deref()
                        .is_some_and(|d| d.to_lowercase().contains(&q))
            })
            .cloned()
            .collect();

        let header = row()
            .w_full()
            .pb(6.0)
            .gap(8.0)
            .center_y()
            .flex_wrap()
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(text("Events & Agenda").font(theme::ts_heading()).color(t.text))
                    .child(
                        text(format!(
                            "{} of {} events",
                            events.len(),
                            all_events.len()
                        ))
                        .font(theme::ts_small())
                        .color(t.text_dim),
                    ),
            )
            .child(
                theme::primary_button(t, "+ New Event").on_press(sdk::on_module::<Self>(|m| {
                    m.open_new_event(today());
                })),
            )
            .child(
                theme::secondary_button(t, "Sync Google").on_press(|s: &mut AppShell| {
                    s.event_bus
                        .emit(AppEvent::OpenModal("google_sync:sync_calendar".into()));
                    s.process_events();
                }),
            )
            .child(
                theme::secondary_button(t, "Calendar →").on_press(|s: &mut AppShell| {
                    s.event_bus
                        .emit(AppEvent::ActivatePlugin("core.daily".into()));
                    s.process_events();
                }),
            );

        let mut filters_row = row().w_full().gap(6.0).center_y().flex_wrap();
        for mode in [
            EventFilter::All,
            EventFilter::Upcoming,
            EventFilter::Today,
            EventFilter::Past,
        ] {
            let active = self.filter == mode;
            filters_row = filters_row.child(
                theme::pill(
                    t,
                    mode.label(),
                    if active { t.accent.alpha(0.24) } else { t.field },
                    if active { t.accent_text } else { t.text_dim },
                )
                .cursor(Cursor::Pointer)
                .on_press(sdk::on_module::<Self>(move |m| m.filter = mode)),
            );
        }

        let search_bar = row()
            .w_full()
            .h(32.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(t.radius_sm)
            .fill(t.field)
            .border(1.0, t.field_border)
            .child(icon(&theme::ICON_SEARCH, 13.0).color(t.text_faint))
            .child(
                text_input(&self.search_query, theme::ts_body())
                    .key("events-search")
                    .single_line()
                    .grow(1.0)
                    .color(t.text)
                    .placeholder("Search events, locations, descriptions…", t.text_faint)
                    .label("Search events")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.search_query)),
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
                    .child(
                        text(if all_events.is_empty() {
                            "No events yet"
                        } else {
                            "No matching events"
                        })
                        .font(theme::ts_title())
                        .color(t.text),
                    )
                    .child(
                        text("Click '+ New Event' above, add a ```event fenced block to any note, or sync with Google Calendar.")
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
                let is_synced = ev.is_synced();
                let date_str = ev.date.format("%a, %b %d, %Y").to_string();
                let ev_date = ev.date;
                let open_id = note_id.clone();
                let ev_for_edit = ev.clone();
                let ev_for_del = ev.clone();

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

                if let Some(ref rec) = ev.recurrence {
                    meta = meta.child(theme::pill(
                        t,
                        format!("↻ {rec}"),
                        t.field,
                        t.text_dim,
                    ));
                }

                if is_synced {
                    meta = meta.child(theme::pill(
                        t,
                        "Google Synced",
                        t.success.alpha(0.18),
                        t.success,
                    ));
                }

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
                            .gap(6.0)
                            .child(
                                text(ev.title)
                                    .font(TextStyle::new(14.5, 600.0))
                                    .color(if is_past { t.text_dim } else { t.text })
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .child(
                                theme::ghost_button(t, "Edit", t.text_dim).on_press(
                                    sdk::on_module::<Self>(move |m| {
                                        m.open_edit_event(ev_for_edit.clone());
                                    }),
                                ),
                            )
                            .child(
                                theme::ghost_button(t, "Open Note →", t.accent_text).on_press(
                                    move |s: &mut AppShell| {
                                        s.event_bus
                                            .emit(AppEvent::RequestOpenNote(open_id.clone()));
                                        s.process_events();
                                    },
                                ),
                            )
                            .child(
                                theme::icon_button(
                                    t,
                                    &theme::ICON_TRASH,
                                    12.0,
                                    24.0,
                                    t.danger,
                                    "Delete event",
                                )
                                .on_press(sdk::on_module_ctx::<Self>(
                                    move |_m, ctx| {
                                        let store = EventStore::new(&ctx.settings.events_folder);
                                        if store.delete(ctx.vault, &ev_for_del).is_ok() {
                                            ctx.rebuild_index();
                                            ctx.toast("Event deleted");
                                        }
                                    },
                                )),
                            ),
                    )
                    .child(meta);

                if let Some(desc) = ev
                    .description
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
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
                    .child(filters_row)
                    .child(search_bar)
                    .child(list),
            )
    }
}
