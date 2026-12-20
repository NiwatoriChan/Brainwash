//! Inline run, list, image, table, and code-language extractors for the HTML DOM.

use crate::modules::html_reader::dom::{Node, is_raw_skip_tag};
use crate::modules::html_reader::parser::{HtmlBlock, HtmlInline, HtmlListItem, find_first_tag};
use crate::modules::html_reader::url::resolve_url;

#[derive(Default, Clone, Copy)]
pub(super) struct InlineStyle {
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) strike: bool,
    pub(super) mark: bool,
    pub(super) code: bool,
}

pub(super) fn collect_inlines(
    node: &Node,
    base_url: Option<&str>,
    out: &mut Vec<HtmlInline>,
    st: InlineStyle,
) {
    match node {
        Node::Text(t) => {
            if !t.is_empty() {
                push_styled_text(out, t, st);
            }
        }
        Node::Element { tag, children, .. } => {
            if is_raw_skip_tag(tag) {
                return;
            }
            match tag.as_str() {
                "br" => out.push(HtmlInline::Text(" ".into())),
                "img" => {
                    if let Some(src) = node.attr("src") {
                        let resolved = resolve_href_if_http(base_url, src);
                        out.push(HtmlInline::Image {
                            src: resolved,
                            alt: node.attr("alt").unwrap_or("").to_string(),
                        });
                    }
                }
                "a" => {
                    let href = node
                        .attr("href")
                        .map(|h| resolve_href_if_http(base_url, h))
                        .unwrap_or_default();
                    let label = node.plain_text(false);
                    if !label.is_empty() {
                        out.push(HtmlInline::Link { label, href });
                    }
                }
                "strong" | "b" => {
                    let next = InlineStyle { bold: true, ..st };
                    for ch in children {
                        collect_inlines(ch, base_url, out, next);
                    }
                }
                "em" | "i" => {
                    let next = InlineStyle { italic: true, ..st };
                    for ch in children {
                        collect_inlines(ch, base_url, out, next);
                    }
                }
                "del" | "s" | "strike" => {
                    let next = InlineStyle { strike: true, ..st };
                    for ch in children {
                        collect_inlines(ch, base_url, out, next);
                    }
                }
                "mark" => {
                    let next = InlineStyle { mark: true, ..st };
                    for ch in children {
                        collect_inlines(ch, base_url, out, next);
                    }
                }
                "code" | "kbd" | "samp" => {
                    let next = InlineStyle { code: true, ..st };
                    for ch in children {
                        collect_inlines(ch, base_url, out, next);
                    }
                }
                _ => {
                    for ch in children {
                        collect_inlines(ch, base_url, out, st);
                    }
                }
            }
        }
    }
}

fn push_styled_text(out: &mut Vec<HtmlInline>, text: &str, st: InlineStyle) {
    let cleaned = if st.code {
        text.to_string()
    } else {
        let mut s = String::with_capacity(text.len());
        let mut prev_ws = false;
        for c in text.chars() {
            if c.is_whitespace() {
                if !prev_ws {
                    s.push(' ');
                    prev_ws = true;
                }
            } else {
                s.push(c);
                prev_ws = false;
            }
        }
        s
    };
    if cleaned.is_empty() {
        return;
    }
    let item = if st.code {
        HtmlInline::Code(cleaned)
    } else if st.mark {
        HtmlInline::Mark(cleaned)
    } else if st.strike {
        HtmlInline::Strike(cleaned)
    } else if st.bold {
        HtmlInline::Bold(cleaned)
    } else if st.italic {
        HtmlInline::Italic(cleaned)
    } else {
        HtmlInline::Text(cleaned)
    };
    out.push(item);
}

pub(super) fn normalize_inlines(raw: Vec<HtmlInline>) -> Vec<HtmlInline> {
    let mut out: Vec<HtmlInline> = Vec::new();
    for item in raw {
        match item {
            HtmlInline::Text(s) => {
                if let Some(HtmlInline::Text(prev)) = out.last_mut() {
                    if prev.ends_with(' ') && s.starts_with(' ') {
                        prev.push_str(s.trim_start());
                    } else {
                        prev.push_str(&s);
                    }
                } else {
                    out.push(HtmlInline::Text(s));
                }
            }
            other => out.push(other),
        }
    }
    if let Some(HtmlInline::Text(first)) = out.first_mut() {
        let t = first.trim_start().to_string();
        *first = t;
        if first.is_empty() {
            out.remove(0);
        }
    }
    if let Some(HtmlInline::Text(last)) = out.last_mut() {
        let t = last.trim_end().to_string();
        *last = t;
        if last.is_empty() {
            out.pop();
        }
    }
    out
}

