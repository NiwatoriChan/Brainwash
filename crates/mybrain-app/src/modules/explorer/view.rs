//! Declarative Rune sidebar view for the File Explorer module.
//!
//! File types, quick-create header actions, active file highlights, and hidden
//! module-owned notes are all discovered dynamically via `ModuleRegistry`.

use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, el, icon, row, text, text_input};

use crate::modules::explorer::ExplorerModule;
use crate::modules::explorer::tree::{
    ExplorerContextMenu, ExplorerContextTarget, FolderFileEntry, FolderNode,
};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl ExplorerModule {
    pub(super) fn render_side_panel(&self, shell: &AppShell, t: &Tokens) -> El {
        let handlers = shell.modules.enabled_file_handlers();

        let menu_open_here = shell.dialogs_state.new_file_menu.as_ref().is_some_and(|st| {
            st.anchor == crate::shell::new_file_menu::NewFileMenuAnchor::ExplorerHeader
                && st.folder.is_none()
        });

        let mut header = row()
            .w_full()
            .h(34.0)
            .px(10.0)
            .gap(4.0)
            .center_y()
            .child(
                text("EXPLORER")
                    .font(theme::ts_caption())
                    .color(t.text_faint)
                    .grow(1.0),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_PLUS,
                    13.0,
                    24.0,
                    if menu_open_here {
                        t.accent_text
                    } else {
                        t.text_dim
                    },
                    "New file…",
                )
                .key("explorer-new-btn")
                .on_press(|s: &mut AppShell| {
                    if let Some(m) = s.module_mut::<Self>() {
                        m.context_menu = None;
                    }
                    crate::shell::new_file_menu::open_or_toggle(
                        s,
                        crate::shell::new_file_menu::NewFileMenuAnchor::ExplorerHeader,
                        None,
                    );
                }),
            );

        header = header
            .child(
                theme::icon_button(t, &theme::ICON_FOLDER, 13.0, 24.0, t.text_dim, "New folder")
                    .on_press(|s: &mut AppShell| {
                        s.dialogs_state.new_folder_parent = None;
                        s.dialogs_state.show_new_folder = true;
                        s.dialogs_state.new_folder_name.focused = true;
                    }),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_SIDEBAR,
                    13.0,
                    24.0,
                    t.text_dim,
                    "Collapse sidebar (Ctrl+B)",
                )
                .on_press(|s: &mut AppShell| {
                    s.active_side_plugin = None;
                }),
            );

        let search_bar = row()
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(t.radius_sm)
            .fill(t.field)
            .border(1.0, t.field_border)
            .child(icon(&theme::ICON_SEARCH, 12.5).color(t.text_faint))
            .child(
                text_input(&self.search_query, theme::ts_small())
                    .key("explorer-search")
                    .single_line()
                    .grow(1.0)
                    .color(t.text)
                    .placeholder("Search notes…", t.text_faint)
                    .label("Filter notes")
                    .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.search_query)),
            )
            .children((!self.search_query.text.is_empty()).then(|| {
                theme::icon_button(t, &theme::ICON_CLOSE, 11.0, 18.0, t.text_dim, "Clear")
                    .on_press(sdk::on_module::<Self>(|m| m.search_query.text.clear()))
            }));

        let query = self.search_query.text.trim();
        let mut tree_col = col()
            .key("explorer-tree")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(2.0)
            .pb(12.0)
            .scroll(ScrollSpec { stick_bottom: false });

        if !query.is_empty() {
            let hits = shell.vault.search(query);
            if hits.is_empty() {
                tree_col = tree_col.child(
                    row().w_full().py(16.0).center().child(
                        text("No matches").font(theme::ts_small()).color(t.text_faint),
                    ),
                );
            } else {
                for hit in hits {
                    let is_sel = shell.active_note.as_ref() == Some(&hit.id);
                    let dot = shell
                        .get_note_color(&hit.id)
                        .unwrap_or_else(|| theme::note_kind_color(hit.id.as_str(), t));
                    let em = shell.get_note_emoji(&hit.id);
                    let id_click = hit.id.clone();
                    let id_ctx = hit.id.clone();
                    let row_el = theme::list_row(
                        t,
                        hit.id.name(),
                        is_sel,
                        Some(dot),
                        em.as_deref(),
                        hit.id.folder(),
                        0.0,
                    )
                    .on_press(move |s: &mut AppShell| {
                        s.event_bus.emit(AppEvent::RequestOpenNote(id_click.clone()));
                        s.process_events();
                    })
                    .on_secondary_press(move |s: &mut AppShell, p, _| {
                        if let Some(m) = s.module_mut::<Self>() {
                            m.context_menu = Some(ExplorerContextMenu {
                                target: ExplorerContextTarget::Note(id_ctx.clone()),
                                pos: [p.x, p.y],
                            });
                        }
                    });
                    tree_col = tree_col.child(row_el);
                    if let Some(snip) = hit.snippet {
                        tree_col = tree_col.child(
                            el().w_full().pl(20.0).pr(8.0).pb(4.0).child(
                                text(snip)
                                    .font(TextStyle::new(10.5, 400.0))
                                    .color(t.text_faint)
                                    .truncate(),
                            ),
                        );
                    }
                }
            }
        } else {
            let pinned: Vec<NoteId> = shell
                .settings
                .pinned_notes
                .iter()
                .filter_map(|p| NoteId::new(p).ok())
                .filter(|id| shell.vault.contains(id))
                .collect();

            if !pinned.is_empty() {
                tree_col = tree_col.child(
                    row()
                        .w_full()
                        .px(8.0)
                        .pt(6.0)
                        .pb(2.0)
                        .gap(4.0)
                        .center_y()
                        .child(icon(&theme::ICON_PIN, 10.5).color(t.accent_text))
                        .child(theme::section_label(t, "Pinned")),
                );
                for id in pinned {
                    let is_sel = shell.active_note.as_ref() == Some(&id);
                    let dot = shell
                        .get_note_color(&id)
                        .unwrap_or_else(|| theme::note_kind_color(id.as_str(), t));
                    let em = shell.get_note_emoji(&id);
                    let id_click = id.clone();
                    let id_ctx = id.clone();
                    tree_col = tree_col.child(
                        theme::list_row(t, id.name(), is_sel, Some(dot), em.as_deref(), None, 0.0)
                            .key(format!("pin-{}", id.as_str()))
                            .on_press(move |s: &mut AppShell| {
                                s.event_bus.emit(AppEvent::RequestOpenNote(id_click.clone()));
                                s.process_events();
                            })
                            .on_secondary_press(move |s: &mut AppShell, p, _| {
                                if let Some(m) = s.module_mut::<Self>() {
                                    m.context_menu = Some(ExplorerContextMenu {
                                        target: ExplorerContextTarget::Note(id_ctx.clone()),
                                        pos: [p.x, p.y],
                                    });
                                }
                            }),
                    );
                }
                tree_col = tree_col.child(el().w_full().py(4.0).px(8.0).child(theme::hairline_h(t)));
            }

            let mut tree = FolderNode::default();
            for folder in shell.vault.all_folders() {
                if !shell.is_reserved_special_folder(&folder) {
                    tree.ensure_folder(&folder);
                }
            }
            for note in shell.vault.notes() {
                if shell
                    .modules
                    .hides_note_from_explorer(&note.id, &shell.vault, &shell.settings)
                {
                    continue;
                }
                tree.insert_note(note.id.clone());
            }
            for (module_id, handler) in &handlers {
                for rel_path in shell.vault.list_files_matching(handler.extensions) {
                    tree.insert_file(
                        rel_path,
                        FolderFileEntry {
                            module_id,
                            handler: *handler,
                        },
                    );
                }
            }

            let mut items = Vec::new();
            self.render_folder_node(&tree, "", 0, shell, t, &mut items);
            tree_col = tree_col.children(items);
        }

        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(header)
            .child(el().w_full().px(8.0).pb(6.0).child(search_bar))
            .child(el().w_full().px(6.0).grow(1.0).min_h(0.0).child(tree_col))
    }

    fn render_folder_node(
        &self,
        node: &FolderNode,
        prefix: &str,
        depth: usize,
        shell: &AppShell,
        t: &Tokens,
        out: &mut Vec<El>,
    ) {
        let indent = (depth as f32) * 12.0;

        for (name, child) in &node.folders {
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let is_expanded = self.expanded_folders.contains(&rel);
            let folder_em = shell.get_folder_emoji(&rel);
            let folder_col = shell.get_folder_color(&rel).unwrap_or(t.text_dim);
            let rel_toggle = rel.clone();
            let rel_ctx = rel.clone();

            let mut r = row()
                .key(format!("folder-{rel}"))
                .w_full()
                .h(26.0)
                .pl(6.0 + indent)
                .pr(8.0)
                .gap(5.0)
                .center_y()
                .radius(t.radius_sm)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .child(
                    icon(
                        if is_expanded {
                            &theme::ICON_CHEVRON_DOWN
                        } else {
                            &theme::ICON_CHEVRON_RIGHT
                        },
                        11.0,
                    )
                    .color(t.text_faint),
                );

            if let Some(em) = folder_em {
                r = r.child(text(em).font(TextStyle::new(12.5, 400.0)));
            } else {
                r = r.child(icon(&theme::ICON_FOLDER, 13.0).color(folder_col));
            }

            r = r
                .child(
                    text(name.clone())
                        .font(TextStyle::new(13.0, 500.0))
                        .color(if shell.get_folder_color(&rel).is_some() {
                            folder_col
                        } else {
                            t.text
                        })
                        .grow(1.0)
                        .truncate(),
                )
                .on_press(sdk::on_module::<Self>(move |m| {
                    if m.expanded_folders.contains(&rel_toggle) {
                        m.expanded_folders.remove(&rel_toggle);
                    } else {
                        m.expanded_folders.insert(rel_toggle.clone());
                    }
                }))
                .on_secondary_press(move |s: &mut AppShell, p, _| {
                    if let Some(m) = s.module_mut::<Self>() {
                        m.context_menu = Some(ExplorerContextMenu {
                            target: ExplorerContextTarget::Folder(rel_ctx.clone()),
                            pos: [p.x, p.y],
                        });
                    }
                });

            out.push(r);

            if is_expanded {
                self.render_folder_node(child, &rel, depth + 1, shell, t, out);
            }
        }

        for note_id in &node.notes {
            let is_sel = shell.active_note.as_ref() == Some(note_id);
            let dot = shell
                .get_note_color(note_id)
                .unwrap_or_else(|| theme::note_kind_color(note_id.as_str(), t));
            let em = shell.get_note_emoji(note_id);
            let id_click = note_id.clone();
            let id_ctx = note_id.clone();
            let title = note_id.name();

            out.push(
                theme::list_row(t, title, is_sel, Some(dot), em.as_deref(), None, indent)
                    .key(format!("note-{}", note_id.as_str()))
                    .on_press(move |s: &mut AppShell| {
                        s.event_bus.emit(AppEvent::RequestOpenNote(id_click.clone()));
                        s.process_events();
                    })
                    .on_secondary_press(move |s: &mut AppShell, p, _| {
                        if let Some(m) = s.module_mut::<Self>() {
                            m.context_menu = Some(ExplorerContextMenu {
                                target: ExplorerContextTarget::Note(id_ctx.clone()),
                                pos: [p.x, p.y],
                            });
                        }
                    }),
            );
        }

        for (rel_path, entry) in &node.files {
            let name = rel_path
                .rsplit('/')
                .next()
                .unwrap_or(rel_path)
                .to_string();
            let path_click = rel_path.clone();
            let path_ctx = rel_path.clone();
            let ic = entry.handler.icon.resolve();
            let badge = entry.handler.badge;
            let is_active = shell.active_main_plugin.as_deref() == Some(entry.module_id)
                && shell.modules.active_file_for(entry.module_id) == Some(rel_path.as_str());

            out.push(
                row()
                    .key(format!("file-{rel_path}"))
                    .w_full()
                    .h(26.0)
                    .pl(8.0 + indent)
                    .pr(8.0)
                    .gap(6.0)
                    .center_y()
                    .radius(t.radius_sm)
                    .fill(if is_active {
                        t.accent_soft
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .child(icon(ic, 12.5).color(t.accent_text))
                    .child(
                        text(name)
                            .font(TextStyle::new(12.5, if is_active { 550.0 } else { 400.0 }))
                            .color(if is_active { t.text } else { t.text_dim })
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(text(badge).font(TextStyle::new(10.0, 400.0)).color(t.text_faint))
                    .on_press(move |s: &mut AppShell| {
                        s.event_bus
                            .emit(AppEvent::RequestOpenFile(path_click.clone()));
                        s.process_events();
                    })
                    .on_secondary_press(move |s: &mut AppShell, p, _| {
                        if let Some(m) = s.module_mut::<Self>() {
                            m.context_menu = Some(ExplorerContextMenu {
                                target: ExplorerContextTarget::File(path_ctx.clone()),
                                pos: [p.x, p.y],
                            });
                        }
                    }),
            );
        }
    }
}
