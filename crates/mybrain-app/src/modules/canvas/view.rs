//! Declarative Rune canvas whiteboard view.

use mybrain_core::canvas::CanvasNode;
use mybrain_core::events_bus::AppEvent;
use mybrain_core::note::NoteId;
use rune::{
    Cursor, Drag, El, Key, KeyEvent, LineCap, MagnifyEvent, Phase, Shape, TextStyle, WheelEvent,
    canvas, col, el, row, text,
};

use crate::modules::canvas::CanvasModule;
use crate::modules::canvas::state::{node_rect, set_node_pos};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl CanvasModule {
    pub(super) fn render_main(&self, _shell: &AppShell, t: &Tokens) -> El {
        let Some(ref doc) = self.doc else {
            return col()
                .w_full()
                .h_full()
                .center()
                .gap(12.0)
                .child(text("No Canvas Open").font(theme::ts_heading()).color(t.text_dim))
                .child(
                    theme::primary_button(t, "+ New Canvas").on_press(sdk::on_module_ctx::<Self>(
                        |m, ctx| {
                            let _ = m.create_canvas(None, "Untitled", ctx);
                        },
                    )),
                );
        };

        let step = (40.0 * self.zoom).max(16.0);
        let ox = (self.viewport[2] * 0.5 + self.pan[0] * self.zoom).rem_euclid(step);
        let oy = (self.viewport[3] * 0.5 + self.pan[1] * self.zoom).rem_euclid(step);
        let mut bg = Shape::new();
        let cols = (self.viewport[2] / step).ceil() as usize + 1;
        let rows = (self.viewport[3] / step).ceil() as usize + 1;
        for gx in 0..cols.min(80) {
            for gy in 0..rows.min(60) {
                let p = [ox + gx as f32 * step, oy + gy as f32 * step];
                bg = bg.line(p, p, 2.0, LineCap::Round, t.text_faint.alpha(0.24));
            }
        }
        for edge in &doc.edges {
            let (Some(from), Some(to)) = (
                doc.nodes.iter().find(|n| n.id() == edge.from_node),
                doc.nodes.iter().find(|n| n.id() == edge.to_node),
            ) else {
                continue;
            };
            let (fx, fy, fw, fh) = node_rect(from);
            let (tx, ty, tw, th) = node_rect(to);
            let a = self.world_to_screen(fx + fw * 0.5, fy + fh * 0.5);
            let b = self.world_to_screen(tx + tw * 0.5, ty + th * 0.5);
            bg = bg.line(
                a,
                b,
                2.0 * self.zoom.clamp(0.6, 1.4),
                LineCap::Round,
                t.accent_text.alpha(0.75),
            );
        }

        let mut layer = el()
            .key("canvas-stage")
            .w_full()
            .h_full()
            .clip_soft(0.0)
            .fill(t.canvas)
            .child(canvas(bg).w_full().h_full());

        for node in &doc.nodes {
            let (nx, ny, nw, nh) = node_rect(node);
            let [sx, sy] = self.world_to_screen(nx, ny);
            let w = nw * self.zoom;
            let h = nh * self.zoom;
            let is_sel = self.selected_node.as_deref() == Some(node.id());
            let nid = node.id().to_string();
            let nid_drag = nid.clone();

            let card_body = match node {
                CanvasNode::Text { text: txt, .. } => text(txt.clone())
                    .font(TextStyle::new((13.0 * self.zoom).clamp(9.0, 20.0), 400.0))
                    .color(t.text)
                    .wrap(),
                CanvasNode::File { file, .. } => {
                    let fname = file.clone();
                    col()
                        .gap(6.0)
                        .child(theme::pill(t, "NOTE", t.accent_soft, t.accent_text))
                        .child(
                            text(file.clone())
                                .font(theme::ts_body_bold())
                                .color(t.text)
                                .wrap(),
                        )
                        .child(
                            theme::ghost_button(t, "Open ↗", t.accent_text).on_press(
                                move |s: &mut AppShell| {
                                    if let Ok(id) = NoteId::new(fname.trim_end_matches(".md")) {
                                        s.event_bus.emit(AppEvent::RequestOpenNote(id));
                                        s.process_events();
                                    }
                                },
                            ),
                        )
                }
                CanvasNode::Link { url, .. } => text(url.clone())
                    .font(theme::ts_small())
                    .color(t.accent_text)
                    .wrap(),
                CanvasNode::Group { label, .. } => {
                    text(label.clone().unwrap_or_else(|| "Group".into()))
                        .font(theme::ts_caption())
                        .color(t.text_faint)
                }
            };

            layer = layer.child(
                col()
                    .key(format!("cn-{}", node.id()))
                    .absolute(sx, sy)
                    .size(w, h)
                    .padding(12.0)
                    .radius(t.radius)
                    .fill(t.card)
                    .border(
                        if is_sel { 2.0 } else { 1.0 },
                        if is_sel { t.accent } else { t.card_border },
                    )
                    .cursor(Cursor::Pointer)
                    .child(card_body)
                    .on_press(sdk::on_module::<Self>(move |m| {
                        m.selected_node = Some(nid.clone());
                    }))
                    .on_drag(move |s: &mut AppShell, d: &mut Drag, _| match d.phase {
                        Phase::Down => {
                            if let Some(m) = s.module_mut::<Self>() {
                                m.selected_node = Some(nid_drag.clone());
                                if let Some(ref doc) = m.doc {
                                    if let Some(n) = doc.nodes.iter().find(|n| n.id() == nid_drag) {
                                        let (x, y, _, _) = node_rect(n);
                                        m.drag_node_start = [x, y];
                                        m.dragging_node = Some(nid_drag.clone());
                                    }
                                }
                            }
                        }
                        Phase::Move => {
                            if let Some(m) = s.module_mut::<Self>() {
                                let [sx, sy] = m.drag_node_start;
                                let mut nx = sx + d.dx / m.zoom;
                                let mut ny = sy + d.dy / m.zoom;
                                if m.snap_to_grid {
                                    nx = (nx / 20.0).round() * 20.0;
                                    ny = (ny / 20.0).round() * 20.0;
                                }
                                if let Some(ref mut doc) = m.doc {
                                    if let Some(n) =
                                        doc.nodes.iter_mut().find(|n| n.id() == nid_drag)
                                    {
                                        set_node_pos(n, nx, ny);
                                        m.dirty = true;
                                    }
                                }
                            }
                        }
                        Phase::Up => {
                            s.with_module_mut::<Self, _>(|m, ctx| {
                                m.dragging_node = None;
                                m.save_canvas(ctx);
                            });
                        }
                    }),
            );
        }

        let toolbar = row()
            .absolute(16.0, 14.0)
            .px(10.0)
            .h(34.0)
            .gap(6.0)
            .center_y()
            .radius(t.radius)
            .fill(t.card.alpha(0.95))
            .border(1.0, t.card_border)
            .child(
                theme::secondary_button(t, "+ Text Card")
                    .h(24.0)
                    .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                        if let Some(ref mut doc) = m.doc {
                            let px = -m.pan[0];
                            let py = -m.pan[1];
                            doc.add_text_node("New idea…", px - 100.0, py - 50.0, 220.0, 120.0);
                            m.dirty = true;
                        }
                        m.save_canvas(ctx);
                    })),
            )
            .child(
                theme::secondary_button(t, "+ Note Card")
                    .h(24.0)
                    .on_press(sdk::on_module::<Self>(|m| {
                        m.note_picker_open = true;
                        m.note_picker_query.focused = true;
                    })),
            )
            .child(
                text(format!("{:.0}%", self.zoom * 100.0))
                    .font(theme::ts_mono(11.0))
                    .color(t.text_dim),
            )
            .child(
                theme::ghost_button(t, "Reset", t.text_dim).on_press(sdk::on_module::<Self>(|m| {
                    m.pan = [0.0, 0.0];
                    m.zoom = 1.0;
                })),
            );

        layer
            .on_drawn_layout(|s: &mut AppShell, rect| {
                if let Some(m) = s.module_mut::<Self>() {
                    m.viewport = rect;
                }
            })
            .on_wheel(|s: &mut AppShell, ev: WheelEvent, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    let factor = if ev.dy < 0.0 { 1.1 } else { 1.0 / 1.1 };
                    m.zoom = (m.zoom * factor).clamp(0.2, 3.0);
                }
                true
            })
            .on_magnify(|s: &mut AppShell, ev: MagnifyEvent, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    m.zoom = (m.zoom * (1.0 + ev.delta)).clamp(0.2, 3.0);
                }
                true
            })
            .on_key(|s: &mut AppShell, ev: &KeyEvent, _| {
                if matches!(ev.key, Key::Delete | Key::Backspace) {
                    let deleted = s.with_module_mut::<Self, _>(|m, ctx| {
                        if let Some(sel) = m.selected_node.take() {
                            if let Some(ref mut doc) = m.doc {
                                doc.remove_node(&sel);
                                m.dirty = true;
                            }
                            m.save_canvas(ctx);
                            true
                        } else {
                            false
                        }
                    });
                    return deleted.unwrap_or(false);
                }
                false
            })
            .on_drag(|s: &mut AppShell, d: &mut Drag, _| {
                if let Some(m) = s.module_mut::<Self>() {
                    match d.phase {
                        Phase::Down => m.pan_start = m.pan,
                        Phase::Move | Phase::Up => {
                            m.pan = [
                                m.pan_start[0] + d.dx / m.zoom,
                                m.pan_start[1] + d.dy / m.zoom,
                            ];
                        }
                    }
                }
            })
            .child(toolbar)
    }
}
