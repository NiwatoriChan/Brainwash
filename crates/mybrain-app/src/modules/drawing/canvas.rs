//! Vector stage rendering and pointer/drag/wheel/drop interactions for Drawing.

use std::time::Instant;

use mybrain_core::drawing::{
    BackgroundTemplate, NotefulShape, NotefulTape, PaperColor, ShapeKind, StrokePoint,
    StrokeToolKind, VectorStroke,
};
use rune::{
    Cursor, Drag, El, LineCap, MagnifyEvent, Phase, PointerButton, Shape, TextEdit, Tx, WheelEvent,
    canvas, col, el, row, text,
};

use crate::modules::drawing::pdf::inspect_pdf_file;
use crate::modules::drawing::state::{ActiveTool, DrawingModule, LaserPoint, ShapeToolKind};
use crate::modules::drawing::stroke::{rand_id, smooth_stroke_points};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn render_main(&self, _shell: &AppShell, t: &Tokens) -> El {
        let toolbar = self.view_toolbar(t);
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return col()
                .w_full()
                .h_full()
                .child(toolbar)
                .child(col().w_full().grow(1.0).center().child(
                    text("No page in document")
                        .font(theme::ts_title())
                        .color(t.text_dim),
                ));
        };

        let (pw, ph) = (page.width, page.height);
        let orig = self.page_origin(pw, ph);
        let sw = pw * self.zoom;
        let sh = ph * self.zoom;

        let tpl_shape = self.build_template_shape(page, pw, ph, t);
        let (mut hl_shape, mut ink_shape) = self.build_layer_shapes(page);

        if let Some(ref cur_pts) = self.in_progress_stroke {
            let pts: Vec<[f32; 2]> = cur_pts.iter().map(|p| [p.x, p.y]).collect();
            if pts.len() >= 2 {
                if self.active_tool == ActiveTool::Highlighter {
                    hl_shape = hl_shape.stroke(
                        pts,
                        self.highlighter_width,
                        self.rgba_to_rune(self.highlighter_color, false),
                    );
                } else {
                    ink_shape = ink_shape.stroke(
                        pts,
                        self.pen_width,
                        self.rgba_to_rune(self.pen_color, true),
                    );
                }
            }
        }

        for win in self.laser_trail.windows(2) {
            let age = win[1].created.elapsed().as_secs_f32() / 0.8;
            let a = (1.0 - age).clamp(0.0, 1.0);
            ink_shape = ink_shape.line(
                win[0].pos,
                win[1].pos,
                4.0 * a + 1.0,
                LineCap::Round,
                theme::rgb(239, 68, 68).alpha(a),
            );
        }

        hl_shape = hl_shape.view_box(pw, ph);
        ink_shape = ink_shape.view_box(pw, ph);

        let mut page_el = el()
            .key("drawing-page")
            .absolute(orig[0], orig[1])
            .size(sw, sh)
            .fill(self.paper_fill(page.paper_color))
            .border(1.0, t.card_border)
            .clip_soft(0.0);

        if let Some(ref bg) = page.pdf_background {
            if let Some(px) = self.pdf_cache.get(&(bg.pdf_path.clone(), bg.page_number)) {
                page_el = page_el.child(el().w_full().h_full().pixels(px));
            }
        }

        page_el = page_el
            .child(canvas(tpl_shape).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
            .child(canvas(hl_shape).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
            .child(canvas(ink_shape).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));

        for layer in &page.layers {
            if !layer.visible {
                continue;
            }
            for tape in &layer.tapes {
                let tx = tape.x * self.zoom;
                let ty = tape.y * self.zoom;
                let tw = tape.width * self.zoom;
                let th = tape.height * self.zoom;
                let tid = tape.id.clone();
                let tc = self.rgba_to_rune(tape.color, false);
                page_el = page_el.child(
                    el().key(format!("tape-{}", tape.id))
                        .absolute(tx, ty)
                        .size(tw, th)
                        .radius(4.0)
                        .fill(if tape.revealed { tc.alpha(0.22) } else { tc })
                        .border(1.0, tc.alpha(0.8))
                        .cursor(Cursor::Pointer)
                        .help(if tape.revealed {
                            "Click to conceal"
                        } else {
                            "Click to reveal"
                        })
                        .on_press(sdk::on_module::<Self>(move |m| {
                            if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                for l in &mut p.layers {
                                    if let Some(tp) = l.tapes.iter_mut().find(|x| x.id == tid) {
                                        tp.toggle();
                                        m.dirty = true;
                                        break;
                                    }
                                }
                            }
                        })),
                );
            }
        }

        let stage_cursor = match self.active_tool {
            ActiveTool::Hand => Cursor::Grab,
            ActiveTool::Text => Cursor::Text,
            _ => Cursor::Crosshair,
        };

        let stage = el()
            .key("drawing-stage")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .h_full()
            .clip_soft(0.0)
            .fill(t.canvas)
            .cursor(stage_cursor)
            .pointer_buttons([PointerButton::Middle, PointerButton::Secondary])
            .child(page_el)
            .on_drawn_layout(|s: &mut AppShell, rect| {
                if let Some(m) = s.module_mut::<Self>() {
                    m.viewport = rect;
                }
            })
            .on_wheel(|s: &mut AppShell, ev: WheelEvent, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    if ev.mods.cmd {
                        let factor = if ev.dy < 0.0 { 1.1 } else { 1.0 / 1.1 };
                        m.zoom = (m.zoom * factor).clamp(0.25, 4.0);
                    } else {
                        m.pan[0] -= ev.dx;
                        m.pan[1] -= ev.dy;
                    }
                }
                true
            })
            .on_magnify(|s: &mut AppShell, ev: MagnifyEvent, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    m.zoom = (m.zoom * (1.0 + ev.delta)).clamp(0.25, 4.0);
                }
                true
            })
            .on_drop_files(|s: &mut AppShell, paths, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    for p in paths {
                        let ext = p
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        if ext == "pdf" {
                            m.pdf_path_input = TextEdit::new(p.display().to_string());
                            m.pdf_import_info = inspect_pdf_file(p);
                            m.show_import_pdf_dialog = true;
                            break;
                        }
                    }
                }
            })
            .on_drag(handle_stage_drag);

        let mut body = row().w_full().grow(1.0).min_h(0.0).child(stage);
        if self.show_layers_drawer {
            body = body.child(self.view_layers_drawer(t));
        }

        col().w_full().h_full().min_h(0.0).child(toolbar).child(body)
    }

    fn build_template_shape(
        &self,
        page: &mybrain_core::drawing::NotefulPage,
        pw: f32,
        ph: f32,
        t: &Tokens,
    ) -> Shape {
        let mut tpl_shape = Shape::new();
        let line_col = if self.night_mode || page.paper_color == PaperColor::Dark {
            theme::rgba(255, 255, 255, 34)
        } else {
            theme::rgba(100, 116, 139, 55)
        };
        match &page.template {
            BackgroundTemplate::Blank => {}
            BackgroundTemplate::Ruled { spacing, margin } => {
                let mut y = *spacing;
                while y < ph {
                    tpl_shape = tpl_shape.line([0.0, y], [pw, y], 1.0, LineCap::Butt, line_col);
                    y += spacing;
                }
                if *margin {
                    tpl_shape = tpl_shape.line(
                        [72.0, 0.0],
                        [72.0, ph],
                        1.0,
                        LineCap::Butt,
                        theme::rgba(235, 87, 87, 75),
                    );
                }
            }
            BackgroundTemplate::Grid { spacing } => {
                let mut x = *spacing;
                while x < pw {
                    tpl_shape = tpl_shape.line([x, 0.0], [x, ph], 0.8, LineCap::Butt, line_col);
                    x += spacing;
                }
                let mut y = *spacing;
                while y < ph {
                    tpl_shape = tpl_shape.line([0.0, y], [pw, y], 0.8, LineCap::Butt, line_col);
                    y += spacing;
                }
            }
            BackgroundTemplate::Dotted { spacing } => {
                let mut x = *spacing;
                while x < pw {
                    let mut y = *spacing;
                    while y < ph {
                        tpl_shape = tpl_shape.line([x, y], [x, y], 2.2, LineCap::Round, line_col);
                        y += spacing;
                    }
                    x += spacing;
                }
            }
            BackgroundTemplate::Cornell {
                summary_height,
                cue_width,
            } => {
                let mut y = 80.0;
                while y < ph - summary_height {
                    tpl_shape =
                        tpl_shape.line([*cue_width, y], [pw, y], 0.9, LineCap::Butt, line_col);
                    y += 28.0;
                }
                tpl_shape = tpl_shape
                    .line(
                        [*cue_width, 60.0],
                        [*cue_width, ph - summary_height],
                        1.4,
                        LineCap::Butt,
                        t.accent.alpha(0.4),
                    )
                    .line(
                        [0.0, ph - summary_height],
                        [pw, ph - summary_height],
                        1.4,
                        LineCap::Butt,
                        t.accent.alpha(0.4),
                    );
            }
            _ => {
                let mut y = 32.0;
                while y < ph {
                    tpl_shape = tpl_shape.line([0.0, y], [pw, y], 0.9, LineCap::Butt, line_col);
                    y += 32.0;
                }
            }
        }
        tpl_shape.view_box(pw, ph)
    }

    fn build_layer_shapes(&self, page: &mybrain_core::drawing::NotefulPage) -> (Shape, Shape) {
        let mut hl_shape = Shape::new();
        let mut ink_shape = Shape::new();
        for layer in &page.layers {
            if !layer.visible {
                continue;
            }
            for stroke in &layer.strokes {
                let smooth = smooth_stroke_points(&stroke.points);
                let base_c = self.rgba_to_rune(stroke.color, stroke.tool == StrokeToolKind::Pen);
                let c = base_c.alpha(base_c.a * layer.opacity);
                if stroke.tool == StrokeToolKind::Highlighter {
                    let pts: Vec<[f32; 2]> = smooth.iter().map(|p| [p.x, p.y]).collect();
                    if pts.len() >= 2 {
                        hl_shape = hl_shape.stroke(pts, stroke.base_width, c);
                    }
                } else if smooth.len() >= 2 {
                    for win in smooth.windows(2) {
                        let w = (stroke.base_width * (win[0].pressure + win[1].pressure) * 0.5)
                            .clamp(0.8, 36.0);
                        ink_shape = ink_shape.line(
                            [win[0].x, win[0].y],
                            [win[1].x, win[1].y],
                            w,
                            LineCap::Round,
                            c,
                        );
                    }
                } else if let Some(p) = smooth.first() {
                    ink_shape = ink_shape.line(
                        [p.x, p.y],
                        [p.x, p.y],
                        stroke.base_width,
                        LineCap::Round,
                        c,
                    );
                }
            }
            for sh in &layer.shapes {
                let c = self.rgba_to_rune(sh.stroke_color, true).alpha(layer.opacity);
                match &sh.kind {
                    ShapeKind::Line { from, to, .. } => {
                        ink_shape =
                            ink_shape.line(*from, *to, sh.stroke_width, LineCap::Round, c);
                    }
                    ShapeKind::Rectangle {
                        x,
                        y,
                        width,
                        height,
                        ..
                    } => {
                        let (x1, y1, x2, y2) = (*x, *y, x + width, y + height);
                        ink_shape = ink_shape.stroke(
                            vec![[x1, y1], [x2, y1], [x2, y2], [x1, y2], [x1, y1]],
                            sh.stroke_width,
                            c,
                        );
                    }
                    ShapeKind::Ellipse { cx, cy, rx, ry } => {
                        let pts: Vec<[f32; 2]> = (0..=32)
                            .map(|i| {
                                let a = (i as f32 / 32.0) * std::f32::consts::TAU;
                                [cx + rx * a.cos(), cy + ry * a.sin()]
                            })
                            .collect();
                        ink_shape = ink_shape.stroke(pts, sh.stroke_width, c);
                    }
                    ShapeKind::Polygon { points } => {
                        if points.len() >= 2 {
                            ink_shape = ink_shape.stroke(points.clone(), sh.stroke_width, c);
                        }
                    }
                }
            }
        }
        (hl_shape, ink_shape)
    }
}

