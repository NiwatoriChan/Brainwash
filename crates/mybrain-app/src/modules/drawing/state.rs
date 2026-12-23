//! State, undo/redo, selection, layer/page actions, and persistence for the Drawing module.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use mybrain_core::drawing::{
    BackgroundTemplate, NotefulDocument, NotefulLayer, NotefulPage, PaperColor, PaperOrientation,
    PenType, RgbaColor, ShapeKind, StrokePoint,
};
use rune::{Color, Pixels, TextEdit};

use crate::modules::ModuleContext;
use crate::modules::drawing::ID;
use crate::modules::drawing::stroke::{rand_id, resolve_unique_drawing_path};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTool {
    Pen,
    Highlighter,
    Eraser,
    Tape,
    Lasso,
    Shape,
    Text,
    Laser,
    Hand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EraserMode {
    WholeStroke,
    Segment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StylusButtonAction {
    QuickEraser,
    QuickLasso,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeToolKind {
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Triangle,
}

#[derive(Debug, Clone)]
pub(super) struct LaserPoint {
    pub(super) pos: [f32; 2],
    pub(super) created: Instant,
}

/// Active lasso selection across the active layer's elements.
#[derive(Debug, Clone, Default)]
pub struct LassoSelection {
    pub stroke_ids: HashSet<String>,
    pub shape_ids: HashSet<String>,
    pub tape_ids: HashSet<String>,
    pub text_ids: HashSet<String>,
    pub bounds: Option<[f32; 4]>,
    pub drag_last: Option<[f32; 2]>,
}

impl LassoSelection {
    pub fn is_empty(&self) -> bool {
        self.stroke_ids.is_empty()
            && self.shape_ids.is_empty()
            && self.tape_ids.is_empty()
            && self.text_ids.is_empty()
    }

    pub fn count(&self) -> usize {
        self.stroke_ids.len() + self.shape_ids.len() + self.tape_ids.len() + self.text_ids.len()
    }

    pub fn clear(&mut self) {
        self.stroke_ids.clear();
        self.shape_ids.clear();
        self.tape_ids.clear();
        self.text_ids.clear();
        self.bounds = None;
        self.drag_last = None;
    }

    pub fn contains_point(&self, pt: [f32; 2], pad: f32) -> bool {
        self.bounds.is_some_and(|[x1, y1, x2, y2]| {
            pt[0] >= x1 - pad && pt[0] <= x2 + pad && pt[1] >= y1 - pad && pt[1] <= y2 + pad
        })
    }
}

/// Curated ink palette for pens, shapes, and text.
pub const INK_PALETTE: &[RgbaColor] = &[
    RgbaColor::BLACK,
    RgbaColor { r: 71, g: 85, b: 105, a: 255 },   // Slate
    RgbaColor { r: 37, g: 99, b: 235, a: 255 },   // Blue
    RgbaColor { r: 124, g: 58, b: 237, a: 255 },  // Violet
    RgbaColor { r: 220, g: 38, b: 38, a: 255 },   // Red
    RgbaColor { r: 234, g: 88, b: 12, a: 255 },   // Orange
    RgbaColor { r: 22, g: 163, b: 74, a: 255 },   // Green
    RgbaColor { r: 236, g: 72, b: 153, a: 255 },  // Pink
    RgbaColor::WHITE,
];

/// Curated pastel palette for highlighters.
pub const HIGHLIGHT_PALETTE: &[RgbaColor] = &[
    RgbaColor::YELLOW_HIGHLIGHT,
    RgbaColor::GREEN_HIGHLIGHT,
    RgbaColor::BLUE_HIGHLIGHT,
    RgbaColor::ORANGE_HIGHLIGHT,
    RgbaColor::PURPLE_HIGHLIGHT,
];

/// Curated opaque palette for active-recall study tape.
pub const TAPE_PALETTE: &[RgbaColor] = &[
    RgbaColor::TAPE_YELLOW,
    RgbaColor::TAPE_BLUE,
    RgbaColor::TAPE_PINK,
    RgbaColor::TAPE_GREEN,
    RgbaColor { r: 196, g: 181, b: 253, a: 240 },
];

/// Built-in paper template presets shown in New Document and the Paper popover.
pub fn template_presets() -> Vec<(&'static str, BackgroundTemplate)> {
    vec![
        ("Blank", BackgroundTemplate::Blank),
        ("Ruled", BackgroundTemplate::Ruled { spacing: 28.0, margin: true }),
        ("Grid", BackgroundTemplate::Grid { spacing: 24.0 }),
        ("Dotted", BackgroundTemplate::Dotted { spacing: 24.0 }),
        ("Cornell", BackgroundTemplate::Cornell { summary_height: 110.0, cue_width: 160.0 }),
        ("2-Col", BackgroundTemplate::TwoColumn { divider: 0.5 }),
        ("3-Col", BackgroundTemplate::ThreeColumn),
        ("Music", BackgroundTemplate::MusicStaff { staves: 9 }),
        ("Board", BackgroundTemplate::Storyboard { frames: 6 }),
    ]
}

pub fn template_short_name(tpl: &BackgroundTemplate) -> &'static str {
    match tpl {
        BackgroundTemplate::Blank => "Blank",
        BackgroundTemplate::Ruled { .. } => "Ruled",
        BackgroundTemplate::Grid { .. } => "Grid",
        BackgroundTemplate::Dotted { .. } => "Dotted",
        BackgroundTemplate::Cornell { .. } => "Cornell",
        BackgroundTemplate::TwoColumn { .. } => "2-Col",
        BackgroundTemplate::ThreeColumn => "3-Col",
        BackgroundTemplate::MusicStaff { .. } => "Music",
        BackgroundTemplate::Storyboard { .. } => "Board",
    }
}

pub struct DrawingModule {
    pub active_path: Option<String>,
    pub open_tabs: Vec<String>,
    pub doc: NotefulDocument,
    pub active_page_idx: usize,
    pub dirty: bool,

    pub pan: [f32; 2],
    pub pan_start: [f32; 2],
    pub zoom: f32,
    pub viewport: [f32; 4],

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

    pub tape_color: RgbaColor,
    pub tape_height: f32,

    pub shape_kind: ShapeToolKind,
    pub shape_color: RgbaColor,
    pub shape_width: f32,
    pub shape_filled: bool,
    pub shape_rounded: bool,

    pub text_font_size: f32,
    pub text_color: RgbaColor,
    pub editing_text_id: Option<String>,
    pub text_editor: TextEdit,

    pub stylus_pressure: f32,
    pub stylus_barrel_action: StylusButtonAction,

    pub(super) in_progress_stroke: Option<Vec<StrokePoint>>,
    pub(super) shape_drag_start: Option<[f32; 2]>,
    pub(super) shape_drag_end: Option<[f32; 2]>,
    pub(super) shape_drag_constrain: bool,
    pub(super) tape_drag_start: Option<[f32; 2]>,
    pub(super) tape_drag_end: Option<[f32; 2]>,
    pub(super) lasso_polygon: Vec<[f32; 2]>,
    pub selection: LassoSelection,
    pub(super) cursor_page_pt: Option<[f32; 2]>,
    pub(super) last_stroke_move: Option<Instant>,
    pub(super) stroke_started_at: Option<Instant>,
    pub(super) last_pointer_moved_at: Option<Instant>,
    pub(super) laser_trail: Vec<LaserPoint>,
    pub(super) transient_tool_override: Option<ActiveTool>,
    pub(super) needs_pdf_load: bool,
    pub(super) has_fitted_initial: bool,

    undo_stack: Vec<NotefulPage>,
    redo_stack: Vec<NotefulPage>,

    pub night_mode: bool,
    pub show_layers_drawer: bool,
    pub show_pages_drawer: bool,
    pub show_template_popover: bool,
    pub show_new_notebook_dialog: bool,
    pub new_doc_folder: Option<String>,
    pub new_doc_title: TextEdit,
    pub new_doc_template_idx: usize,
    pub new_doc_paper: PaperColor,
    pub new_doc_orientation: PaperOrientation,

    pub show_export_dialog: bool,
    pub show_import_pdf_dialog: bool,
    pub pdf_path_input: TextEdit,
    pub pdf_import_info: Option<(usize, f32, f32)>,

    pub(super) pdf_cache: HashMap<(String, usize), Pixels>,
}

impl Default for DrawingModule {
    fn default() -> Self {
        Self::new()
    }
}

impl DrawingModule {
    pub fn new() -> Self {
        Self {
            active_path: None,
            open_tabs: Vec::new(),
            doc: NotefulDocument::new("Untitled Notebook"),
            active_page_idx: 0,
            dirty: false,
            pan: [0.0, 0.0],
            pan_start: [0.0, 0.0],
            zoom: 0.85,
            viewport: [0.0, 0.0, 960.0, 680.0],
            active_tool: ActiveTool::Pen,
            pen_color: RgbaColor::BLACK,
            pen_width: 2.5,
            pen_type: PenType::Fountain,
            pen_auto_shape: true,
            highlighter_color: RgbaColor::YELLOW_HIGHLIGHT,
            highlighter_width: 18.0,
            highlighter_straight: false,
            eraser_mode: EraserMode::WholeStroke,
            eraser_size: 16.0,
            erase_highlight_only: false,
            erase_tapes: true,
            erase_shapes: true,
            tape_color: RgbaColor::TAPE_YELLOW,
            tape_height: 28.0,
            shape_kind: ShapeToolKind::Rectangle,
            shape_color: RgbaColor::BLUE,
            shape_width: 2.5,
            shape_filled: false,
            shape_rounded: true,
            text_font_size: 16.0,
            text_color: RgbaColor::BLACK,
            editing_text_id: None,
            text_editor: TextEdit::new(""),
            stylus_pressure: 1.0,
            stylus_barrel_action: StylusButtonAction::QuickEraser,
            in_progress_stroke: None,
            shape_drag_start: None,
            shape_drag_end: None,
            shape_drag_constrain: false,
            tape_drag_start: None,
            tape_drag_end: None,
            lasso_polygon: Vec::new(),
            selection: LassoSelection::default(),
            cursor_page_pt: None,
            last_stroke_move: None,
            stroke_started_at: None,
            last_pointer_moved_at: None,
            laser_trail: Vec::new(),
            transient_tool_override: None,
            needs_pdf_load: false,
            has_fitted_initial: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            night_mode: false,
            show_layers_drawer: false,
            show_pages_drawer: false,
            show_template_popover: false,
            show_new_notebook_dialog: false,
            new_doc_folder: None,
            new_doc_title: TextEdit::new("Untitled Drawing"),
            new_doc_template_idx: 1,
            new_doc_paper: PaperColor::White,
            new_doc_orientation: PaperOrientation::Portrait,
            show_export_dialog: false,
            show_import_pdf_dialog: false,
            pdf_path_input: TextEdit::new(""),
            pdf_import_info: None,
            pdf_cache: HashMap::new(),
        }
    }

    pub fn tab_label(&self) -> &'static str {
        "Drawing"
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn active_layer_is_locked(&self) -> bool {
        self.doc
            .pages
            .get(self.active_page_idx)
            .and_then(|p| p.layers.iter().find(|l| l.id == p.active_layer_id))
            .is_some_and(|l| l.locked)
    }

    pub fn tick_timers(&mut self) -> bool {
        let before = self.laser_trail.len();
        self.laser_trail
            .retain(|p| p.created.elapsed().as_millis() < 800);
        self.laser_trail.len() != before
    }

    pub fn open_document(&mut self, rel_path: &str, ctx: &mut ModuleContext) -> bool {
        match ctx.vault.load_drawing(rel_path) {
            Ok(doc) => {
                self.active_path = Some(rel_path.to_owned());
                if !self.open_tabs.contains(&rel_path.to_owned()) {
                    self.open_tabs.push(rel_path.to_owned());
                }
                self.doc = doc;
                self.active_page_idx = 0;
                self.dirty = false;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.selection.clear();
                self.editing_text_id = None;
                self.has_fitted_initial = false;
                self.needs_pdf_load = true;
                self.load_active_pdf_if_needed(ctx.vault.root());
                ctx.activate_module(ID);
                true
            }
            Err(e) => {
                ctx.toast(format!("Failed to open drawing: {e}"));
                false
            }
        }
    }

    pub fn load_active_pdf_if_needed(&mut self, vault_root: &std::path::Path) {
        self.needs_pdf_load = false;
        let bg = self
            .doc
            .pages
            .get(self.active_page_idx)
            .and_then(|p| p.pdf_background.clone());
        if let Some(bg) = bg {
            self.ensure_pdf_pixels(vault_root, &bg);
        }
    }

    pub fn save_document(&mut self, ctx: &mut ModuleContext) {
        self.commit_active_text_box();
        let rel = match &self.active_path {
            Some(p) => p.clone(),
            None => {
                let p = resolve_unique_drawing_path(ctx.vault.root(), &self.doc.title);
                self.active_path = Some(p.clone());
                if !self.open_tabs.contains(&p) {
                    self.open_tabs.push(p.clone());
                }
                p
            }
        };
        match ctx.vault.save_drawing(&rel, &self.doc) {
            Ok(_) => {
                self.dirty = false;
                ctx.toast(format!("Saved {rel}"));
            }
            Err(e) => ctx.toast(format!("Save failed: {e}")),
        }
    }

    pub fn push_undo(&mut self) {
        if let Some(page) = self.doc.pages.get(self.active_page_idx) {
            self.undo_stack.push(page.clone());
            if self.undo_stack.len() > 50 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            if let Some(cur) = self.doc.pages.get_mut(self.active_page_idx) {
                self.redo_stack.push(cur.clone());
                *cur = prev;
                self.selection.clear();
                self.editing_text_id = None;
                self.dirty = true;
            }
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            if let Some(cur) = self.doc.pages.get_mut(self.active_page_idx) {
                self.undo_stack.push(cur.clone());
                *cur = next;
                self.selection.clear();
                self.editing_text_id = None;
                self.dirty = true;
            }
        }
    }

    pub fn go_to_page(&mut self, idx: usize) {
        let max = self.doc.pages.len().saturating_sub(1);
        let target = idx.min(max);
        if target != self.active_page_idx {
            self.commit_active_text_box();
            self.selection.clear();
            self.active_page_idx = target;
            self.needs_pdf_load = true;
        }
    }

    pub fn add_page_like_current(&mut self) {
        self.commit_active_text_box();
        let mut new_page = NotefulPage::new(595.0, 842.0);
        if let Some(cur) = self.doc.pages.get(self.active_page_idx) {
            new_page.width = cur.width;
            new_page.height = cur.height;
            new_page.orientation = cur.orientation;
            new_page.template = cur.template.clone();
            new_page.paper_color = cur.paper_color;
        }
        let insert_idx = (self.active_page_idx + 1).min(self.doc.pages.len());
        self.doc.pages.insert(insert_idx, new_page);
        self.active_page_idx = insert_idx;
        self.selection.clear();
        self.dirty = true;
    }

    pub fn duplicate_current_page(&mut self) {
        if let Some(new_idx) = self.doc.duplicate_page(self.active_page_idx) {
            self.active_page_idx = new_idx;
            self.selection.clear();
            self.dirty = true;
        }
    }

    pub fn delete_page_at(&mut self, idx: usize) {
        if self.doc.delete_page(idx) {
            let max = self.doc.pages.len().saturating_sub(1);
            self.active_page_idx = self.active_page_idx.min(max);
            self.selection.clear();
            self.editing_text_id = None;
            self.needs_pdf_load = true;
            self.dirty = true;
        }
    }

    pub fn move_page(&mut self, idx: usize, delta: isize) {
        let len = self.doc.pages.len();
        let target = idx as isize + delta;
        if idx >= len || target < 0 || target >= len as isize {
            return;
        }
        let t = target as usize;
        self.doc.pages.swap(idx, t);
        if self.active_page_idx == idx {
            self.active_page_idx = t;
        } else if self.active_page_idx == t {
            self.active_page_idx = idx;
        }
        self.dirty = true;
    }

    pub fn set_current_page_template(&mut self, tpl: BackgroundTemplate) {
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            page.template = tpl;
            self.dirty = true;
        }
    }

    pub fn set_current_page_paper(&mut self, paper: PaperColor) {
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            page.paper_color = paper;
            self.dirty = true;
        }
    }

    pub fn toggle_current_page_orientation(&mut self) {
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            std::mem::swap(&mut page.width, &mut page.height);
            page.orientation = match page.orientation {
                PaperOrientation::Portrait => PaperOrientation::Landscape,
                PaperOrientation::Landscape => PaperOrientation::Portrait,
            };
            self.dirty = true;
            self.fit_page();
        }
    }

    pub fn commit_active_text_box(&mut self) {
        let Some(tid) = self.editing_text_id.take() else {
            return;
        };
        let content = self.text_editor.text.clone();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            for layer in &mut page.layers {
                if let Some(pos) = layer.text_boxes.iter().position(|tb| tb.id == tid) {
                    if content.trim().is_empty() {
                        layer.text_boxes.remove(pos);
                    } else {
                        layer.text_boxes[pos].text = content;
                        let lines = layer.text_boxes[pos].text.lines().count().max(1) as f32;
                        let est_h = (lines * layer.text_boxes[pos].font_size * 1.45 + 16.0).max(38.0);
                        layer.text_boxes[pos].height = layer.text_boxes[pos].height.max(est_h);
                    }
                    self.dirty = true;
                    break;
                }
            }
        }
    }

    pub fn fit_page(&mut self) {
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return;
        };
        let vw = self.viewport[2].max(160.0);
        let vh = self.viewport[3].max(160.0);
        let pad = 28.0;
        let zx = (vw - pad * 2.0) / page.width.max(1.0);
        let zy = (vh - pad * 2.0) / page.height.max(1.0);
        self.zoom = zx.min(zy).clamp(0.25, 3.0);
        self.pan = [0.0, 0.0];
        self.has_fitted_initial = true;
    }

    pub fn fit_width(&mut self) {
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return;
        };
        let vw = self.viewport[2].max(160.0);
        let vh = self.viewport[3].max(160.0);
        self.zoom = ((vw - 24.0) / page.width.max(1.0)).clamp(0.25, 3.0);
        let scaled_h = page.height * self.zoom;
        self.pan = [0.0, if scaled_h > vh { (scaled_h - vh) * 0.5 - 16.0 } else { 0.0 }];
    }

    pub fn zoom_by_at(&mut self, factor: f32, screen_pt: [f32; 2]) {
        let Some((pw, ph)) = self
            .doc
            .pages
            .get(self.active_page_idx)
            .map(|p| (p.width, p.height))
        else {
            return;
        };
        let before = self.to_page(screen_pt, pw, ph);
        self.zoom = (self.zoom * factor).clamp(0.25, 4.0);
        let new_orig = self.page_origin(pw, ph);
        let after_x = new_orig[0] + before[0] * self.zoom;
        let after_y = new_orig[1] + before[1] * self.zoom;
        self.pan[0] += screen_pt[0] - after_x;
        self.pan[1] += screen_pt[1] - after_y;
    }

    pub(super) fn page_origin(&self, pw: f32, ph: f32) -> [f32; 2] {
        [
            self.viewport[2] * 0.5 - (pw * self.zoom) * 0.5 + self.pan[0],
            self.viewport[3] * 0.5 - (ph * self.zoom) * 0.5 + self.pan[1],
        ]
    }

    pub(super) fn to_page(&self, screen: [f32; 2], pw: f32, ph: f32) -> [f32; 2] {
        let orig = self.page_origin(pw, ph);
        [
            (screen[0] - orig[0]) / self.zoom,
            (screen[1] - orig[1]) / self.zoom,
        ]
    }

    pub(super) fn rgba_to_rune(&self, c: RgbaColor, invert_dark: bool) -> Color {
        if self.night_mode && invert_dark && c.r < 60 && c.g < 60 && c.b < 60 {
            return theme::rgba(235, 235, 240, c.a);
        }
        if self.night_mode && invert_dark && c.r > 235 && c.g > 235 && c.b > 235 {
            return theme::rgba(28, 30, 36, c.a);
        }
        theme::rgba(c.r, c.g, c.b, c.a)
    }

    pub(super) fn paper_fill(&self, paper: PaperColor) -> Color {
        if self.night_mode {
            return theme::rgb(26, 27, 32);
        }
        match paper {
            PaperColor::White => Color::WHITE,
            PaperColor::Cream => theme::rgb(252, 248, 235),
            PaperColor::Dark => theme::rgb(30, 32, 38),
            PaperColor::Sepia => theme::rgb(245, 235, 212),
        }
    }

    pub(super) fn move_layer(&mut self, idx: usize, delta: isize) {
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            let target = idx as isize + delta;
            if idx < page.layers.len() && target >= 0 && target < page.layers.len() as isize {
                self.push_undo();
                if let Some(p) = self.doc.pages.get_mut(self.active_page_idx) {
                    p.layers.swap(idx, target as usize);
                    self.dirty = true;
                }
            }
        }
    }

    pub(super) fn duplicate_layer(&mut self, idx: usize) {
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            if let Some(orig) = page.layers.get(idx).cloned() {
                let mut copy = NotefulLayer::new(format!("{} copy", orig.name));
                copy.visible = orig.visible;
                copy.locked = false;
                copy.opacity = orig.opacity;
                copy.strokes = orig.strokes;
                copy.tapes = orig.tapes;
                copy.shapes = orig.shapes;
                copy.text_boxes = orig.text_boxes;
                for s in &mut copy.strokes {
                    s.id = format!("s-{}", rand_id());
                }
                for sh in &mut copy.shapes {
                    sh.id = format!("sh-{}", rand_id());
                }
                for tp in &mut copy.tapes {
                    tp.id = format!("tp-{}", rand_id());
                }
                for tb in &mut copy.text_boxes {
                    tb.id = format!("tb-{}", rand_id());
                }
                page.active_layer_id = copy.id.clone();
                page.layers.insert((idx + 1).min(page.layers.len()), copy);
                self.dirty = true;
            }
        }
    }

    pub(super) fn delete_layer(&mut self, idx: usize) {
        let can_delete = self
            .doc
            .pages
            .get(self.active_page_idx)
            .is_some_and(|p| p.layers.len() > 1 && idx < p.layers.len());
        if !can_delete {
            return;
        }
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            let removed = page.layers.remove(idx);
            if page.active_layer_id == removed.id {
                let next_idx = idx.min(page.layers.len().saturating_sub(1));
                page.active_layer_id = page.layers[next_idx].id.clone();
            }
            self.selection.clear();
            self.dirty = true;
        }
    }

    pub(super) fn clear_active_layer(&mut self) {
        if self.active_layer_is_locked() {
            return;
        }
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            if let Some(layer) = page.active_layer_mut() {
                layer.clear();
                self.selection.clear();
                self.dirty = true;
            }
        }
    }

    pub(super) fn build_shape_kind(&self, a: [f32; 2], b: [f32; 2], constrain: bool) -> ShapeKind {
        use crate::modules::drawing::state::ShapeToolKind;
        let b = if constrain {
            match self.shape_kind {
                ShapeToolKind::Line | ShapeToolKind::Arrow => {
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let len = (dx * dx + dy * dy).sqrt();
                    let angle = dy.atan2(dx);
                    let snap = (angle / (std::f32::consts::FRAC_PI_4)).round()
                        * std::f32::consts::FRAC_PI_4;
                    [a[0] + snap.cos() * len, a[1] + snap.sin() * len]
                }
                _ => {
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let side = dx.abs().max(dy.abs());
                    [
                        a[0] + side * dx.signum().max(-1.0),
                        a[1] + side * dy.signum().max(-1.0),
                    ]
                }
            }
        } else {
            b
        };

        match self.shape_kind {
            ShapeToolKind::Line => ShapeKind::Line {
                from: a,
                to: b,
                arrow: false,
            },
            ShapeToolKind::Arrow => ShapeKind::Line {
                from: a,
                to: b,
                arrow: true,
            },
            ShapeToolKind::Rectangle => ShapeKind::Rectangle {
                x: a[0].min(b[0]),
                y: a[1].min(b[1]),
                width: (b[0] - a[0]).abs(),
                height: (b[1] - a[1]).abs(),
                corner_radius: if self.shape_rounded { 10.0 } else { 0.0 },
            },
            ShapeToolKind::Ellipse => ShapeKind::Ellipse {
                cx: (a[0] + b[0]) * 0.5,
                cy: (a[1] + b[1]) * 0.5,
                rx: (b[0] - a[0]).abs() * 0.5,
                ry: (b[1] - a[1]).abs() * 0.5,
            },
            ShapeToolKind::Triangle => {
                let x1 = a[0].min(b[0]);
                let x2 = a[0].max(b[0]);
                let y1 = a[1].min(b[1]);
                let y2 = a[1].max(b[1]);
                ShapeKind::Polygon {
                    points: vec![[(x1 + x2) * 0.5, y1], [x2, y2], [x1, y2]],
                }
            }
        }
    }
}
