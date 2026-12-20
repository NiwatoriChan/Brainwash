//! URL classification, relative resolution, HTML entity decoding, and filename sanitization.

use std::path::{Component, Path, PathBuf};

/// Resolved target classification for text entered into the HTML Reader address bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputTarget {
    Url(String),
    VaultFile(String),
    LocalFile(PathBuf),
    Unsupported(String),
}

/// Classifies raw user input (website URL, bare domain, `file://`, vault path, or local path).
pub fn classify_input(raw: &str, vault_root: &Path) -> InputTarget {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return InputTarget::Unsupported("Enter a website URL or path to an .html file".into());
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("data:")
    {
        return InputTarget::Unsupported(format!(
            "Unsupported or unsafe URL scheme: {}",
            trimmed.split(':').next().unwrap_or_default()
        ));
    }

    if lower.starts_with("http://") || lower.starts_with("https://") {
        return InputTarget::Url(trimmed.to_string());
    }

    if let Some(rest) = trimmed
        .strip_prefix("file://")
        .or_else(|| trimmed.strip_prefix("FILE://"))
    {
        let decoded = percent_decode(rest);
        return InputTarget::LocalFile(PathBuf::from(decoded));
    }

    let expanded = expand_tilde(trimmed);
    let rel_norm = trimmed.replace('\\', "/");
    if !rel_norm.starts_with('/') && vault_root.join(&rel_norm).is_file() {
        return InputTarget::VaultFile(rel_norm);
    }

    if expanded.is_file() {
        return InputTarget::LocalFile(expanded);
    }

    if looks_like_url(trimmed) {
        let host_lower = lower;
        let scheme = if host_lower.starts_with("localhost")
            || host_lower.starts_with("127.0.0.1")
            || host_lower.starts_with("[::1]")
        {
            "http://"
        } else {
            "https://"
        };
        return InputTarget::Url(format!("{scheme}{trimmed}"));
    }

    if trimmed.starts_with('/')
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || trimmed.starts_with('~')
        || lower.ends_with(".html")
        || lower.ends_with(".htm")
    {
        return InputTarget::LocalFile(expanded);
    }

    InputTarget::Unsupported(format!("Could not recognize URL or HTML file: {trimmed}"))
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    } else if raw == "~" {
        if let Some(home) = dirs::home_dir() {
            return home;
        }
    }
    PathBuf::from(raw)
}

