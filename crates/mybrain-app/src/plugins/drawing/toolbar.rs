//! Top tab bar and responsive drawing tool palette.

use eframe::egui::{
    self, vec2, Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use mybrain_core::drawing::{PenType, RgbaColor};

use crate::plugins::PluginContext;
use crate::theme::{self, Tokens};

use super::state::{
    color32_to_rgba, rgba_to_color32, ActiveTool, EraserMode, ShapeToolKind,
};
use super::DrawingPlugin;

type IconPainter = fn(&egui::Painter, Rect, Color32);

impl DrawingPlugin {
    /// Render notebook tabs bar at top of workspace.
    pub(super) fn render_tab_bar(&mut self, ui: &mut Ui, t: &Tokens, ctx: &mut PluginContext) {
        Frame::NONE
            .fill(t.dock)
            .stroke(Stroke::new(1.0, t.separator))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 4.0);

                    let new_btn = ui.add(
                        egui::Button::new(
                            RichText::new("+ New Drawing").size(12.0).color(t.accent_text),
                        )
                        .fill(t.accent)
                        .corner_radius(CornerRadius::same(t.radius_sm as u8)),
                    );
                    if new_btn.on_hover_text("Create a new Drawing Document").clicked() {
                        self.show_new_notebook_dialog = true;
                    }

                    let import_pdf_btn = ui.add(
                        egui::Button::new(RichText::new("Import PDF").size(12.0).color(t.text))
                            .corner_radius(CornerRadius::same(t.radius_sm as u8)),
                    );
                    if import_pdf_btn
                        .on_hover_text("Import a PDF as a new notebook or append to current document")
                        .clicked()
                    {
                        self.import_pdf_append_to_current = false;
                        self.show_import_pdf_dialog = true;
                    }

                    ui.separator();

                    let mut tab_to_close: Option<String> = None;
                    let mut tab_to_select: Option<String> = None;

                    for tab_path in &self.open_tabs {
                        let is_active = self.active_path.as_deref() == Some(tab_path.as_str());
                        let name = tab_path
                            .rsplit('/')
                            .next()
                            .unwrap_or(tab_path)
                            .trim_end_matches(".drawing")
                            .trim_end_matches(".noteful")
                            .trim_end_matches(".json");

                        let tab_frame = Frame::NONE
                            .fill(if is_active { t.card } else { t.dock })
                            .stroke(if is_active {
                                Stroke::new(1.0, t.accent_border)
                            } else {
                                Stroke::new(1.0, t.separator)
                            })
                            .corner_radius(CornerRadius::same(t.radius_sm as u8))
                            .inner_margin(Margin::symmetric(8, 4));

                        tab_frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let label = ui.add(
                                    egui::Label::new(
                                        RichText::new(name)
                                            .size(12.0)
                                            .color(if is_active { t.text } else { t.text_dim }),
                                    )
                                    .sense(Sense::click()),
                                );
                                if label.clicked() && !is_active {
                                    tab_to_select = Some(tab_path.clone());
                                }

                                if self.open_tabs.len() > 1
                                    && theme::icon_close_button(ui, t).clicked()
                                {
                                    tab_to_close = Some(tab_path.clone());
                                }
                            });
                        });
                    }

                    if let Some(sel) = tab_to_select {
                        self.open_notebook(&sel, ctx);
                    }
                    if let Some(cls) = tab_to_close {
                        if self.active_path.as_deref() == Some(&cls) && self.dirty {
                            self.save_notebook(ctx);
                        }
                        self.open_tabs.retain(|p| p != &cls);
                        if self.active_path.as_deref() == Some(&cls) {
                            if let Some(next) = self.open_tabs.first().cloned() {
                                self.open_notebook(&next, ctx);
                            } else {
                                self.active_path = None;
                            }
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Export").size(12.0))).clicked() {
                            self.show_export_dialog = true;
                        }

                        let night_label = if self.night_mode { "Night" } else { "Day" };
                        if ui
                            .add(egui::Button::new(RichText::new(night_label).size(12.0)))
                            .on_hover_text("Toggle Night Mode color inversion")
                            .clicked()
                        {
                            self.night_mode = !self.night_mode;
                        }

                        if self.dirty {
                            let save_btn = ui.add(
                                egui::Button::new(
                                    RichText::new("Save*").size(12.0).color(t.warning),
                                )
                                .corner_radius(CornerRadius::same(t.radius_sm as u8)),
                            );
                            if save_btn.on_hover_text("Save document (Ctrl+S)").clicked() {
                                self.save_notebook(ctx);
                            }
                        }
                    });
                });
            });
    }

    /// Render Drawing toolbar (tools with vector icons, Undo/Redo, per-tool controls, page nav, drawers).
    pub(super) fn render_tool_palette(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        ctx: &mut PluginContext,
    ) {
        Frame::NONE
            .fill(t.card)
            .stroke(Stroke::new(1.0, t.card_border))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;

                    // Row 1: Undo/Redo, Tool selector buttons, and Right-side Drawer/Page/Zoom controls
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

                        // Undo / Redo
                        let can_undo = !self.undo_stack.is_empty();
                        let can_redo = !self.redo_stack.is_empty();
                        if icon_only_button(
                            ui,
                            t,
                            can_undo,
                            theme::paint_undo_icon,
                            "Undo (Ctrl+Z)",
                        ) {
                            self.undo();
                        }
                        if icon_only_button(
                            ui,
                            t,
                            can_redo,
                            theme::paint_redo_icon,
                            "Redo (Ctrl+Shift+Z / Ctrl+Y)",
                        ) {
                            self.redo();
                        }

                        ui.separator();

                        let tools: [(ActiveTool, &str, IconPainter, &str); 9] = [
                            (ActiveTool::Pen, "Pen", theme::paint_pencil_icon, "Vector Pen (P) - hold at end for Auto-Shape"),
                            (ActiveTool::Highlighter, "Highl.", theme::paint_highlighter_icon, "Translucent Highlighter (H)"),
                            (ActiveTool::Eraser, "Eraser", theme::paint_eraser_icon, "Whole Stroke / Segment Eraser (E)"),
                            (ActiveTool::Tape, "Tape", theme::paint_tape_icon, "Active Recall Study Tape (T)"),
                            (ActiveTool::Lasso, "Lasso", theme::paint_lasso_icon, "Lasso Select, Move, Duplicate, Recolor (L)"),
                            (ActiveTool::Shape, "Shape", theme::paint_shape_icon, "Geometric Shapes (S)"),
                            (ActiveTool::Text, "Text", theme::paint_text_icon, "Text Box Tool (X)"),
                            (ActiveTool::Laser, "Laser", theme::paint_laser_icon, "Presentation Laser Pointer (R)"),
                            (ActiveTool::Hand, "Pan", theme::paint_hand_icon, "Pan & Zoom / Tap Study Tapes (G)"),
                        ];

                        for (tool, label, icon_fn, tip) in tools {
                            let is_active = self.active_tool == tool;
                            if tool_chip_button(ui, t, is_active, label, icon_fn, tip) {
                                self.active_tool = tool;
                                if tool != ActiveTool::Lasso {
                                    self.clear_selection();
                                }
                                if tool != ActiveTool::Text {
                                    self.editing_text_id = None;
                                }
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            // Layers Drawer Toggle
                            let layer_count = self
                                .doc
                                .pages
                                .get(self.active_page_idx)
                                .map(|p| p.layers.len())
                                .unwrap_or(1);
                            if drawer_toggle_button(
                                ui,
                                t,
                                self.show_layers_drawer,
                                &format!("Layers ({layer_count})"),
                                theme::paint_layers_icon,
                                "Toggle Layers Drawer (Ctrl+L)",
                            ) {
                                self.show_layers_drawer = !self.show_layers_drawer;
                            }

                            // Pages Drawer Toggle
                            let total_pages = self.doc.page_count();
                            if drawer_toggle_button(
                                ui,
                                t,
                                self.show_pages_drawer,
                                &format!("Pages ({total_pages})"),
                                theme::paint_pages_icon,
                                "Toggle Pages Organizer Drawer",
                            ) {
                                self.show_pages_drawer = !self.show_pages_drawer;
                            }

                            ui.separator();

                            // Zoom reset
                            let zoom_pct = (self.zoom * 100.0).round() as i32;
                            if ui
                                .add(egui::Button::new(RichText::new(format!("{zoom_pct}%")).size(11.0)))
                                .on_hover_text("Reset Zoom & Pan to 100% (Ctrl+0)")
                                .clicked()
                            {
                                self.zoom = 1.0;
                                self.pan = Vec2::ZERO;
                            }

                            ui.separator();

                            // Page Jumper
                            let cur_page = self.active_page_idx + 1;
                            if ui
                                .add_enabled(
                                    self.active_page_idx + 1 < total_pages,
                                    egui::Button::new("▶"),
                                )
                                .on_hover_text("Next page (PageDown)")
                                .clicked()
                            {
                                self.active_page_idx += 1;
                                self.clear_selection();
                                self.editing_text_id = None;
                            }
                            ui.label(RichText::new(format!("{cur_page} / {total_pages}")).size(12.0));
                            if ui
                                .add_enabled(self.active_page_idx > 0, egui::Button::new("◀"))
                                .on_hover_text("Previous page (PageUp)")
                                .clicked()
                            {
                                self.active_page_idx = self.active_page_idx.saturating_sub(1);
                                self.clear_selection();
                                self.editing_text_id = None;
                            }

                            if ui
                                .add(egui::Button::new(RichText::new("+ Page").size(11.5)))
                                .on_hover_text("Insert new page with matching template")
                                .clicked()
                            {
                                self.push_undo_snapshot();
                                self.active_page_idx = self.doc.add_page();
                                self.dirty = true;
                            }

                            if ui
                                .add(egui::Button::new(RichText::new("PDF+").size(11.5)))
                                .on_hover_text("Import & append PDF pages to this document")
                                .clicked()
                            {
                                self.import_pdf_append_to_current = true;
                                self.show_import_pdf_dialog = true;
                            }

                            if let Some(pdf_bg) = self
                                .doc
                                .pages
                                .get(self.active_page_idx)
                                .and_then(|p| p.pdf_background.as_ref())
                            {
                                ui.label(
                                    RichText::new(format!(
                                        "{} (p.{}/{})",
                                        pdf_bg.title, pdf_bg.page_number, pdf_bg.total_pages
                                    ))
                                    .size(11.0)
                                    .color(t.accent),
                                );
                            }
                        });
                    });

                    // Row 2: Tool-specific parameter controls (always wraps cleanly)
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        self.render_active_tool_options(ui, t, ctx);
                    });
                });
            });
    }

    fn render_active_tool_options(
        &mut self,
        ui: &mut Ui,
        t: &Tokens,
        ctx: &mut PluginContext,
    ) {
        match self.active_tool {
            ActiveTool::Pen => {
                let colors = [
                    (RgbaColor::BLACK, "Black"),
                    (RgbaColor::BLUE, "Blue"),
                    (RgbaColor::RED, "Red"),
                    (RgbaColor::GREEN, "Green"),
                    (RgbaColor::new(147, 51, 234, 255), "Purple"),
                ];
                color_swatch_row(ui, t, &colors, &mut self.pen_color);
                custom_color_picker(ui, &mut self.pen_color, "Custom pen color");

                ui.separator();
                ui.label(RichText::new("Size:").size(11.0).color(t.text_dim));
                ui.add(egui::Slider::new(&mut self.pen_width, 1.0..=14.0).max_decimals(1));

                ui.separator();
                let pen_types = [
                    (PenType::Fountain, "Fountain", "Expressive calligraphy nib with dynamic pressure"),
                    (PenType::Ballpoint, "Ballpoint", "Uniform, firm ink line with subtle pressure"),
                    (PenType::Brush, "Brush", "Broad dynamic range from fine hairline to rich stroke"),
                ];
                for (pt, name, desc) in pen_types {
                    let is_active = self.pen_type == pt;
                    let btn = ui.add(
                        egui::Button::new(
                            RichText::new(name)
                                .size(11.0)
                                .color(if is_active { t.accent_text } else { t.text }),
                        )
                        .fill(if is_active { t.accent } else { Color32::TRANSPARENT })
                        .stroke(if is_active {
                            Stroke::NONE
                        } else {
                            Stroke::new(1.0, t.separator)
                        })
                        .corner_radius(CornerRadius::same(t.radius_sm as u8)),
                    );
                    if btn.on_hover_text(desc).clicked() {
                        self.pen_type = pt;
                    }
                }

                ui.separator();
                let auto_label = if self.pen_auto_shape {
                    "Auto-Shape: ON"
                } else {
                    "Auto-Shape: OFF"
                };
                if ui
                    .add(egui::Button::new(RichText::new(auto_label).size(11.0)))
                    .on_hover_text("Hold at stroke end (>350ms) to snap to line, rectangle, or ellipse")
                    .clicked()
                {
                    self.pen_auto_shape = !self.pen_auto_shape;
                }

                if self.stylus_pressure.is_some() {
                    ui.label(RichText::new("Stylus Active").size(11.0).color(t.accent).strong());
                }
            }
            ActiveTool::Highlighter => {
                let colors = [
                    (RgbaColor::YELLOW_HIGHLIGHT, "Yellow"),
                    (RgbaColor::GREEN_HIGHLIGHT, "Green"),
                    (RgbaColor::BLUE_HIGHLIGHT, "Blue"),
                    (RgbaColor::ORANGE_HIGHLIGHT, "Orange"),
                    (RgbaColor::PURPLE_HIGHLIGHT, "Purple"),
                ];
                color_swatch_row(ui, t, &colors, &mut self.highlighter_color);
                custom_color_picker(ui, &mut self.highlighter_color, "Custom highlighter color");

                ui.separator();
                ui.label(RichText::new("Width:").size(11.0).color(t.text_dim));
                ui.add(egui::Slider::new(&mut self.highlighter_width, 8.0..=36.0).max_decimals(0));

                let straight_txt = if self.highlighter_straight {
                    "Straight Line: ON"
                } else {
                    "Straight Line: OFF"
                };
                if ui
                    .add(egui::Button::new(RichText::new(straight_txt).size(11.0)))
                    .clicked()
                {
                    self.highlighter_straight = !self.highlighter_straight;
                }
            }
            ActiveTool::Eraser => {
                let mode_txt = match self.eraser_mode {
                    EraserMode::WholeStroke => "Mode: Whole Stroke",
                    EraserMode::Segment => "Mode: Segment Split",
                };
                if ui
                    .add(egui::Button::new(RichText::new(mode_txt).size(11.0)))
                    .on_hover_text("Switch between Whole Stroke and Segment eraser")
                    .clicked()
                {
                    self.eraser_mode = match self.eraser_mode {
                        EraserMode::WholeStroke => EraserMode::Segment,
                        EraserMode::Segment => EraserMode::WholeStroke,
                    };
                }

                ui.separator();
                ui.label(RichText::new("Size:").size(11.0).color(t.text_dim));
                ui.add(egui::Slider::new(&mut self.eraser_size, 6.0..=64.0).max_decimals(0));

                ui.separator();
                ui.checkbox(&mut self.erase_highlight_only, "Highlight Only");
                ui.checkbox(&mut self.erase_shapes, "Shapes");
                ui.checkbox(&mut self.erase_tapes, "Tapes");
                ui.checkbox(&mut self.erase_text_boxes, "Text");
            }
            ActiveTool::Tape => {
                let tape_colors = [
                    (RgbaColor::TAPE_YELLOW, "Yellow Tape"),
                    (RgbaColor::TAPE_BLUE, "Blue Tape"),
                    (RgbaColor::TAPE_PINK, "Pink Tape"),
                    (RgbaColor::TAPE_GREEN, "Green Tape"),
                ];
                for (c, name) in tape_colors {
                    let c32 = Color32::from_rgb(c.r, c.g, c.b);
                    let is_sel = self.tape_color == c;
                    let (rect, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                    ui.painter().rect_filled(rect, CornerRadius::same(2), c32);
                    if is_sel {
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(2),
                            Stroke::new(1.5, t.text),
                            egui::StrokeKind::Outside,
                        );
                    }
                    if resp.on_hover_text(name).clicked() {
                        self.tape_color = c;
                    }
                }

                ui.separator();
                if ui
                    .add(egui::Button::new(RichText::new("Cover All").size(11.0)))
                    .on_hover_text("Conceal all study tapes for quiz testing")
                    .clicked()
                {
                    self.push_undo_snapshot();
                    self.doc.cover_all_tapes();
                    self.dirty = true;
                    ctx.toast("Concealed all study tapes");
                }
                if ui
                    .add(egui::Button::new(RichText::new("Reveal All").size(11.0)))
                    .on_hover_text("Reveal all study tapes")
                    .clicked()
                {
                    self.push_undo_snapshot();
                    self.doc.reveal_all_tapes();
                    self.dirty = true;
                    ctx.toast("Revealed all study tapes");
                }
            }
            ActiveTool::Shape => {
                let shape_options = [
                    (ShapeToolKind::Rectangle, "Box"),
                    (ShapeToolKind::Ellipse, "Oval"),
                    (ShapeToolKind::Line, "Line"),
                    (ShapeToolKind::Arrow, "Arrow"),
                ];
                for (k, lbl) in shape_options {
                    let sel = self.shape_kind == k;
                    if ui
                        .add(
                            egui::Button::new(RichText::new(lbl).size(11.0))
                                .fill(if sel { t.accent_soft } else { Color32::TRANSPARENT }),
                        )
                        .clicked()
                    {
                        self.shape_kind = k;
                    }
                }
                ui.separator();
                let colors = [
                    (RgbaColor::BLACK, "Black"),
                    (RgbaColor::BLUE, "Blue"),
                    (RgbaColor::RED, "Red"),
                    (RgbaColor::GREEN, "Green"),
                ];
                color_swatch_row(ui, t, &colors, &mut self.shape_color);
                custom_color_picker(ui, &mut self.shape_color, "Custom shape stroke color");
                ui.separator();
                ui.label(RichText::new("Width:").size(11.0).color(t.text_dim));
                ui.add(egui::Slider::new(&mut self.shape_width, 1.0..=12.0).max_decimals(1));
                ui.checkbox(&mut self.shape_filled, "Fill");
                if self.shape_filled {
                    custom_color_picker(ui, &mut self.shape_fill_color, "Shape fill color");
                }
            }
            ActiveTool::Text => {
                let colors = [
                    (RgbaColor::BLACK, "Black"),
                    (RgbaColor::BLUE, "Blue"),
                    (RgbaColor::RED, "Red"),
                    (RgbaColor::GREEN, "Green"),
                ];
                color_swatch_row(ui, t, &colors, &mut self.text_color);
                custom_color_picker(ui, &mut self.text_color, "Custom text color");
                ui.separator();
                ui.label(RichText::new("Font:").size(11.0).color(t.text_dim));
                ui.add(egui::Slider::new(&mut self.text_font_size, 10.0..=48.0).max_decimals(0));
                ui.checkbox(&mut self.text_has_border, "Box Border");
                ui.label(
                    RichText::new("Click to create, drag to move, double-click to edit")
                        .size(11.0)
                        .color(t.text_dim),
                );
            }
            ActiveTool::Lasso => {
                ui.label(
                    RichText::new("Draw loop to select elements, then drag to move or use floating actions (Del to delete)")
                        .size(11.0)
                        .color(t.text_dim),
                );
                if self.has_selection()
                    && ui
                        .add(egui::Button::new(RichText::new("Clear Selection").size(11.0)))
                        .clicked()
                {
                    self.clear_selection();
                }
            }
            ActiveTool::Laser => {
                ui.label(
                    RichText::new("Move cursor on page for fading presentation laser trail")
                        .size(11.0)
                        .color(t.text_dim),
                );
            }
            ActiveTool::Hand => {
                ui.label(
                    RichText::new("Drag to pan • Ctrl+Scroll to zoom • Tap study tapes to reveal/conceal")
                        .size(11.0)
                        .color(t.text_dim),
                );
            }
        }
    }
}

