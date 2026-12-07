//! Interactive drawing canvas: keyboard shortcuts, pointer/stylus input,
//! live previews, viewport culling, Lasso selection, inline text editing, and hover cursors.

use std::time::Instant;

use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, FontId, Frame, Margin, PointerButton, Pos2, Rect,
    RichText, Sense, Stroke, Ui, Vec2,
};
use mybrain_core::drawing::{
    generate_id, recognize_stroke_shape, NotefulShape, NotefulTape, NotefulTextBox, PaperColor,
    RgbaColor, ShapeKind, StrokePoint, StrokeToolKind, VectorStroke,
};

use crate::plugins::PluginContext;
use crate::theme::Tokens;

use super::state::{
    bounds_in_polygon, rect_intersects, stroke_in_polygon, translate_shape, ActiveTool,
    LaserPoint, ShapeToolKind, StylusButtonAction,
};
use super::DrawingPlugin;

impl DrawingPlugin {
    /// Render the interactive vector inking, PDF annotation, and study tape canvas area.
    pub(super) fn render_canvas_area(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        ctx: &mut PluginContext,
    ) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // 1. Handle keyboard shortcuts (suppressed when typing or modal open)
        self.handle_canvas_shortcuts(ui, ctx);

        // 2. Capture Wacom / stylus hardware pressure from raw touch events
        let raw_events = ui.input(|i| i.raw.events.clone());
        for event in &raw_events {
            if let egui::Event::Touch { force, phase, .. } = event {
                match phase {
                    egui::TouchPhase::Start | egui::TouchPhase::Move => {
                        if let Some(f) = force {
                            self.stylus_pressure = Some(*f);
                        }
                    }
                    egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                        self.stylus_pressure = None;
                    }
                }
            }
        }

        // 3. Fill background behind paper
        painter.rect_filled(
            rect,
            CornerRadius::ZERO,
            if self.night_mode {
                Color32::from_rgb(14, 14, 16)
            } else {
                t.canvas
            },
        );

        // 4. Pan & Zoom shortcuts
        let pointer = ui.input(|i| i.pointer.clone());
        let space_down = ui.input(|i| i.key_down(egui::Key::Space));
        let is_panning_shortcut = pointer.button_down(PointerButton::Middle)
            || (pointer.button_down(PointerButton::Primary) && space_down);

        if is_panning_shortcut {
            self.pan += ui.input(|i| i.pointer.delta());
        }

        if response.hovered() {
            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
            let scroll_x = ui.input(|i| i.smooth_scroll_delta.x);

            if ctrl {
                if scroll_y.abs() > 0.0 {
                    let zoom_delta = (scroll_y * 0.002).exp();
                    let old_zoom = self.zoom;
                    self.zoom = (self.zoom * zoom_delta).clamp(0.25, 4.0);
                    if let Some(mouse) = response.hover_pos() {
                        let offset = mouse - (rect.center() + self.pan);
                        self.pan -= offset * (self.zoom / old_zoom - 1.0);
                    }
                }
            } else {
                self.pan.y += scroll_y;
                self.pan.x += scroll_x;
            }
        }

        // 5. Drag-and-drop file import (PDF or drawing notebook)
        let dropped_files = ui.input(|i| i.raw.dropped_files.clone());
        for dropped in dropped_files {
            if let Some(path) = dropped.path {
                let path_str = path.to_string_lossy().to_string();
                let lower = path_str.to_lowercase();
                if lower.ends_with(".pdf") {
                    let _ = self.import_pdf(&path_str, false, ctx);
                    break;
                } else if lower.ends_with(".drawing") || lower.ends_with(".noteful") {
                    self.open_notebook(&path_str, ctx);
                    break;
                }
            }
        }

        // 6. Poll & request background PDF page rasterization (non-blocking)
        self.poll_and_request_pdf_texture(ui.ctx(), ctx);

        let page_count = self.doc.pages.len();
        if page_count == 0 {
            return;
        }
        if self.active_page_idx >= page_count {
            self.active_page_idx = page_count.saturating_sub(1);
        }

        let (page_w_base, page_h_base, paper_color) = {
            let p = &self.doc.pages[self.active_page_idx];
            (p.width, p.height, p.paper_color)
        };

        let current_zoom = self.zoom;
        let page_w = page_w_base * current_zoom;
        let page_h = page_h_base * current_zoom;
        let center = rect.center() + self.pan;
        let page_rect = Rect::from_center_size(center, vec2(page_w, page_h));

        let to_page = move |pos: Pos2| -> Pos2 {
            pos2(
                (pos.x - page_rect.min.x) / current_zoom,
                (pos.y - page_rect.min.y) / current_zoom,
            )
        };
        let to_screen = move |pos: Pos2| -> Pos2 {
            pos2(
                page_rect.min.x + pos.x * current_zoom,
                page_rect.min.y + pos.y * current_zoom,
            )
        };

        // Visible viewport bounds in page coordinates for stroke culling
        let vis_min = to_page(rect.min);
        let vis_max = to_page(rect.max);
        let visible_page_aabb = [vis_min.x - 40.0, vis_min.y - 40.0, vis_max.x + 40.0, vis_max.y + 40.0];

        // 7. Paper Shadow & Sheet
        let paper_bg = if self.night_mode {
            Color32::from_rgb(24, 24, 28)
        } else {
            match paper_color {
                PaperColor::White => Color32::WHITE,
                PaperColor::Cream => Color32::from_rgb(254, 252, 242),
                PaperColor::Dark => Color32::from_rgb(32, 33, 36),
                PaperColor::Sepia => Color32::from_rgb(245, 238, 220),
            }
        };

        painter.rect_filled(
            page_rect.expand(2.0),
            CornerRadius::same(6),
            Color32::from_black_alpha(if self.night_mode { 80 } else { 30 }),
        );
        painter.rect_filled(page_rect, CornerRadius::same(4), paper_bg);
        painter.rect_stroke(
            page_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, t.separator),
            egui::StrokeKind::Outside,
        );

        // 8. Render Page Background (PDF texture or Template) & Vector Layers
        let mut tape_toggled: Option<(usize, usize)> = None;
        {
            let page = &self.doc.pages[self.active_page_idx];
            if let Some(pdf_bg) = &page.pdf_background {
                let key = (pdf_bg.pdf_path.clone(), pdf_bg.page_number);
                if let Some(texture) = self.pdf_texture_cache.get(&key) {
                    let tint = if self.night_mode {
                        Color32::from_rgb(215, 215, 220)
                    } else {
                        Color32::WHITE
                    };
                    painter.image(
                        texture.id(),
                        page_rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        tint,
                    );
                } else {
                    let pending = self.pdf_pending.contains(&key);
                    Self::draw_pdf_fallback_background(
                        &painter,
                        page_rect,
                        pdf_bg,
                        self.zoom,
                        self.night_mode,
                        pending,
                    );
                }
            } else {
                Self::draw_template_background(
                    &painter,
                    page_rect,
                    &page.template,
                    self.zoom,
                    self.night_mode,
                );
            }

            // Pass 1: Highlighters (behind ink)
            for layer in &page.layers {
                if !layer.visible {
                    continue;
                }
                let alpha_scale = layer.opacity.clamp(0.0, 1.0);
                for stroke in &layer.strokes {
                    if stroke.tool == StrokeToolKind::Highlighter {
                        if let Some(bb) = stroke.bounding_box() {
                            if !rect_intersects(bb, visible_page_aabb) {
                                continue;
                            }
                        }
                        Self::draw_smooth_stroke(
                            &painter,
                            stroke,
                            to_screen,
                            self.zoom,
                            alpha_scale,
                            self.night_mode,
                        );
                    }
                }
            }

            // Pass 2: Shapes & Pen Strokes
            for layer in &page.layers {
                if !layer.visible {
                    continue;
                }
                let alpha_scale = layer.opacity.clamp(0.0, 1.0);
                for shape in &layer.shapes {
                    Self::draw_shape(
                        &painter,
                        shape,
                        to_screen,
                        self.zoom,
                        alpha_scale,
                        self.night_mode,
                    );
                }
                for stroke in &layer.strokes {
                    if stroke.tool == StrokeToolKind::Pen {
                        if let Some(bb) = stroke.bounding_box() {
                            if !rect_intersects(bb, visible_page_aabb) {
                                continue;
                            }
                        }
                        Self::draw_smooth_stroke(
                            &painter,
                            stroke,
                            to_screen,
                            self.zoom,
                            alpha_scale,
                            self.night_mode,
                        );
                    }
                }
            }

            // Pass 3: Text Boxes
            for layer in &page.layers {
                if !layer.visible {
                    continue;
                }
                let alpha_scale = layer.opacity.clamp(0.0, 1.0);
                for tb in &layer.text_boxes {
                    let is_editing = self.editing_text_id.as_deref() == Some(tb.id.as_str());
                    Self::draw_text_box(
                        &painter,
                        tb,
                        to_screen,
                        self.zoom,
                        alpha_scale,
                        t,
                        self.night_mode,
                        is_editing,
                    );
                }
            }

            // Pass 4: Study Tapes (tap-to-reveal ONLY in Hand or Tape mode)
            let can_toggle_tape = matches!(self.active_tool, ActiveTool::Hand | ActiveTool::Tape)
                && self.selection_drag_start.is_none();
            for (l_idx, layer) in page.layers.iter().enumerate() {
                if !layer.visible {
                    continue;
                }
                for (t_idx, tape) in layer.tapes.iter().enumerate() {
                    let tape_screen_min = to_screen(pos2(tape.x, tape.y));
                    let tape_screen_max =
                        to_screen(pos2(tape.x + tape.width, tape.y + tape.height));
                    let tape_screen_rect = Rect::from_min_max(tape_screen_min, tape_screen_max);

                    Self::draw_study_tape(&painter, tape, tape_screen_rect, self.night_mode);

                    if can_toggle_tape && response.clicked() {
                        if let Some(mouse_pos) = response.interact_pointer_pos() {
                            if tape_screen_rect.contains(mouse_pos) {
                                tape_toggled = Some((l_idx, t_idx));
                            }
                        }
                    }
                }
            }
        }

        if let Some((l_idx, t_idx)) = tape_toggled {
            self.push_undo_snapshot();
            if let Some(tape) = self
                .doc
                .pages
                .get_mut(self.active_page_idx)
                .and_then(|p| p.layers.get_mut(l_idx))
                .and_then(|l| l.tapes.get_mut(t_idx))
            {
                tape.toggle();
                let is_rev = tape.revealed;
                self.dirty = true;
                ctx.toast(if is_rev {
                    "Study Tape Revealed!"
                } else {
                    "Study Tape Concealed"
                });
            }
        }

        // 9. In-progress Stroke & Auto-Shape Feedback
        if !self.current_stroke_points.is_empty() {
            let active_tool = self.active_tool;
            let temp_stroke = VectorStroke {
                id: "in_progress".into(),
                tool: match active_tool {
                    ActiveTool::Highlighter => StrokeToolKind::Highlighter,
                    _ => StrokeToolKind::Pen,
                },
                pen_type: self.pen_type,
                points: self.current_stroke_points.clone(),
                color: match active_tool {
                    ActiveTool::Highlighter => self.highlighter_color,
                    _ => self.pen_color,
                },
                base_width: match active_tool {
                    ActiveTool::Highlighter => self.highlighter_width,
                    _ => self.pen_width,
                },
                is_straight: false,
            };
            Self::draw_smooth_stroke(
                &painter,
                &temp_stroke,
                to_screen,
                self.zoom,
                1.0,
                self.night_mode,
            );

            if self.pen_auto_shape && active_tool == ActiveTool::Pen {
                let hold_ms = self.hold_start.map(|h| h.elapsed().as_millis()).unwrap_or(0);
                if hold_ms >= 200 {
                    if let Some(recognized) = recognize_stroke_shape(
                        &self.current_stroke_points,
                        self.pen_color,
                        self.pen_width,
                    ) {
                        Self::draw_shape(
                            &painter,
                            &recognized,
                            to_screen,
                            self.zoom,
                            0.55,
                            self.night_mode,
                        );
                    }
                }
            }
        }

        // 10. Live Drag Previews for Shape & Tape Tools
        if let Some(start) = self.selection_drag_start {
            if let Some(cur_screen) = pointer.interact_pos().or_else(|| response.hover_pos()) {
                let cur = to_page(cur_screen);
                match self.active_tool {
                    ActiveTool::Shape => {
                        let preview = self.build_shape_from_drag(start, cur);
                        Self::draw_shape(&painter, &preview, to_screen, self.zoom, 0.7, self.night_mode);
                    }
                    ActiveTool::Tape => {
                        let min_x = start.x.min(cur.x);
                        let min_y = start.y.min(cur.y);
                        let w = (start.x - cur.x).abs().max(40.0);
                        let h = (start.y - cur.y).abs().max(self.tape_height);
                        let r = Rect::from_min_max(
                            to_screen(pos2(min_x, min_y)),
                            to_screen(pos2(min_x + w, min_y + h)),
                        );
                        let c = self.tape_color;
                        painter.rect_filled(
                            r,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(c.r, c.g, c.b, 140),
                        );
                        painter.rect_stroke(
                            r,
                            CornerRadius::same(3),
                            Stroke::new(1.5, t.accent),
                            egui::StrokeKind::Outside,
                        );
                    }
                    _ => {}
                }
            }
        }

        // 11. Lasso Polygon & Selection Bounding Box
        if self.lasso_active && self.lasso_polygon.len() >= 2 {
            let screen_poly: Vec<Pos2> = self.lasso_polygon.iter().map(|&p| to_screen(p)).collect();
            painter.add(egui::Shape::dashed_line(
                &screen_poly,
                Stroke::new(1.5, t.accent),
                6.0,
                4.0,
            ));
        }

        let selection_page_bounds = self.compute_selection_bounds();
        if let Some(sb) = selection_page_bounds {
            let sr = Rect::from_min_max(
                to_screen(pos2(sb[0], sb[1])) - vec2(4.0, 4.0),
                to_screen(pos2(sb[2], sb[3])) + vec2(4.0, 4.0),
            );
            let corners = [
                sr.left_top(),
                sr.right_top(),
                sr.right_bottom(),
                sr.left_bottom(),
                sr.left_top(),
            ];
            painter.add(egui::Shape::dashed_line(
                &corners,
                Stroke::new(1.5, t.accent),
                5.0,
                3.0,
            ));
        }

        // 12. Laser Pointer Glow & Smooth Fade Repaint
        let now = Instant::now();
        self.laser_trail
            .retain(|pt| now.duration_since(pt.created).as_millis() < 800);
        for i in 1..self.laser_trail.len() {
            let p1 = self.laser_trail[i - 1].pos;
            let p2 = self.laser_trail[i].pos;
            let age_ms = now.duration_since(self.laser_trail[i].created).as_millis() as f32;
            let alpha = ((1.0 - (age_ms / 800.0)) * 255.0).clamp(0.0, 255.0) as u8;
            painter.line_segment(
                [p1, p2],
                Stroke::new(4.0, Color32::from_rgba_unmultiplied(239, 68, 68, alpha)),
            );
        }
        if !self.laser_trail.is_empty() {
            ui.ctx().request_repaint();
        }

        // 13. Pointer & Stylus Interaction
        if !is_panning_shortcut {
            self.handle_pointer_interaction(
                ui,
                &response,
                &pointer,
                page_rect,
                to_page,
                selection_page_bounds,
                ctx,
            );
        }

        if response.drag_stopped() {
            self.stylus_pressure = None;
            self.last_point_time = None;
            self.erase_snapshot_taken = false;
        }

        // 14. Inline Text Box Editor Overlay
        self.render_inline_text_editor(ui.ctx(), t, to_screen);

        // 15. Floating Lasso Selection Action Bar
        if let Some(sb) = self.compute_selection_bounds() {
            let bar_pos = to_screen(pos2(sb[0], sb[1])) - vec2(0.0, 36.0);
            self.render_lasso_floating_bar(ui.ctx(), t, bar_pos, ctx);
        }

        // 16. Stylus / Pointer Hover Feedback
        if response.hovered() && !is_panning_shortcut {
            if let Some(hover_pos) = response.hover_pos() {
                let is_quick_erasing = pointer.button_down(PointerButton::Secondary)
                    && self.stylus_barrel_action == StylusButtonAction::QuickEraser;

                if self.active_tool == ActiveTool::Eraser || is_quick_erasing {
                    let radius = self.eraser_size * self.zoom;
                    painter.circle_stroke(
                        hover_pos,
                        radius,
                        Stroke::new(1.5, Color32::from_rgba_unmultiplied(239, 68, 68, 180)),
                    );
                } else if self.active_tool == ActiveTool::Pen
                    || self.active_tool == ActiveTool::Highlighter
                {
                    let base_w = if self.active_tool == ActiveTool::Highlighter {
                        self.highlighter_width
                    } else {
                        self.pen_width
                    };
                    let cur_p = self.stylus_pressure.unwrap_or(1.0);
                    let tip_radius = (base_w * 0.5 * cur_p * self.zoom).max(1.5);
                    let tip_color = if self.active_tool == ActiveTool::Highlighter {
                        Color32::from_rgba_unmultiplied(250, 204, 21, 140)
                    } else {
                        let c = self.pen_color;
                        Color32::from_rgba_unmultiplied(c.r, c.g, c.b, 160)
                    };
                    painter.circle_stroke(hover_pos, tip_radius, Stroke::new(1.0, tip_color));
                }
            }
        }
    }

    fn handle_canvas_shortcuts(&mut self, ui: &Ui, ctx: &mut PluginContext) {
        let modal_open = self.show_new_notebook_dialog
            || self.show_export_dialog
            || self.show_import_pdf_dialog;
        if modal_open || self.editing_text_id.is_some() || ui.ctx().wants_keyboard_input() {
            if self.editing_text_id.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.finish_text_editing();
            }
            return;
        }

        let (ctrl, shift, alt) = ui.input(|i| (i.modifiers.command || i.modifiers.ctrl, i.modifiers.shift, i.modifiers.alt));

        if ctrl && shift && ui.input(|i| i.key_pressed(egui::Key::Z)) {
            self.redo();
            return;
        }
        if ctrl && ui.input(|i| i.key_pressed(egui::Key::Y)) {
            self.redo();
            return;
        }
        if ctrl && ui.input(|i| i.key_pressed(egui::Key::Z)) {
            self.undo();
            return;
        }
        if ctrl && ui.input(|i| i.key_pressed(egui::Key::S)) {
            self.save_notebook(ctx);
            return;
        }
        if ctrl && ui.input(|i| i.key_pressed(egui::Key::Num0)) {
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.clear_selection();
            self.editing_text_id = None;
            return;
        }
        if self.has_selection()
            && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
        {
            self.delete_selection();
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::PageUp)) && self.active_page_idx > 0 {
            self.active_page_idx -= 1;
            self.clear_selection();
            return;
        }
        if ui.input(|i| i.key_pressed(egui::Key::PageDown))
            && self.active_page_idx + 1 < self.doc.pages.len()
        {
            self.active_page_idx += 1;
            self.clear_selection();
            return;
        }

        if !ctrl && !alt {
            if ui.input(|i| i.key_pressed(egui::Key::OpenBracket)) {
                self.adjust_active_tool_size(-1.0);
            } else if ui.input(|i| i.key_pressed(egui::Key::CloseBracket)) {
                self.adjust_active_tool_size(1.0);
            } else if ui.input(|i| i.key_pressed(egui::Key::P)) {
                self.switch_tool(ActiveTool::Pen);
            } else if ui.input(|i| i.key_pressed(egui::Key::H)) {
                self.switch_tool(ActiveTool::Highlighter);
            } else if ui.input(|i| i.key_pressed(egui::Key::E)) {
                self.switch_tool(ActiveTool::Eraser);
            } else if ui.input(|i| i.key_pressed(egui::Key::T)) {
                self.switch_tool(ActiveTool::Tape);
            } else if ui.input(|i| i.key_pressed(egui::Key::L)) {
                self.switch_tool(ActiveTool::Lasso);
            } else if ui.input(|i| i.key_pressed(egui::Key::S)) {
                self.switch_tool(ActiveTool::Shape);
            } else if ui.input(|i| i.key_pressed(egui::Key::X)) {
                self.switch_tool(ActiveTool::Text);
            } else if ui.input(|i| i.key_pressed(egui::Key::R)) {
                self.switch_tool(ActiveTool::Laser);
            } else if ui.input(|i| i.key_pressed(egui::Key::G)) {
                self.switch_tool(ActiveTool::Hand);
            }
        }
    }

    fn switch_tool(&mut self, tool: ActiveTool) {
        self.active_tool = tool;
        if tool != ActiveTool::Lasso {
            self.clear_selection();
        }
        if tool != ActiveTool::Text {
            self.finish_text_editing();
        }
    }

    fn adjust_active_tool_size(&mut self, delta: f32) {
        match self.active_tool {
            ActiveTool::Pen => self.pen_width = (self.pen_width + delta).clamp(1.0, 14.0),
            ActiveTool::Highlighter => {
                self.highlighter_width = (self.highlighter_width + delta * 2.0).clamp(8.0, 36.0)
            }
            ActiveTool::Eraser => self.eraser_size = (self.eraser_size + delta * 4.0).clamp(6.0, 64.0),
            ActiveTool::Shape => self.shape_width = (self.shape_width + delta).clamp(1.0, 12.0),
            ActiveTool::Text => self.text_font_size = (self.text_font_size + delta * 2.0).clamp(10.0, 48.0),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_pointer_interaction(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        pointer: &egui::PointerState,
        page_rect: Rect,
        to_page: impl Fn(Pos2) -> Pos2,
        selection_bounds: Option<[f32; 4]>,
        ctx: &mut PluginContext,
    ) {
        let Some(ptr_pos) = response.interact_pointer_pos() else {
            return;
        };
        let page_pos = to_page(ptr_pos);
        let inside_page = page_rect.contains(ptr_pos);

        let secondary_held = pointer.button_down(PointerButton::Secondary);
        let secondary_action = response.dragged_by(PointerButton::Secondary)
            || response.clicked_by(PointerButton::Secondary)
            || (response.dragged() && secondary_held);

        if secondary_action && inside_page {
            match self.stylus_barrel_action {
                StylusButtonAction::QuickEraser => {
                    self.current_stroke_points.clear();
                    self.stroke_start_time = None;
                    self.hold_start = None;
                    self.last_point_pos = None;
                    self.last_point_time = None;
                    if !self.erase_snapshot_taken {
                        self.push_undo_snapshot();
                        self.erase_snapshot_taken = true;
                    }
                    self.erase_at_point(self.active_page_idx, page_pos);
                    return;
                }
                StylusButtonAction::QuickLasso => {
                    self.handle_lasso_interaction(response, page_pos, inside_page, selection_bounds);
                    return;
                }
            }
        }

        match self.active_tool {
            ActiveTool::Hand => {
                if response.dragged_by(PointerButton::Primary)
                    || response.dragged_by(PointerButton::Middle)
                {
                    self.pan += response.drag_delta();
                } else if response.double_clicked() && inside_page {
                    if let Some(tb_id) = self.find_text_box_at(page_pos) {
                        self.editing_text_id = Some(tb_id);
                    }
                }
            }
            ActiveTool::Pen | ActiveTool::Highlighter => {
                if response.drag_started() && inside_page {
                    self.current_stroke_points.clear();
                    self.stroke_start_time = Some(Instant::now());
                    self.hold_start = Some(Instant::now());
                    self.last_point_pos = Some(ptr_pos);
                    self.last_point_time = Some(Instant::now());

                    let initial_pressure = self.compute_pressure(
                        self.stylus_pressure,
                        None,
                        self.active_tool,
                        self.pen_type,
                    );
                    self.current_stroke_points.push(StrokePoint::new(
                        page_pos.x,
                        page_pos.y,
                        initial_pressure,
                        0,
                    ));
                } else if response.dragged() && self.stroke_start_time.is_some() {
                    let now = Instant::now();
                    let ms = self.stroke_start_time.unwrap().elapsed().as_millis() as u64;
                    let dt_ms = self
                        .last_point_time
                        .map(|t| (now - t).as_millis() as f32)
                        .unwrap_or(16.0)
                        .max(1.0);

                    let mut dist = 0.0;
                    if let Some(last_pos) = self.last_point_pos {
                        dist = (ptr_pos - last_pos).length();
                        if dist < 4.0 {
                            if self.pen_auto_shape && self.active_tool == ActiveTool::Pen {
                                ui.ctx().request_repaint();
                            }
                        } else {
                            self.hold_start = Some(now);
                        }
                    }

                    if dist >= 1.5 || self.current_stroke_points.is_empty() {
                        self.last_point_pos = Some(ptr_pos);
                        self.last_point_time = Some(now);

                        let speed = dist / dt_ms;
                        let pressure = self.compute_pressure(
                            self.stylus_pressure,
                            Some(speed),
                            self.active_tool,
                            self.pen_type,
                        );

                        let point_to_add = if self.active_tool == ActiveTool::Highlighter
                            && self.highlighter_straight
                        {
                            if let Some(first) = self.current_stroke_points.first() {
                                StrokePoint::new(page_pos.x, first.y, pressure, ms)
                            } else {
                                StrokePoint::new(page_pos.x, page_pos.y, pressure, ms)
                            }
                        } else {
                            StrokePoint::new(page_pos.x, page_pos.y, pressure, ms)
                        };
                        self.current_stroke_points.push(point_to_add);
                    }
                } else if response.drag_stopped() && !self.current_stroke_points.is_empty() {
                    let hold_ms = self.hold_start.map(|h| h.elapsed().as_millis()).unwrap_or(0);
                    let auto_shape_triggered =
                        self.pen_auto_shape && self.active_tool == ActiveTool::Pen && hold_ms > 350;

                    let recognized_shape = if auto_shape_triggered {
                        recognize_stroke_shape(
                            &self.current_stroke_points,
                            self.pen_color,
                            self.pen_width,
                        )
                    } else {
                        None
                    };

                    let can_write = self
                        .doc
                        .pages
                        .get_mut(self.active_page_idx)
                        .and_then(|p| p.active_layer_mut())
                        .is_some_and(|l| !l.locked);

                    if can_write {
                        self.push_undo_snapshot();
                        let points = std::mem::take(&mut self.current_stroke_points);
                        if let Some(layer) = self
                            .doc
                            .pages
                            .get_mut(self.active_page_idx)
                            .and_then(|p| p.active_layer_mut())
                        {
                            if let Some(shape) = recognized_shape {
                                layer.shapes.push(shape);
                            } else {
                                let is_hl = self.active_tool == ActiveTool::Highlighter;
                                let stroke = VectorStroke {
                                    id: generate_id("stroke"),
                                    tool: if is_hl {
                                        StrokeToolKind::Highlighter
                                    } else {
                                        StrokeToolKind::Pen
                                    },
                                    pen_type: self.pen_type,
                                    points,
                                    color: if is_hl {
                                        self.highlighter_color
                                    } else {
                                        self.pen_color
                                    },
                                    base_width: if is_hl {
                                        self.highlighter_width
                                    } else {
                                        self.pen_width
                                    },
                                    is_straight: is_hl && self.highlighter_straight,
                                };
                                layer.strokes.push(stroke);
                            }
                            self.dirty = true;
                        }
                    }

                    self.current_stroke_points.clear();
                    self.stroke_start_time = None;
                    self.hold_start = None;
                    self.last_point_pos = None;
                    self.last_point_time = None;
                }
            }
            ActiveTool::Eraser => {
                if (response.dragged() || response.clicked()) && inside_page {
                    if !self.erase_snapshot_taken {
                        self.push_undo_snapshot();
                        self.erase_snapshot_taken = true;
                    }
                    self.erase_at_point(self.active_page_idx, page_pos);
                }
            }
            ActiveTool::Tape => {
                if response.drag_started() && inside_page {
                    self.selection_drag_start = Some(page_pos);
                } else if response.drag_stopped() {
                    if let Some(start) = self.selection_drag_start.take() {
                        let min_x = start.x.min(page_pos.x);
                        let min_y = start.y.min(page_pos.y);
                        let w = (start.x - page_pos.x).abs().max(40.0);
                        let h = (start.y - page_pos.y).abs().max(self.tape_height);
                        let can_write = self
                            .doc
                            .pages
                            .get_mut(self.active_page_idx)
                            .and_then(|p| p.active_layer_mut())
                            .is_some_and(|l| !l.locked);
                        if can_write {
                            self.push_undo_snapshot();
                            let tape = NotefulTape::new(min_x, min_y, w, h, self.tape_color);
                            if let Some(layer) = self
                                .doc
                                .pages
                                .get_mut(self.active_page_idx)
                                .and_then(|p| p.active_layer_mut())
                            {
                                layer.tapes.push(tape);
                                self.dirty = true;
                                ctx.toast("Study Tape created! Tap anytime to reveal/conceal.");
                            }
                        }
                    }
                }
            }
            ActiveTool::Shape => {
                if response.drag_started() && inside_page {
                    self.selection_drag_start = Some(page_pos);
                } else if response.drag_stopped() {
                    if let Some(start) = self.selection_drag_start.take() {
                        let can_write = self
                            .doc
                            .pages
                            .get_mut(self.active_page_idx)
                            .and_then(|p| p.active_layer_mut())
                            .is_some_and(|l| !l.locked);
                        if can_write {
                            self.push_undo_snapshot();
                            let shape = self.build_shape_from_drag(start, page_pos);
                            if let Some(layer) = self
                                .doc
                                .pages
                                .get_mut(self.active_page_idx)
                                .and_then(|p| p.active_layer_mut())
                            {
                                layer.shapes.push(shape);
                                self.dirty = true;
                            }
                        }
                    }
                }
            }
            ActiveTool::Text => {
                self.handle_text_interaction(response, page_pos, inside_page);
            }
            ActiveTool::Lasso => {
                self.handle_lasso_interaction(response, page_pos, inside_page, selection_bounds);
            }
            ActiveTool::Laser => {
                self.laser_trail.push(LaserPoint {
                    pos: ptr_pos,
                    created: Instant::now(),
                });
            }
        }
    }

    fn build_shape_from_drag(&self, start: Pos2, end: Pos2) -> NotefulShape {
        let shape_kind = match self.shape_kind {
            ShapeToolKind::Line => ShapeKind::Line {
                from: [start.x, start.y],
                to: [end.x, end.y],
                arrow: false,
            },
            ShapeToolKind::Arrow => ShapeKind::Line {
                from: [start.x, start.y],
                to: [end.x, end.y],
                arrow: true,
            },
            ShapeToolKind::Rectangle => ShapeKind::Rectangle {
                x: start.x.min(end.x),
                y: start.y.min(end.y),
                width: (start.x - end.x).abs().max(20.0),
                height: (start.y - end.y).abs().max(20.0),
                corner_radius: 4.0,
            },
            ShapeToolKind::Ellipse => {
                let cx = (start.x + end.x) * 0.5;
                let cy = (start.y + end.y) * 0.5;
                let rx = ((start.x - end.x).abs() * 0.5).max(10.0);
                let ry = ((start.y - end.y).abs() * 0.5).max(10.0);
                ShapeKind::Ellipse { cx, cy, rx, ry }
            }
        };

        let mut shape = NotefulShape::new(shape_kind, self.shape_color, self.shape_width);
        if self.shape_filled && !matches!(self.shape_kind, ShapeToolKind::Line | ShapeToolKind::Arrow) {
            shape.fill_color = Some(self.shape_fill_color);
        }
        shape
    }

    fn handle_text_interaction(
        &mut self,
        response: &egui::Response,
        page_pos: Pos2,
        inside_page: bool,
    ) {
        if response.drag_started() && inside_page {
            if let Some(tb_id) = self.find_text_box_at(page_pos) {
                self.push_undo_snapshot();
                self.dragging_text_id = Some((tb_id, page_pos));
            }
        } else if response.dragged() {
            if let Some((ref tb_id, last_pos)) = self.dragging_text_id.clone() {
                let delta = page_pos - last_pos;
                if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
                    for layer in &mut page.layers {
                        if layer.locked {
                            continue;
                        }
                        if let Some(tb) = layer.text_boxes.iter_mut().find(|t| t.id == *tb_id) {
                            tb.x += delta.x;
                            tb.y += delta.y;
                            self.dirty = true;
                        }
                    }
                }
                self.dragging_text_id = Some((tb_id.clone(), page_pos));
            }
        } else if response.drag_stopped() {
            self.dragging_text_id = None;
        } else if response.double_clicked() && inside_page {
            if let Some(tb_id) = self.find_text_box_at(page_pos) {
                self.push_undo_snapshot();
                self.editing_text_id = Some(tb_id);
            }
        } else if response.clicked() && inside_page {
            if let Some(tb_id) = self.find_text_box_at(page_pos) {
                self.push_undo_snapshot();
                self.editing_text_id = Some(tb_id);
            } else {
                self.finish_text_editing();
                let can_write = self
                    .doc
                    .pages
                    .get_mut(self.active_page_idx)
                    .and_then(|p| p.active_layer_mut())
                    .is_some_and(|l| !l.locked);
                if can_write {
                    self.push_undo_snapshot();
                    let mut tb = NotefulTextBox::new(page_pos.x, page_pos.y, "");
                    tb.font_size = self.text_font_size;
                    tb.text_color = self.text_color;
                    tb.has_border = self.text_has_border;
                    let new_id = tb.id.clone();
                    if let Some(layer) = self
                        .doc
                        .pages
                        .get_mut(self.active_page_idx)
                        .and_then(|p| p.active_layer_mut())
                    {
                        layer.text_boxes.push(tb);
                        self.editing_text_id = Some(new_id);
                        self.dirty = true;
                    }
                }
            }
        }
    }

    fn find_text_box_at(&self, page_pos: Pos2) -> Option<String> {
        let page = self.doc.pages.get(self.active_page_idx)?;
        for layer in page.layers.iter().rev() {
            if !layer.visible || layer.locked {
                continue;
            }
            for tb in layer.text_boxes.iter().rev() {
                let b = tb.bounds();
                if page_pos.x >= b[0]
                    && page_pos.x <= b[2]
                    && page_pos.y >= b[1]
                    && page_pos.y <= b[3]
                {
                    return Some(tb.id.clone());
                }
            }
        }
        None
    }

    fn render_inline_text_editor(
        &mut self,
        egui_ctx: &egui::Context,
        t: &Tokens,
        to_screen: impl Fn(Pos2) -> Pos2,
    ) {
        let Some(edit_id) = self.editing_text_id.clone() else {
            return;
        };

        let mut close_editor = false;
        let mut found = false;

        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            'outer: for layer in &mut page.layers {
                for tb in &mut layer.text_boxes {
                    if tb.id == edit_id {
                        found = true;
                        let screen_min = to_screen(pos2(tb.x, tb.y));
                        let screen_w = (tb.width * self.zoom).max(160.0);
                        let screen_h = (tb.height * self.zoom).max(64.0);

                        egui::Area::new(egui::Id::new(("drawing_text_editor", &edit_id)))
                            .fixed_pos(screen_min)
                            .order(egui::Order::Foreground)
                            .show(egui_ctx, |ui| {
                                Frame::NONE
                                    .fill(t.card)
                                    .stroke(Stroke::new(1.5, t.accent))
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::same(4))
                                    .show(ui, |ui| {
                                        ui.set_min_size(vec2(screen_w, screen_h));
                                        let edit_resp = ui.add(
                                            egui::TextEdit::multiline(&mut tb.text)
                                                .font(FontId::proportional(
                                                    (tb.font_size * self.zoom).clamp(11.0, 48.0),
                                                ))
                                                .desired_width(screen_w - 8.0)
                                                .desired_rows(3),
                                        );
                                        if edit_resp.changed() {
                                            self.dirty = true;
                                        }
                                        if edit_resp.lost_focus() {
                                            close_editor = true;
                                        } else {
                                            edit_resp.request_focus();
                                        }
                                    });
                            });
                        break 'outer;
                    }
                }
            }
        }

        if !found || close_editor {
            self.finish_text_editing();
        }
    }

    pub(super) fn finish_text_editing(&mut self) {
        let Some(edit_id) = self.editing_text_id.take() else {
            return;
        };
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            for layer in &mut page.layers {
                layer
                    .text_boxes
                    .retain(|tb| tb.id != edit_id || !tb.text.trim().is_empty());
            }
        }
    }

    fn handle_lasso_interaction(
        &mut self,
        response: &egui::Response,
        page_pos: Pos2,
        inside_page: bool,
        selection_bounds: Option<[f32; 4]>,
    ) {
        if response.drag_started() && inside_page {
            let inside_sel = selection_bounds.is_some_and(|b| {
                page_pos.x >= b[0] - 8.0
                    && page_pos.x <= b[2] + 8.0
                    && page_pos.y >= b[1] - 8.0
                    && page_pos.y <= b[3] + 8.0
            });
            if self.has_selection() && inside_sel {
                self.push_undo_snapshot();
                self.selection_drag_start = Some(page_pos);
                self.lasso_active = false;
            } else {
                self.clear_selection();
                self.lasso_active = true;
                self.lasso_polygon.push(page_pos);
            }
        } else if response.dragged() {
            if let Some(last) = self.selection_drag_start {
                let delta = page_pos - last;
                self.translate_selection(delta.x, delta.y);
                self.selection_drag_start = Some(page_pos);
            } else if self.lasso_active {
                let should_push = self
                    .lasso_polygon
                    .last()
                    .is_none_or(|&p| (p - page_pos).length() >= 4.0);
                if should_push {
                    self.lasso_polygon.push(page_pos);
                }
            }
        } else if response.drag_stopped() {
            if self.selection_drag_start.take().is_some() {
                // Finished dragging selection
            } else if self.lasso_active {
                self.lasso_active = false;
                self.select_elements_in_lasso();
                self.lasso_polygon.clear();
            }
        } else if response.clicked() && !self.lasso_active {
            self.clear_selection();
        }
    }

    /// Populate selected IDs from `self.lasso_polygon` on the active unlocked layer.
    pub fn select_elements_in_lasso(&mut self) {
        if self.lasso_polygon.len() < 3 {
            return;
        }
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return;
        };
        let active_id = &page.active_layer_id;
        let Some(layer) = page
            .layers
            .iter()
            .find(|l| &l.id == active_id)
            .or_else(|| page.layers.first())
        else {
            return;
        };
        if layer.locked || !layer.visible {
            return;
        }

        self.selected_stroke_ids = layer
            .strokes
            .iter()
            .filter(|s| stroke_in_polygon(s, &self.lasso_polygon))
            .map(|s| s.id.clone())
            .collect();
        self.selected_shape_ids = layer
            .shapes
            .iter()
            .filter(|s| bounds_in_polygon(s.bounds(), &self.lasso_polygon))
            .map(|s| s.id.clone())
            .collect();
        self.selected_tape_ids = layer
            .tapes
            .iter()
            .filter(|t| bounds_in_polygon(t.bounds(), &self.lasso_polygon))
            .map(|t| t.id.clone())
            .collect();
        self.selected_text_ids = layer
            .text_boxes
            .iter()
            .filter(|tb| bounds_in_polygon(tb.bounds(), &self.lasso_polygon))
            .map(|tb| tb.id.clone())
            .collect();
    }

    /// Translate all currently selected elements by `(dx, dy)` in page coordinates.
    pub fn translate_selection(&mut self, dx: f32, dy: f32) {
        if !self.has_selection() || (dx == 0.0 && dy == 0.0) {
            return;
        }
        let Some(page) = self.doc.pages.get_mut(self.active_page_idx) else {
            return;
        };
        for layer in &mut page.layers {
            if layer.locked {
                continue;
            }
            for s in &mut layer.strokes {
                if self.selected_stroke_ids.contains(&s.id) {
                    for pt in &mut s.points {
                        pt.x += dx;
                        pt.y += dy;
                    }
                }
            }
            for sh in &mut layer.shapes {
                if self.selected_shape_ids.contains(&sh.id) {
                    translate_shape(sh, dx, dy);
                }
            }
            for t in &mut layer.tapes {
                if self.selected_tape_ids.contains(&t.id) {
                    t.x += dx;
                    t.y += dy;
                }
            }
            for tb in &mut layer.text_boxes {
                if self.selected_text_ids.contains(&tb.id) {
                    tb.x += dx;
                    tb.y += dy;
                }
            }
        }
        self.dirty = true;
    }

    pub(super) fn compute_selection_bounds(&self) -> Option<[f32; 4]> {
        if !self.has_selection() {
            return None;
        }
        let page = self.doc.pages.get(self.active_page_idx)?;
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut any = false;

        let mut merge = |b: [f32; 4]| {
            min_x = min_x.min(b[0]);
            min_y = min_y.min(b[1]);
            max_x = max_x.max(b[2]);
            max_y = max_y.max(b[3]);
            any = true;
        };

        for layer in &page.layers {
            for s in &layer.strokes {
                if self.selected_stroke_ids.contains(&s.id) {
                    if let Some(b) = s.bounding_box() {
                        merge(b);
                    }
                }
            }
            for sh in &layer.shapes {
                if self.selected_shape_ids.contains(&sh.id) {
                    merge(sh.bounds());
                }
            }
            for t in &layer.tapes {
                if self.selected_tape_ids.contains(&t.id) {
                    merge(t.bounds());
                }
            }
            for tb in &layer.text_boxes {
                if self.selected_text_ids.contains(&tb.id) {
                    merge(tb.bounds());
                }
            }
        }

        if any {
            Some([min_x, min_y, max_x, max_y])
        } else {
            None
        }
    }

    /// Delete all currently selected elements (pushes undo snapshot).
    pub fn delete_selection(&mut self) {
        if !self.has_selection() {
            return;
        }
        self.push_undo_snapshot();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            for layer in &mut page.layers {
                if layer.locked {
                    continue;
                }
                layer.strokes.retain(|s| !self.selected_stroke_ids.contains(&s.id));
                layer.shapes.retain(|s| !self.selected_shape_ids.contains(&s.id));
                layer.tapes.retain(|t| !self.selected_tape_ids.contains(&t.id));
                layer.text_boxes.retain(|tb| !self.selected_text_ids.contains(&tb.id));
            }
            self.dirty = true;
        }
        self.clear_selection();
    }

    /// Duplicate all currently selected elements with a `(20, 20)` offset.
    pub fn duplicate_selection(&mut self) {
        if !self.has_selection() {
            return;
        }
        self.push_undo_snapshot();
        let mut new_strokes = Vec::new();
        let mut new_shapes = Vec::new();
        let mut new_tapes = Vec::new();
        let mut new_texts = Vec::new();

        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            for layer in &mut page.layers {
                if layer.locked {
                    continue;
                }
                let mut cloned_strokes = Vec::new();
                for s in &layer.strokes {
                    if self.selected_stroke_ids.contains(&s.id) {
                        let mut c = s.clone();
                        c.id = generate_id("stroke");
                        for pt in &mut c.points {
                            pt.x += 20.0;
                            pt.y += 20.0;
                        }
                        new_strokes.push(c.id.clone());
                        cloned_strokes.push(c);
                    }
                }
                layer.strokes.extend(cloned_strokes);

                let mut cloned_shapes = Vec::new();
                for sh in &layer.shapes {
                    if self.selected_shape_ids.contains(&sh.id) {
                        let mut c = sh.clone();
                        c.id = generate_id("shape");
                        translate_shape(&mut c, 20.0, 20.0);
                        new_shapes.push(c.id.clone());
                        cloned_shapes.push(c);
                    }
                }
                layer.shapes.extend(cloned_shapes);

                let mut cloned_tapes = Vec::new();
                for t in &layer.tapes {
                    if self.selected_tape_ids.contains(&t.id) {
                        let mut c = t.clone();
                        c.id = generate_id("tape");
                        c.x += 20.0;
                        c.y += 20.0;
                        new_tapes.push(c.id.clone());
                        cloned_tapes.push(c);
                    }
                }
                layer.tapes.extend(cloned_tapes);

                let mut cloned_texts = Vec::new();
                for tb in &layer.text_boxes {
                    if self.selected_text_ids.contains(&tb.id) {
                        let mut c = tb.clone();
                        c.id = generate_id("text");
                        c.x += 20.0;
                        c.y += 20.0;
                        new_texts.push(c.id.clone());
                        cloned_texts.push(c);
                    }
                }
                layer.text_boxes.extend(cloned_texts);
            }
            self.dirty = true;
        }

        self.selected_stroke_ids = new_strokes;
        self.selected_shape_ids = new_shapes;
        self.selected_tape_ids = new_tapes;
        self.selected_text_ids = new_texts;
    }

    pub fn recolor_selection(&mut self, color: RgbaColor) {
        if !self.has_selection() {
            return;
        }
        self.push_undo_snapshot();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            for layer in &mut page.layers {
                if layer.locked {
                    continue;
                }
                for s in &mut layer.strokes {
                    if self.selected_stroke_ids.contains(&s.id) {
                        s.color = color;
                    }
                }
                for sh in &mut layer.shapes {
                    if self.selected_shape_ids.contains(&sh.id) {
                        sh.stroke_color = color;
                    }
                }
                for tb in &mut layer.text_boxes {
                    if self.selected_text_ids.contains(&tb.id) {
                        tb.text_color = color;
                    }
                }
            }
            self.dirty = true;
        }
    }

    pub fn move_selection_to_layer(&mut self, target_layer_id: &str) {
        if !self.has_selection() {
            return;
        }
        self.push_undo_snapshot();
        let mut extracted_strokes = Vec::new();
        let mut extracted_shapes = Vec::new();
        let mut extracted_tapes = Vec::new();
        let mut extracted_texts = Vec::new();

        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            for layer in &mut page.layers {
                if layer.locked || layer.id == target_layer_id {
                    continue;
                }
                let mut i = 0;
                while i < layer.strokes.len() {
                    if self.selected_stroke_ids.contains(&layer.strokes[i].id) {
                        extracted_strokes.push(layer.strokes.remove(i));
                    } else {
                        i += 1;
                    }
                }
                let mut i = 0;
                while i < layer.shapes.len() {
                    if self.selected_shape_ids.contains(&layer.shapes[i].id) {
                        extracted_shapes.push(layer.shapes.remove(i));
                    } else {
                        i += 1;
                    }
                }
                let mut i = 0;
                while i < layer.tapes.len() {
                    if self.selected_tape_ids.contains(&layer.tapes[i].id) {
                        extracted_tapes.push(layer.tapes.remove(i));
                    } else {
                        i += 1;
                    }
                }
                let mut i = 0;
                while i < layer.text_boxes.len() {
                    if self.selected_text_ids.contains(&layer.text_boxes[i].id) {
                        extracted_texts.push(layer.text_boxes.remove(i));
                    } else {
                        i += 1;
                    }
                }
            }
            if let Some(target) = page.layers.iter_mut().find(|l| l.id == target_layer_id) {
                target.strokes.extend(extracted_strokes);
                target.shapes.extend(extracted_shapes);
                target.tapes.extend(extracted_tapes);
                target.text_boxes.extend(extracted_texts);
            }
            self.dirty = true;
        }
    }

    fn render_lasso_floating_bar(
        &mut self,
        egui_ctx: &egui::Context,
        t: &Tokens,
        pos: Pos2,
        ctx: &mut PluginContext,
    ) {
        let clamped_pos = pos2(pos.x.max(20.0), pos.y.max(96.0));
        let layers_info: Vec<(String, String)> = self
            .doc
            .pages
            .get(self.active_page_idx)
            .map(|p| p.layers.iter().map(|l| (l.id.clone(), l.name.clone())).collect())
            .unwrap_or_default();

        let mut dup = false;
        let mut del = false;
        let mut clear = false;
        let mut recolor: Option<RgbaColor> = None;
        let mut move_to: Option<String> = None;

        egui::Area::new(egui::Id::new("drawing_lasso_actions"))
            .fixed_pos(clamped_pos)
            .order(egui::Order::Foreground)
            .show(egui_ctx, |ui| {
                Frame::NONE
                    .fill(t.card)
                    .stroke(Stroke::new(1.0, t.accent_border))
                    .corner_radius(CornerRadius::same(t.radius_sm as u8))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if ui.add(egui::Button::new(RichText::new("Duplicate").size(11.0))).clicked() {
                                dup = true;
                            }
                            if ui
                                .add(egui::Button::new(RichText::new("Delete").size(11.0).color(t.danger)))
                                .clicked()
                            {
                                del = true;
                            }
                            ui.separator();
                            for (c, tip) in [
                                (RgbaColor::BLACK, "Black"),
                                (RgbaColor::BLUE, "Blue"),
                                (RgbaColor::RED, "Red"),
                                (RgbaColor::GREEN, "Green"),
                            ] {
                                let (r, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
                                ui.painter()
                                    .circle_filled(r.center(), 6.0, Color32::from_rgb(c.r, c.g, c.b));
                                if resp.on_hover_text(format!("Recolor {tip}")).clicked() {
                                    recolor = Some(c);
                                }
                            }
                            if layers_info.len() > 1 {
                                ui.separator();
                                egui::ComboBox::from_id_salt("lasso_move_layer")
                                    .width(85.0)
                                    .selected_text("Move Layer")
                                    .show_ui(ui, |ui| {
                                        for (id, name) in &layers_info {
                                            if ui.selectable_label(false, name).clicked() {
                                                move_to = Some(id.clone());
                                            }
                                        }
                                    });
                            }
                            if ui.add(egui::Button::new(RichText::new("✕").size(11.0))).clicked() {
                                clear = true;
                            }
                        });
                    });
            });

        if dup {
            self.duplicate_selection();
            ctx.toast("Duplicated selection");
        }
        if let Some(c) = recolor {
            self.recolor_selection(c);
        }
        if let Some(lid) = move_to {
            self.move_selection_to_layer(&lid);
            ctx.toast("Moved selection to layer");
        }
        if del {
            self.delete_selection();
        } else if clear {
            self.clear_selection();
        }
    }
}
