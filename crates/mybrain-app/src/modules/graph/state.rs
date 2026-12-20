//! Graph node/edge types, simulation constants, and `GraphModule` state & layout helpers.

use std::collections::{HashMap, HashSet};

use mybrain_core::index::LinkIndex;
use mybrain_core::note::NoteId;
use mybrain_core::vault::Vault;

use crate::modules::graph::quadtree::QuadNode;

pub(super) const ALPHA_MIN: f32 = 0.003;
pub(super) const ALPHA_DECAY: f32 = 0.032;
pub(super) const VELOCITY_DECAY: f32 = 0.56;
pub(super) const REPULSION_STRENGTH: f32 = 42.0;
pub(super) const REPULSION_SOFT_SQ: f32 = 24.0 * 24.0;
pub(super) const REPULSION_MAX_DIST: f32 = 480.0;
pub(super) const BARNES_HUT_THETA: f32 = 0.85;
pub(super) const QUADTREE_MAX_DEPTH: usize = 16;
pub(super) const CLICK_SLOP_PX: f32 = 5.0;

#[derive(Debug, Clone)]
pub struct GraphNode {
    pub id: NoteId,
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub degree: usize,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct GraphEdge {
    pub src: usize,
    pub dst: usize,
    pub weight: u32,
    pub target_dist: f32,
    pub strength: f32,
    /// `deg(src) / (deg(src) + deg(dst))` — heavier hubs move less than leaves.
    pub bias: f32,
}

pub struct GraphModule {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub id_to_idx: HashMap<NoteId, usize>,
    pub total_links: usize,
    pub pan: [f32; 2],
    pub pan_start: [f32; 2],
    pub zoom: f32,
    pub dragged_node: Option<usize>,
    pub drag_node_start: [f32; 2],
    pub drag_moved: bool,
    pub hovered_node: Option<usize>,
    pub initialized: bool,
    pub local_graph_only: bool,
    pub viewport: [f32; 4],
    pub settled: bool,
    pub alpha: f32,
    pub alpha_target: f32,
    pub(super) needs_fit: bool,
    pub(super) quad_buf: Vec<QuadNode>,
    pub(super) quad_stack: Vec<u32>,
    pub(super) grid_entries: Vec<((i32, i32), usize)>,
    pub(super) grid_spans: HashMap<(i32, i32), (usize, usize)>,
}

impl Default for GraphModule {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphModule {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            id_to_idx: HashMap::new(),
            total_links: 0,
            pan: [0.0, 0.0],
            pan_start: [0.0, 0.0],
            zoom: 1.0,
            dragged_node: None,
            drag_node_start: [0.0, 0.0],
            drag_moved: false,
            hovered_node: None,
            initialized: false,
            local_graph_only: false,
            viewport: [0.0, 0.0, 900.0, 650.0],
            settled: false,
            alpha: 1.0,
            alpha_target: 0.0,
            needs_fit: true,
            quad_buf: Vec::new(),
            quad_stack: Vec::with_capacity(64),
            grid_entries: Vec::new(),
            grid_spans: HashMap::new(),
        }
    }

