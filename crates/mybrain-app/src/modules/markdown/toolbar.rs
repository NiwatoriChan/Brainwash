//! Formatting toolbar for the Markdown editor.

use rune::{Cursor, El, ScrollSpec, TextStyle, el, row, text};

use crate::modules::markdown::state::MarkdownModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::Tokens;

impl MarkdownModule {
    pub(super) fn view_toolbar(&self, t: &Tokens) -> El {
        let btn = |label: &'static str, help: &'static str, on_click: fn(&mut MarkdownModule)| {
            row()
                .px(7.0)
                .h(24.0)
                .center()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .help(help)
                .child(text(label).font(TextStyle::new(11.5, 550.0)).color(t.text_dim))
                .on_press(sdk::on_module::<Self>(on_click))
        };

        let _ = std::marker::PhantomData::<AppShell>;

        row()
            .key("md-toolbar")
            .w_full()
            .h(34.0)
            .px(10.0)
            .gap(3.0)
            .center_y()
            .fill(t.dock)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(btn("H1", "Heading 1", |m| m.insert_at_cursor("\n# ")))
            .child(btn("H2", "Heading 2", |m| m.insert_at_cursor("\n## ")))
            .child(btn("H3", "Heading 3", |m| m.insert_at_cursor("\n### ")))
            .child(el().w(1.0).h(14.0).mx(3.0).fill(t.separator))
            .child(btn("B", "Bold", |m| m.apply_inline_format("**", "**", "bold")))
            .child(btn("I", "Italic", |m| m.apply_inline_format("*", "*", "italic")))
            .child(btn("S", "Strikethrough", |m| m.apply_inline_format("~~", "~~", "strike")))
            .child(btn("</>", "Inline Code", |m| m.apply_inline_format("`", "`", "code")))
            .child(el().w(1.0).h(14.0).mx(3.0).fill(t.separator))
            .child(btn("• List", "Bullet list", |m| m.insert_at_cursor("\n- ")))
            .child(btn("1. List", "Numbered list", |m| m.insert_at_cursor("\n1. ")))
            .child(btn("☐ Task", "Task checkbox", |m| m.insert_at_cursor("\n- [ ] ")))
            .child(el().w(1.0).h(14.0).mx(3.0).fill(t.separator))
            .child(btn("[[Link]]", "Wiki link", |m| m.apply_inline_format("[[", "]]", "Note")))
            .child(btn("Image", "Insert image", |m| {
                m.show_insert_image_dialog = true;
            }))
            .child(btn("Table", "Insert table", |m| {
                m.show_insert_table_dialog = true;
            }))
            .child(btn("Callout", "Insert callout", |m| {
                m.insert_at_cursor("\n> [!NOTE]\n> Callout text\n");
            }))
            .child(btn("Event", "Insert event block", |m| {
                let d = mybrain_core::daily::today();
                m.insert_at_cursor(&format!(
                    "\n```event\ntitle: New Event\ndate: {d}\nstart: 09:00\nend: 10:00\n```\n"
                ));
            }))
            .child(btn("Query", "Insert task query block", |m| {
                m.insert_at_cursor("\n```query\ntodo\n```\n");
            }))
            .child(btn("—", "Divider", |m| m.insert_at_cursor("\n---\n")))
    }
}
