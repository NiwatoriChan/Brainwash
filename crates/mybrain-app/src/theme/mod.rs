//! PhotoCraft-inspired sleek design system, theme tokens, SVG icons, and shared Rune UI helpers.
//!
//! - **Studio** (Dark): Near-black surfaces, soft violet accent, rounded cards.
//! - **Studio Light**: Clean, low-glare light surfaces with purple accent.
//! - **Pro**: Photoshop-inspired dark charcoal surfaces with electric blue accent.
//! - **Solarized Dark**: Classic Ethan Schoonover palette (base03/base02/base0 with Solarized blue).
//! - **Adwaita Dark**: GNOME libadwaita palette with blue accents.

pub mod colors;
pub mod icons;
pub mod tokens;
pub mod widgets;

pub use colors::*;
pub use icons::*;
pub use tokens::*;
pub use widgets::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_leading_emoji() {
        assert_eq!(split_leading_emoji("📝 Note"), Some(("📝", "Note")));
        assert_eq!(split_leading_emoji("🚀 Launch"), Some(("🚀", "Launch")));
        assert_eq!(split_leading_emoji("Plain note"), None);
        assert_eq!(split_leading_emoji("123 Numbers"), None);
    }

    #[test]
    fn test_all_themes_and_kit_conversion() {
        for kind in ThemeKind::ALL {
            let t = Tokens::for_kind(kind);
            let kit = t.to_kit();
            assert_eq!(t.kind, kind);
            assert_eq!(kit.c.bg_accent, t.accent);
            assert_eq!(ThemeKind::from_str_or_default(&kind.to_string()), kind);
        }
        assert_eq!(parse_hex_color("#eb5757"), Some(rgb(235, 87, 87)));
        assert_eq!(parse_hex_color("#f00"), Some(rgb(255, 0, 0)));
        assert!(parse_color_str("coral").is_some());
        assert!(parse_color_str("default").is_none());
    }
}
