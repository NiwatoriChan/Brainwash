//! Safe HTML5 tokenizer, DOM tree, and tag classification helpers.

use crate::modules::html_reader::url::decode_entities;

const MAX_DEPTH: usize = 128;

pub(super) enum Node {
    Element {
        tag: String,
        attrs: Vec<(String, String)>,
        children: Vec<Node>,
    },
    Text(String),
}

struct StartTag {
    name: String,
    attrs: Vec<(String, String)>,
    self_closing: bool,
    next_index: usize,
}

impl Node {
    pub(super) fn attr(&self, name: &str) -> Option<&str> {
        match self {
            Node::Element { attrs, .. } => attrs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str()),
            Node::Text(_) => None,
        }
    }

    pub(super) fn text_len(&self) -> usize {
        match self {
            Node::Text(t) => t.split_whitespace().map(str::len).sum(),
            Node::Element { tag, children, .. } => {
                if is_reader_skip_tag(tag) || is_hidden(self) {
                    0
                } else {
                    children.iter().map(Node::text_len).sum()
                }
            }
        }
    }

    pub(super) fn plain_text(&self, preserve_ws: bool) -> String {
        let mut out = String::new();
        self.collect_plain_text(preserve_ws, &mut out);
        if preserve_ws {
            out
        } else {
            collapse_ws(&out)
        }
    }

    fn collect_plain_text(&self, preserve_ws: bool, out: &mut String) {
        match self {
            Node::Text(t) => out.push_str(t),
            Node::Element { tag, children, .. } => {
                if tag == "br" {
                    out.push(if preserve_ws { '\n' } else { ' ' });
                    return;
                }
                if is_raw_skip_tag(tag) {
                    return;
                }
                for child in children {
                    child.collect_plain_text(preserve_ws, out);
                }
                if !preserve_ws && is_block_tag(tag) && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
        }
    }
}

pub(super) fn build_dom(html: &str) -> Node {
    let mut stack: Vec<Node> = vec![Node::Element {
        tag: "#root".into(),
        attrs: Vec::new(),
        children: Vec::new(),
    }];
    let bytes = html.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] != b'<' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'<' {
                i += 1;
            }
            let raw = &html[start..i];
            if !raw.is_empty() {
                if let Some(Node::Element { children, .. }) = stack.last_mut() {
                    children.push(Node::Text(decode_entities(raw)));
                }
            }
            continue;
        }

        // Comment <!-- ... -->
        if bytes[i..].starts_with(b"<!--") {
            i = find_subslice(bytes, i + 4, b"-->")
                .map(|p| p + 3)
                .unwrap_or(bytes.len());
            continue;
        }
        // CDATA <![CDATA[ ... ]]>
        if bytes[i..].starts_with(b"<![CDATA[") {
            i = find_subslice(bytes, i + 9, b"]]>")
                .map(|p| p + 3)
                .unwrap_or(bytes.len());
            continue;
        }
        // Declaration <!DOCTYPE ...> or processing instruction <? ... ?>
        if i + 1 < bytes.len() && (bytes[i + 1] == b'!' || bytes[i + 1] == b'?') {
            i = bytes[i + 1..]
                .iter()
                .position(|&b| b == b'>')
                .map(|p| i + 1 + p + 1)
                .unwrap_or(bytes.len());
            continue;
        }

        // Closing tag </tag>
        if i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let Some(gt) = bytes[i + 2..].iter().position(|&b| b == b'>') else {
                break;
            };
            let close_name = html[i + 2..i + 2 + gt].trim().to_ascii_lowercase();
            i += 2 + gt + 1;
            if let Some(pos) = stack
                .iter()
                .rposition(|n| matches!(n, Node::Element { tag, .. } if tag == &close_name))
            {
                if pos > 0 {
                    while stack.len() > pos {
                        let node = stack.pop().unwrap();
                        if let Some(Node::Element { children, .. }) = stack.last_mut() {
                            children.push(node);
                        }
                    }
                }
            }
            continue;
        }

        let Some(start_tag) = parse_start_tag(html, i) else {
            i += 1;
            continue;
        };
        i = start_tag.next_index;

        if is_raw_skip_tag(&start_tag.name) {
            if !start_tag.self_closing {
                i = skip_until_closing_tag(bytes, i, &start_tag.name);
            }
            continue;
        }

        let tag_name = start_tag.name;
        let elem = Node::Element {
            tag: tag_name.clone(),
            attrs: start_tag.attrs,
            children: Vec::new(),
        };
        if start_tag.self_closing || is_void_tag(&tag_name) || stack.len() >= MAX_DEPTH {
            if let Some(Node::Element { children, .. }) = stack.last_mut() {
                children.push(elem);
            }
        } else {
            // Auto-close sibling list items or paragraphs when unclosed.
            if matches!(tag_name.as_str(), "li" | "p") {
                if let Some(Node::Element { tag: top, .. }) = stack.last() {
                    if top == &tag_name {
                        let prev = stack.pop().unwrap();
                        if let Some(Node::Element { children, .. }) = stack.last_mut() {
                            children.push(prev);
                        }
                    }
                }
            }
            stack.push(elem);
        }
    }

    while stack.len() > 1 {
        let node = stack.pop().unwrap();
        if let Some(Node::Element { children, .. }) = stack.last_mut() {
            children.push(node);
        }
    }
    stack.pop().unwrap()
}

