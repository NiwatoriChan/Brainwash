//! Stroke smoothing, pressure curves, accurate erasing, lasso selection, and path helpers.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use mybrain_core::drawing::{
    PenType, RgbaColor, ShapeKind, StrokePoint, StrokeToolKind, VectorStroke,
};

use crate::modules::drawing::state::{DrawingModule, EraserMode};

static LOCAL_ID_SEQ: AtomicU64 = AtomicU64::new(1);

impl DrawingModule {
    pub fn compute_pressure(&self, speed_px_per_sec: f32) -> f32 {
        match self.pen_type {
            PenType::Ballpoint => 1.0,
            PenType::Fountain => (1.18 - (speed_px_per_sec / 1700.0)).clamp(0.45, 1.18),
            PenType::Brush => (1.65 - (speed_px_per_sec / 850.0)).clamp(0.32, 1.65),
        }
    }

    /// Erase strokes, shapes, or tapes near `page_pt` on the active unlocked layer.
    pub fn erase_at_point(&mut self, page_pt: [f32; 2]) -> bool {
        if self.active_layer_is_locked() {
            return false;
        }
        let radius = self.eraser_size.max(4.0);
        let r_sq = radius * radius;
        let hl_only = self.erase_highlight_only;
        let erase_tapes = self.erase_tapes;
        let erase_shapes = self.erase_shapes;
        let mode = self.eraser_mode;

        let Some(page) = self.doc.pages.get_mut(self.active_page_idx) else {
            return false;
        };
        let mut removed = false;
        if let Some(layer) = page.active_layer_mut() {
            match mode {
                EraserMode::WholeStroke => {
                    let before = layer.strokes.len();
                    layer.strokes.retain(|stroke| {
                        if hl_only && stroke.tool != StrokeToolKind::Highlighter {
                            return true;
                        }
                        !stroke_hits_circle(stroke, page_pt, radius)
                    });
                    if layer.strokes.len() != before {
                        removed = true;
                    }
                }
                EraserMode::Segment => {
                    let mut next_strokes = Vec::with_capacity(layer.strokes.len());
                    for stroke in layer.strokes.drain(..) {
                        if hl_only && stroke.tool != StrokeToolKind::Highlighter {
                            next_strokes.push(stroke);
                            continue;
                        }
                        if !stroke_hits_circle(&stroke, page_pt, radius) {
                            next_strokes.push(stroke);
                            continue;
                        }
                        removed = true;
                        let mut current: Vec<StrokePoint> = Vec::new();
                        for p in &stroke.points {
                            let dx = p.x - page_pt[0];
                            let dy = p.y - page_pt[1];
                            if dx * dx + dy * dy > r_sq {
                                current.push(*p);
                            } else if current.len() >= 2 {
                                next_strokes.push(VectorStroke {
                                    id: format!("s-{}", rand_id()),
                                    tool: stroke.tool,
                                    pen_type: stroke.pen_type,
                                    points: std::mem::take(&mut current),
                                    color: stroke.color,
                                    base_width: stroke.base_width,
                                    is_straight: stroke.is_straight,
                                });
                            } else {
                                current.clear();
                            }
                        }
                        if current.len() >= 2 {
                            next_strokes.push(VectorStroke {
                                id: format!("s-{}", rand_id()),
                                tool: stroke.tool,
                                pen_type: stroke.pen_type,
                                points: current,
                                color: stroke.color,
                                base_width: stroke.base_width,
                                is_straight: stroke.is_straight,
                            });
                        }
                    }
                    layer.strokes = next_strokes;
                }
            }

            if erase_shapes {
                let sb = layer.shapes.len();
                layer.shapes.retain(|sh| {
                    let hit = shape_hits_circle(
                        &sh.kind,
                        sh.fill_color.is_some(),
                        sh.stroke_width,
                        page_pt,
                        radius,
                    );
                    !hit
                });
                if layer.shapes.len() != sb {
                    removed = true;
                }
            }
            if erase_tapes {
                let tb = layer.tapes.len();
                layer
                    .tapes
                    .retain(|t| !t.contains_point(page_pt[0], page_pt[1]));
                if layer.tapes.len() != tb {
                    removed = true;
                }
            }
        }
        if removed {
            self.selection.clear();
            self.dirty = true;
        }
        removed
    }

