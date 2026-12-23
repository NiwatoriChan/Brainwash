//! Shared declarative Rune UI widget helpers.

use rune::{Color, Cursor, El, Icon, TextStyle, col, el, icon, row, text};

use crate::theme::colors::rgba;
use crate::theme::tokens::{Tokens, ts_caption, ts_small};

/// Thin horizontal separator line.
pub fn hairline_h(t: &Tokens) -> El {
    el().w_full().h(1.0).fill(t.separator)
}

/// Thin vertical separator line.
pub fn hairline_v(t: &Tokens) -> El {
    el().w(1.0).h_full().fill(t.separator)
}

/// Small uppercase section caption (e.g. "EXPLORER", "PINNED", "BACKLINKS").
pub fn section_label(t: &Tokens, caption: &str) -> El {
    text(caption.to_uppercase())
        .font(ts_caption())
        .color(t.text_faint)
}

/// Rounded status or tag pill.
pub fn pill(_t: &Tokens, label: impl Into<String>, bg: Color, fg: Color) -> El {
    row()
        .px(7.0)
        .h(20.0)
        .center_y()
        .radius(10.0)
        .fill(bg)
        .child(text(label.into()).font(TextStyle::new(11.0, 500.0)).color(fg))
}

/// Subtle ghost text button (no border/fill until hovered).
pub fn ghost_button(t: &Tokens, label: impl Into<String>, fg: Color) -> El {
    let label = label.into();
    row()
        .px(8.0)
        .h(26.0)
        .center_y()
        .radius(t.radius_sm)
        .hover(t.hover)
        .press(t.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.clone())
        .child(text(label).font(TextStyle::new(12.5, 500.0)).color(fg))
}

/// Compact borderless icon button with hover background.
pub fn icon_button(
    t: &Tokens,
    ic: &'static Icon,
    size: f32,
    box_size: f32,
    fg: Color,
    tooltip: &'static str,
) -> El {
    row()
        .size(box_size, box_size)
        .center()
        .radius(t.radius_sm)
        .hover(t.hover)
        .press(t.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(tooltip)
        .help(tooltip)
        .child(icon(ic, size).color(fg))
}

/// Primary accent CTA button.
pub fn primary_button(t: &Tokens, label: impl Into<String>) -> El {
    let label = label.into();
    row()
        .px(12.0)
        .h(28.0)
        .center()
        .radius(t.radius_sm)
        .fill(t.accent)
        .hover(t.accent.alpha(0.88))
        .press(t.accent.alpha(0.76))
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.clone())
        .child(text(label).font(TextStyle::new(12.5, 600.0)).color(Color::WHITE))
}

/// Standard secondary bordered button.
pub fn secondary_button(t: &Tokens, label: impl Into<String>) -> El {
    let label = label.into();
    row()
        .px(10.0)
        .h(28.0)
        .center()
        .radius(t.radius_sm)
        .fill(t.field)
        .border(1.0, t.field_border)
        .hover(t.hover)
        .press(t.pressed)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.clone())
        .child(text(label).font(TextStyle::new(12.5, 500.0)).color(t.text))
}

/// Sidebar / explorer row with optional left accent bar, color dot or emoji, and trailing label.
pub fn list_row(
    t: &Tokens,
    title: &str,
    selected: bool,
    dot: Option<Color>,
    leading_emoji: Option<&str>,
    trailing: Option<&str>,
    indent: f32,
) -> El {
    let fg = if selected { t.text } else { t.text_dim };
    let mut r = row()
        .w_full()
        .h(26.0)
        .pl(8.0 + indent)
        .pr(8.0)
        .gap(6.0)
        .center_y()
        .radius(t.radius_sm)
        .hover(if selected { t.accent_soft } else { t.hover })
        .cursor(Cursor::Pointer)
        .role("treeitem")
        .label(title.to_string());

    if selected {
        r = r
            .fill(t.accent_soft)
            .child(el().absolute(0.0, 4.0).size(3.0, 18.0).radius(1.5).fill(t.accent));
    }

    if let Some(em) = leading_emoji {
        r = r.child(text(em).font(TextStyle::new(12.5, 400.0)).color(dot.unwrap_or(fg)));
    } else if let Some(c) = dot {
        r = r.child(el().size(6.0, 6.0).radius(3.0).fill(c));
    }

    r = r.child(
        text(title)
            .font(TextStyle::new(13.0, if selected { 550.0 } else { 400.0 }))
            .color(fg)
            .grow(1.0)
            .truncate(),
    );

    if let Some(tr) = trailing {
        r = r.child(text(tr).font(ts_small()).color(t.text_faint));
    }
    r
}

/// Standard modal dialog card wrapped in a dim scrim.
pub fn modal_overlay<S: 'static>(
    key: &'static str,
    width: f32,
    t: &Tokens,
    content: El,
    on_close: impl Fn(&mut S) + 'static,
) -> El {
    let card = col()
        .key(key)
        .w(width)
        .max_w_full()
        .max_h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(12.0)
        .radius(t.radius_lg)
        .fill(t.card)
        .border(1.0, t.card_border)
        .shadow(12.0, 32.0, t.shadow)
        .role("dialog")
        .modal(true, on_close)
        .child(content);

    el()
        .key(format!("{key}-scrim"))
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .px(12.0)
        .py(12.0)
        .fill(rgba(0, 0, 0, 145))
        .center()
        .child(card)
}

/// Context menu card positioned at a screen point `[x, y]`.
pub fn context_menu_shell(key: &'static str, at: [f32; 2], t: &Tokens, items: Vec<El>) -> El {
    let x = at[0].max(8.0);
    let y = at[1].max(8.0);
    let mut c = col()
        .key(key)
        .absolute(x, y)
        .min_w(180.0)
        .padding(4.0)
        .gap(2.0)
        .radius(t.radius)
        .fill(t.card)
        .border(1.0, t.card_border)
        .shadow(8.0, 24.0, t.shadow)
        .role("menu");
    for item in items {
        c = c.child(item);
    }
    c
}

/// Single row inside a context menu.
pub fn context_menu_item(
    t: &Tokens,
    ic: Option<&'static Icon>,
    label: &str,
    danger: bool,
) -> El {
    let fg = if danger { t.danger } else { t.text };
    let mut r = row()
        .w_full()
        .h(26.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(t.radius_sm)
        .hover(if danger { t.danger.alpha(0.16) } else { t.hover })
        .cursor(Cursor::Pointer)
        .role("menuitem")
        .label(label.to_string());
    if let Some(ic) = ic {
        r = r.child(icon(ic, 13.0).color(fg));
    }
    r.child(text(label).font(TextStyle::new(12.5, 450.0)).color(fg))
}
