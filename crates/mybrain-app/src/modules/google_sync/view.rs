//! Declarative Rune views for the Google Sync workspace and Settings card.

use mybrain_core::google_sync::GoogleSyncConfig;
use rune::{Cursor, El, ScrollSpec, TextEdit, col, el, row, text, text_input};

use crate::modules::google_sync::{GoogleSyncModule, ID};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl GoogleSyncModule {
    fn current_cfg(shell: &AppShell) -> GoogleSyncConfig {
        shell
            .settings
            .plugin_configs
            .get(ID)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    pub(super) fn render_settings_panel(&self, shell: &AppShell, t: &Tokens) -> El {
        let cfg = Self::current_cfg(shell);
        let status_label = if cfg.has_access_token() {
            "Connected"
        } else {
            "Offline / Token not set"
        };
        let status_color = if cfg.has_access_token() {
            t.success
        } else {
            t.text_dim
        };

        col()
            .w_full()
            .pt(8.0)
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(theme::pill(
                        t,
                        status_label,
                        status_color.alpha(0.18),
                        status_color,
                    ))
                    .child(theme::pill(
                        t,
                        cfg.keep_mode.label(),
                        t.field,
                        t.text_dim,
                    ))
                    .child(el().grow(1.0))
                    .child(
                        theme::secondary_button(t, "Open Dashboard").on_press(
                            |s: &mut AppShell| {
                                s.show_settings_dialog = false;
                                s.event_bus
                                    .emit(mybrain_core::events_bus::AppEvent::ActivatePlugin(
                                        ID.into(),
                                    ));
                                s.process_events();
                            },
                        ),
                    ),
            )
            .child(
                text(format!(
                    "Calendar: {} · Last sync: {} | Keep last sync: {}",
                    cfg.calendar_id,
                    cfg.last_calendar_sync.as_deref().unwrap_or("never"),
                    cfg.last_keep_sync.as_deref().unwrap_or("never"),
                ))
                .font(theme::ts_small())
                .color(t.text_faint)
                .wrap(),
            )
    }

    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let cfg = Self::current_cfg(shell);

        let card = |children: Vec<El>| {
            let mut c = col()
                .w_full()
                .padding(16.0)
                .gap(10.0)
                .radius(t.radius)
                .fill(t.card)
                .border(1.0, t.card_border);
            for ch in children {
                c = c.child(ch);
            }
            c
        };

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

        let header = row()
            .w_full()
            .gap(8.0)
            .center_y()
            .flex_wrap()
            .child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(text("Google Sync").font(theme::ts_heading()).color(t.text))
                    .child(
                        text("Sync Events with Google Calendar & Quick Notes with Google Keep.")
                            .font(theme::ts_small())
                            .color(t.text_dim),
                    ),
            )
            .child(
                theme::secondary_button(t, "Sync Keep").on_press(sdk::on_module_ctx::<Self>(
                    |m, ctx| m.action_sync_keep(ctx),
                )),
            )
            .child(
                theme::primary_button(t, "Sync Calendar").on_press(sdk::on_module_ctx::<Self>(
                    |m, ctx| m.action_sync_calendar(ctx),
                )),
            );

        let status_banner = self.last_message.as_ref().map(|msg| {
            let color = if self.last_is_error {
                t.danger
            } else {
                t.success
            };
            el().w_full()
                .px(12.0)
                .py(8.0)
                .radius(t.radius_sm)
                .fill(color.alpha(0.14))
                .border(1.0, color.alpha(0.35))
                .child(text(msg.clone()).font(theme::ts_small()).color(color).wrap())
        });

        // --- Card 1: Google OAuth 2.0 Credentials ---
        let mut oauth_children = vec![
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("Google Account & OAuth 2.0")
                        .font(theme::ts_title())
                        .color(t.text)
                        .grow(1.0),
                )
                .child(theme::pill(
                    t,
                    if cfg.has_access_token() {
                        "Token Configured"
                    } else {
                        "Not Connected"
                    },
                    if cfg.has_access_token() {
                        t.success.alpha(0.18)
                    } else {
                        t.field
                    },
                    if cfg.has_access_token() {
                        t.success
                    } else {
                        t.text_dim
                    },
                )),
            field(
                "OAuth 2.0 Client ID",
                text_input(&self.client_id, theme::ts_mono(11.5))
                    .key("gsync-client-id")
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .placeholder("xxxx.apps.googleusercontent.com", t.text_faint)
                    .label("Google Client ID")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.client_id)),
            ),
            field(
                "OAuth 2.0 Client Secret",
                text_input(&self.client_secret, theme::ts_mono(11.5))
                    .key("gsync-client-secret")
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .placeholder("GOCSPX-…", t.text_faint)
                    .label("Google Client Secret")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.client_secret)),
            ),
            field(
                "Access Token (Bearer)",
                text_input(&self.access_token, theme::ts_mono(11.5))
                    .key("gsync-access-token")
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .placeholder("ya29.…", t.text_faint)
                    .label("Google Access Token")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.access_token)),
            ),
            field(
                "Refresh Token",
                text_input(&self.refresh_token, theme::ts_mono(11.5))
                    .key("gsync-refresh-token")
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .placeholder("1//0g…", t.text_faint)
                    .label("Google Refresh Token")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.refresh_token)),
            ),
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(
                    theme::primary_button(t, "Save Credentials").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| {
                            m.save_edits_to_config(ctx);
                            m.last_message = Some("Google Sync credentials saved.".into());
                            m.last_is_error = false;
                            ctx.toast("Saved Google Sync settings");
                        }),
                    ),
                )
                .child(
                    theme::secondary_button(t, "Generate Auth URL").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_generate_auth_url(ctx)),
                    ),
                )
                .child(
                    theme::secondary_button(t, "Refresh Token").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_refresh_token(ctx)),
                    ),
                ),
        ];

        if let Some(ref url) = self.generated_auth_url {
            oauth_children.push(
                col()
                    .w_full()
                    .gap(6.0)
                    .padding(10.0)
                    .radius(t.radius_sm)
                    .fill(t.field)
                    .child(
                        text("Authorization URL (open in browser):")
                            .font(theme::ts_small())
                            .color(t.text_dim),
                    )
                    .child(
                        text(url.clone())
                            .font(theme::ts_mono(10.5))
                            .color(t.accent_text)
                            .wrap(),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(
                                el().grow(1.0)
                                    .h(30.0)
                                    .px(8.0)
                                    .center_y()
                                    .radius(t.radius_sm)
                                    .fill(t.card)
                                    .border(1.0, t.field_border)
                                    .child(
                                        text_input(&self.auth_code, theme::ts_mono(11.0))
                                            .key("gsync-auth-code")
                                            .single_line()
                                            .w_full()
                                            .color(t.text)
                                            .placeholder("Paste ?code= here…", t.text_faint)
                                            .label("OAuth authorization code")
                                            .on_edit_opt(sdk::bind_text_edit::<Self>(|m| {
                                                &mut m.auth_code
                                            })),
                                    ),
                            )
                            .child(
                                theme::primary_button(t, "Exchange Code").on_press(
                                    sdk::on_module_ctx::<Self>(|m, ctx| {
                                        m.action_exchange_code(ctx)
                                    }),
                                ),
                            ),
                    ),
            );
        }

        // --- Card 2: Google Calendar Sync + Offline .ics ---
        let mut cal_children = vec![
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("Google Calendar (Events)")
                        .font(theme::ts_title())
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    text(format!(
                        "Last: {}",
                        cfg.last_calendar_sync.as_deref().unwrap_or("never")
                    ))
                    .font(theme::ts_small())
                    .color(t.text_faint),
                ),
            field(
                "Target Calendar ID",
                text_input(&self.calendar_id, theme::ts_mono(11.5))
                    .key("gsync-calendar-id")
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .placeholder("primary", t.text_faint)
                    .label("Google Calendar ID")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.calendar_id)),
            ),
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(
                    theme::secondary_button(t, "Fetch Calendars").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_fetch_calendars(ctx)),
                    ),
                )
                .child(
                    theme::primary_button(t, "Sync Calendar Now").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_sync_calendar(ctx)),
                    ),
                )
                .child(
                    theme::secondary_button(
                        t,
                        format!("Conflict: {}", cfg.conflict_strategy.label()),
                    )
                    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                        let mut c = m.save_edits_to_config(ctx);
                        c.conflict_strategy = c.conflict_strategy.next();
                        ctx.set_config(ID, &c);
                    })),
                ),
        ];

        if !self.calendars.is_empty() {
            let mut pills = row().w_full().gap(6.0).flex_wrap();
            for cal in &self.calendars {
                let cid = cal.id.clone();
                let active = self.calendar_id.text.trim() == cid;
                let label = if cal.primary {
                    format!("{} (primary)", cal.summary)
                } else {
                    cal.summary.clone()
                };
                pills = pills.child(
                    theme::pill(
                        t,
                        label,
                        if active { t.accent.alpha(0.24) } else { t.field },
                        if active { t.accent_text } else { t.text_dim },
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(sdk::on_module_ctx::<Self>(move |m, ctx| {
                        m.calendar_id = TextEdit::new(cid.clone());
                        m.save_edits_to_config(ctx);
                    })),
                );
            }
            cal_children.push(pills);
        }

        cal_children.push(field(
            "Offline iCalendar (.ics) File Path",
            text_input(&self.ics_path, theme::ts_mono(11.5))
                .key("gsync-ics-path")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("/path/to/calendar.ics", t.text_faint)
                .label("iCalendar file path")
                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.ics_path)),
        ));
        cal_children.push(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    theme::secondary_button(t, "Import .ics").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_import_ics(ctx)),
                    ),
                )
                .child(
                    theme::secondary_button(t, "Export .ics").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_export_ics(ctx)),
                    ),
                ),
        );

        // --- Card 3: Google Keep Sync + Offline Takeout JSON ---
        let keep_card = card(vec![
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("Google Keep (Quick Notes)")
                        .font(theme::ts_title())
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    theme::secondary_button(t, cfg.keep_mode.label()).on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| {
                            let mut c = m.save_edits_to_config(ctx);
                            c.keep_mode = c.keep_mode.toggle();
                            ctx.set_config(ID, &c);
                        }),
                    ),
                ),
            text("Personal Gmail accounts should use Takeout JSON mode (Google's Keep REST API v1 requires Google Workspace Enterprise). Checklists, colors, pins, archives, and labels are all preserved.")
                .font(theme::ts_small())
                .color(t.text_dim)
                .wrap(),
            field(
                "Google Takeout Keep Folder or JSON Path",
                text_input(&self.takeout_path, theme::ts_mono(11.5))
                    .key("gsync-takeout-path")
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .placeholder("/path/to/Takeout/Keep", t.text_faint)
                    .label("Google Takeout Keep path")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.takeout_path)),
            ),
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(
                    theme::primary_button(t, "Sync Keep Now").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_sync_keep(ctx)),
                    ),
                )
                .child(
                    theme::secondary_button(t, "Import Takeout JSON").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_import_takeout(ctx)),
                    ),
                )
                .child(
                    theme::secondary_button(t, "Export Keep JSON").on_press(
                        sdk::on_module_ctx::<Self>(|m, ctx| m.action_export_takeout(ctx)),
                    ),
                ),
        ]);

        // --- Card 4: Recent Sync Log ---
        let mut log_col = col().w_full().gap(4.0);
        if cfg.sync_log.is_empty() {
            log_col = log_col.child(
                text("No sync activity recorded yet.")
                    .font(theme::ts_small())
                    .color(t.text_faint),
            );
        } else {
            for entry in cfg.sync_log.iter().take(10) {
                log_col = log_col.child(
                    text(entry.clone())
                        .font(theme::ts_mono(10.5))
                        .color(t.text_dim)
                        .wrap(),
                );
            }
        }
        let log_card = card(vec![
            text("Sync Activity Log").font(theme::ts_title()).color(t.text),
            log_col,
        ]);

        let mut stack = col()
            .w_full()
            .max_w(theme::READABLE_WIDTH)
            .gap(14.0)
            .child(header);
        if let Some(banner) = status_banner {
            stack = stack.child(banner);
        }
        stack = stack
            .child(card(oauth_children))
            .child(card(cal_children))
            .child(keep_card)
            .child(log_card);

        col()
            .key("google-sync-scroll")
            .w_full()
            .h_full()
            .min_h(0.0)
            .padding(24.0)
            .items_center()
            .scroll(ScrollSpec { stick_bottom: false })
            .child(stack)
    }
}
