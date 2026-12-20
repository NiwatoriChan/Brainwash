//! Context menu overlay for notes and folders in the File Explorer module.

use mybrain_core::events_bus::AppEvent;
use rune::{El, TextEdit, el};

use crate::modules::explorer::ExplorerModule;
use crate::modules::explorer::tree::ExplorerContextTarget;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl ExplorerModule {
    pub(super) fn render_context_menu(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        let menu = self.context_menu.as_ref()?;
        let items: Vec<El> = match &menu.target {
            ExplorerContextTarget::Note(id) => {
                let is_pinned = shell.settings.is_note_pinned(id.as_str());
                let id_pin = id.clone();
                let id_rename = id.clone();
                let id_icon = id.clone();
                let id_del = id.clone();
                vec![
                    theme::context_menu_item(
                        t,
                        Some(&theme::ICON_PIN),
                        if is_pinned { "Unpin note" } else { "Pin note" },
                        false,
                    )
                    .on_press(move |s: &mut AppShell| {
                        s.settings.toggle_pin_note(id_pin.as_str());
                        let _ = s.settings.save_to_file(&s.settings_path);
                        if let Some(m) = s.module_mut::<Self>() {
                            m.context_menu = None;
                        }
                    }),
                    theme::context_menu_item(t, Some(&theme::ICON_PENCIL), "Rename / Move…", false)
                        .on_press(move |s: &mut AppShell| {
                            s.dialogs_state.rename_target = Some(id_rename.clone());
                            s.dialogs_state.rename_new_name =
                                TextEdit::new(id_rename.as_str().to_string());
                            s.dialogs_state.rename_new_name.focused = true;
                            s.dialogs_state.show_rename_note = true;
                            if let Some(m) = s.module_mut::<Self>() {
                                m.context_menu = None;
                            }
                        }),
                    theme::context_menu_item(t, Some(&theme::ICON_IMAGE), "Set icon…", false)
                        .on_press(move |s: &mut AppShell| {
                            s.event_bus.emit(AppEvent::OpenModal(format!(
                                "emoji_note:{}",
                                id_icon.as_str()
                            )));
                            s.process_events();
                            if let Some(m) = s.module_mut::<Self>() {
                                m.context_menu = None;
                            }
                        }),
                    theme::context_menu_item(t, Some(&theme::ICON_TRASH), "Delete note", true)
                        .on_press(move |s: &mut AppShell| {
                            if s.vault.delete(&id_del).is_ok() {
                                s.index = mybrain_core::index::LinkIndex::build(&s.vault);
                                s.event_bus.emit(AppEvent::NoteDeleted(id_del.clone()));
                                s.process_events();
                                s.set_status("Note deleted");
                            }
                            if let Some(m) = s.module_mut::<Self>() {
                                m.context_menu = None;
                            }
                        }),
                ]
            }
            ExplorerContextTarget::Folder(path) => {
                let p_note = path.clone();
                let p_sub = path.clone();
                let p_icon = path.clone();
                let mut list = vec![
                    theme::context_menu_item(t, Some(&theme::ICON_PLUS), "New note here", false)
                        .on_press(move |s: &mut AppShell| {
                            s.dialogs_state.new_note_folder = Some(p_note.clone());
                            s.dialogs_state.show_new_note = true;
                            s.dialogs_state.new_note_title.focused = true;
                            if let Some(m) = s.module_mut::<Self>() {
                                m.context_menu = None;
                            }
                        }),
                    theme::context_menu_item(t, Some(&theme::ICON_FOLDER), "New subfolder", false)
                        .on_press(move |s: &mut AppShell| {
                            s.dialogs_state.new_folder_parent = Some(p_sub.clone());
                            s.dialogs_state.show_new_folder = true;
                            s.dialogs_state.new_folder_name.focused = true;
                            if let Some(m) = s.module_mut::<Self>() {
                                m.context_menu = None;
                            }
                        }),
                ];

                for (module_id, handler) in shell.modules.enabled_file_handlers() {
                    if let Some(label) = handler.create_label {
                        let folder = path.clone();
                        let mod_id = module_id;
                        let ic = handler.icon.resolve();
                        list.push(
                            theme::context_menu_item(t, Some(ic), label, false).on_press(
                                move |s: &mut AppShell| {
                                    let target_folder = folder.clone();
                                    s.with_module_ctx(|reg, ctx| {
                                        reg.create_file_in_folder(
                                            mod_id,
                                            Some(&target_folder),
                                            ctx,
                                        );
                                    });
                                    if let Some(m) = s.module_mut::<Self>() {
                                        m.context_menu = None;
                                    }
                                },
                            ),
                        );
                    }
                }

                list.push(
                    theme::context_menu_item(t, Some(&theme::ICON_IMAGE), "Set folder icon…", false)
                        .on_press(move |s: &mut AppShell| {
                            s.event_bus
                                .emit(AppEvent::OpenModal(format!("emoji_folder:{p_icon}")));
                            s.process_events();
                            if let Some(m) = s.module_mut::<Self>() {
                                m.context_menu = None;
                            }
                        }),
                );
                list
            }
        };

        Some(
            el().key("explorer-ctx-backdrop")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(sdk::on_module::<Self>(|m| m.context_menu = None))
                .child(theme::context_menu_shell(
                    "explorer-ctx-menu",
                    menu.pos,
                    t,
                    items,
                )),
        )
    }
}
