//! Page thumbnails drawer, page management actions, and paper/template picker.

use mybrain_core::drawing::{PaperColor, PaperOrientation};
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, el, icon, row, text};

use crate::modules::drawing::icons;
use crate::modules::drawing::state::{DrawingModule, template_presets, template_short_name};
use crate::modules::sdk;
use crate::theme::{self, Tokens};

impl DrawingModule {
    pub(super) fn view_pages_drawer(&self, t: &Tokens) -> El {
        let total = self.doc.pages.len();
        let active_idx = self.active_page_idx.min(total.saturating_sub(1));

        let mut list = col().w_full().gap(8.0).pr(2.0);
        for (idx, page) in self.doc.pages.iter().enumerate() {
            let is_active = idx == active_idx;
            let item_count: usize = page
                .layers
                .iter()
                .map(|l| l.strokes.len() + l.shapes.len() + l.tapes.len() + l.text_boxes.len())
                .sum();
            let ratio = (page.width / page.height.max(1.0)).clamp(0.55, 1.8);
            let (tw, th) = if ratio >= 1.0 {
                (64.0, (64.0 / ratio).max(36.0))
            } else {
                ((58.0 * ratio).max(38.0), 58.0)
            };
            let paper_bg = self.paper_fill(page.paper_color);
            let thumb_fg = if self.night_mode || page.paper_color == PaperColor::Dark {
                theme::rgba(220, 224, 232, 180)
            } else {
                theme::rgba(71, 85, 105, 175)
            };
            let tpl_label = if page.has_pdf() {
                format!("PDF p.{}", page.pdf_background.as_ref().map(|b| b.page_number).unwrap_or(idx + 1))
            } else {
                template_short_name(&page.template).to_string()
            };

            let thumb = el()
                .size(tw, th)
                .radius(3.0)
                .fill(paper_bg)
                .border(1.0, if is_active { t.accent.alpha(0.85) } else { t.card_border })
                .center()
                .child(
                    text(tpl_label)
                        .font(TextStyle::new(9.5, 600.0))
                        .color(thumb_fg)
                        .truncate(),
                );

            let meta = col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(4.0)
                        .child(
                            text(format!("Page {}", idx + 1))
                                .font(TextStyle::new(12.0, if is_active { 600.0 } else { 500.0 }))
                                .color(if is_active { t.text } else { t.text_dim })
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            theme::icon_button(
                                t,
                                if page.bookmarked {
                                    &icons::ICON_BOOKMARK_FILL
                                } else {
                                    &icons::ICON_BOOKMARK
                                },
                                12.0,
                                22.0,
                                if page.bookmarked {
                                    t.warning
                                } else {
                                    t.text_faint
                                },
                                "Toggle page bookmark",
                            )
                            .on_press(sdk::on_module::<Self>(move |m| {
                                if let Some(p) = m.doc.pages.get_mut(idx) {
                                    p.bookmarked = !p.bookmarked;
                                    m.dirty = true;
                                }
                            })),
                        ),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(if item_count == 1 {
                                "1 item".to_string()
                            } else {
                                format!("{item_count} items")
                            })
                            .font(theme::ts_small())
                            .color(t.text_faint),
                        )
                        .children(page.has_pdf().then(|| {
                            theme::pill(t, "PDF", t.accent_soft, t.accent_text)
                        })),
                );

