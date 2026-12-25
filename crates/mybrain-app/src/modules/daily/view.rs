//! Declarative Rune calendar view for the Daily Notes module.

use chrono::{Datelike, NaiveDate};
use mybrain_core::daily::{DailyNotes, today};
use mybrain_core::events::EventStore;
use rune::{Cursor, El, GridTrack, ScrollSpec, TextStyle, col, el, row, text};

use crate::modules::daily::DailyModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl DailyModule {
    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let now = today();
        let daily = DailyNotes {
            folder: shell.settings.daily_folder.clone(),
            ..Default::default()
        };
        let existing_dates = daily.existing_dates(&shell.vault);
        let event_store = EventStore::new(&shell.settings.events_folder);

        let month_label = self.view_date.format("%B %Y").to_string();

        let header = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(text(month_label).font(theme::ts_heading()).color(t.text).grow(1.0))
            .child(
                theme::secondary_button(t, "← Prev")
                    .on_press(sdk::on_module::<Self>(|m| m.step_month(-1))),
            )
            .child(
                theme::secondary_button(t, "Today").on_press(sdk::on_module::<Self>(|m| {
                    let d = today();
                    m.selected_date = d;
                    m.view_date = NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d);
                })),
            )
            .child(
                theme::secondary_button(t, "Next →")
                    .on_press(sdk::on_module::<Self>(|m| m.step_month(1))),
            )
            .child(
                theme::primary_button(t, "Open Today's Note →").on_press(|s: &mut AppShell| {
                    let d = today();
                    if let Some(m) = s.module_mut::<Self>() {
                        m.selected_date = d;
                    }
                    DailyModule::open_date_note(s, d);
                }),
            );

        let cols = [GridTrack::new(0.0, 1.0); 7];
        let mut weekday_row = row().w_full().gap(6.0).grid_columns(&cols);
        for (i, wd) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            .iter()
            .enumerate()
        {
            weekday_row = weekday_row.child(
                row().grid_place(i, 1, 0, 1).px(6.0).pb(4.0).child(
                    text(*wd).font(theme::ts_caption()).color(t.text_faint),
                ),
            );
        }

        let first = NaiveDate::from_ymd_opt(self.view_date.year(), self.view_date.month(), 1)
            .unwrap_or(self.view_date);
        let leading = first.weekday().num_days_from_monday() as usize;
        let next_month_first = if first.month() == 12 {
            NaiveDate::from_ymd_opt(first.year() + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1)
        }
        .unwrap_or(first);
        let days_in_month = (next_month_first - first).num_days().max(28) as usize;
        let total_cells = (leading + days_in_month).div_ceil(7) * 7;

        let mut grid = col().w_full().gap(6.0);
        for week in 0..(total_cells / 7) {
            let mut week_row = row().w_full().gap(6.0).grid_columns(&cols);
            for dow in 0..7 {
                let cell_idx = week * 7 + dow;
                if cell_idx < leading || cell_idx >= leading + days_in_month {
                    week_row = week_row.child(
                        el().grid_place(dow, 1, 0, 1)
                            .h(78.0)
                            .radius(t.radius_sm)
                            .fill(t.dock.alpha(0.45)),
                    );
                } else {
                    let day_num = (cell_idx - leading + 1) as u32;
                    let date = NaiveDate::from_ymd_opt(first.year(), first.month(), day_num)
                        .unwrap_or(first);
                    let is_today = date == now;
                    let is_sel = date == self.selected_date;
                    let has_note = existing_dates.contains(&date);
                    let day_events = event_store.on(&shell.vault, date);

                    let mut cell = col()
                        .key(format!("cal-{date}"))
                        .grid_place(dow, 1, 0, 1)
                        .h(78.0)
                        .padding(8.0)
                        .gap(4.0)
                        .radius(t.radius_sm)
                        .fill(if is_sel { t.accent_soft } else { t.card })
                        .border(
                            if is_today || is_sel { 1.5 } else { 1.0 },
                            if is_today {
                                t.accent
                            } else if is_sel {
                                t.accent_border
                            } else {
                                t.card_border
                            },
                        )
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .child(
                                    text(day_num.to_string())
                                        .font(TextStyle::new(
                                            12.5,
                                            if is_today { 700.0 } else { 500.0 },
                                        ))
                                        .color(if is_today { t.accent_text } else { t.text })
                                        .grow(1.0),
                                )
                                .children(has_note.then(|| {
                                    el().size(6.0, 6.0).radius(3.0).fill(t.accent)
                                })),
                        );

                    for ev in day_events.iter().take(2) {
                        cell = cell.child(
                            row()
                                .w_full()
                                .gap(4.0)
                                .center_y()
                                .child(el().size(5.0, 5.0).radius(2.5).fill(t.warning))
                                .child(
                                    text(ev.title.clone())
                                        .font(TextStyle::new(10.0, 450.0))
                                        .color(t.text_dim)
                                        .grow(1.0)
                                        .truncate(),
                                ),
                        );
                    }

                    week_row = week_row.child(cell.on_press(sdk::on_module::<Self>(move |m| {
                        m.selected_date = date;
                    })));
                }
            }
            grid = grid.child(week_row);
        }

        let sel_date = self.selected_date;
        let sel_events = event_store.on(&shell.vault, sel_date);
        let sel_id = daily.id_for(sel_date);
        let sel_exists = shell.vault.contains(&sel_id);

        let mut detail = col()
            .w_full()
            .padding(16.0)
            .gap(10.0)
            .radius(t.radius)
            .fill(t.card)
            .border(1.0, t.card_border)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        text(sel_date.format("%A, %B %d, %Y").to_string())
                            .font(theme::ts_title())
                            .color(t.text)
                            .grow(1.0),
                    )
                    .child(
                        theme::secondary_button(t, "+ Add Event").on_press(
                            move |s: &mut AppShell| {
                                s.event_bus
                                    .emit(mybrain_core::events_bus::AppEvent::OpenModal(format!(
                                        "events:new:{sel_date}"
                                    )));
                                s.process_events();
                            },
                        ),
                    )
                    .child(
                        theme::primary_button(
                            t,
                            if sel_exists {
                                "Open Daily Note"
                            } else {
                                "Create Daily Note"
                            },
                        )
                        .on_press(move |s: &mut AppShell| {
                            DailyModule::open_date_note(s, sel_date);
                        }),
                    ),
            );

        if sel_events.is_empty() {
            detail = detail.child(
                text("No scheduled events for this day.")
                    .font(theme::ts_small())
                    .color(t.text_faint),
            );
        } else {
            for ev in sel_events {
                detail = detail.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .child(theme::pill(
                            t,
                            ev.time_label(),
                            t.warning.alpha(0.2),
                            t.warning,
                        ))
                        .child(
                            text(ev.title)
                                .font(theme::ts_body())
                                .color(t.text)
                                .grow(1.0)
                                .truncate(),
                        )
                        .children(ev.location.map(|l| {
                            text(l).font(theme::ts_small()).color(t.text_dim)
                        })),
                );
            }
        }

        col()
            .key("daily-scroll")
            .w_full()
            .h_full()
            .min_h(0.0)
            .padding(24.0)
            .items_center()
            .scroll(ScrollSpec { stick_bottom: false })
            .child(
                col()
                    .w_full()
                    .max_w(900.0)
                    .gap(12.0)
                    .child(header)
                    .child(weekday_row)
                    .child(grid)
                    .child(detail),
            )
    }
}
