//! Vector shape rendering for paper templates, strokes, shapes, arrowheads, previews, and overlays.

use mybrain_core::drawing::{
    BackgroundTemplate, NotefulPage, NotefulShape, PaperColor, ShapeKind, StrokeToolKind,
};
use rune::{Color, LineCap, Shape};

use crate::modules::drawing::state::{ActiveTool, DrawingModule};
use crate::modules::drawing::stroke::{compute_arrow_head, smooth_stroke_points};
use crate::theme::{self, Tokens};

impl DrawingModule {
    /// Render the active page's paper template using zero-alloc `Shape::segment` primitives.
    pub(super) fn build_template_shape(
        &self,
        page: &NotefulPage,
        pw: f32,
        ph: f32,
        t: &Tokens,
    ) -> Shape {
        let mut s = Shape::new();
        let is_dark = self.night_mode || page.paper_color == PaperColor::Dark;
        let line_col = if is_dark {
            theme::rgba(255, 255, 255, 34)
        } else {
            theme::rgba(100, 116, 139, 58)
        };
        let major_col = if is_dark {
            theme::rgba(255, 255, 255, 62)
        } else {
            theme::rgba(71, 85, 105, 92)
        };

        match &page.template {
            BackgroundTemplate::Blank => {}
            BackgroundTemplate::Ruled { spacing, margin } => {
                let sp = spacing.max(10.0);
                let mut y = sp * 2.0;
                while y < ph - sp * 0.5 {
                    s = s.segment([0.0, y], [pw, y], 0.85, LineCap::Butt, line_col);
                    y += sp;
                }
                if *margin {
                    s = s.segment(
                        [68.0, 0.0],
                        [68.0, ph],
                        1.0,
                        LineCap::Butt,
                        theme::rgba(235, 87, 87, if is_dark { 105 } else { 88 }),
                    );
                }
            }
            BackgroundTemplate::Grid { spacing } => {
                let sp = spacing.max(10.0);
                let mut x = sp;
                let mut xi = 1usize;
                while x < pw {
                    let is_major = xi.is_multiple_of(4);
                    let col = if is_major { major_col } else { line_col };
                    let w = if is_major { 1.0 } else { 0.65 };
                    s = s.segment([x, 0.0], [x, ph], w, LineCap::Butt, col);
                    x += sp;
                    xi += 1;
                }
                let mut y = sp;
                let mut yi = 1usize;
                while y < ph {
                    let is_major = yi.is_multiple_of(4);
                    let col = if is_major { major_col } else { line_col };
                    let w = if is_major { 1.0 } else { 0.65 };
                    s = s.segment([0.0, y], [pw, y], w, LineCap::Butt, col);
                    y += sp;
                    yi += 1;
                }
            }
            BackgroundTemplate::Dotted { spacing } => {
                let sp = spacing.max(12.0);
                let mut x = sp;
                while x < pw - sp * 0.3 {
                    let mut y = sp;
                    while y < ph - sp * 0.3 {
                        s = s.segment([x, y], [x, y], 2.2, LineCap::Round, major_col);
                        y += sp;
                    }
                    x += sp;
                }
            }
            BackgroundTemplate::Cornell {
                summary_height,
                cue_width,
            } => {
                let top_h = 64.0;
                let sum_y = (ph - *summary_height).max(top_h + 120.0);
                let cue_x = (*cue_width).clamp(80.0, pw * 0.45);
                s = s
                    .segment([0.0, top_h], [pw, top_h], 1.25, LineCap::Butt, major_col)
                    .segment([cue_x, top_h], [cue_x, sum_y], 1.25, LineCap::Butt, t.accent.alpha(0.55))
                    .segment([0.0, sum_y], [pw, sum_y], 1.25, LineCap::Butt, t.accent.alpha(0.55));
                let mut y = top_h + 28.0;
                while y < sum_y - 8.0 {
                    s = s.segment([cue_x + 10.0, y], [pw - 18.0, y], 0.8, LineCap::Butt, line_col);
                    y += 28.0;
                }
            }
            BackgroundTemplate::TwoColumn { divider } => {
                let cx = (pw * divider.clamp(0.25, 0.75)).round();
                s = s.segment([cx, 36.0], [cx, ph - 36.0], 1.2, LineCap::Butt, major_col);
                let mut y = 56.0;
                while y < ph - 36.0 {
                    s = s
                        .segment([28.0, y], [cx - 18.0, y], 0.75, LineCap::Butt, line_col)
                        .segment([cx + 18.0, y], [pw - 28.0, y], 0.75, LineCap::Butt, line_col);
                    y += 28.0;
                }
            }
            BackgroundTemplate::ThreeColumn => {
                let c1 = pw / 3.0;
                let c2 = pw * 2.0 / 3.0;
                s = s
                    .segment([c1, 36.0], [c1, ph - 36.0], 1.1, LineCap::Butt, major_col)
                    .segment([c2, 36.0], [c2, ph - 36.0], 1.1, LineCap::Butt, major_col);
                let mut y = 56.0;
                while y < ph - 36.0 {
                    s = s
                        .segment([20.0, y], [c1 - 12.0, y], 0.75, LineCap::Butt, line_col)
                        .segment([c1 + 12.0, y], [c2 - 12.0, y], 0.75, LineCap::Butt, line_col)
                        .segment([c2 + 12.0, y], [pw - 20.0, y], 0.75, LineCap::Butt, line_col);
                    y += 28.0;
                }
            }
            BackgroundTemplate::MusicStaff { staves } => {
                let count = (*staves).clamp(4, 14);
                let top_pad = 64.0;
                let usable = (ph - top_pad * 2.0).max(200.0);
                let block_h = usable / count as f32;
                let line_gap = (block_h * 0.11).clamp(6.0, 9.5);
                for i in 0..count {
                    let y0 = top_pad + i as f32 * block_h;
                    for line_idx in 0..5 {
                        let y = y0 + line_idx as f32 * line_gap;
                        s = s.segment([42.0, y], [pw - 42.0, y], 0.85, LineCap::Butt, major_col);
                    }
                    let y_end = y0 + 4.0 * line_gap;
                    s = s
                        .segment([42.0, y0], [42.0, y_end], 1.2, LineCap::Butt, major_col)
                        .segment([pw - 42.0, y0], [pw - 42.0, y_end], 1.2, LineCap::Butt, major_col);
                }
            }
            BackgroundTemplate::Storyboard { frames } => {
                let total = (*frames).clamp(2, 12);
                let cols = 2usize;
                let rows = total.div_ceil(cols);
                let pad_x = 36.0;
                let pad_y = 44.0;
                let gap = 22.0;
                let fw = (pw - pad_x * 2.0 - gap) / cols as f32;
                let fh = ((ph - pad_y * 2.0 - gap * (rows.saturating_sub(1)) as f32) / rows as f32)
                    .max(60.0);
                for idx in 0..total {
                    let r = idx / cols;
                    let c = idx % cols;
                    let x = pad_x + c as f32 * (fw + gap);
                    let y = pad_y + r as f32 * (fh + gap);
                    let box_h = fh - 26.0;
                    s = s
                        .stroke_with(
                            vec![[x, y], [x + fw, y], [x + fw, y + box_h], [x, y + box_h]],
                            true,
                            1.25,
                            LineCap::Round,
                            major_col,
                        )
                        .segment([x, y + fh - 16.0], [x + fw, y + fh - 16.0], 0.8, LineCap::Butt, line_col)
                        .segment([x, y + fh - 4.0], [x + fw, y + fh - 4.0], 0.8, LineCap::Butt, line_col);
                }
            }
        }
        s.view_box(pw, ph)
    }

