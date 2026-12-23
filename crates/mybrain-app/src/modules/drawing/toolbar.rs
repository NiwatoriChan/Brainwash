//! Icon-driven studio toolbar and contextual tool-options strip for the Drawing module.

use mybrain_core::drawing::{PenType, RgbaColor};
use rune::{Color, Cursor, El, Icon, TextStyle, col, el, icon, row, text};

use crate::modules::drawing::icons;
use crate::modules::drawing::state::{
    ActiveTool, DrawingModule, EraserMode, HIGHLIGHT_PALETTE, INK_PALETTE, ShapeToolKind,
    TAPE_PALETTE,
};
use crate::modules::sdk;
use crate::shell::AppShell;
use crate::theme::{self, Tokens};

impl DrawingModule {
    /// Combined primary icon dock + contextual options strip.
    pub(super) fn view_toolbar(&self, shell: &AppShell, t: &Tokens) -> El {
        let compact = shell.is_compact_layout();
        col()
            .w_full()
            .child(self.view_primary_bar(compact, t))
            .child(self.view_options_strip(compact, t))
    }

    fn view_primary_bar(&self, compact: bool, t: &Tokens) -> El {
        let btn_sz = if compact { 36.0 } else { 30.0 };
        let ic_sz = if compact { 17.0 } else { 15.0 };

        let tool_btn = |key: &'static str, ic: &'static Icon, tip: &'static str, tool: ActiveTool| {
            let active = self.active_tool == tool;
            row()
                .key(key)
                .size(btn_sz, btn_sz)
                .center()
                .radius(t.radius_sm)
                .fill(if active { t.accent } else { Color::TRANSPARENT })
                .hover(if active { t.accent.alpha(0.88) } else { t.hover })
                .press(t.pressed)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(tip)
                .help(tip)
                .child(icon(ic, ic_sz).color(if active { Color::WHITE } else { t.text_dim }))
                .on_press(sdk::on_module::<Self>(move |m| {
                    if m.active_tool == ActiveTool::Text && tool != ActiveTool::Text {
                        m.commit_active_text_box();
                    }
                    m.active_tool = tool;
                    if tool != ActiveTool::Lasso {
                        m.selection.clear();
                    }
                }))
        };

        let tool_dock = row()
            .padding(2.0)
            .gap(2.0)
            .radius(t.radius)
            .fill(t.field)
            .border(1.0, t.card_border)
            .child(tool_btn("draw-tool-pen", &icons::ICON_PEN, "Pen (Alt+P)", ActiveTool::Pen))
            .child(tool_btn(
                "draw-tool-hl",
                &icons::ICON_HIGHLIGHTER,
                "Highlighter (Alt+H)",
                ActiveTool::Highlighter,
            ))
            .child(tool_btn(
                "draw-tool-eraser",
                &icons::ICON_ERASER,
                "Eraser (Alt+E)",
                ActiveTool::Eraser,
            ))
            .child(tool_btn("draw-tool-tape", &icons::ICON_TAPE, "Study Tape (Alt+T)", ActiveTool::Tape))
            .child(tool_btn(
                "draw-tool-shape",
                &icons::ICON_SHAPES,
                "Shapes (Alt+S)",
                ActiveTool::Shape,
            ))
            .child(tool_btn("draw-tool-text", &icons::ICON_TEXT, "Text Box (Alt+A)", ActiveTool::Text))
            .child(tool_btn(
                "draw-tool-lasso",
                &icons::ICON_LASSO,
                "Lasso Select (Alt+L)",
                ActiveTool::Lasso,
            ))
            .child(tool_btn(
                "draw-tool-laser",
                &icons::ICON_LASER,
                "Laser Pointer (Alt+K)",
                ActiveTool::Laser,
            ))
            .child(tool_btn(
                "draw-tool-hand",
                &icons::ICON_HAND,
                "Pan Hand (Alt+G)",
                ActiveTool::Hand,
            ));

        let sep = || el().w(1.0).h(18.0).mx(2.0).fill(t.separator);

