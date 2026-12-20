//! Color palette definitions for Quick Note cards.

use rune::Color;

use crate::theme::{self, Tokens};

pub struct QuickColorDef {
    pub id: &'static str,
    pub label: &'static str,
    pub dark_rgb: [u8; 3],
    pub light_rgb: [u8; 3],
    pub dot_rgb: [u8; 3],
}

pub const QUICK_COLORS: &[QuickColorDef] = &[
    QuickColorDef { id: "default", label: "Default", dark_rgb: [26, 26, 28], light_rgb: [252, 252, 253], dot_rgb: [140, 140, 145] },
    QuickColorDef { id: "coral", label: "Coral", dark_rgb: [52, 28, 30], light_rgb: [253, 232, 232], dot_rgb: [235, 87, 87] },
    QuickColorDef { id: "peach", label: "Peach", dark_rgb: [54, 38, 22], light_rgb: [254, 240, 225], dot_rgb: [242, 153, 74] },
    QuickColorDef { id: "sand", label: "Sand", dark_rgb: [50, 44, 22], light_rgb: [254, 249, 224], dot_rgb: [242, 201, 76] },
    QuickColorDef { id: "mint", label: "Mint", dark_rgb: [24, 46, 34], light_rgb: [228, 248, 236], dot_rgb: [39, 174, 96] },
    QuickColorDef { id: "teal", label: "Teal", dark_rgb: [22, 42, 52], light_rgb: [225, 244, 252], dot_rgb: [45, 156, 219] },
    QuickColorDef { id: "sky", label: "Sky", dark_rgb: [24, 38, 56], light_rgb: [226, 240, 254], dot_rgb: [86, 204, 242] },
    QuickColorDef { id: "dusk", label: "Dusk", dark_rgb: [34, 28, 54], light_rgb: [235, 230, 252], dot_rgb: [111, 82, 216] },
    QuickColorDef { id: "lavender", label: "Lavender", dark_rgb: [44, 28, 54], light_rgb: [243, 231, 253], dot_rgb: [155, 81, 224] },
    QuickColorDef { id: "pink", label: "Blossom", dark_rgb: [52, 26, 40], light_rgb: [253, 230, 241], dot_rgb: [235, 87, 137] },
    QuickColorDef { id: "clay", label: "Clay", dark_rgb: [44, 34, 28], light_rgb: [244, 236, 230], dot_rgb: [180, 130, 100] },
];

pub(super) fn color_bg(color_id: &str, dark: bool, t: &Tokens) -> Color {
    QUICK_COLORS
        .iter()
        .find(|c| c.id == color_id)
        .map(|c| {
            let [r, g, b] = if dark { c.dark_rgb } else { c.light_rgb };
            theme::rgb(r, g, b)
        })
        .unwrap_or(t.card)
}
