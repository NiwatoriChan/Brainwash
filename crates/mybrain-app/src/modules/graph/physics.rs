//! Force-directed velocity-Verlet physics simulation and collision relaxation.

use crate::modules::graph::state::{
    ALPHA_DECAY, ALPHA_MIN, GraphModule, REPULSION_MAX_DIST, REPULSION_SOFT_SQ,
    REPULSION_STRENGTH, VELOCITY_DECAY,
};

impl GraphModule {
    pub fn tick_physics(&mut self) -> bool {
        if !self.initialized || self.settled || self.nodes.is_empty() {
            return false;
        }

        let n = self.nodes.len();
        let alpha = self.alpha;

        if n <= 64 {
            self.apply_repulsion_direct(alpha);
        } else {
            self.apply_repulsion_barnes_hut(alpha);
        }

        for i in 0..self.edges.len() {
            let e = self.edges[i];
            let s = &self.nodes[e.src];
            let d = &self.nodes[e.dst];
            let mut dx = (d.pos[0] + d.vel[0]) - (s.pos[0] + s.vel[0]);
            let mut dy = (d.pos[1] + d.vel[1]) - (s.pos[1] + s.vel[1]);
            let mut dist_sq = dx * dx + dy * dy;
            if dist_sq < 1e-4 {
                let jitter = (e.src as f32 * 1.7 + e.dst as f32 * 3.1) % std::f32::consts::TAU;
                dx = jitter.cos() * 0.5;
                dy = jitter.sin() * 0.5;
                dist_sq = dx * dx + dy * dy;
            }
            let dist = dist_sq.sqrt();
            let l = (dist - e.target_dist) / dist * alpha * e.strength;
            let fx = dx * l;
            let fy = dy * l;

            if self.dragged_node != Some(e.dst) {
                self.nodes[e.dst].vel[0] -= fx * e.bias;
                self.nodes[e.dst].vel[1] -= fy * e.bias;
            }
            if self.dragged_node != Some(e.src) {
                self.nodes[e.src].vel[0] += fx * (1.0 - e.bias);
                self.nodes[e.src].vel[1] += fy * (1.0 - e.bias);
            }
        }

        let max_step = (20.0 * alpha.max(0.08)).max(1.5);
        let max_step_sq = max_step * max_step;
        let dragged = self.dragged_node;
        let mut max_speed_sq = 0.0_f32;

        for (i, node) in self.nodes.iter_mut().enumerate() {
            if dragged == Some(i) {
                node.vel = [0.0, 0.0];
                continue;
            }
            let gravity = if node.degree == 0 { 0.024 } else { 0.040 } * alpha;
            let mut vx = (node.vel[0] - node.pos[0] * gravity) * VELOCITY_DECAY;
            let mut vy = (node.vel[1] - node.pos[1] * gravity) * VELOCITY_DECAY;

            let speed_sq = vx * vx + vy * vy;
            if !speed_sq.is_finite() {
                vx = 0.0;
                vy = 0.0;
            } else if speed_sq > max_step_sq {
                let scale = max_step / speed_sq.sqrt();
                vx *= scale;
                vy *= scale;
            }

            node.vel = [vx, vy];
            node.pos[0] += vx;
            node.pos[1] += vy;

            let clamped_sq = vx * vx + vy * vy;
            if clamped_sq > max_speed_sq {
                max_speed_sq = clamped_sq;
            }
        }

        if alpha > 0.015 {
            self.apply_collision_positional(alpha);
        }

        self.alpha += (self.alpha_target - self.alpha) * ALPHA_DECAY;

        if self.dragged_node.is_none()
            && (self.alpha < ALPHA_MIN || (self.alpha < 0.06 && max_speed_sq < 0.025 * 0.025))
        {
            for node in &mut self.nodes {
                node.vel = [0.0, 0.0];
            }
            self.settled = true;
            return false;
        }
        true
    }

    fn apply_repulsion_direct(&mut self, alpha: f32) {
        let n = self.nodes.len();
        let k = REPULSION_STRENGTH * alpha;
        let max_dist_sq = REPULSION_MAX_DIST * REPULSION_MAX_DIST;
        let inv_max_dist = 1.0 / REPULSION_MAX_DIST;

        for i in 0..n {
            let p1 = self.nodes[i].pos;
            for j in (i + 1)..n {
                let mut dx = p1[0] - self.nodes[j].pos[0];
                let mut dy = p1[1] - self.nodes[j].pos[1];
                let mut dist_sq = dx * dx + dy * dy;
                if dist_sq >= max_dist_sq {
                    continue;
                }
                if dist_sq < 1e-4 {
                    let angle = ((i * 7 + j * 13) as f32) * 0.6180339;
                    dx = angle.cos();
                    dy = angle.sin();
                    dist_sq = 1.0;
                }
                let taper = (1.0 - dist_sq.sqrt() * inv_max_dist).max(0.0);
                let f = k * taper / (dist_sq + REPULSION_SOFT_SQ);
                let fx = f * dx;
                let fy = f * dy;
                self.nodes[i].vel[0] += fx;
                self.nodes[i].vel[1] += fy;
                self.nodes[j].vel[0] -= fx;
                self.nodes[j].vel[1] -= fy;
            }
        }
    }

