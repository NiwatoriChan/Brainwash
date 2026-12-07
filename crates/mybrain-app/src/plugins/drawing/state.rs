//! Shared types, color conversions, and geometry helpers for the Drawing Documents plugin.

use std::time::Instant;
use eframe::egui::{pos2, Color32, Pos2};
use mybrain_core::drawing::{NotefulShape, RgbaColor, ShapeKind, VectorStroke};

/// Currently selected tool in the Drawing palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTool {
    Pen,
    Highlighter,
    Eraser,
    Tape,
    Lasso,
    Shape,
    Text,
    Laser,
    Hand,
}

/// Eraser operating mode matching Noteful.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EraserMode {
    WholeStroke,
    Segment,
}

/// Action performed when the stylus barrel / secondary button is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StylusButtonAction {
    QuickEraser,
    QuickLasso,
}

/// Shape kind selected in the shape tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeToolKind {
    Line,
    Arrow,
    Rectangle,
    Ellipse,
}

/// Supported export file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Drawing,
    Svg,
    Png,
}

/// A glowing point in the laser pointer presentation trail.
#[derive(Debug, Clone)]
pub(super) struct LaserPoint {
    pub pos: Pos2,
    pub created: Instant,
}

/// Cached inspection metadata for the Import PDF modal.
#[derive(Debug, Clone)]
pub(super) struct PdfInspectCache {
    pub path: String,
    pub exists: bool,
    pub info: Option<(usize, [f32; 2])>,
}

/// Result delivered from background PDF rasterization workers.
pub(super) type PdfRasterMessage = ((String, usize), Option<(usize, usize, Vec<u8>)>);

/// Convert `RgbaColor` to unmultiplied egui `Color32`.
pub(super) fn rgba_to_color32(c: RgbaColor) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Convert egui `Color32` back to `RgbaColor`.
pub(super) fn color32_to_rgba(c: Color32) -> RgbaColor {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    RgbaColor::new(r, g, b, a)
}

/// Adjust ink/shape/text colors cleanly for Night Mode.
pub(super) fn night_adjusted_color(c: RgbaColor, night_mode: bool) -> RgbaColor {
    if night_mode && c == RgbaColor::BLACK {
        RgbaColor::WHITE
    } else {
        c
    }
}

/// Shortest Euclidean distance from point `p` to line segment `ab`.
pub fn point_to_segment_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq <= f32::EPSILON {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (p - proj).length()
}

/// Standard ray-casting point-in-polygon test.
pub fn point_in_polygon(pt: Pos2, polygon: &[Pos2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let pi = polygon[i];
        let pj = polygon[j];
        let intersects = ((pi.y > pt.y) != (pj.y > pt.y))
            && (pt.x < (pj.x - pi.x) * (pt.y - pi.y) / ((pj.y - pi.y) + 1e-6) + pi.x);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Check if an element's `[min_x, min_y, max_x, max_y]` bounding box is inside `polygon`.
pub fn bounds_in_polygon(bounds: [f32; 4], polygon: &[Pos2]) -> bool {
    let cx = (bounds[0] + bounds[2]) * 0.5;
    let cy = (bounds[1] + bounds[3]) * 0.5;
    let candidates = [
        pos2(cx, cy),
        pos2(bounds[0], bounds[1]),
        pos2(bounds[2], bounds[1]),
        pos2(bounds[2], bounds[3]),
        pos2(bounds[0], bounds[3]),
    ];
    candidates.iter().any(|&p| point_in_polygon(p, polygon))
}

/// Check if any point (or centroid) of a stroke lies inside `polygon`.
pub fn stroke_in_polygon(stroke: &VectorStroke, polygon: &[Pos2]) -> bool {
    if stroke.points.is_empty() {
        return false;
    }
    if stroke.points.iter().any(|pt| point_in_polygon(pos2(pt.x, pt.y), polygon)) {
        return true;
    }
    if let Some(b) = stroke.bounding_box() {
        return point_in_polygon(pos2((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5), polygon);
    }
    false
}

/// Translate a `NotefulShape` in page coordinates by `(dx, dy)`.
pub fn translate_shape(shape: &mut NotefulShape, dx: f32, dy: f32) {
    match &mut shape.kind {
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

/// Check whether two `[min_x, min_y, max_x, max_y]` AABBs intersect.
pub fn rect_intersects(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}
