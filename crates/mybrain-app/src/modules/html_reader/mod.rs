//! HTML Reader module (`core.html_reader`) for live websites and local `.html` files.

mod actions;
mod document_view;
mod dom;
mod extract;
mod home;
pub mod loader;
mod markdown;
pub mod parser;
pub mod state;
pub mod url;
mod view;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use rune::{El, Icon, Key};

use crate::modules::{
    FileHandler, Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleShortcut,
    ModuleViewType, RibbonButton, RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::Tokens;

pub use state::{Bookmark, HtmlReaderConfig, HtmlReaderModule, HtmlSource, ReaderMode};

pub const ID: &str = "core.html_reader";

pub static ICON_HTML_READER: Icon = Icon {
    name: "bw-html-reader",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="5.8" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M2.5 8H13.5M8 2.2C9.6 3.9 10.4 5.9 10.4 8C10.4 10.1 9.6 12.1 8 13.8M8 2.2C6.4 3.9 5.6 5.9 5.6 8C5.6 10.1 6.4 12.1 8 13.8" stroke="currentColor" stroke-width="1.15" fill="none"/>"#,
};

const FILE_HANDLERS: &[FileHandler] = &[FileHandler {
    extensions: &[".html", ".htm"],
    badge: "html",
    icon: ModuleIcon::Svg(&ICON_HTML_READER),
    create_label: Some("New HTML page"),
    header_create_command: None,
    header_create_tooltip: None,
}];

impl Module for HtmlReaderModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &["core.web", "core.html"],
            name: "HTML Reader",
            version: "0.2.0",
            description: "Read live websites and local .html files in Reader, Full, or Source mode and clip pages to Markdown notes.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Svg(&ICON_HTML_READER),
                tooltip: "HTML Reader (Ctrl+5)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 75,
            }),
            file_handlers: FILE_HANDLERS,
            default_enabled: true,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_enable(&mut self, ctx: &mut ModuleContext) {
        self.load_config(ctx.settings);
    }

    fn on_disable(&mut self, ctx: &mut ModuleContext) {
        self.cancel_loading();
        self.save_config(ctx);
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![
            ModuleCommand {
                id: "html.open".into(),
                title: "Open HTML Reader".into(),
                shortcut: Some("Ctrl+5".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "html.focus_url".into(),
                title: "HTML Reader: Focus Address Bar".into(),
                shortcut: Some("Ctrl+L".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "html.reload".into(),
                title: "HTML Reader: Reload Page".into(),
                shortcut: Some("Ctrl+R".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "html.back".into(),
                title: "HTML Reader: Back".into(),
                shortcut: Some("Alt+Left".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "html.forward".into(),
                title: "HTML Reader: Forward".into(),
                shortcut: Some("Alt+Right".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "html.toggle_mode".into(),
                title: "HTML Reader: Cycle Reader / Full / Source Mode".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "html.save_note".into(),
                title: "HTML Reader: Clip Page to Markdown Note".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "html.save_html".into(),
                title: "HTML Reader: Save Web Page as .html in Vault".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "html.new_file".into(),
                title: "New HTML Page".into(),
                shortcut: None,
                module_id: ID,
            },
        ]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![
            ModuleShortcut::cmd('5', "html.open"),
            ModuleShortcut::cmd('l', "html.focus_url").when_active(),
            ModuleShortcut::cmd('r', "html.reload").when_active(),
            ModuleShortcut::alt_special(Key::Left, "html.back").when_active(),
            ModuleShortcut::alt_special(Key::Right, "html.forward").when_active(),
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "html.open" => ctx.activate_module(ID),
            "html.focus_url" => {
                self.url_input.focused = true;
                ctx.activate_module(ID);
            }
            "html.reload" => self.reload(ctx),
            "html.back" => self.go_back(ctx),
            "html.forward" => self.go_forward(ctx),
            "html.toggle_mode" => self.cycle_mode(ctx.vault.root()),
            "html.save_note" => self.save_as_markdown_note(ctx),
            "html.save_html" => self.save_html_to_vault(ctx),
            "html.new_file" => self.create_html_file(None, ctx),
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        if matches!(event, AppEvent::VaultReloaded) {
            self.load_config(ctx.settings);
            if matches!(self.source, Some(HtmlSource::VaultFile(_))) {
                self.reload(ctx);
            }
        }
    }

    fn on_poll(&mut self, _t: f32, _is_active: bool, ctx: &mut ModuleContext) -> bool {
        let fetched = self.poll_fetch_results(ctx);
        let imgs = self.poll_loaded_images();
        fetched || imgs
    }

    fn open_file(&mut self, rel_path: &str, ctx: &mut ModuleContext) -> bool {
        self.open_vault_file(rel_path, ctx, true)
    }

    fn create_file_in_folder(&mut self, folder: Option<&str>, ctx: &mut ModuleContext) {
        self.create_html_file(folder, ctx);
    }

    fn active_file(&self) -> Option<&str> {
        match self.source.as_ref() {
            Some(HtmlSource::VaultFile(rel)) => Some(rel.as_str()),
            _ => None,
        }
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }

    fn view_settings(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_settings(shell, t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use mybrain_core::note::NoteId;
    use rune::{Env, Runtime};

    #[test]
    fn test_html_reader_opens_vault_html_and_follows_relative_link_with_history() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("page1.html"),
            r#"<html><head><title>First Page</title></head><body><p>Go to <a href="page2.html">Second</a></p></body></html>"#,
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("page2.html"),
            r#"<html><head><title>Second Page</title></head><body><p>Arrived on page two.</p></body></html>"#,
        )
        .unwrap();

        let mut shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
        shell
            .event_bus
            .emit(AppEvent::RequestOpenFile("page1.html".into()));
        shell.process_events();

        assert_eq!(shell.active_main_plugin.as_deref(), Some(ID));
        assert_eq!(
            shell
                .module::<HtmlReaderModule>()
                .unwrap()
                .document
                .as_ref()
                .unwrap()
                .title,
            "First Page"
        );

        shell.with_module_mut::<HtmlReaderModule, _>(|m, ctx| m.follow_link("page2.html", ctx));
        assert_eq!(
            shell
                .module::<HtmlReaderModule>()
                .unwrap()
                .document
                .as_ref()
                .unwrap()
                .title,
            "Second Page"
        );
        assert!(shell.module::<HtmlReaderModule>().unwrap().can_go_back());

        shell.with_module_mut::<HtmlReaderModule, _>(|m, ctx| m.go_back(ctx));
        assert_eq!(
            shell
                .module::<HtmlReaderModule>()
                .unwrap()
                .document
                .as_ref()
                .unwrap()
                .title,
            "First Page"
        );
        assert!(shell.module::<HtmlReaderModule>().unwrap().can_go_forward());

        shell.with_module_mut::<HtmlReaderModule, _>(|m, ctx| m.go_forward(ctx));
        assert_eq!(
            shell
                .module::<HtmlReaderModule>()
                .unwrap()
                .document
                .as_ref()
                .unwrap()
                .title,
            "Second Page"
        );
    }

    #[test]
    fn test_html_reader_clips_to_markdown_note_and_saves_html() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("clip.html"),
            r#"<html><head><title>Clipped Story</title></head><body><h1>Clipped Story</h1><p>Hello <strong>Vault</strong>!</p></body></html>"#,
        )
        .unwrap();

        let mut shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
        shell
            .event_bus
            .emit(AppEvent::RequestOpenFile("clip.html".into()));
        shell.process_events();

        shell.with_module_mut::<HtmlReaderModule, _>(|m, ctx| {
            m.save_as_markdown_note(ctx);
            m.save_html_to_vault(ctx);
        });

        let expected_id = NoteId::new("Web Clips/Clipped Story").unwrap();
        let note = shell.vault.get(&expected_id).expect("clipped note saved");
        assert!(note.content.contains("title: \"Clipped Story\""));
        assert!(note.content.contains("Hello **Vault**!"));
        assert_eq!(shell.active_note.as_ref(), Some(&expected_id));
        assert_eq!(shell.active_main_plugin.as_deref(), Some("core.markdown"));
        assert!(tmp.path().join("Web Clips/Clipped Story.html").is_file());
    }

    #[test]
    fn test_html_reader_fetches_live_http_from_local_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req_buf = [0u8; 1024];
                let _ = stream.read(&mut req_buf);
                let body = r#"<!doctype html><html><head><title>Local &amp; Live</title></head><body><nav><a href="/skip">Menu</a></nav><article><h1>Live Heading</h1><p>This served article contains plenty of realistic text so reader mode cleanly selects the article element and strips navigation chrome.</p><p>Read <a href="more.html">more docs</a> here.</p></article></body></html>"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        let tmp = tempfile::tempdir().unwrap();
        let mut shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
        let url = format!("http://127.0.0.1:{port}/article.html");
        shell.with_module_mut::<HtmlReaderModule, _>(|m, ctx| m.open_input(&url, ctx));

        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            shell.poll(0.05);
            let m = shell.module::<HtmlReaderModule>().unwrap();
            if !m.loading {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = handle.join();

        let m = shell.module::<HtmlReaderModule>().unwrap();
        assert!(m.error.is_none(), "unexpected fetch error: {:?}", m.error);
        let doc = m.document.as_ref().expect("document parsed");
        assert_eq!(doc.title, "Local & Live");
        let md = parser::document_to_markdown(doc);
        assert!(md.contains("# Live Heading"));
        assert!(md.contains(&format!("http://127.0.0.1:{port}/more.html")));
        assert!(!md.contains("Menu"));
    }

    #[test]
    fn test_html_reader_headless_rune_ui() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("index.html"),
            r#"<html><head><title>Index</title></head><body><h1>Welcome</h1><p>Hello from local HTML.</p></body></html>"#,
        )
        .unwrap();

        let shell = AppShell::new(tmp.path().to_path_buf()).unwrap();
        let mut rt = Runtime::new(
            shell,
            AppShell::view,
            (1280.0, 820.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);

        let (rx, ry) = rt
            .find("ribbon-core.html_reader")
            .expect("html reader ribbon button");
        assert!(rt.presented("file-index.html").is_some());

        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(1.0 / 60.0);
        assert!(rt.presented("html-reader-scroll").is_some());
        assert!(rt.presented("html-reader-url-input").is_some());

        for (btn_key, expected_mode) in [
            ("html-reader-mode-full", ReaderMode::Full),
            ("html-reader-mode-source", ReaderMode::Source),
            ("html-reader-mode-reader", ReaderMode::Reader),
        ] {
            let (bx, by) = rt.find(btn_key).unwrap_or_else(|| panic!("missing {btn_key}"));
            rt.pointer_down(bx, by);
            rt.pointer_up(bx, by);
            rt.frame(1.0 / 60.0);
            assert_eq!(
                rt.state.module::<HtmlReaderModule>().unwrap().mode,
                expected_mode
            );
        }
    }
}
