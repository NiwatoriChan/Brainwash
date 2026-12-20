//! Flat-array Barnes-Hut quadtree for `O(N log N)` graph repulsion.

use crate::modules::graph::state::{
    BARNES_HUT_THETA, GraphModule, QUADTREE_MAX_DEPTH, REPULSION_MAX_DIST, REPULSION_SOFT_SQ,
    REPULSION_STRENGTH,
};

#[derive(Debug, Clone, Copy)]
pub(super) struct QuadNode {
    cx: f32,
    cy: f32,
    half: f32,
    mass: f32,
    com_x: f32,
    com_y: f32,
    children: [u32; 4],
    body: i32,
}

impl QuadNode {
    fn new(cx: f32, cy: f32, half: f32) -> Self {
        Self {
            cx,
            cy,
            half,
            mass: 0.0,
            com_x: 0.0,
            com_y: 0.0,
            children: [0; 4],
            body: -1,
        }
    }

    #[inline]
    fn quadrant(&self, x: f32, y: f32) -> usize {
        let east = usize::from(x >= self.cx);
        let south = usize::from(y >= self.cy);
        (south << 1) | east
    }

    #[inline]
    fn child_center(&self, q: usize) -> (f32, f32, f32) {
        let qh = self.half * 0.5;
        let dx = if (q & 1) != 0 { qh } else { -qh };
        let dy = if (q & 2) != 0 { qh } else { -qh };
        (self.cx + dx, self.cy + dy, qh)
    }
}

impl GraphModule {
    pub(super) fn apply_repulsion_barnes_hut(&mut self, alpha: f32) {
        let n = self.nodes.len();
        if n < 2 {
            return;
        }

        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for node in &self.nodes {
            min_x = min_x.min(node.pos[0]);
            max_x = max_x.max(node.pos[0]);
            min_y = min_y.min(node.pos[1]);
            max_y = max_y.max(node.pos[1]);
        }

        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;
        let half = ((max_x - min_x).max(max_y - min_y) * 0.5 + 16.0).max(64.0);

        self.quad_buf.clear();
        self.quad_buf.push(QuadNode::new(cx, cy, half));

        for i in 0..n {
            let p = self.nodes[i].pos;
            self.quad_insert(0, i as i32, p[0], p[1], 0);
        }

        for q in &mut self.quad_buf {
            if q.mass > 0.0 {
                q.com_x /= q.mass;
                q.com_y /= q.mass;
            }
        }

        let k = REPULSION_STRENGTH * alpha;
        let theta_sq = BARNES_HUT_THETA * BARNES_HUT_THETA;
        let max_dist_sq = REPULSION_MAX_DIST * REPULSION_MAX_DIST;
        let inv_max_dist = 1.0 / REPULSION_MAX_DIST;

        for i in 0..n {
            let px = self.nodes[i].pos[0];
            let py = self.nodes[i].pos[1];
            let mut fx = 0.0_f32;
            let mut fy = 0.0_f32;

            self.quad_stack.clear();
            self.quad_stack.push(0);
            while let Some(idx) = self.quad_stack.pop() {
                let cell = self.quad_buf[idx as usize];
                if cell.mass <= 0.0 {
                    continue;
                }
                if cell.body == i as i32 && cell.mass <= 1.001 {
                    continue;
                }

                let min_dx = (px - cell.cx).abs() - cell.half;
                let min_dy = (py - cell.cy).abs() - cell.half;
                if min_dx > REPULSION_MAX_DIST || min_dy > REPULSION_MAX_DIST {
                    continue;
                }

                let dx = px - cell.com_x;
                let dy = py - cell.com_y;
                let dist_sq = dx * dx + dy * dy;
                let size = cell.half * 2.0;

                let is_leaf = cell.children == [0; 4];
                if is_leaf || (size * size < theta_sq * dist_sq) {
                    if dist_sq >= max_dist_sq {
                        continue;
                    }
                    if dist_sq < 1e-4 {
                        let angle = ((i as f32) * 2.3999632) + (idx as f32 * 0.7);
                        let f = k * cell.mass.min(16.0) / REPULSION_SOFT_SQ;
                        fx += f * angle.cos();
                        fy += f * angle.sin();
                    } else {
                        let taper = (1.0 - dist_sq.sqrt() * inv_max_dist).max(0.0);
                        let f = k * cell.mass * taper / (dist_sq + REPULSION_SOFT_SQ);
                        fx += f * dx;
                        fy += f * dy;
                    }
                } else {
                    for c in cell.children {
                        if c != 0 {
                            self.quad_stack.push(c);
                        }
                    }
                }
            }

            self.nodes[i].vel[0] += fx;
            self.nodes[i].vel[1] += fy;
        }
    }

    fn quad_insert(&mut self, mut node_idx: usize, body: i32, x: f32, y: f32, mut depth: usize) {
        loop {
            self.quad_buf[node_idx].mass += 1.0;
            self.quad_buf[node_idx].com_x += x;
            self.quad_buf[node_idx].com_y += y;

            let is_leaf = self.quad_buf[node_idx].children == [0; 4];
            if is_leaf && self.quad_buf[node_idx].body == -1 {
                self.quad_buf[node_idx].body = body;
                return;
            }

            if depth >= QUADTREE_MAX_DEPTH {
                return;
            }

            if is_leaf {
                let existing = self.quad_buf[node_idx].body;
                self.quad_buf[node_idx].body = -1;
                if existing >= 0 {
                    let ep = self.nodes[existing as usize].pos;
                    let eq = self.quad_buf[node_idx].quadrant(ep[0], ep[1]);
                    let child_idx = self.quad_get_or_create_child(node_idx, eq);
                    self.quad_buf[child_idx].mass += 1.0;
                    self.quad_buf[child_idx].com_x += ep[0];
                    self.quad_buf[child_idx].com_y += ep[1];
                    self.quad_buf[child_idx].body = existing;
                }
            }

            let q = self.quad_buf[node_idx].quadrant(x, y);
            node_idx = self.quad_get_or_create_child(node_idx, q);
            depth += 1;
        }
    }

    fn quad_get_or_create_child(&mut self, parent: usize, q: usize) -> usize {
        let existing = self.quad_buf[parent].children[q];
        if existing != 0 {
            return existing as usize;
        }
        let (cx, cy, qh) = self.quad_buf[parent].child_center(q);
        let child_idx = self.quad_buf.len();
        self.quad_buf.push(QuadNode::new(cx, cy, qh));
        self.quad_buf[parent].children[q] = child_idx as u32;
        child_idx
    }
}
