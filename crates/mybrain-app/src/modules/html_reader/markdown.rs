//! Markdown export and text-metric helpers for parsed HTML documents.

use crate::modules::html_reader::parser::{HtmlBlock, HtmlDocument, HtmlInline};

/// Converts a parsed [`HtmlDocument`] into clean Markdown for vault clipping.
pub fn document_to_markdown(doc: &HtmlDocument) -> String {
    let mut out = String::new();
    for block in &doc.blocks {
        match block {
            HtmlBlock::Heading { level, inlines } => {
                let hashes = "#".repeat((*level).clamp(1, 6) as usize);
                out.push_str(&format!("{hashes} {}\n\n", inlines_to_markdown(inlines)));
            }
            HtmlBlock::Paragraph(inlines) => {
                let line = inlines_to_markdown(inlines);
                if !line.trim().is_empty() {
                    out.push_str(&line);
                    out.push_str("\n\n");
                }
            }
            HtmlBlock::Quote(inlines) => {
                for l in inlines_to_markdown(inlines).lines() {
                    out.push_str(&format!("> {l}\n"));
                }
                out.push('\n');
            }
            HtmlBlock::List { ordered, items } => {
                for (i, item) in items.iter().enumerate() {
                    let pad = "  ".repeat(item.indent);
                    let marker = if *ordered {
                        format!("{}. ", i + 1)
                    } else {
                        "- ".to_string()
                    };
                    out.push_str(&format!(
                        "{pad}{marker}{}\n",
                        inlines_to_markdown(&item.inlines)
                    ));
                }
                out.push('\n');
            }
            HtmlBlock::Code { lang, code } => {
                let l = lang.as_deref().unwrap_or("");
                out.push_str(&format!("```{l}\n{code}\n```\n\n"));
            }
            HtmlBlock::Image {
                src, alt, caption, ..
            } => {
                out.push_str(&format!("![{alt}]({src})\n"));
                if let Some(cap) = caption {
                    if !cap.trim().is_empty() {
                        out.push_str(&format!("*{cap}*\n"));
                    }
                }
                out.push('\n');
            }
            HtmlBlock::Table { headers, rows } => {
                if !headers.is_empty() {
                    out.push_str(&format!("| {} |\n", headers.join(" | ")));
                    let sep: Vec<&str> = headers.iter().map(|_| "---").collect();
                    out.push_str(&format!("| {} |\n", sep.join(" | ")));
                }
                for row in rows {
                    out.push_str(&format!("| {} |\n", row.join(" | ")));
                }
                out.push('\n');
            }
            HtmlBlock::Rule => {
                out.push_str("---\n\n");
            }
        }
    }
    out.trim_end().to_string()
}

fn inlines_to_markdown(inlines: &[HtmlInline]) -> String {
    let mut out = String::new();
    for part in inlines {
        match part {
            HtmlInline::Text(s) => out.push_str(s),
            HtmlInline::Bold(s) => out.push_str(&format!("**{s}**")),
            HtmlInline::Italic(s) => out.push_str(&format!("*{s}*")),
            HtmlInline::Strike(s) => out.push_str(&format!("~~{s}~~")),
            HtmlInline::Mark(s) => out.push_str(&format!("=={s}==")),
            HtmlInline::Code(s) => out.push_str(&format!("`{s}`")),
            HtmlInline::Link { label, href } => {
                if href.is_empty() {
                    out.push_str(label);
                } else {
                    out.push_str(&format!("[{label}]({href})"));
                }
            }
            HtmlInline::Image { src, alt } => out.push_str(&format!("![{alt}]({src})")),
        }
    }
    out
}

pub(super) fn total_block_chars(blocks: &[HtmlBlock]) -> usize {
    blocks
        .iter()
        .map(|b| match b {
            HtmlBlock::Heading { inlines, .. }
            | HtmlBlock::Paragraph(inlines)
            | HtmlBlock::Quote(inlines) => inlines_char_len(inlines),
            HtmlBlock::List { items, .. } => {
                items.iter().map(|i| inlines_char_len(&i.inlines)).sum()
            }
            HtmlBlock::Code { code, .. } => code.len(),
            HtmlBlock::Table { headers, rows } => {
                headers.iter().map(String::len).sum::<usize>()
                    + rows
                        .iter()
                        .flat_map(|r| r.iter())
                        .map(String::len)
                        .sum::<usize>()
            }
            HtmlBlock::Image { alt, .. } => alt.len(),
            HtmlBlock::Rule => 0,
        })
        .sum()
}

fn inlines_char_len(inlines: &[HtmlInline]) -> usize {
    inlines
        .iter()
        .map(|i| match i {
            HtmlInline::Text(s)
            | HtmlInline::Bold(s)
            | HtmlInline::Italic(s)
            | HtmlInline::Strike(s)
            | HtmlInline::Mark(s)
            | HtmlInline::Code(s) => s.len(),
            HtmlInline::Link { label, .. } => label.len(),
            HtmlInline::Image { alt, .. } => alt.len(),
        })
        .sum()
}

pub(super) fn count_words(blocks: &[HtmlBlock]) -> usize {
    blocks
        .iter()
        .map(|b| match b {
            HtmlBlock::Heading { inlines, .. }
            | HtmlBlock::Paragraph(inlines)
            | HtmlBlock::Quote(inlines) => count_inline_words(inlines),
            HtmlBlock::List { items, .. } => {
                items.iter().map(|i| count_inline_words(&i.inlines)).sum()
            }
            HtmlBlock::Code { code, .. } => code.split_whitespace().count(),
            HtmlBlock::Table { headers, rows } => {
                headers
                    .iter()
                    .map(|h| h.split_whitespace().count())
                    .sum::<usize>()
                    + rows
                        .iter()
                        .flat_map(|r| r.iter())
                        .map(|c| c.split_whitespace().count())
                        .sum::<usize>()
            }
            HtmlBlock::Image { .. } | HtmlBlock::Rule => 0,
        })
        .sum()
}

fn count_inline_words(inlines: &[HtmlInline]) -> usize {
    inlines
        .iter()
        .map(|i| match i {
            HtmlInline::Text(s)
            | HtmlInline::Bold(s)
            | HtmlInline::Italic(s)
            | HtmlInline::Strike(s)
            | HtmlInline::Mark(s)
            | HtmlInline::Code(s) => s.split_whitespace().count(),
            HtmlInline::Link { label, .. } => label.split_whitespace().count(),
            HtmlInline::Image { .. } => 0,
        })
        .sum()
}

pub(super) fn first_heading_text(blocks: &[HtmlBlock]) -> Option<String> {
    blocks.iter().find_map(|b| match b {
        HtmlBlock::Heading { inlines, .. } => {
            let txt = inlines_to_markdown(inlines);
            (!txt.trim().is_empty()).then_some(txt)
        }
        _ => None,
    })
}
