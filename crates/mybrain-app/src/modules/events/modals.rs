//! Create / Edit Event modal overlay for the Events Agenda module.

use mybrain_core::events::EventStore;
use rune::{El, col, el, row, text, text_input};

use crate::modules::events::EventsModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl EventsModule {
    pub(super) fn render_modal(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        if !self.show_editor_modal {
            return None;
        }

        let is_edit = self.editing_event.is_some();
        let header = row()
            .w_full()
            .center_y()
            .child(
                text(if is_edit { "Edit Event" } else { "New Event" })
                    .font(theme::ts_heading())
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close")
                    .on_press(sdk::on_module::<Self>(|m| {
                        m.show_editor_modal = false;
                        m.editing_event = None;
                    })),
            );

        let field = |label: &'static str, input: El| {
            col()
                .w_full()
                .gap(4.0)
                .child(text(label).font(theme::ts_small()).color(t.text_dim))
                .child(
                    el().w_full()
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .border(1.0, t.field_border)
                        .child(input),
                )
        };

        let title_in = field(
            "Title *",
            text_input(&self.form_title, theme::ts_body())
                .key("ev-form-title")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("Team standup, Dentist…", t.text_faint)
                .label("Event title")
                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.form_title)),
        );

        let date_in = field(
            "Date (YYYY-MM-DD) *",
            text_input(&self.form_date, theme::ts_body())
                .key("ev-form-date")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("2026-12-25", t.text_faint)
                .label("Event date")
                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.form_date)),
        );

        let times_row = row()
            .w_full()
            .gap(10.0)
            .child(
                col().grow(1.0).child(field(
                    "Start (HH:MM)",
                    text_input(&self.form_start, theme::ts_body())
                        .key("ev-form-start")
                        .single_line()
                        .w_full()
                        .color(t.text)
                        .placeholder("14:00", t.text_faint)
                        .label("Start time")
                        .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.form_start)),
                )),
            )
            .child(
                col().grow(1.0).child(field(
                    "End (HH:MM)",
                    text_input(&self.form_end, theme::ts_body())
                        .key("ev-form-end")
                        .single_line()
                        .w_full()
                        .color(t.text)
                        .placeholder("15:00", t.text_faint)
                        .label("End time")
                        .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.form_end)),
                )),
            );

        let location_in = field(
            "Location",
            text_input(&self.form_location, theme::ts_body())
                .key("ev-form-location")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("Room, address, or video link", t.text_faint)
                .label("Event location")
                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.form_location)),
        );

        let recurrence_in = field(
            "Repeat (daily / weekly / monthly / yearly / RRULE)",
            text_input(&self.form_recurrence, theme::ts_body())
                .key("ev-form-recurrence")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("Optional", t.text_faint)
                .label("Event recurrence")
                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.form_recurrence)),
        );

        let desc_in = col()
            .w_full()
            .gap(4.0)
            .child(text("Description").font(theme::ts_small()).color(t.text_dim))
            .child(
                el().w_full()
                    .min_h(72.0)
                    .padding(10.0)
                    .radius(t.radius_sm)
                    .fill(t.field)
                    .border(1.0, t.field_border)
                    .child(
                        text_input(&self.form_description, theme::ts_body())
                            .key("ev-form-desc")
                            .return_inserts_newline(true)
                            .w_full()
                            .min_h(56.0)
                            .color(t.text)
                            .placeholder("Notes or agenda…", t.text_faint)
                            .label("Event description")
                            .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.form_description)),
                    ),
            );

        let mut body = col()
            .w_full()
            .gap(10.0)
            .child(header)
            .child(title_in)
            .child(date_in)
            .child(times_row)
            .child(location_in)
            .child(recurrence_in)
            .child(desc_in);

        if let Some(ref err) = self.form_error {
            body = body.child(
                text(err.clone())
                    .font(theme::ts_small())
                    .color(t.danger)
                    .wrap(),
            );
        }

        let actions = row()
            .w_full()
            .justify_end()
            .gap(8.0)
            .child(
                theme::secondary_button(t, "Cancel").on_press(sdk::on_module::<Self>(|m| {
                    m.show_editor_modal = false;
                    m.editing_event = None;
                })),
            )
            .child(
                theme::primary_button(t, if is_edit { "Save Changes" } else { "Create Event" })
                    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                        let draft = match m.build_draft_from_form() {
                            Ok(d) => d,
                            Err(msg) => {
                                m.form_error = Some(msg);
                                return;
                            }
                        };
                        let store = EventStore::new(&ctx.settings.events_folder);
                        let res = if let Some(ref existing) = m.editing_event {
                            store.update(ctx.vault, existing, &draft).map(|_| ())
                        } else {
                            store.create(ctx.vault, &draft).map(|_| ())
                        };
                        match res {
                            Ok(()) => {
                                ctx.rebuild_index();
                                ctx.toast(if m.editing_event.is_some() {
                                    "Event updated"
                                } else {
                                    "Event created"
                                });
                                m.show_editor_modal = false;
                                m.editing_event = None;
                                m.form_error = None;
                            }
                            Err(e) => m.form_error = Some(e.to_string()),
                        }
                    })),
            );

        body = body.child(actions);

        Some(theme::modal_overlay(
            "event-editor-modal",
            480.0,
            t,
            body,
            sdk::on_module::<Self>(|m| {
                m.show_editor_modal = false;
                m.editing_event = None;
            }),
        ))
    }
}
