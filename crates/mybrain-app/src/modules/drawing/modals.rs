//! New Drawing Document and Import PDF modal dialogs for the Drawing module.

use std::path::PathBuf;

use mybrain_core::drawing::{NotefulDocument, NotefulPage};
use rune::{El, col, el, row, text, text_input};

use crate::modules::drawing::pdf::inspect_pdf_file;
use crate::modules::drawing::state::DrawingModule;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn render_modals(&self, _shell: &AppShell, t: &Tokens) -> Option<El> {
        if self.show_new_notebook_dialog {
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
                        .h(32.0)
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
                                m.doc = NotefulDocument::new(&title);
                                m.active_path = Some(rel.clone());
                                if !m.open_tabs.contains(&rel) {
                                    m.open_tabs.push(rel);
                                }
                                m.active_page_idx = 0;
                                m.dirty = true;
                                m.new_doc_folder = None;
                                m.show_new_notebook_dialog = false;
                                m.save_document(ctx);
                            }),
                        )),
                );
            return Some(theme::modal_overlay(
                "drawing-new-modal",
                400.0,
                t,
                content,
                sdk::on_module::<Self>(|m| m.show_new_notebook_dialog = false),
            ));
        }

        if self.show_import_pdf_dialog {
            let info_text = match self.pdf_import_info {
                Some((pages, w, h)) => format!("Detected {pages} pages ({w:.0} × {h:.0} pt)"),
                None => "Enter a path to a PDF file to import as drawable pages.".into(),
            };
            let content = col()
                .w_full()
                .gap(12.0)
                .child(text("Import PDF").font(theme::ts_heading()).color(t.text))
                .child(
                    el().w_full()
                        .h(32.0)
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
                .child(text(info_text).font(theme::ts_small()).color(t.text_dim))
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
                                    for page_no in 1..=pages.min(200) {
                                        m.doc.pages.push(NotefulPage::new_pdf_page(
                                            &raw, page_no, pages, w, h,
                                        ));
                                    }
                                    if let Some(first_bg) = m
                                        .doc
                                        .pages
                                        .last()
                                        .and_then(|p| p.pdf_background.clone())
                                    {
                                        let root = ctx.vault.root().to_path_buf();
                                        m.ensure_pdf_pixels(&root, &first_bg);
                                    }
                                    m.dirty = true;
                                }
                                m.show_import_pdf_dialog = false;
                            }),
                        )),
                );
            return Some(theme::modal_overlay(
                "drawing-import-pdf-modal",
                440.0,
                t,
                content,
                sdk::on_module::<Self>(|m| m.show_import_pdf_dialog = false),
            ));
        }

        None
    }
}
