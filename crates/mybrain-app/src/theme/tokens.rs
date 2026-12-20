//! Theme definitions, design tokens, and typography helpers.

use rune::{Color, TextStyle};
use rune_kit::{Kit, PaletteSeed};
use serde::{Deserialize, Serialize};

use crate::theme::colors::{rgb, rgba};

/// Maximum width of rendered prose / editor text for comfortable reading.
pub const READABLE_WIDTH: f32 = 760.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    /// PhotoCraft Studio: near-black surfaces, rounded cards, soft violet accent.
    #[default]
    Studio,
    /// PhotoCraft Studio Light: light surfaces, purple accent.
    StudioLight,
    /// Photoshop Spectrum Pro dark: flat charcoal panels, blue accent.
    Pro,
    /// Ethan Schoonover's Solarized Dark palette.
    SolarizedDark,
    /// GNOME libadwaita dark theme.
    AdwaitaDark,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 5] = [
        ThemeKind::Studio,
        ThemeKind::StudioLight,
        ThemeKind::Pro,
        ThemeKind::SolarizedDark,
        ThemeKind::AdwaitaDark,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeKind::Studio => "Studio (Dark)",
            ThemeKind::StudioLight => "Studio (Light)",
            ThemeKind::Pro => "Pro (Charcoal)",
            ThemeKind::SolarizedDark => "Solarized Dark",
            ThemeKind::AdwaitaDark => "Adwaita Dark",
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, ThemeKind::StudioLight)
    }

    #[allow(dead_code)]
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|k| *k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn from_str_or_default(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "studio" => Self::Studio,
            "studiolight" | "studio_light" | "light" => Self::StudioLight,
            "pro" => Self::Pro,
            "solarizeddark" | "solarized_dark" => Self::SolarizedDark,
            "adwaitadark" | "adwaita_dark" => Self::AdwaitaDark,
            _ => Self::default(),
        }
    }
}

impl std::fmt::Display for ThemeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThemeKind::Studio => write!(f, "Studio"),
            ThemeKind::StudioLight => write!(f, "StudioLight"),
            ThemeKind::Pro => write!(f, "Pro"),
            ThemeKind::SolarizedDark => write!(f, "SolarizedDark"),
            ThemeKind::AdwaitaDark => write!(f, "AdwaitaDark"),
        }
    }
}

/// Colour and shape tokens adapted directly from PhotoCraft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub kind: ThemeKind,
    pub chrome: Color,
    pub canvas: Color,
    pub dock: Color,
    pub card: Color,
    pub card_border: Color,
    pub field: Color,
    pub field_border: Color,
    pub hover: Color,
    pub pressed: Color,
    pub text: Color,
    pub text_dim: Color,
    pub text_faint: Color,
    pub icon: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub accent_text: Color,
    pub separator: Color,
    pub shadow: Color,
    pub primary_bg: Color,
    pub primary_text: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
    pub radius_sm: f32,
    pub radius: f32,
    pub radius_lg: f32,
}

