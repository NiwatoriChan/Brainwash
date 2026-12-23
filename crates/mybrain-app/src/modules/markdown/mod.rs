//! Markdown editor and live preview module (`core.markdown`).

mod context_menu;
mod editor;
mod header;
mod images;
mod modals;
mod preview;
mod state;
pub mod syntax;
mod tabs;
mod toolbar;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use rune::{El, Key, TextEdit, col, el, row, text};

use crate::modules::{
    Module, ModuleCommand, ModuleContext, ModuleManifest, ModuleShortcut, ModuleViewType,
};
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

pub use state::{MarkdownModule, MarkdownPopover, ViewMode};
pub use syntax::{compute_smart_list_continuation, highlight_markdown_spans};

pub const ID: &str = "core.markdown";

impl MarkdownModule {
    fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let tab_bar = self.view_tab_bar(shell, t);

        let Some(ref active_id) = self.active_note else {
            return col()
                .w_full()
                .h_full()
                .min_h(0.0)
                .child(tab_bar)
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .center()
                        .gap(12.0)
                        .child(text("No note open").font(theme::ts_heading()).color(t.text_dim))
                        .child(
                            text("Select a note from the Explorer, press Ctrl+P to search, or create a new note.")
                                .font(theme::ts_body())
                                .color(t.text_faint),
                        )
                        .child(theme::primary_button(t, "+ New Note").on_press(
                            |s: &mut AppShell| {
                                s.dialogs_state.show_new_note = true;
                                s.dialogs_state.new_note_title.focused = true;
                            },
                        )),
                );
        };

        let header = self.view_note_header(shell, active_id, t);
        let toolbar = (self.view_mode != ViewMode::PreviewOnly)
            .then(|| self.view_toolbar(shell, t));

        let workspace = match self.view_mode {
            ViewMode::PreviewOnly => self.view_preview_pane(shell, active_id, t),
            ViewMode::EditOnly => self.view_editor_pane(shell, t),
            ViewMode::Split => row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .min_w(0.0)
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .min_h(0.0)
                        .h_full()
                        .border_sides([0.0, 1.0, 0.0, 0.0], t.separator)
                        .child(self.view_editor_pane(shell, t)),
                )
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .min_h(0.0)
                        .h_full()
                        .child(self.view_preview_pane(shell, active_id, t)),
                ),
        };

        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(tab_bar)
            .child(header)
            .children(toolbar)
            .child(el().w_full().grow(1.0).min_h(0.0).child(workspace))
    }
}

