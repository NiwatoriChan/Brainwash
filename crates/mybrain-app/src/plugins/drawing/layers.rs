//! Right-side Layers Drawer for multi-layer vector inking.

use eframe::egui::{self, vec2, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui};

use crate::plugins::PluginContext;
use crate::theme::{self, Tokens};

use super::DrawingPlugin;

impl DrawingPlugin {
    /// Render Layers Drawer panel on the right side of the workspace.
    pub(super) fn render_layers_drawer(&mut self, ui: &mut Ui, t: &Tokens, ctx: &mut PluginContext) {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            Frame::NONE
                .fill(t.card)
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    let mut add_layer_requested = false;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Layers").strong().size(13.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("+ Layer").size(11.0))).clicked() {
                                add_layer_requested = true;
                            }
                        });
                    });

                    if add_layer_requested {
                        self.push_undo_snapshot();
                        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
                            let idx = page.layers.len() + 1;
                            page.add_layer(format!("Layer {idx}"));
                            self.dirty = true;
                            ctx.toast(format!("Added Layer {idx}"));
                        }
                    }

                    ui.separator();

                    let mut delete_layer_idx = None;
                    let mut merge_layer_idx = None;
                    let mut clear_layer_idx = None;
                    let mut new_active_layer_id = None;
                    let mut dirty_from_toggle = false;

                    if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
                        let total_layers = page.layers.len();
                        let current_active_id = page.active_layer_id.clone();

                        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                            for (idx, layer) in page.layers.iter_mut().enumerate().rev() {
                                let is_active = layer.id == current_active_id;

                                Frame::NONE
                                    .fill(if is_active { t.field } else { Color32::TRANSPARENT })
                                    .stroke(if is_active {
                                        Stroke::new(1.0, t.accent_border)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::same(t.radius_sm as u8))
                                    .inner_margin(Margin::symmetric(6, 4))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if ui.selectable_label(is_active, &layer.name).clicked() {
                                                new_active_layer_id = Some(layer.id.clone());
                                            }

                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                // Lock toggle
                                                let (lock_rect, lock_resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                                                if ui.is_rect_visible(lock_rect) {
                                                    let col = if lock_resp.hovered() { t.text } else { t.text_dim };
                                                    theme::paint_lock_icon(ui.painter(), lock_rect, col, layer.locked);
                                                }
                                                if lock_resp
                                                    .on_hover_text(if layer.locked { "Unlock layer" } else { "Lock layer" })
                                                    .clicked()
                                                {
                                                    layer.locked = !layer.locked;
                                                    dirty_from_toggle = true;
                                                }

                                                // Visibility eye toggle
                                                let (eye_rect, eye_resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                                                if ui.is_rect_visible(eye_rect) {
                                                    let col = if eye_resp.hovered() { t.text } else { t.text_dim };
                                                    theme::paint_eye_icon(ui.painter(), eye_rect, col, layer.visible);
                                                }
                                                if eye_resp
                                                    .on_hover_text(if layer.visible { "Hide layer" } else { "Show layer" })
                                                    .clicked()
                                                {
                                                    layer.visible = !layer.visible;
                                                    dirty_from_toggle = true;
                                                }
                                            });
                                        });

                                        // Opacity slider
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("Opacity:").size(10.0).color(t.text_dim));
                                            if ui.add(egui::Slider::new(&mut layer.opacity, 0.1..=1.0).show_value(false)).changed() {
                                                dirty_from_toggle = true;
                                            }
                                        });

                                        // Layer actions
                                        if is_active {
                                            ui.horizontal(|ui| {
                                                if total_layers > 1
                                                    && idx > 0
                                                    && ui.add(egui::Button::new(RichText::new("Merge Down").size(10.0))).clicked()
                                                {
                                                    merge_layer_idx = Some(idx);
                                                }
                                                if !layer.is_empty()
                                                    && !layer.locked
                                                    && ui.add(egui::Button::new(RichText::new("Clear").size(10.0))).clicked()
                                                {
                                                    clear_layer_idx = Some(idx);
                                                }
                                                if total_layers > 1
                                                    && ui.add(egui::Button::new(RichText::new("Delete").size(10.0).color(t.danger))).clicked()
                                                {
                                                    delete_layer_idx = Some(idx);
                                                }
                                            });
                                        }
                                    });
                                ui.add_space(3.0);
                            }
                        });

                        if let Some(act) = new_active_layer_id {
                            page.active_layer_id = act;
                        }
                    }

                    if dirty_from_toggle {
                        self.dirty = true;
                    }

                    if let Some(c_idx) = clear_layer_idx {
                        self.push_undo_snapshot();
                        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
                            if let Some(layer) = page.layers.get_mut(c_idx) {
                                layer.clear();
                                self.dirty = true;
                                ctx.toast("Cleared active layer");
                            }
                        }
                    }
                    if let Some(m_idx) = merge_layer_idx {
                        self.push_undo_snapshot();
                        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
                            page.merge_down(m_idx);
                            self.dirty = true;
                            ctx.toast("Merged layer down");
                        }
                    }
                    if let Some(d_idx) = delete_layer_idx {
                        self.push_undo_snapshot();
                        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
                            if page.layers.len() > 1 {
                                page.layers.remove(d_idx);
                                if let Some(last) = page.layers.last() {
                                    page.active_layer_id = last.id.clone();
                                }
                                self.dirty = true;
                                ctx.toast("Deleted layer");
                            }
                        }
                    }
                });
        });
    }
}