    /// Select all unlocked elements on the active layer enclosed by `polygon`.
    pub fn select_in_lasso(&mut self, polygon: &[[f32; 2]]) {
        self.selection.clear();
        if polygon.len() < 3 || self.active_layer_is_locked() {
            return;
        }
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return;
        };
        let Some(layer) = page.layers.iter().find(|l| l.id == page.active_layer_id) else {
            return;
        };

        for s in &layer.strokes {
            if s.points.iter().any(|p| point_in_polygon([p.x, p.y], polygon)) {
                self.selection.stroke_ids.insert(s.id.clone());
            }
        }
        for sh in &layer.shapes {
            let [x1, y1, x2, y2] = sh.bounds();
            let center = [(x1 + x2) * 0.5, (y1 + y2) * 0.5];
            if point_in_polygon(center, polygon)
                || point_in_polygon([x1, y1], polygon)
                || point_in_polygon([x2, y2], polygon)
            {
                self.selection.shape_ids.insert(sh.id.clone());
            }
        }
        for tp in &layer.tapes {
            let center = [tp.x + tp.width * 0.5, tp.y + tp.height * 0.5];
            if point_in_polygon(center, polygon) {
                self.selection.tape_ids.insert(tp.id.clone());
            }
        }
        for tb in &layer.text_boxes {
            let center = [tb.x + tb.width * 0.5, tb.y + tb.height * 0.5];
            if point_in_polygon(center, polygon) {
                self.selection.text_ids.insert(tb.id.clone());
            }
        }
        self.recompute_selection_bounds();
    }

    pub fn recompute_selection_bounds(&mut self) {
        if self.selection.is_empty() {
            self.selection.bounds = None;
            return;
        }
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            self.selection.bounds = None;
            return;
        };
        let Some(layer) = page.layers.iter().find(|l| l.id == page.active_layer_id) else {
            self.selection.bounds = None;
            return;
        };
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut merge = |b: [f32; 4]| {
            min_x = min_x.min(b[0]);
            min_y = min_y.min(b[1]);
            max_x = max_x.max(b[2]);
            max_y = max_y.max(b[3]);
        };
        for s in &layer.strokes {
            if self.selection.stroke_ids.contains(&s.id) {
                if let Some(b) = s.bounding_box() {
                    merge(b);
                }
            }
        }
        for sh in &layer.shapes {
            if self.selection.shape_ids.contains(&sh.id) {
                merge(sh.bounds());
            }
        }
        for tp in &layer.tapes {
            if self.selection.tape_ids.contains(&tp.id) {
                merge(tp.bounds());
            }
        }
        for tb in &layer.text_boxes {
            if self.selection.text_ids.contains(&tb.id) {
                merge(tb.bounds());
            }
        }
        self.selection.bounds = (min_x.is_finite() && min_y.is_finite())
            .then_some([min_x, min_y, max_x, max_y]);
    }

    pub fn translate_selection(&mut self, dx: f32, dy: f32) {
        if self.selection.is_empty() || self.active_layer_is_locked() {
            return;
        }
        let Some(page) = self.doc.pages.get_mut(self.active_page_idx) else {
            return;
        };
        if let Some(layer) = page.active_layer_mut() {
            for s in &mut layer.strokes {
                if self.selection.stroke_ids.contains(&s.id) {
                    for p in &mut s.points {
                        p.x += dx;
                        p.y += dy;
                    }
                }
            }
            for sh in &mut layer.shapes {
                if self.selection.shape_ids.contains(&sh.id) {
                    match &mut sh.kind {
                        ShapeKind::Line { from, to, .. } => {
                            from[0] += dx;
                            from[1] += dy;
                            to[0] += dx;
                            to[1] += dy;
                        }
                        ShapeKind::Rectangle { x, y, .. } => {
                            *x += dx;
                            *y += dy;
                        }
                        ShapeKind::Ellipse { cx, cy, .. } => {
                            *cx += dx;
                            *cy += dy;
                        }
                        ShapeKind::Polygon { points } => {
                            for p in points {
                                p[0] += dx;
                                p[1] += dy;
                            }
                        }
                    }
                }
            }
            for tp in &mut layer.tapes {
                if self.selection.tape_ids.contains(&tp.id) {
                    tp.x += dx;
                    tp.y += dy;
                }
            }
            for tb in &mut layer.text_boxes {
                if self.selection.text_ids.contains(&tb.id) {
                    tb.x += dx;
                    tb.y += dy;
                }
            }
            self.dirty = true;
        }
        if let Some(b) = &mut self.selection.bounds {
            b[0] += dx;
            b[1] += dy;
            b[2] += dx;
            b[3] += dy;
        }
    }

    pub fn recolor_selection(&mut self, color: RgbaColor) {
        if self.selection.is_empty() || self.active_layer_is_locked() {
            return;
        }
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            if let Some(layer) = page.active_layer_mut() {
                for s in &mut layer.strokes {
                    if self.selection.stroke_ids.contains(&s.id) {
                        s.color = if s.tool == StrokeToolKind::Highlighter {
                            RgbaColor::new(color.r, color.g, color.b, s.color.a)
                        } else {
                            color
                        };
                    }
                }
                for sh in &mut layer.shapes {
                    if self.selection.shape_ids.contains(&sh.id) {
                        sh.stroke_color = color;
                        if sh.fill_color.is_some() {
                            sh.fill_color = Some(RgbaColor::new(color.r, color.g, color.b, 56));
                        }
                    }
                }
                for tp in &mut layer.tapes {
                    if self.selection.tape_ids.contains(&tp.id) {
                        tp.color = color;
                    }
                }
                for tb in &mut layer.text_boxes {
                    if self.selection.text_ids.contains(&tb.id) {
                        tb.text_color = color;
                    }
                }
                self.dirty = true;
            }
        }
    }

    pub fn duplicate_selection(&mut self) {
        if self.selection.is_empty() || self.active_layer_is_locked() {
            return;
        }
        self.push_undo();
        let mut new_strokes = Vec::new();
        let mut new_shapes = Vec::new();
        let mut new_tapes = Vec::new();
        let mut new_texts = Vec::new();
        let offset = 18.0;
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            if let Some(layer) = page.active_layer_mut() {
                for s in &layer.strokes {
                    if self.selection.stroke_ids.contains(&s.id) {
                        let mut c = s.clone();
                        c.id = format!("s-{}", rand_id());
                        for p in &mut c.points {
                            p.x += offset;
                            p.y += offset;
                        }
                        new_strokes.push(c);
                    }
                }
                for sh in &layer.shapes {
                    if self.selection.shape_ids.contains(&sh.id) {
                        let mut c = sh.clone();
                        c.id = format!("sh-{}", rand_id());
                        match &mut c.kind {
                            ShapeKind::Line { from, to, .. } => {
                                from[0] += offset;
                                from[1] += offset;
                                to[0] += offset;
                                to[1] += offset;
                            }
                            ShapeKind::Rectangle { x, y, .. } => {
                                *x += offset;
                                *y += offset;
                            }
                            ShapeKind::Ellipse { cx, cy, .. } => {
                                *cx += offset;
                                *cy += offset;
                            }
                            ShapeKind::Polygon { points } => {
                                for p in points {
                                    p[0] += offset;
                                    p[1] += offset;
                                }
                            }
                        }
                        new_shapes.push(c);
                    }
                }
                for tp in &layer.tapes {
                    if self.selection.tape_ids.contains(&tp.id) {
                        let mut c = tp.clone();
                        c.id = format!("tp-{}", rand_id());
                        c.x += offset;
                        c.y += offset;
                        new_tapes.push(c);
                    }
                }
                for tb in &layer.text_boxes {
                    if self.selection.text_ids.contains(&tb.id) {
                        let mut c = tb.clone();
                        c.id = format!("tb-{}", rand_id());
                        c.x += offset;
                        c.y += offset;
                        new_texts.push(c);
                    }
                }
                self.selection.clear();
                for s in &new_strokes {
                    self.selection.stroke_ids.insert(s.id.clone());
                }
                for sh in &new_shapes {
                    self.selection.shape_ids.insert(sh.id.clone());
                }
                for tp in &new_tapes {
                    self.selection.tape_ids.insert(tp.id.clone());
                }
                for tb in &new_texts {
                    self.selection.text_ids.insert(tb.id.clone());
                }
                layer.strokes.extend(new_strokes);
                layer.shapes.extend(new_shapes);
                layer.tapes.extend(new_tapes);
                layer.text_boxes.extend(new_texts);
                self.dirty = true;
            }
        }
        self.recompute_selection_bounds();
    }

    pub fn delete_selection(&mut self) {
        if self.selection.is_empty() || self.active_layer_is_locked() {
            return;
        }
        self.push_undo();
        if let Some(page) = self.doc.pages.get_mut(self.active_page_idx) {
            if let Some(layer) = page.active_layer_mut() {
                layer
                    .strokes
                    .retain(|s| !self.selection.stroke_ids.contains(&s.id));
                layer
                    .shapes
                    .retain(|sh| !self.selection.shape_ids.contains(&sh.id));
                layer
                    .tapes
                    .retain(|tp| !self.selection.tape_ids.contains(&tp.id));
                layer
                    .text_boxes
                    .retain(|tb| !self.selection.text_ids.contains(&tb.id));
                self.selection.clear();
                self.dirty = true;
            }
        }
    }
}

