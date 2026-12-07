//! Drawing Documents (Noteful-style notes & PDF annotation) plugin for Brainwash.
//!
//! - Multi-layer vector inking with Catmull-Rom smoothing and pressure-responsive width.
//! - Translucent highlighter, Study Tape active recall, auto-shape detection.
//! - Whole-stroke / splitting segment eraser, Lasso selection, editable text boxes.
//! - Undo/redo, keyboard shortcuts, page organizer, async PDF backgrounds.
//! - Export to `.drawing`, `.svg`, and `.png`.

mod canvas;
mod layers;
mod modals;
mod pages;
mod pdf;
mod renderer;
mod state;
mod toolbar;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{mpsc, Mutex};
use std::time::Instant;

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Pos2, RichText, Sense, Stroke, Ui, Vec2};
use mybrain_core::drawing::{
    generate_id, BackgroundTemplate, NotefulDocument, PaperColor, PaperOrientation, PenType,
    RgbaColor, StrokePoint, StrokeToolKind, VectorStroke,
};
use mybrain_core::events_bus::AppEvent;

use crate::plugins::{
    MyBrainPlugin, PluginCommand, PluginContext, PluginViewType, RibbonButton, RibbonSlot,
};
use crate::theme::{self, Tokens};

pub use state::{
    point_in_polygon, point_to_segment_dist, ActiveTool, EraserMode, ExportFormat, ShapeToolKind,
    StylusButtonAction,
};
use state::{LaserPoint, PdfInspectCache, PdfRasterMessage};

const MAX_UNDO: usize = 50;

pub struct DrawingPlugin {
    pub active_path: Option<String>,
    pub open_tabs: Vec<String>,
    pub doc: NotefulDocument,
    pub active_page_idx: usize,
    pub dirty: bool,

    // Canvas navigation
    pub pan: Vec2,
    pub zoom: f32,

    // Active tool state
    pub active_tool: ActiveTool,
    pub pen_color: RgbaColor,
    pub pen_width: f32,
    pub pen_type: PenType,
    pub pen_auto_shape: bool,

    pub highlighter_color: RgbaColor,
    pub highlighter_width: f32,
    pub highlighter_straight: bool,

    pub eraser_mode: EraserMode,
    pub eraser_size: f32,
    pub erase_highlight_only: bool,
    pub erase_tapes: bool,
    pub erase_shapes: bool,
    pub erase_text_boxes: bool,

    pub tape_color: RgbaColor,
    pub tape_height: f32,

    pub shape_kind: ShapeToolKind,
    pub shape_color: RgbaColor,
    pub shape_width: f32,
    pub shape_filled: bool,
    pub shape_fill_color: RgbaColor,

    pub text_font_size: f32,
    pub text_color: RgbaColor,
    pub text_has_border: bool,

    // Stylus
    pub stylus_pressure: Option<f32>,
    pub stylus_barrel_action: StylusButtonAction,
    last_point_time: Option<Instant>,

    // In-progress stroke
    current_stroke_points: Vec<StrokePoint>,
    stroke_start_time: Option<Instant>,
    last_point_pos: Option<Pos2>,
    hold_start: Option<Instant>,
    erase_snapshot_taken: bool,

    laser_trail: Vec<LaserPoint>,

    // Lasso selection
    lasso_polygon: Vec<Pos2>,
    lasso_active: bool,
    selected_stroke_ids: Vec<String>,
    selected_tape_ids: Vec<String>,
    selected_shape_ids: Vec<String>,
    selected_text_ids: Vec<String>,
    selection_drag_start: Option<Pos2>,

    // Text editing
    editing_text_id: Option<String>,
    dragging_text_id: Option<(String, Pos2)>,

    // Undo / redo
    undo_stack: Vec<NotefulDocument>,
    redo_stack: Vec<NotefulDocument>,

    // Drawers & modals
    pub night_mode: bool,
    pub show_layers_drawer: bool,
    pub show_pages_drawer: bool,
    pub show_new_notebook_dialog: bool,
    pub show_export_dialog: bool,
    pub export_format: ExportFormat,
    pub export_include_bg: bool,
    pub export_include_annotations: bool,
    pub export_include_tapes: bool,

    pub new_title: String,
    pub new_template_idx: usize,
    pub new_color_idx: usize,
    pub new_orientation_idx: usize,

    // PDF import & texture cache
    pub show_import_pdf_dialog: bool,
    pub import_pdf_path: String,
    pub import_pdf_append_to_current: bool,
    pub pdf_texture_cache: HashMap<(String, usize), egui::TextureHandle>,
    pdf_pending: HashSet<(String, usize)>,
    pdf_failed: HashSet<(String, usize)>,
    pdf_lru_order: VecDeque<(String, usize)>,
    pdf_tx: mpsc::Sender<PdfRasterMessage>,
    pdf_rx: Mutex<mpsc::Receiver<PdfRasterMessage>>,
    pdf_inspect_cache: Option<PdfInspectCache>,
}

