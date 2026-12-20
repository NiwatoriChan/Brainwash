//! Shared shell modal dialogs (New Note, Rename/Move Note, New Folder, Custom Color) for Rune.

use mybrain_core::events_bus::AppEvent;
use mybrain_core::frontmatter::Frontmatter;
use mybrain_core::note::NoteId;
use mybrain_core::settings::ColorDef;
use rune::{Color, Cursor, El, TextEdit, TextStyle, col, el, row, text, text_input};

use crate::shell::AppShell;
use crate::theme::{self, Tokens};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomColorTarget {
    Note(NoteId),
    Folder(String),
    NewFolderDialog,
    NewNoteDialog,
}

pub struct DialogsState {
    pub show_new_note: bool,
    pub new_note_title: TextEdit,
    pub new_note_folder: Option<String>,
    pub new_note_color: Option<String>,
    pub new_note_emoji: Option<String>,

    pub show_rename_note: bool,
    pub rename_target: Option<NoteId>,
    pub rename_new_name: TextEdit,

    pub show_new_folder: bool,
    pub new_folder_parent: Option<String>,
    pub new_folder_name: TextEdit,
    pub new_folder_color: Option<String>,
    pub new_folder_emoji: Option<String>,

    pub show_custom_color: bool,
    pub custom_color_target: Option<CustomColorTarget>,
    pub custom_color_hex: TextEdit,
    pub custom_color_label: TextEdit,

    pub new_file_menu: Option<crate::shell::new_file_menu::NewFileMenuState>,
}

impl Default for DialogsState {
    fn default() -> Self {
        Self {
            show_new_note: false,
            new_note_title: TextEdit::new(""),
            new_note_folder: None,
            new_note_color: None,
            new_note_emoji: None,

            show_rename_note: false,
            rename_target: None,
            rename_new_name: TextEdit::new(""),

            show_new_folder: false,
            new_folder_parent: None,
            new_folder_name: TextEdit::new(""),
            new_folder_color: None,
            new_folder_emoji: None,

            show_custom_color: false,
            custom_color_target: None,
            custom_color_hex: TextEdit::new("#8b7cf6"),
            custom_color_label: TextEdit::new(""),

            new_file_menu: None,
        }
    }
}

pub fn view_dialogs(shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
    crate::shell::new_file_menu::view_new_file_menu(shell, t, overlays);
    if let Some(m) = view_new_note(shell, t) {
        overlays.push(m);
    }
    if let Some(m) = view_rename_note(shell, t) {
        overlays.push(m);
    }
    if let Some(m) = view_new_folder(shell, t) {
        overlays.push(m);
    }
    if let Some(m) = view_custom_color(shell, t) {
        overlays.push(m);
    }
}

fn color_dots_row(
    shell: &AppShell,
    t: &Tokens,
    current: Option<&str>,
    on_pick: impl Fn(&mut AppShell, Option<String>) + Clone + 'static,
    on_custom: impl Fn(&mut AppShell) + 'static,
) -> El {
    let mut r = row().w_full().gap(6.0).center_y().flex_wrap();
    for cdef in shell.settings.effective_color_palette() {
        let col_val = theme::parse_hex_color(&cdef.hex).unwrap_or(t.text_dim);
        let is_curr = current
            .map(|c| c.eq_ignore_ascii_case(&cdef.name) || c.eq_ignore_ascii_case(&cdef.hex))
            .unwrap_or(cdef.name == "default");
        let chosen = if cdef.name == "default" {
            None
        } else {
            Some(cdef.hex.clone())
        };
        let cb = on_pick.clone();
        r = r.child(
            el().size(18.0, 18.0)
                .radius(9.0)
                .fill(col_val)
                .border(
                    if is_curr { 2.0 } else { 1.0 },
                    if is_curr { t.text } else { Color::TRANSPARENT },
                )
                .cursor(Cursor::Pointer)
                .help(cdef.label.clone())
                .on_press(move |s: &mut AppShell| cb(s, chosen.clone())),
        );
    }
    r.child(
        row()
            .size(18.0, 18.0)
            .center()
            .radius(9.0)
            .fill(t.field)
            .border(1.0, t.field_border)
            .cursor(Cursor::Pointer)
            .help("Custom color")
            .child(text("+").font(TextStyle::new(11.0, 600.0)).color(t.text_dim))
            .on_press(on_custom),
    )
}

