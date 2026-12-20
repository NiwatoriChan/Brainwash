//! High-level HTML document model, Reader Mode selection, and block extraction.

use crate::modules::html_reader::dom::{
    Node, build_dom, collapse_ws, is_block_tag, is_hidden, is_raw_skip_tag, is_reader_skip_tag,
};
use crate::modules::html_reader::extract::{
    InlineStyle, collect_inlines, collect_list_items, extract_image_block, extract_table,
    find_code_lang, is_http, normalize_inlines,
};
use crate::modules::html_reader::markdown::{count_words, first_heading_text, total_block_chars};
use crate::modules::html_reader::url::resolve_url;

pub use crate::modules::html_reader::markdown::document_to_markdown;

const MAX_BLOCKS: usize = 600;

#[derive(Debug, Clone)]
pub struct HtmlDocument {
    pub title: String,
    pub description: Option<String>,
    pub base_href: Option<String>,
    pub blocks: Vec<HtmlBlock>,
    pub word_count: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone)]
pub enum HtmlBlock {
    Heading {
        level: u8,
        inlines: Vec<HtmlInline>,
    },
    Paragraph(Vec<HtmlInline>),
    Quote(Vec<HtmlInline>),
    List {
        ordered: bool,
        items: Vec<HtmlListItem>,
    },
    Code {
        lang: Option<String>,
        code: String,
    },
    Image {
        src: String,
        alt: String,
        caption: Option<String>,
        width: Option<f32>,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Rule,
}

#[derive(Debug, Clone)]
pub struct HtmlListItem {
    pub indent: usize,
    pub inlines: Vec<HtmlInline>,
}

#[derive(Debug, Clone)]
pub enum HtmlInline {
    Text(String),
    Bold(String),
    Italic(String),
    Strike(String),
    Mark(String),
    Code(String),
    Link { label: String, href: String },
    Image { src: String, alt: String },
}

/// Parses raw HTML into an [`HtmlDocument`].
pub fn parse_html(html: &str, base_url: Option<&str>, reader_mode: bool) -> HtmlDocument {
    let root = build_dom(html);

    let mut title = None;
    let mut og_title = None;
    let mut description = None;
    let mut og_description = None;
    let mut base_href = None;
    extract_metadata(
        &root,
        &mut title,
        &mut og_title,
        &mut description,
        &mut og_description,
        &mut base_href,
    );

    let effective_base: Option<String> = match (base_href.as_deref(), base_url) {
        (Some(bh), Some(bu)) if is_http(bu) => Some(resolve_url(bu, bh)),
        (Some(bh), _) if is_http(bh) => Some(bh.to_string()),
        (_, Some(bu)) => Some(bu.to_string()),
        _ => None,
    };

    let body = find_first_tag(&root, "body").unwrap_or(&root);
    let mut blocks = Vec::new();
    let mut truncated = false;

    if reader_mode {
        let target = pick_reader_root(body).unwrap_or(body);
        extract_blocks(
            target,
            effective_base.as_deref(),
            true,
            &mut blocks,
            &mut truncated,
        );
        if total_block_chars(&blocks) < 40 {
            blocks.clear();
            truncated = false;
            extract_blocks(
                body,
                effective_base.as_deref(),
                false,
                &mut blocks,
                &mut truncated,
            );
        }
    } else {
        extract_blocks(
            body,
            effective_base.as_deref(),
            false,
            &mut blocks,
            &mut truncated,
        );
    }

    let word_count = count_words(&blocks);
    let resolved_title = title
        .filter(|t| !t.is_empty())
        .or_else(|| og_title.filter(|t| !t.is_empty()))
        .or_else(|| first_heading_text(&blocks))
        .unwrap_or_else(|| "Untitled Page".to_string());

    HtmlDocument {
        title: resolved_title,
        description: description
            .filter(|d| !d.is_empty())
            .or_else(|| og_description.filter(|d| !d.is_empty())),
        base_href: effective_base,
        blocks,
        word_count,
        truncated,
    }
}

fn extract_metadata(
    node: &Node,
    title: &mut Option<String>,
    og_title: &mut Option<String>,
    desc: &mut Option<String>,
    og_desc: &mut Option<String>,
    base_href: &mut Option<String>,
) {
    if let Node::Element { tag, children, .. } = node {
        match tag.as_str() {
            "title" if title.is_none() => {
                let t = node.plain_text(false);
                if !t.is_empty() {
                    *title = Some(t);
                }
            }
            "base" if base_href.is_none() => {
                if let Some(h) = node.attr("href") {
                    *base_href = Some(h.trim().to_string());
                }
            }
            "meta" => {
                let content = node.attr("content").map(collapse_ws);
                if let Some(name) = node.attr("name") {
                    if name.eq_ignore_ascii_case("description") && desc.is_none() {
                        *desc = content;
                    }
                } else if let Some(prop) = node.attr("property") {
                    if prop.eq_ignore_ascii_case("og:title") && og_title.is_none() {
                        *og_title = content;
                    } else if prop.eq_ignore_ascii_case("og:description") && og_desc.is_none() {
                        *og_desc = content;
                    }
                }
            }
            _ => {
                for ch in children {
                    extract_metadata(ch, title, og_title, desc, og_desc, base_href);
                }
            }
        }
    }
}

pub(super) fn find_first_tag<'a>(node: &'a Node, target: &str) -> Option<&'a Node> {
    if let Node::Element { tag, children, .. } = node {
        if tag == target {
            return Some(node);
        }
        for ch in children {
            if let Some(found) = find_first_tag(ch, target) {
                return Some(found);
            }
        }
    }
    None
}

