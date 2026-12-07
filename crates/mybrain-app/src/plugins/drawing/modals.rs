//! Modal dialogs for Creating Notebooks, Exporting (`.drawing`, `.svg`, `.png`), and Importing PDFs.

use std::path::{Path, PathBuf};

use eframe::egui::{self, vec2, Align2, CornerRadius, RichText};
use mybrain_core::drawing::{PaperColor, PaperOrientation};

use crate::plugins::PluginContext;
use crate::theme::Tokens;

use super::pages::idx_to_template;
use super::state::{ExportFormat, PdfInspectCache};
use super::DrawingPlugin;

impl DrawingPlugin {
    /// Modal dialog to create a new Drawing Document.
    pub(super) fn render_new_notebook_modal(
        &mut self,
        ctx_egui: &egui::Context,
        t: &Tokens,
        ctx: &mut PluginContext,
    ) {
        egui::Window::new("Create Drawing Document")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx_egui, |ui| {
                ui.set_width(320.0);
                ui.spacing_mut().item_spacing.y = 8.0;

                ui.label(RichText::new("Document Title:").size(12.0));
                ui.text_edit_singleline(&mut self.new_title);

                ui.label(RichText::new("Background Template:").size(12.0));
                let templates = [
                    "Blank Paper",
                    "Ruled / Lined Paper",
                    "Grid / Graph Paper",
                    "Dotted Journal",
                    "Cornell Note Style",
                    "Two Column",
                    "Three Column",
                    "Music Staff Sheet",
                    "Storyboard (6 Frames)",
                ];
                let clamped_idx = self.new_template_idx.min(templates.len() - 1);
                egui::ComboBox::from_id_salt("drawing_tmpl_combo")
                    .selected_text(templates[clamped_idx])
                    .show_ui(ui, |ui| {
                        for (i, &name) in templates.iter().enumerate() {
                            ui.selectable_value(&mut self.new_template_idx, i, name);
                        }
                    });

                ui.label(RichText::new("Paper Color:").size(12.0));
                let colors = ["White", "Cream", "Dark", "Sepia"];
                egui::ComboBox::from_id_salt("drawing_color_combo")
                    .selected_text(colors[self.new_color_idx])
                    .show_ui(ui, |ui| {
                        for (i, &name) in colors.iter().enumerate() {
                            ui.selectable_value(&mut self.new_color_idx, i, name);
                        }
                    });

                ui.label(RichText::new("Orientation:").size(12.0));
                let orientations = ["Portrait", "Landscape"];
                egui::ComboBox::from_id_salt("drawing_orient_combo")
                    .selected_text(orientations[self.new_orientation_idx])
                    .show_ui(ui, |ui| {
                        for (i, &name) in orientations.iter().enumerate() {
                            ui.selectable_value(&mut self.new_orientation_idx, i, name);
                        }
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Cancel").size(12.0))).clicked() {
                        self.show_new_notebook_dialog = false;
                    }

                    if ui
                        .add(
                            egui::Button::new(RichText::new("Create Document").size(12.0).color(t.accent_text))
                                .fill(t.accent),
                        )
                        .clicked()
                    {
                        let tmpl = idx_to_template(self.new_template_idx);
                        let col = match self.new_color_idx {
                            0 => PaperColor::White,
                            1 => PaperColor::Cream,
                            2 => PaperColor::Dark,
                            3 => PaperColor::Sepia,
                            _ => PaperColor::White,
                        };
                        let ori = match self.new_orientation_idx {
                            1 => PaperOrientation::Landscape,
                            _ => PaperOrientation::Portrait,
                        };

                        let title = self.new_title.clone();
                        let _ = self.create_notebook(&title, tmpl, col, ori, ctx);
                        self.show_new_notebook_dialog = false;
                    }
                });
            });
    }

    /// Modal dialog to export drawing document (`.drawing`, `.svg`, or `.png`) with content filters.
    pub(super) fn render_export_modal(
        &mut self,
        ctx_egui: &egui::Context,
        t: &Tokens,
        ctx: &mut PluginContext,
    ) {
        egui::Window::new("Export Drawing Document")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx_egui, |ui| {
                ui.set_width(320.0);
                ui.spacing_mut().item_spacing.y = 8.0;

                ui.label(RichText::new(format!("Exporting: {}", self.doc.title)).strong());

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Format:").size(12.0));
                    ui.radio_value(&mut self.export_format, ExportFormat::Drawing, ".drawing");
                    ui.radio_value(&mut self.export_format, ExportFormat::Svg, ".svg");
                    ui.radio_value(&mut self.export_format, ExportFormat::Png, ".png");
                });

                ui.checkbox(&mut self.export_include_bg, "Include Paper Background");
                ui.checkbox(&mut self.export_include_annotations, "Include Inking & Annotations");
                ui.checkbox(&mut self.export_include_tapes, "Include Study Tapes");

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Cancel")).clicked() {
                        self.show_export_dialog = false;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Export to Vault").color(t.accent_text))
                                .fill(t.accent),
                        )
                        .clicked()
                    {
                        self.perform_export(ctx);
                        self.show_export_dialog = false;
                    }
                });
            });
    }

    fn perform_export(&self, ctx: &mut PluginContext) {
        let safe_title = self
            .doc
            .title
            .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let exports_dir = ctx.vault.root().join("Exports");
        let _ = std::fs::create_dir_all(&exports_dir);

        match self.export_format {
            ExportFormat::Drawing => {
                let filtered = self.doc.filtered_for_export(
                    self.export_include_bg,
                    self.export_include_annotations,
                    self.export_include_tapes,
                );
                let out_path = format!("Exports/{safe_title}.drawing");
                if let Err(e) = ctx.vault.save_drawing(&out_path, &filtered) {
                    ctx.toast(format!("Export failed: {e}"));
                } else {
                    ctx.toast(format!("Exported to {out_path}"));
                }
            }
            ExportFormat::Svg => {
                let page_count = self.doc.pages.len();
                let mut written = 0usize;
                for (i, page) in self.doc.pages.iter().enumerate() {
                    let svg = Self::render_page_svg(
                        page,
                        self.export_include_bg,
                        self.export_include_annotations,
                        self.export_include_tapes,
                    );
                    let fname = if page_count == 1 {
                        format!("{safe_title}.svg")
                    } else {
                        format!("{safe_title}_p{}.svg", i + 1)
                    };
                    if let Err(e) = std::fs::write(exports_dir.join(&fname), svg) {
                        ctx.toast(format!("SVG export failed: {e}"));
                        return;
                    }
                    written += 1;
                }
                ctx.toast(format!("Exported {written} SVG file(s) to Exports/"));
            }
            ExportFormat::Png => {
                let page_count = self.doc.pages.len();
                let mut written = 0usize;
                for (i, page) in self.doc.pages.iter().enumerate() {
                    let img = Self::render_page_png(
                        page,
                        self.export_include_bg,
                        self.export_include_annotations,
                        self.export_include_tapes,
                    );
                    let fname = if page_count == 1 {
                        format!("{safe_title}.png")
                    } else {
                        format!("{safe_title}_p{}.png", i + 1)
                    };
                    if let Err(e) = img.save(exports_dir.join(&fname)) {
                        ctx.toast(format!("PNG export failed: {e}"));
                        return;
                    }
                    written += 1;
                }
                ctx.toast(format!("Exported {written} PNG file(s) to Exports/"));
            }
        }
    }

    /// Modal dialog to import a PDF file into Drawing Documents.
    pub(super) fn render_import_pdf_modal(
        &mut self,
        ctx_egui: &egui::Context,
        t: &Tokens,
        ctx: &mut PluginContext,
    ) {
        let mut close_dialog = false;
        let mut perform_import = false;

        egui::Window::new("Import PDF Document")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx_egui, |ui| {
                ui.set_width(380.0);
                ui.spacing_mut().item_spacing.y = 10.0;

                ui.label(
                    RichText::new("Import a PDF file to annotate with vector inking, highlighters, study tapes, and shapes.")
                        .size(12.0)
                        .color(t.text_dim),
                );

                let vault_pdfs = ctx.vault.list_pdf_files();
                if !vault_pdfs.is_empty() {
                    ui.label(RichText::new("Choose PDF from Vault:").size(12.0).strong());
                    egui::ComboBox::from_id_salt("vault_pdf_picker")
                        .width(360.0)
                        .selected_text(if self.import_pdf_path.is_empty() {
                            "Select a PDF from vault...".to_string()
                        } else {
                            self.import_pdf_path.clone()
                        })
                        .show_ui(ui, |ui| {
                            for pdf in &vault_pdfs {
                                if ui.selectable_label(self.import_pdf_path == *pdf, pdf).clicked() {
                                    self.import_pdf_path = pdf.clone();
                                }
                            }
                        });
                }

                ui.label(RichText::new("Or Enter PDF File Path:").size(12.0).strong());
                ui.text_edit_singleline(&mut self.import_pdf_path);
                ui.label(
                    RichText::new("Tip: Vault-relative (e.g. PDFs/lecture.pdf) or absolute path. You can also drag & drop .pdf files onto the canvas.")
                        .size(11.0)
                        .color(t.text_faint),
                );

                // Cached PDF inspection (only runs when path string changes)
                let clean_path = self.import_pdf_path.trim().to_string();
                let needs_refresh = self
                    .pdf_inspect_cache
                    .as_ref()
                    .is_none_or(|c| c.path != clean_path);
                if needs_refresh {
                    if clean_path.is_empty() {
                        self.pdf_inspect_cache = Some(PdfInspectCache {
                            path: clean_path.clone(),
                            exists: false,
                            info: None,
                        });
                    } else {
                        let abs_path = if Path::new(&clean_path).is_absolute() {
                            PathBuf::from(&clean_path)
                        } else {
                            ctx.vault.root().join(&clean_path)
                        };
                        let exists = abs_path.is_file();
                        let info = if exists {
                            Some(Self::inspect_pdf_file(&abs_path))
                        } else {
                            None
                        };
                        self.pdf_inspect_cache = Some(PdfInspectCache {
                            path: clean_path.clone(),
                            exists,
                            info,
                        });
                    }
                }

                let file_exists = self.pdf_inspect_cache.as_ref().is_some_and(|c| c.exists);
                if let Some(cache) = &self.pdf_inspect_cache {
                    if cache.exists {
                        if let Some((pages, dims)) = cache.info {
                            ui.label(
                                RichText::new(format!(
                                    "✓ Valid PDF: {pages} pages ({:.0} × {:.0} pt)",
                                    dims[0], dims[1]
                                ))
                                .size(11.5)
                                .color(t.accent),
                            );
                        }
                    } else if !clean_path.is_empty() {
                        ui.label(
                            RichText::new("⚠ PDF file not found at specified path")
                                .size(11.5)
                                .color(t.danger),
                        );
                    }
                }

                ui.separator();

                ui.label(RichText::new("Import Destination:").size(12.0).strong());
                ui.radio_value(
                    &mut self.import_pdf_append_to_current,
                    false,
                    "Create New Drawing Notebook (1 page per PDF page)",
                );
                let append_response = ui.add_enabled(
                    self.active_path.is_some(),
                    egui::RadioButton::new(
                        self.import_pdf_append_to_current,
                        "Append Pages to Current Open Document",
                    ),
                );
                if append_response.clicked() {
                    self.import_pdf_append_to_current = true;
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Cancel").size(12.0))).clicked() {
                        close_dialog = true;
                    }

                    let btn_label = if self.import_pdf_append_to_current {
                        "Append PDF Pages"
                    } else {
                        "Import as New Notebook"
                    };

                    let import_btn = ui.add_enabled(
                        file_exists,
                        egui::Button::new(RichText::new(btn_label).size(12.0).color(t.accent_text))
                            .fill(t.accent)
                            .corner_radius(CornerRadius::same(t.radius_sm as u8)),
                    );

                    if import_btn.clicked() {
                        perform_import = true;
                    }
                });
            });

        if close_dialog {
            self.show_import_pdf_dialog = false;
        }

        if perform_import {
            let path_to_import = self.import_pdf_path.trim().to_string();
            let as_new = !self.import_pdf_append_to_current;
            match self.import_pdf(&path_to_import, as_new, ctx) {
                Ok(_) => {
                    self.show_import_pdf_dialog = false;
                    self.import_pdf_path.clear();
                    self.pdf_inspect_cache = None;
                }
                Err(e) => {
                    ctx.toast(format!("Failed to import PDF: {e}"));
                }
            }
        }
    }
}
