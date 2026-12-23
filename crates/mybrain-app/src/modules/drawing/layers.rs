//! Multi-layer inspector drawer for the Drawing module.

use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, el, row, text};

use crate::modules::drawing::icons;
use crate::modules::drawing::state::DrawingModule;
use crate::modules::sdk;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn view_layers_drawer(&self, t: &Tokens) -> El {
        let mut header = row()
            .w_full()
            .center_y()
            .gap(6.0)
            .child(theme::section_label(t, "Layers"));

        let mut list = col().w_full().gap(5.0);
        let mut active_info: Option<(usize, usize, String, f32, bool)> = None;

        if let Some(page) = self.doc.pages.get(self.active_page_idx) {
            let count = page.layers.len();
            header = header.child(theme::pill(t, count.to_string(), t.field, t.text_dim));

            for (idx, layer) in page.layers.iter().enumerate().rev() {
                let is_active = layer.id == page.active_layer_id;
                let item_count = layer.strokes.len()
                    + layer.shapes.len()
                    + layer.tapes.len()
                    + layer.text_boxes.len();
                if is_active {
                    active_info = Some((idx, count, layer.name.clone(), layer.opacity, layer.locked));
                }

                let lid = layer.id.clone();
                let op_pct = (layer.opacity * 100.0).round() as i32;
                let meta_text = if op_pct < 100 {
                    format!("{item_count} · {op_pct}%")
                } else {
                    format!("{item_count}")
                };

                list = list.child(
                    row()
                        .key(format!("drawing-layer-{idx}"))
                        .w_full()
                        .px(6.0)
                        .h(34.0)
                        .gap(4.0)
                        .center_y()
                        .radius(t.radius_sm)
                        .fill(if is_active { t.accent_soft } else { t.field })
                        .border(
                            1.0,
                            if is_active {
                                t.accent
                            } else {
                                Color::TRANSPARENT
                            },
                        )
                        .hover(if is_active { t.accent_soft } else { t.hover })
                        .cursor(Cursor::Pointer)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.0)
                                .child(
                                    text(layer.name.clone())
                                        .font(TextStyle::new(
                                            12.0,
                                            if is_active { 600.0 } else { 450.0 },
                                        ))
                                        .color(if layer.visible { t.text } else { t.text_faint })
                                        .truncate(),
                                )
                                .child(
                                    text(meta_text)
                                        .font(TextStyle::new(10.0, 450.0))
                                        .color(t.text_faint),
                                ),
                        )
                        .child(
                            theme::icon_button(
                                t,
                                if layer.visible {
                                    &theme::ICON_EYE
                                } else {
                                    &theme::ICON_EYE_OFF
                                },
                                13.0,
                                24.0,
                                if layer.visible {
                                    t.text_dim
                                } else {
                                    t.text_faint.alpha(0.55)
                                },
                                "Toggle visibility",
                            )
                            .on_press(sdk::on_module::<Self>(move |m| {
                                if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                    if let Some(l) = p.layers.get_mut(idx) {
                                        l.visible = !l.visible;
                                        m.dirty = true;
                                    }
                                }
                            })),
                        )
                        .child(
                            theme::icon_button(
                                t,
                                if layer.locked {
                                    &theme::ICON_LOCK
                                } else {
                                    &theme::ICON_UNLOCK
                                },
                                13.0,
                                24.0,
                                if layer.locked { t.warning } else { t.text_dim },
                                "Toggle lock",
                            )
                            .on_press(sdk::on_module::<Self>(move |m| {
                                if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                    if let Some(l) = p.layers.get_mut(idx) {
                                        l.locked = !l.locked;
                                        m.dirty = true;
                                    }
                                }
                            })),
                        )
                        .on_press(sdk::on_module::<Self>(move |m| {
                            if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                p.active_layer_id = lid.clone();
                                m.selection.clear();
                            }
                        })),
                );
            }
        }

        header = header.child(el().grow(1.0)).child(
            theme::icon_button(t, &theme::ICON_PLUS, 13.0, 24.0, t.text_dim, "Add layer")
                .key("drawing-layer-add-btn")
                .on_press(sdk::on_module::<Self>(|m| {
                    m.push_undo();
                    if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                        let n = p.layers.len() + 1;
                        p.add_layer(format!("Layer {n}"));
                        m.selection.clear();
                        m.dirty = true;
                    }
                })),
        );

        let mut drawer = col()
            .key("drawing-layers-drawer")
            .w(232.0)
            .h_full()
            .min_h(0.0)
            .padding(10.0)
            .gap(8.0)
            .fill(t.dock)
            .border_sides([0.0, 0.0, 0.0, 1.0], t.separator)
            .child(header)
            .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list));

        if let Some((idx, total, name, opacity, locked)) = active_info {
            let can_up = idx + 1 < total;
            let can_down = idx > 0;
            let can_delete = total > 1;
            let dim = t.text_faint.alpha(0.35);

            let mut op_row = row().w_full().gap(4.0);
            for (label, val) in [("100%", 1.0_f32), ("75%", 0.75), ("50%", 0.5), ("25%", 0.25)] {
                let selected = (opacity - val).abs() < 0.06;
                op_row = op_row.child(
                    row()
                        .grow(1.0)
                        .h(22.0)
                        .center()
                        .radius(t.radius_sm)
                        .fill(if selected { t.accent_soft } else { t.field })
                        .border(1.0, if selected { t.accent } else { Color::TRANSPARENT })
                        .hover(if selected { t.accent_soft } else { t.hover })
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(format!("Layer opacity {label}"))
                        .child(
                            text(label)
                                .font(TextStyle::new(10.5, if selected { 600.0 } else { 450.0 }))
                                .color(if selected { t.accent_text } else { t.text_dim }),
                        )
                        .on_press(sdk::on_module::<Self>(move |m| {
                            if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                if let Some(l) = p.layers.get_mut(idx) {
                                    l.opacity = val;
                                    m.dirty = true;
                                }
                            }
                        })),
                );
            }

            let actions = row()
                .w_full()
                .gap(2.0)
                .center_y()
                .child(
                    theme::icon_button(
                        t,
                        &icons::ICON_CHEVRON_UP,
                        13.0,
                        25.0,
                        if can_up { t.text_dim } else { dim },
                        "Move layer up",
                    )
                    .on_press(sdk::on_module::<Self>(move |m| m.move_layer(idx, 1))),
                )
                .child(
                    theme::icon_button(
                        t,
                        &theme::ICON_CHEVRON_DOWN,
                        13.0,
                        25.0,
                        if can_down { t.text_dim } else { dim },
                        "Move layer down",
                    )
                    .on_press(sdk::on_module::<Self>(move |m| m.move_layer(idx, -1))),
                )
                .child(
                    theme::icon_button(t, &theme::ICON_COPY, 13.0, 25.0, t.text_dim, "Duplicate layer")
                        .on_press(sdk::on_module::<Self>(move |m| m.duplicate_layer(idx))),
                )
                .child(el().grow(1.0))
                .child(
                    theme::icon_button(
                        t,
                        &theme::ICON_TRASH,
                        13.0,
                        25.0,
                        if can_delete { t.danger } else { dim },
                        "Delete layer",
                    )
                    .on_press(sdk::on_module::<Self>(move |m| m.delete_layer(idx))),
                );

            let mut footer = col()
                .w_full()
                .pt(8.0)
                .gap(6.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
                .child(
                    text(name)
                        .font(TextStyle::new(11.5, 600.0))
                        .color(t.text)
                        .truncate(),
                )
                .child(theme::section_label(t, "Opacity"))
                .child(op_row)
                .child(actions)
                .child(
                    row()
                        .w_full()
                        .gap(4.0)
                        .child(
                            theme::secondary_button(t, "Merge Down")
                                .grow(1.0)
                                .h(24.0)
                                .on_press(sdk::on_module::<Self>(move |m| {
                                    if idx == 0 {
                                        return;
                                    }
                                    m.push_undo();
                                    if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                        p.merge_down(idx);
                                        m.selection.clear();
                                        m.dirty = true;
                                    }
                                })),
                        )
                        .child(
                            theme::secondary_button(t, "Clear")
                                .h(24.0)
                                .on_press(sdk::on_module::<Self>(|m| m.clear_active_layer())),
                        ),
                );

            if locked {
                footer = footer.child(
                    text("Locked — unlock to draw or erase")
                        .font(theme::ts_small())
                        .color(t.warning),
                );
            }
            drawer = drawer.child(footer);
        }

        drawer
    }
}