fn pick_reader_root(body: &Node) -> Option<&Node> {
    let mut best: Option<(&Node, usize)> = None;
    collect_reader_candidates(body, &mut best);
    best.and_then(|(node, len)| (len >= 120).then_some(node))
}

fn collect_reader_candidates<'a>(node: &'a Node, best: &mut Option<(&'a Node, usize)>) {
    if let Node::Element { tag, children, .. } = node {
        if is_reader_skip_tag(tag) || is_hidden(node) {
            return;
        }
        let is_candidate = tag == "article"
            || tag == "main"
            || node
                .attr("role")
                .is_some_and(|r| r.eq_ignore_ascii_case("main"));
        if is_candidate {
            let len = node.text_len();
            if best.is_none_or(|(_, best_len)| len > best_len) {
                *best = Some((node, len));
            }
        }
        for ch in children {
            collect_reader_candidates(ch, best);
        }
    }
}

struct NodeRef<'a>(&'a Node);

fn extract_blocks(
    node: &Node,
    base_url: Option<&str>,
    reader_mode: bool,
    out: &mut Vec<HtmlBlock>,
    truncated: &mut bool,
) {
    if out.len() >= MAX_BLOCKS {
        *truncated = true;
        return;
    }
    let Node::Element { tag, children, .. } = node else {
        return;
    };
    if is_raw_skip_tag(tag) || (reader_mode && (is_reader_skip_tag(tag) || is_hidden(node))) {
        return;
    }

    let mut pending_inlines: Vec<NodeRef<'_>> = Vec::new();
    let flush = |pending: &mut Vec<NodeRef<'_>>, blocks: &mut Vec<HtmlBlock>, trunc: &mut bool| {
        if pending.is_empty() {
            return;
        }
        let mut inlines = Vec::new();
        for nr in pending.drain(..) {
            collect_inlines(nr.0, base_url, &mut inlines, InlineStyle::default());
        }
        let inlines = normalize_inlines(inlines);
        if !inlines.is_empty() {
            if blocks.len() >= MAX_BLOCKS {
                *trunc = true;
            } else {
                blocks.push(HtmlBlock::Paragraph(inlines));
            }
        }
    };

    for child in children {
        if out.len() >= MAX_BLOCKS {
            *truncated = true;
            return;
        }
        match child {
            Node::Text(t) => {
                if !t.trim().is_empty() || !pending_inlines.is_empty() {
                    pending_inlines.push(NodeRef(child));
                }
            }
            Node::Element {
                tag: ctag,
                children: cchildren,
                ..
            } => {
                if is_raw_skip_tag(ctag)
                    || (reader_mode && (is_reader_skip_tag(ctag) || is_hidden(child)))
                {
                    continue;
                }
                if !is_block_tag(ctag) && ctag != "img" && ctag != "figure" {
                    pending_inlines.push(NodeRef(child));
                    continue;
                }
                flush(&mut pending_inlines, out, truncated);
                match ctag.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        let level = ctag.as_bytes()[1].saturating_sub(b'0').clamp(1, 6);
                        let mut inlines = Vec::new();
                        for sub in cchildren {
                            collect_inlines(sub, base_url, &mut inlines, InlineStyle::default());
                        }
                        let inlines = normalize_inlines(inlines);
                        if !inlines.is_empty() {
                            out.push(HtmlBlock::Heading { level, inlines });
                        }
                    }
                    "p" => {
                        let mut inlines = Vec::new();
                        for sub in cchildren {
                            collect_inlines(sub, base_url, &mut inlines, InlineStyle::default());
                        }
                        let inlines = normalize_inlines(inlines);
                        if !inlines.is_empty() {
                            out.push(HtmlBlock::Paragraph(inlines));
                        }
                    }
                    "blockquote" => {
                        let mut inlines = Vec::new();
                        for sub in cchildren {
                            collect_inlines(sub, base_url, &mut inlines, InlineStyle::default());
                        }
                        let inlines = normalize_inlines(inlines);
                        if !inlines.is_empty() {
                            out.push(HtmlBlock::Quote(inlines));
                        }
                    }
                    "pre" => {
                        let lang = find_code_lang(child);
                        let code = child.plain_text(true);
                        let code = code.trim_matches('\n').to_string();
                        if !code.is_empty() {
                            out.push(HtmlBlock::Code { lang, code });
                        }
                    }
                    "ul" | "ol" => {
                        let ordered = ctag == "ol";
                        let mut items = Vec::new();
                        collect_list_items(child, base_url, 0, &mut items);
                        if !items.is_empty() {
                            out.push(HtmlBlock::List { ordered, items });
                        }
                    }
                    "hr" => out.push(HtmlBlock::Rule),
                    "img" => {
                        if let Some(img) = extract_image_block(child, base_url, None) {
                            out.push(img);
                        }
                    }
                    "figure" => {
                        let caption =
                            find_first_tag(child, "figcaption").map(|c| c.plain_text(false));
                        if let Some(img_node) = find_first_tag(child, "img") {
                            if let Some(img) = extract_image_block(img_node, base_url, caption) {
                                out.push(img);
                            }
                        } else {
                            extract_blocks(child, base_url, reader_mode, out, truncated);
                        }
                    }
                    "table" => {
                        if let Some(tbl) = extract_table(child) {
                            out.push(tbl);
                        }
                    }
                    _ => extract_blocks(child, base_url, reader_mode, out, truncated),
                }
            }
        }
    }
    flush(&mut pending_inlines, out, truncated);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_mode_strips_nav_and_picks_article() {
        let html = r#"
        <!doctype html>
        <html>
          <head>
            <title>My &amp; Great Article</title>
            <meta name="description" content="A concise summary." />
            <style>body { color: red; } /* a < b */</style>
            <script>if (1 < 2) { console.log("<p>ignore</p>"); }</script>
          </head>
          <body>
            <nav><a href="/home">Home</a><a href="/about">About</a></nav>
            <article>
              <h1>Main Story</h1>
              <p>This article has enough body text to exceed the reader mode threshold and should be extracted cleanly without navigation chrome or footer boilerplate.</p>
              <p>Visit <a href="../docs/guide.html">the guide</a> for more details &mdash; it is <strong>really</strong> useful.</p>
            </article>
            <footer>Copyright 2026</footer>
          </body>
        </html>"#;

        let doc = parse_html(html, Some("https://example.com/blog/post.html"), true);
        assert_eq!(doc.title, "My & Great Article");
        assert_eq!(doc.description.as_deref(), Some("A concise summary."));
        assert!(doc.word_count > 20);

        let md = document_to_markdown(&doc);
        assert!(md.contains("# Main Story"));
        assert!(md.contains("[the guide](https://example.com/docs/guide.html)"));
        assert!(md.contains("**really**"));
        assert!(!md.contains("Home"));
        assert!(!md.contains("Copyright 2026"));
        assert!(!md.contains("ignore"));
    }

    #[test]
    fn reader_mode_falls_back_on_minimal_html() {
        let html = "<h1>Hi</h1><p>Short note.</p>";
        let doc = parse_html(html, None, true);
        assert_eq!(doc.title, "Hi");
        let md = document_to_markdown(&doc);
        assert!(md.contains("Short note."));
    }

    #[test]
    fn parses_code_table_and_base_href() {
        let html = r#"
        <html>
          <head><base href="https://docs.rs/demo/1.0/"></head>
          <body>
            <pre><code class="language-rust">fn main() { println!("hi"); }</code></pre>
            <table>
              <thead><tr><th>Name</th><th>Value</th></tr></thead>
              <tbody><tr><td>A</td><td>1</td></tr></tbody>
            </table>
            <p><a href="api/index.html">API</a></p>
          </body>
        </html>"#;
        let doc = parse_html(html, Some("https://example.com/old/"), false);
        let md = document_to_markdown(&doc);
        assert!(md.contains("```rust\nfn main() { println!(\"hi\"); }\n```"));
        assert!(md.contains("| Name | Value |"));
        assert!(md.contains("[API](https://docs.rs/demo/1.0/api/index.html)"));
    }
}