pub fn point_to_segment_dist_sq(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-6 {
        let dx = p[0] - a[0];
        let dy = p[1] - a[1];
        return dx * dx + dy * dy;
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len_sq).clamp(0.0, 1.0);
    let cx = a[0] + abx * t;
    let cy = a[1] + aby * t;
    let dx = p[0] - cx;
    let dy = p[1] - cy;
    dx * dx + dy * dy
}

fn stroke_hits_circle(stroke: &VectorStroke, pt: [f32; 2], radius: f32) -> bool {
    let hit_r = radius + stroke.base_width * 0.5;
    let r_sq = hit_r * hit_r;
    if stroke.points.len() == 1 {
        let p = stroke.points[0];
        let dx = p.x - pt[0];
        let dy = p.y - pt[1];
        return dx * dx + dy * dy <= r_sq;
    }
    stroke
        .points
        .windows(2)
        .any(|w| point_to_segment_dist_sq(pt, [w[0].x, w[0].y], [w[1].x, w[1].y]) <= r_sq)
}

fn shape_hits_circle(
    kind: &ShapeKind,
    filled: bool,
    stroke_width: f32,
    pt: [f32; 2],
    radius: f32,
) -> bool {
    let hit_r = radius + stroke_width * 0.5;
    let r_sq = hit_r * hit_r;
    match kind {
        ShapeKind::Line { from, to, .. } => point_to_segment_dist_sq(pt, *from, *to) <= r_sq,
        ShapeKind::Rectangle {
            x,
            y,
            width,
            height,
            ..
        } => {
            if filled
                && pt[0] >= *x - radius
                && pt[0] <= x + width + radius
                && pt[1] >= *y - radius
                && pt[1] <= y + height + radius
            {
                return true;
            }
            let (x2, y2) = (x + width, y + height);
            let edges = [
                ([*x, *y], [x2, *y]),
                ([x2, *y], [x2, y2]),
                ([x2, y2], [*x, y2]),
                ([*x, y2], [*x, *y]),
            ];
            edges
                .iter()
                .any(|(a, b)| point_to_segment_dist_sq(pt, *a, *b) <= r_sq)
        }
        ShapeKind::Ellipse { cx, cy, rx, ry } => {
            let rx = rx.max(1.0);
            let ry = ry.max(1.0);
            let nx = (pt[0] - cx) / rx;
            let ny = (pt[1] - cy) / ry;
            let norm = (nx * nx + ny * ny).sqrt();
            if filled && norm <= 1.0 + hit_r / rx.min(ry) {
                return true;
            }
            ((norm - 1.0).abs() * rx.min(ry)) <= hit_r
        }
        ShapeKind::Polygon { points } => {
            if points.len() < 2 {
                return false;
            }
            if filled && point_in_polygon(pt, points) {
                return true;
            }
            for i in 0..points.len() {
                let a = points[i];
                let b = points[(i + 1) % points.len()];
                if point_to_segment_dist_sq(pt, a, b) <= r_sq {
                    return true;
                }
            }
            false
        }
    }
}