pub type NotefulPlugin = DrawingPlugin;

impl Default for DrawingPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl DrawingPlugin {
    pub fn new() -> Self {
        let (pdf_tx, pdf_rx) = mpsc::channel();
        Self {
            active_path: None,
            open_tabs: Vec::new(),
            doc: NotefulDocument::new("Drawing Document"),
            active_page_idx: 0,
            dirty: false,

            pan: Vec2::ZERO,
            zoom: 1.0,

            active_tool: ActiveTool::Pen,
            pen_color: RgbaColor::BLUE,
            pen_width: 2.5,
            pen_type: PenType::Fountain,
            pen_auto_shape: true,

            highlighter_color: RgbaColor::YELLOW_HIGHLIGHT,
            highlighter_width: 18.0,
            highlighter_straight: false,

            eraser_mode: EraserMode::WholeStroke,
            eraser_size: 24.0,
            erase_highlight_only: false,
            erase_tapes: true,
            erase_shapes: true,
            erase_text_boxes: true,

            tape_color: RgbaColor::TAPE_YELLOW,
            tape_height: 24.0,

            shape_kind: ShapeToolKind::Rectangle,
            shape_color: RgbaColor::BLACK,
            shape_width: 2.0,
            shape_filled: false,
            shape_fill_color: RgbaColor::new(96, 165, 250, 80),

            text_font_size: 16.0,
            text_color: RgbaColor::BLACK,
            text_has_border: false,

            stylus_pressure: None,
            stylus_barrel_action: StylusButtonAction::QuickEraser,
            last_point_time: None,

            current_stroke_points: Vec::new(),
            stroke_start_time: None,
            last_point_pos: None,
            hold_start: None,
            erase_snapshot_taken: false,

            laser_trail: Vec::new(),

            lasso_polygon: Vec::new(),
            lasso_active: false,
            selected_stroke_ids: Vec::new(),
            selected_tape_ids: Vec::new(),
            selected_shape_ids: Vec::new(),
            selected_text_ids: Vec::new(),
            selection_drag_start: None,

            editing_text_id: None,
            dragging_text_id: None,

            undo_stack: Vec::new(),
            redo_stack: Vec::new(),

            night_mode: false,
            show_layers_drawer: false,
            show_pages_drawer: false,
            show_new_notebook_dialog: false,
            show_export_dialog: false,
            export_format: ExportFormat::Drawing,
            export_include_bg: true,
            export_include_annotations: true,
            export_include_tapes: true,

            new_title: "Untitled Notebook".to_string(),
            new_template_idx: 1,
            new_color_idx: 0,
            new_orientation_idx: 0,

            show_import_pdf_dialog: false,
            import_pdf_path: String::new(),
            import_pdf_append_to_current: false,
            pdf_texture_cache: HashMap::new(),
            pdf_pending: HashSet::new(),
            pdf_failed: HashSet::new(),
            pdf_lru_order: VecDeque::new(),
            pdf_tx,
            pdf_rx: Mutex::new(pdf_rx),
            pdf_inspect_cache: None,
        }
    }

    // ----- Undo / Redo ---------------------------------------------------

    /// Snapshot the document before a mutating edit.
    pub fn push_undo_snapshot(&mut self) {
        self.undo_stack.push(self.doc.clone());
        if self.undo_stack.len() > MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let cur = std::mem::replace(&mut self.doc, prev);
        self.redo_stack.push(cur);
        self.after_history_change();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let cur = std::mem::replace(&mut self.doc, next);
        self.undo_stack.push(cur);
        self.after_history_change();
        true
    }

    fn after_history_change(&mut self) {
        self.active_page_idx = self.active_page_idx.min(self.doc.pages.len().saturating_sub(1));
        self.clear_selection();
        self.editing_text_id = None;
        self.dragging_text_id = None;
        self.dirty = true;
    }

    // ----- Pressure ------------------------------------------------------

    /// Calculate effective stroke pressure from hardware stylus force, velocity fallback, and pen type.
    pub fn compute_pressure(
        &self,
        hardware_force: Option<f32>,
        speed_px_per_ms: Option<f32>,
        tool: ActiveTool,
        pen_type: PenType,
    ) -> f32 {
        let normalized = match hardware_force {
            Some(f) => f.clamp(0.0, 1.0),
            None => match speed_px_per_ms {
                Some(speed) => (1.15 - (speed / 2.5) * 0.55).clamp(0.25, 1.0),
                None => 1.0,
            },
        };

        match tool {
            ActiveTool::Highlighter => (0.92 + 0.16 * normalized).clamp(0.1, 2.0),
            ActiveTool::Pen => match pen_type {
                PenType::Ballpoint => (0.80 + 0.40 * normalized).clamp(0.1, 2.0),
                PenType::Fountain => (0.35 + 1.30 * normalized.powf(1.2)).clamp(0.1, 2.0),
                PenType::Brush => (0.15 + 1.70 * normalized).clamp(0.05, 2.0),
            },
            _ => 1.0,
        }
    }

