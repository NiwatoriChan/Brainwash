//! Vector rendering for paper templates, strokes, shapes, text boxes, study tapes,
//! plus standalone SVG and PNG exporters.

use std::fmt::Write as _;

use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke};
use image::{Rgba, RgbaImage};
use mybrain_core::drawing::{
    BackgroundTemplate, NotefulPage, NotefulShape, NotefulTape, NotefulTextBox, PaperColor,
    RgbaColor, ShapeKind, StrokeToolKind, VectorStroke,
};

use crate::theme::Tokens;

use super::state::night_adjusted_color;
use super::DrawingPlugin;

impl DrawingPlugin {
    /// Render Paper Template background vector grid/lines.
    pub(super) fn draw_template_background(
        painter: &egui::Painter,
        rect: Rect,
        template: &BackgroundTemplate,
        zoom: f32,
        night_mode: bool,
    ) {
        let line_color = if night_mode {
            Color32::from_rgb(45, 47, 52)
        } else {
            Color32::from_rgb(222, 226, 230)
        };
        let margin_color = if night_mode {
            Color32::from_rgb(120, 50, 50)
        } else {
            Color32::from_rgb(248, 113, 113)
        };

        match template {
            BackgroundTemplate::Blank => {}
            BackgroundTemplate::Ruled { spacing, margin } => {
                let scaled_spacing = (*spacing * zoom).max(4.0);
                let mut y = rect.min.y + 40.0 * zoom;
                while y < rect.max.y - 20.0 * zoom {
                    painter.line_segment(
                        [pos2(rect.min.x + 20.0 * zoom, y), pos2(rect.max.x - 20.0 * zoom, y)],
                        Stroke::new(1.0, line_color),
                    );
                    y += scaled_spacing;
                }
                if *margin {
                    let margin_x = rect.min.x + 60.0 * zoom;
                    painter.line_segment(
                        [pos2(margin_x, rect.min.y + 20.0 * zoom), pos2(margin_x, rect.max.y - 20.0 * zoom)],
                        Stroke::new(1.0, margin_color),
                    );
                }
            }
            BackgroundTemplate::Grid { spacing } => {
                let s = (*spacing * zoom).max(4.0);
                let mut x = rect.min.x + s;
                while x < rect.max.x {
                    painter.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], Stroke::new(0.5, line_color));
                    x += s;
                }
                let mut y = rect.min.y + s;
                while y < rect.max.y {
                    painter.line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], Stroke::new(0.5, line_color));
                    y += s;
                }
            }
            BackgroundTemplate::Dotted { spacing } => {
                let s = (*spacing * zoom).max(4.0);
                let mut y = rect.min.y + s;
                while y < rect.max.y {
                    let mut x = rect.min.x + s;
                    while x < rect.max.x {
                        painter.circle_filled(pos2(x, y), (1.0 * zoom).max(0.75), line_color);
                        x += s;
                    }
                    y += s;
                }
            }
            BackgroundTemplate::Cornell { summary_height, cue_width } => {
                let cue_x = rect.min.x + *cue_width * zoom;
                let sum_y = rect.max.y - *summary_height * zoom;
                let top_y = rect.min.y + 45.0 * zoom;
                // Header line
                painter.line_segment(
                    [pos2(rect.min.x + 10.0 * zoom, top_y), pos2(rect.max.x - 10.0 * zoom, top_y)],
                    Stroke::new(1.5, line_color),
                );
                // Ruled body lines
                let mut y = top_y + 28.0 * zoom;
                while y < sum_y - 8.0 * zoom {
                    painter.line_segment(
                        [pos2(rect.min.x + 14.0 * zoom, y), pos2(rect.max.x - 14.0 * zoom, y)],
                        Stroke::new(0.75, line_color),
                    );
                    y += 28.0 * zoom;
                }
                // Cue column divider
                painter.line_segment([pos2(cue_x, top_y), pos2(cue_x, sum_y)], Stroke::new(1.5, margin_color));
                // Summary divider
                painter.line_segment(
                    [pos2(rect.min.x + 10.0 * zoom, sum_y), pos2(rect.max.x - 10.0 * zoom, sum_y)],
                    Stroke::new(1.5, line_color),
                );
            }
            BackgroundTemplate::TwoColumn { divider } => {
                let div_ratio = divider.clamp(0.15, 0.85);
                let div_x = rect.min.x + rect.width() * div_ratio;
                let mut y = rect.min.y + 40.0 * zoom;
                let step = (28.0 * zoom).max(6.0);
                while y < rect.max.y - 20.0 * zoom {
                    painter.line_segment(
                        [pos2(rect.min.x + 20.0 * zoom, y), pos2(rect.max.x - 20.0 * zoom, y)],
                        Stroke::new(0.8, line_color),
                    );
                    y += step;
                }
                painter.line_segment(
                    [pos2(div_x, rect.min.y + 24.0 * zoom), pos2(div_x, rect.max.y - 20.0 * zoom)],
                    Stroke::new(1.5, margin_color),
                );
            }
            BackgroundTemplate::ThreeColumn => {
                let x1 = rect.min.x + rect.width() / 3.0;
                let x2 = rect.min.x + (rect.width() * 2.0) / 3.0;
                let mut y = rect.min.y + 40.0 * zoom;
                let step = (28.0 * zoom).max(6.0);
                while y < rect.max.y - 20.0 * zoom {
                    painter.line_segment(
                        [pos2(rect.min.x + 20.0 * zoom, y), pos2(rect.max.x - 20.0 * zoom, y)],
                        Stroke::new(0.8, line_color),
                    );
                    y += step;
                }
                painter.line_segment(
                    [pos2(x1, rect.min.y + 24.0 * zoom), pos2(x1, rect.max.y - 20.0 * zoom)],
                    Stroke::new(1.2, margin_color),
                );
                painter.line_segment(
                    [pos2(x2, rect.min.y + 24.0 * zoom), pos2(x2, rect.max.y - 20.0 * zoom)],
                    Stroke::new(1.2, margin_color),
                );
            }
            BackgroundTemplate::MusicStaff { staves } => {
                let count = (*staves).max(1);
                let pad_x = 32.0 * zoom;
                let top_pad = 40.0 * zoom;
                let usable_h = (rect.height() - top_pad - 24.0 * zoom).max(20.0);
                let staff_step = usable_h / count as f32;
                let line_gap = (6.0 * zoom).min(staff_step * 0.14);
                let staff_stroke = Stroke::new(0.9, line_color);
                for s in 0..count {
                    let y0 = rect.min.y + top_pad + s as f32 * staff_step;
                    for l in 0..5 {
                        let y = y0 + l as f32 * line_gap;
                        painter.line_segment(
                            [pos2(rect.min.x + pad_x, y), pos2(rect.max.x - pad_x, y)],
                            staff_stroke,
                        );
                    }
                    let y_end = y0 + 4.0 * line_gap;
                    painter.line_segment(
                        [pos2(rect.min.x + pad_x, y0), pos2(rect.min.x + pad_x, y_end)],
                        Stroke::new(1.2, line_color),
                    );
                    painter.line_segment(
                        [pos2(rect.max.x - pad_x, y0), pos2(rect.max.x - pad_x, y_end)],
                        Stroke::new(1.2, line_color),
                    );
                }
            }
            BackgroundTemplate::Storyboard { frames } => {
                let count = (*frames).max(2);
                let cols = 2usize;
                let rows = count.div_ceil(cols);
                let margin = 28.0 * zoom;
                let gap = 16.0 * zoom;
                let cell_w = ((rect.width() - margin * 2.0 - gap) / cols as f32).max(20.0);
                let cell_h = ((rect.height() - margin * 2.0 - gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(20.0);
                let box_stroke = Stroke::new(1.2, line_color);
                for idx in 0..count {
                    let col = idx % cols;
                    let row = idx / cols;
                    let x = rect.min.x + margin + col as f32 * (cell_w + gap);
                    let y = rect.min.y + margin + row as f32 * (cell_h + gap);
                    let frame_h = cell_h * 0.78;
                    let frame_rect = Rect::from_min_size(pos2(x, y), vec2(cell_w, frame_h));
                    painter.rect_stroke(frame_rect, CornerRadius::same(4), box_stroke, egui::StrokeKind::Inside);
                    let cap_y = y + frame_h + (cell_h - frame_h) * 0.55;
                    painter.line_segment([pos2(x, cap_y), pos2(x + cell_w, cap_y)], Stroke::new(0.8, line_color));
                }
            }
        }
    }

    /// Render a smooth vector stroke with Catmull-Rom spline interpolation.
    pub(crate) fn draw_smooth_stroke(
        painter: &egui::Painter,
        stroke: &VectorStroke,
        to_screen: impl Fn(Pos2) -> Pos2,
        zoom: f32,
        layer_opacity: f32,
        night_mode: bool,
    ) {
        if stroke.points.is_empty() {
            return;
        }
        let c = night_adjusted_color(stroke.color, night_mode);
        let color = Color32::from_rgba_unmultiplied(c.r, c.g, c.b, ((c.a as f32) * layer_opacity) as u8);

        if stroke.points.len() < 2 {
            let p = stroke.points[0];
            let sc = to_screen(pos2(p.x, p.y));
            painter.circle_filled(sc, (stroke.base_width * 0.5 * p.pressure * zoom).max(1.0), color);
            return;
        }

        // Check if stroke is uniform width (highlighter or nearly-constant pressure)
        let (min_p, max_p) = stroke
            .points
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(mn, mx), p| {
                (mn.min(p.pressure), mx.max(p.pressure))
            });
        let uniform = stroke.tool == StrokeToolKind::Highlighter || (max_p - min_p) < 0.05;

        let pts: Vec<Pos2> = stroke.points.iter().map(|p| to_screen(pos2(p.x, p.y))).collect();
        let mut subdivided = Vec::with_capacity(pts.len() * 4);
        let mut widths = Vec::with_capacity(pts.len() * 4);

        subdivided.push(pts[0]);
        widths.push((stroke.base_width * stroke.points[0].pressure * zoom).max(1.0));

        for i in 0..pts.len() - 1 {
            let p0 = if i > 0 { pts[i - 1] } else { pts[i] };
            let p1 = pts[i];
            let p2 = pts[i + 1];
            let p3 = if i + 2 < pts.len() { pts[i + 2] } else { p2 };

            let pr1 = stroke.points[i].pressure;
            let pr2 = stroke.points[i + 1].pressure;

            for step in 1..=4 {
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
                subdivided.push(pos2(x, y));

                let seg_pressure = pr1 + (pr2 - pr1) * t;
                widths.push((stroke.base_width * seg_pressure * zoom).max(1.0));
            }
        }

        if uniform {
            // Single continuous polyline prevents alpha-overlap dots on highlighters
            let avg_p = (min_p + max_p) * 0.5;
            let width = (stroke.base_width * avg_p * zoom).max(1.0);
            painter.add(egui::Shape::line(subdivided, Stroke::new(width, color)));
        } else {
            for i in 1..subdivided.len() {
                let w = widths[i];
                painter.line_segment([subdivided[i - 1], subdivided[i]], Stroke::new(w, color));
                if w > 2.5 {
                    painter.circle_filled(subdivided[i], w * 0.5, color);
                }
            }
        }
    }

    /// Render a geometric shape (with fill support and true ellipse geometry).
    pub(super) fn draw_shape(
        painter: &egui::Painter,
        shape: &NotefulShape,
        to_screen: impl Fn(Pos2) -> Pos2,
        zoom: f32,
        layer_opacity: f32,
        night_mode: bool,
    ) {
        let c = night_adjusted_color(shape.stroke_color, night_mode);
        let stroke_color = Color32::from_rgba_unmultiplied(c.r, c.g, c.b, ((c.a as f32) * layer_opacity) as u8);
        let stroke = Stroke::new((shape.stroke_width * zoom).max(1.0), stroke_color);
        let fill_color = shape.fill_color.map(|fc| {
            Color32::from_rgba_unmultiplied(fc.r, fc.g, fc.b, ((fc.a as f32) * layer_opacity) as u8)
        });

        match &shape.kind {
            ShapeKind::Line { from, to, arrow } => {
                let p1 = to_screen(pos2(from[0], from[1]));
                let p2 = to_screen(pos2(to[0], to[1]));
                painter.line_segment([p1, p2], stroke);
                if *arrow && (p2 - p1).length_sq() > 1.0 {
                    let dir = (p2 - p1).normalized();
                    let normal = vec2(-dir.y, dir.x);
                    let arrow_len = 12.0 * zoom;
                    let a1 = p2 - dir * arrow_len + normal * (arrow_len * 0.5);
                    let a2 = p2 - dir * arrow_len - normal * (arrow_len * 0.5);
                    painter.line_segment([p2, a1], stroke);
                    painter.line_segment([p2, a2], stroke);
                }
            }
            ShapeKind::Rectangle { x, y, width, height, corner_radius } => {
                let p1 = to_screen(pos2(*x, *y));
                let p2 = to_screen(pos2(*x + *width, *y + *height));
                let r = Rect::from_min_max(p1, p2);
                let cr = CornerRadius::same((*corner_radius * zoom).clamp(0.0, 255.0) as u8);
                if let Some(fc) = fill_color {
                    painter.rect_filled(r, cr, fc);
                }
                painter.rect_stroke(r, cr, stroke, egui::StrokeKind::Outside);
            }
            ShapeKind::Ellipse { cx, cy, rx, ry } => {
                let center = to_screen(pos2(*cx, *cy));
                let srx = (*rx * zoom).max(1.0);
                let sry = (*ry * zoom).max(1.0);
                let segments = 48;
                let pts: Vec<Pos2> = (0..segments)
                    .map(|i| {
                        let a = (i as f32 / segments as f32) * std::f32::consts::TAU;
                        pos2(center.x + srx * a.cos(), center.y + sry * a.sin())
                    })
                    .collect();
                if let Some(fc) = fill_color {
                    painter.add(egui::Shape::convex_polygon(pts.clone(), fc, Stroke::NONE));
                }
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
            ShapeKind::Polygon { points } => {
                if points.len() >= 2 {
                    let pts: Vec<Pos2> = points.iter().map(|p| to_screen(pos2(p[0], p[1]))).collect();
                    if let Some(fc) = fill_color {
                        if pts.len() >= 3 {
                            painter.add(egui::Shape::convex_polygon(pts.clone(), fc, Stroke::NONE));
                        }
                    }
                    painter.add(egui::Shape::closed_line(pts, stroke));
                }
            }
        }
    }

    /// Render a wrapped rich text annotation box.
    pub(super) fn draw_text_box(
        painter: &egui::Painter,
        tb: &NotefulTextBox,
        to_screen: impl Fn(Pos2) -> Pos2,
        zoom: f32,
        layer_opacity: f32,
        t: &Tokens,
        night_mode: bool,
        is_editing: bool,
    ) {
        let p_min = to_screen(pos2(tb.x, tb.y));
        let p_max = to_screen(pos2(tb.x + tb.width, tb.y + tb.height));
        let rect = Rect::from_min_max(p_min, p_max);

        if let Some(bg) = tb.bg_color {
            let bg_c = Color32::from_rgba_unmultiplied(bg.r, bg.g, bg.b, ((bg.a as f32) * layer_opacity) as u8);
            painter.rect_filled(rect, CornerRadius::same(4), bg_c);
        } else if tb.has_border {
            painter.rect_filled(rect, CornerRadius::same(4), Color32::from_white_alpha(20));
        }

        if tb.has_border {
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, t.separator),
                egui::StrokeKind::Outside,
            );
        }

        if is_editing {
            return;
        }

        let font_size = (tb.font_size * zoom).clamp(8.0, 64.0);
        let tc = night_adjusted_color(tb.text_color, night_mode);
        let color = Color32::from_rgba_unmultiplied(tc.r, tc.g, tc.b, ((tc.a as f32) * layer_opacity) as u8);

        let wrap_w = ((tb.width - 8.0) * zoom).max(20.0);
        let galley = painter.layout(
            tb.text.clone(),
            FontId::proportional(font_size),
            color,
            wrap_w,
        );
        painter.galley(p_min + vec2(4.0 * zoom, 4.0 * zoom), galley, color);
    }

    /// Render Noteful signature Study Tape.
    pub(super) fn draw_study_tape(
        painter: &egui::Painter,
        tape: &NotefulTape,
        rect: Rect,
        _night_mode: bool,
    ) {
        let base_c = tape.color;
        if tape.revealed {
            let fill_c = Color32::from_rgba_unmultiplied(base_c.r, base_c.g, base_c.b, 40);
            painter.rect_filled(rect, CornerRadius::same(3), fill_c);
            painter.rect_stroke(
                rect,
                CornerRadius::same(3),
                Stroke::new(1.5, Color32::from_rgba_unmultiplied(base_c.r, base_c.g, base_c.b, 160)),
                egui::StrokeKind::Outside,
            );

            let mut x = rect.min.x + 8.0;
            while x < rect.max.x {
                painter.line_segment(
                    [pos2(x, rect.min.y + 2.0), pos2(x + 10.0, rect.max.y - 2.0)],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(base_c.r, base_c.g, base_c.b, 60)),
                );
                x += 16.0;
            }

            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Revealed (Tap to Conceal)",
                FontId::proportional(10.0),
                Color32::from_rgb(120, 120, 130),
            );
        } else {
            let fill_c = Color32::from_rgb(base_c.r, base_c.g, base_c.b);
            painter.rect_filled(rect, CornerRadius::same(3), fill_c);
            painter.line_segment(
                [rect.left_top(), rect.right_top()],
                Stroke::new(1.5, Color32::from_white_alpha(120)),
            );
            painter.line_segment(
                [rect.left_bottom(), rect.right_bottom()],
                Stroke::new(1.5, Color32::from_black_alpha(50)),
            );

            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Study Tape (Tap to Reveal)",
                FontId::proportional(11.0),
                Color32::from_black_alpha(175),
            );
        }
    }

    /// Generate a standalone SVG string for a page honoring export filter checkboxes.
    pub fn render_page_svg(
        page: &NotefulPage,
        include_bg: bool,
        include_annotations: bool,
        include_tapes: bool,
    ) -> String {
        let w = page.width;
        let h = page.height;
        let mut svg = String::new();
        let _ = writeln!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
        );

        if include_bg {
            let bg_hex = match page.paper_color {
                PaperColor::White => "#ffffff",
                PaperColor::Cream => "#fefcf2",
                PaperColor::Dark => "#202124",
                PaperColor::Sepia => "#f5eedc",
            };
            let _ = writeln!(svg, r#"  <rect width="{w}" height="{h}" fill="{bg_hex}"/>"#);
            append_template_svg(&mut svg, page);
        }

        if include_annotations {
            // Highlighters behind pen strokes
            for layer in &page.layers {
                if !layer.visible {
                    continue;
                }
                for stroke in &layer.strokes {
                    if stroke.tool == StrokeToolKind::Highlighter {
                        append_stroke_svg(&mut svg, stroke, layer.opacity);
                    }
                }
            }
            // Shapes, pen strokes, text boxes
            for layer in &page.layers {
                if !layer.visible {
                    continue;
                }
                for shape in &layer.shapes {
                    append_shape_svg(&mut svg, shape, layer.opacity);
                }
                for stroke in &layer.strokes {
                    if stroke.tool == StrokeToolKind::Pen {
                        append_stroke_svg(&mut svg, stroke, layer.opacity);
                    }
                }
                for tb in &layer.text_boxes {
                    let opacity = (tb.text_color.a as f32 / 255.0) * layer.opacity;
                    let esc = escape_xml(&tb.text);
                    let _ = writeln!(
                        svg,
                        r#"  <text x="{:.1}" y="{:.1}" font-family="sans-serif" font-size="{:.1}" fill="rgb({},{},{})" fill-opacity="{:.3}">{esc}</text>"#,
                        tb.x + 4.0,
                        tb.y + tb.font_size + 2.0,
                        tb.font_size,
                        tb.text_color.r,
                        tb.text_color.g,
                        tb.text_color.b,
                        opacity
                    );
                }
            }
        }

        if include_tapes {
            for layer in &page.layers {
                if !layer.visible {
                    continue;
                }
                for tape in &layer.tapes {
                    let op = if tape.revealed { 0.2 } else { 0.92 };
                    let _ = writeln!(
                        svg,
                        r#"  <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3" fill="rgb({},{},{})" fill-opacity="{op:.2}"/>"#,
                        tape.x, tape.y, tape.width, tape.height, tape.color.r, tape.color.g, tape.color.b
                    );
                }
            }
        }

        svg.push_str("</svg>\n");
        svg
    }

    /// Rasterize a page into an `RgbaImage` (2x scale) honoring export filters.
    pub fn render_page_png(
        page: &NotefulPage,
        include_bg: bool,
        include_annotations: bool,
        include_tapes: bool,
    ) -> RgbaImage {
        let scale = 2.0f32;
        let iw = (page.width * scale).round().max(1.0) as u32;
        let ih = (page.height * scale).round().max(1.0) as u32;

        let bg = if include_bg {
            match page.paper_color {
                PaperColor::White => Rgba([255, 255, 255, 255]),
                PaperColor::Cream => Rgba([254, 252, 242, 255]),
                PaperColor::Dark => Rgba([32, 33, 36, 255]),
                PaperColor::Sepia => Rgba([245, 238, 220, 255]),
            }
        } else {
            Rgba([0, 0, 0, 0])
        };

        let mut img = RgbaImage::from_pixel(iw, ih, bg);

        if include_bg {
            let lc = RgbaColor::new(222, 226, 230, 255);
            let mc = RgbaColor::new(248, 113, 113, 255);
            match &page.template {
                BackgroundTemplate::Blank => {}
                BackgroundTemplate::Ruled { spacing, margin } => {
                    let mut y = 40.0;
                    while y < page.height - 20.0 {
                        raster_line(&mut img, 20.0 * scale, y * scale, (page.width - 20.0) * scale, y * scale, 1.5, lc);
                        y += (*spacing).max(4.0);
                    }
                    if *margin {
                        raster_line(&mut img, 60.0 * scale, 20.0 * scale, 60.0 * scale, (page.height - 20.0) * scale, 1.5, mc);
                    }
                }
                BackgroundTemplate::Grid { spacing } => {
                    let s = (*spacing).max(4.0);
                    let mut x = s;
                    while x < page.width {
                        raster_line(&mut img, x * scale, 0.0, x * scale, page.height * scale, 1.0, lc);
                        x += s;
                    }
                    let mut y = s;
                    while y < page.height {
                        raster_line(&mut img, 0.0, y * scale, page.width * scale, y * scale, 1.0, lc);
                        y += s;
                    }
                }
                BackgroundTemplate::Dotted { spacing } => {
                    let s = (*spacing).max(4.0);
                    let mut y = s;
                    while y < page.height {
                        let mut x = s;
                        while x < page.width {
                            raster_disc(&mut img, x * scale, y * scale, 1.5, lc);
                            x += s;
                        }
                        y += s;
                    }
                }
                _ => {
                    let mut y = 40.0;
                    while y < page.height - 20.0 {
                        raster_line(&mut img, 20.0 * scale, y * scale, (page.width - 20.0) * scale, y * scale, 1.5, lc);
                        y += 28.0;
                    }
                }
            }
        }

        if include_annotations {
            for pass_hl in [true, false] {
                for layer in &page.layers {
                    if !layer.visible {
                        continue;
                    }
                    if !pass_hl {
                        for shape in &layer.shapes {
                            raster_shape(&mut img, shape, scale, layer.opacity);
                        }
                    }
                    for stroke in &layer.strokes {
                        let is_hl = stroke.tool == StrokeToolKind::Highlighter;
                        if is_hl != pass_hl || stroke.points.is_empty() {
                            continue;
                        }
                        let mut col = stroke.color;
                        col.a = ((col.a as f32) * layer.opacity) as u8;
                        if stroke.points.len() == 1 {
                            let p = stroke.points[0];
                            raster_disc(&mut img, p.x * scale, p.y * scale, stroke.base_width * 0.5 * p.pressure * scale, col);
                        } else {
                            for i in 1..stroke.points.len() {
                                let a = stroke.points[i - 1];
                                let b = stroke.points[i];
                                let w = stroke.base_width * ((a.pressure + b.pressure) * 0.5) * scale;
                                raster_line(&mut img, a.x * scale, a.y * scale, b.x * scale, b.y * scale, w, col);
                            }
                        }
                    }
                }
            }
        }

        if include_tapes {
            for layer in &page.layers {
                if !layer.visible {
                    continue;
                }
                for tape in &layer.tapes {
                    let mut c = tape.color;
                    c.a = if tape.revealed { 60 } else { 235 };
                    raster_rect(&mut img, tape.x * scale, tape.y * scale, tape.width * scale, tape.height * scale, c);
                }
            }
        }

        img
    }
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn append_template_svg(svg: &mut String, page: &NotefulPage) {
    let lc = "#dee2e6";
    let mc = "#f87171";
    match &page.template {
        BackgroundTemplate::Blank => {}
        BackgroundTemplate::Ruled { spacing, margin } => {
            let mut y = 40.0;
            while y < page.height - 20.0 {
                let _ = writeln!(svg, r#"  <line x1="20" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{lc}" stroke-width="1"/>"#, page.width - 20.0);
                y += (*spacing).max(4.0);
            }
            if *margin {
                let _ = writeln!(svg, r#"  <line x1="60" y1="20" x2="60" y2="{:.1}" stroke="{mc}" stroke-width="1"/>"#, page.height - 20.0);
            }
        }
        BackgroundTemplate::Grid { spacing } => {
            let s = (*spacing).max(4.0);
            let mut x = s;
            while x < page.width {
                let _ = writeln!(svg, r#"  <line x1="{x:.1}" y1="0" x2="{x:.1}" y2="{:.1}" stroke="{lc}" stroke-width="0.6"/>"#, page.height);
                x += s;
            }
            let mut y = s;
            while y < page.height {
                let _ = writeln!(svg, r#"  <line x1="0" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{lc}" stroke-width="0.6"/>"#, page.width);
                y += s;
            }
        }
        BackgroundTemplate::Dotted { spacing } => {
            let s = (*spacing).max(4.0);
            let mut y = s;
            while y < page.height {
                let mut x = s;
                while x < page.width {
                    let _ = writeln!(svg, r#"  <circle cx="{x:.1}" cy="{y:.1}" r="1" fill="{lc}"/>"#);
                    x += s;
                }
                y += s;
            }
        }
        BackgroundTemplate::Cornell { summary_height, cue_width } => {
            let sum_y = page.height - summary_height;
            let _ = writeln!(svg, r#"  <line x1="10" y1="45" x2="{:.1}" y2="45" stroke="{lc}" stroke-width="1.5"/>"#, page.width - 10.0);
            let _ = writeln!(svg, r#"  <line x1="{cue_width:.1}" y1="45" x2="{cue_width:.1}" y2="{sum_y:.1}" stroke="{mc}" stroke-width="1.5"/>"#);
            let _ = writeln!(svg, r#"  <line x1="10" y1="{sum_y:.1}" x2="{:.1}" y2="{sum_y:.1}" stroke="{lc}" stroke-width="1.5"/>"#, page.width - 10.0);
        }
        _ => {
            let mut y = 40.0;
            while y < page.height - 20.0 {
                let _ = writeln!(svg, r#"  <line x1="20" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{lc}" stroke-width="1"/>"#, page.width - 20.0);
                y += 28.0;
            }
        }
    }
}

fn append_stroke_svg(svg: &mut String, stroke: &VectorStroke, layer_opacity: f32) {
    if stroke.points.is_empty() {
        return;
    }
    let op = (stroke.color.a as f32 / 255.0) * layer_opacity;
    if stroke.points.len() == 1 {
        let p = stroke.points[0];
        let _ = writeln!(
            svg,
            r#"  <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="rgb({},{},{})" fill-opacity="{op:.3}"/>"#,
            p.x, p.y, stroke.base_width * 0.5, stroke.color.r, stroke.color.g, stroke.color.b
        );
        return;
    }
    let mut d = String::new();
    for (idx, p) in stroke.points.iter().enumerate() {
        let cmd = if idx == 0 { 'M' } else { 'L' };
        let _ = write!(d, "{cmd}{:.1},{:.1} ", p.x, p.y);
    }
    let _ = writeln!(
        svg,
        r#"  <path d="{}" fill="none" stroke="rgb({},{},{})" stroke-opacity="{op:.3}" stroke-width="{:.1}" stroke-linecap="round" stroke-linejoin="round"/>"#,
        d.trim_end(),
        stroke.color.r,
        stroke.color.g,
        stroke.color.b,
        stroke.base_width
    );
}

fn append_shape_svg(svg: &mut String, shape: &NotefulShape, layer_opacity: f32) {
    let op = (shape.stroke_color.a as f32 / 255.0) * layer_opacity;
    let sc = shape.stroke_color;
    let sw = shape.stroke_width;
    let fill_attr = match shape.fill_color {
        Some(fc) => format!(
            r#"fill="rgb({},{},{})" fill-opacity="{:.3}""#,
            fc.r,
            fc.g,
            fc.b,
            (fc.a as f32 / 255.0) * layer_opacity
        ),
        None => r#"fill="none""#.to_string(),
    };
    match &shape.kind {
        ShapeKind::Line { from, to, .. } => {
            let _ = writeln!(
                svg,
                r#"  <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="rgb({},{},{})" stroke-opacity="{op:.3}" stroke-width="{sw:.1}" stroke-linecap="round"/>"#,
                from[0], from[1], to[0], to[1], sc.r, sc.g, sc.b
            );
        }
        ShapeKind::Rectangle { x, y, width, height, corner_radius } => {
            let _ = writeln!(
                svg,
                r#"  <rect x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" rx="{corner_radius:.1}" {fill_attr} stroke="rgb({},{},{})" stroke-opacity="{op:.3}" stroke-width="{sw:.1}"/>"#,
                sc.r, sc.g, sc.b
            );
        }
        ShapeKind::Ellipse { cx, cy, rx, ry } => {
            let _ = writeln!(
                svg,
                r#"  <ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{rx:.1}" ry="{ry:.1}" {fill_attr} stroke="rgb({},{},{})" stroke-opacity="{op:.3}" stroke-width="{sw:.1}"/>"#,
                sc.r, sc.g, sc.b
            );
        }
        ShapeKind::Polygon { points } => {
            let pts: Vec<String> = points.iter().map(|p| format!("{:.1},{:.1}", p[0], p[1])).collect();
            let _ = writeln!(
                svg,
                r#"  <polygon points="{}" {fill_attr} stroke="rgb({},{},{})" stroke-opacity="{op:.3}" stroke-width="{sw:.1}"/>"#,
                pts.join(" "),
                sc.r,
                sc.g,
                sc.b
            );
        }
    }
}

fn blend_px(img: &mut RgbaImage, x: i32, y: i32, color: RgbaColor) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let px = img.get_pixel_mut(x as u32, y as u32);
    let a = color.a as f32 / 255.0;
    let inv = 1.0 - a;
    px[0] = (color.r as f32 * a + px[0] as f32 * inv).round() as u8;
    px[1] = (color.g as f32 * a + px[1] as f32 * inv).round() as u8;
    px[2] = (color.b as f32 * a + px[2] as f32 * inv).round() as u8;
    px[3] = ((color.a as f32 + px[3] as f32 * inv).min(255.0)).round() as u8;
}

fn raster_disc(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: RgbaColor) {
    let r = radius.max(0.8);
    let r2 = r * r;
    let min_x = (cx - r).floor() as i32;
    let max_x = (cx + r).ceil() as i32;
    let min_y = (cy - r).floor() as i32;
    let max_y = (cy + r).ceil() as i32;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy <= r2 {
                blend_px(img, x, y, color);
            }
        }
    }
}

fn raster_line(img: &mut RgbaImage, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: RgbaColor) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    let steps = (dist / 1.5).ceil().max(1.0) as i32;
    let rad = (width * 0.5).max(0.75);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        raster_disc(img, x0 + dx * t, y0 + dy * t, rad, color);
    }
}

fn raster_rect(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, color: RgbaColor) {
    let min_x = x.floor().max(0.0) as i32;
    let min_y = y.floor().max(0.0) as i32;
    let max_x = (x + w).ceil().min(img.width() as f32) as i32;
    let max_y = (y + h).ceil().min(img.height() as f32) as i32;
    for py in min_y..max_y {
        for px in min_x..max_x {
            blend_px(img, px, py, color);
        }
    }
}

fn raster_shape(img: &mut RgbaImage, shape: &NotefulShape, scale: f32, layer_opacity: f32) {
    let mut sc = shape.stroke_color;
    sc.a = ((sc.a as f32) * layer_opacity) as u8;
    let sw = shape.stroke_width * scale;
    match &shape.kind {
        ShapeKind::Line { from, to, .. } => {
            raster_line(img, from[0] * scale, from[1] * scale, to[0] * scale, to[1] * scale, sw, sc);
        }
        ShapeKind::Rectangle { x, y, width, height, .. } => {
            let x0 = *x * scale;
            let y0 = *y * scale;
            let x1 = (*x + *width) * scale;
            let y1 = (*y + *height) * scale;
            if let Some(mut fc) = shape.fill_color {
                fc.a = ((fc.a as f32) * layer_opacity) as u8;
                raster_rect(img, x0, y0, *width * scale, *height * scale, fc);
            }
            raster_line(img, x0, y0, x1, y0, sw, sc);
            raster_line(img, x1, y0, x1, y1, sw, sc);
            raster_line(img, x1, y1, x0, y1, sw, sc);
            raster_line(img, x0, y1, x0, y0, sw, sc);
        }
        ShapeKind::Ellipse { cx, cy, rx, ry } => {
            let segs = 48;
            for i in 0..segs {
                let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                raster_line(
                    img,
                    (*cx + *rx * a0.cos()) * scale,
                    (*cy + *ry * a0.sin()) * scale,
                    (*cx + *rx * a1.cos()) * scale,
                    (*cy + *ry * a1.sin()) * scale,
                    sw,
                    sc,
                );
            }
        }
        ShapeKind::Polygon { points } => {
            for i in 0..points.len() {
                let a = points[i];
                let b = points[(i + 1) % points.len()];
                raster_line(img, a[0] * scale, a[1] * scale, b[0] * scale, b[1] * scale, sw, sc);
            }
        }
    }
}