        let save_btn = row()
            .key("draw-save-btn")
            .px(if compact { 10.0 } else { 11.0 })
            .h(btn_sz)
            .gap(5.0)
            .center_y()
            .radius(t.radius_sm)
            .fill(if self.dirty { t.accent } else { t.field })
            .border(1.0, if self.dirty { t.accent } else { t.field_border })
            .hover(if self.dirty { t.accent.alpha(0.88) } else { t.hover })
            .cursor(Cursor::Pointer)
            .role("button")
            .label("Save drawing")
            .children(self.dirty.then(|| el().size(6.0, 6.0).radius(3.0).fill(Color::WHITE)))
            .child(
                text(if self.dirty { "Save" } else { "Saved" })
                    .font(TextStyle::new(12.0, 600.0))
                    .color(if self.dirty { Color::WHITE } else { t.text_dim }),
            )
            .on_press(sdk::on_module_ctx::<Self>(|m, ctx| {
                m.save_document(ctx);
            }));

        let undo_col = if self.can_undo() { t.text_dim } else { t.text_faint.alpha(0.38) };
        let redo_col = if self.can_redo() { t.text_dim } else { t.text_faint.alpha(0.38) };

        row()
            .key("drawing-toolbar")
            .w_full()
            .h(if compact { 46.0 } else { 42.0 })
            .px(8.0)
            .gap(4.0)
            .center_y()
            .fill(t.dock)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
            .scroll_x()
            .child(
                theme::icon_button(
                    t,
                    &icons::ICON_PAGES,
                    ic_sz,
                    btn_sz,
                    if self.show_pages_drawer { t.accent_text } else { t.text_dim },
                    "Pages & Templates (Ctrl+B)",
                )
                .key("draw-pages-toggle")
                .on_press(sdk::on_module::<Self>(|m| {
                    m.show_pages_drawer = !m.show_pages_drawer;
                })),
            )
            .child(
                theme::icon_button(t, &theme::ICON_UNDO, ic_sz, btn_sz, undo_col, "Undo (Ctrl+Z)")
                    .key("draw-undo-btn")
                    .on_press(sdk::on_module::<Self>(|m| m.undo())),
            )
            .child(
                theme::icon_button(t, &theme::ICON_REDO, ic_sz, btn_sz, redo_col, "Redo (Ctrl+Shift+Z)")
                    .key("draw-redo-btn")
                    .on_press(sdk::on_module::<Self>(|m| m.redo())),
            )
            .child(sep())
            .child(tool_dock)
            .child(el().grow(1.0))
            .child(
                theme::icon_button(
                    t,
                    if self.night_mode { &theme::ICON_SUN } else { &theme::ICON_MOON },
                    ic_sz,
                    btn_sz,
                    if self.night_mode { t.warning } else { t.text_dim },
                    "Toggle Night Paper",
                )
                .key("draw-night-toggle")
                .on_press(sdk::on_module::<Self>(|m| {
                    m.night_mode = !m.night_mode;
                })),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_LAYERS,
                    ic_sz,
                    btn_sz,
                    if self.show_layers_drawer { t.accent_text } else { t.text_dim },
                    "Toggle Layers (Ctrl+L)",
                )
                .key("draw-layers-toggle")
                .on_press(sdk::on_module::<Self>(|m| {
                    m.show_layers_drawer = !m.show_layers_drawer;
                })),
            )
            .child(
                theme::icon_button(t, &theme::ICON_PDF, ic_sz, btn_sz, t.text_dim, "Import PDF")
                    .key("draw-import-pdf-btn")
                    .on_press(sdk::on_module::<Self>(|m| {
                        m.show_import_pdf_dialog = true;
                    })),
            )
            .child(save_btn)
    }

    fn view_options_strip(&self, compact: bool, t: &Tokens) -> El {
        let mut strip = row()
            .key("drawing-options-strip")
            .w_full()
            .h(if compact { 42.0 } else { 36.0 })
            .px(10.0)
            .gap(6.0)
            .center_y()
            .fill(t.chrome)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
            .scroll_x();

        let locked = self.active_layer_is_locked();
        if locked && !matches!(self.active_tool, ActiveTool::Hand | ActiveTool::Laser) {
            strip = strip.child(
                theme::pill(t, "Layer Locked", t.warning.alpha(0.18), t.warning),
            );
        }

        match self.active_tool {
            ActiveTool::Pen => {
                strip = strip
                    .child(chip_btn(t, "Ballpoint", self.pen_type == PenType::Ballpoint, |m| {
                        m.pen_type = PenType::Ballpoint;
                    }))
                    .child(chip_btn(t, "Fountain", self.pen_type == PenType::Fountain, |m| {
                        m.pen_type = PenType::Fountain;
                    }))
                    .child(chip_btn(t, "Brush", self.pen_type == PenType::Brush, |m| {
                        m.pen_type = PenType::Brush;
                    }))
                    .child(chip_btn(t, "Snap", self.pen_auto_shape, |m| {
                        m.pen_auto_shape = !m.pen_auto_shape;
                    }))
                    .child(divider(t));
                for &col in INK_PALETTE {
                    strip = strip.child(color_swatch(t, col, self.pen_color == col, move |m| {
                        m.pen_color = col;
                    }));
                }
                strip = strip.child(divider(t));
                for &w in &[1.5_f32, 2.5, 4.5, 7.5] {
                    strip = strip.child(size_dot(
                        t,
                        w,
                        (self.pen_width - w).abs() < 0.3,
                        move |m| m.pen_width = w,
                    ));
                }
            }
            ActiveTool::Highlighter => {
                for &col in HIGHLIGHT_PALETTE {
                    let active = self.highlighter_color.r == col.r
                        && self.highlighter_color.g == col.g
                        && self.highlighter_color.b == col.b;
                    strip = strip.child(color_swatch(t, col, active, move |m| {
                        m.highlighter_color = col;
                    }));
                }
                strip = strip.child(divider(t));
                for &w in &[12.0_f32, 18.0, 28.0] {
                    strip = strip.child(size_dot(
                        t,
                        w * 0.42,
                        (self.highlighter_width - w).abs() < 1.0,
                        move |m| m.highlighter_width = w,
                    ));
                }
                strip = strip.child(divider(t)).child(chip_btn(
                    t,
                    "Straight",
                    self.highlighter_straight,
                    |m| m.highlighter_straight = !m.highlighter_straight,
                ));
            }
            ActiveTool::Eraser => {
                strip = strip
                    .child(chip_btn(
                        t,
                        "Stroke",
                        self.eraser_mode == EraserMode::WholeStroke,
                        |m| m.eraser_mode = EraserMode::WholeStroke,
                    ))
                    .child(chip_btn(
                        t,
                        "Segment",
                        self.eraser_mode == EraserMode::Segment,
                        |m| m.eraser_mode = EraserMode::Segment,
                    ))
                    .child(divider(t))
                    .child(chip_btn(t, "HL Only", self.erase_highlight_only, |m| {
                        m.erase_highlight_only = !m.erase_highlight_only;
                    }))
                    .child(chip_btn(t, "Shapes", self.erase_shapes, |m| {
                        m.erase_shapes = !m.erase_shapes;
                    }))
                    .child(chip_btn(t, "Tapes", self.erase_tapes, |m| {
                        m.erase_tapes = !m.erase_tapes;
                    }))
                    .child(divider(t));
                for &sz in &[10.0_f32, 18.0, 32.0] {
                    strip = strip.child(size_dot(
                        t,
                        sz * 0.4,
                        (self.eraser_size - sz).abs() < 1.5,
                        move |m| m.eraser_size = sz,
                    ));
                }
                strip = strip.child(divider(t)).child(
                    theme::secondary_button(t, "Clear Layer")
                        .h(24.0)
                        .on_press(sdk::on_module::<Self>(|m| m.clear_active_layer())),
                );
            }
            ActiveTool::Tape => {
                for &col in TAPE_PALETTE {
                    strip = strip.child(color_swatch(t, col, self.tape_color == col, move |m| {
                        m.tape_color = col;
                    }));
                }
                strip = strip
                    .child(divider(t))
                    .child(chip_btn(t, "S", (self.tape_height - 20.0).abs() < 1.0, |m| {
                        m.tape_height = 20.0;
                    }))
                    .child(chip_btn(t, "M", (self.tape_height - 28.0).abs() < 1.0, |m| {
                        m.tape_height = 28.0;
                    }))
                    .child(chip_btn(t, "L", (self.tape_height - 42.0).abs() < 1.0, |m| {
                        m.tape_height = 42.0;
                    }))
                    .child(divider(t))
                    .child(
                        theme::secondary_button(t, "Cover All")
                            .h(24.0)
                            .on_press(sdk::on_module::<Self>(|m| {
                                if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                    p.cover_all_tapes();
                                    m.dirty = true;
                                }
                            })),
                    )
                    .child(
                        theme::secondary_button(t, "Reveal All")
                            .h(24.0)
                            .on_press(sdk::on_module::<Self>(|m| {
                                if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                    p.reveal_all_tapes();
                                    m.dirty = true;
                                }
                            })),
                    );
            }
            ActiveTool::Shape => {
                let shape_btn = |ic: &'static Icon, tip: &'static str, kind: ShapeToolKind| {
                    let active = self.shape_kind == kind;
                    theme::icon_button(
                        t,
                        ic,
                        14.0,
                        26.0,
                        if active { t.accent_text } else { t.text_dim },
                        tip,
                    )
                    .fill(if active { t.accent_soft } else { Color::TRANSPARENT })
                    .border(1.0, if active { t.accent } else { Color::TRANSPARENT })
                    .on_press(sdk::on_module::<Self>(move |m| m.shape_kind = kind))
                };
                strip = strip
                    .child(shape_btn(&icons::ICON_LINE, "Line", ShapeToolKind::Line))
                    .child(shape_btn(&icons::ICON_ARROW, "Arrow", ShapeToolKind::Arrow))
                    .child(shape_btn(&icons::ICON_RECT, "Rectangle", ShapeToolKind::Rectangle))
                    .child(shape_btn(&icons::ICON_ELLIPSE, "Ellipse", ShapeToolKind::Ellipse))
                    .child(shape_btn(&icons::ICON_TRIANGLE, "Triangle", ShapeToolKind::Triangle))
                    .child(divider(t))
                    .child(chip_btn(t, "Fill", self.shape_filled, |m| {
                        m.shape_filled = !m.shape_filled;
                    }))
                    .child(chip_btn(t, "Round", self.shape_rounded, |m| {
                        m.shape_rounded = !m.shape_rounded;
                    }))
                    .child(divider(t));
                for &col in INK_PALETTE {
                    strip = strip.child(color_swatch(t, col, self.shape_color == col, move |m| {
                        m.shape_color = col;
                    }));
                }
                strip = strip.child(divider(t));
                for &w in &[1.5_f32, 2.5, 4.5, 7.0] {
                    strip = strip.child(size_dot(
                        t,
                        w,
                        (self.shape_width - w).abs() < 0.3,
                        move |m| m.shape_width = w,
                    ));
                }
            }
            ActiveTool::Text => {
                strip = strip
                    .child(chip_btn(t, "14px", (self.text_font_size - 14.0).abs() < 0.5, |m| {
                        m.text_font_size = 14.0;
                    }))
                    .child(chip_btn(t, "18px", (self.text_font_size - 18.0).abs() < 0.5, |m| {
                        m.text_font_size = 18.0;
                    }))
                    .child(chip_btn(t, "24px", (self.text_font_size - 24.0).abs() < 0.5, |m| {
                        m.text_font_size = 24.0;
                    }))
                    .child(divider(t));
                for &col in INK_PALETTE {
                    strip = strip.child(color_swatch(t, col, self.text_color == col, move |m| {
                        m.text_color = col;
                    }));
                }
                strip = strip.child(divider(t)).child(
                    text("Tap page to place text")
                        .font(theme::ts_small())
                        .color(t.text_faint),
                );
            }
            ActiveTool::Lasso => {
                let count = self.selection.count();
                if count == 0 {
                    strip = strip.child(
                        text("Draw a loop around strokes, shapes, tapes, or text to select & move")
                            .font(theme::ts_small())
                            .color(t.text_dim),
                    );
                } else {
                    strip = strip
                        .child(theme::pill(
                            t,
                            format!("{count} selected"),
                            t.accent_soft,
                            t.accent_text,
                        ))
                        .child(divider(t))
                        .child(
                            theme::secondary_button(t, "Duplicate")
                                .h(24.0)
                                .on_press(sdk::on_module::<Self>(|m| m.duplicate_selection())),
                        )
                        .child(
                            theme::secondary_button(t, "Delete")
                                .h(24.0)
                                .on_press(sdk::on_module::<Self>(|m| m.delete_selection())),
                        )
                        .child(divider(t));
                    for &col in INK_PALETTE.iter().take(6) {
                        strip = strip.child(color_swatch(t, col, false, move |m| {
                            m.recolor_selection(col);
                        }));
                    }
                    strip = strip.child(divider(t)).child(
                        theme::ghost_button(t, "Clear", t.text_dim)
                            .h(24.0)
                            .on_press(sdk::on_module::<Self>(|m| m.selection.clear())),
                    );
                }
            }
            ActiveTool::Laser => {
                strip = strip.child(
                    text("Presentation laser pointer · trail fades automatically")
                        .font(theme::ts_small())
                        .color(t.text_dim),
                );
            }
            ActiveTool::Hand => {
                strip = strip
                    .child(
                        theme::secondary_button(t, "Fit Page")
                            .h(24.0)
                            .on_press(sdk::on_module::<Self>(|m| m.fit_page())),
                    )
                    .child(
                        theme::secondary_button(t, "Fit Width")
                            .h(24.0)
                            .on_press(sdk::on_module::<Self>(|m| m.fit_width())),
                    )
                    .child(divider(t))
                    .child(
                        text("Drag to pan · Ctrl+Wheel or pinch to zoom · Right-drag erases")
                            .font(theme::ts_small())
                            .color(t.text_faint),
                    );
            }
        }

        strip
    }
}