/// Ray-casting point-in-polygon check used by the Lasso tool and filled-shape erasing.
pub fn point_in_polygon(pt: [f32; 2], polygon: &[[f32; 2]]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let xi = polygon[i][0];
        let yi = polygon[i][1];
        let xj = polygon[j][0];
        let yj = polygon[j][1];
        let intersect = ((yi > pt[1]) != (yj > pt[1]))
            && (pt[0] < (xj - xi) * (pt[1] - yi) / ((yj - yi).abs().max(1e-6) * (yj - yi).signum()) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Compute a crisp filled triangle arrowhead at `to` pointing from `from`.
pub fn compute_arrow_head(from: [f32; 2], to: [f32; 2], stroke_width: f32) -> Option<[[f32; 2]; 3]> {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let len = (dx * dx + dy * dy).sqrt();
    if len < 4.0 {
        return None;
    }
    let ux = dx / len;
    let uy = dy / len;
    let head_len = (stroke_width * 4.2).clamp(11.0, 28.0).min(len * 0.65);
    let head_w = head_len * 0.48;
    let bx = to[0] - ux * head_len;
    let by = to[1] - uy * head_len;
    let px = -uy * head_w;
    let py = ux * head_w;
    Some([to, [bx + px, by + py], [bx - px, by - py]])
}

pub(super) fn rand_id() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    nanos ^ LOCAL_ID_SEQ.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9e3779b97f4a7c15)
}