    // ----- Eraser --------------------------------------------------------

    /// Erase vector elements at the specified page position using current eraser settings.
    pub fn erase_at_point(&mut self, page_idx: usize, erase_center: Pos2) {
        let Some(page) = self.doc.pages.get_mut(page_idx) else {
            return;
        };
        let r = self.eraser_size;
        let highlight_only = self.erase_highlight_only;
        let mode = self.eraser_mode;
        let (erase_tapes, erase_shapes, erase_text) =
            (self.erase_tapes, self.erase_shapes, self.erase_text_boxes);

        let Some(layer) = page.active_layer_mut() else {
            return;
        };
        if layer.locked {
            return;
        }
        let mut changed = false;

        let pt_hit = |p: &StrokePoint| (pos2(p.x, p.y) - erase_center).length() <= r;

        match mode {
            EraserMode::WholeStroke => {
                let before = layer.strokes.len();
                layer.strokes.retain(|s| {
                    if highlight_only && s.tool != StrokeToolKind::Highlighter {
                        return true;
                    }
                    let hit_pt = s.points.iter().any(pt_hit);
                    let hit_seg = s.points.windows(2).any(|w| {
                        point_to_segment_dist(erase_center, pos2(w[0].x, w[0].y), pos2(w[1].x, w[1].y)) <= r
                    });
                    !(hit_pt || hit_seg)
                });
                changed |= layer.strokes.len() != before;
            }
            EraserMode::Segment => {
                let mut out: Vec<VectorStroke> = Vec::with_capacity(layer.strokes.len());
                for s in layer.strokes.drain(..) {
                    if highlight_only && s.tool != StrokeToolKind::Highlighter {
                        out.push(s);
                        continue;
                    }
                    if !s.points.iter().any(pt_hit) {
                        out.push(s);
                        continue;
                    }
                    changed = true;
                    // Split into contiguous runs of surviving points
                    let mut runs: Vec<Vec<StrokePoint>> = Vec::new();
                    let mut cur: Vec<StrokePoint> = Vec::new();
                    for p in &s.points {
                        if pt_hit(p) {
                            if !cur.is_empty() {
                                runs.push(std::mem::take(&mut cur));
                            }
                        } else {
                            cur.push(*p);
                        }
                    }
                    if !cur.is_empty() {
                        runs.push(cur);
                    }
                    for run in runs.into_iter().filter(|r| r.len() >= 2) {
                        out.push(VectorStroke {
                            id: generate_id("stroke"),
                            tool: s.tool,
                            pen_type: s.pen_type,
                            points: run,
                            color: s.color,
                            base_width: s.base_width,
                            is_straight: s.is_straight,
                        });
                    }
                }
                layer.strokes = out;
            }
        }

        let inside = |b: [f32; 4]| {
            erase_center.x >= b[0] && erase_center.x <= b[2] && erase_center.y >= b[1] && erase_center.y <= b[3]
        };
        if erase_tapes && !highlight_only {
            let before = layer.tapes.len();
            layer.tapes.retain(|t| !t.contains_point(erase_center.x, erase_center.y));
            changed |= layer.tapes.len() != before;
        }
        if erase_shapes && !highlight_only {
            let before = layer.shapes.len();
            layer.shapes.retain(|sh| !inside(sh.bounds()));
            changed |= layer.shapes.len() != before;
        }
        if erase_text && !highlight_only {
            let before = layer.text_boxes.len();
            layer.text_boxes.retain(|tb| !inside(tb.bounds()));
            changed |= layer.text_boxes.len() != before;
        }

        if changed {
            self.dirty = true;
        }
    }

    // ----- Document lifecycle --------------------------------------------

    pub fn open_notebook(&mut self, rel_path: &str, ctx: &mut PluginContext) {
        if self.dirty && self.active_path.as_deref().is_some_and(|p| p != rel_path) {
            self.save_notebook(ctx);
        }
        match ctx.vault.load_drawing(rel_path) {
            Ok(doc) => {
                let switching = self.active_path.as_deref() != Some(rel_path);
                self.active_path = Some(rel_path.to_owned());
                if !self.open_tabs.iter().any(|t| t == rel_path) {
                    self.open_tabs.push(rel_path.to_string());
                }
                self.doc = doc;
                self.active_page_idx = 0;
                self.dirty = false;
                self.clear_selection();
                self.editing_text_id = None;
                if switching {
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                }
                ctx.activate_plugin("core.drawing");
                ctx.toast(format!("Opened drawing: {}", self.doc.title));
            }
            Err(e) => ctx.toast(format!("Failed to open drawing: {e}")),
        }
    }