    /// Build highlighter layer (rendered beneath ink) and main ink/shapes/previews layer.
    pub(super) fn build_layer_shapes(
        &self,
        page: &NotefulPage,
        pw: f32,
        ph: f32,
        t: &Tokens,
    ) -> (Shape, Shape) {
        let mut hl_shape = Shape::new();
        let mut ink_shape = Shape::new();

        for layer in &page.layers {
            if !layer.visible {
                continue;
            }
            let op = layer.opacity.clamp(0.05, 1.0);
            for stroke in &layer.strokes {
                let smooth = if stroke.is_straight || stroke.points.len() <= 2 {
                    stroke.points.clone()
                } else {
                    smooth_stroke_points(&stroke.points)
                };
                let base_c = self.rgba_to_rune(stroke.color, stroke.tool == StrokeToolKind::Pen);
                let c = base_c.alpha(base_c.a * op);
                if stroke.tool == StrokeToolKind::Highlighter {
                    let pts: Vec<[f32; 2]> = smooth.iter().map(|p| [p.x, p.y]).collect();
                    if pts.len() >= 2 {
                        hl_shape = hl_shape.stroke_with(
                            pts,
                            false,
                            stroke.base_width,
                            LineCap::Butt,
                            c,
                        );
                    }
                } else if smooth.len() >= 2 {
                    if stroke.pen_type == mybrain_core::drawing::PenType::Ballpoint {
                        let pts: Vec<[f32; 2]> = smooth.iter().map(|p| [p.x, p.y]).collect();
                        ink_shape = ink_shape.stroke(pts, stroke.base_width, c);
                    } else {
                        for win in smooth.windows(2) {
                            let w = (stroke.base_width * (win[0].pressure + win[1].pressure) * 0.5)
                                .clamp(0.8, 36.0);
                            ink_shape = ink_shape.segment(
                                [win[0].x, win[0].y],
                                [win[1].x, win[1].y],
                                w,
                                LineCap::Round,
                                c,
                            );
                        }
                    }
                } else if let Some(p) = smooth.first() {
                    ink_shape = ink_shape.segment(
                        [p.x, p.y],
                        [p.x, p.y],
                        stroke.base_width,
                        LineCap::Round,
                        c,
                    );
                }
            }

            for sh in &layer.shapes {
                ink_shape = self.draw_noteful_shape(ink_shape, sh, op);
            }
        }

        // Live in-progress stroke preview
        if let Some(ref cur_pts) = self.in_progress_stroke {
            if cur_pts.len() >= 2 {
                if self.active_tool == ActiveTool::Highlighter {
                    let pts: Vec<[f32; 2]> = cur_pts.iter().map(|p| [p.x, p.y]).collect();
                    hl_shape = hl_shape.stroke_with(
                        pts,
                        false,
                        self.highlighter_width,
                        LineCap::Butt,
                        self.rgba_to_rune(self.highlighter_color, false),
                    );
                } else {
                    let c = self.rgba_to_rune(self.pen_color, true);
                    for win in cur_pts.windows(2) {
                        let w = (self.pen_width * (win[0].pressure + win[1].pressure) * 0.5)
                            .clamp(0.8, 36.0);
                        ink_shape = ink_shape.segment(
                            [win[0].x, win[0].y],
                            [win[1].x, win[1].y],
                            w,
                            LineCap::Round,
                            c,
                        );
                    }
                }
            }
        }

        // Live Shape drag preview
        if let (Some(a), Some(b)) = (self.shape_drag_start, self.shape_drag_end) {
            let kind = self.build_shape_kind(a, b, self.shape_drag_constrain);
            let fill = self.shape_filled.then(|| {
                mybrain_core::drawing::RgbaColor::new(
                    self.shape_color.r,
                    self.shape_color.g,
                    self.shape_color.b,
                    56,
                )
            });
            let preview = NotefulShape {
                id: String::new(),
                kind,
                stroke_color: self.shape_color,
                fill_color: fill,
                stroke_width: self.shape_width,
            };
            ink_shape = self.draw_noteful_shape(ink_shape, &preview, 0.85);
        }

        // Live Study Tape drag preview
        if let (Some(a), Some(b)) = (self.tape_drag_start, self.tape_drag_end) {
            let x = a[0].min(b[0]);
            let y = a[1].min(b[1]);
            let w = (b[0] - a[0]).abs().max(48.0);
            let h = (b[1] - a[1]).abs().max(self.tape_height);
            let tc = self.rgba_to_rune(self.tape_color, false);
            ink_shape = ink_shape
                .rounded_rect([x, y, w, h], 4.0, tc.alpha(0.65))
                .stroke_with(
                    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
                    true,
                    1.5,
                    LineCap::Round,
                    t.accent,
                );
        }

        // Live Lasso loop preview
        if self.lasso_polygon.len() >= 2 {
            ink_shape = ink_shape.stroke_with(
                self.lasso_polygon.clone(),
                true,
                1.6,
                LineCap::Round,
                t.accent.alpha(0.9),
            );
            let mut pts_fill = self.lasso_polygon.clone();
            if pts_fill.len() >= 3 {
                pts_fill.push(pts_fill[0]);
                ink_shape = ink_shape.fill(pts_fill, t.accent.alpha(0.10));
            }
        }

        // Active Lasso selection bounding box with corner handles
        if let Some([x1, y1, x2, y2]) = self.selection.bounds {
            let pad = 6.0;
            let bx1 = x1 - pad;
            let by1 = y1 - pad;
            let bx2 = x2 + pad;
            let by2 = y2 + pad;
            ink_shape = ink_shape
                .rounded_rect([bx1, by1, bx2 - bx1, by2 - by1], 4.0, t.accent.alpha(0.08))
                .stroke_with(
                    vec![[bx1, by1], [bx2, by1], [bx2, by2], [bx1, by2]],
                    true,
                    1.5,
                    LineCap::Round,
                    t.accent,
                );
            for corner in [[bx1, by1], [bx2, by1], [bx2, by2], [bx1, by2]] {
                ink_shape = ink_shape
                    .segment(corner, corner, 8.0, LineCap::Round, t.accent)
                    .segment(corner, corner, 4.5, LineCap::Round, Color::WHITE);
            }
        }

        // Live Eraser cursor ring
        if self.active_tool == ActiveTool::Eraser {
            if let Some(pt) = self.cursor_page_pt {
                let r = self.eraser_size.max(4.0);
                let ring: Vec<[f32; 2]> = (0..=24)
                    .map(|i| {
                        let a = (i as f32 / 24.0) * std::f32::consts::TAU;
                        [pt[0] + r * a.cos(), pt[1] + r * a.sin()]
                    })
                    .collect();
                ink_shape = ink_shape.stroke_with(
                    ring,
                    true,
                    1.2,
                    LineCap::Round,
                    theme::rgb(239, 68, 68).alpha(0.8),
                );
            }
        }

        // Glowing fading Laser pointer trail
        for win in self.laser_trail.windows(2) {
            let age = win[1].created.elapsed().as_secs_f32() / 0.8;
            let a = (1.0 - age).clamp(0.0, 1.0);
            ink_shape = ink_shape
                .segment(
                    win[0].pos,
                    win[1].pos,
                    8.0 * a + 2.0,
                    LineCap::Round,
                    theme::rgb(239, 68, 68).alpha(a * 0.35),
                )
                .segment(
                    win[0].pos,
                    win[1].pos,
                    3.0 * a + 1.0,
                    LineCap::Round,
                    theme::rgb(255, 110, 110).alpha(a),
                );
        }

        (hl_shape.view_box(pw, ph), ink_shape.view_box(pw, ph))
    }