fn view_new_note(shell: &AppShell, t: &Tokens) -> Option<El> {
    if !shell.dialogs_state.show_new_note {
        return None;
    }

    let folder_hint = shell
        .dialogs_state
        .new_note_folder
        .as_deref()
        .unwrap_or("Root");

    let header = row()
        .w_full()
        .center_y()
        .child(text("New Note").font(theme::ts_heading()).color(t.text).grow(1.0))
        .child(theme::pill(t, folder_hint, t.field, t.text_dim))
        .child(
            theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close").on_press(
                |s: &mut AppShell| s.dialogs_state.show_new_note = false,
            ),
        );

    let title_input = el()
        .w_full()
        .h(34.0)
        .px(10.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(&shell.dialogs_state.new_note_title, theme::ts_body())
                .key("new-note-title-input")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("Note title (e.g. Project Ideas)", t.text_faint)
                .label("Note title")
                .on_edit(|s: &mut AppShell| &mut s.dialogs_state.new_note_title),
        );

    let quick_emojis = ["📝", "🚀", "💡", "📌", "📚", "🎯", "⚡", "🧠"];
    let mut emoji_row = row().gap(4.0).center_y();
    for em in quick_emojis {
        let active = shell.dialogs_state.new_note_emoji.as_deref() == Some(em);
        emoji_row = emoji_row.child(
            row()
                .size(26.0, 26.0)
                .center()
                .radius(t.radius_sm)
                .fill(if active { t.accent_soft } else { t.field })
                .border(1.0, if active { t.accent } else { t.field_border })
                .cursor(Cursor::Pointer)
                .child(text(em).font(TextStyle::new(13.0, 400.0)))
                .on_press(move |s: &mut AppShell| {
                    if s.dialogs_state.new_note_emoji.as_deref() == Some(em) {
                        s.dialogs_state.new_note_emoji = None;
                    } else {
                        s.dialogs_state.new_note_emoji = Some(em.to_string());
                    }
                }),
        );
    }

    let dots = color_dots_row(
        shell,
        t,
        shell.dialogs_state.new_note_color.as_deref(),
        |s, c| s.dialogs_state.new_note_color = c,
        |s| {
            s.dialogs_state.custom_color_target = Some(CustomColorTarget::NewNoteDialog);
            s.dialogs_state.show_custom_color = true;
        },
    );

    let actions = row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .child(theme::secondary_button(t, "Cancel").on_press(|s: &mut AppShell| {
            s.dialogs_state.show_new_note = false;
        }))
        .child(theme::primary_button(t, "Create Note").on_press(|s: &mut AppShell| {
            let raw = s.dialogs_state.new_note_title.text.trim().to_string();
            let base = if raw.is_empty() { "Untitled" } else { &raw };
            let rel = match &s.dialogs_state.new_note_folder {
                Some(f) if !f.is_empty() && !base.contains('/') => format!("{f}/{base}"),
                _ => base.to_string(),
            };
            let base_id = NoteId::new(&rel).unwrap_or_else(|_| NoteId::new("Untitled").unwrap());
            let id = s.vault.unique_id(&base_id);
            let mut fm = Frontmatter::default();
            if let Some(c) = &s.dialogs_state.new_note_color {
                fm.set("color", c);
            }
            if let Some(e) = &s.dialogs_state.new_note_emoji {
                fm.set("icon", e);
            }
            let body = format!("# {}\n\n", id.name());
            let content = if fm.is_empty() {
                body
            } else {
                format!("{}{}", fm.render(), body)
            };
            match s.vault.create(id.clone(), &content) {
                Ok(_) => {
                    s.index = mybrain_core::index::LinkIndex::build(&s.vault);
                    s.event_bus.emit(AppEvent::RequestOpenNote(id));
                    s.process_events();
                }
                Err(e) => s.set_status(format!("Create failed: {e}")),
            }
            s.dialogs_state.show_new_note = false;
            s.dialogs_state.new_note_title.text.clear();
            s.dialogs_state.new_note_folder = None;
            s.dialogs_state.new_note_color = None;
            s.dialogs_state.new_note_emoji = None;
        }));

    let content = col()
        .w_full()
        .gap(12.0)
        .child(header)
        .child(theme::hairline_h(t))
        .child(col().w_full().gap(6.0).child(theme::section_label(t, "Title")).child(title_input))
        .child(col().w_full().gap(6.0).child(theme::section_label(t, "Icon")).child(emoji_row))
        .child(col().w_full().gap(6.0).child(theme::section_label(t, "Accent Color")).child(dots))
        .child(actions);

    Some(theme::modal_overlay(
        "new-note-modal",
        420.0,
        t,
        content,
        |s: &mut AppShell| s.dialogs_state.show_new_note = false,
    ))
}

