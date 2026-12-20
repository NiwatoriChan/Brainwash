//! GPU-batched Rune canvas view and interactions for the Knowledge Graph module.

use std::collections::HashSet;

use mybrain_core::events_bus::AppEvent;
use rune::{
    Color, Cursor, Drag, El, LineCap, MagnifyEvent, Phase, Shape, TextStyle, WheelEvent, canvas,
    el, row, text,
};

use crate::modules::graph::state::{CLICK_SLOP_PX, GraphModule};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl GraphModule {
    pub(super) fn render_main(&self, shell: &AppShell, t: &Tokens) -> El {
        let visible_set = self.visible_set(shell.active_note.as_ref());
        let active_idx = shell
            .active_note
            .as_ref()
            .and_then(|id| self.id_to_idx.get(id).copied());
        let hovered_idx = self.hovered_node.filter(|&i| i < self.nodes.len());

        let mut hovered_neighbors: HashSet<usize> = HashSet::new();
        if let Some(h) = hovered_idx {
            hovered_neighbors.insert(h);
            for e in &self.edges {
                if e.src == h {
                    hovered_neighbors.insert(e.dst);
                } else if e.dst == h {
                    hovered_neighbors.insert(e.src);
                }
            }
        }

        let vw = self.viewport[2];
        let vh = self.viewport[3];
        let margin = 48.0;
        let zoomed_out = self.zoom < 0.50;
        let min_edge_len_sq = if zoomed_out { 25.0 } else { 4.0 };

        let mut shape = Shape::with_capacity(self.edges.len() + self.nodes.len() * 2);

        let mut highlighted_edges: Vec<([f32; 2], [f32; 2], u32)> = Vec::new();
        let dim_edge_alpha = if hovered_idx.is_some() {
            0.09
        } else if self.edges.len() > 800 || zoomed_out {
            0.16
        } else if self.edges.len() > 250 {
            0.24
        } else {
            0.35
        };
        let dim_edge_col = t.text_faint.alpha(dim_edge_alpha);

        for edge in &self.edges {
            if let Some(ref vis) = visible_set {
                if !vis.contains(&edge.src) || !vis.contains(&edge.dst) {
                    continue;
                }
            }
            let a = self.world_to_screen(self.nodes[edge.src].pos);
            let b = self.world_to_screen(self.nodes[edge.dst].pos);

            if (a[0] < -margin && b[0] < -margin)
                || (a[0] > vw + margin && b[0] > vw + margin)
                || (a[1] < -margin && b[1] < -margin)
                || (a[1] > vh + margin && b[1] > vh + margin)
            {
                continue;
            }

            let is_hl = hovered_idx.is_some_and(|h| h == edge.src || h == edge.dst);
            if is_hl {
                highlighted_edges.push((a, b, edge.weight));
            } else {
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                if dx * dx + dy * dy < min_edge_len_sq {
                    continue;
                }
                let w = if zoomed_out {
                    0.9
                } else if edge.weight > 1 {
                    1.5
                } else {
                    1.1
                };
                shape = shape.segment(a, b, w, LineCap::Round, dim_edge_col);
            }
        }

        if !highlighted_edges.is_empty() {
            let hl_edge_col = t.accent.alpha(0.85);
            for (a, b, weight) in highlighted_edges {
                let w = if weight > 1 { 2.4 } else { 1.9 };
                shape = shape.segment(a, b, w, LineCap::Round, hl_edge_col);
            }
        }

        let mut onscreen_nodes: Vec<(usize, [f32; 2], f32)> = Vec::new();
        let mut top_nodes: Vec<(usize, [f32; 2], f32)> = Vec::new();

        for (i, node) in self.nodes.iter().enumerate() {
            if let Some(ref vis) = visible_set {
                if !vis.contains(&i) {
                    continue;
                }
            }
            let p = self.world_to_screen(node.pos);
            let r = self.screen_radius(node);
            if p[0] + r < -margin
                || p[0] - r > vw + margin
                || p[1] + r < -margin
                || p[1] - r > vh + margin
            {
                continue;
            }

            let is_top = active_idx == Some(i)
                || hovered_idx == Some(i)
                || self.dragged_node == Some(i)
                || hovered_neighbors.contains(&i);
            if is_top {
                top_nodes.push((i, p, r));
            } else {
                onscreen_nodes.push((i, p, r));
            }
        }

        let draw_node = |mut sh: Shape, idx: usize, p: [f32; 2], r: f32| -> Shape {
            let node = &self.nodes[idx];
            let is_active = active_idx == Some(idx);
            let is_hovered = hovered_idx == Some(idx) || self.dragged_node == Some(idx);
            let is_neighbor = hovered_idx.is_some() && hovered_neighbors.contains(&idx);
            let dimmed = hovered_idx.is_some() && !is_hovered && !is_neighbor && !is_active;

            let base_fill = if is_active || is_hovered {
                t.accent
            } else {
                shell.get_note_color(&node.id).unwrap_or({
                    if node.degree >= 5 {
                        t.accent_text
                    } else if node.degree >= 1 {
                        t.text_dim
                    } else {
                        t.text_faint
                    }
                })
            };
            let fill = if dimmed { base_fill.alpha(0.28) } else { base_fill };

            if is_active || is_hovered || r >= 4.5 {
                let border_w = if is_active || is_hovered { 2.0 } else { 1.0 };
                let border_col = if is_active || is_hovered {
                    Color::WHITE
                } else if dimmed {
                    t.canvas.alpha(0.4)
                } else {
                    t.canvas
                };
                let br = r + border_w;
                sh = sh.rounded_rect([p[0] - br, p[1] - br, br * 2.0, br * 2.0], br, border_col);
            }
            sh = sh.rounded_rect([p[0] - r, p[1] - r, r * 2.0, r * 2.0], r, fill);
            sh
        };

        for &(i, p, r) in &onscreen_nodes {
            shape = draw_node(shape, i, p, r);
        }
        for &(i, p, r) in &top_nodes {
            shape = draw_node(shape, i, p, r);
        }

        let canvas_cursor = if self.dragged_node.is_some() {
            Cursor::Grabbing
        } else if hovered_idx.is_some() {
            Cursor::Pointer
        } else {
            Cursor::Grab
        };

        let mut layer = el()
            .key("graph-canvas")
            .w_full()
            .h_full()
            .clip_soft(0.0)
            .fill(t.canvas)
            .cursor(canvas_cursor)
            .child(canvas(shape).w_full().h_full());

        let max_hover_els = if self.zoom < 0.35 {
            32
        } else if self.zoom < 0.60 {
            64
        } else {
            120
        };
        let mut interactive: Vec<(usize, [f32; 2], f32)> =
            Vec::with_capacity((onscreen_nodes.len() + top_nodes.len()).min(max_hover_els + 16));
        interactive.extend_from_slice(&top_nodes);
        if interactive.len() < max_hover_els {
            if onscreen_nodes.len() + interactive.len() <= max_hover_els {
                interactive.extend_from_slice(&onscreen_nodes);
            } else {
                let mut rest = onscreen_nodes.clone();
                rest.sort_by(|a, b| {
                    self.nodes[b.0]
                        .degree
                        .cmp(&self.nodes[a.0].degree)
                        .then_with(|| a.0.cmp(&b.0))
                });
                let take = max_hover_els - interactive.len();
                interactive.extend(rest.into_iter().take(take));
            }
        }

        for &(idx, p, r) in &interactive {
            let hit_r = (r + 4.0).max(7.0);
            layer = layer.child(
                el().key(format!("gh-{}", self.nodes[idx].id.as_str()))
                    .absolute(p[0] - hit_r, p[1] - hit_r)
                    .size(hit_r * 2.0, hit_r * 2.0)
                    .radius(hit_r)
                    .cursor(Cursor::Pointer)
                    .on_hover_change(move |s: &mut AppShell, inside, _| {
                        if let Some(g) = s.module_mut::<Self>() {
                            if inside {
                                g.hovered_node = Some(idx);
                            } else if g.hovered_node == Some(idx) {
                                g.hovered_node = None;
                            }
                        }
                    }),
            );
        }

        let max_labels = if self.zoom >= 1.25 {
            90
        } else if self.zoom >= 0.75 {
            50
        } else if self.zoom >= 0.45 {
            24
        } else {
            12
        };
        let mut label_candidates: Vec<(usize, [f32; 2], f32, u8)> = Vec::new();
        for &(idx, p, r) in top_nodes.iter().chain(onscreen_nodes.iter()) {
            let is_active = active_idx == Some(idx);
            let is_hovered = hovered_idx == Some(idx) || self.dragged_node == Some(idx);
            let is_neighbor = hovered_idx.is_some() && hovered_neighbors.contains(&idx);
            let deg = self.nodes[idx].degree;
            let show = is_active
                || is_hovered
                || is_neighbor
                || (self.zoom >= 1.25)
                || (self.zoom >= 0.70 && (self.nodes.len() <= 80 || deg >= 2))
                || (self.zoom >= 0.40 && deg >= 4)
                || deg >= 8;
            if show {
                let prio = if is_hovered {
                    0
                } else if is_active {
                    1
                } else if is_neighbor {
                    2
                } else {
                    3
                };
                label_candidates.push((idx, p, r, prio));
            }
        }
        label_candidates.sort_by(|a, b| {
            a.3.cmp(&b.3)
                .then_with(|| self.nodes[b.0].degree.cmp(&self.nodes[a.0].degree))
                .then_with(|| a.0.cmp(&b.0))
        });
        label_candidates.truncate(max_labels);

        for (idx, p, r, prio) in label_candidates {
            let node = &self.nodes[idx];
            let is_emphasis = prio <= 2;
            let font_size = (11.0 * self.zoom.clamp(0.75, 1.35)).clamp(9.5, 14.0);
            let col = if prio <= 1 {
                t.text
            } else if prio == 2 {
                t.accent_text
            } else if hovered_idx.is_some() {
                t.text_dim.alpha(0.35)
            } else {
                t.text_dim
            };
            layer = layer.child(
                el().absolute(p[0] - 80.0, p[1] + r + 3.0)
                    .w(160.0)
                    .center()
                    .child(
                        text(node.id.name().to_string())
                            .font(TextStyle::new(
                                font_size,
                                if is_emphasis { 650.0 } else { 450.0 },
                            ))
                            .color(col)
                            .truncate(),
                    ),
            );
        }

        let stats_label = if let Some(h) = hovered_idx {
            let n = &self.nodes[h];
            format!(
                "{} · {} {}  |  {} notes · {} links",
                n.id.name(),
                n.degree,
                if n.degree == 1 { "link" } else { "links" },
                self.nodes.len(),
                self.edges.len()
            )
        } else {
            format!("{} notes · {} links", self.nodes.len(), self.edges.len())
        };

        let stats = row()
            .absolute(14.0, 14.0)
            .px(10.0)
            .h(28.0)
            .gap(10.0)
            .center_y()
            .radius(t.radius_sm)
            .fill(t.card.alpha(0.92))
            .border(1.0, t.card_border)
            .child(
                text(stats_label)
                    .font(theme::ts_small())
                    .color(t.text_dim),
            );

        let controls = row()
            .absolute(0.0, 14.0)
            .pin(None, Some(14.0), Some(14.0), None)
            .px(8.0)
            .h(30.0)
            .gap(6.0)
            .center_y()
            .radius(t.radius_sm)
            .fill(t.card.alpha(0.92))
            .border(1.0, t.card_border)
            .child(
                text(format!("{:.0}%", self.zoom * 100.0))
                    .font(theme::ts_mono(11.0))
                    .color(t.text_dim),
            )
            .child(
                theme::ghost_button(
                    t,
                    if self.local_graph_only {
                        "Local (1-hop)"
                    } else {
                        "Global"
                    },
                    if self.local_graph_only {
                        t.accent_text
                    } else {
                        t.text_dim
                    },
                )
                .on_press(sdk::on_module_ctx::<Self>(|g, ctx| {
                    g.local_graph_only = !g.local_graph_only;
                    let vis = g.visible_set(ctx.active_note());
                    g.fit_to_view(vis.as_ref());
                })),
            )
            .child(
                theme::ghost_button(t, "Fit", t.text_dim).on_press(sdk::on_module_ctx::<Self>(
                    |g, ctx| {
                        let vis = g.visible_set(ctx.active_note());
                        g.fit_to_view(vis.as_ref());
                    },
                )),
            )
            .child(
                theme::ghost_button(t, "Reset", t.text_dim)
                    .on_press(sdk::on_module::<Self>(|g| g.reset_layout())),
            );

        layer
            .on_drawn_layout(|s: &mut AppShell, rect| {
                s.with_module_mut::<Self, _>(|g, ctx| {
                    g.viewport = rect;
                    if !g.initialized {
                        g.ensure_initialized(ctx.vault, ctx.index);
                    }
                    if g.needs_fit {
                        let vis = g.visible_set(ctx.active_note());
                        g.fit_to_view(vis.as_ref());
                    }
                });
            })
            .on_wheel(|s: &mut AppShell, ev: WheelEvent, _| {
                if let Some(g) = s.module_mut::<Self>() {
                    let factor = if ev.precise {
                        (-ev.dy * 0.008).exp().clamp(0.82, 1.22)
                    } else if ev.dy < 0.0 {
                        1.12
                    } else if ev.dy > 0.0 {
                        1.0 / 1.12
                    } else {
                        1.0
                    };
                    if (factor - 1.0).abs() > 1e-5 {
                        g.zoom_at(ev.x, ev.y, factor);
                    }
                }
                true
            })
            .on_magnify(|s: &mut AppShell, ev: MagnifyEvent, _| {
                if let Some(g) = s.module_mut::<Self>() {
                    let cx = g.viewport[2] * 0.5;
                    let cy = g.viewport[3] * 0.5;
                    g.zoom_at(cx, cy, (1.0 + ev.delta).clamp(0.8, 1.25));
                }
                true
            })
            .on_drag(|s: &mut AppShell, d: &mut Drag, _| match d.phase {
                Phase::Down => {
                    let active = s.active_note.clone();
                    if let Some(g) = s.module_mut::<Self>() {
                        g.drag_moved = false;
                        if let Some(hit) = g.hit_node(d.x, d.y, active.as_ref()) {
                            g.drag_node_start = g.nodes[hit].pos;
                            g.dragged_node = Some(hit);
                            g.alpha_target = 0.22;
                            g.reheat(0.30);
                        } else {
                            g.dragged_node = None;
                            g.pan_start = g.pan;
                        }
                    }
                }
                Phase::Move => {
                    if let Some(g) = s.module_mut::<Self>() {
                        if d.dx.hypot(d.dy) > CLICK_SLOP_PX {
                            g.drag_moved = true;
                        }
                        if let Some(hit) = g.dragged_node {
                            if let Some(n) = g.nodes.get_mut(hit) {
                                n.pos = [
                                    g.drag_node_start[0] + d.dx / g.zoom,
                                    g.drag_node_start[1] + d.dy / g.zoom,
                                ];
                                n.vel = [0.0, 0.0];
                            }
                            g.reheat(0.22);
                        } else {
                            g.pan = [
                                g.pan_start[0] + d.dx / g.zoom,
                                g.pan_start[1] + d.dy / g.zoom,
                            ];
                        }
                    }
                }
                Phase::Up => {
                    let clicked_id = if let Some(g) = s.module_mut::<Self>() {
                        let id = if !g.drag_moved {
                            g.dragged_node
                                .and_then(|idx| g.nodes.get(idx))
                                .map(|n| n.id.clone())
                        } else {
                            None
                        };
                        g.dragged_node = None;
                        g.drag_moved = false;
                        g.alpha_target = 0.0;
                        id
                    } else {
                        None
                    };
                    if let Some(note_id) = clicked_id {
                        s.event_bus.emit(AppEvent::RequestOpenNote(note_id));
                        s.process_events();
                    }
                }
            })
            .child(stats)
            .child(controls)
    }
}
