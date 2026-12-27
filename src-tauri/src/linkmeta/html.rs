//! Resilient HTML metadata parser for Open Graph (`og:*`), Twitter Cards, `<title>`,
//! `<meta name="description">`, and `<link rel="canonical">`.
//! Handles arbitrary attribute ordering, single/double/unquoted attributes, and HTML entities.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;
use reqwest::Url;

const MAX_TITLE_CHARS: usize = 200;
const MAX_DESC_CHARS: usize = 600;
const MAX_SITE_NAME_CHARS: usize = 80;

/// Extracted page metadata prior to optional cover-image download.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedHtmlMeta {
    pub title: Option<String>,
    pub description: Option<String>,
    pub site_name: Option<String>,
    pub image_url: Option<String>,
    pub canonical_url: Option<String>,
}

/// Parses Open Graph / Twitter / standard HTML metadata from an HTML document.
/// Relative `og:image` and `canonical` URLs are resolved against `page_url` when valid.
pub fn parse_html_metadata(html: &str, page_url: Option<&Url>) -> ParsedHtmlMeta {
    static META_TAG_RE: OnceLock<Regex> = OnceLock::new();
    static LINK_TAG_RE: OnceLock<Regex> = OnceLock::new();
    static TITLE_TAG_RE: OnceLock<Regex> = OnceLock::new();
    static ATTR_RE: OnceLock<Regex> = OnceLock::new();

    let meta_re = META_TAG_RE.get_or_init(|| Regex::new(r"(?is)<meta\b[^>]*>").expect("meta regex"));
    let link_re = LINK_TAG_RE.get_or_init(|| Regex::new(r"(?is)<link\b[^>]*>").expect("link regex"));
    let title_re = TITLE_TAG_RE
        .get_or_init(|| Regex::new(r"(?is)<title\b[^>]*>(.*?)</title>").expect("title regex"));
    let attr_re = ATTR_RE.get_or_init(|| {
        Regex::new(r#"(?is)([a-zA-Z_:][a-zA-Z0-9_.:-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))"#)
            .expect("attr regex")
    });

    let mut meta_map: HashMap<String, String> = HashMap::new();
    for tag_match in meta_re.find_iter(html) {
        let tag = tag_match.as_str();
        let mut key: Option<String> = None;
        let mut content: Option<String> = None;

        for cap in attr_re.captures_iter(tag) {
            let attr_name = cap
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let raw_val = cap
                .get(2)
                .or_else(|| cap.get(3))
                .or_else(|| cap.get(4))
                .map(|m| m.as_str())
                .unwrap_or("");

            match attr_name.as_str() {
                "property" | "name" | "itemprop" => {
                    let normalized = raw_val.trim().to_ascii_lowercase();
                    if !normalized.is_empty() && key.is_none() {
                        key = Some(normalized);
                    }
                }
                "content" if content.is_none() => {
                    content = Some(raw_val.to_string());
                }
                _ => {}
            }
        }

        if let (Some(k), Some(v)) = (key, content) {
            let decoded = normalize_text(&decode_html_entities(&v));
            if !decoded.is_empty() {
                meta_map.entry(k).or_insert(decoded);
            }
        }
    }

    let mut canonical_raw: Option<String> = None;
    for link_match in link_re.find_iter(html) {
        let tag = link_match.as_str();
        let mut is_canonical = false;
        let mut href: Option<String> = None;

        for cap in attr_re.captures_iter(tag) {
            let attr_name = cap
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let raw_val = cap
                .get(2)
                .or_else(|| cap.get(3))
                .or_else(|| cap.get(4))
                .map(|m| m.as_str())
                .unwrap_or("");

            if attr_name == "rel"
                && raw_val
                    .split_whitespace()
                    .any(|token| token.eq_ignore_ascii_case("canonical"))
            {
                is_canonical = true;
            } else if attr_name == "href" {
                href = Some(decode_html_entities(raw_val).trim().to_string());
            }
        }

        if is_canonical {
            if let Some(h) = href.filter(|s| !s.is_empty()) {
                canonical_raw = Some(h);
                break;
            }
        }
    }

    let html_title = title_re
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| normalize_text(&decode_html_entities(m.as_str())))
        .filter(|s| !s.is_empty());

    let title = pick_meta(&meta_map, &["og:title", "twitter:title"])
        .or(html_title)
        .map(|s| truncate_chars(&s, MAX_TITLE_CHARS));

    let description = pick_meta(
        &meta_map,
        &["og:description", "twitter:description", "description"],
    )
    .map(|s| truncate_chars(&s, MAX_DESC_CHARS));

    let site_name = pick_meta(&meta_map, &["og:site_name", "application-name"])
        .map(|s| truncate_chars(&s, MAX_SITE_NAME_CHARS));

    let image_raw = pick_meta(
        &meta_map,
        &["og:image", "og:image:secure_url", "twitter:image", "twitter:image:src"],
    );
    let image_url = image_raw.and_then(|raw| resolve_http_candidate(&raw, page_url));

    let canonical_candidate = canonical_raw.or_else(|| pick_meta(&meta_map, &["og:url"]));
    let canonical_url = canonical_candidate.and_then(|raw| resolve_http_candidate(&raw, page_url));

    ParsedHtmlMeta {
        title,
        description,
        site_name,
        image_url,
        canonical_url,
    }
}

/// Decodes common named, decimal (`&#123;`), and hexadecimal (`&#x1F4A1;`) HTML entities.
pub fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = input[i..].find(';') {
                // Limit entity token length to avoid scanning across huge spans without `;`
                if semi_rel > 1 && semi_rel <= 12 {
                    let entity = &input[i + 1..i + semi_rel];
                    if let Some(decoded) = decode_single_entity(entity) {
                        out.push_str(&decoded);
                        i += semi_rel + 1;
                        continue;
                    }
                }
            }
        }
        let ch = input[i..].chars().next().expect("valid utf8 boundary");
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn decode_single_entity(entity: &str) -> Option<String> {
    match entity {
        "amp" => Some("&".to_string()),
        "lt" => Some("<".to_string()),
        "gt" => Some(">".to_string()),
        "quot" => Some("\"".to_string()),
        "apos" => Some("'".to_string()),
        "nbsp" => Some(" ".to_string()),
        "ndash" => Some("–".to_string()),
        "mdash" => Some("—".to_string()),
        "hellip" => Some("…".to_string()),
        "middot" => Some("·".to_string()),
        "copy" => Some("©".to_string()),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            let code = u32::from_str_radix(&entity[2..], 16).ok()?;
            char::from_u32(code).map(|c| c.to_string())
        }
        _ if entity.starts_with('#') => {
            let code = entity[1..].parse::<u32>().ok()?;
            char::from_u32(code).map(|c| c.to_string())
        }
        _ => None,
    }
}

fn pick_meta(map: &HashMap<String, String>, keys: &[&str]) -> Option<String> {
    for &k in keys {
        if let Some(v) = map.get(k) {
            if !v.is_empty() {
                return Some(v.clone());
            }
        }
    }
    None
}

fn resolve_http_candidate(raw: &str, base: Option<&Url>) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let resolved = if let Ok(abs) = Url::parse(trimmed) {
        abs
    } else {
        let b = base?;
        b.join(trimmed).ok()?
    };

    if matches!(resolved.scheme(), "http" | "https") {
        Some(resolved.to_string())
    } else {
        None
    }
}

fn normalize_text(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    let count = input.chars().count();
    if count <= max_chars {
        input.to_string()
    } else {
        let head: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}
