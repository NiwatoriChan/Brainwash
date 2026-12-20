//! Color conversion and parsing helpers for Brainwash themes.

use rune::Color;

use crate::theme::Tokens;

/// Convert an 8-bit sRGB channel (0..=255) to linear light (`0.0..=1.0`).
fn srgb_to_linear(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Construct an opaque `rune::Color` from 8-bit sRGB channels.
pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: srgb_to_linear(r),
        g: srgb_to_linear(g),
        b: srgb_to_linear(b),
        a: 1.0,
    }
}

/// Construct a straight-alpha `rune::Color` from 8-bit sRGB+A channels.
pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color {
        r: srgb_to_linear(r),
        g: srgb_to_linear(g),
        b: srgb_to_linear(b),
        a: a as f32 / 255.0,
    }
}

/// Kind of note, derived from its folder, used for coloured dots in lists.
pub fn note_kind_color(id: &str, t: &Tokens) -> Color {
    if id.starts_with("Daily/") {
        t.accent
    } else if id.starts_with("Events/") {
        t.warning
    } else if id.starts_with("Quick Notes/") {
        t.success
    } else {
        t.text_faint
    }
}

/// Checks if a string begins with an emoji, returning the emoji substring and the remainder of the text.
pub fn split_leading_emoji(s: &str) -> Option<(&str, &str)> {
    let mut chars = s.chars().peekable();
    let first = *chars.peek()?;
    let is_emoji_char = |c: char| {
        ('\u{1F000}'..='\u{1FAFF}').contains(&c)
            || ('\u{2600}'..='\u{27BF}').contains(&c)
            || ('\u{2300}'..='\u{23FF}').contains(&c)
            || ('\u{2B50}'..='\u{2B55}').contains(&c)
            || c == '\u{FE0E}'
            || c == '\u{FE0F}'
            || c == '\u{200D}'
    };

    if !is_emoji_char(first) || first == '\u{FE0E}' || first == '\u{FE0F}' || first == '\u{200D}' {
        return None;
    }

    let mut byte_len = 0;
    while let Some(&c) = chars.peek() {
        if is_emoji_char(c) {
            byte_len += c.len_utf8();
            chars.next();
        } else {
            break;
        }
    }

    if byte_len == 0 {
        return None;
    }

    let emoji = &s[..byte_len];
    let rest = s[byte_len..].trim_start();
    Some((emoji, rest))
}

/// Parse hex code (e.g. "#RRGGBB" or "#RGB") into a `rune::Color`.
pub fn parse_hex_color(hex_str: &str) -> Option<Color> {
    let hex = hex_str.trim().strip_prefix('#').unwrap_or(hex_str.trim());
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        return Some(rgb(r, g, b));
    } else if hex.len() == 3 {
        let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
        return Some(rgb(r, g, b));
    }
    None
}

/// Parse a color string (named color or hex) into `rune::Color`.
pub fn parse_color_str(color_str: &str) -> Option<Color> {
    let s = color_str.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("default") {
        return None;
    }
    match s.to_ascii_lowercase().as_str() {
        "coral" => Some(rgb(235, 87, 87)),
        "peach" => Some(rgb(242, 153, 74)),
        "sand" => Some(rgb(242, 201, 76)),
        "mint" => Some(rgb(39, 174, 96)),
        "sage" => Some(rgb(78, 140, 110)),
        "teal" => Some(rgb(45, 156, 219)),
        "sky" | "fog" => Some(rgb(86, 204, 242)),
        "storm" => Some(rgb(47, 128, 237)),
        "dusk" => Some(rgb(111, 82, 216)),
        "lavender" => Some(rgb(155, 81, 224)),
        "pink" | "blossom" => Some(rgb(235, 87, 137)),
        "clay" => Some(rgb(180, 130, 100)),
        "amber" => Some(rgb(217, 119, 6)),
        "violet" => Some(rgb(124, 58, 237)),
        _ => {
            for def in mybrain_core::settings::default_color_palette() {
                if def.name.eq_ignore_ascii_case(s) {
                    return parse_hex_color(&def.hex);
                }
            }
            parse_hex_color(s)
        }
    }
}