fn view_rename_note(shell: &AppShell, t: &Tokens) -> Option<El> {
    if !shell.dialogs_state.show_rename_note {
        return None;
    }
    let target = shell.dialogs_state.rename_target.clone()?;

    let header = row()
        .w_full()
        .center_y()
        .child(text("Rename / Move Note").font(theme::ts_heading()).color(t.text).grow(1.0))
        .child(
            theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close").on_press(
                |s: &mut AppShell| s.dialogs_state.show_rename_note = false,
            ),
        );

    let input = el()
        .w_full()
        .h(34.0)
        .px(10.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(&shell.dialogs_state.rename_new_name, theme::ts_mono(12.5))
                .key("rename-note-input")
                .single_line()
                .w_full()
                .color(t.text)
                .label("New note path")
                .on_edit(|s: &mut AppShell| &mut s.dialogs_state.rename_new_name),
        );

    let actions = row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .child(theme::secondary_button(t, "Cancel").on_press(|s: &mut AppShell| {
            s.dialogs_state.show_rename_note = false;
        }))
        .child(theme::primary_button(t, "Rename").on_press(move |s: &mut AppShell| {
            let new_raw = s.dialogs_state.rename_new_name.text.trim().to_string();
            if let Ok(new_id) = NoteId::new(&new_raw) {
                match s.vault.rename(&target, new_id.clone()) {
                    Ok(_) => {
                        s.index = mybrain_core::index::LinkIndex::build(&s.vault);
                        s.event_bus.emit(AppEvent::NoteRenamed {
                            old: target.clone(),
                            new: new_id,
                        });
                        s.process_events();
                        s.set_status("Note renamed & links updated");
                    }
                    Err(e) => s.set_status(format!("Rename failed: {e}")),
                }
            }
            s.dialogs_state.show_rename_note = false;
            s.dialogs_state.rename_target = None;
        }));

    let content = col()
        .w_full()
        .gap(12.0)
        .child(header)
        .child(theme::hairline_h(t))
        .child(input)
        .child(text("All incoming [[wiki-links]] will update automatically.").font(theme::ts_small()).color(t.text_faint))
        .child(actions);

    Some(theme::modal_overlay(
        "rename-note-modal",
        440.0,
        t,
        content,
        |s: &mut AppShell| s.dialogs_state.show_rename_note = false,
    ))
}

fn view_new_folder(shell: &AppShell, t: &Tokens) -> Option<El> {
    if !shell.dialogs_state.show_new_folder {
        return None;
    }

    let parent_label = shell
        .dialogs_state
        .new_folder_parent
        .as_deref()
        .unwrap_or("Root");

    let header = row()
        .w_full()
        .center_y()
        .child(text("New Folder").font(theme::ts_heading()).color(t.text).grow(1.0))
        .child(theme::pill(t, parent_label, t.field, t.text_dim))
        .child(
            theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close").on_press(
                |s: &mut AppShell| s.dialogs_state.show_new_folder = false,
            ),
        );

    let input = el()
        .w_full()
        .h(34.0)
        .px(10.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(&shell.dialogs_state.new_folder_name, theme::ts_body())
                .key("new-folder-input")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("Folder name", t.text_faint)
                .label("Folder name")
                .on_edit(|s: &mut AppShell| &mut s.dialogs_state.new_folder_name),
        );

    let dots = color_dots_row(
        shell,
        t,
        shell.dialogs_state.new_folder_color.as_deref(),
        |s, c| s.dialogs_state.new_folder_color = c,
        |s| {
            s.dialogs_state.custom_color_target = Some(CustomColorTarget::NewFolderDialog);
            s.dialogs_state.show_custom_color = true;
        },
    );

    let actions = row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .child(theme::secondary_button(t, "Cancel").on_press(|s: &mut AppShell| {
            s.dialogs_state.show_new_folder = false;
        }))
        .child(theme::primary_button(t, "Create Folder").on_press(|s: &mut AppShell| {
            let name = s.dialogs_state.new_folder_name.text.trim().to_string();
            let parent = s.dialogs_state.new_folder_parent.clone();
            match s.create_folder(parent.as_deref(), &name) {
                Ok(()) => {
                    let rel = match parent {
                        Some(p) if !p.is_empty() => format!("{p}/{name}"),
                        _ => name.clone(),
                    };
                    if let Some(c) = s.dialogs_state.new_folder_color.take() {
                        s.settings.folder_colors.insert(rel.clone(), c);
                    }
                    if let Some(em) = s.dialogs_state.new_folder_emoji.take() {
                        s.settings.folder_emojis.insert(rel, em);
                    }
                    s.event_bus.emit(AppEvent::SaveSettings);
                    s.process_events();
                    s.set_status(format!("Created folder {name}"));
                }
                Err(e) => s.set_status(format!("Folder error: {e}")),
            }
            s.dialogs_state.show_new_folder = false;
            s.dialogs_state.new_folder_name.text.clear();
            s.dialogs_state.new_folder_parent = None;
        }));

    let content = col()
        .w_full()
        .gap(12.0)
        .child(header)
        .child(theme::hairline_h(t))
        .child(input)
        .child(col().w_full().gap(6.0).child(theme::section_label(t, "Color")).child(dots))
        .child(actions);

    Some(theme::modal_overlay(
        "new-folder-modal",
        400.0,
        t,
        content,
        |s: &mut AppShell| s.dialogs_state.show_new_folder = false,
    ))
}

