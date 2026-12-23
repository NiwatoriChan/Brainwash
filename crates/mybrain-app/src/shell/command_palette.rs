//! Command Palette and fast switcher modal (Ctrl+P) for Rune.
//! Dynamically queries `ModuleRegistry` so commands from disabled modules never appear.

use mybrain_core::NoteId;
use mybrain_core::events_bus::AppEvent;
use rune::{
    Color, Cursor, El, Key, KeyEvent, ScrollSpec, TextEdit, TextStyle, col, el, icon, row,
    text, text_input,
};

use crate::modules::ModuleCommand;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

pub struct CommandPaletteState {
    pub is_open: bool,
    pub query: TextEdit,
    pub selected: usize,
}

impl Default for CommandPaletteState {
    fn default() -> Self {
        Self {
            is_open: false,
            query: TextEdit::new(""),
            selected: 0,
        }
    }
}

#[derive(Clone)]
enum PaletteEntry {
    Note(NoteId, Option<String>),
    ModuleCmd(ModuleCommand),
    CoreAction(&'static str, &'static str, &'static str),
}

fn collect_entries(shell: &AppShell) -> Vec<PaletteEntry> {
    let raw_query = shell.command_palette_state.query.text.trim().to_string();
    let is_command_mode = raw_query.starts_with('>');
    let cmd_filter = raw_query.trim_start_matches('>').trim().to_lowercase();
    let enabled_cmds = shell.modules.enabled_commands();

    let core_actions = [
        ("core.settings", "Open Preferences & Settings", "Ctrl+,"),
        ("core.vault", "Switch Vault…", "Ctrl+O"),
        ("core.reload_vault", "Reload Vault from Disk", "Ctrl+Shift+R"),
    ];

    let mut entries = Vec::new();
    if is_command_mode {
        for cmd in enabled_cmds {
            if cmd_filter.is_empty() || cmd.title.to_lowercase().contains(&cmd_filter) {
                entries.push(PaletteEntry::ModuleCmd(cmd));
            }
        }
        for (id, label, shortcut) in core_actions {
            if cmd_filter.is_empty() || label.to_lowercase().contains(&cmd_filter) {
                entries.push(PaletteEntry::CoreAction(id, label, shortcut));
            }
        }
    } else {
        let note_hits: Vec<(NoteId, Option<String>)> = if raw_query.is_empty() {
            shell
                .vault
                .notes()
                .take(15)
                .map(|n| (n.id.clone(), None))
                .collect()
        } else {
            shell
                .vault
                .search(&raw_query)
                .into_iter()
                .take(15)
                .map(|h| (h.id, h.snippet))
                .collect()
        };
        for (id, snippet) in note_hits {
            entries.push(PaletteEntry::Note(id, snippet));
        }
        if !raw_query.is_empty() {
            for cmd in enabled_cmds {
                if cmd.title.to_lowercase().contains(&cmd_filter) {
                    entries.push(PaletteEntry::ModuleCmd(cmd));
                }
            }
            for (id, label, shortcut) in core_actions {
                if label.to_lowercase().contains(&cmd_filter) {
                    entries.push(PaletteEntry::CoreAction(id, label, shortcut));
                }
            }
        }
    }
    entries
}

fn trigger_entry(s: &mut AppShell, entry: PaletteEntry) {
    match entry {
        PaletteEntry::Note(id, _) => {
            s.event_bus.emit(AppEvent::RequestOpenNote(id));
            s.process_events();
        }
        PaletteEntry::ModuleCmd(cmd) => {
            let mid = cmd.module_id;
            let cid = cmd.id;
            s.execute_module_command(mid, &cid);
        }
        PaletteEntry::CoreAction(id, _, _) => match id {
            "core.settings" => s.show_settings_dialog = true,
            "core.vault" => {
                s.vault_switcher_state.is_open = true;
                s.vault_switcher_state.input_path.focused = true;
            }
            "core.reload_vault" => s.reload_vault_from_disk(),
            _ => {}
        },
    }
    s.command_palette_state.is_open = false;
    s.command_palette_state.query.text.clear();
    s.command_palette_state.selected = 0;
}

pub fn handle_key(s: &mut AppShell, ev: &KeyEvent) -> bool {
    if !s.command_palette_state.is_open {
        return false;
    }
    let entries = collect_entries(s);
    match ev.key {
        Key::Escape => {
            s.command_palette_state.is_open = false;
            s.command_palette_state.query.text.clear();
            s.command_palette_state.selected = 0;
            true
        }
        Key::Down => {
            if !entries.is_empty() {
                s.command_palette_state.selected =
                    (s.command_palette_state.selected + 1) % entries.len();
            }
            true
        }
        Key::Up => {
            if !entries.is_empty() {
                s.command_palette_state.selected = s
                    .command_palette_state
                    .selected
                    .checked_sub(1)
                    .unwrap_or(entries.len() - 1);
            }
            true
        }
        Key::Enter => {
            if let Some(entry) = entries.get(s.command_palette_state.selected).cloned() {
                trigger_entry(s, entry);
            } else {
                let raw = s.command_palette_state.query.text.trim().to_string();
                if !raw.is_empty() && !raw.starts_with('>') {
                    if let Ok(id) = NoteId::new(&raw) {
                        if !s.vault.contains(&id) {
                            let _ = s.vault.create(id.clone(), &format!("# {}\n", id.name()));
                        }
                        s.event_bus.emit(AppEvent::RequestOpenNote(id));
                        s.process_events();
                    }
                    s.command_palette_state.is_open = false;
                    s.command_palette_state.query.text.clear();
                    s.command_palette_state.selected = 0;
                }
            }
            true
        }
        _ => false,
    }
}

pub fn view_command_palette(shell: &AppShell, t: &Tokens) -> Option<El> {
    if !shell.command_palette_state.is_open {
        return None;
    }

    let entries = collect_entries(shell);
    let selected = if entries.is_empty() {
        0
    } else {
        shell.command_palette_state.selected.min(entries.len() - 1)
    };
    let raw_query = shell.command_palette_state.query.text.trim().to_string();

    let search_bar = row()
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(t.radius)
        .fill(t.field)
        .border(1.0, t.accent_border)
        .child(icon(&theme::ICON_SEARCH, 15.0).color(t.accent_text))
        .child(
            text_input(&shell.command_palette_state.query, TextStyle::new(14.0, 400.0))
                .key("command-palette-input")
                .single_line()
                .grow(1.0)
                .color(t.text)
                .placeholder("Search notes or type > for plugin commands…", t.text_faint)
                .label("Command palette search")
                .on_edit(|s: &mut AppShell| &mut s.command_palette_state.query),
        )
        .children((!shell.command_palette_state.query.text.is_empty()).then(|| {
            theme::icon_button(t, &theme::ICON_CLOSE, 13.0, 22.0, t.text_dim, "Clear").on_press(
                |s: &mut AppShell| {
                    s.command_palette_state.query.text.clear();
                    s.command_palette_state.selected = 0;
                },
            )
        }));

    let mut list = col()
        .key("command-palette-list")
        .w_full()
        .gap(2.0)
        .max_h(360.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false });

