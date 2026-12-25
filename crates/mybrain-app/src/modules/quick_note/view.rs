//! Masonry card grid and composer view for the Quick Notes module.

use mybrain_core::events_bus::AppEvent;
use mybrain_core::quick::{
    QuickNoteDraft, QuickNotes, google_keep_id, is_archived, is_pinned, note_labels, parse_labels,
};
use rune::{Color, Cursor, El, ScrollSpec, TextEdit, TextStyle, col, el, icon, row, text, text_input};

use crate::modules::quick_note::colors::{QUICK_COLORS, color_bg};
use crate::modules::quick_note::{QuickNoteModule, QuickTab};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl QuickNoteModule {
    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let dark = t.kind.is_dark();
        let qn = QuickNotes::default();
        let all_notes = qn.all(&shell.vault);
        let available_labels = qn.all_labels(&shell.vault);
        let q = self.search_query.text.trim().to_lowercase();

        let filtered: Vec<_> = all_notes
            .into_iter()
            .filter(|n| match self.active_tab {
                QuickTab::Notes => !is_archived(n),
                QuickTab::Archived => is_archived(n),
            })
            .filter(|n| {
                if let Some(ref lbl) = self.active_label {
                    note_labels(n).iter().any(|l| l == lbl)
                } else {
                    true
                }
            })
            .filter(|n| {
                q.is_empty()
                    || n.id.name().to_lowercase().contains(&q)
                    || n.content.to_lowercase().contains(&q)
            })
            .collect();

        let mut pinned = Vec::new();
        let mut others = Vec::new();
        for n in filtered {
            if is_pinned(n) {
                pinned.push(n);
            } else {
                others.push(n);
            }
        }

        let comp_bg = color_bg(&self.composer_color, dark, t);
        let mut composer = col()
            .key("quick-composer")
            .w_full()
            .max_w(580.0)
            .padding(12.0)
            .gap(8.0)
            .radius(t.radius)
            .fill(comp_bg)
            .border(1.0, t.card_border);

        if self.composer_expanded {
            composer = composer.child(
                text_input(&self.composer_title, theme::ts_title())
                    .key("quick-comp-title")
                    .single_line()
                    .w_full()
                    .color(t.text)
                    .placeholder("Title", t.text_faint)
                    .label("Quick note title")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.composer_title)),
            );
        }

        composer = composer.child(
            text_input(&self.composer_body, theme::ts_body())
                .key("quick-comp-body")
                .return_inserts_newline(true)
                .w_full()
                .min_h(if self.composer_expanded { 68.0 } else { 26.0 })
                .color(t.text)
                .placeholder("Take a quick note… (use '- [ ] ' for checklists)", t.text_faint)
                .label("Quick note body")
                .on_press(sdk::on_module::<Self>(|m| m.composer_expanded = true))
                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.composer_body)),
        );

        if self.composer_expanded {
            composer = composer.child(
                text_input(&self.composer_labels, theme::ts_small())
                    .key("quick-comp-labels")
                    .single_line()
                    .w_full()
                    .color(t.text_dim)
                    .placeholder("Labels (comma-separated, e.g. work, ideas)", t.text_faint)
                    .label("Quick note labels")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.composer_labels)),
            );

            let mut swatches = row().gap(5.0).center_y().grow(1.0);
            for qc in QUICK_COLORS {
                let active = self.composer_color == qc.id;
                let cid = qc.id;
                swatches = swatches.child(
                    el().size(15.0, 15.0)
                        .radius(7.5)
                        .fill(theme::rgb(qc.dot_rgb[0], qc.dot_rgb[1], qc.dot_rgb[2]))
                        .border(
                            if active { 2.0 } else { 1.0 },
                            if active { t.text } else { Color::TRANSPARENT },
                        )
                        .cursor(Cursor::Pointer)
                        .on_press(sdk::on_module::<Self>(move |m| {
                            m.composer_color = cid.to_string();
                        })),
                );
            }
            composer = composer.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(swatches)
                    .child(
                        theme::secondary_button(
                            t,
                            if self.composer_pinned { "Pinned" } else { "Pin" },
                        )
                        .on_press(sdk::on_module::<Self>(|m| {
                            m.composer_pinned = !m.composer_pinned;
                        })),
                    )
                    .child(
                        theme::primary_button(t, "Save").on_press(sdk::on_module_ctx::<Self>(
                            |m, ctx| {
                                let body = m.composer_body.text.trim().to_string();
                                let title = m.composer_title.text.trim().to_string();
                                let labels = parse_labels(&m.composer_labels.text);
                                if !body.is_empty() || !title.is_empty() {
                                    let qn = QuickNotes::default();
                                    let daily = mybrain_core::daily::DailyNotes {
                                        folder: ctx.settings.daily_folder.clone(),
                                        ..Default::default()
                                    };
                                    let now = chrono::Local::now().naive_local();
                                    let _ = qn.capture_keep(
                                        ctx.vault,
                                        &daily,
                                        QuickNoteDraft {
                                            title: (!title.is_empty()).then_some(title),
                                            body,
                                            pinned: m.composer_pinned,
                                            archived: false,
                                            color: Some(m.composer_color.clone()),
                                            labels,
                                            google_keep_id: None,
                                            updated: Some(chrono::Utc::now().to_rfc3339()),
                                            log_to_daily: qn.log_to_daily,
                                        },
                                        now,
                                    );
                                    ctx.rebuild_index();
                                    ctx.toast("Quick note saved");
                                }
                                m.composer_title.text.clear();
                                m.composer_body.text.clear();
                                m.composer_labels.text.clear();
                                m.composer_expanded = false;
                                m.composer_pinned = false;
                                m.composer_color = "default".into();
                            },
                        )),
                    ),
            );
        }

        let search_bar = row()
            .w_full()
            .max_w(580.0)
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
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
                            .key("quick-search")
                            .single_line()
                            .grow(1.0)
                            .color(t.text)
                            .placeholder("Filter quick notes…", t.text_faint)
                            .label("Filter quick notes")
                            .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.search_query)),
                    ),
            )
            .child(
                theme::secondary_button(t, "Sync Keep").on_press(|s: &mut AppShell| {
                    s.event_bus
                        .emit(AppEvent::OpenModal("google_sync:sync_keep".into()));
                    s.process_events();
                }),
            );

        let mut filter_row = row().w_full().max_w(1000.0).gap(6.0).center_y().flex_wrap();
        for (tab, label) in [
            (QuickTab::Notes, "Notes"),
            (QuickTab::Archived, "Archived"),
        ] {
            let active = self.active_tab == tab;
            filter_row = filter_row.child(
                theme::pill(
                    t,
                    label,
                    if active { t.accent.alpha(0.24) } else { t.field },
                    if active { t.accent_text } else { t.text_dim },
                )
                .cursor(Cursor::Pointer)
                .on_press(sdk::on_module::<Self>(move |m| m.active_tab = tab)),
            );
        }

        if !available_labels.is_empty() {
            filter_row = filter_row.child(
                theme::pill(
                    t,
                    "All Labels",
                    if self.active_label.is_none() {
                        t.accent.alpha(0.18)
                    } else {
                        t.field
                    },
                    if self.active_label.is_none() {
                        t.accent_text
                    } else {
                        t.text_dim
                    },
                )
                .cursor(Cursor::Pointer)
                .on_press(sdk::on_module::<Self>(|m| m.active_label = None)),
            );
            for lbl in available_labels {
                let active = self.active_label.as_deref() == Some(lbl.as_str());
                let lbl_click = lbl.clone();
                filter_row = filter_row.child(
                    theme::pill(
                        t,
                        format!("#{lbl}"),
                        if active { t.accent.alpha(0.24) } else { t.field },
                        if active { t.accent_text } else { t.text_dim },
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(sdk::on_module::<Self>(move |m| {
                        if m.active_label.as_deref() == Some(lbl_click.as_str()) {
                            m.active_label = None;
                        } else {
                            m.active_label = Some(lbl_click.clone());
                        }
                    })),
                );
            }
        }

        let mut content = col()
            .w_full()
            .gap(14.0)
            .items_center()
            .child(composer)
            .child(search_bar)
            .child(filter_row);

        let has_pinned = !pinned.is_empty();
        let has_others = !others.is_empty();

        if has_pinned {
            let pinned_refs: Vec<mybrain_core::Note> = pinned.into_iter().cloned().collect();
            content = content.child(
                col()
                    .w_full()
                    .max_w(1000.0)
                    .gap(8.0)
                    .child(theme::section_label(t, "Pinned"))
                    .child(self.view_cards_grid(&pinned_refs, dark, t)),
            );
        }

        if has_others {
            let other_refs: Vec<mybrain_core::Note> = others.into_iter().cloned().collect();
            let section_title = match (self.active_tab, has_pinned) {
                (QuickTab::Archived, _) => "Archived",
                (QuickTab::Notes, true) => "Others",
                (QuickTab::Notes, false) => "Quick Notes",
            };
            content = content.child(
                col()
                    .w_full()
                    .max_w(1000.0)
                    .gap(8.0)
                    .child(theme::section_label(t, section_title))
                    .child(self.view_cards_grid(&other_refs, dark, t)),
            );
        }

        if !has_pinned && !has_others {
            content = content.child(
                text(match self.active_tab {
                    QuickTab::Notes => "No quick notes yet. Press Ctrl+Q anywhere to capture one!",
                    QuickTab::Archived => "No archived quick notes.",
                })
                .font(theme::ts_body())
                .color(t.text_faint),
            );
        }

        col()
            .key("quick-scroll")
            .w_full()
            .h_full()
            .min_h(0.0)
            .padding(24.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(content)
    }

    fn view_cards_grid(&self, notes: &[mybrain_core::Note], dark: bool, t: &Tokens) -> El {
        let mut grid = row().w_full().gap(10.0).flex_wrap();
        for note in notes {
            let fm = note.frontmatter();
            let color_id = fm.get("color").unwrap_or("default").to_string();
            let is_pin = is_pinned(note);
            let is_arch = is_archived(note);
            let is_synced = google_keep_id(note).is_some();
            let labels = note_labels(note);
            let bg = color_bg(&color_id, dark, t);
            let title = fm
                .get("title")
                .map(ToString::to_string)
                .unwrap_or_else(|| note.id.name().to_string());
            let body = note.body().trim().to_string();
            let body_raw = note.body().to_string();

            let id_open = note.id.clone();
            let id_del = note.id.clone();
            let id_edit = note.id.clone();
            let id_pin = note.id.clone();
            let id_arch = note.id.clone();
            let title_edit = title.clone();
            let body_edit = body_raw.clone();
            let color_edit = color_id.clone();
            let labels_edit = labels.join(", ");

            let mut card_body = col().w_full().gap(4.0);
            if body.is_empty() {
                card_body = card_body.child(text(" ").font(TextStyle::new(12.5, 400.0)));
            } else {
                for (line_idx, line) in note.body().lines().enumerate() {
                    let trimmed = line.trim();
                    if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
                        let cid = note.id.clone();
                        card_body = card_body.child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .center_y()
                                .cursor(Cursor::Pointer)
                                .on_press(sdk::on_module_ctx::<Self>(move |_m, ctx| {
                                    let qn = QuickNotes::default();
                                    let _ = qn.toggle_checklist_item(ctx.vault, &cid, line_idx);
                                }))
                                .child(
                                    el().size(12.0, 12.0)
                                        .radius(3.0)
                                        .border(1.2, t.text_dim),
                                )
                                .child(
                                    text(rest.to_string())
                                        .font(TextStyle::new(12.5, 400.0))
                                        .color(t.text_dim)
                                        .grow(1.0)
                                        .wrap(),
                                ),
                        );
                    } else if let Some(rest) = trimmed
                        .strip_prefix("- [x] ")
                        .or_else(|| trimmed.strip_prefix("- [X] "))
                    {
                        let cid = note.id.clone();
                        card_body = card_body.child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .center_y()
                                .cursor(Cursor::Pointer)
                                .on_press(sdk::on_module_ctx::<Self>(move |_m, ctx| {
                                    let qn = QuickNotes::default();
                                    let _ = qn.toggle_checklist_item(ctx.vault, &cid, line_idx);
                                }))
                                .child(
                                    el().size(12.0, 12.0)
                                        .radius(3.0)
                                        .fill(t.accent)
                                        .border(1.2, t.accent),
                                )
                                .child(
                                    text(format!("✓ {rest}"))
                                        .font(TextStyle::new(12.5, 400.0))
                                        .color(t.text_faint)
                                        .grow(1.0)
                                        .wrap(),
                                ),
                        );
                    } else if !trimmed.is_empty() {
                        card_body = card_body.child(
                            text(trimmed.to_string())
                                .font(TextStyle::new(12.5, 400.0))
                                .color(t.text_dim)
                                .wrap(),
                        );
                    }
                }
            }

            let mut card = col()
                .key(format!("qn-{}", note.id.as_str()))
                .w(248.0)
                .padding(12.0)
                .gap(8.0)
                .radius(t.radius)
                .fill(bg)
                .border(1.0, t.card_border)
                .child(
                    row()
                        .w_full()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(title)
                                .font(theme::ts_body_bold())
                                .color(t.text)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            theme::icon_button(
                                t,
                                &theme::ICON_PIN,
                                11.0,
                                22.0,
                                if is_pin { t.accent_text } else { t.text_faint },
                                if is_pin { "Unpin" } else { "Pin" },
                            )
                            .on_press(sdk::on_module_ctx::<Self>(move |_m, ctx| {
                                let qn = QuickNotes::default();
                                let _ = qn.toggle_pin(ctx.vault, &id_pin);
                            })),
                        ),
                )
                .child(card_body);

            if !labels.is_empty() || is_synced {
                let mut tags = row().w_full().gap(4.0).flex_wrap();
                if is_synced {
                    tags = tags.child(theme::pill(
                        t,
                        "Keep",
                        t.success.alpha(0.18),
                        t.success,
                    ));
                }
                for lbl in labels {
                    tags = tags.child(theme::pill(t, format!("#{lbl}"), t.field, t.text_dim));
                }
                card = card.child(tags);
            }

            card = card.child(
                row()
                    .w_full()
                    .gap(4.0)
                    .justify_end()
                    .center_y()
                    .child(
                        theme::ghost_button(
                            t,
                            if is_arch { "Restore" } else { "Archive" },
                            t.text_faint,
                        )
                        .on_press(sdk::on_module_ctx::<Self>(move |_m, ctx| {
                            let qn = QuickNotes::default();
                            if let Ok(archived) = qn.toggle_archive(ctx.vault, &id_arch) {
                                ctx.toast(if archived {
                                    "Note archived"
                                } else {
                                    "Note restored"
                                });
                            }
                        })),
                    )
                    .child(
                        theme::ghost_button(t, "Edit", t.text_dim).on_press(
                            sdk::on_module::<Self>(move |m| {
                                m.edit_note = Some(id_edit.clone());
                                m.edit_title = TextEdit::new(title_edit.clone());
                                m.edit_body = TextEdit::new(body_edit.clone());
                                m.edit_labels = TextEdit::new(labels_edit.clone());
                                m.edit_pinned = is_pin;
                                m.edit_archived = is_arch;
                                m.edit_color = color_edit.clone();
                            }),
                        ),
                    )
                    .child(
                        theme::ghost_button(t, "Open ↗", t.accent_text).on_press(
                            move |s: &mut AppShell| {
                                s.event_bus.emit(AppEvent::RequestOpenNote(id_open.clone()));
                                s.process_events();
                            },
                        ),
                    )
                    .child(
                        theme::icon_button(
                            t,
                            &theme::ICON_TRASH,
                            12.0,
                            22.0,
                            t.danger,
                            "Delete quick note",
                        )
                        .on_press(move |s: &mut AppShell| {
                            if s.vault.delete(&id_del).is_ok() {
                                s.index = mybrain_core::index::LinkIndex::build(&s.vault);
                                s.event_bus.emit(AppEvent::NoteDeleted(id_del.clone()));
                                s.process_events();
                            }
                        }),
                    ),
            );

            grid = grid.child(card);
        }
        grid
    }
}