pub(super) fn collect_list_items(
    list_node: &Node,
    base_url: Option<&str>,
    indent: usize,
    out: &mut Vec<HtmlListItem>,
) {
    let Node::Element { children, .. } = list_node else {
        return;
    };
    for child in children {
        if let Node::Element {
            tag,
            children: li_children,
            ..
        } = child
        {
            if tag != "li" {
                continue;
            }
            let mut inlines = Vec::new();
            let mut nested = Vec::new();
            for sub in li_children {
                if let Node::Element { tag: stag, .. } = sub {
                    if stag == "ul" || stag == "ol" {
                        nested.push(sub);
                        continue;
                    }
                }
                collect_inlines(sub, base_url, &mut inlines, InlineStyle::default());
            }
            let inlines = normalize_inlines(inlines);
            if !inlines.is_empty() {
                out.push(HtmlListItem { indent, inlines });
            }
            for sub in nested {
                collect_list_items(sub, base_url, indent + 1, out);
            }
        }
    }
}

pub(super) fn extract_image_block(
    node: &Node,
    base_url: Option<&str>,
    caption: Option<String>,
) -> Option<HtmlBlock> {
    let src = node.attr("src")?.trim();
    if src.is_empty() || src.to_ascii_lowercase().starts_with("data:") {
        return None;
    }
    let resolved = resolve_href_if_http(base_url, src);
    let alt = node.attr("alt").unwrap_or("").to_string();
    let width = node
        .attr("width")
        .and_then(|w| w.trim_end_matches("px").trim().parse::<f32>().ok())
        .filter(|&w| w > 0.0);
    Some(HtmlBlock::Image {
        src: resolved,
        alt,
        caption,
        width,
    })
}

pub(super) fn extract_table(table_node: &Node) -> Option<HtmlBlock> {
    let mut headers = Vec::new();
    let mut rows = Vec::new();
    collect_table_rows(table_node, false, &mut headers, &mut rows);
    if headers.is_empty() && rows.is_empty() {
        return None;
    }
    Some(HtmlBlock::Table { headers, rows })
}

fn collect_table_rows(
    node: &Node,
    in_thead: bool,
    headers: &mut Vec<String>,
    rows: &mut Vec<Vec<String>>,
) {
    if let Node::Element { tag, children, .. } = node {
        match tag.as_str() {
            "thead" => {
                for ch in children {
                    collect_table_rows(ch, true, headers, rows);
                }
            }
            "tr" => {
                let mut row_cells = Vec::new();
                let mut all_th = !children.is_empty();
                let mut saw_cell = false;
                for ch in children {
                    if let Node::Element { tag: ctag, .. } = ch {
                        if ctag == "th" || ctag == "td" {
                            saw_cell = true;
                            if ctag != "th" {
                                all_th = false;
                            }
                            row_cells.push(ch.plain_text(false));
                        }
                    }
                }
                if saw_cell {
                    if (in_thead || all_th) && headers.is_empty() {
                        *headers = row_cells;
                    } else {
                        rows.push(row_cells);
                    }
                }
            }
            _ => {
                for ch in children {
                    collect_table_rows(ch, in_thead, headers, rows);
                }
            }
        }
    }
}

pub(super) fn find_code_lang(pre: &Node) -> Option<String> {
    let check_class = |n: &Node| -> Option<String> {
        let cls = n.attr("class")?;
        for part in cls.split_whitespace() {
            if let Some(l) = part
                .strip_prefix("language-")
                .or_else(|| part.strip_prefix("lang-"))
            {
                if !l.is_empty() {
                    return Some(l.to_string());
                }
            }
        }
        None
    };
    check_class(pre).or_else(|| find_first_tag(pre, "code").and_then(check_class))
}

pub(super) fn resolve_href_if_http(base_url: Option<&str>, href: &str) -> String {
    match base_url {
        Some(base) if is_http(base) => resolve_url(base, href),
        _ => href.trim().to_string(),
    }
}

pub(super) fn is_http(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://")
}
