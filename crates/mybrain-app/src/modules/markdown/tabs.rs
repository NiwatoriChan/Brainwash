//! Multi-tab document bar for the Markdown module.

use mybrain_core::events_bus::AppEvent;
use rune::{Color, Cursor, El, PointerButton, TextStyle, el, icon, row, text};

use crate::modules::markdown::state::MarkdownModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl MarkdownModule {
    pub(super) fn view_tab_bar(&self, shell: &AppShell, t: &Tokens) -> El {
        let compact = shell.is_compact_layout();
        let mut bar = row()
            .key("md-tab-bar")
            .w_full()
            .h(if compact { 40.0 } else { 34.0 })
            .px(8.0)
            .gap(4.0)
            .center_y()
            .fill(t.dock)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
            .scroll_x();

        for tab_id in &self.open_tabs {
            let active = self.active_note.as_ref() == Some(tab_id);
            let is_dirty = active && self.editor_dirty;
            let dot = shell
                .get_note_color(tab_id)
                .unwrap_or_else(|| theme::note_kind_color(tab_id.as_str(), t));
            let em = shell.get_note_emoji(tab_id);
            let id_open = tab_id.clone();
            let id_close = tab_id.clone();
            let id_mid = tab_id.clone();

            let mut tab = row()
                .key(format!("tab-{}", tab_id.as_str()))
                .h(if compact { 32.0 } else { 26.0 })
                .px(if compact { 10.0 } else { 9.0 })
                .gap(6.0)
                .center_y()
                .radius(t.radius_sm)
                .fill(if active { t.canvas } else { Color::TRANSPARENT })
                .border(
                    if active { 1.0 } else { 0.0 },
                    if active {
                        t.card_border
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover(if active { t.canvas } else { t.hover })
                .cursor(Cursor::Pointer);

            if let Some(e) = em {
                tab = tab.child(text(e).font(TextStyle::new(if compact { 13.0 } else { 11.5 }, 400.0)));
            } else {
                tab = tab.child(el().size(6.0, 6.0).radius(3.0).fill(dot));
            }

            tab = tab
                .child(
                    text(tab_id.name().to_string())
                        .font(TextStyle::new(
                            if compact { 13.0 } else { 12.0 },
                            if active { 600.0 } else { 400.0 },
                        ))
                        .color(if active { t.text } else { t.text_dim })
                        .max_w(if compact { 200.0 } else { 160.0 })
                        .truncate(),
                )
                .children(is_dirty.then(|| el().size(6.0, 6.0).radius(3.0).fill(t.accent)))
                .child(
                    row()
                        .size(if compact { 22.0 } else { 16.0 }, if compact { 22.0 } else { 16.0 })
                        .center()
                        .radius(4.0)
                        .hover(t.pressed)
                        .child(
                            icon(&theme::ICON_CLOSE, if compact { 11.5 } else { 9.5 })
                                .color(t.text_faint),
                        )
                        .on_press(sdk::on_module_ctx::<Self>(move |m, ctx| {
                            m.close_tab(&id_close, ctx.vault, ctx.index);
                            ctx.set_active_note(m.active_note.clone());
                            m.sync_session_to_settings(ctx.settings);
                        })),
                )
                .on_button(move |s: &mut AppShell, btn, _| {
                    if btn == PointerButton::Middle {
                        let id_c = id_mid.clone();
                        s.with_module_mut::<Self, _>(|m, ctx| {
                            m.close_tab(&id_c, ctx.vault, ctx.index);
                            ctx.set_active_note(m.active_note.clone());
                            m.sync_session_to_settings(ctx.settings);
                        });
                        return true;
                    }
                    false
                })
                .on_press(move |s: &mut AppShell| {
                    s.event_bus.emit(AppEvent::RequestOpenNote(id_open.clone()));
                    s.process_events();
                });

            bar = bar.child(tab);
        }

        bar.child(
            theme::icon_button(
                t,
                &theme::ICON_PLUS,
                if compact { 15.0 } else { 13.0 },
                if compact { 32.0 } else { 24.0 },
                t.text_dim,
                "New file…",
            )
            .key("md-tabs-new-btn")
            .on_press(|s: &mut AppShell| {
                crate::shell::new_file_menu::open_or_toggle(
                    s,
                    crate::shell::new_file_menu::NewFileMenuAnchor::TabsBar,
                    None,
                );
            }),
        )
    }
}
