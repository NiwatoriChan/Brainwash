//! State and vault persistence for the Visual Canvas module.

use mybrain_core::canvas::{CanvasFile, CanvasNode};
use rune::TextEdit;

use crate::modules::canvas::ID;
use crate::modules::ModuleContext;

pub struct CanvasModule {
    pub active_path: Option<String>,
    pub doc: Option<CanvasFile>,
    pub dirty: bool,
    pub pan: [f32; 2],
    pub pan_start: [f32; 2],
    pub zoom: f32,
    pub selected_node: Option<String>,
    pub dragging_node: Option<String>,
    pub drag_node_start: [f32; 2],
    pub snap_to_grid: bool,
    pub note_picker_open: bool,
    pub note_picker_query: TextEdit,
    pub viewport: [f32; 4],
}

impl Default for CanvasModule {
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasModule {
    pub fn new() -> Self {
        Self {
            active_path: None,
            doc: None,
            dirty: false,
            pan: [0.0, 0.0],
            pan_start: [0.0, 0.0],
            zoom: 1.0,
            selected_node: None,
            dragging_node: None,
            drag_node_start: [0.0, 0.0],
            snap_to_grid: true,
            note_picker_open: false,
            note_picker_query: TextEdit::new(""),
            viewport: [0.0, 0.0, 960.0, 680.0],
        }
    }

    pub fn open_canvas(&mut self, rel_path: &str, ctx: &mut ModuleContext) -> bool {
        match ctx.vault.load_canvas(rel_path) {
            Ok(doc) => {
                self.active_path = Some(rel_path.to_owned());
                self.doc = Some(doc);
                self.dirty = false;
                ctx.activate_module(ID);
                ctx.toast(format!("Opened canvas: {rel_path}"));
                true
            }
            Err(e) => {
                ctx.toast(format!("Failed to open canvas: {e}"));
                false
            }
        }
    }

    pub fn save_canvas(&mut self, ctx: &mut ModuleContext) {
        if let (Some(path), Some(doc)) = (&self.active_path, &self.doc) {
            if let Err(e) = ctx.vault.save_canvas(path, doc) {
                ctx.toast(format!("Failed to save canvas: {e}"));
            } else {
                self.dirty = false;
            }
        }
    }

    pub fn create_canvas(
        &mut self,
        folder: Option<&str>,
        name: &str,
        ctx: &mut ModuleContext,
    ) -> Result<String, mybrain_core::Error> {
        let clean_name = name.trim().trim_end_matches(".canvas");
        let safe_name = if clean_name.is_empty() {
            "Untitled"
        } else {
            clean_name
        };
        let rel_path = match folder {
            Some(f) if !f.is_empty() => format!("{f}/{safe_name}.canvas"),
            _ => format!("{safe_name}.canvas"),
        };
        let mut doc = CanvasFile::new();
        doc.add_text_node(
            "New Idea\nType Markdown or [[Links]] here…",
            0.0,
            0.0,
            220.0,
            140.0,
        );
        ctx.vault.save_canvas(&rel_path, &doc)?;
        self.open_canvas(&rel_path, ctx);
        Ok(rel_path)
    }

    pub(super) fn world_to_screen(&self, wx: f32, wy: f32) -> [f32; 2] {
        [
            self.viewport[2] * 0.5 + (wx + self.pan[0]) * self.zoom,
            self.viewport[3] * 0.5 + (wy + self.pan[1]) * self.zoom,
        ]
    }
}

pub(super) fn node_rect(node: &CanvasNode) -> (f32, f32, f32, f32) {
    match node {
        CanvasNode::Text { x, y, width, height, .. }
        | CanvasNode::File { x, y, width, height, .. }
        | CanvasNode::Link { x, y, width, height, .. }
        | CanvasNode::Group { x, y, width, height, .. } => (*x, *y, *width, *height),
    }
}

pub(super) fn set_node_pos(node: &mut CanvasNode, nx: f32, ny: f32) {
    match node {
        CanvasNode::Text { x, y, .. }
        | CanvasNode::File { x, y, .. }
        | CanvasNode::Link { x, y, .. }
        | CanvasNode::Group { x, y, .. } => {
            *x = nx;
            *y = ny;
        }
    }
}
