//! State, undo/redo, coordinate helpers, and persistence for the Drawing module.

use std::collections::HashMap;
use std::time::Instant;

use mybrain_core::drawing::{
    NotefulDocument, NotefulPage, PaperColor, PaperOrientation, PenType, RgbaColor,
};
use rune::{Color, Pixels, TextEdit};

use crate::modules::drawing::ID;
use crate::modules::drawing::stroke::resolve_unique_drawing_path;
use crate::modules::ModuleContext;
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
}

#[derive(Debug, Clone)]
pub(super) struct LaserPoint {
    pub(super) pos: [f32; 2],
    pub(super) created: Instant,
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

    pub text_font_size: f32,
    pub text_color: RgbaColor,

    pub stylus_pressure: f32,
    pub stylus_barrel_action: StylusButtonAction,

    pub(super) in_progress_stroke: Option<Vec<mybrain_core::drawing::StrokePoint>>,
    pub(super) shape_drag_start: Option<[f32; 2]>,
    pub(super) shape_drag_end: Option<[f32; 2]>,
    pub(super) tape_drag_start: Option<[f32; 2]>,
    pub(super) tape_drag_end: Option<[f32; 2]>,
    pub(super) last_stroke_move: Option<Instant>,
    pub(super) laser_trail: Vec<LaserPoint>,

    undo_stack: Vec<NotefulPage>,
    redo_stack: Vec<NotefulPage>,

    pub night_mode: bool,
    pub show_layers_drawer: bool,
    pub show_pages_drawer: bool,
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
            tape_color: RgbaColor {
                r: 245,
                g: 158,
                b: 11,
                a: 255,
            },
            tape_height: 28.0,
            shape_kind: ShapeToolKind::Rectangle,
            shape_color: RgbaColor::BLUE,
            shape_width: 2.5,
            text_font_size: 16.0,
            text_color: RgbaColor::BLACK,
            stylus_pressure: 1.0,
            stylus_barrel_action: StylusButtonAction::QuickEraser,
            in_progress_stroke: None,
            shape_drag_start: None,
            shape_drag_end: None,
            tape_drag_start: None,
            tape_drag_end: None,
            last_stroke_move: None,
            laser_trail: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            night_mode: false,
            show_layers_drawer: false,
            show_pages_drawer: false,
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
                ctx.activate_module(ID);
                true
            }
            Err(e) => {
                ctx.toast(format!("Failed to open drawing: {e}"));
                false
            }
        }
    }

    pub fn save_document(&mut self, ctx: &mut ModuleContext) {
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
            if self.undo_stack.len() > 40 {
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
                self.dirty = true;
            }
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            if let Some(cur) = self.doc.pages.get_mut(self.active_page_idx) {
                self.undo_stack.push(cur.clone());
                *cur = next;
                self.dirty = true;
            }
        }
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
}
