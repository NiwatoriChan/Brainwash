//! Drawing Documents & PDF Annotation module (`core.drawing`).

mod canvas;
mod icons;
mod layers;
mod modals;
mod pages;
pub mod pdf;
mod render_shapes;
mod state;
pub mod stroke;
mod toolbar;

use std::any::Any;

use mybrain_core::events_bus::AppEvent;
use rune::{El, Key, KeyEvent};

use crate::modules::{
    FileHandler, Module, ModuleCommand, ModuleContext, ModuleIcon, ModuleManifest, ModuleShortcut,
    ModuleViewType, RibbonButton, RibbonSlot,
};
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

pub use pdf::{inspect_pdf_fallback, inspect_pdf_file};
pub use state::{
    ActiveTool, DrawingModule, EraserMode, LassoSelection, ShapeToolKind, StylusButtonAction,
};
pub use stroke::{
    compute_arrow_head, point_in_polygon, point_to_segment_dist_sq, resolve_unique_drawing_path,
    resolve_unique_drawing_path_in_folder, smooth_stroke_points,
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
        self.commit_active_text_box();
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
                id: "drawing.save".into(),
                title: "Save Drawing Document".into(),
                shortcut: Some("Ctrl+S".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.undo".into(),
                title: "Drawing: Undo".into(),
                shortcut: Some("Ctrl+Z".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.redo".into(),
                title: "Drawing: Redo".into(),
                shortcut: Some("Ctrl+Shift+Z".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.add_page".into(),
                title: "Drawing: Add Page".into(),
                shortcut: Some("Ctrl+Shift+N".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.fit_page".into(),
                title: "Drawing: Fit Page to View".into(),
                shortcut: Some("Ctrl+0".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.toggle_pages".into(),
                title: "Toggle Drawing Pages & Templates Drawer".into(),
                shortcut: Some("Ctrl+B".into()),
                module_id: ID,
            },
            ModuleCommand {
                id: "drawing.toggle_layers".into(),
                title: "Toggle Drawing Layers Drawer".into(),
                shortcut: Some("Ctrl+L".into()),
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
        vec![
            ModuleShortcut::cmd('4', "drawing.open"),
            ModuleShortcut::cmd('s', "drawing.save").when_active(),
            ModuleShortcut::cmd('z', "drawing.undo").when_active(),
            ModuleShortcut::cmd_shift('z', "drawing.redo").when_active(),
            ModuleShortcut::cmd('y', "drawing.redo").when_active(),
            ModuleShortcut::cmd_shift('n', "drawing.add_page").when_active(),
            ModuleShortcut::cmd('0', "drawing.fit_page").when_active(),
            ModuleShortcut::cmd('b', "drawing.toggle_pages").when_active(),
            ModuleShortcut::cmd('l', "drawing.toggle_layers").when_active(),
        ]
    }

    fn execute_command(&mut self, command_id: &str, ctx: &mut ModuleContext) {
        match command_id {
            "drawing.open" => ctx.activate_module(ID),
            "drawing.new" => self.create_file_in_folder(None, ctx),
            "drawing.save" => self.save_document(ctx),
            "drawing.undo" => self.undo(),
            "drawing.redo" => self.redo(),
            "drawing.add_page" => self.add_page_like_current(),
            "drawing.fit_page" => self.fit_page(),
            "drawing.toggle_pages" => self.show_pages_drawer = !self.show_pages_drawer,
            "drawing.toggle_layers" => self.show_layers_drawer = !self.show_layers_drawer,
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

    fn on_poll(&mut self, _t: f32, is_active: bool, ctx: &mut ModuleContext) -> bool {
        if !is_active {
            return false;
        }
        let mut changed = false;
        if self.needs_pdf_load {
            self.load_active_pdf_if_needed(ctx.vault.root());
            changed = true;
        }
        if self.tick_timers() {
            changed = true;
        }
        changed
    }

    fn on_key(&mut self, ev: &KeyEvent, is_active: bool, _ctx: &mut ModuleContext) -> bool {
        if !is_active
            || self.editing_text_id.is_some()
            || self.show_new_notebook_dialog
            || self.show_import_pdf_dialog
            || self.show_export_dialog
        {
            return false;
        }

        if ev.key == Key::Delete && !ev.mods.cmd && !ev.mods.alt && !self.selection.is_empty() {
            self.delete_selection();
            return true;
        }

        // Use Alt+<letter> for tool switching so plain typing in shell search/dialogs is never stolen.
        if ev.mods.alt && !ev.mods.cmd && !ev.mods.shift {
            let next_tool = match &ev.key {
                Key::Text(s) => match s.to_ascii_lowercase().as_str() {
                    "p" => Some(ActiveTool::Pen),
                    "h" => Some(ActiveTool::Highlighter),
                    "e" => Some(ActiveTool::Eraser),
                    "t" => Some(ActiveTool::Tape),
                    "s" => Some(ActiveTool::Shape),
                    "a" => Some(ActiveTool::Text),
                    "l" => Some(ActiveTool::Lasso),
                    "k" => Some(ActiveTool::Laser),
                    "g" => Some(ActiveTool::Hand),
                    _ => None,
                },
                _ => None,
            };
            if let Some(tool) = next_tool {
                if self.active_tool == ActiveTool::Text && tool != ActiveTool::Text {
                    self.commit_active_text_box();
                }
                self.active_tool = tool;
                if tool != ActiveTool::Lasso {
                    self.selection.clear();
                }
                return true;
            }
        }

        false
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
        if self.editing_text_id.is_some() {
            self.commit_active_text_box();
            return true;
        }
        if self.show_template_popover {
            self.show_template_popover = false;
            return true;
        }
        if !self.selection.is_empty() {
            self.selection.clear();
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
        BackgroundTemplate, NotefulShape, NotefulTape, PenType, RgbaColor, ShapeKind, StrokePoint,
        StrokeToolKind, VectorStroke,
    };
    use rune::{Env, Runtime};

    use super::*;

    fn sample_stroke(id: &str, pts: Vec<[f32; 2]>) -> VectorStroke {
        VectorStroke {
            id: id.into(),
            tool: StrokeToolKind::Pen,
            pen_type: PenType::Fountain,
            color: RgbaColor::BLACK,
            base_width: 2.0,
            is_straight: false,
            points: pts
                .into_iter()
                .enumerate()
                .map(|(i, p)| StrokePoint::new(p[0], p[1], 1.0, i as u64 * 10))
                .collect(),
        }
    }

    #[test]
    fn test_drawing_module_metadata_and_commands() {
        let module = DrawingModule::new();
        let manifest = module.manifest();
        assert_eq!(manifest.id, "core.drawing");
        assert_eq!(manifest.aliases, &["core.noteful"]);
        assert_eq!(manifest.name, "Drawing Documents");
        assert_eq!(module.tab_label(), "Drawing");
        assert!(module.commands().len() >= 12);
        assert!(module.commands().iter().any(|c| c.id == "drawing.toggle_pages"));
        assert!(module.commands().iter().any(|c| c.id == "drawing.undo"));
        assert!(module.commands().iter().any(|c| c.id == "drawing.redo"));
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
        module.doc.pages[0].layers[0]
            .strokes
            .push(sample_stroke("s1", vec![[100.0, 100.0]]));
        assert!(module.erase_at_point([105.0, 105.0]));
        assert!(module.doc.pages[0].layers[0].strokes.is_empty());
    }

    #[test]
    fn test_segment_eraser_splits_stroke() {
        let mut module = DrawingModule::new();
        module.eraser_mode = EraserMode::Segment;
        module.eraser_size = 12.0;
        module.doc.pages[0].layers[0].strokes.push(sample_stroke(
            "split",
            vec![[0.0, 0.0], [10.0, 0.0], [50.0, 0.0], [90.0, 0.0], [100.0, 0.0]],
        ));
        assert!(module.erase_at_point([50.0, 0.0]));
        assert_eq!(module.doc.pages[0].layers[0].strokes.len(), 2);
    }

    #[test]
    fn test_locked_layer_blocks_erase_clear_and_lasso() {
        let mut module = DrawingModule::new();
        module.doc.pages[0].layers[0]
            .strokes
            .push(sample_stroke("lk", vec![[50.0, 50.0], [60.0, 60.0]]));
        module.doc.pages[0].layers[0].locked = true;
        assert!(!module.erase_at_point([55.0, 55.0]));
        module.clear_active_layer();
        assert_eq!(module.doc.pages[0].layers[0].strokes.len(), 1);
        module.select_in_lasso(&[[0.0, 0.0], [120.0, 0.0], [120.0, 120.0], [0.0, 120.0]]);
        assert!(module.selection.is_empty());
    }

    #[test]
    fn test_hollow_rect_hit_test_ignores_empty_center() {
        let mut module = DrawingModule::new();
        module.eraser_size = 10.0;
        module.doc.pages[0].layers[0].shapes.push(NotefulShape::new(
            ShapeKind::Rectangle {
                x: 20.0,
                y: 20.0,
                width: 100.0,
                height: 80.0,
                corner_radius: 0.0,
            },
            RgbaColor::BLACK,
            2.0,
        ));
        assert!(!module.erase_at_point([70.0, 60.0]));
        assert_eq!(module.doc.pages[0].layers[0].shapes.len(), 1);
        assert!(module.erase_at_point([22.0, 60.0]));
        assert!(module.doc.pages[0].layers[0].shapes.is_empty());
    }

    #[test]
    fn test_arrow_head_geometry() {
        let head = compute_arrow_head([0.0, 0.0], [100.0, 0.0], 2.0).unwrap();
        assert_eq!(head[0], [100.0, 0.0]);
        assert!(head[1][0] < 100.0 && head[2][0] < 100.0);
        assert!(head[1][1] * head[2][1] < 0.0);
        assert!(compute_arrow_head([5.0, 5.0], [5.0, 5.0], 2.0).is_none());
    }

    #[test]
    fn test_lasso_select_translate_duplicate_delete() {
        let mut module = DrawingModule::new();
        module.doc.pages[0].layers[0]
            .strokes
            .push(sample_stroke("in", vec![[40.0, 40.0], [60.0, 60.0]]));
        module.doc.pages[0].layers[0]
            .strokes
            .push(sample_stroke("out", vec![[300.0, 300.0], [320.0, 320.0]]));
        module.select_in_lasso(&[[10.0, 10.0], [100.0, 10.0], [100.0, 100.0], [10.0, 100.0]]);
        assert_eq!(module.selection.count(), 1);

        module.translate_selection(15.0, 5.0);
        let moved = module.doc.pages[0].layers[0]
            .strokes
            .iter()
            .find(|s| s.id == "in")
            .unwrap();
        assert_eq!(moved.points[0].x, 55.0);
        assert_eq!(moved.points[0].y, 45.0);

        module.duplicate_selection();
        assert_eq!(module.doc.pages[0].layers[0].strokes.len(), 3);
        module.delete_selection();
        assert_eq!(module.doc.pages[0].layers[0].strokes.len(), 2);
        assert!(module.selection.is_empty());
    }

    #[test]
    fn test_page_and_layer_management_helpers() {
        let mut module = DrawingModule::new();
        module.set_current_page_template(BackgroundTemplate::Grid { spacing: 24.0 });
        module.add_page_like_current();
        assert_eq!(module.doc.pages.len(), 2);
        assert_eq!(module.active_page_idx, 1);
        assert!(matches!(
            module.doc.pages[1].template,
            BackgroundTemplate::Grid { .. }
        ));

        module.duplicate_current_page();
        assert_eq!(module.doc.pages.len(), 3);
        module.move_page(2, -1);
        assert_eq!(module.active_page_idx, 1);
        module.delete_page_at(1);
        assert_eq!(module.doc.pages.len(), 2);

        module.doc.pages[module.active_page_idx].add_layer("Ink");
        module.duplicate_layer(1);
        assert_eq!(module.doc.pages[module.active_page_idx].layers.len(), 3);
        module.move_layer(2, -1);
        module.delete_layer(1);
        assert_eq!(module.doc.pages[module.active_page_idx].layers.len(), 2);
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

    #[test]
    fn test_drawing_ui_renders_toolbar_hud_and_drawers() {
        let dir = tempfile::tempdir().unwrap();
        let shell = AppShell::new(dir.path().to_path_buf()).unwrap();
        let mut rt = Runtime::new(
            shell,
            AppShell::view,
            (1200.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.state.active_main_plugin = Some(ID.into());
        rt.frame(1.0 / 60.0);
        assert!(rt.find("drawing-toolbar").is_some());
        assert!(rt.find("drawing-options-strip").is_some());
        assert!(rt.find("drawing-stage").is_some());
        assert!(rt.find("drawing-floating-hud").is_some());

        if let Some(m) = rt.state.module_mut::<DrawingModule>() {
            m.show_pages_drawer = true;
            m.show_layers_drawer = true;
            m.active_tool = ActiveTool::Shape;
        }
        rt.frame(1.0 / 60.0);
        assert!(rt.find("drawing-pages-drawer").is_some());
        assert!(rt.find("drawing-layers-drawer").is_some());
    }
}