    if entries.is_empty() {
        if !raw_query.is_empty() && !raw_query.starts_with('>') {
            let create_label = format!("Create note \"{}\"", raw_query);
            let title_owned = raw_query.clone();
            list = list.child(
                row()
                    .w_full()
                    .px(10.0)
                    .h(36.0)
                    .gap(8.0)
                    .center_y()
                    .radius(t.radius_sm)
                    .fill(t.accent_soft)
                    .cursor(Cursor::Pointer)
                    .child(icon(&theme::ICON_PLUS, 14.0).color(t.accent_text))
                    .child(text(create_label).font(theme::ts_body_bold()).color(t.accent_text))
                    .on_press(move |s: &mut AppShell| {
                        if let Ok(id) = NoteId::new(&title_owned) {
                            if !s.vault.contains(&id) {
                                let _ = s.vault.create(id.clone(), &format!("# {}\n", id.name()));
                            }
                            s.event_bus.emit(AppEvent::RequestOpenNote(id));
                            s.process_events();
                        }
                        s.command_palette_state.is_open = false;
                        s.command_palette_state.query.text.clear();
                    }),
            );
        } else {
            list = list.child(
                row().w_full().py(20.0).center().child(
                    text("No matching notes or commands")
                        .font(theme::ts_body())
                        .color(t.text_faint),
                ),
            );
        }
    } else {
        for (idx, entry) in entries.into_iter().enumerate() {
            let is_sel = idx == selected;
            let entry_clone = entry.clone();
            let row_el = match entry {
                PaletteEntry::Note(id, snippet) => {
                    let dot = theme::note_kind_color(id.as_str(), t);
                    let mut inner = col().grow(1.0).min_w(0.0).gap(2.0).child(
                        text(id.name().to_string())
                            .font(TextStyle::new(13.0, if is_sel { 600.0 } else { 450.0 }))
                            .color(t.text)
                            .truncate(),
                    );
                    if let Some(snip) = snippet {
                        inner = inner.child(
                            text(snip)
                                .font(theme::ts_small())
                                .color(t.text_faint)
                                .truncate(),
                        );
                    }
                    row()
                        .key(format!("cp-note-{idx}"))
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(if is_sel {
                            t.accent_soft
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .child(el().size(6.0, 6.0).radius(3.0).fill(dot))
                        .child(inner)
                        .children(id.folder().map(|f| {
                            text(f.to_string())
                                .font(theme::ts_small())
                                .color(t.text_faint)
                        }))
                }
                PaletteEntry::ModuleCmd(cmd) => row()
                    .key(format!("cp-cmd-{idx}"))
                    .w_full()
                    .px(10.0)
                    .h(32.0)
                    .gap(8.0)
                    .center_y()
                    .radius(t.radius_sm)
                    .fill(if is_sel {
                        t.accent_soft
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .child(icon(&theme::ICON_BOLT, 13.0).color(t.accent_text))
                    .child(
                        text(cmd.title)
                            .font(theme::ts_body())
                            .color(t.text)
                            .grow(1.0)
                            .truncate(),
                    )
                    .children(cmd.shortcut.map(|sc| {
                        theme::pill(t, sc, t.field, t.text_faint)
                    })),
                PaletteEntry::CoreAction(_, label, shortcut) => row()
                    .key(format!("cp-core-{idx}"))
                    .w_full()
                    .px(10.0)
                    .h(32.0)
                    .gap(8.0)
                    .center_y()
                    .radius(t.radius_sm)
                    .fill(if is_sel {
                        t.accent_soft
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .child(icon(&theme::ICON_GEAR, 13.0).color(t.accent_text))
                    .child(
                        text(label)
                            .font(theme::ts_body())
                            .color(t.text)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(theme::pill(t, shortcut, t.field, t.text_faint)),
            };

            list = list.child(row_el.on_press(move |s: &mut AppShell| {
                trigger_entry(s, entry_clone.clone());
            }));
        }
    }

    let hint = row()
        .w_full()
        .pt(6.0)
        .gap(12.0)
        .center_y()
        .child(text("↑↓ navigate · Enter open · > commands · Esc close").font(theme::ts_small()).color(t.text_faint));

    let card = col()
        .key("command-palette-card")
        .w(560.0)
        .max_w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(t.radius_lg)
        .fill(t.card)
        .border(1.0, t.card_border)
        .shadow(12.0, 32.0, t.shadow)
        .role("dialog")
        .modal(true, |s: &mut AppShell| {
            s.command_palette_state.is_open = false;
            s.command_palette_state.query.text.clear();
        })
        .child(search_bar)
        .child(list)
        .child(theme::hairline_h(t))
        .child(hint);

    Some(
        col()
            .key("command-palette-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(theme::rgba(0, 0, 0, 140))
            .pt(if shell.is_compact_layout() { 56.0 } else { 90.0 })
            .px(12.0)
            .items_center()
            .child(card),
    )
}