impl Module for MarkdownModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &[],
            name: "Markdown Notes",
            version: "0.2.0",
            description: "Multi-tab Markdown editor with live preview, wiki-links, tasks, callouts, and autosave.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: None,
            file_handlers: &[],
            default_enabled: true,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_disable(&mut self, ctx: &mut ModuleContext) {
        self.save_current(ctx.vault, ctx.index);
        self.sync_session_to_settings(ctx.settings);
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![
            ModuleCommand {
                id: "save_note".into(),
                title: "Save Current Note".into(),
                shortcut: Some("Ctrl+S".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "toggle_view_mode".into(),
                title: "Cycle Edit / Split / Preview".into(),
                shortcut: Some("Ctrl+E".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "close_tab".into(),
                title: "Close Current Tab".into(),
                shortcut: Some("Ctrl+W".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "cycle_tab".into(),
                title: "Next Open Tab".into(),
                shortcut: Some("Ctrl+Tab".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "open_markdown".into(),
                title: "Open Markdown Workspace".into(),
                shortcut: Some("Ctrl+1".into()),
                module_id: ID,
            },
        ]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![
            ModuleShortcut::cmd('1', "open_markdown"),
            ModuleShortcut::cmd('s', "save_note"),
            ModuleShortcut::cmd('w', "close_tab"),
            ModuleShortcut::cmd_special(Key::Tab, "cycle_tab"),
            ModuleShortcut::cmd('e', "toggle_view_mode"),
            ModuleShortcut::alt_special(Key::Left, "history_back"),
            ModuleShortcut::alt_special(Key::Right, "history_forward"),
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "save_note" => {
                self.save_current(ctx.vault, ctx.index);
                ctx.toast("Saved");
            }
            "toggle_view_mode" => {
                self.view_mode = match self.view_mode {
                    ViewMode::PreviewOnly => ViewMode::EditOnly,
                    ViewMode::EditOnly => ViewMode::Split,
                    ViewMode::Split => ViewMode::PreviewOnly,
                };
            }
            "close_tab" => {
                if let Some(id) = self.active_note.clone() {
                    self.close_tab(&id, ctx.vault, ctx.index);
                    ctx.set_active_note(self.active_note.clone());
                    self.sync_session_to_settings(ctx.settings);
                }
            }
            "cycle_tab" => {
                self.cycle_tab(ctx.vault, ctx.index);
                ctx.set_active_note(self.active_note.clone());
                self.sync_session_to_settings(ctx.settings);
            }
            "history_back" => {
                if self.history_idx > 0 {
                    self.history_idx -= 1;
                    let id = self.history[self.history_idx].clone();
                    self.open_note(id, ctx.vault, ctx.index, false);
                    ctx.set_active_note(self.active_note.clone());
                    self.sync_session_to_settings(ctx.settings);
                }
            }
            "history_forward" => {
                if self.history_idx + 1 < self.history.len() {
                    self.history_idx += 1;
                    let id = self.history[self.history_idx].clone();
                    self.open_note(id, ctx.vault, ctx.index, false);
                    ctx.set_active_note(self.active_note.clone());
                    self.sync_session_to_settings(ctx.settings);
                }
            }
            "open_markdown" => ctx.activate_module(ID),
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        match event {
            AppEvent::RequestOpenNote(id) => {
                self.open_note(id.clone(), ctx.vault, ctx.index, true);
                ctx.set_active_note(self.active_note.clone());
                self.sync_session_to_settings(ctx.settings);
                ctx.activate_module(ID);
            }
            AppEvent::NoteDeleted(id) => {
                self.open_tabs.retain(|t| t != id);
                if self.active_note.as_ref() == Some(id) {
                    self.active_note = None;
                    self.editor = TextEdit::new("");
                    self.editor_dirty = false;
                }
                self.sync_session_to_settings(ctx.settings);
            }
            AppEvent::NoteRenamed { old, new } => {
                for t in &mut self.open_tabs {
                    if t == old {
                        *t = new.clone();
                    }
                }
                if self.active_note.as_ref() == Some(old) {
                    self.active_note = Some(new.clone());
                }
                self.sync_session_to_settings(ctx.settings);
            }
            AppEvent::NoteModified(id) => {
                if self.active_note.as_ref() == Some(id) && !self.editor_dirty {
                    if let Some(n) = ctx.vault.get(id) {
                        self.editor = TextEdit::new(n.content.clone());
                        self.ensure_images_loaded(ctx.vault.root());
                    }
                }
            }
            AppEvent::InsertText(snippet) => {
                self.insert_at_cursor(snippet);
            }
            AppEvent::FlushPendingSaves => {
                self.save_current(ctx.vault, ctx.index);
                self.sync_session_to_settings(ctx.settings);
            }
            AppEvent::VaultReloaded => {
                self.image_cache.clear();
                self.loading_images.clear();
                self.missing_images.clear();
                if let Some(ref id) = self.active_note.clone() {
                    if let Some(note) = ctx.vault.get(id) {
                        self.editor = TextEdit::new(note.content.clone());
                        self.editor_dirty = false;
                        self.ensure_images_loaded(ctx.vault.root());
                    } else {
                        self.active_note = None;
                        self.editor = TextEdit::new("");
                        self.editor_dirty = false;
                    }
                }
            }
            _ => {}
        }
    }

    fn on_poll(&mut self, _t: f32, _is_active: bool, ctx: &mut ModuleContext) -> bool {
        let mut changed = self.poll_loaded_images();

        if ctx.settings.autosave_enabled && self.editor_dirty {
            if let Some(last) = self.last_edit_at {
                let delay = std::time::Duration::from_secs_f32(
                    ctx.settings.autosave_delay_secs.clamp(0.5, 30.0),
                );
                if last.elapsed() >= delay {
                    self.save_current(ctx.vault, ctx.index);
                    changed = true;
                }
            }
        }
        changed
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.context_menu.is_some() {
            self.context_menu = None;
            return true;
        }
        if self.show_insert_image_dialog {
            self.show_insert_image_dialog = false;
            return true;
        }
        if self.show_insert_table_dialog {
            self.show_insert_table_dialog = false;
            return true;
        }
        if self.open_popover.is_some() {
            self.open_popover = None;
            return true;
        }
        false
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }

    fn view_overlays(&self, shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
        if let Some(cm) = self.render_context_menu(shell, t) {
            overlays.push(cm);
        }
        if let Some(m) = self.render_modals(shell, t) {
            overlays.push(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use mybrain_core::note::NoteId;

    use super::*;
    use crate::modules::markdown::images::{parse_html_img, percent_decode, resolve_image_path};

    #[test]
    fn test_apply_inline_format() {
        let mut module = MarkdownModule::new();
        module.active_note = Some(NoteId::new("Doc").unwrap());
        module.editor = TextEdit::new("hello world");
        module.editor.set_selection(6, 11);
        module.apply_inline_format("**", "**", "bold");
        assert_eq!(module.editor.text, "hello **world**");
    }

    #[test]
    fn test_insert_table_and_image() {
        let mut module = MarkdownModule::new();
        module.active_note = Some(NoteId::new("Doc").unwrap());
        module.insert_table(2, 2);
        assert!(module.editor.text.contains("| Header 1 | Header 2 |"));
        module.insert_image("Logo", "https://example.com/logo.png");
        assert!(
            module
                .editor
                .text
                .contains("![Logo](https://example.com/logo.png)")
        );
    }

    #[test]
    fn test_markdown_syntax_highlighting_job() {
        let t = Tokens::for_kind(crate::theme::ThemeKind::default());
        let markdown = "# Title\n\n```rust\nlet x = 42;\n```\n\n- [ ] task\nSee [[OtherNote]]\n";
        let spans = highlight_markdown_spans(markdown, &t);
        assert!(!spans.is_empty());
    }

    #[test]
    fn test_smart_list_continuation() {
        assert_eq!(
            compute_smart_list_continuation("- First item", 12),
            Some(("\n- ".to_string(), 0))
        );
        assert_eq!(
            compute_smart_list_continuation("  - [x] Done", 12),
            Some(("\n  - [ ] ".to_string(), 0))
        );
        assert_eq!(
            compute_smart_list_continuation("3. Third", 8),
            Some(("\n4. ".to_string(), 0))
        );
        assert_eq!(
            compute_smart_list_continuation("- ", 2),
            Some((String::new(), 2))
        );
        assert_eq!(compute_smart_list_continuation("Plain line", 10), None);
    }

    #[test]
    fn test_parse_html_img() {
        let img = parse_html_img(
            r#"<img width="450" src="Joplin/.assets/abc.png" style="float:left"/>"#,
        )
        .unwrap();
        assert_eq!(img.src, "Joplin/.assets/abc.png");
        assert_eq!(img.width, Some(450.0));
        assert_eq!(img.alt, "");

        let img2 =
            parse_html_img(r#"<img src="https://example.com/a.png" alt="Example">"#).unwrap();
        assert_eq!(img2.src, "https://example.com/a.png");
        assert_eq!(img2.alt, "Example");
        assert_eq!(img2.width, None);

        assert!(parse_html_img("plain text").is_none());
        assert!(parse_html_img("<div>hi</div>").is_none());
    }

    #[test]
    fn test_percent_decode_and_remote_skip() {
        assert_eq!(
            percent_decode("My%20Folder/img%201.png"),
            "My Folder/img 1.png"
        );
        assert!(
            resolve_image_path(Path::new("/tmp"), None, "https://example.com/a.png").is_none()
        );
        assert!(resolve_image_path(Path::new("/tmp"), None, ":/unresolved").is_none());
    }
}
