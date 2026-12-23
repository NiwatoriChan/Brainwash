//! Crisp 16×16 vector SVG icons for the Drawing studio toolbar and inspectors.

use rune::Icon;

pub static ICON_PEN: Icon = Icon {
    name: "bw-draw-pen",
    view: 16.0,
    body: r#"<path d="M11.6 2.2L13.8 4.4L5.8 12.4L2.2 13.8L3.6 10.2L11.6 2.2Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M9.6 4.2L11.8 6.4" stroke="currentColor" stroke-width="1.2"/>"#,
};

pub static ICON_HIGHLIGHTER: Icon = Icon {
    name: "bw-draw-highlighter",
    view: 16.0,
    body: r#"<path d="M9.5 2.4L13.6 6.5L7.4 12.7L3.3 8.6L9.5 2.4Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M3.3 8.6L2.2 12.4L5.6 13.2L7.4 12.7" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><path d="M2.2 14H12.8" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};

pub static ICON_ERASER: Icon = Icon {
    name: "bw-draw-eraser",
    view: 16.0,
    body: r#"<path d="M7.8 2.8L13.2 8.2L7.4 14H4.2L2 11.8L7.8 2.8Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M4.8 7.5L9.2 11.9M7.4 14H13.8" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};

pub static ICON_TAPE: Icon = Icon {
    name: "bw-draw-tape",
    view: 16.0,
    body: r#"<rect x="2" y="4.5" width="12" height="7" rx="1.2" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M5 4.5L3.5 11.5M9 4.5L7.5 11.5M12.5 4.5L11 11.5" stroke="currentColor" stroke-width="1.15" stroke-linecap="round"/>"#,
};

pub static ICON_LASSO: Icon = Icon {
    name: "bw-draw-lasso",
    view: 16.0,
    body: r#"<ellipse cx="8" cy="7.2" rx="5.5" ry="4.4" stroke="currentColor" stroke-width="1.3" stroke-dasharray="2.4 1.8" fill="none"/><circle cx="5.2" cy="11.2" r="1.4" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M4.4 12.4L3.2 14.2" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};

pub static ICON_SHAPES: Icon = Icon {
    name: "bw-draw-shapes",
    view: 16.0,
    body: r#"<rect x="2.2" y="7.8" width="6.2" height="6" rx="1" stroke="currentColor" stroke-width="1.25" fill="none"/><circle cx="11.2" cy="5.2" r="3" stroke="currentColor" stroke-width="1.25" fill="none"/>"#,
};

pub static ICON_TEXT: Icon = Icon {
    name: "bw-draw-text",
    view: 16.0,
    body: r#"<path d="M3 4V2.8H13V4M8 2.8V13.2M5.8 13.2H10.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_LASER: Icon = Icon {
    name: "bw-draw-laser",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.2" fill="currentColor"/><path d="M8 2V4M8 12V14M2 8H4M12 8H14M3.8 3.8L5.2 5.2M10.8 10.8L12.2 12.2M12.2 3.8L10.8 5.2M5.2 10.8L3.8 12.2" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};

pub static ICON_HAND: Icon = Icon {
    name: "bw-draw-hand",
    view: 16.0,
    body: r#"<path d="M5 8V4.2C5 3.6 5.5 3.1 6.1 3.1C6.7 3.1 7.2 3.6 7.2 4.2V7.2M7.2 7V2.8C7.2 2.2 7.7 1.7 8.3 1.7C8.9 1.7 9.4 2.2 9.4 2.8V7.2M9.4 7.2V3.6C9.4 3 9.9 2.5 10.5 2.5C11.1 2.5 11.6 3 11.6 3.6V8.2M11.6 8.2C11.6 7.4 12.3 6.8 13 7C13.6 7.2 13.8 8 13.6 8.8L12.8 11.8C12.3 13.4 10.8 14.3 9 14.3C6.8 14.3 5.2 13.1 4.2 11.1L2.6 8.2C2.3 7.6 2.5 6.9 3.1 6.6C3.7 6.3 4.4 6.5 4.7 7.1L5 8" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_LINE: Icon = Icon {
    name: "bw-shape-line",
    view: 16.0,
    body: r#"<path d="M3 13L13 3" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};

pub static ICON_ARROW: Icon = Icon {
    name: "bw-shape-arrow",
    view: 16.0,
    body: r#"<path d="M3 13L12.8 3.2M8.2 3H13V7.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_RECT: Icon = Icon {
    name: "bw-shape-rect",
    view: 16.0,
    body: r#"<rect x="2.5" y="3.5" width="11" height="9" rx="1.2" stroke="currentColor" stroke-width="1.35" fill="none"/>"#,
};

pub static ICON_ELLIPSE: Icon = Icon {
    name: "bw-shape-ellipse",
    view: 16.0,
    body: r#"<ellipse cx="8" cy="8" rx="5.6" ry="4.4" stroke="currentColor" stroke-width="1.35" fill="none"/>"#,
};

pub static ICON_TRIANGLE: Icon = Icon {
    name: "bw-shape-triangle",
    view: 16.0,
    body: r#"<path d="M8 2.6L13.6 13H2.4L8 2.6Z" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_PAGES: Icon = Icon {
    name: "bw-draw-pages",
    view: 16.0,
    body: r#"<rect x="2.2" y="2.2" width="4.8" height="5" rx="0.8" stroke="currentColor" stroke-width="1.2" fill="none"/><rect x="9" y="2.2" width="4.8" height="5" rx="0.8" stroke="currentColor" stroke-width="1.2" fill="none"/><rect x="2.2" y="8.8" width="4.8" height="5" rx="0.8" stroke="currentColor" stroke-width="1.2" fill="none"/><rect x="9" y="8.8" width="4.8" height="5" rx="0.8" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};

pub static ICON_TEMPLATE: Icon = Icon {
    name: "bw-draw-template",
    view: 16.0,
    body: r#"<rect x="2.4" y="2.4" width="11.2" height="11.2" rx="1.4" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M2.4 6H13.6M2.4 9.6H13.6M6 2.4V13.6" stroke="currentColor" stroke-width="1.1"/>"#,
};

pub static ICON_BOOKMARK: Icon = Icon {
    name: "bw-draw-bookmark",
    view: 16.0,
    body: r#"<path d="M4 2.4H12V13.8L8 11L4 13.8V2.4Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_BOOKMARK_FILL: Icon = Icon {
    name: "bw-draw-bookmark-fill",
    view: 16.0,
    body: r#"<path d="M4 2.4H12V13.8L8 11L4 13.8V2.4Z" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" fill="currentColor"/>"#,
};

pub static ICON_CHEVRON_UP: Icon = Icon {
    name: "bw-draw-up",
    view: 16.0,
    body: r#"<path d="M3.8 10L8 5.8L12.2 10" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_FIT: Icon = Icon {
    name: "bw-draw-fit",
    view: 16.0,
    body: r#"<path d="M2.5 5.8V2.5H5.8M10.2 2.5H13.5V5.8M13.5 10.2V13.5H10.2M5.8 13.5H2.5V10.2" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ICON_MINUS: Icon = Icon {
    name: "bw-draw-minus",
    view: 16.0,
    body: r#"<path d="M3.2 8H12.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};