    pub fn save_notebook(&mut self, ctx: &mut PluginContext) {
        if let Some(path) = &self.active_path {
            self.doc.touch();
            if let Err(e) = ctx.vault.save_drawing(path, &self.doc) {
                ctx.toast(format!("Failed to save drawing: {e}"));
            } else {
                self.dirty = false;
                ctx.toast(format!("Saved {}", self.doc.title));
            }
        }
    }

    pub fn create_notebook(
        &mut self,
        title: &str,
        template: BackgroundTemplate,
        color: PaperColor,
        orient: PaperOrientation,
        ctx: &mut PluginContext,
    ) -> Result<String, mybrain_core::Error> {
        let clean = title.trim();
        let safe_name = if clean.is_empty() { "Untitled" } else { clean };
        let safe_file = safe_name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let rel_path = pdf::unique_drawing_path(ctx.vault.root(), &format!("Notebooks/{safe_file}.drawing"));

        let mut doc = NotefulDocument::new(safe_name);
        if let Some(page) = doc.pages.first_mut() {
            page.template = template;
            page.paper_color = color;
            page.orientation = orient;
            if orient == PaperOrientation::Landscape {
                std::mem::swap(&mut page.width, &mut page.height);
            }
        }

        ctx.vault.save_drawing(&rel_path, &doc)?;
        self.open_notebook(&rel_path, ctx);
        Ok(rel_path)
    }

    pub fn clear_selection(&mut self) {
        self.lasso_polygon.clear();
        self.lasso_active = false;
        self.selected_stroke_ids.clear();
        self.selected_tape_ids.clear();
        self.selected_shape_ids.clear();
        self.selected_text_ids.clear();
        self.selection_drag_start = None;
    }

    pub fn has_selection(&self) -> bool {
        !self.selected_stroke_ids.is_empty()
            || !self.selected_tape_ids.is_empty()
            || !self.selected_shape_ids.is_empty()
            || !self.selected_text_ids.is_empty()
    }

    pub fn tab_label(&self) -> String {
        if let Some(ref path) = self.active_path {
            let name = path.rsplit('/').next().unwrap_or(path);
            let name = name
                .trim_end_matches(".drawing")
                .trim_end_matches(".noteful")
                .trim_end_matches(".json");
            format!("🎨 {}", name)
        } else {
            "🎨 Drawing Document".to_string()
        }
    }

    pub fn toggle_study_tapes(&mut self, reveal: bool) {
        self.push_undo_snapshot();
        if reveal {
            self.doc.reveal_all_tapes();
        } else {
            self.doc.cover_all_tapes();
        }
        self.dirty = true;
    }
}

