//! Declarative Rune modal view for the Emoji & Icon Picker module.

use mybrain_core::events_bus::AppEvent;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, row, text, text_input};

use crate::modules::emoji::EmojiModule;
use crate::modules::emoji::data::{EMOJI_CATEGORIES, EMOJI_DATABASE, EmojiDef, EmojiPickerTarget};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl EmojiModule {
    pub(super) fn render_modal(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        let target = self.target.as_ref()?.clone();
        let query = self.search_query.text.trim().to_lowercase();
        let cat = self.selected_category;

        let filtered: Vec<&EmojiDef> = EMOJI_DATABASE
            .iter()
            .filter(|def| {
                let cat_ok = cat == "All" || def.category == cat;
                let q_ok = query.is_empty()
                    || def.keywords.contains(&query)
                    || def.category.to_lowercase().contains(&query)
                    || def.emoji.contains(&query);
                cat_ok && q_ok
            })
            .collect();

        let header = row()
            .w_full()
            .center_y()
            .child(
                text("Emoji & Icon Picker")
                    .font(theme::ts_heading())
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close")
                    .on_press(sdk::on_module::<Self>(|m| m.target = None)),
            );

        let search = row()
            .w_full()
            .h(32.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(t.radius_sm)
            .fill(t.field)
            .border(1.0, t.field_border)
            .child(rune::icon(&theme::ICON_SEARCH, 13.0).color(t.text_faint))
            .child(
                text_input(&self.search_query, theme::ts_body())
                    .key("emoji-search-input")
                    .single_line()
                    .grow(1.0)
                    .color(t.text)
                    .placeholder("Search icons (e.g. rocket, book, gear)…", t.text_faint)
                    .label("Search emojis")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.search_query)),
            );

        let mut cats = row().w_full().gap(4.0).flex_wrap();
        for c in EMOJI_CATEGORIES {
            let active = self.selected_category == *c;
            cats = cats.child(
                row()
                    .px(9.0)
                    .h(24.0)
                    .center()
                    .radius(12.0)
                    .fill(if active { t.accent_soft } else { t.field })
                    .border(1.0, if active { t.accent } else { Color::TRANSPARENT })
                    .cursor(Cursor::Pointer)
                    .child(
                        text(*c)
                            .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                            .color(if active { t.accent_text } else { t.text_dim }),
                    )
                    .on_press(sdk::on_module::<Self>(move |m| {
                        m.selected_category = c;
                    })),
            );
        }

        let mut grid = row()
            .key("emoji-grid")
            .w_full()
            .max_h(260.0)
            .min_h(0.0)
            .gap(4.0)
            .flex_wrap()
            .scroll(ScrollSpec { stick_bottom: false });

        for def in filtered {
            let em = def.emoji;
            let tgt = target.clone();
            grid = grid.child(
                row()
                    .size(40.0, 40.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(t.field)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .help(def.keywords)
                    .child(text(em).font(TextStyle::new(19.0, 400.0)))
                    .on_press(move |s: &mut AppShell| {
                        apply_emoji(s, &tgt, Some(em));
                        if let Some(m) = s.module_mut::<Self>() {
                            m.target = None;
                        }
                    }),
            );
        }

        let can_clear = matches!(
            target,
            EmojiPickerTarget::Note(_) | EmojiPickerTarget::Folder(_)
        );
        let footer = can_clear.then(|| {
            let tgt = target.clone();
            row().w_full().justify_end().child(
                theme::secondary_button(t, "Remove custom icon").on_press(
                    move |s: &mut AppShell| {
                        apply_emoji(s, &tgt, None);
                        if let Some(m) = s.module_mut::<Self>() {
                            m.target = None;
                        }
                    },
                ),
            )
        });

        let content = col()
            .w_full()
            .gap(10.0)
            .child(header)
            .child(search)
            .child(cats)
            .child(grid)
            .children(footer);

        Some(theme::modal_overlay(
            "emoji-picker-modal",
            390.0,
            t,
            content,
            sdk::on_module::<Self>(|m| m.target = None),
        ))
    }
}

fn apply_emoji(s: &mut AppShell, target: &EmojiPickerTarget, emoji: Option<&str>) {
    match target {
        EmojiPickerTarget::InsertText => {
            if let Some(em) = emoji {
                s.event_bus.emit(AppEvent::InsertText(em.to_string()));
                s.process_events();
            }
        }
        EmojiPickerTarget::Note(id) => s.set_note_emoji(id, emoji),
        EmojiPickerTarget::Folder(path) => {
            s.set_folder_emoji(path, emoji);
            s.event_bus.emit(AppEvent::SaveSettings);
            s.process_events();
        }
        EmojiPickerTarget::NewFolderDialog => {
            s.dialogs_state.new_folder_emoji = emoji.map(ToString::to_string);
        }
        EmojiPickerTarget::NewNoteDialog => {
            s.dialogs_state.new_note_emoji = emoji.map(ToString::to_string);
        }
    }
}