    fn draw_noteful_shape(&self, mut s: Shape, sh: &NotefulShape, layer_opacity: f32) -> Shape {
        let stroke_c = self
            .rgba_to_rune(sh.stroke_color, true)
            .alpha(self.rgba_to_rune(sh.stroke_color, true).a * layer_opacity);
        let fill_c = sh.fill_color.map(|fc| {
            let base = self.rgba_to_rune(fc, false);
            base.alpha(base.a * layer_opacity)
        });

        match &sh.kind {
            ShapeKind::Line { from, to, arrow } => {
                s = s.segment(*from, *to, sh.stroke_width, LineCap::Round, stroke_c);
                if *arrow {
                    if let Some([tip, left, right]) =
                        compute_arrow_head(*from, *to, sh.stroke_width)
                    {
                        s = s.fill(vec![tip, left, right], stroke_c);
                    }
                }
            }
            ShapeKind::Rectangle {
                x,
                y,
                width,
                height,
                corner_radius,
            } => {
                if let Some(fc) = fill_c {
                    s = s.rounded_rect([*x, *y, *width, *height], *corner_radius, fc);
                }
                let r = (*corner_radius).min(width.abs() * 0.5).min(height.abs() * 0.5);
                if r > 0.5 {
                    let pts = rounded_rect_points(*x, *y, *width, *height, r);
                    s = s.stroke_with(pts, true, sh.stroke_width, LineCap::Round, stroke_c);
                } else {
                    let (x1, y1, x2, y2) = (*x, *y, x + width, y + height);
                    s = s.stroke_with(
                        vec![[x1, y1], [x2, y1], [x2, y2], [x1, y2]],
                        true,
                        sh.stroke_width,
                        LineCap::Round,
                        stroke_c,
                    );
                }
            }
            ShapeKind::Ellipse { cx, cy, rx, ry } => {
                let pts: Vec<[f32; 2]> = (0..=40)
                    .map(|i| {
                        let a = (i as f32 / 40.0) * std::f32::consts::TAU;
                        [cx + rx * a.cos(), cy + ry * a.sin()]
                    })
                    .collect();
                if let Some(fc) = fill_c {
                    s = s.fill(pts.clone(), fc);
                }
                s = s.stroke_with(pts, true, sh.stroke_width, LineCap::Round, stroke_c);
            }
            ShapeKind::Polygon { points } => {
                if points.len() >= 2 {
                    if let Some(fc) = fill_c {
                        s = s.fill(points.clone(), fc);
                    }
                    s = s.stroke_with(points.clone(), true, sh.stroke_width, LineCap::Round, stroke_c);
                }
            }
        }
        s
    }
}

fn rounded_rect_points(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<[f32; 2]> {
    let segs = 5usize;
    let mut pts = Vec::with_capacity((segs + 1) * 4);
    let corners = [
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2, 0.0),
        (x + w - r, y + h - r, 0.0, std::f32::consts::FRAC_PI_2),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (x + r, y + r, std::f32::consts::PI, std::f32::consts::PI * 1.5),
    ];
    for (cx, cy, a0, a1) in corners {
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    pts
}