fn color_swatch_row(
    ui: &mut Ui,
    t: &Tokens,
    colors: &[(RgbaColor, &str)],
    current: &mut RgbaColor,
) {
    for &(c, name) in colors {
        let c32 = Color32::from_rgb(c.r, c.g, c.b);
        let is_sel = *current == c;
        let (rect, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
        ui.painter().circle_filled(rect.center(), 6.5, c32);
        if is_sel {
            ui.painter()
                .circle_stroke(rect.center(), 8.2, Stroke::new(1.5, t.text));
        }
        if resp.on_hover_text(name).clicked() {
            *current = c;
        }
    }
}

fn custom_color_picker(ui: &mut Ui, color: &mut RgbaColor, tip: &str) {
    let mut c32 = rgba_to_color32(*color);
    let resp = ui.color_edit_button_srgba(&mut c32);
    if resp.changed() {
        *color = color32_to_rgba(c32);
    }
    resp.on_hover_text(tip);
}

fn icon_only_button(
    ui: &mut Ui,
    t: &Tokens,
    enabled: bool,
    painter_fn: IconPainter,
    tooltip: &str,
) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), Sense::click());
        let bg = if !enabled {
            Color32::TRANSPARENT
        } else if resp.hovered() {
            t.hover
        } else {
            t.field
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(t.radius_sm as u8), bg);
        let icon_color = if !enabled {
            t.text_faint
        } else if resp.hovered() {
            t.text
        } else {
            t.icon
        };
        painter_fn(ui.painter(), rect.shrink(3.0), icon_color);
        resp.on_hover_text(tooltip).clicked()
    })
    .inner
}