    pub fn ensure_initialized(&mut self, vault: &Vault, index: &LinkIndex) {
        if self.initialized {
            return;
        }

        let prev_positions: HashMap<NoteId, [f32; 2]> = self
            .nodes
            .iter()
            .filter(|n| n.pos[0].is_finite() && n.pos[1].is_finite())
            .map(|n| (n.id.clone(), n.pos))
            .collect();
        let was_empty = prev_positions.is_empty();

        self.nodes.clear();
        self.edges.clear();
        self.id_to_idx.clear();
        self.dragged_node = None;
        self.hovered_node = None;
        self.total_links = 0;

        let mut ids: Vec<NoteId> = vault.notes().map(|n| n.id.clone()).collect();
        ids.sort();

        let golden_angle = 2.3999632_f32;
        for (i, id) in ids.iter().enumerate() {
            let pos = prev_positions.get(id).copied().unwrap_or_else(|| {
                let r = 34.0 * ((i + 1) as f32).sqrt();
                let theta = i as f32 * golden_angle;
                [r * theta.cos(), r * theta.sin()]
            });
            self.id_to_idx.insert(id.clone(), i);
            self.nodes.push(GraphNode {
                id: id.clone(),
                pos,
                vel: [0.0, 0.0],
                degree: 0,
                radius: node_radius(0),
            });
        }

        let mut pair_weights: HashMap<(usize, usize), u32> = HashMap::new();
        for (src_idx, src) in ids.iter().enumerate() {
            for out in index.outgoing(src) {
                if let Some(ref dst) = out.resolved {
                    if let Some(&dst_idx) = self.id_to_idx.get(dst) {
                        if src_idx != dst_idx {
                            self.total_links += 1;
                            let pair = if src_idx < dst_idx {
                                (src_idx, dst_idx)
                            } else {
                                (dst_idx, src_idx)
                            };
                            *pair_weights.entry(pair).or_insert(0) += 1;
                        }
                    }
                }
            }
        }

        for &(a, b) in pair_weights.keys() {
            self.nodes[a].degree += 1;
            self.nodes[b].degree += 1;
        }
        for node in &mut self.nodes {
            node.radius = node_radius(node.degree);
        }

        if !was_empty {
            let mut neighbor_sums: Vec<([f32; 2], u32)> = vec![([0.0, 0.0], 0); self.nodes.len()];
            for &(a, b) in pair_weights.keys() {
                if prev_positions.contains_key(&self.nodes[b].id) {
                    neighbor_sums[a].0[0] += self.nodes[b].pos[0];
                    neighbor_sums[a].0[1] += self.nodes[b].pos[1];
                    neighbor_sums[a].1 += 1;
                }
                if prev_positions.contains_key(&self.nodes[a].id) {
                    neighbor_sums[b].0[0] += self.nodes[a].pos[0];
                    neighbor_sums[b].0[1] += self.nodes[a].pos[1];
                    neighbor_sums[b].1 += 1;
                }
            }
            for (i, node) in self.nodes.iter_mut().enumerate() {
                if !prev_positions.contains_key(&node.id) && neighbor_sums[i].1 > 0 {
                    let c = neighbor_sums[i].1 as f32;
                    let angle = (i as f32) * golden_angle;
                    node.pos = [
                        neighbor_sums[i].0[0] / c + 24.0 * angle.cos(),
                        neighbor_sums[i].0[1] / c + 24.0 * angle.sin(),
                    ];
                }
            }
        }

        let mut sorted_pairs: Vec<((usize, usize), u32)> = pair_weights.into_iter().collect();
        sorted_pairs.sort_unstable_by_key(|&(pair, _)| pair);

        self.edges.reserve(sorted_pairs.len());
        for ((src, dst), weight) in sorted_pairs {
            let deg_s = self.nodes[src].degree.max(1) as f32;
            let deg_d = self.nodes[dst].degree.max(1) as f32;
            let min_deg = deg_s.min(deg_d);
            let max_deg = deg_s.max(deg_d);
            let weight_boost = (1.0 + 0.12 * (weight as f32).ln()).min(1.25);
            let strength = (0.75 * weight_boost / min_deg).clamp(0.015, 0.85);
            let bias = deg_s / (deg_s + deg_d);
            let target_dist = 64.0
                + self.nodes[src].radius
                + self.nodes[dst].radius
                + 8.0 * (1.0 + max_deg).ln();

            self.edges.push(GraphEdge {
                src,
                dst,
                weight,
                target_dist,
                strength,
                bias,
            });
        }

        self.initialized = true;
        self.alpha = if was_empty { 1.0 } else { 0.40 };
        self.alpha_target = 0.0;
        self.settled = false;

        if was_empty && !self.nodes.is_empty() {
            let warmup = match self.nodes.len() {
                0..=250 => 110,
                251..=700 => 55,
                _ => 24,
            };
            for _ in 0..warmup {
                if !self.tick_physics() {
                    break;
                }
            }
            self.needs_fit = true;
        }
    }

    pub fn reheat(&mut self, alpha: f32) {
        self.alpha = self.alpha.max(alpha.clamp(0.05, 1.0));
        self.settled = false;
    }

