//! Left-side Pages Organizer Drawer (reorder, duplicate, delete, bookmark, page setup).

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use mybrain_core::drawing::{BackgroundTemplate, PaperColor, PaperOrientation};

use crate::plugins::PluginContext;
use crate::theme::Tokens;

use super::DrawingPlugin;

impl DrawingPlugin {
    /// Render Pages Organizer drawer on the left side of the canvas.
    pub(super) fn render_pages_drawer(&mut self, ui: &mut Ui, t: &Tokens, ctx: &mut PluginContext) {
        ui.vertical(|ui| {
            ui.set_width(210.0);
            Frame::NONE
                .fill(t.card)
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    let mut add_page_req = false;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Pages").strong().size(13.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("+ Page").size(11.0))).clicked() {
                                add_page_req = true;
                            }
                        });
                    });

                    if add_page_req {
                        self.push_undo_snapshot();
                        self.active_page_idx = self.doc.add_page();
                        self.dirty = true;
                        ctx.toast("Added new page");
                    }

                    ui.separator();

                    let mut select_page = None;
                    let mut move_req: Option<(usize, usize)> = None;
                    let mut dup_req: Option<usize> = None;
                    let mut del_req: Option<usize> = None;
                    let mut toggle_bookmark_idx: Option<usize> = None;

                    let total = self.doc.pages.len();

                    egui::ScrollArea::vertical()
                        .id_salt("drawing_pages_scroll")
                        .max_height((ui.available_height() - 155.0).max(120.0))
                        .show(ui, |ui| {
                            for (idx, page) in self.doc.pages.iter().enumerate() {
                                let is_active = idx == self.active_page_idx;
                                let stroke_count: usize = page.layers.iter().map(|l| l.strokes.len()).sum();
                                let item_count: usize = page
                                    .layers
                                    .iter()
                                    .map(|l| l.shapes.len() + l.tapes.len() + l.text_boxes.len())
                                    .sum();
                                let kind_label = if let Some(pdf) = &page.pdf_background {
                                    format!("PDF p.{}", pdf.page_number)
                                } else {
                                    template_short_label(&page.template).to_string()
                                };

                                Frame::NONE
                                    .fill(if is_active { t.field } else { Color32::TRANSPARENT })
                                    .stroke(if is_active {
                                        Stroke::new(1.0, t.accent_border)
                                    } else {
                                        Stroke::new(0.5, t.separator)
                                    })
                                    .corner_radius(CornerRadius::same(t.radius_sm as u8))
                                    .inner_margin(Margin::symmetric(6, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if ui
                                                .selectable_label(is_active, format!("Page {}", idx + 1))
                                                .clicked()
                                            {
                                                select_page = Some(idx);
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let star = if page.bookmarked { "★" } else { "☆" };
                                                    if ui
                                                        .add(egui::Button::new(
                                                            RichText::new(star).size(11.0).color(
                                                                if page.bookmarked { t.warning } else { t.text_dim },
                                                            ),
                                                        ))
                                                        .on_hover_text("Toggle bookmark")
                                                        .clicked()
                                                    {
                                                        toggle_bookmark_idx = Some(idx);
                                                    }
                                                },
                                            );
                                        });

                                        ui.label(
                                            RichText::new(format!(
                                                "{kind_label} • {}s / {}e",
                                                stroke_count, item_count
                                            ))
                                            .size(10.0)
                                            .color(t.text_dim),
                                        );

                                        if is_active {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 3.0;
                                                if ui
                                                    .add_enabled(idx > 0, egui::Button::new(RichText::new("↑").size(10.0)))
                                                    .on_hover_text("Move page up")
                                                    .clicked()
                                                {
                                                    move_req = Some((idx, idx - 1));
                                                }
                                                if ui
                                                    .add_enabled(idx + 1 < total, egui::Button::new(RichText::new("↓").size(10.0)))
                                                    .on_hover_text("Move page down")
                                                    .clicked()
                                                {
                                                    move_req = Some((idx, idx + 1));
                                                }
                                                if ui
                                                    .add(egui::Button::new(RichText::new("Dup").size(10.0)))
                                                    .on_hover_text("Duplicate page")
                                                    .clicked()
                                                {
                                                    dup_req = Some(idx);
                                                }
                                                if total > 1
                                                    && ui
                                                        .add(egui::Button::new(
                                                            RichText::new("Del").size(10.0).color(t.danger),
                                                        ))
                                                        .on_hover_text("Delete page")
                                                        .clicked()
                                                {
                                                    del_req = Some(idx);
                                                }
                                            });
                                        }
                                    });
                                ui.add_space(4.0);
                            }
                        });

                    if let Some(idx) = select_page {
                        self.active_page_idx = idx;
                        self.clear_selection();
                        self.editing_text_id = None;
                    }
                    if let Some(b_idx) = toggle_bookmark_idx {
                        self.push_undo_snapshot();
                        if let Some(p) = self.doc.pages.get_mut(b_idx) {
                            p.bookmarked = !p.bookmarked;
                            self.dirty = true;
                        }
                    }
                    if let Some((from, to)) = move_req {
                        self.push_undo_snapshot();
                        if self.doc.move_page(from, to) {
                            self.active_page_idx = to;
                            self.dirty = true;
                        }
                    }
                    if let Some(idx) = dup_req {
                        self.push_undo_snapshot();
                        if let Some(new_idx) = self.doc.duplicate_page(idx) {
                            self.active_page_idx = new_idx;
                            self.dirty = true;
                            ctx.toast("Duplicated page");
                        }
                    }
                    if let Some(idx) = del_req {
                        self.push_undo_snapshot();
                        if self.doc.delete_page(idx) {
                            self.active_page_idx = self.active_page_idx.min(self.doc.pages.len().saturating_sub(1));
                            self.dirty = true;
                            ctx.toast("Deleted page");
                        }
                    }

                    ui.separator();
                    self.render_active_page_setup(ui, t);
                });
        });
    }

    fn render_active_page_setup(&mut self, ui: &mut Ui, t: &Tokens) {
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return;
        };
        let is_pdf = page.pdf_background.is_some();
        let cur_tmpl_idx = template_to_idx(&page.template);
        let mut selected_tmpl_idx = cur_tmpl_idx;
        let cur_color = page.paper_color;
        let mut selected_color = cur_color;
        let cur_orient = page.orientation;

        ui.label(RichText::new("Page Setup").strong().size(11.5).color(t.text));
        if !is_pdf {
            let templates = [
                "Blank",
                "Ruled",
                "Grid",
                "Dotted",
                "Cornell",
                "Two Column",
                "Three Column",
                "Music Staff",
                "Storyboard",
            ];
            egui::ComboBox::from_id_salt("page_setup_tmpl")
                .width(185.0)
                .selected_text(templates[selected_tmpl_idx])
                .show_ui(ui, |ui| {
                    for (i, &name) in templates.iter().enumerate() {
                        ui.selectable_value(&mut selected_tmpl_idx, i, name);
                    }
                });
        } else {
            ui.label(RichText::new("PDF background locked").size(10.5).color(t.text_dim));
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new("Paper:").size(11.0).color(t.text_dim));
            for (c, lbl) in [
                (PaperColor::White, "W"),
                (PaperColor::Cream, "C"),
                (PaperColor::Sepia, "S"),
                (PaperColor::Dark, "D"),
            ] {
                if ui.selectable_label(selected_color == c, lbl).clicked() {
                    selected_color = c;
                }
            }
        });

        let mut toggle_orient = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Orient:").size(11.0).color(t.text_dim));
            let label = match cur_orient {
                PaperOrientation::Portrait => "Portrait",
                PaperOrientation::Landscape => "Landscape",
            };
            if ui.add(egui::Button::new(RichText::new(label).size(10.5))).clicked() {
                toggle_orient = true;
            }
        });

        if selected_tmpl_idx != cur_tmpl_idx {
            self.push_undo_snapshot();
            if let Some(p) = self.doc.pages.get_mut(self.active_page_idx) {
                p.template = idx_to_template(selected_tmpl_idx);
                self.dirty = true;
            }
        }
        if selected_color != cur_color {
            self.push_undo_snapshot();
            if let Some(p) = self.doc.pages.get_mut(self.active_page_idx) {
                p.paper_color = selected_color;
                self.dirty = true;
            }
        }
        if toggle_orient {
            self.push_undo_snapshot();
            if let Some(p) = self.doc.pages.get_mut(self.active_page_idx) {
                p.orientation = match p.orientation {
                    PaperOrientation::Portrait => PaperOrientation::Landscape,
                    PaperOrientation::Landscape => PaperOrientation::Portrait,
                };
                std::mem::swap(&mut p.width, &mut p.height);
                self.dirty = true;
            }
        }
    }
}

