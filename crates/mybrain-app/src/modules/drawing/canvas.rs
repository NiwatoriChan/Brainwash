//! Vector stage rendering, floating navigation/zoom HUD, and pointer/stylus/wheel interactions.

use std::time::Instant;

use mybrain_core::drawing::{
    NotefulShape, NotefulTape, NotefulTextBox, RgbaColor, StrokePoint, StrokeToolKind,
    VectorStroke, recognize_stroke_shape,
};
use rune::{
    Cursor, Drag, El, MagnifyEvent, Phase, PointerButton, PointerEvent, TextEdit, TextStyle, Tx,
    WheelEvent, canvas, col, el, icon, row, text, text_input,
};

use crate::modules::drawing::icons;
use crate::modules::drawing::pdf::inspect_pdf_file;
use crate::modules::drawing::state::{ActiveTool, DrawingModule, LaserPoint, StylusButtonAction};
use crate::modules::drawing::stroke::rand_id;
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let toolbar = self.view_toolbar(shell, t);
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return col()
                .w_full()
                .h_full()
                .child(toolbar)
                .child(col().w_full().grow(1.0).center().gap(10.0).child(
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
        let (hl_shape, ink_shape) = self.build_layer_shapes(page, pw, ph, t);

        let mut page_el = el()
            .key("drawing-page")
            .absolute(orig[0], orig[1])
            .size(sw, sh)
            .radius(3.0)
            .fill(self.paper_fill(page.paper_color))
            .border(1.0, t.card_border)
            .shadow(10.0, 28.0, t.shadow)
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

        // Interactive Study Tapes
        for layer in &page.layers {
            if !layer.visible {
                continue;
            }
            let op = layer.opacity.clamp(0.1, 1.0);
            for tape in &layer.tapes {
                let tx = tape.x * self.zoom;
                let ty = tape.y * self.zoom;
                let tw = tape.width * self.zoom;
                let th = tape.height * self.zoom;
                let tid = tape.id.clone();
                let tc = self.rgba_to_rune(tape.color, false);
                let fill_alpha = if tape.revealed { 0.16 * op } else { 0.96 * op };
                let border_alpha = if tape.revealed { 0.72 * op } else { 0.95 * op };

                let mut tape_el = el()
                    .key(format!("tape-{}", tape.id))
                    .absolute(tx, ty)
                    .size(tw, th)
                    .radius(4.0)
                    .fill(tc.alpha(fill_alpha))
                    .border(1.5, tc.alpha(border_alpha))
                    .center()
                    .cursor(Cursor::Pointer)
                    .help(if tape.revealed {
                        "Click to conceal answer"
                    } else {
                        "Click to reveal answer"
                    });

                if !tape.revealed && tw > 34.0 && th > 16.0 {
                    let caption = tape.label.as_deref().unwrap_or("TAP");
                    tape_el = tape_el.child(
                        text(caption.to_string())
                            .font(TextStyle::new((10.5 * self.zoom).clamp(8.0, 14.0), 700.0))
                            .color(theme::rgba(20, 20, 24, 155)),
                    );
                }

                page_el = page_el.child(tape_el.on_press(sdk::on_module::<Self>(move |m| {
                    if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                        for l in &mut p.layers {
                            if let Some(tp) = l.tapes.iter_mut().find(|x| x.id == tid) {
                                tp.toggle();
                                m.dirty = true;
                                break;
                            }
                        }
                    }
                })));
            }

            // Freeform Text Boxes
            for tb in &layer.text_boxes {
                let is_editing = self.editing_text_id.as_deref() == Some(tb.id.as_str());
                let bx = tb.x * self.zoom;
                let by = tb.y * self.zoom;
                let bw = (tb.width * self.zoom).max(80.0);
                let bh = (tb.height * self.zoom).max(32.0);
                let fs = (tb.font_size * self.zoom).clamp(9.0, 42.0);
                let text_col = self.rgba_to_rune(tb.text_color, true).alpha(op);
                let bg = tb
                    .bg_color
                    .map(|c| self.rgba_to_rune(c, false).alpha(op))
                    .unwrap_or(if is_editing {
                        t.card.alpha(0.92)
                    } else {
                        rune::Color::TRANSPARENT
                    });
                let tb_id = tb.id.clone();

                let mut box_el = el()
                    .key(format!("tb-{}", tb.id))
                    .absolute(bx, by)
                    .min_w(bw)
                    .min_h(bh)
                    .padding(6.0 * self.zoom.clamp(0.7, 1.4))
                    .radius(4.0)
                    .fill(bg)
                    .border(
                        if is_editing || tb.has_border { 1.25 } else { 0.0 },
                        if is_editing { t.accent } else { t.card_border },
                    );

                if is_editing {
                    box_el = box_el.child(
                        text_input(&self.text_editor, TextStyle::new(fs, 400.0))
                            .key("drawing-active-text-input")
                            .return_inserts_newline(true)
                            .w(bw - 12.0)
                            .min_h(bh - 12.0)
                            .color(text_col)
                            .placeholder("Type note…", t.text_faint)
                            .label("Canvas text box")
                            .on_edit_opt(sdk::bind_text_edit::<Self>(|m| &mut m.text_editor)),
                    );
                } else {
                    box_el = box_el
                        .cursor(Cursor::Text)
                        .child(
                            text(tb.text.clone())
                                .font(TextStyle::new(fs, 400.0))
                                .color(text_col)
                                .wrap(),
                        )
                        .on_press(sdk::on_module::<Self>(move |m| {
                            if m.active_tool == ActiveTool::Text {
                                m.commit_active_text_box();
                                if let Some(p) = m.doc.pages.get(m.active_page_idx) {
                                    for l in &p.layers {
                                        if let Some(found) = l.text_boxes.iter().find(|x| x.id == tb_id)
                                        {
                                            m.editing_text_id = Some(found.id.clone());
                                            m.text_editor = TextEdit::new(found.text.clone());
                                            m.text_editor.focused = true;
                                            break;
                                        }
                                    }
                                }
                            }
                        }));
                }

                page_el = page_el.child(box_el);
            }
        }

        // Subtle bookmark badge on top-right corner of the page sheet
        if page.bookmarked {
            page_el = page_el.child(
                el().absolute((sw - 26.0).max(4.0), 6.0)
                    .child(icon(&icons::ICON_BOOKMARK_FILL, 16.0).color(t.warning)),
            );
        }

        let stage_cursor = match self.active_tool {
            ActiveTool::Hand => Cursor::Grab,
            ActiveTool::Text => Cursor::Text,
            _ => Cursor::Crosshair,
        };

        let hud = self.view_floating_hud(shell, t);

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
            .child(hud)
            .on_drawn_layout(|s: &mut AppShell, rect| {
                if let Some(m) = s.module_mut::<Self>() {
                    m.viewport = rect;
                    if !m.has_fitted_initial && rect[2] > 100.0 && rect[3] > 100.0 {
                        m.fit_page();
                    }
                }
            })
            .on_pointer_move_local(|s: &mut AppShell, ev: PointerEvent, tx: &mut Tx| {
                if let Some(m) = s.module_mut::<Self>() {
                    if m.active_tool == ActiveTool::Eraser {
                        if let Some((pw, ph)) = m
                            .doc
                            .pages
                            .get(m.active_page_idx)
                            .map(|p| (p.width, p.height))
                        {
                            m.cursor_page_pt = Some(m.to_page([ev.x, ev.y], pw, ph));
                        }
                    } else if m.cursor_page_pt.is_some() {
                        m.cursor_page_pt = None;
                    } else {
                        tx.live_only();
                    }
                }
            })
            .on_wheel(|s: &mut AppShell, ev: WheelEvent, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    if ev.mods.cmd {
                        let factor = if ev.dy < 0.0 { 1.12 } else { 1.0 / 1.12 };
                        m.zoom_by_at(factor, [ev.x, ev.y]);
                    } else {
                        m.pan[0] -= ev.dx;
                        m.pan[1] -= ev.dy;
                    }
                }
                true
            })
            .on_magnify(|s: &mut AppShell, ev: MagnifyEvent, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    let cx = m.viewport[2] * 0.5;
                    let cy = m.viewport[3] * 0.5;
                    m.zoom_by_at(1.0 + ev.delta, [cx, cy]);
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

        let mut body = row().w_full().grow(1.0).min_h(0.0);
        if self.show_pages_drawer {
            body = body.child(self.view_pages_drawer(t));
        }
        body = body.child(stage);
        if self.show_layers_drawer {
            body = body.child(self.view_layers_drawer(t));
        }

        col().w_full().h_full().min_h(0.0).child(toolbar).child(body)
    }

    fn view_floating_hud(&self, shell: &AppShell, t: &Tokens) -> El {
        let compact = shell.is_compact_layout();
        let page_total = self.doc.pages.len().max(1);
        let page_cur = self.active_page_idx + 1;
        let is_bookmarked = self
            .doc
            .pages
            .get(self.active_page_idx)
            .is_some_and(|p| p.bookmarked);
        let zoom_pct = (self.zoom * 100.0).round() as i32;
        let h = if compact { 34.0 } else { 30.0 };
        let btn = if compact { 30.0 } else { 26.0 };

        let pill = row()
            .key("drawing-floating-hud")
            .h(h)
            .px(6.0)
            .gap(2.0)
            .center_y()
            .radius(h * 0.5)
            .fill(t.card.alpha(0.95))
            .border(1.0, t.card_border)
            .shadow(6.0, 18.0, t.shadow)
            .child(
                theme::icon_button(t, &theme::ICON_ARROW_LEFT, 13.0, btn, t.text_dim, "Previous page")
                    .on_press(sdk::on_module::<Self>(|m| {
                        m.go_to_page(m.active_page_idx.saturating_sub(1));
                    })),
            )
            .child(
                text(format!("{page_cur}/{page_total}"))
                    .font(theme::ts_mono(11.5))
                    .color(t.text)
                    .px(4.0),
            )
            .child(
                theme::icon_button(t, &theme::ICON_ARROW_RIGHT, 13.0, btn, t.text_dim, "Next page")
                    .on_press(sdk::on_module::<Self>(|m| {
                        m.go_to_page(m.active_page_idx + 1);
                    })),
            )
            .child(
                theme::icon_button(
                    t,
                    if is_bookmarked {
                        &icons::ICON_BOOKMARK_FILL
                    } else {
                        &icons::ICON_BOOKMARK
                    },
                    13.0,
                    btn,
                    if is_bookmarked { t.warning } else { t.text_dim },
                    "Toggle bookmark",
                )
                .on_press(sdk::on_module::<Self>(|m| {
                    if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                        p.bookmarked = !p.bookmarked;
                        m.dirty = true;
                    }
                })),
            )
            .child(el().w(1.0).h(16.0).mx(3.0).fill(t.separator))
            .child(
                theme::icon_button(t, &icons::ICON_MINUS, 13.0, btn, t.text_dim, "Zoom out")
                    .on_press(sdk::on_module::<Self>(|m| {
                        let c = [m.viewport[2] * 0.5, m.viewport[3] * 0.5];
                        m.zoom_by_at(1.0 / 1.15, c);
                    })),
            )
            .child(
                text(format!("{zoom_pct}%"))
                    .font(theme::ts_mono(11.0))
                    .color(t.text_dim)
                    .px(2.0),
            )
            .child(
                theme::icon_button(t, &theme::ICON_PLUS, 13.0, btn, t.text_dim, "Zoom in")
                    .on_press(sdk::on_module::<Self>(|m| {
                        let c = [m.viewport[2] * 0.5, m.viewport[3] * 0.5];
                        m.zoom_by_at(1.15, c);
                    })),
            )
            .child(
                theme::icon_button(t, &icons::ICON_FIT, 13.0, btn, t.text_dim, "Fit page (Ctrl+0)")
                    .on_press(sdk::on_module::<Self>(|m| m.fit_page())),
            )
            .child(el().w(1.0).h(16.0).mx(3.0).fill(t.separator))
            .child(
                theme::icon_button(t, &theme::ICON_PLUS, 13.0, btn, t.accent_text, "Add page")
                    .key("drawing-add-page-btn")
                    .on_press(sdk::on_module::<Self>(|m| m.add_page_like_current())),
            );

        row()
            .pin(None, None, Some(12.0), Some(12.0))
            .justify_center()
            .child(pill)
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

    if d.cancelled() {
        m.in_progress_stroke = None;
        m.shape_drag_start = None;
        m.shape_drag_end = None;
        m.tape_drag_start = None;
        m.tape_drag_end = None;
        m.lasso_polygon.clear();
        m.selection.drag_last = None;
        m.transient_tool_override = None;
        return;
    }

    let page_pt = m.to_page([d.x, d.y], pw, ph);
    let metrics = d.telemetry.metrics;
    let stylus_eraser = metrics.is_some_and(|mt| mt.eraser);
    let stylus_barrel = metrics.is_some_and(|mt| mt.barrel);

    if d.phase == Phase::Down {
        let ov = if btn == PointerButton::Secondary || stylus_eraser {
            Some(ActiveTool::Eraser)
        } else if stylus_barrel {
            Some(match m.stylus_barrel_action {
                StylusButtonAction::QuickEraser => ActiveTool::Eraser,
                StylusButtonAction::QuickLasso => ActiveTool::Lasso,
            })
        } else {
            None
        };
        m.transient_tool_override = ov;
    }
    let effective_tool = m.transient_tool_override.unwrap_or(m.active_tool);

    if m.active_layer_is_locked()
        && !matches!(effective_tool, ActiveTool::Laser | ActiveTool::Hand)
    {
        if d.phase == Phase::Up {
            m.transient_tool_override = None;
        }
        return;
    }

    match effective_tool {
        ActiveTool::Pen | ActiveTool::Highlighter => {
            let is_hl = effective_tool == ActiveTool::Highlighter;
            match d.phase {
                Phase::Down => {
                    m.commit_active_text_box();
                    m.push_undo();
                    let p0 = metrics.and_then(|mt| mt.pressure).unwrap_or(1.0);
                    m.in_progress_stroke =
                        Some(vec![StrokePoint::new(page_pt[0], page_pt[1], p0, 0)]);
                    let now = Instant::now();
                    m.last_stroke_move = Some(now);
                    m.stroke_started_at = Some(now);
                    m.last_pointer_moved_at = Some(now);
                }
                Phase::Move => {
                    let last_move = m.last_stroke_move;
                    let moved_far = m
                        .in_progress_stroke
                        .as_ref()
                        .and_then(|pts| pts.last())
                        .is_some_and(|last| {
                            ((page_pt[0] - last.x).powi(2) + (page_pt[1] - last.y).powi(2)).sqrt()
                                > 5.0
                        });
                    let pressure = metrics
                        .and_then(|mt| mt.pressure)
                        .map(|hw| (0.28 + hw * 1.15).clamp(0.25, 1.6))
                        .unwrap_or_else(|| {
                            m.in_progress_stroke
                                .as_ref()
                                .and_then(|pts| pts.last())
                                .map(|last| {
                                    let dt = last_move
                                        .map(|i| i.elapsed().as_secs_f32().max(0.008))
                                        .unwrap_or(0.016);
                                    let dist = ((page_pt[0] - last.x).powi(2)
                                        + (page_pt[1] - last.y).powi(2))
                                    .sqrt();
                                    m.compute_pressure(dist / dt)
                                })
                                .unwrap_or(1.0)
                        });
                    let elapsed_ms = m
                        .stroke_started_at
                        .map(|t0| t0.elapsed().as_millis() as u64)
                        .unwrap_or(0);
                    if let Some(ref mut pts) = m.in_progress_stroke {
                        if is_hl && m.highlighter_straight {
                            let start = pts[0];
                            pts.clear();
                            pts.push(start);
                            pts.push(StrokePoint::new(page_pt[0], page_pt[1], 1.0, elapsed_ms));
                        } else {
                            pts.push(StrokePoint::new(page_pt[0], page_pt[1], pressure, elapsed_ms));
                        }
                        let now = Instant::now();
                        m.last_stroke_move = Some(now);
                        if moved_far {
                            m.last_pointer_moved_at = Some(now);
                        }
                    }
                }
                Phase::Up => {
                    let held_still = m
                        .last_pointer_moved_at
                        .is_some_and(|i| i.elapsed().as_millis() >= 280);
                    if let Some(pts) = m.in_progress_stroke.take() {
                        if pts.len() >= 2 {
                            // Draw-and-hold auto-shape snap (Noteful/GoodNotes/Procreate feel)
                            if !is_hl && m.pen_auto_shape && held_still {
                                if let Some(snapped) = recognize_stroke_shape(
                                    &pts,
                                    m.pen_color,
                                    m.pen_width,
                                ) {
                                    if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                        if let Some(layer) = p.active_layer_mut() {
                                            layer.shapes.push(snapped);
                                            m.dirty = true;
                                        }
                                    }
                                    m.transient_tool_override = None;
                                    return;
                                }
                            }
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
                                is_straight: is_hl && m.highlighter_straight,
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
            }
        }
        ActiveTool::Eraser => {
            m.cursor_page_pt = Some(page_pt);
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
                m.commit_active_text_box();
                m.push_undo();
                m.shape_drag_start = Some(page_pt);
                m.shape_drag_end = Some(page_pt);
                m.shape_drag_constrain = d.press_mods.shift;
            }
            Phase::Move => {
                m.shape_drag_end = Some(page_pt);
                m.shape_drag_constrain = d.press_mods.shift;
            }
            Phase::Up => {
                if let (Some(a), Some(b)) = (m.shape_drag_start.take(), m.shape_drag_end.take()) {
                    let dist = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                    if dist >= 4.0 {
                        let kind = m.build_shape_kind(a, b, m.shape_drag_constrain);
                        let mut sh = NotefulShape::new(kind, m.shape_color, m.shape_width);
                        if m.shape_filled {
                            sh.fill_color = Some(RgbaColor::new(
                                m.shape_color.r,
                                m.shape_color.g,
                                m.shape_color.b,
                                56,
                            ));
                        }
                        if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                            if let Some(layer) = p.active_layer_mut() {
                                layer.shapes.push(sh);
                                m.dirty = true;
                            }
                        }
                    }
                }
                m.shape_drag_constrain = false;
            }
        },
        ActiveTool::Tape => match d.phase {
            Phase::Down => {
                m.commit_active_text_box();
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
        ActiveTool::Lasso => match d.phase {
            Phase::Down => {
                if m.selection.contains_point(page_pt, 10.0) {
                    m.push_undo();
                    m.selection.drag_last = Some(page_pt);
                } else {
                    m.selection.clear();
                    m.lasso_polygon.clear();
                    m.lasso_polygon.push(page_pt);
                }
            }
            Phase::Move => {
                if let Some(last) = m.selection.drag_last {
                    let dx = page_pt[0] - last[0];
                    let dy = page_pt[1] - last[1];
                    m.translate_selection(dx, dy);
                    m.selection.drag_last = Some(page_pt);
                } else if !m.lasso_polygon.is_empty() {
                    m.lasso_polygon.push(page_pt);
                }
            }
            Phase::Up => {
                if m.selection.drag_last.take().is_some() {
                    // Move completed
                } else if m.lasso_polygon.len() >= 3 {
                    let poly = std::mem::take(&mut m.lasso_polygon);
                    m.select_in_lasso(&poly);
                } else {
                    m.lasso_polygon.clear();
                }
            }
        },
        ActiveTool::Text => {
            if d.phase == Phase::Up && (d.dx * d.dx + d.dy * d.dy).sqrt() < 8.0 {
                m.commit_active_text_box();
                m.push_undo();
                let mut tb = NotefulTextBox::new(page_pt[0], page_pt[1], "");
                tb.font_size = m.text_font_size;
                tb.text_color = m.text_color;
                tb.id = format!("tb-{}", rand_id());
                let tid = tb.id.clone();
                if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                    if let Some(layer) = p.active_layer_mut() {
                        layer.text_boxes.push(tb);
                        m.editing_text_id = Some(tid);
                        m.text_editor = TextEdit::new("");
                        m.text_editor.focused = true;
                        m.dirty = true;
                    }
                }
            }
        }
        ActiveTool::Hand => {}
    }

    if d.phase == Phase::Up {
        m.transient_tool_override = None;
    }
}