    pub fn reset_layout(&mut self) {
        let golden_angle = 2.3999632_f32;
        for (i, node) in self.nodes.iter_mut().enumerate() {
            let r = 34.0 * ((i + 1) as f32).sqrt();
            let theta = i as f32 * golden_angle;
            node.pos = [r * theta.cos(), r * theta.sin()];
            node.vel = [0.0, 0.0];
        }
        self.alpha = 1.0;
        self.alpha_target = 0.0;
        self.settled = false;
        let warmup = if self.nodes.len() <= 250 { 100 } else { 40 };
        for _ in 0..warmup {
            if !self.tick_physics() {
                break;
            }
        }
        self.fit_to_view(None);
    }

    pub fn fit_to_view(&mut self, visible_indices: Option<&HashSet<usize>>) {
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut count = 0usize;

        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(vis) = visible_indices {
                if !vis.contains(&i) {
                    continue;
                }
            }
            if !n.pos[0].is_finite() || !n.pos[1].is_finite() {
                continue;
            }
            min_x = min_x.min(n.pos[0] - n.radius);
            max_x = max_x.max(n.pos[0] + n.radius);
            min_y = min_y.min(n.pos[1] - n.radius);
            max_y = max_y.max(n.pos[1] + n.radius);
            count += 1;
        }

        if count == 0 {
            self.pan = [0.0, 0.0];
            self.zoom = 1.0;
            self.needs_fit = false;
            return;
        }

        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;
        let span_x = (max_x - min_x).max(120.0);
        let span_y = (max_y - min_y).max(120.0);
        let vw = (self.viewport[2] - 96.0).max(200.0);
        let vh = (self.viewport[3] - 96.0).max(200.0);

        self.zoom = (vw / span_x).min(vh / span_y).clamp(0.16, 1.6);
        self.pan = [-cx, -cy];
        self.needs_fit = false;
    }

    pub(super) fn world_to_screen(&self, p: [f32; 2]) -> [f32; 2] {
        let cx = self.viewport[2] * 0.5;
        let cy = self.viewport[3] * 0.5;
        [
            cx + (p[0] + self.pan[0]) * self.zoom,
            cy + (p[1] + self.pan[1]) * self.zoom,
        ]
    }

    pub(super) fn screen_radius(&self, node: &GraphNode) -> f32 {
        node.radius * self.zoom.clamp(0.35, 1.8)
    }

    pub(super) fn zoom_at(&mut self, screen_x: f32, screen_y: f32, factor: f32) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(0.12, 4.0);
        if (new_zoom - old_zoom).abs() < 1e-6 {
            return;
        }
        let cx = self.viewport[2] * 0.5;
        let cy = self.viewport[3] * 0.5;
        let wx = (screen_x - cx) / old_zoom - self.pan[0];
        let wy = (screen_y - cy) / old_zoom - self.pan[1];
        self.zoom = new_zoom;
        self.pan = [
            (screen_x - cx) / new_zoom - wx,
            (screen_y - cy) / new_zoom - wy,
        ];
    }

    pub(super) fn visible_set(&self, active_note: Option<&NoteId>) -> Option<HashSet<usize>> {
        if !self.local_graph_only {
            return None;
        }
        let active_idx = active_note.and_then(|id| self.id_to_idx.get(id).copied())?;
        let mut set = HashSet::new();
        set.insert(active_idx);
        for e in &self.edges {
            if e.src == active_idx {
                set.insert(e.dst);
            } else if e.dst == active_idx {
                set.insert(e.src);
            }
        }
        Some(set)
    }

    pub(super) fn hit_node(&self, sx: f32, sy: f32, active_note: Option<&NoteId>) -> Option<usize> {
        let vis = self.visible_set(active_note);
        let mut best: Option<(usize, f32)> = None;
        for (i, node) in self.nodes.iter().enumerate() {
            if let Some(ref v) = vis {
                if !v.contains(&i) {
                    continue;
                }
            }
            let p = self.world_to_screen(node.pos);
            let r = (self.screen_radius(node) + 6.0).max(8.0);
            let dx = sx - p[0];
            let dy = sy - p[1];
            let d2 = dx * dx + dy * dy;
            if d2 <= r * r && best.is_none_or(|(_, bd2)| d2 < bd2) {
                best = Some((i, d2));
            }
        }
        best.map(|(i, _)| i)
    }
}

pub(super) fn node_radius(degree: usize) -> f32 {
    (6.5 + (degree as f32).sqrt() * 2.8).clamp(6.5, 22.0)
}
