//! Stroke smoothing, pressure curves, eraser hit-testing, and path helpers.

use std::path::Path;

use mybrain_core::drawing::{PenType, ShapeKind, StrokePoint, StrokeToolKind};

use crate::modules::drawing::state::DrawingModule;

impl DrawingModule {
    pub fn compute_pressure(&self, speed_px_per_sec: f32) -> f32 {
        match self.pen_type {
            PenType::Ballpoint => 1.0,
            PenType::Fountain => (1.15 - (speed_px_per_sec / 1800.0)).clamp(0.45, 1.15),
            PenType::Brush => (1.6 - (speed_px_per_sec / 900.0)).clamp(0.35, 1.6),
        }
    }

    pub fn erase_at_point(&mut self, page_pt: [f32; 2]) -> bool {
        let radius = self.eraser_size.max(4.0);
        let r_sq = radius * radius;
        let hl_only = self.erase_highlight_only;
        let erase_tapes = self.erase_tapes;
        let erase_shapes = self.erase_shapes;

        let Some(page) = self.doc.pages.get_mut(self.active_page_idx) else {
            return false;
        };
        let mut removed = false;
        if let Some(layer) = page.active_layer_mut() {
            let before = layer.strokes.len();
            layer.strokes.retain(|stroke| {
                if hl_only && stroke.tool != StrokeToolKind::Highlighter {
                    return true;
                }
                !stroke.points.iter().any(|p| {
                    let dx = p.x - page_pt[0];
                    let dy = p.y - page_pt[1];
                    dx * dx + dy * dy <= r_sq
                })
            });
            if layer.strokes.len() != before {
                removed = true;
            }
            if erase_shapes {
                let sb = layer.shapes.len();
                layer.shapes.retain(|sh| {
                    let (min_x, min_y, max_x, max_y) = match &sh.kind {
                        ShapeKind::Line { from, to, .. } => (
                            from[0].min(to[0]),
                            from[1].min(to[1]),
                            from[0].max(to[0]),
                            from[1].max(to[1]),
                        ),
                        ShapeKind::Rectangle {
                            x,
                            y,
                            width,
                            height,
                            ..
                        } => (*x, *y, x + width, y + height),
                        ShapeKind::Ellipse { cx, cy, rx, ry } => {
                            (cx - rx, cy - ry, cx + rx, cy + ry)
                        }
                        ShapeKind::Polygon { points } => {
                            let mut bx = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                            for p in points {
                                bx.0 = bx.0.min(p[0]);
                                bx.1 = bx.1.min(p[1]);
                                bx.2 = bx.2.max(p[0]);
                                bx.3 = bx.3.max(p[1]);
                            }
                            bx
                        }
                    };
                    !(page_pt[0] >= min_x - radius
                        && page_pt[0] <= max_x + radius
                        && page_pt[1] >= min_y - radius
                        && page_pt[1] <= max_y + radius)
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
            self.dirty = true;
        }
        removed
    }
}

pub(super) fn rand_id() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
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