impl Tokens {
    pub fn for_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Studio => Tokens {
                kind,
                chrome: rgb(20, 20, 21),
                canvas: rgb(14, 14, 15),
                dock: rgb(17, 17, 18),
                card: rgb(26, 26, 28),
                card_border: rgb(40, 40, 44),
                field: rgb(35, 35, 38),
                field_border: rgb(52, 52, 57),
                hover: rgb(44, 44, 48),
                pressed: rgb(56, 56, 62),
                text: rgb(236, 236, 240),
                text_dim: rgb(150, 150, 158),
                text_faint: rgb(96, 96, 104),
                icon: rgb(196, 196, 204),
                accent: rgb(139, 124, 246),
                accent_soft: rgba(139, 124, 246, 46),
                accent_border: rgba(160, 148, 255, 110),
                accent_text: rgb(214, 208, 255),
                separator: rgb(38, 38, 42),
                shadow: rgba(0, 0, 0, 140),
                primary_bg: rgb(246, 246, 248),
                primary_text: rgb(12, 12, 14),
                danger: rgb(240, 96, 96),
                warning: rgb(240, 190, 90),
                success: rgb(105, 210, 135),
                radius_sm: 6.0,
                radius: 8.0,
                radius_lg: 12.0,
            },
            ThemeKind::StudioLight => Tokens {
                kind,
                chrome: rgb(246, 246, 248),
                canvas: rgb(226, 226, 230),
                dock: rgb(240, 240, 243),
                card: rgb(252, 252, 253),
                card_border: rgb(222, 222, 228),
                field: rgb(242, 242, 245),
                field_border: rgb(214, 214, 220),
                hover: rgb(232, 232, 237),
                pressed: rgb(220, 220, 226),
                text: rgb(24, 24, 28),
                text_dim: rgb(96, 96, 106),
                text_faint: rgb(150, 150, 160),
                icon: rgb(60, 60, 68),
                accent: rgb(108, 92, 231),
                accent_soft: rgba(108, 92, 231, 36),
                accent_border: rgba(108, 92, 231, 120),
                accent_text: rgb(80, 64, 200),
                separator: rgb(226, 226, 232),
                shadow: rgba(0, 0, 0, 50),
                primary_bg: rgb(20, 20, 24),
                primary_text: rgb(250, 250, 252),
                danger: rgb(210, 60, 60),
                warning: rgb(190, 130, 20),
                success: rgb(50, 160, 80),
                radius_sm: 6.0,
                radius: 8.0,
                radius_lg: 12.0,
            },
            ThemeKind::Pro => Tokens {
                kind,
                chrome: rgb(50, 50, 50),
                canvas: rgb(40, 40, 40),
                dock: rgb(30, 30, 30),
                card: rgb(50, 50, 50),
                card_border: rgb(30, 30, 30),
                field: rgb(36, 36, 36),
                field_border: rgb(74, 74, 74),
                hover: rgb(66, 66, 66),
                pressed: rgb(78, 78, 78),
                text: rgb(222, 222, 222),
                text_dim: rgb(178, 178, 178),
                text_faint: rgb(128, 128, 128),
                icon: rgb(200, 200, 200),
                accent: rgb(55, 142, 240),
                accent_soft: rgb(78, 78, 78),
                accent_border: rgb(55, 142, 240),
                accent_text: Color::WHITE,
                separator: rgb(30, 30, 30),
                shadow: rgba(0, 0, 0, 150),
                primary_bg: rgb(55, 142, 240),
                primary_text: Color::WHITE,
                danger: rgb(236, 91, 98),
                warning: rgb(232, 176, 70),
                success: rgb(90, 200, 120),
                radius_sm: 4.0,
                radius: 6.0,
                radius_lg: 8.0,
            },
            ThemeKind::SolarizedDark => Tokens {
                kind,
                chrome: rgb(7, 54, 66),
                canvas: rgb(0, 43, 54),
                dock: rgb(0, 37, 47),
                card: rgb(7, 54, 66),
                card_border: rgb(0, 37, 47),
                field: rgb(0, 37, 47),
                field_border: rgb(21, 80, 95),
                hover: rgb(14, 74, 90),
                pressed: rgb(18, 89, 107),
                text: rgb(131, 148, 150),
                text_dim: rgb(101, 123, 131),
                text_faint: rgb(88, 110, 117),
                icon: rgb(147, 161, 161),
                accent: rgb(38, 139, 210),
                accent_soft: rgba(38, 139, 210, 46),
                accent_border: rgba(38, 139, 210, 120),
                accent_text: rgb(253, 246, 227),
                separator: rgb(0, 37, 47),
                shadow: rgba(0, 0, 0, 150),
                primary_bg: rgb(38, 139, 210),
                primary_text: rgb(253, 246, 227),
                danger: rgb(220, 50, 47),
                warning: rgb(181, 137, 0),
                success: rgb(133, 153, 0),
                radius_sm: 6.0,
                radius: 8.0,
                radius_lg: 12.0,
            },
            ThemeKind::AdwaitaDark => Tokens {
                kind,
                chrome: rgb(46, 46, 50),
                canvas: rgb(29, 29, 32),
                dock: rgb(34, 34, 38),
                card: rgb(54, 54, 58),
                card_border: rgb(64, 64, 68),
                field: rgb(64, 64, 68),
                field_border: rgb(76, 76, 80),
                hover: rgb(72, 72, 76),
                pressed: rgb(86, 86, 90),
                text: Color::WHITE,
                text_dim: rgb(192, 192, 194),
                text_faint: rgb(145, 145, 148),
                icon: rgb(235, 235, 237),
                accent: rgb(53, 132, 228),
                accent_soft: rgba(53, 132, 228, 60),
                accent_border: rgba(120, 174, 237, 140),
                accent_text: rgb(120, 174, 237),
                separator: rgb(24, 24, 27),
                shadow: rgba(0, 0, 0, 140),
                primary_bg: rgb(53, 132, 228),
                primary_text: Color::WHITE,
                danger: rgb(255, 123, 99),
                warning: rgb(248, 228, 92),
                success: rgb(87, 227, 137),
                radius_sm: 6.0,
                radius: 9.0,
                radius_lg: 12.0,
            },
        }
    }

    /// Derive a `rune_kit::Kit` tuned to match Brainwash's PhotoCraft palette.
    pub fn to_kit(&self) -> Kit {
        let mut kit = Kit::from_palette(PaletteSeed {
            bg: self.canvas,
            fg: self.text,
            accent: self.accent,
        });
        kit.c.page = self.canvas;
        kit.c.bg_base = self.card;
        kit.c.bg_deep = self.dock;
        kit.c.layer_01 = self.chrome;
        kit.c.layer_02 = self.card;
        kit.c.layer_03 = self.field;
        kit.c.layer_04 = self.hover;
        kit.c.bg_accent = self.accent;
        kit.c.text_base = self.text;
        kit.c.text_muted = self.text_dim;
        kit.c.text_faint = self.text_faint;
        kit.c.text_accent = self.accent_text;
        kit.c.icon_base = self.icon;
        kit.c.icon_muted = self.text_dim;
        kit.c.icon_faint = self.text_faint;
        kit.c.border_muted = self.separator;
        kit.c.border_base = self.card_border;
        kit.c.border_strong = self.field_border;
        kit.c.border_focus = self.accent;
        kit.c.hover = self.hover;
        kit.c.pressed = self.pressed;
        kit.radius.sm = self.radius_sm;
        kit.radius.md = self.radius;
        kit.radius.lg = self.radius_lg;
        kit
    }
}

pub fn ts_caption() -> TextStyle {
    TextStyle::new(10.5, 600.0)
}

pub fn ts_small() -> TextStyle {
    TextStyle::new(11.5, 400.0)
}

pub fn ts_label() -> TextStyle {
    TextStyle::new(12.0, 500.0)
}

pub fn ts_body() -> TextStyle {
    TextStyle::new(13.0, 400.0)
}

pub fn ts_body_bold() -> TextStyle {
    TextStyle::new(13.0, 600.0)
}

pub fn ts_title() -> TextStyle {
    TextStyle::new(15.0, 600.0)
}

pub fn ts_heading() -> TextStyle {
    TextStyle::new(18.0, 650.0)
}

pub fn ts_mono(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0).mono()
}