fn handle_stage_drag(s: &mut AppShell, d: &mut Drag, tx: &mut Tx) {
    let btn = tx.button();
    let Some(m) = s.module_mut::<DrawingModule>() else {
        return;
    };
    let Some((pw, ph)) = m
        .doc
        .pages
        .get(m.active_page_idx)
        .map(|p| (p.width, p.height))
    else {
        return;
    };

    if btn == PointerButton::Middle || m.active_tool == ActiveTool::Hand {
        match d.phase {
            Phase::Down => m.pan_start = m.pan,
            Phase::Move | Phase::Up => {
                m.pan = [m.pan_start[0] + d.dx, m.pan_start[1] + d.dy];
            }
        }
        return;
    }

    let page_pt = m.to_page([d.x, d.y], pw, ph);
    let effective_tool = if btn == PointerButton::Secondary {
        ActiveTool::Eraser
    } else {
        m.active_tool
    };

    match effective_tool {
        ActiveTool::Pen | ActiveTool::Highlighter => match d.phase {
            Phase::Down => {
                m.push_undo();
                m.in_progress_stroke =
                    Some(vec![StrokePoint::new(page_pt[0], page_pt[1], 1.0, 0)]);
                m.last_stroke_move = Some(Instant::now());
            }
            Phase::Move => {
                let last_move = m.last_stroke_move;
                let pressure = m
                    .in_progress_stroke
                    .as_ref()
                    .and_then(|pts| pts.last())
                    .map(|last| {
                        let dt = last_move
                            .map(|i| i.elapsed().as_secs_f32().max(0.008))
                            .unwrap_or(0.016);
                        let dist =
                            ((page_pt[0] - last.x).powi(2) + (page_pt[1] - last.y).powi(2)).sqrt();
                        m.compute_pressure(dist / dt)
                    })
                    .unwrap_or(1.0);
                if let Some(ref mut pts) = m.in_progress_stroke {
                    pts.push(StrokePoint::new(page_pt[0], page_pt[1], pressure, 0));
                    m.last_stroke_move = Some(Instant::now());
                }
            }
            Phase::Up => {
                if let Some(pts) = m.in_progress_stroke.take() {
                    if pts.len() >= 2 {
                        let is_hl = effective_tool == ActiveTool::Highlighter;
                        let stroke = VectorStroke {
                            id: format!("s-{}", rand_id()),
                            tool: if is_hl {
                                StrokeToolKind::Highlighter
                            } else {
                                StrokeToolKind::Pen
                            },
                            pen_type: m.pen_type,
                            color: if is_hl {
                                m.highlighter_color
                            } else {
                                m.pen_color
                            },
                            base_width: if is_hl {
                                m.highlighter_width
                            } else {
                                m.pen_width
                            },
                            is_straight: false,
                            points: pts,
                        };
                        if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                            if let Some(layer) = p.active_layer_mut() {
                                layer.strokes.push(stroke);
                                m.dirty = true;
                            }
                        }
                    }
                }
            }
        },
        ActiveTool::Eraser => {
            if d.phase == Phase::Down {
                m.push_undo();
            }
            m.erase_at_point(page_pt);
        }
        ActiveTool::Laser => {
            m.laser_trail.push(LaserPoint {
                pos: page_pt,
                created: Instant::now(),
            });
        }
        ActiveTool::Shape => match d.phase {
            Phase::Down => {
                m.push_undo();
                m.shape_drag_start = Some(page_pt);
                m.shape_drag_end = Some(page_pt);
            }
            Phase::Move => m.shape_drag_end = Some(page_pt),
            Phase::Up => {
                if let (Some(a), Some(b)) = (m.shape_drag_start.take(), m.shape_drag_end.take()) {
                    let kind = match m.shape_kind {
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
                            corner_radius: 0.0,
                        },
                        ShapeToolKind::Ellipse => ShapeKind::Ellipse {
                            cx: (a[0] + b[0]) * 0.5,
                            cy: (a[1] + b[1]) * 0.5,
                            rx: (b[0] - a[0]).abs() * 0.5,
                            ry: (b[1] - a[1]).abs() * 0.5,
                        },
                    };
                    let sh = NotefulShape::new(kind, m.shape_color, m.shape_width);
                    if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                        if let Some(layer) = p.active_layer_mut() {
                            layer.shapes.push(sh);
                            m.dirty = true;
                        }
                    }
                }
            }
        },
        ActiveTool::Tape => match d.phase {
            Phase::Down => {
                m.push_undo();
                m.tape_drag_start = Some(page_pt);
                m.tape_drag_end = Some(page_pt);
            }
            Phase::Move => m.tape_drag_end = Some(page_pt),
            Phase::Up => {
                if let (Some(a), Some(b)) = (m.tape_drag_start.take(), m.tape_drag_end.take()) {
                    let x = a[0].min(b[0]);
                    let y = a[1].min(b[1]);
                    let w = (b[0] - a[0]).abs().max(48.0);
                    let h = (b[1] - a[1]).abs().max(m.tape_height);
                    let tape = NotefulTape {
                        id: format!("tp-{}", rand_id()),
                        x,
                        y,
                        width: w,
                        height: h,
                        color: m.tape_color,
                        revealed: false,
                        label: None,
                    };
                    if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                        if let Some(layer) = p.active_layer_mut() {
                            layer.tapes.push(tape);
                            m.dirty = true;
                        }
                    }
                }
            }
        },
        _ => {}
    }
}