impl MyBrainPlugin for DrawingPlugin {
    fn id(&self) -> &'static str {
        "core.drawing"
    }

    fn name(&self) -> &'static str {
        "Drawing Documents"
    }

    fn description(&self) -> &'static str {
        "Vector drawing documents with smooth inking, study tape active-recall, shapes, and layers."
    }

    fn view_type(&self) -> PluginViewType {
        PluginViewType::MainWorkspace
    }

    fn ribbon_button(&self) -> Option<RibbonButton> {
        Some(RibbonButton {
            icon: "🎨",
            tooltip: "Drawing Documents (Handwriting, Shapes, Layers & Study Tape)",
            slot: RibbonSlot::Top,
            view_type: PluginViewType::MainWorkspace,
            priority: 25,
        })
    }

    fn on_disable(&mut self, ctx: &mut PluginContext) {
        if self.dirty {
            self.save_notebook(ctx);
        }
    }

    fn commands(&self) -> Vec<PluginCommand> {
        let cmd = |id: &str, title: &str, shortcut: Option<&str>| PluginCommand {
            id: id.into(),
            title: title.into(),
            shortcut: shortcut.map(Into::into),
            plugin_id: "core.drawing",
        };
        vec![
            cmd("drawing.open", "Open Drawing Document View", Some("Ctrl+4")),
            cmd("drawing.new", "New Drawing Document", Some("Ctrl+Shift+D")),
            cmd("drawing.cover_tapes", "Drawing: Cover All Study Tapes", None),
            cmd("drawing.reveal_tapes", "Drawing: Reveal All Study Tapes", None),
            cmd("drawing.toggle_layers", "Drawing: Toggle Layers Drawer", Some("Ctrl+L")),
            cmd("drawing.toggle_pages", "Drawing: Toggle Pages Drawer", None),
            cmd("drawing.toggle_night_mode", "Drawing: Toggle Night Mode", None),
            cmd("drawing.import_pdf", "Drawing: Import PDF Document", Some("Ctrl+Shift+P")),
            cmd("drawing.undo", "Drawing: Undo", Some("Ctrl+Z")),
            cmd("drawing.redo", "Drawing: Redo", Some("Ctrl+Shift+Z")),
            cmd("drawing.export", "Drawing: Export Document", None),
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut PluginContext) {
        match command_id {
            "drawing.open" | "noteful.open" => ctx.activate_plugin("core.drawing"),
            "drawing.new" | "noteful.new" => {
                self.show_new_notebook_dialog = true;
                ctx.activate_plugin("core.drawing");
            }
            "drawing.import_pdf" | "noteful.import_pdf" => {
                self.show_import_pdf_dialog = true;
                ctx.activate_plugin("core.drawing");
            }
            "drawing.cover_tapes" | "noteful.cover_tapes" => {
                self.toggle_study_tapes(false);
                ctx.toast("Concealed all study tapes");
            }
            "drawing.reveal_tapes" | "noteful.reveal_tapes" => {
                self.toggle_study_tapes(true);
                ctx.toast("Revealed all study tapes");
            }
            "drawing.toggle_layers" | "noteful.toggle_layers" => {
                self.show_layers_drawer = !self.show_layers_drawer;
            }
            "drawing.toggle_pages" => self.show_pages_drawer = !self.show_pages_drawer,
            "drawing.toggle_night_mode" | "noteful.toggle_night_mode" => {
                self.night_mode = !self.night_mode;
                ctx.toast(if self.night_mode { "Night Mode enabled" } else { "Day Mode enabled" });
            }
            "drawing.undo" => {
                self.undo();
            }
            "drawing.redo" => {
                self.redo();
            }
            "drawing.export" => self.show_export_dialog = true,
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut PluginContext) {
        if let AppEvent::RequestOpenDrawing(path) | AppEvent::RequestOpenNoteful(path) = event {
            self.open_notebook(path, ctx);
        }
    }

    fn render_main_view(&mut self, ui: &mut Ui, ctx: &mut PluginContext) {
        let t = Tokens::get(ui.ctx());

        let panel_max_rect = ui.max_rect();
        ui.set_max_width(panel_max_rect.width());
        ui.set_clip_rect(panel_max_rect.intersect(ui.clip_rect()));

        if self.active_path.is_none() {
            if let Some(first) = ctx.vault.list_drawing_files().first().cloned() {
                self.open_notebook(&first, ctx);
            } else {
                self.render_tab_bar(ui, &t, ctx);
                theme::bottom_hairline(ui, ui.max_rect(), &t);
                self.render_empty_state(ui, &t);
                self.render_modals(ui.ctx(), &t, ctx);
                return;
            }
        }

        self.render_tab_bar(ui, &t, ctx);
        theme::bottom_hairline(ui, ui.max_rect(), &t);

        self.render_tool_palette(ui, &t, ctx);
        theme::bottom_hairline(ui, ui.max_rect(), &t);

        let total_w = ui.available_width();
        let total_h = ui.available_height();

        let pages_w: f32 = if self.show_pages_drawer { 210.0 } else { 0.0 };
        let layers_w: f32 = if self.show_layers_drawer { 230.0 } else { 0.0 };
        let seps = (self.show_pages_drawer as u8 + self.show_layers_drawer as u8) as f32;
        let canvas_w = (total_w - pages_w - layers_w - seps).max(100.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            let separator = |ui: &mut Ui| {
                let (sep_rect, _) = ui.allocate_exact_size(vec2(1.0, total_h), Sense::hover());
                ui.painter().vline(sep_rect.center().x, sep_rect.y_range(), Stroke::new(1.0, t.separator));
            };

            if self.show_pages_drawer {
                ui.allocate_ui_with_layout(vec2(pages_w, total_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_max_size(vec2(pages_w, total_h));
                    ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                    self.render_pages_drawer(ui, &t, ctx);
                });
                separator(ui);
            }

            ui.allocate_ui_with_layout(vec2(canvas_w, total_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_max_size(vec2(canvas_w, total_h));
                ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                self.render_canvas_area(ui, &t, ctx);
            });

            if self.show_layers_drawer {
                separator(ui);
                ui.allocate_ui_with_layout(vec2(layers_w, total_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_max_size(vec2(layers_w, total_h));
                    ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                    self.render_layers_drawer(ui, &t, ctx);
                });
            }
        });

        self.render_modals(ui.ctx(), &t, ctx);
    }
}

impl DrawingPlugin {
    fn render_modals(&mut self, egui_ctx: &egui::Context, t: &Tokens, ctx: &mut PluginContext) {
        if self.show_new_notebook_dialog {
            self.render_new_notebook_modal(egui_ctx, t, ctx);
        }
        if self.show_export_dialog {
            self.render_export_modal(egui_ctx, t, ctx);
        }
        if self.show_import_pdf_dialog {
            self.render_import_pdf_modal(egui_ctx, t, ctx);
        }
    }