fn tool_chip_button(
    ui: &mut Ui,
    t: &Tokens,
    active: bool,
    label: &str,
    painter_fn: IconPainter,
    tooltip: &str,
) -> bool {
    let text_w = label.len() as f32 * 6.5;
    let total_w = 22.0 + text_w + 8.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, 24.0), Sense::click());
    let bg = if active {
        t.accent
    } else if resp.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0, t.separator)
    };
    let fg = if active { t.accent_text } else { t.text };

    ui.painter().rect(
        rect,
        CornerRadius::same(t.radius_sm as u8),
        bg,
        stroke,
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(18.0, 18.0));
    painter_fn(ui.painter(), icon_rect, fg);
    ui.painter().text(
        eframe::egui::pos2(icon_rect.right() + 3.0, rect.center().y),
        eframe::egui::Align2::LEFT_CENTER,
        label,
        eframe::egui::FontId::proportional(11.5),
        fg,
    );
    resp.on_hover_text(tooltip).clicked()
}

fn drawer_toggle_button(
    ui: &mut Ui,
    t: &Tokens,
    active: bool,
    label: &str,
    painter_fn: IconPainter,
    tooltip: &str,
) -> bool {
    let text_w = label.len() as f32 * 6.2;
    let total_w = 22.0 + text_w + 10.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(total_w, 24.0), Sense::click());
    let bg = if active {
        t.accent
    } else if resp.hovered() {
        t.hover
    } else {
        t.field
    };
    let fg = if active { t.accent_text } else { t.text };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(t.radius_sm as u8), bg);
    let icon_rect = Rect::from_min_size(rect.min + vec2(4.0, 3.0), vec2(18.0, 18.0));
    painter_fn(ui.painter(), icon_rect, fg);
    ui.painter().text(
        eframe::egui::pos2(icon_rect.right() + 3.0, rect.center().y),
        eframe::egui::Align2::LEFT_CENTER,
        label,
        eframe::egui::FontId::proportional(11.5),
        fg,
    );
    resp.on_hover_text(tooltip).clicked()
}