fn template_short_label(t: &BackgroundTemplate) -> &'static str {
    match t {
        BackgroundTemplate::Blank => "Blank",
        BackgroundTemplate::Ruled { .. } => "Ruled",
        BackgroundTemplate::Grid { .. } => "Grid",
        BackgroundTemplate::Dotted { .. } => "Dotted",
        BackgroundTemplate::Cornell { .. } => "Cornell",
        BackgroundTemplate::TwoColumn { .. } => "2-Col",
        BackgroundTemplate::ThreeColumn => "3-Col",
        BackgroundTemplate::MusicStaff { .. } => "Staff",
        BackgroundTemplate::Storyboard { .. } => "Story",
    }
}

fn template_to_idx(t: &BackgroundTemplate) -> usize {
    match t {
        BackgroundTemplate::Blank => 0,
        BackgroundTemplate::Ruled { .. } => 1,
        BackgroundTemplate::Grid { .. } => 2,
        BackgroundTemplate::Dotted { .. } => 3,
        BackgroundTemplate::Cornell { .. } => 4,
        BackgroundTemplate::TwoColumn { .. } => 5,
        BackgroundTemplate::ThreeColumn => 6,
        BackgroundTemplate::MusicStaff { .. } => 7,
        BackgroundTemplate::Storyboard { .. } => 8,
    }
}

pub(super) fn idx_to_template(idx: usize) -> BackgroundTemplate {
    match idx {
        0 => BackgroundTemplate::Blank,
        1 => BackgroundTemplate::Ruled { spacing: 28.0, margin: true },
        2 => BackgroundTemplate::Grid { spacing: 20.0 },
        3 => BackgroundTemplate::Dotted { spacing: 20.0 },
        4 => BackgroundTemplate::Cornell { summary_height: 120.0, cue_width: 140.0 },
        5 => BackgroundTemplate::TwoColumn { divider: 0.5 },
        6 => BackgroundTemplate::ThreeColumn,
        7 => BackgroundTemplate::MusicStaff { staves: 10 },
        8 => BackgroundTemplate::Storyboard { frames: 6 },
        _ => BackgroundTemplate::default(),
    }
}