fn looks_like_url(s: &str) -> bool {
    if s.chars().any(char::is_whitespace)
        || s.starts_with('/')
        || s.starts_with('.')
        || s.starts_with('~')
    {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    if lower == "localhost"
        || lower.starts_with("localhost:")
        || lower.starts_with("localhost/")
        || lower == "127.0.0.1"
        || lower.starts_with("127.0.0.1:")
        || lower.starts_with("127.0.0.1/")
    {
        return true;
    }
    let authority = s.split(['/', '?', '#']).next().unwrap_or(s);
    if !authority.contains('.') {
        return false;
    }
    // Avoid treating bare filenames like `index.html` or `notes.htm` as domains.
    if !s.contains('/') && (lower.ends_with(".html") || lower.ends_with(".htm")) {
        return false;
    }
    let tld = authority.rsplit('.').next().unwrap_or("");
    let tld_host = tld.split(':').next().unwrap_or(tld);
    tld_host.len() >= 2 && tld_host.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Resolves `href` against an HTTP/HTTPS `base` URL.
pub fn resolve_url(base: &str, href: &str) -> String {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return href.to_string();
    }
    let href_lower = href.to_ascii_lowercase();
    if href_lower.starts_with("http://")
        || href_lower.starts_with("https://")
        || href_lower.starts_with("mailto:")
        || href_lower.starts_with("tel:")
    {
        return href.to_string();
    }

    let (scheme, rest) = match base.split_once("://") {
        Some((s, r)) => (s, r),
        None => return href.to_string(),
    };
    let (origin_host, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let origin = format!("{scheme}://{origin_host}");

    if href.starts_with("//") {
        return format!("{scheme}:{href}");
    }
    if href.starts_with('/') {
        return format!("{origin}{href}");
    }

    let base_no_frag = path_and_query.split('#').next().unwrap_or("/");
    let base_path = base_no_frag.split('?').next().unwrap_or("/");

    if href.starts_with('?') {
        return format!("{origin}{base_path}{href}");
    }

    let dir = match base_path.rfind('/') {
        Some(idx) => &base_path[..=idx],
        None => "/",
    };

    let (href_path, suffix) = split_path_suffix(href);
    let combined = format!("{dir}{href_path}");
    let normalized = normalize_url_path(&combined);
    format!("{origin}{normalized}{suffix}")
}

fn split_path_suffix(s: &str) -> (&str, &str) {
    match s.find(['?', '#']) {
        Some(idx) => (&s[..idx], &s[idx..]),
        None => (s, ""),
    }
}

fn normalize_url_path(path: &str) -> String {
    let trailing_slash = path.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    if stack.is_empty() {
        return "/".to_string();
    }
    let mut out = format!("/{}", stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

/// Resolves a relative link inside a local HTML file against `current_file`'s parent directory.
pub fn resolve_local_href(current_file: &Path, href: &str) -> PathBuf {
    let stripped = href.split(['#', '?']).next().unwrap_or(href).trim();
    let stripped = stripped.strip_prefix("file://").unwrap_or(stripped);
    let decoded = percent_decode(stripped);
    let candidate = Path::new(&decoded);
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else if let Some(parent) = current_file.parent() {
        parent.join(candidate)
    } else {
        candidate.to_path_buf()
    };
    normalize_path(&joined)
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Percent-decodes UTF-8 bytes in a URL path.
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Extracts the domain/host portion from an HTTP/HTTPS URL.
pub fn extract_domain(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.trim();
    (!host.is_empty()).then(|| host.to_string())
}

/// Decodes common named, decimal, and hexadecimal HTML entities.
pub fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        let semi = after_amp.find(';');
        if let Some(end) = semi {
            if end > 0 && end <= 12 {
                let ent = &after_amp[..end];
                if let Some(decoded) = decode_single_entity(ent) {
                    out.push_str(&decoded);
                    rest = &after_amp[end + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

fn decode_single_entity(ent: &str) -> Option<String> {
    if let Some(hex) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
        let code = u32::from_str_radix(hex, 16).ok()?;
        return char::from_u32(code).map(|c| c.to_string());
    }
    if let Some(dec) = ent.strip_prefix('#') {
        let code = dec.parse::<u32>().ok()?;
        return char::from_u32(code).map(|c| c.to_string());
    }
    let mapped = match ent {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "bull" => "•",
        "middot" => "·",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "times" => "×",
        "divide" => "÷",
        "plusmn" => "±",
        "larr" => "←",
        "rarr" => "→",
        "uarr" => "↑",
        "darr" => "↓",
        "laquo" => "«",
        "raquo" => "»",
        "euro" => "€",
        "pound" => "£",
        "yen" => "¥",
        "sect" => "§",
        "deg" => "°",
        "frac12" => "½",
        "frac14" => "¼",
        "frac34" => "¾",
        _ => return None,
    };
    Some(mapped.to_string())
}

/// Sanitizes an HTML document title into a safe vault note/filename stem.
pub fn sanitize_title_for_file(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(
            ch,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '[' | ']' | '^'
        ) || ch.is_control()
        {
            cleaned.push(' ');
        } else {
            cleaned.push(ch);
        }
    }
    let collapsed: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches('.').trim();
    if trimmed.is_empty() {
        return "Web Clip".to_string();
    }
    trimmed.chars().take(80).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_input_handles_urls_files_and_domains() {
        let tmp = tempfile::tempdir().unwrap();
        let vault_html = tmp.path().join("docs.html");
        std::fs::write(&vault_html, "<h1>Hi</h1>").unwrap();

        assert_eq!(
            classify_input("https://example.com/page", tmp.path()),
            InputTarget::Url("https://example.com/page".into())
        );
        assert_eq!(
            classify_input("example.com/article", tmp.path()),
            InputTarget::Url("https://example.com/article".into())
        );
        assert_eq!(
            classify_input("example.com/index.html", tmp.path()),
            InputTarget::Url("https://example.com/index.html".into())
        );
        assert_eq!(
            classify_input("localhost:8080/test", tmp.path()),
            InputTarget::Url("http://localhost:8080/test".into())
        );
        assert_eq!(
            classify_input("docs.html", tmp.path()),
            InputTarget::VaultFile("docs.html".into())
        );
        assert_eq!(
            classify_input("missing.html", tmp.path()),
            InputTarget::LocalFile(PathBuf::from("missing.html"))
        );
        assert!(matches!(
            classify_input("javascript:alert(1)", tmp.path()),
            InputTarget::Unsupported(_)
        ));
    }

    #[test]
    fn resolve_url_handles_relative_parent_root_and_protocol_relative() {
        let base = "https://example.com/blog/2026/post.html";
        assert_eq!(
            resolve_url(base, "next.html"),
            "https://example.com/blog/2026/next.html"
        );
        assert_eq!(
            resolve_url(base, "../index.html?a=1#top"),
            "https://example.com/blog/index.html?a=1#top"
        );
        assert_eq!(resolve_url(base, "/about"), "https://example.com/about");
        assert_eq!(
            resolve_url(base, "//cdn.example.com/img.png"),
            "https://cdn.example.com/img.png"
        );
        assert_eq!(
            resolve_url(base, "?page=2"),
            "https://example.com/blog/2026/post.html?page=2"
        );
    }

    #[test]
    fn decode_entities_and_sanitize_title() {
        assert_eq!(
            decode_entities("A &amp; B &lt;3&gt; &ldquo;hi&rdquo; &#65; &#x2713;"),
            "A & B <3> “hi” A ✓"
        );
        assert_eq!(
            sanitize_title_for_file("Hello: A/B * Test? [v1]"),
            "Hello A B Test v1"
        );
        assert_eq!(sanitize_title_for_file("   /\\:   "), "Web Clip");
    }
}
