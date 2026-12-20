//! Top tool and page navigation bar for the Drawing module.

use mybrain_core::drawing::NotefulPage;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, el, row, text};

use crate::modules::drawing::state::{ActiveTool, DrawingModule};
use crate::modules::sdk;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn view_toolbar(&self, t: &Tokens) -> El {
        let tool_btn = |label: &'static str, tool: ActiveTool| {
            let active = self.active_tool == tool;
            row()
                .px(8.0)
                .h(26.0)
                .center()
                .radius(t.radius_sm)
                .fill(if active {
                    t.accent_soft
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        t.accent
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .child(
                    text(label)
                        .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                        .color(if active { t.accent_text } else { t.text_dim }),
                )
                .on_press(sdk::on_module::<Self>(move |m| {
                    m.active_tool = tool;
                }))
        };

        let page_total = self.doc.pages.len().max(1);
        let page_cur = self.active_page_idx + 1;

        row()
            .key("drawing-toolbar")
            .w_full()
            .h(40.0)
            .px(10.0)
            .gap(4.0)
            .center_y()
            .fill(t.dock)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(tool_btn("Pen", ActiveTool::Pen))
            .child(tool_btn("Highlight", ActiveTool::Highlighter))
            .child(tool_btn("Eraser", ActiveTool::Eraser))
            .child(tool_btn("Tape", ActiveTool::Tape))
            .child(tool_btn("Shape", ActiveTool::Shape))
            .child(tool_btn("Laser", ActiveTool::Laser))
            .child(tool_btn("Hand", ActiveTool::Hand))
            .child(el().w(1.0).h(16.0).mx(4.0).fill(t.separator))
            .child(
                theme::icon_button(t, &theme::ICON_UNDO, 13.0, 26.0, t.text_dim, "Undo")
                    .on_press(sdk::on_module::<Self>(|m| m.undo())),
            )
            .child(
                theme::icon_button(t, &theme::ICON_REDO, 13.0, 26.0, t.text_dim, "Redo")
                    .on_press(sdk::on_module::<Self>(|m| m.redo())),
            )
            .child(el().w(1.0).h(16.0).mx(4.0).fill(t.separator))
            .child(
                theme::icon_button(
                    t,
                    if self.night_mode {
                        &theme::ICON_SUN
                    } else {
                        &theme::ICON_MOON
                    },
                    13.0,
                    26.0,
                    t.text_dim,
                    "Toggle Night Mode",
                )
                .on_press(sdk::on_module::<Self>(|m| {
                    m.night_mode = !m.night_mode;
                })),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_LAYERS,
                    13.0,
                    26.0,
                    if self.show_layers_drawer {
                        t.accent_text
                    } else {
                        t.text_dim
                    },
                    "Toggle Layers (Ctrl+L)",
                )
                .on_press(sdk::on_module::<Self>(|m| {
                    m.show_layers_drawer = !m.show_layers_drawer;
                })),
            )
            .child(
                theme::icon_button(t, &theme::ICON_PDF, 13.0, 26.0, t.text_dim, "Import PDF")
                    .on_press(sdk::on_module::<Self>(|m| {
                        m.show_import_pdf_dialog = true;
                    })),
            )
            .child(el().grow(1.0))
            .child(
                theme::ghost_button(t, "◀", t.text_dim).on_press(sdk::on_module::<Self>(|m| {
                    m.active_page_idx = m.active_page_idx.saturating_sub(1);
                })),
            )
            .child(
                text(format!("{page_cur} / {page_total}"))
                    .font(theme::ts_mono(11.0))
                    .color(t.text_dim),
            )
            .child(
                theme::ghost_button(t, "▶", t.text_dim).on_press(sdk::on_module::<Self>(|m| {
                    let max = m.doc.pages.len().saturating_sub(1);
                    m.active_page_idx = (m.active_page_idx + 1).min(max);
                })),
            )
            .child(
                theme::secondary_button(t, "+ Page")
                    .h(24.0)
                    .on_press(sdk::on_module::<Self>(|m| {
                        let mut new_page = NotefulPage::new(612.0, 792.0);
                        if let Some(last) = m.doc.pages.last() {
                            new_page.template = last.template.clone();
                            new_page.paper_color = last.paper_color;
                        }
                        m.doc.pages.push(new_page);
                        m.active_page_idx = m.doc.pages.len() - 1;
                        m.dirty = true;
                    })),
            )
            .child(
                theme::primary_button(t, "Save")
                    .h(24.0)
                    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                        m.save_document(ctx);
                    })),
            )
    }
}