fn parse_start_tag(html: &str, start: usize) -> Option<StartTag> {
    let bytes = html.as_bytes();
    let mut i = start + 1;
    let name_start = i;
    while i < bytes.len()
        && !bytes[i].is_ascii_whitespace()
        && bytes[i] != b'>'
        && bytes[i] != b'/'
    {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let name = html[name_start..i].to_ascii_lowercase();
    let mut attrs = Vec::new();
    let mut self_closing = false;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'>' {
            i += 1;
            break;
        }
        if bytes[i] == b'/' {
            self_closing = true;
            i += 1;
            if i < bytes.len() && bytes[i] == b'>' {
                i += 1;
                break;
            }
            continue;
        }
        let k_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = html[k_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let raw = &html[v_start..i];
                if i < bytes.len() {
                    i += 1;
                }
                decode_entities(raw)
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                decode_entities(&html[v_start..i])
            }
        } else {
            String::new()
        };
        if !key.is_empty() {
            attrs.push((key, val));
        }
    }

    Some(StartTag {
        name,
        attrs,
        self_closing,
        next_index: i,
    })
}

fn skip_until_closing_tag(bytes: &[u8], start: usize, tag: &str) -> usize {
    let tag_bytes = tag.as_bytes();
    let mut i = start;
    while i + 2 + tag_bytes.len() < bytes.len() {
        if bytes[i] == b'<'
            && bytes[i + 1] == b'/'
            && bytes[i + 2..i + 2 + tag_bytes.len()]
                .iter()
                .zip(tag_bytes.iter())
                .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            let after = i + 2 + tag_bytes.len();
            if after >= bytes.len()
                || bytes[after] == b'>'
                || bytes[after].is_ascii_whitespace()
            {
                return bytes[after..]
                    .iter()
                    .position(|&b| b == b'>')
                    .map(|p| after + p + 1)
                    .unwrap_or(bytes.len());
            }
        }
        i += 1;
    }
    bytes.len()
}

fn find_subslice(haystack: &[u8], start: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || start >= haystack.len() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| start + p)
}

pub(super) fn is_hidden(node: &Node) -> bool {
    if node.attr("hidden").is_some() {
        return true;
    }
    if node
        .attr("aria-hidden")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    {
        return true;
    }
    if let Some(style) = node.attr("style") {
        let compact: String = style
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if compact.contains("display:none") || compact.contains("visibility:hidden") {
            return true;
        }
    }
    false
}

pub(super) fn is_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

pub(super) fn is_raw_skip_tag(tag: &str) -> bool {
    matches!(
        tag,
        "script"
            | "style"
            | "noscript"
            | "template"
            | "svg"
            | "iframe"
            | "canvas"
            | "object"
            | "audio"
            | "video"
    )
}

pub(super) fn is_reader_skip_tag(tag: &str) -> bool {
    matches!(
        tag,
        "nav" | "footer" | "aside" | "form" | "button" | "select" | "menu" | "dialog"
    )
}

pub(super) fn is_block_tag(tag: &str) -> bool {
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "details"
            | "dialog"
            | "div"
            | "dl"
            | "dt"
            | "dd"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "ul"
    )
}

pub(super) fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
