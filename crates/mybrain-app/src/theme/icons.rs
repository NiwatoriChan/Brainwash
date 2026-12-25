//! Crisp vector SVG icons (`rune::Icon`) and ribbon icon resolver.

use rune::Icon;

pub static ICON_CALENDAR: Icon = Icon {
    name: "bw-calendar",
    view: 16.0,
    body: r#"<rect x="2.2" y="3.2" width="11.6" height="10.6" rx="1.6" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M2.2 6.5H13.8M5.2 2V4.3M10.8 2V4.3" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><circle cx="6" cy="9.4" r="0.9" fill="currentColor"/><circle cx="10" cy="9.4" r="0.9" fill="currentColor"/>"#,
};

pub static ICON_GRAPH: Icon = Icon {
    name: "bw-graph",
    view: 16.0,
    body: r#"<path d="M4.5 11.2L8 4.2L12.1 10.2M4.5 11.2L12.1 10.2" stroke="currentColor" stroke-width="1.2" fill="none"/><circle cx="8" cy="3.8" r="1.8" fill="currentColor"/><circle cx="4" cy="11.4" r="1.8" fill="currentColor"/><circle cx="12.2" cy="10.4" r="1.8" fill="currentColor"/>"#,
};

pub static ICON_FOLDER: Icon = Icon {
    name: "bw-folder",
    view: 16.0,
    body: r#"<path d="M2.2 4.5C2.2 3.7 2.8 3.1 3.6 3.1H6.3L7.8 4.7H12.4C13.2 4.7 13.8 5.3 13.8 6.1V11.6C13.8 12.4 13.2 13 12.4 13H3.6C2.8 13 2.2 12.4 2.2 11.6V4.5Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_DRAWING: Icon = Icon {
    name: "bw-drawing",
    view: 16.0,
    body: r#"<path d="M11.6 2.8L13.2 4.4L5.6 12L3 13L4 10.4L11.6 2.8Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M9.6 4.8L11.2 6.4" stroke="currentColor" stroke-width="1.2"/>"#,
};

pub static ICON_BOLT: Icon = Icon {
    name: "bw-bolt",
    view: 16.0,
    body: r#"<path d="M9.2 2L3.5 9H7.8L6.8 14L12.5 7H8.2L9.2 2Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_SEARCH: Icon = Icon {
    name: "bw-search",
    view: 16.0,
    body: r#"<circle cx="7" cy="7" r="4.1" stroke="currentColor" stroke-width="1.35" fill="none"/><path d="M10.1 10.1L13.4 13.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/>"#,
};

pub static ICON_VAULT: Icon = Icon {
    name: "bw-vault",
    view: 16.0,
    body: r#"<rect x="2.2" y="2.5" width="11.6" height="11" rx="1.6" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M2.2 8H13.8" stroke="currentColor" stroke-width="1.2"/><circle cx="8" cy="5.2" r="0.8" fill="currentColor"/><circle cx="8" cy="10.8" r="0.8" fill="currentColor"/>"#,
};

pub static ICON_GEAR: Icon = Icon {
    name: "bw-gear",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.2" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M8 2V3.6M8 12.4V14M2 8H3.6M12.4 8H14M3.7 3.7L4.9 4.9M11.1 11.1L12.3 12.3M12.3 3.7L11.1 4.9M4.9 11.1L3.7 12.3" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};

