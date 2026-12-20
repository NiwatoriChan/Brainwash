//! Drawing Documents & PDF Annotation module (`core.drawing`).

mod canvas;
mod layers;
mod modals;
pub mod pdf;
mod state;
pub mod stroke;
mod toolbar;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use rune::El;

use crate::modules::{
    FileHandler, Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleShortcut,
    ModuleViewType, RibbonButton, RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

pub use pdf::{inspect_pdf_fallback, inspect_pdf_file};
pub use state::{ActiveTool, DrawingModule, EraserMode, ShapeToolKind, StylusButtonAction};
pub use stroke::{
    resolve_unique_drawing_path, resolve_unique_drawing_path_in_folder, smooth_stroke_points,
};

pub const ID: &str = "core.drawing";

const FILE_HANDLERS: &[FileHandler] = &[FileHandler {
    extensions: &[".drawing", ".noteful", ".drawing.json", ".noteful.json"],
    badge: "draw",
    icon: ModuleIcon::Svg(&theme::ICON_DRAWING),
    create_label: Some("New drawing"),
    header_create_command: None,
    header_create_tooltip: None,
}];

impl Module for DrawingModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ID,
            aliases: &["core.noteful"],
            name: "Drawing Documents",
            version: "0.2.0",
            description: "Multi-layer vector inking, PDF annotation, study tape, and rich paper templates.",
            view_type: ModuleViewType::MainWorkspace,
            ribbon_button: Some(RibbonButton {
                icon: ModuleIcon::Named("drawing"),
                tooltip: "Drawing Documents (Ctrl+4)",
                slot: RibbonSlot::Top,
                view_type: ModuleViewType::MainWorkspace,
                priority: 25,
            }),
            file_handlers: FILE_HANDLERS,
            default_enabled: true,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn on_disable(&mut self, ctx: &mut ModuleContext) {
        if self.dirty {
            self.save_document(ctx);
        }
    }

    fn commands(&self) -> Vec<ModuleCommand> {
        vec![
            ModuleCommand {
                id: "drawing.open".into(),
                title: "Open Drawing Documents".into(),
                shortcut: Some("Ctrl+4".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.new".into(),
                title: "New Drawing Document".into(),
                shortcut: Some("Ctrl+Shift+D".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.cover_tapes".into(),
                title: "Cover All Study Tapes".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.reveal_tapes".into(),
                title: "Reveal All Study Tapes".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.toggle_layers".into(),
                title: "Toggle Drawing Layers Drawer".into(),
                shortcut: Some("Ctrl+L".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.toggle_night_mode".into(),
                title: "Toggle Drawing Night Mode".into(),
                shortcut: None,
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.import_pdf".into(),
                title: "Import PDF into Drawing…".into(),
                shortcut: Some("Ctrl+Shift+P".into()),
                module_id: ID,
            },
        ]
    }

    fn shortcuts(&self) -> Vec<ModuleShortcut> {
        vec![ModuleShortcut::cmd('4', "drawing.open")]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "drawing.open" => ctx.activate_module(ID),
            "drawing.new" => {
                self.create_file_in_folder(None, ctx);
            }
            "drawing.cover_tapes" => {
                if let Some(p) = self.doc.pages.get_mut(self.active_page_idx) {
                    p.cover_all_tapes();
                    self.dirty = true;
                }
            }
            "drawing.reveal_tapes" => {
                if let Some(p) = self.doc.pages.get_mut(self.active_page_idx) {
                    p.reveal_all_tapes();
                    self.dirty = true;
                }
            }
            "drawing.toggle_layers" => self.show_layers_drawer = !self.show_layers_drawer,
            "drawing.toggle_night_mode" => self.night_mode = !self.night_mode,
            "drawing.import_pdf" => {
                self.show_import_pdf_dialog = true;
                ctx.activate_module(ID);
            }
            _ => {}
        }
    }

    fn on_event(&mut self, event: &AppEvent, ctx: &mut ModuleContext) {
        if let AppEvent::RequestOpenDrawing(p) | AppEvent::RequestOpenNoteful(p) = event {
            self.open_document(p, ctx);
        }
    }

    fn on_poll(&mut self, _t: f32, is_active: bool, _ctx: &mut ModuleContext) -> bool {
        if is_active {
            self.tick_timers()
        } else {
            false
        }
    }

    fn dismiss_overlay(&mut self) -> bool {
        if self.show_new_notebook_dialog {
            self.show_new_notebook_dialog = false;
            return true;
        }
        if self.show_import_pdf_dialog {
            self.show_import_pdf_dialog = false;
            return true;
        }
        if self.show_export_dialog {
            self.show_export_dialog = false;
            return true;
        }
        false
    }

    fn open_file(&mut self, rel_path: &str, ctx: &mut ModuleContext) -> bool {
        self.open_document(rel_path, ctx)
    }

    fn create_file_in_folder(&mut self, folder: Option<&str>, ctx: &mut ModuleContext) {
        self.new_doc_folder = folder.map(ToString::to_string);
        self.new_doc_title = rune::TextEdit::new("Untitled Drawing");
        self.new_doc_title.focused = true;
        self.show_new_notebook_dialog = true;
        ctx.activate_module(ID);
    }

    fn active_file(&self) -> Option<&str> {
        self.active_path.as_deref()
    }

    fn view_main(&self, shell: &AppShell, t: &Tokens) -> Option<El> {
        Some(self.render_main(shell, t))
    }

    fn view_overlays(&self, shell: &AppShell, t: &Tokens, overlays: &mut Vec<El>) {
        if let Some(m) = self.render_modals(shell, t) {
            overlays.push(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use mybrain_core::drawing::{
        NotefulTape, PenType, RgbaColor, StrokePoint, StrokeToolKind, VectorStroke,
    };

    use super::*;

    #[test]
    fn test_drawing_module_metadata_and_commands() {
        let module = DrawingModule::new();
        let manifest = module.manifest();
        assert_eq!(manifest.id, "core.drawing");
        assert_eq!(manifest.aliases, &["core.noteful"]);
        assert_eq!(manifest.name, "Drawing Documents");
        assert_eq!(module.tab_label(), "Drawing");
        assert!(module.commands().len() >= 7);
    }

    #[test]
    fn test_drawing_module_tool_state_and_study_tapes() {
        let mut module = DrawingModule::new();
        module.active_tool = ActiveTool::Tape;
        let page = &mut module.doc.pages[0];
        page.active_layer_mut().unwrap().tapes.push(NotefulTape {
            id: "t1".into(),
            x: 10.0,
            y: 10.0,
            width: 80.0,
            height: 24.0,
            color: RgbaColor::BLUE,
            revealed: false,
            label: None,
        });
        page.reveal_all_tapes();
        assert!(page.layers[0].tapes[0].revealed);
        page.cover_all_tapes();
        assert!(!page.layers[0].tapes[0].revealed);
        let before = page.layers.len();
        page.add_layer("Annotations");
        assert_eq!(page.layers.len(), before + 1);
    }

    #[test]
    fn test_drawing_module_pdf_commands_and_state() {
        let module = DrawingModule::new();
        assert!(!module.show_import_pdf_dialog);
        assert!(module.commands().iter().any(|c| c.id == "drawing.import_pdf"));
    }

    #[test]
    fn test_unique_drawing_path_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let p1 = resolve_unique_drawing_path(dir.path(), "Lecture 1");
        assert_eq!(p1, "Lecture 1.drawing");
        std::fs::write(dir.path().join(&p1), b"").unwrap();
        let p2 = resolve_unique_drawing_path(dir.path(), "Lecture 1");
        assert_eq!(p2, "Lecture 1 (2).drawing");
    }

    #[test]
    fn test_inspect_pdf_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("sample.pdf");
        std::fs::write(&pdf, b"%PDF-1.4\n/Count 5\n/MediaBox [0 0 612 792]\n%%EOF").unwrap();
        assert_eq!(inspect_pdf_fallback(&pdf), Some((5, 612.0, 792.0)));
    }

    #[test]
    fn test_wacom_stylus_pressure_curves() {
        let mut module = DrawingModule::new();
        module.pen_type = PenType::Ballpoint;
        assert_eq!(module.compute_pressure(1000.0), 1.0);
        module.pen_type = PenType::Brush;
        assert!(module.compute_pressure(100.0) > module.compute_pressure(1200.0));
        module.pen_type = PenType::Fountain;
        assert!(module.compute_pressure(100.0) > module.compute_pressure(1500.0));
    }

    #[test]
    fn test_wacom_stylus_barrel_button_quick_erase() {
        let mut module = DrawingModule::new();
        module.eraser_size = 20.0;
        module.doc.pages[0].layers[0].strokes.push(VectorStroke {
            id: "s1".into(),
            tool: StrokeToolKind::Pen,
            pen_type: PenType::Fountain,
            color: RgbaColor::BLACK,
            base_width: 2.0,
            is_straight: false,
            points: vec![StrokePoint::new(100.0, 100.0, 1.0, 0)],
        });
        assert!(module.erase_at_point([105.0, 105.0]));
        assert!(module.doc.pages[0].layers[0].strokes.is_empty());
    }

    #[test]
    fn test_smooth_stroke_interpolation_with_pressure() {
        let pts = vec![
            StrokePoint::new(0.0, 0.0, 0.5, 0),
            StrokePoint::new(10.0, 20.0, 1.0, 10),
            StrokePoint::new(30.0, 10.0, 0.8, 20),
        ];
        let smooth = smooth_stroke_points(&pts);
        assert!(smooth.len() > pts.len());
    }
}