            list = list.child(
                row()
                    .key(format!("drawing-page-thumb-{idx}"))
                    .w_full()
                    .padding(7.0)
                    .gap(8.0)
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
                    .child(thumb)
                    .child(meta)
                    .on_press(sdk::on_module::<Self>(move |m| m.go_to_page(idx))),
            );
        }

        let can_up = active_idx > 0;
        let can_down = active_idx + 1 < total;
        let can_delete = total > 1;
        let dim = t.text_faint.alpha(0.35);

        let page_actions = row()
            .w_full()
            .pt(6.0)
            .gap(2.0)
            .center_y()
            .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
            .child(
                theme::icon_button(t, &theme::ICON_COPY, 13.0, 26.0, t.text_dim, "Duplicate page")
                    .key("drawing-page-duplicate")
                    .on_press(sdk::on_module::<Self>(|m| m.duplicate_current_page())),
            )
            .child(
                theme::icon_button(
                    t,
                    &icons::ICON_CHEVRON_UP,
                    13.0,
                    26.0,
                    if can_up { t.text_dim } else { dim },
                    "Move page up",
                )
                .on_press(sdk::on_module::<Self>(move |m| {
                    m.move_page(active_idx, -1);
                })),
            )
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_CHEVRON_DOWN,
                    13.0,
                    26.0,
                    if can_down { t.text_dim } else { dim },
                    "Move page down",
                )
                .on_press(sdk::on_module::<Self>(move |m| {
                    m.move_page(active_idx, 1);
                })),
            )
            .child(el().grow(1.0))
            .child(
                theme::icon_button(
                    t,
                    &theme::ICON_TRASH,
                    13.0,
                    26.0,
                    if can_delete { t.danger } else { dim },
                    "Delete page",
                )
                .key("drawing-page-delete")
                .on_press(sdk::on_module::<Self>(move |m| {
                    m.delete_page_at(active_idx);
                })),
            );

        let paper_section = self.view_paper_section(t);

        col()
            .key("drawing-pages-drawer")
            .w(228.0)
            .h_full()
            .min_h(0.0)
            .padding(10.0)
            .gap(8.0)
            .fill(t.dock)
            .border_sides([0.0, 1.0, 0.0, 0.0], t.separator)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(theme::section_label(t, "Pages"))
                    .child(theme::pill(t, total.to_string(), t.field, t.text_dim))
                    .child(el().grow(1.0))
                    .child(
                        theme::icon_button(
                            t,
                            &theme::ICON_PLUS,
                            13.0,
                            24.0,
                            t.text_dim,
                            "Add page",
                        )
                        .key("drawing-pages-add-btn")
                        .on_press(sdk::on_module::<Self>(|m| m.add_page_like_current())),
                    ),
            )
            .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list))
            .child(page_actions)
            .child(paper_section)
    }

    fn view_paper_section(&self, t: &Tokens) -> El {
        let Some(page) = self.doc.pages.get(self.active_page_idx) else {
            return el();
        };
        let active_tpl = template_short_name(&page.template);
        let active_paper = page.paper_color;
        let is_portrait = page.orientation == PaperOrientation::Portrait;

        let presets = template_presets();
        let mut tpl_rows = col().w_full().gap(4.0);
        for chunk in presets.chunks(3) {
            let mut r = row().w_full().gap(4.0);
            for (name, tpl) in chunk {
                let selected = active_tpl == *name;
                let tpl_clone = tpl.clone();
                r = r.child(
                    row()
                        .grow(1.0)
                        .h(24.0)
                        .center()
                        .radius(t.radius_sm)
                        .fill(if selected { t.accent_soft } else { t.field })
                        .border(
                            1.0,
                            if selected { t.accent } else { Color::TRANSPARENT },
                        )
                        .hover(if selected { t.accent_soft } else { t.hover })
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(format!("{name} template"))
                        .child(
                            text(*name)
                                .font(TextStyle::new(10.5, if selected { 600.0 } else { 450.0 }))
                                .color(if selected { t.accent_text } else { t.text_dim }),
                        )
                        .on_press(sdk::on_module::<Self>(move |m| {
                            m.set_current_page_template(tpl_clone.clone());
                        })),
                );
            }
            tpl_rows = tpl_rows.child(r);
        }

        let paper_options: [(PaperColor, &'static str, Color); 4] = [
            (PaperColor::White, "White paper", Color::WHITE),
            (PaperColor::Cream, "Cream paper", theme::rgb(252, 248, 235)),
            (PaperColor::Sepia, "Sepia paper", theme::rgb(245, 235, 212)),
            (PaperColor::Dark, "Dark paper", theme::rgb(30, 32, 38)),
        ];
        let mut paper_row = row().w_full().gap(6.0).center_y();
        for (paper, tip, swatch_col) in paper_options {
            let selected = active_paper == paper;
            paper_row = paper_row.child(
                row()
                    .size(26.0, 26.0)
                    .center()
                    .radius(13.0)
                    .border(
                        if selected { 2.0 } else { 1.0 },
                        if selected { t.accent } else { Color::TRANSPARENT },
                    )
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(tip)
                    .help(tip)
                    .child(
                        el().size(18.0, 18.0)
                            .radius(9.0)
                            .fill(swatch_col)
                            .border(1.0, theme::rgba(128, 128, 128, 120)),
                    )
                    .on_press(sdk::on_module::<Self>(move |m| {
                        m.set_current_page_paper(paper);
                    })),
            );
        }

        let orient_btn = |label: &'static str, selected: bool| {
            row()
                .grow(1.0)
                .h(24.0)
                .center()
                .radius(t.radius_sm)
                .fill(if selected { t.accent_soft } else { t.field })
                .border(1.0, if selected { t.accent } else { Color::TRANSPARENT })
                .hover(if selected { t.accent_soft } else { t.hover })
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label)
                .child(
                    text(label)
                        .font(TextStyle::new(11.0, if selected { 600.0 } else { 450.0 }))
                        .color(if selected { t.accent_text } else { t.text_dim }),
                )
                .on_press(sdk::on_module::<Self>(move |m| {
                    if !selected {
                        m.toggle_current_page_orientation();
                    }
                }))
        };

        col()
            .w_full()
            .pt(8.0)
            .gap(6.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(icon(&icons::ICON_TEMPLATE, 12.0).color(t.text_faint))
                    .child(theme::section_label(t, "Paper & Template")),
            )
            .child(tpl_rows)
            .child(paper_row)
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .child(orient_btn("Portrait", is_portrait))
                    .child(orient_btn("Landscape", !is_portrait)),
            )
    }
}