pub static ICON_LINK: Icon = Icon {
    name: "bw-link",
    view: 16.0,
    body: r#"<path d="M6.8 9.2L9.2 6.8M5.8 7L4.4 8.4C3.5 9.3 3.5 10.7 4.4 11.6C5.3 12.5 6.7 12.5 7.6 11.6L9 10.2M10.2 9L11.6 7.6C12.5 6.7 12.5 5.3 11.6 4.4C10.7 3.5 9.3 3.5 8.4 4.4L7 5.8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_PENCIL: Icon = Icon {
    name: "bw-pencil",
    view: 16.0,
    body: r#"<path d="M11.2 2.6L13.4 4.8L5.4 12.8L2.8 13.2L3.2 10.6L11.2 2.6Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_CANVAS: Icon = Icon {
    name: "bw-canvas",
    view: 16.0,
    body: r#"<rect x="2.2" y="2.6" width="4.8" height="4.4" rx="1" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="9" y="9" width="4.8" height="4.4" rx="1" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M7 4.8H10.5C11.1 4.8 11.4 5.2 11.4 5.8V9" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};

pub static ICON_SIDEBAR: Icon = Icon {
    name: "bw-sidebar",
    view: 16.0,
    body: r#"<rect x="2.2" y="3" width="11.6" height="10" rx="1.6" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M6 3V13" stroke="currentColor" stroke-width="1.25"/>"#,
};

pub static ICON_CLOSE: Icon = Icon {
    name: "bw-close",
    view: 16.0,
    body: r#"<path d="M4.2 4.2L11.8 11.8M11.8 4.2L4.2 11.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

pub static ICON_PIN: Icon = Icon {
    name: "bw-pin",
    view: 16.0,
    body: r#"<path d="M9.8 2.6L13.4 6.2L11.8 7.8L9.6 6.8L6.8 9.6L7.8 11.8L6.2 13.4L4.2 11.4L2.4 13.6L4.6 11.8L2.6 9.8L4.2 8.2L6.4 9.2L9.2 6.4L8.2 4.2L9.8 2.6Z" stroke="currentColor" stroke-width="1.1" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_IMAGE: Icon = Icon {
    name: "bw-image",
    view: 16.0,
    body: r#"<rect x="2.2" y="3" width="11.6" height="10" rx="1.5" stroke="currentColor" stroke-width="1.25" fill="none"/><circle cx="5.7" cy="6.2" r="1.1" fill="currentColor"/><path d="M3.2 11.6L6.6 8.2L9.2 10.6L11 9L12.8 11.6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_EYE: Icon = Icon {
    name: "bw-eye",
    view: 16.0,
    body: r#"<path d="M1.8 8C3.2 5.2 5.4 3.8 8 3.8C10.6 3.8 12.8 5.2 14.2 8C12.8 10.8 10.6 12.2 8 12.2C5.4 12.2 3.2 10.8 1.8 8Z" stroke="currentColor" stroke-width="1.25" fill="none"/><circle cx="8" cy="8" r="1.9" fill="currentColor"/>"#,
};

pub static ICON_EYE_OFF: Icon = Icon {
    name: "bw-eye-off",
    view: 16.0,
    body: r#"<path d="M2.5 2.5L13.5 13.5M4.4 5.4C3.3 6.1 2.4 7 1.8 8C3.2 10.8 5.4 12.2 8 12.2C9.2 12.2 10.3 11.9 11.3 11.3M6.9 3.9C7.3 3.8 7.6 3.8 8 3.8C10.6 3.8 12.8 5.2 14.2 8C13.7 9 13 9.8 12.2 10.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_LOCK: Icon = Icon {
    name: "bw-lock",
    view: 16.0,
    body: r#"<rect x="3.5" y="7.2" width="9" height="6.2" rx="1.4" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M5.4 7.2V5.3C5.4 3.8 6.6 2.6 8 2.6C9.4 2.6 10.6 3.8 10.6 5.3V7.2" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_UNLOCK: Icon = Icon {
    name: "bw-unlock",
    view: 16.0,
    body: r#"<rect x="3.5" y="7.2" width="9" height="6.2" rx="1.4" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M5.4 7.2V5.3C5.4 3.8 6.6 2.6 8 2.6C9.2 2.6 10.2 3.4 10.5 4.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_CUT: Icon = Icon {
    name: "bw-cut",
    view: 16.0,
    body: r#"<circle cx="4.5" cy="11.5" r="1.8" stroke="currentColor" stroke-width="1.2" fill="none"/><circle cx="11.5" cy="11.5" r="1.8" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M5.8 10.2L11.8 3.2M10.2 10.2L4.2 3.2" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#,
};

pub static ICON_COPY: Icon = Icon {
    name: "bw-copy",
    view: 16.0,
    body: r#"<rect x="5.4" y="5.4" width="7.8" height="8" rx="1.2" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M10.6 5.4V3.8C10.6 3.2 10.1 2.7 9.5 2.7H3.8C3.2 2.7 2.7 3.2 2.7 3.8V9.5C2.7 10.1 3.2 10.6 3.8 10.6H5.4" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};

pub static ICON_PASTE: Icon = Icon {
    name: "bw-paste",
    view: 16.0,
    body: r#"<rect x="3.2" y="3.8" width="9.6" height="9.6" rx="1.3" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M6 3.8V2.9C6 2.5 6.3 2.2 6.7 2.2H9.3C9.7 2.2 10 2.5 10 2.9V3.8" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};

pub static ICON_SELECT_ALL: Icon = Icon {
    name: "bw-select-all",
    view: 16.0,
    body: r#"<rect x="3" y="3" width="10" height="10" rx="1.2" stroke="currentColor" stroke-width="1.2" stroke-dasharray="2 1.8" fill="none"/><path d="M5.5 6.2H10.5M5.5 8.2H10.5M5.5 10.2H8.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#,
};

pub static ICON_TRASH: Icon = Icon {
    name: "bw-trash",
    view: 16.0,
    body: r#"<path d="M3 4.5H13M6.2 4.5V3.1C6.2 2.7 6.5 2.4 6.9 2.4H9.1C9.5 2.4 9.8 2.7 9.8 3.1V4.5M4.5 4.5L5.2 12.7C5.2 13.1 5.6 13.4 6 13.4H10C10.4 13.4 10.8 13.1 10.8 12.7L11.5 4.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" fill="none"/>"#,
};

pub static ICON_CHECK: Icon = Icon {
    name: "bw-check",
    view: 16.0,
    body: r#"<path d="M3.2 8.4L6.4 11.6L12.8 4.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_OPEN_EXTERNAL: Icon = Icon {
    name: "bw-open-external",
    view: 16.0,
    body: r#"<path d="M9.5 2.8H13.2V6.5M13.2 2.8L7.2 8.8M11.6 9.5V12.2C11.6 12.8 11.1 13.2 10.5 13.2H3.8C3.2 13.2 2.8 12.8 2.8 12.2V5.5C2.8 4.9 3.2 4.4 3.8 4.4H6.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_PLUS: Icon = Icon {
    name: "bw-plus",
    view: 16.0,
    body: r#"<path d="M8 3.2V12.8M3.2 8H12.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

pub static ICON_CHEVRON_RIGHT: Icon = Icon {
    name: "bw-chevron-right",
    view: 16.0,
    body: r#"<path d="M6.2 3.8L10.4 8L6.2 12.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_CHEVRON_DOWN: Icon = Icon {
    name: "bw-chevron-down",
    view: 16.0,
    body: r#"<path d="M3.8 6.2L8 10.4L12.2 6.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_MORE: Icon = Icon {
    name: "bw-more",
    view: 16.0,
    body: r#"<circle cx="3.8" cy="8" r="1.2" fill="currentColor"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/><circle cx="12.2" cy="8" r="1.2" fill="currentColor"/>"#,
};

pub static ICON_NOTE: Icon = Icon {
    name: "bw-note",
    view: 16.0,
    body: r#"<path d="M4 2.4H9.6L12.6 5.4V12.6C12.6 13.2 12.1 13.6 11.5 13.6H4C3.4 13.6 3 13.2 3 12.6V3.4C3 2.8 3.4 2.4 4 2.4Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><path d="M9.4 2.4V5.6H12.6M5.2 8.2H10.4M5.2 10.6H8.6" stroke="currentColor" stroke-width="1.15" stroke-linecap="round"/>"#,
};

pub static ICON_UNDO: Icon = Icon {
    name: "bw-undo",
    view: 16.0,
    body: r#"<path d="M5.4 4.2L2.6 7L5.4 9.8M2.8 7H9.6C11.7 7 13.2 8.5 13.2 10.4C13.2 12 12 13 10.4 13H8.6" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_REDO: Icon = Icon {
    name: "bw-redo",
    view: 16.0,
    body: r#"<path d="M10.6 4.2L13.4 7L10.6 9.8M13.2 7H6.4C4.3 7 2.8 8.5 2.8 10.4C2.8 12 4 13 5.6 13H7.4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_LAYERS: Icon = Icon {
    name: "bw-layers",
    view: 16.0,
    body: r#"<path d="M8 2.4L13.4 5.4L8 8.4L2.6 5.4L8 2.4Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><path d="M2.6 8.2L8 11.2L13.4 8.2M2.6 10.8L8 13.8L13.4 10.8" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_PDF: Icon = Icon {
    name: "bw-pdf",
    view: 16.0,
    body: r#"<path d="M4 2.4H9.6L12.6 5.4V12.6C12.6 13.2 12.1 13.6 11.5 13.6H4C3.4 13.6 3 13.2 3 12.6V3.4C3 2.8 3.4 2.4 4 2.4Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><path d="M5.2 9.8H7C7.6 9.8 8 9.4 8 8.8C8 8.2 7.6 7.8 7 7.8H5.2V11.2M9.5 11.2V7.8H11" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_SUN: Icon = Icon {
    name: "bw-sun",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.6" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M8 2V3.5M8 12.5V14M2 8H3.5M12.5 8H14M3.8 3.8L4.9 4.9M11.1 11.1L12.2 12.2M12.2 3.8L11.1 4.9M4.9 11.1L3.8 12.2" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};

pub static ICON_MOON: Icon = Icon {
    name: "bw-moon",
    view: 16.0,
    body: r#"<path d="M12.8 10.1C11.9 10.5 10.9 10.7 9.9 10.7C6.8 10.7 4.3 8.2 4.3 5.1C4.3 4.1 4.5 3.1 5 2.2C3.1 3.2 1.8 5.2 1.8 7.5C1.8 10.9 4.6 13.7 8 13.7C10.2 13.7 12.1 12.4 13.1 10.6L12.8 10.1Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_ARROW_LEFT: Icon = Icon {
    name: "bw-arrow-left",
    view: 16.0,
    body: r#"<path d="M12.6 8H3.4M7 4.2L3.2 8L7 11.8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_ARROW_RIGHT: Icon = Icon {
    name: "bw-arrow-right",
    view: 16.0,
    body: r#"<path d="M3.4 8H12.6M9 4.2L12.8 8L9 11.8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_SYNC: Icon = Icon {
    name: "bw-sync",
    view: 16.0,
    body: r#"<path d="M12.9 6.6A5.2 5.2 0 0 0 3.7 4.7M3.1 9.4A5.2 5.2 0 0 0 12.3 11.3" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/><path d="M3.2 2.4V5.1H5.9M12.8 13.6V10.9H10.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Map a ribbon button icon name or emoji string to a crisp `rune::Icon`.
pub fn ribbon_icon(name: &str) -> &'static Icon {
    match name {
        "calendar" | "📅" | "🗓" | "🗓️" | "events" => &ICON_CALENDAR,
        "graph" | "🕸" | "🕸️" => &ICON_GRAPH,
        "folder" | "📁" | "explorer" => &ICON_FOLDER,
        "drawing" | "🎨" | "palette" => &ICON_DRAWING,
        "quick_note" | "⚡" | "bolt" => &ICON_BOLT,
        "search" | "🔍" => &ICON_SEARCH,
        "vault" | "🗄" | "🗄️" => &ICON_VAULT,
        "settings" | "⚙" | "⚙️" => &ICON_GEAR,
        "link" | "🔗" | "backlinks" => &ICON_LINK,
        "notes" | "pencil" | "📝" => &ICON_PENCIL,
        "canvas" => &ICON_CANVAS,
        "sync" | "google_sync" | "🔄" => &ICON_SYNC,
        _ => &ICON_NOTE,
    }
}
