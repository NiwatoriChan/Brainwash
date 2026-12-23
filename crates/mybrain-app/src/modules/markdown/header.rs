//! Active note header bar (history nav, emoji, mode switcher, save, rename, delete).

use mybrain_core::events_bus::AppEvent;
use mybrain_core::index::LinkIndex;
use mybrain_core::note::NoteId;
use rune::{Color, Cursor, El, TextEdit, TextStyle, el, row, text};

use crate::modules::markdown::ID;
use crate::modules::markdown::state::{MarkdownModule, ViewMode};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl MarkdownModule {
    pub(super) fn view_note_header(&self, shell: &AppShell, active_id: &NoteId, t: &Tokens) -> El {
        let compact = shell.is_compact_layout();
        let can_back = self.history_idx > 0;
        let can_fwd = self.history_idx + 1 < self.history.len();
        let is_daily = shell.is_daily_note(active_id);
        let is_event = shell.is_event_note(active_id);
        let note_em = shell.get_note_emoji(active_id);
        let id_icon = active_id.clone();

        let btn_box = if compact { 32.0 } else { 24.0 };
        let icon_sz = if compact { 15.0 } else { 13.0 };
        let mode_h = if compact { 30.0 } else { 24.0 };
        let mode_px = if compact { 10.0 } else { 9.0 };
        let mode_font = if compact { 12.5 } else { 11.5 };

        let mode_btn = |key: &'static str, label: &'static str, mode: ViewMode| {
            let active = self.view_mode == mode;
            row()
                .key(key)
                .px(mode_px)
                .h(mode_h)
                .center()
                .radius(5.0)
                .fill(if active { t.card } else { Color::TRANSPARENT })
                .hover(if active { t.card } else { t.hover })
                .cursor(Cursor::Pointer)
                .child(
                    text(label)
                        .font(TextStyle::new(mode_font, if active { 600.0 } else { 450.0 }))
                        .color(if active { t.text } else { t.text_dim }),
                )
                .on_press(sdk::on_module::<Self>(move |m| {
                    m.view_mode = mode;
                }))
        };

        let mut left = row()
            .gap(if compact { 4.0 } else { 6.0 })
            .center_y()
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_ARROW_LEFT,
                    icon_sz,
                    btn_box,
                    if can_back {
                        t.text_dim
                    } else {
                        t.text_faint.alpha(0.4)
                    },
                    "Back (Alt+Left)",
                )
                .on_press(|s: &mut AppShell| {
                    s.execute_module_command(ID, "history_back");
                }),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_ARROW_RIGHT,
                    icon_sz,
                    btn_box,
                    if can_fwd {
                        t.text_dim
                    } else {
                        t.text_faint.alpha(0.4)
                    },
                    "Forward (Alt+Right)",
                )
                .on_press(|s: &mut AppShell| {
                    s.execute_module_command(ID, "history_forward");
                }),
            );

        if !compact {
            if let Some(folder) = active_id.folder() {
                left = left.child(theme::pill(t, folder, t.field, t.text_dim));
            }

            left = left.child(
                row()
                    .px(6.0)
                    .h(24.0)
                    .gap(5.0)
                    .center_y()
                    .radius(t.radius_sm)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .help("Change note icon")
                    .child(
                        text(note_em.unwrap_or_else(|| "📄".into()))
                            .font(TextStyle::new(13.0, 400.0)),
                    )
                    .child(
                        text(active_id.name().to_string())
                            .font(theme::ts_body_bold())
                            .color(t.text)
                            .truncate(),
                    )
                    .on_press(move |s: &mut AppShell| {
                        s.event_bus
                            .emit(AppEvent::OpenModal(format!("emoji_note:{}", id_icon.as_str())));
                        s.process_events();
                    }),
            );

            if is_daily {
                left = left.child(
                    theme::pill(t, "Daily", t.accent_soft, t.accent_text)
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppShell| {
                            s.event_bus
                                .emit(AppEvent::ActivatePlugin("core.daily".into()));
                            s.process_events();
                        }),
                );
            } else if is_event {
                left = left.child(
                    theme::pill(t, "Event", t.warning.alpha(0.2), t.warning)
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppShell| {
                            s.event_bus
                                .emit(AppEvent::ActivatePlugin("core.events".into()));
                            s.process_events();
                        }),
                );
            }
        }

        let id_rename = active_id.clone();
        let id_del = active_id.clone();

        row()
            .key("md-header")
            .w_full()
            .h(if compact { 44.0 } else { 38.0 })
            .px(if compact { 8.0 } else { 12.0 })
            .gap(if compact { 4.0 } else { 8.0 })
            .center_y()
            .fill(t.canvas)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
            .child(left)
            .child(el().grow(1.0))
            .children(self.editor_dirty.then(|| {
                theme::primary_button(t, "Save")
                    .h(mode_h)
                    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                        m.save_current(ctx.vault, ctx.index);
                        ctx.toast("Saved");
                    }))
            }))
            .child(
                row()
                    .padding(2.0)
                    .gap(2.0)
                    .radius(t.radius_sm)
                    .fill(t.field)
                    .child(mode_btn("md-mode-edit", "Edit", ViewMode::EditOnly))
                    .children((!compact).then(|| mode_btn("md-mode-split", "Split", ViewMode::Split)))
                    .child(mode_btn("md-mode-preview", "Preview", ViewMode::PreviewOnly)),
            )
            .child(
                theme::icon_button(t, &theme::ICON_PENCIL, icon_sz, btn_box, t.text_dim, "Rename note")
                    .on_press(move |s: &mut AppShell| {
                        s.dialogs_state.rename_target = Some(id_rename.clone());
                        s.dialogs_state.rename_new_name =
                            TextEdit::new(id_rename.as_str().to_string());
                        s.dialogs_state.rename_new_name.focused = true;
                        s.dialogs_state.show_rename_note = true;
                    }),
            )
            .child(
                theme::icon_button(t, &theme::ICON_TRASH, icon_sz, btn_box, t.danger, "Delete note")
                    .on_press(move |s: &mut AppShell| {
                        if s.vault.delete(&id_del).is_ok() {
                            s.index = LinkIndex::build(&s.vault);
                            s.event_bus.emit(AppEvent::NoteDeleted(id_del.clone()));
                            s.process_events();
                            s.set_status("Note deleted");
                        }
                    }),
            )
    }
}