fn view_custom_color(shell: &AppShell, t: &Tokens) -> Option<El> {
    if !shell.dialogs_state.show_custom_color {
        return None;
    }

    let preview_col = theme::parse_hex_color(&shell.dialogs_state.custom_color_hex.text)
        .unwrap_or(t.accent);

    let header = row()
        .w_full()
        .center_y()
        .child(text("Custom Color").font(theme::ts_heading()).color(t.text).grow(1.0))
        .child(
            theme::icon_button(t, &theme::ICON_CLOSE, 14.0, 26.0, t.text_dim, "Close").on_press(
                |s: &mut AppShell| s.dialogs_state.show_custom_color = false,
            ),
        );

    let hex_row = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(el().size(28.0, 28.0).radius(14.0).fill(preview_col).border(1.0, t.card_border))
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .h(32.0)
                .px(10.0)
                .center_y()
                .radius(t.radius_sm)
                .fill(t.field)
                .border(1.0, t.field_border)
                .child(
                    text_input(&shell.dialogs_state.custom_color_hex, theme::ts_mono(12.5))
                        .key("custom-color-hex")
                        .single_line()
                        .w_full()
                        .color(t.text)
                        .placeholder("#8b7cf6", t.text_faint)
                        .label("Hex code")
                        .on_edit(|s: &mut AppShell| &mut s.dialogs_state.custom_color_hex),
                ),
        );

    let label_input = el()
        .w_full()
        .h(32.0)
        .px(10.0)
        .center_y()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .child(
            text_input(&shell.dialogs_state.custom_color_label, theme::ts_body())
                .key("custom-color-label")
                .single_line()
                .w_full()
                .color(t.text)
                .placeholder("Optional palette label", t.text_faint)
                .label("Palette label")
                .on_edit(|s: &mut AppShell| &mut s.dialogs_state.custom_color_label),
        );

    let actions = row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .child(theme::secondary_button(t, "Cancel").on_press(|s: &mut AppShell| {
            s.dialogs_state.show_custom_color = false;
        }))
        .child(theme::primary_button(t, "Apply").on_press(|s: &mut AppShell| {
            let hex = s.dialogs_state.custom_color_hex.text.trim().to_string();
            if theme::parse_hex_color(&hex).is_some() {
                let lbl = s.dialogs_state.custom_color_label.text.trim().to_string();
                if !lbl.is_empty() {
                    let name = lbl.to_lowercase().replace(' ', "_");
                    s.settings.color_palette.push(ColorDef {
                        name,
                        label: lbl,
                        hex: hex.clone(),
                    });
                    let _ = s.settings.save_to_file(&s.settings_path);
                }
                match s.dialogs_state.custom_color_target.take() {
                    Some(CustomColorTarget::Note(id)) => s.set_note_color(&id, Some(&hex)),
                    Some(CustomColorTarget::Folder(path)) => s.set_folder_color(&path, Some(&hex)),
                    Some(CustomColorTarget::NewFolderDialog) => {
                        s.dialogs_state.new_folder_color = Some(hex);
                    }
                    Some(CustomColorTarget::NewNoteDialog) => {
                        s.dialogs_state.new_note_color = Some(hex);
                    }
                    None => {}
                }
            }
            s.dialogs_state.show_custom_color = false;
        }));

    let content = col()
        .w_full()
        .gap(12.0)
        .child(header)
        .child(theme::hairline_h(t))
        .child(hex_row)
        .child(label_input)
        .child(actions);

    Some(theme::modal_overlay(
        "custom-color-modal",
        360.0,
        t,
        content,
        |s: &mut AppShell| s.dialogs_state.show_custom_color = false,
    ))
}
