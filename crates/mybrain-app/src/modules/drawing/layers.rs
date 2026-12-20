//! Multi-layer inspector drawer for the Drawing module.

use rune::{Color, Cursor, El, col, icon, row, text};

use crate::modules::drawing::state::DrawingModule;
use crate::modules::sdk;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn view_layers_drawer(&self, t: &Tokens) -> El {
        let mut col_el = col()
            .key("drawing-layers-drawer")
            .w(220.0)
            .h_full()
            .padding(10.0)
            .gap(8.0)
            .fill(t.dock)
            .border_sides([0.0, 0.0, 0.0, 1.0], t.separator)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(theme::section_label(t, "Layers").grow(1.0))
                    .child(
                        theme::icon_button(
                            t,
                            &theme::ICON_PLUS,
                            12.0,
                            22.0,
                            t.text_dim,
                            "Add layer",
                        )
                        .on_press(sdk::on_module::<Self>(|m| {
                            if let Some(p) = m.doc.pages.get_mut(m.active_page_idx) {
                                let n = p.layers.len() + 1;
                                p.add_layer(format!("Layer {n}"));
                                m.dirty = true;
                            }
                        })),
                    ),
            );

        if let Some(page) = self.doc.pages.get(self.active_page_idx) {
            for (idx, layer) in page.layers.iter().enumerate().rev() {
                let is_active = layer.id == page.active_layer_id;
                let lid = layer.id.clone();
                col_el = col_el.child(
                    row()
                        .w_full()
                        .px(8.0)
                        .h(30.0)
                        .gap(6.0)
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
                        .cursor(Cursor::Pointer)
                        .child(
                            text(layer.name.clone())
                                .font(theme::ts_small())
                                .color(t.text)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            icon(
                                if layer.visible {
                                    &theme::ICON_EYE
                                } else {
                                    &theme::ICON_EYE_OFF
                                },
                                12.0,
                            )
                            .color(t.text_dim)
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
                            icon(
                                if layer.locked {
                                    &theme::ICON_LOCK
                                } else {
                                    &theme::ICON_UNLOCK
                                },
                                12.0,
                            )
                            .color(t.text_dim)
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
                            }
                        })),
                );
            }
        }
        col_el
    }
}