fn divider(t: &Tokens) -> El {
    el().w(1.0).h(16.0).mx(2.0).fill(t.separator)
}

fn chip_btn(
    t: &Tokens,
    label: &'static str,
    active: bool,
    on_click: fn(&mut DrawingModule),
) -> El {
    row()
        .px(8.0)
        .h(24.0)
        .center()
        .radius(t.radius_sm)
        .fill(if active { t.accent_soft } else { Color::TRANSPARENT })
        .border(1.0, if active { t.accent } else { Color::TRANSPARENT })
        .hover(if active { t.accent_soft } else { t.hover })
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .child(
            text(label)
                .font(TextStyle::new(11.5, if active { 600.0 } else { 450.0 }))
                .color(if active { t.accent_text } else { t.text_dim }),
        )
        .on_press(sdk::on_module::<DrawingModule>(on_click))
}

fn color_swatch(
    t: &Tokens,
    color: RgbaColor,
    active: bool,
    on_click: impl Fn(&mut DrawingModule) + 'static,
) -> El {
    let rune_c = theme::rgba(color.r, color.g, color.b, color.a.max(210));
    row()
        .size(22.0, 22.0)
        .center()
        .radius(11.0)
        .border(
            if active { 2.0 } else { 1.0 },
            if active { t.accent } else { Color::TRANSPARENT },
        )
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .child(
            el().size(14.0, 14.0)
                .radius(7.0)
                .fill(rune_c)
                .border(1.0, theme::rgba(128, 128, 128, 110)),
        )
        .on_press(sdk::on_module::<DrawingModule>(on_click))
}

fn size_dot(
    t: &Tokens,
    visual_dia: f32,
    active: bool,
    on_click: impl Fn(&mut DrawingModule) + 'static,
) -> El {
    let d = (visual_dia * 1.4 + 4.0).clamp(5.0, 16.0);
    row()
        .size(24.0, 24.0)
        .center()
        .radius(t.radius_sm)
        .fill(if active { t.accent_soft } else { Color::TRANSPARENT })
        .border(1.0, if active { t.accent } else { Color::TRANSPARENT })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .child(
            el().size(d, d)
                .radius(d * 0.5)
                .fill(if active { t.accent_text } else { t.text_dim }),
        )
        .on_press(sdk::on_module::<DrawingModule>(on_click))
}