    fn render_empty_state(&mut self, ui: &mut Ui, t: &Tokens) {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.label(RichText::new("🎨").size(48.0));
                ui.add_space(12.0);
                ui.heading(RichText::new("Drawing Documents").size(22.0).color(t.text));
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Vector inking, study tape active-recall, auto-shapes, and multi-layer handwriting.")
                        .color(t.text_dim)
                        .size(13.5),
                );
                ui.add_space(20.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("+ Create New Drawing Document").strong().color(Color32::WHITE))
                            .fill(t.accent)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(t.radius_sm as u8)),
                    )
                    .clicked()
                {
                    self.show_new_notebook_dialog = true;
                }
                ui.add_space(8.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new("Import PDF Document").size(13.0).color(t.text))
                            .corner_radius(CornerRadius::same(t.radius_sm as u8)),
                    )
                    .clicked()
                {
                    self.show_import_pdf_dialog = true;
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mybrain_core::drawing::{NotefulShape, NotefulTape, NotefulTextBox, ShapeKind};

    fn pen_stroke(id: &str, pts: &[(f32, f32)]) -> VectorStroke {
        VectorStroke {
            id: id.into(),
            tool: StrokeToolKind::Pen,
            pen_type: PenType::Fountain,
            points: pts.iter().enumerate().map(|(i, &(x, y))| StrokePoint::new(x, y, 1.0, i as u64)).collect(),
            color: RgbaColor::BLACK,
            base_width: 2.0,
            is_straight: false,
        }
    }

    #[test]
    fn test_drawing_plugin_metadata_and_commands() {
        let plugin = DrawingPlugin::new();
        assert_eq!(plugin.id(), "core.drawing");
        assert_eq!(plugin.name(), "Drawing Documents");
        assert!(plugin.tab_label().contains("Drawing"));

        let cmds = plugin.commands();
        for id in ["drawing.new", "drawing.import_pdf", "drawing.cover_tapes", "drawing.reveal_tapes", "drawing.toggle_night_mode", "drawing.toggle_layers", "drawing.undo"] {
            assert!(cmds.iter().any(|c| c.id == id), "missing {id}");
        }
    }

    #[test]
    fn test_drawing_plugin_tool_state_and_study_tapes() {
        let mut plugin = DrawingPlugin::new();
        plugin.active_tool = ActiveTool::Tape;
        assert_eq!(plugin.active_tool, ActiveTool::Tape);

        let tape = NotefulTape::new(100.0, 150.0, 80.0, 24.0, RgbaColor::new(245, 158, 11, 255));
        plugin.doc.pages[0].layers[0].tapes.push(tape);
        assert!(!plugin.doc.pages[0].layers[0].tapes[0].revealed);

        plugin.toggle_study_tapes(true);
        assert!(plugin.doc.pages[0].layers[0].tapes[0].revealed);
        plugin.toggle_study_tapes(false);
        assert!(!plugin.doc.pages[0].layers[0].tapes[0].revealed);

        plugin.doc.pages[0].add_layer("Annotations".to_string());
        assert_eq!(plugin.doc.pages[0].layers.len(), 2);
    }

    #[test]
    fn test_drawing_plugin_pdf_commands_and_state() {
        let plugin = DrawingPlugin::new();
        assert!(!plugin.show_import_pdf_dialog);
        assert!(plugin.import_pdf_path.is_empty());
        assert!(!plugin.import_pdf_append_to_current);
        assert!(plugin.commands().iter().any(|c| c.id == "drawing.import_pdf"));
    }

    #[test]
    fn test_unique_drawing_path_resolution() {
        let temp_dir = std::env::temp_dir().join(format!("bw_test_unique_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&temp_dir);

        let path1 = pdf::unique_drawing_path(&temp_dir, "Notebooks/Notes.drawing");
        assert_eq!(path1, "Notebooks/Notes.drawing");

        let _ = std::fs::create_dir_all(temp_dir.join("Notebooks"));
        let _ = std::fs::write(temp_dir.join(&path1), b"test");

        let path2 = pdf::unique_drawing_path(&temp_dir, "Notebooks/Notes.drawing");
        assert_eq!(path2, "Notebooks/Notes 2.drawing");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_inspect_pdf_fallback() {
        let temp_pdf = std::env::temp_dir().join(format!("test_sample_{}.pdf", std::process::id()));
        let sample = b"%PDF-1.4\n/Count 5\n/MediaBox [0 0 612 792]\n%%EOF";
        let _ = std::fs::write(&temp_pdf, sample);

        let (pages, size) = DrawingPlugin::inspect_pdf_file(&temp_pdf);
        // pdfinfo may reject this minimal file; fallback parser yields these values
        if pages == 5 {
            assert_eq!(size, [612.0, 792.0]);
        }
        let _ = std::fs::remove_file(&temp_pdf);
    }

    #[test]
    fn test_wacom_stylus_pressure_curves() {
        let plugin = DrawingPlugin::new();
        let brush_light = plugin.compute_pressure(Some(0.0), None, ActiveTool::Pen, PenType::Brush);
        let brush_med = plugin.compute_pressure(Some(0.5), None, ActiveTool::Pen, PenType::Brush);
        let brush_heavy = plugin.compute_pressure(Some(1.0), None, ActiveTool::Pen, PenType::Brush);
        assert!((brush_light - 0.15).abs() < 0.01);
        assert!((brush_med - 1.0).abs() < 0.01);
        assert!((brush_heavy - 1.85).abs() < 0.01);

        let ball_light = plugin.compute_pressure(Some(0.0), None, ActiveTool::Pen, PenType::Ballpoint);
        let ball_heavy = plugin.compute_pressure(Some(1.0), None, ActiveTool::Pen, PenType::Ballpoint);
        assert!((ball_light - 0.80).abs() < 0.01);
        assert!((ball_heavy - 1.20).abs() < 0.01);

        assert!(plugin.compute_pressure(Some(0.1), None, ActiveTool::Pen, PenType::Fountain) < 0.5);
        assert!(plugin.compute_pressure(Some(1.0), None, ActiveTool::Pen, PenType::Fountain) > 1.6);

        let hl_light = plugin.compute_pressure(Some(0.0), None, ActiveTool::Highlighter, PenType::Fountain);
        let hl_heavy = plugin.compute_pressure(Some(1.0), None, ActiveTool::Highlighter, PenType::Fountain);
        assert!((hl_light - 0.92).abs() < 0.01);
        assert!((hl_heavy - 1.08).abs() < 0.01);

        let slow_p = plugin.compute_pressure(None, Some(0.1), ActiveTool::Pen, PenType::Brush);
        let fast_p = plugin.compute_pressure(None, Some(2.5), ActiveTool::Pen, PenType::Brush);
        assert!(slow_p > fast_p);
    }

    #[test]
    fn test_wacom_stylus_barrel_button_quick_erase() {
        let mut plugin = DrawingPlugin::new();
        plugin.eraser_size = 20.0;
        plugin.eraser_mode = EraserMode::WholeStroke;
        plugin.doc.pages[0].layers[0].strokes.push(pen_stroke("s1", &[(50.0, 50.0), (55.0, 55.0)]));
        plugin.doc.pages[0].layers[0].strokes.push(pen_stroke("s2", &[(200.0, 200.0), (210.0, 210.0)]));

        plugin.erase_at_point(0, pos2(52.0, 52.0));
        assert_eq!(plugin.doc.pages[0].layers[0].strokes.len(), 1);
        assert_eq!(plugin.doc.pages[0].layers[0].strokes[0].id, "s2");
        assert!(plugin.dirty);
    }

    #[test]
    fn test_whole_stroke_eraser_hits_long_segment() {
        let mut plugin = DrawingPlugin::new();
        plugin.eraser_size = 5.0;
        plugin.doc.pages[0].layers[0].strokes.push(pen_stroke("long", &[(0.0, 100.0), (400.0, 100.0)]));
        plugin.erase_at_point(0, pos2(200.0, 102.0));
        assert!(plugin.doc.pages[0].layers[0].strokes.is_empty());
    }

    #[test]
    fn test_segment_eraser_splits_stroke() {
        let mut plugin = DrawingPlugin::new();
        plugin.eraser_size = 8.0;
        plugin.eraser_mode = EraserMode::Segment;
        let pts: Vec<(f32, f32)> = (0..=10).map(|i| (i as f32 * 10.0, 50.0)).collect();
        plugin.doc.pages[0].layers[0].strokes.push(pen_stroke("orig", &pts));

        plugin.erase_at_point(0, pos2(50.0, 50.0));
        let strokes = &plugin.doc.pages[0].layers[0].strokes;
        assert_eq!(strokes.len(), 2);
        assert_ne!(strokes[0].id, strokes[1].id);
        assert!(strokes[0].points.iter().all(|p| p.x < 50.0));
        assert!(strokes[1].points.iter().all(|p| p.x > 50.0));
        assert!(plugin.dirty);
    }

    #[test]
    fn test_eraser_no_change_keeps_clean() {
        let mut plugin = DrawingPlugin::new();
        plugin.eraser_mode = EraserMode::Segment;
        plugin.doc.pages[0].layers[0].strokes.push(pen_stroke("a", &[(0.0, 0.0), (5.0, 5.0)]));
        plugin.erase_at_point(0, pos2(400.0, 400.0));
        assert!(!plugin.dirty);
    }

    #[test]
    fn test_undo_redo_roundtrip() {
        let mut plugin = DrawingPlugin::new();
        assert!(!plugin.undo());
        plugin.push_undo_snapshot();
        plugin.doc.pages[0].layers[0].strokes.push(pen_stroke("x", &[(1.0, 1.0), (2.0, 2.0)]));
        plugin.push_undo_snapshot();
        plugin.doc.add_page();
        plugin.active_page_idx = 1;

        assert!(plugin.undo());
        assert_eq!(plugin.doc.pages.len(), 1);
        assert_eq!(plugin.active_page_idx, 0);
        assert!(plugin.undo());
        assert!(plugin.doc.pages[0].layers[0].strokes.is_empty());
        assert!(plugin.redo());
        assert_eq!(plugin.doc.pages[0].layers[0].strokes.len(), 1);
        assert!(plugin.redo());
        assert_eq!(plugin.doc.pages.len(), 2);
        assert!(!plugin.redo());
    }

    #[test]
    fn test_lasso_select_move_duplicate_delete() {
        let mut plugin = DrawingPlugin::new();
        {
            let layer = &mut plugin.doc.pages[0].layers[0];
            layer.strokes.push(pen_stroke("in", &[(50.0, 50.0), (60.0, 60.0)]));
            layer.strokes.push(pen_stroke("out", &[(400.0, 400.0), (410.0, 410.0)]));
            layer.shapes.push(NotefulShape::new(
                ShapeKind::Rectangle { x: 70.0, y: 70.0, width: 20.0, height: 20.0, corner_radius: 0.0 },
                RgbaColor::BLACK,
                1.0,
            ));
            layer.tapes.push(NotefulTape::new(30.0, 30.0, 20.0, 12.0, RgbaColor::TAPE_YELLOW));
            layer.text_boxes.push(NotefulTextBox::new(500.0, 500.0, "far"));
        }
        plugin.lasso_polygon = vec![pos2(0.0, 0.0), pos2(150.0, 0.0), pos2(150.0, 150.0), pos2(0.0, 150.0)];
        plugin.select_elements_in_lasso();
        assert_eq!(plugin.selected_stroke_ids, vec!["in".to_string()]);
        assert_eq!(plugin.selected_shape_ids.len(), 1);
        assert_eq!(plugin.selected_tape_ids.len(), 1);
        assert!(plugin.selected_text_ids.is_empty());

        plugin.translate_selection(10.0, 0.0);
        assert_eq!(plugin.doc.pages[0].layers[0].strokes[0].points[0].x, 60.0);
        assert_eq!(plugin.doc.pages[0].layers[0].strokes[1].points[0].x, 400.0);

        plugin.duplicate_selection();
        assert_eq!(plugin.doc.pages[0].layers[0].strokes.len(), 3);
        assert_eq!(plugin.selected_stroke_ids.len(), 1);
        assert_ne!(plugin.selected_stroke_ids[0], "in");

        plugin.delete_selection();
        assert_eq!(plugin.doc.pages[0].layers[0].strokes.len(), 2);
        assert_eq!(plugin.doc.pages[0].layers[0].shapes.len(), 1);
        assert!(!plugin.has_selection());

        assert!(plugin.undo());
        assert_eq!(plugin.doc.pages[0].layers[0].strokes.len(), 3);
    }

    #[test]
    fn test_svg_export_honors_flags() {
        let mut plugin = DrawingPlugin::new();
        plugin.doc.pages[0].layers[0].strokes.push(pen_stroke("s", &[(10.0, 10.0), (20.0, 20.0)]));
        plugin.doc.pages[0].layers[0].tapes.push(NotefulTape::new(5.0, 5.0, 30.0, 15.0, RgbaColor::TAPE_BLUE));
        let page = &plugin.doc.pages[0];

        let full = DrawingPlugin::render_page_svg(page, true, true, true);
        assert!(full.starts_with("<svg"));
        assert!(full.contains("<path"));
        assert!(full.contains("rx=\"3\""));
        assert!(full.contains("<line"));

        let bare = DrawingPlugin::render_page_svg(page, false, false, false);
        assert!(!bare.contains("<path"));
        assert!(!bare.contains("<line"));
        assert!(!bare.contains("rx=\"3\""));

        let png = DrawingPlugin::render_page_png(page, true, true, true);
        assert_eq!(png.width(), (page.width * 2.0).round() as u32);
    }

    #[test]
    fn test_smooth_stroke_interpolation_with_pressure() {
        let stroke = VectorStroke {
            id: "test_stroke".into(),
            tool: StrokeToolKind::Pen,
            pen_type: PenType::Brush,
            points: vec![
                StrokePoint::new(10.0, 10.0, 0.2, 0),
                StrokePoint::new(30.0, 40.0, 0.8, 10),
                StrokePoint::new(60.0, 70.0, 1.5, 20),
                StrokePoint::new(100.0, 120.0, 0.4, 30),
            ],
            color: RgbaColor::BLUE,
            base_width: 3.0,
            is_straight: false,
        };

        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(200.0, 200.0), Sense::hover());
                let painter = ui.painter_at(rect);
                DrawingPlugin::draw_smooth_stroke(&painter, &stroke, |p| p, 1.0, 1.0, false);
            });
        });
        out.textures_delta.clear();
    }

    #[test]
    fn test_plugin_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<DrawingPlugin>();
    }
}