    fn apply_collision_positional(&mut self, alpha: f32) {
        let n = self.nodes.len();
        if n < 2 {
            return;
        }
        let cell_size = 56.0_f32;
        let inv_cell = 1.0 / cell_size;

        self.grid_entries.clear();
        self.grid_entries.reserve(n);
        for (i, node) in self.nodes.iter().enumerate() {
            let gx = (node.pos[0] * inv_cell).floor() as i32;
            let gy = (node.pos[1] * inv_cell).floor() as i32;
            self.grid_entries.push(((gx, gy), i));
        }
        self.grid_entries.sort_unstable_by_key(|&(cell, _)| cell);

        self.grid_spans.clear();
        let mut start = 0usize;
        while start < self.grid_entries.len() {
            let cell = self.grid_entries[start].0;
            let mut end = start + 1;
            while end < self.grid_entries.len() && self.grid_entries[end].0 == cell {
                end += 1;
            }
            self.grid_spans.insert(cell, (start, end));
            start = end;
        }

        let relax = 0.28 * alpha.clamp(0.0, 1.0);
        let dragged = self.dragged_node;
        let neighbor_offsets = [(0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

        for (&(gx, gy), &(s1, e1)) in &self.grid_spans {
            for &(ox, oy) in &neighbor_offsets {
                let Some(&(s2, e2)) = self.grid_spans.get(&(gx + ox, gy + oy)) else {
                    continue;
                };
                let same_cell = ox == 0 && oy == 0;
                for a_pos in s1..e1 {
                    let i = self.grid_entries[a_pos].1;
                    let b_start = if same_cell { a_pos + 1 } else { s2 };
                    for b_pos in b_start..e2 {
                        let j = self.grid_entries[b_pos].1;
                        let min_dist = self.nodes[i].radius + self.nodes[j].radius + 8.0;
                        let dx = self.nodes[i].pos[0] - self.nodes[j].pos[0];
                        let dy = self.nodes[i].pos[1] - self.nodes[j].pos[1];
                        let dist_sq = dx * dx + dy * dy;
                        if dist_sq < min_dist * min_dist {
                            let (nx, ny, dist) = if dist_sq < 1e-4 {
                                let a = ((i * 11 + j * 17) as f32) * 0.6180339;
                                (a.cos(), a.sin(), 0.01)
                            } else {
                                let d = dist_sq.sqrt();
                                (dx / d, dy / d, d)
                            };
                            let overlap = (min_dist - dist) * relax;
                            let push_x = nx * overlap;
                            let push_y = ny * overlap;
                            match (dragged == Some(i), dragged == Some(j)) {
                                (true, false) => {
                                    self.nodes[j].pos[0] -= push_x;
                                    self.nodes[j].pos[1] -= push_y;
                                }
                                (false, true) => {
                                    self.nodes[i].pos[0] += push_x;
                                    self.nodes[i].pos[1] += push_y;
                                }
                                (false, false) => {
                                    self.nodes[i].pos[0] += push_x * 0.5;
                                    self.nodes[i].pos[1] += push_y * 0.5;
                                    self.nodes[j].pos[0] -= push_x * 0.5;
                                    self.nodes[j].pos[1] -= push_y * 0.5;
                                }
                                (true, true) => {}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mybrain_core::index::LinkIndex;
    use mybrain_core::note::NoteId;
    use mybrain_core::vault::Vault;

    use super::*;

    fn id(s: &str) -> NoteId {
        NoteId::new(s).unwrap()
    }

    fn max_speed(g: &GraphModule) -> f32 {
        g.nodes
            .iter()
            .map(|n| n.vel[0].hypot(n.vel[1]))
            .fold(0.0_f32, f32::max)
    }

    fn assert_all_finite_and_bounded(g: &GraphModule, bound: f32) {
        for n in &g.nodes {
            assert!(
                n.pos[0].is_finite() && n.pos[1].is_finite(),
                "non-finite pos on {}: {:?}",
                n.id.as_str(),
                n.pos
            );
            assert!(
                n.vel[0].is_finite() && n.vel[1].is_finite(),
                "non-finite vel on {}: {:?}",
                n.id.as_str(),
                n.vel
            );
            assert!(
                n.pos[0].abs() < bound && n.pos[1].abs() < bound,
                "exploded pos on {}: {:?}",
                n.id.as_str(),
                n.pos
            );
        }
    }

    #[test]
    fn deduplicates_parallel_and_bidirectional_links() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::open(dir.path()).unwrap();
        let repeated_a = "[[B]] ".repeat(25);
        let repeated_b = "[[A]] ".repeat(25);
        v.create(id("A"), &repeated_a).unwrap();
        v.create(id("B"), &repeated_b).unwrap();

        let idx = LinkIndex::build(&v);
        let mut g = GraphModule::new();
        g.ensure_initialized(&v, &idx);

        assert_eq!(g.nodes.len(), 2);
        assert_eq!(g.edges.len(), 1, "parallel & bidirectional links must merge into 1 edge");
        assert_eq!(g.edges[0].weight, 50);
        assert_eq!(g.total_links, 50);
        assert_eq!(g.nodes[0].degree, 1);
        assert_eq!(g.nodes[1].degree, 1);

        for _ in 0..300 {
            if !g.tick_physics() {
                break;
            }
        }
        assert!(g.settled, "2-node multi-link graph should settle cleanly");
        assert_all_finite_and_bounded(&g, 2000.0);
    }

    #[test]
    fn massive_hub_star_graph_settles_without_wobbling() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::open(dir.path()).unwrap();

        let mut hub_body = String::new();
        for i in 0..200 {
            let name = format!("Leaf-{i:03}");
            hub_body.push_str(&format!("[[{name}]] "));
            v.create(id(&name), "Back to [[Hub]] and [[Hub]]").unwrap();
        }
        v.create(id("Hub"), &hub_body).unwrap();

        let idx = LinkIndex::build(&v);
        let mut g = GraphModule::new();
        g.ensure_initialized(&v, &idx);

        assert_eq!(g.nodes.len(), 201);
        assert_eq!(g.edges.len(), 200);

        let mut prev_vel: Vec<[f32; 2]> = g.nodes.iter().map(|n| n.vel).collect();
        let mut hard_reversals = 0usize;
        for _ in 0..350 {
            if !g.tick_physics() {
                break;
            }
            for (i, n) in g.nodes.iter().enumerate() {
                let dot = n.vel[0] * prev_vel[i][0] + n.vel[1] * prev_vel[i][1];
                let speed = n.vel[0].hypot(n.vel[1]);
                if dot < 0.0 && speed > 0.5 {
                    hard_reversals += 1;
                }
                prev_vel[i] = n.vel;
            }
        }

        assert!(g.settled, "200-link hub star graph must settle without wobbling");
        assert_all_finite_and_bounded(&g, 4000.0);
        assert_eq!(hard_reversals, 0, "detected oscillatory wobble reversals: {hard_reversals}");
        assert!(max_speed(&g) < 0.05, "residual speed too high: {}", max_speed(&g));
    }

    #[test]
    fn dense_clique_settles_without_explosion() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::open(dir.path()).unwrap();

        let n = 40;
        let all_links: String = (0..n).map(|i| format!("[[N{i:02}]] ")).collect();
        for i in 0..n {
            v.create(id(&format!("N{i:02}")), &all_links).unwrap();
        }

        let idx = LinkIndex::build(&v);
        let mut g = GraphModule::new();
        g.ensure_initialized(&v, &idx);

        assert_eq!(g.nodes.len(), n);
        assert_eq!(g.edges.len(), n * (n - 1) / 2);

        for _ in 0..350 {
            if !g.tick_physics() {
                break;
            }
        }

        assert!(g.settled, "dense K40 clique must settle cleanly");
        assert_all_finite_and_bounded(&g, 4000.0);
        assert!(max_speed(&g) < 0.05);
    }

    #[test]
    fn large_graph_barnes_hut_settles_and_fits_viewport() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Vault::open(dir.path()).unwrap();

        let n = 300;
        for i in 0..n {
            let mut body = String::new();
            for k in 1..=4 {
                let target = (i * 7 + k * 19) % n;
                if target != i {
                    body.push_str(&format!("[[Note-{target:03}]] "));
                }
            }
            if i % 5 == 0 {
                body.push_str("[[Note-000]] [[Note-001]] ");
            }
            v.create(id(&format!("Note-{i:03}")), &body).unwrap();
        }

        let idx = LinkIndex::build(&v);
        let mut g = GraphModule::new();
        g.viewport = [0.0, 0.0, 1200.0, 800.0];
        g.ensure_initialized(&v, &idx);

        for _ in 0..400 {
            if !g.tick_physics() {
                break;
            }
        }

        assert!(g.settled, "300-node graph must settle cleanly");
        assert_all_finite_and_bounded(&g, 8000.0);

        g.fit_to_view(None);
        assert!(g.zoom.is_finite() && g.zoom >= 0.16 && g.zoom <= 1.6);
        assert!(g.pan[0].is_finite() && g.pan[1].is_finite());
    }

    #[test]
    fn cursor_centered_zoom_keeps_world_point_fixed() {
        let mut g = GraphModule::new();
        g.viewport = [0.0, 0.0, 1000.0, 600.0];
        g.pan = [25.0, -40.0];
        g.zoom = 1.0;

        let world_pt = [120.0, -80.0];
        let before = g.world_to_screen(world_pt);
        g.zoom_at(before[0], before[1], 1.5);
        let after = g.world_to_screen(world_pt);

        assert!((before[0] - after[0]).abs() < 1e-3);
        assert!((before[1] - after[1]).abs() < 1e-3);
    }
}