/// Catmull-Rom 4-subdivision smooth spline interpolation with interpolated stylus pressure.
pub fn smooth_stroke_points(points: &[StrokePoint]) -> Vec<StrokePoint> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len() * 4);
    for i in 0..(points.len() - 1) {
        let p0 = points[i.saturating_sub(1)];
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = points[(i + 2).min(points.len() - 1)];
        for step in 0..4 {
            let t = step as f32 / 4.0;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.x)
                    + (-p0.x + p2.x) * t
                    + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                    + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
            let y = 0.5
                * ((2.0 * p1.y)
                    + (-p0.y + p2.y) * t
                    + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                    + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
            let pressure = p1.pressure + (p2.pressure - p1.pressure) * t;
            out.push(StrokePoint::new(x, y, pressure, p1.timestamp_ms));
        }
    }
    if let Some(&last) = points.last() {
        out.push(last);
    }
    out
}

pub fn resolve_unique_drawing_path(vault_root: &Path, title: &str) -> String {
    resolve_unique_drawing_path_in_folder(vault_root, None, title)
}

pub fn resolve_unique_drawing_path_in_folder(
    vault_root: &Path,
    folder: Option<&str>,
    title: &str,
) -> String {
    let base: String = title
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = if base.trim().is_empty() {
        "Untitled".to_string()
    } else {
        base.trim().to_string()
    };
    let prefix = match folder.map(|f| f.trim().trim_matches('/')) {
        Some(f) if !f.is_empty() => format!("{f}/"),
        _ => String::new(),
    };
    let candidate = format!("{prefix}{stem}.drawing");
    if !vault_root.join(&candidate).exists() {
        return candidate;
    }
    for n in 2..1000 {
        let numbered = format!("{prefix}{stem} ({n}).drawing");
        if !vault_root.join(&numbered).exists() {
            return numbered;
        }
    }
    format!("{prefix}{stem}.drawing")
}
