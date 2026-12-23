//! New Drawing Document and Import PDF modal dialogs for the Drawing module.

use std::path::PathBuf;

use mybrain_core::drawing::{
    BackgroundTemplate, NotefulDocument, NotefulPage, PaperColor, PaperOrientation,
};
use rune::{Color, Cursor, El, TextStyle, col, el, row, text, text_input};

use crate::modules::drawing::pdf::inspect_pdf_file;
use crate::modules::drawing::state::{DrawingModule, template_presets};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn render_modals(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        if self.show_new_notebook_dialog {
            let presets = template_presets();
            let mut tpl_grid = col().w_full().gap(5.0);
            for (row_idx, chunk) in presets.chunks(3).enumerate() {
                let mut r = row().w_full().gap(5.0);
                for (col_idx, (label, _)) in chunk.iter().enumerate() {
                    let idx = row_idx * 3 + col_idx;
                    let active = self.new_doc_template_idx == idx;
                    r = r.child(
                        row()
                            .grow(1.0)
                            .h(28.0)
                            .center()
                            .radius(t.radius_sm)
                            .fill(if active { t.accent_soft } else { t.field })
                            .border(1.0, if active { t.accent } else { t.field_border })
                            .hover(if active { t.accent_soft } else { t.hover })
                            .cursor(Cursor::Pointer)
                            .role("button")
                            .label(format!("{label} template"))
                            .child(
                                text(*label)
                                    .font(TextStyle::new(12.0, if active { 600.0 } else { 450.0 }))
                                    .color(if active { t.accent_text } else { t.text_dim }),
                            )
                            .on_press(sdk::on_module::<Self>(move |m| {
                                m.new_doc_template_idx = idx;
                            })),
                    );
                }
                tpl_grid = tpl_grid.child(r);
            }

            let paper_options: [(PaperColor, &'static str, Color); 4] = [
                (PaperColor::White, "White", Color::WHITE),
                (PaperColor::Cream, "Cream", theme::rgb(252, 248, 235)),
                (PaperColor::Sepia, "Sepia", theme::rgb(245, 235, 212)),
                (PaperColor::Dark, "Dark", theme::rgb(30, 32, 38)),
            ];
            let mut paper_row = row().w_full().gap(6.0);
            for (paper, label, swatch) in paper_options {
                let active = self.new_doc_paper == paper;
                paper_row = paper_row.child(
                    row()
                        .grow(1.0)
                        .h(28.0)
                        .px(8.0)
                        .gap(6.0)
                        .center()
                        .radius(t.radius_sm)
                        .fill(if active { t.accent_soft } else { t.field })
                        .border(1.0, if active { t.accent } else { t.field_border })
                        .hover(if active { t.accent_soft } else { t.hover })
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(format!("{label} paper"))
                        .child(
                            el().size(12.0, 12.0)
                                .radius(6.0)
                                .fill(swatch)
                                .border(1.0, theme::rgba(128, 128, 128, 120)),
                        )
                        .child(
                            text(label)
                                .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                                .color(if active { t.accent_text } else { t.text_dim }),
                        )
                        .on_press(sdk::on_module::<Self>(move |m| {
                            m.new_doc_paper = paper;
                        })),
                );
            }

            let orient_btn = |label: &'static str, orient: PaperOrientation| {
                let active = self.new_doc_orientation == orient;
                row()
                    .grow(1.0)
                    .h(28.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(if active { t.accent_soft } else { t.field })
                    .border(1.0, if active { t.accent } else { t.field_border })
                    .hover(if active { t.accent_soft } else { t.hover })
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(label)
                    .child(
                        text(label)
                            .font(TextStyle::new(12.0, if active { 600.0 } else { 450.0 }))
                            .color(if active { t.accent_text } else { t.text_dim }),
                    )
                    .on_press(sdk::on_module::<Self>(move |m| {
                        m.new_doc_orientation = orient;
                    }))
            };

            let content = col()
                .w_full()
                .gap(12.0)
                .child(
                    text("New Drawing Document")
                        .font(theme::ts_heading())
                        .color(t.text),
                )
                .child(
                    el().w_full()
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .border(1.0, t.field_border)
                        .child(
                            text_input(&self.new_doc_title, theme::ts_body())
                                .key("drawing-new-title")
                                .single_line()
                                .w_full()
                                .color(t.text)
                                .label("Document title")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.new_doc_title)),
                        ),
                )
                .child(col().w_full().gap(5.0).child(theme::section_label(t, "Template")).child(tpl_grid))
                .child(col().w_full().gap(5.0).child(theme::section_label(t, "Paper")).child(paper_row))
                .child(
                    col()
                        .w_full()
                        .gap(5.0)
                        .child(theme::section_label(t, "Orientation"))
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .child(orient_btn("Portrait", PaperOrientation::Portrait))
                                .child(orient_btn("Landscape", PaperOrientation::Landscape)),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            theme::secondary_button(t, "Cancel")
                                .on_press(sdk::on_module::<Self>(|m| {
                                    m.show_new_notebook_dialog = false;
                                })),
                        )
                        .child(theme::primary_button(t, "Create").on_press(
                            sdk::on_module_ctx::<Self>(|m, ctx| {
                                let title = m.new_doc_title.text.trim().to_string();
                                let title = if title.is_empty() {
                                    "Untitled Drawing".into()
                                } else {
                                    title
                                };
                                let rel = crate::modules::drawing::resolve_unique_drawing_path_in_folder(
                                    ctx.vault.root(),
                                    m.new_doc_folder.as_deref(),
                                    &title,
                                );
                                if let Some(parent) = ctx.vault.root().join(&rel).parent() {
                                    let _ = std::fs::create_dir_all(parent);
                                }
                                let mut doc = NotefulDocument::new(&title);
                                let tpl = template_presets()
                                    .get(m.new_doc_template_idx)
                                    .map(|(_, tp)| tp.clone())
                                    .unwrap_or(BackgroundTemplate::Blank);
                                if let Some(page) = doc.pages.get_mut(0) {
                                    page.template = tpl;
                                    page.paper_color = m.new_doc_paper;
                                    page.orientation = m.new_doc_orientation;
                                    if m.new_doc_orientation == PaperOrientation::Landscape {
                                        page.width = 842.0;
                                        page.height = 595.0;
                                    } else {
                                        page.width = 595.0;
                                        page.height = 842.0;
                                    }
                                }
                                m.doc = doc;
                                m.active_path = Some(rel.clone());
                                if !m.open_tabs.contains(&rel) {
                                    m.open_tabs.push(rel);
                                }
                                m.active_page_idx = 0;
                                m.selection.clear();
                                m.editing_text_id = None;
                                m.has_fitted_initial = false;
                                m.dirty = true;
                                m.new_doc_folder = None;
                                m.show_new_notebook_dialog = false;
                                m.save_document(ctx);
                            }),
                        )),
                );
            return Some(theme::modal_overlay(
                "drawing-new-modal",
                440.0,
                t,
                content,
                sdk::on_module::<Self>(|m| m.show_new_notebook_dialog = false),
            ));
        }

        if self.show_import_pdf_dialog {
            let info_text = match self.pdf_import_info {
                Some((pages, w, h)) => format!("Detected {pages} pages ({w:.0} × {h:.0} pt)"),
                None => "Enter a PDF path or drag & drop a PDF straight onto the canvas. Multi-page rendering uses poppler-utils (pdftoppm) when available.".into(),
            };
            let content = col()
                .w_full()
                .gap(12.0)
                .child(text("Import PDF").font(theme::ts_heading()).color(t.text))
                .child(
                    el().w_full()
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(t.field)
                        .border(1.0, t.field_border)
                        .child(
                            text_input(&self.pdf_path_input, theme::ts_mono(12.0))
                                .key("drawing-pdf-path")
                                .single_line()
                                .w_full()
                                .color(t.text)
                                .placeholder("/path/to/document.pdf", t.text_faint)
                                .label("PDF file path")
                                .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.pdf_path_input)),
                        ),
                )
                .child(
                    text(info_text)
                        .font(theme::ts_small())
                        .color(t.text_dim)
                        .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(
                            theme::secondary_button(t, "Cancel")
                                .on_press(sdk::on_module::<Self>(|m| {
                                    m.show_import_pdf_dialog = false;
                                })),
                        )
                        .child(theme::primary_button(t, "Import").on_press(
                            sdk::on_module_ctx::<Self>(|m, ctx| {
                                let raw = m.pdf_path_input.text.trim().to_string();
                                if !raw.is_empty() {
                                    let path = PathBuf::from(&raw);
                                    let (pages, w, h) =
                                        inspect_pdf_file(&path).unwrap_or((1, 612.0, 792.0));
                                    let first_new_idx = m.doc.pages.len();
                                    for page_no in 1..=pages.min(200) {
                                        m.doc.pages.push(NotefulPage::new_pdf_page(
                                            &raw, page_no, pages, w, h,
                                        ));
                                    }
                                    m.active_page_idx = first_new_idx;
                                    m.has_fitted_initial = false;
                                    m.selection.clear();
                                    m.needs_pdf_load = true;
                                    m.load_active_pdf_if_needed(ctx.vault.root());
                                    m.dirty = true;
                                }
                                m.show_import_pdf_dialog = false;
                            }),
                        )),
                );
            return Some(theme::modal_overlay(
                "drawing-import-pdf-modal",
                460.0,
                t,
                content,
                sdk::on_module::<Self>(|m| m.show_import_pdf_dialog = false),
            ));
        }

        None
    }
}
