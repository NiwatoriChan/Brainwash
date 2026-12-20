//! Live Markdown editor syntax highlighting and smart list continuation.

use rune::Span;

use crate::theme::Tokens;

/// Highlight Markdown syntax elements into Rune `Span` ranges for the live editor.
pub fn highlight_markdown_spans(src: &str, t: &Tokens) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut offset = 0usize;
    let mut in_fence = false;

    for line in src.split_inclusive('\n') {
        let len = line.len();
        let trimmed = line.trim_end_matches('\n').trim_end_matches('\r');
        let line_end = offset + trimmed.len();

        if trimmed.starts_with("```") {
            spans.push(Span::new(offset, line_end).color(t.accent_text).bold());
            in_fence = !in_fence;
        } else if in_fence {
            spans.push(Span::new(offset, line_end).color(t.text_dim));
        } else if trimmed.starts_with('#') {
            spans.push(Span::new(offset, line_end).color(t.accent_text).bold());
        } else if trimmed.starts_with('>') {
            spans.push(Span::new(offset, line_end).color(t.text_dim));
        } else {
            let lead_ws = trimmed.len() - trimmed.trim_start().len();
            let rest = &trimmed[lead_ws..];
            if rest.starts_with("- [ ] ") || rest.starts_with("- [x] ") || rest.starts_with("- [X] ") {
                spans.push(Span::new(offset + lead_ws, offset + lead_ws + 5).color(t.accent));
            } else if rest.starts_with("- ") || rest.starts_with("* ") || rest.starts_with("+ ") {
                spans.push(Span::new(offset + lead_ws, offset + lead_ws + 1).color(t.accent));
            }

            let mut search_from = 0;
            while let Some(open) = trimmed[search_from..].find("[[") {
                let s_idx = search_from + open;
                if let Some(close) = trimmed[s_idx + 2..].find("]]") {
                    let e_idx = s_idx + 2 + close + 2;
                    spans.push(Span::new(offset + s_idx, offset + e_idx).color(t.accent_text));
                    search_from = e_idx;
                } else {
                    break;
                }
            }
        }
        offset += len;
    }
    spans
}

/// Compute smart Markdown list continuation when pressing Enter at `cursor`.
/// Returns `(text_to_insert, bytes_before_cursor_to_remove)`.
pub fn compute_smart_list_continuation(buf: &str, cursor: usize) -> Option<(String, usize)> {
    let cursor = cursor.min(buf.len());
    let before = &buf[..cursor];
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line = &buf[line_start..cursor];

    let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
    let indent = &line[..indent_len];
    let rest = &line[indent_len..];

    for prefix in ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] ", "* [X] "] {
        if let Some(after) = rest.strip_prefix(prefix) {
            if after.trim().is_empty() {
                return Some((String::new(), line.len()));
            }
            let bullet = if prefix.starts_with('*') { '*' } else { '-' };
            return Some((format!("\n{indent}{bullet} [ ] "), 0));
        }
    }

    for bullet in ["- ", "* ", "+ "] {
        if let Some(after) = rest.strip_prefix(bullet) {
            if after.trim().is_empty() {
                return Some((String::new(), line.len()));
            }
            return Some((format!("\n{indent}{bullet}"), 0));
        }
    }

    let digits_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    if digits_end > 0 {
        let after_digits = &rest[digits_end..];
        if let Some(after) = after_digits.strip_prefix(". ") {
            if after.trim().is_empty() {
                return Some((String::new(), line.len()));
            }
            if let Ok(n) = rest[..digits_end].parse::<usize>() {
                return Some((format!("\n{indent}{}. ", n + 1), 0));
            }
        }
    }

    None
}
