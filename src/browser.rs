use crate::terminal::AppEvent;
use std::process::Command;
use winit::event_loop::EventLoopProxy;

#[derive(Debug, Clone)]
pub struct BrowserLink {
    pub index: usize,
    #[allow(dead_code)]
    pub label: String,
    pub href: String,
}

#[derive(Debug, Clone)]
pub struct BrowserLine {
    pub text: String,
    pub is_heading: bool,
    pub link_idx: Option<usize>,
}

pub struct SteezyBrowser {
    pub open: bool,
    pub url_input: String,
    pub editing_url: bool,
    pub current_url: String,
    pub history: Vec<String>,
    pub lines: Vec<BrowserLine>,
    pub links: Vec<BrowserLink>,
    pub scroll: usize,
    pub loading: bool,
    pub link_jump_buf: String,
}

impl Default for SteezyBrowser {
    fn default() -> Self {
        Self::new()
    }
}

impl SteezyBrowser {
    pub fn new() -> Self {
        Self {
            open: false,
            url_input: "https://news.ycombinator.com".into(),
            editing_url: false,
            current_url: String::new(),
            history: Vec::new(),
            lines: vec![BrowserLine {
                text: "steezy browser — press Ctrl+L to enter a URL or search query".into(),
                is_heading: true,
                link_idx: None,
            }],
            links: Vec::new(),
            scroll: 0,
            loading: false,
            link_jump_buf: String::new(),
        }
    }

    pub fn navigate(&mut self, raw_input: &str, proxy: EventLoopProxy<AppEvent>) {
        let url = normalize_url_or_search(raw_input);
        if !self.current_url.is_empty() && self.current_url != url {
            self.history.push(self.current_url.clone());
        }
        self.open = true;
        self.editing_url = false;
        self.url_input = url.clone();
        self.current_url = url.clone();
        self.scroll = 0;
        self.loading = true;
        self.link_jump_buf.clear();
        self.lines = vec![BrowserLine {
            text: format!("Loading {url} ..."),
            is_heading: true,
            link_idx: None,
        }];
        self.links.clear();

        std::thread::Builder::new()
            .name("steezy-browser-fetch".into())
            .spawn(move || {
                let output = Command::new("curl")
                    .args([
                        "-sL",
                        "--max-time",
                        "10",
                        "-A",
                        "Mozilla/5.0 (X11; Linux x86_64) steezy/0.1",
                        &url,
                    ])
                    .output();

                let (lines, links) = match output {
                    Ok(out) if out.status.success() => {
                        let html = String::from_utf8_lossy(&out.stdout);
                        parse_html_page(&html, &url)
                    }
                    Ok(out) => (
                        vec![BrowserLine {
                            text: format!(
                                "Failed to load {url} (curl exit {})",
                                out.status.code().unwrap_or(-1)
                            ),
                            is_heading: true,
                            link_idx: None,
                        }],
                        Vec::new(),
                    ),
                    Err(e) => (
                        vec![BrowserLine {
                            text: format!("Failed to run curl: {e}"),
                            is_heading: true,
                            link_idx: None,
                        }],
                        Vec::new(),
                    ),
                };

                let _ = proxy.send_event(AppEvent::BrowserLoaded(url, lines, links));
            })
            .ok();
    }

    pub fn back(&mut self, proxy: EventLoopProxy<AppEvent>) {
        if let Some(prev) = self.history.pop() {
            self.current_url.clear();
            self.navigate(&prev, proxy);
        }
    }

    pub fn apply_loaded(&mut self, url: String, lines: Vec<BrowserLine>, links: Vec<BrowserLink>) {
        if self.current_url == url {
            self.loading = false;
            self.lines = lines;
            self.links = links;
            self.scroll = 0;
        }
    }
}

pub fn normalize_url_or_search(raw: &str) -> String {
    let t = raw.trim();
    if t.starts_with("http://") || t.starts_with("https://") {
        t.to_string()
    } else if !t.contains(' ') && t.contains('.') {
        format!("https://{t}")
    } else {
        let q = t.replace(' ', "+");
        format!("https://html.duckduckgo.com/html/?q={q}")
    }
}

fn resolve_href(base_url: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        return href.to_string();
    }
    let origin = if let Some(pos) = base_url.find("://") {
        let rest = &base_url[pos + 3..];
        let end = rest.find('/').map(|i| pos + 3 + i).unwrap_or(base_url.len());
        &base_url[..end]
    } else {
        base_url
    };
    if href.starts_with("//") {
        format!("https:{href}")
    } else if href.starts_with('/') {
        format!("{origin}{href}")
    } else {
        format!("{origin}/{href}")
    }
}

/// Lightweight HTML reader extracting clean wrapped text + numbered clickable links.
pub fn parse_html_page(html: &str, base_url: &str) -> (Vec<BrowserLine>, Vec<BrowserLink>) {
    let mut lines = Vec::new();
    let mut links = Vec::new();

    let mut in_skip = false;
    let mut in_tag = false;
    let mut tag_buf = String::new();
    let mut text_buf = String::new();
    let mut cur_href: Option<String> = None;
    let mut cur_heading = false;

    let flush_line = |text_buf: &mut String,
                      cur_heading: bool,
                      cur_href: &Option<String>,
                      links: &mut Vec<BrowserLink>,
                      lines: &mut Vec<BrowserLine>,
                      base_url: &str| {
        let clean = decode_entities(text_buf.trim());
        text_buf.clear();
        if clean.is_empty() {
            return;
        }
        if let Some(href) = cur_href {
            let idx = links.len() + 1;
            let resolved = resolve_href(base_url, href);
            links.push(BrowserLink {
                index: idx,
                label: clean.clone(),
                href: resolved,
            });
            lines.push(BrowserLine {
                text: format!("[{idx}] {clean}"),
                is_heading: false,
                link_idx: Some(idx),
            });
        } else {
            for chunk in wrap_text(&clean, 96) {
                lines.push(BrowserLine {
                    text: chunk,
                    is_heading: cur_heading,
                    link_idx: None,
                });
            }
        }
    };

    for ch in html.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let tag_lower = tag_buf.trim().to_lowercase();
                let tag_name = tag_lower.split_whitespace().next().unwrap_or("");
                if matches!(tag_name, "script" | "style" | "noscript" | "svg") {
                    in_skip = true;
                } else if matches!(tag_name, "/script" | "/style" | "/noscript" | "/svg") {
                    in_skip = false;
                } else if !in_skip {
                    if tag_name == "a" {
                        flush_line(
                            &mut text_buf,
                            cur_heading,
                            &cur_href,
                            &mut links,
                            &mut lines,
                            base_url,
                        );
                        cur_href = extract_attr(&tag_buf, "href");
                    } else if tag_name == "/a" {
                        flush_line(
                            &mut text_buf,
                            cur_heading,
                            &cur_href,
                            &mut links,
                            &mut lines,
                            base_url,
                        );
                        cur_href = None;
                    } else if matches!(tag_name, "h1" | "h2" | "h3" | "title") {
                        flush_line(
                            &mut text_buf,
                            cur_heading,
                            &cur_href,
                            &mut links,
                            &mut lines,
                            base_url,
                        );
                        cur_heading = true;
                    } else if matches!(tag_name, "/h1" | "/h2" | "/h3" | "/title") {
                        flush_line(
                            &mut text_buf,
                            cur_heading,
                            &cur_href,
                            &mut links,
                            &mut lines,
                            base_url,
                        );
                        cur_heading = false;
                    } else if matches!(
                        tag_name,
                        "p" | "/p" | "div" | "/div" | "br" | "li" | "/li" | "tr" | "/tr"
                    ) {
                        flush_line(
                            &mut text_buf,
                            cur_heading,
                            &cur_href,
                            &mut links,
                            &mut lines,
                            base_url,
                        );
                    }
                }
                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else if !in_skip {
            if ch.is_whitespace() {
                if !text_buf.ends_with(' ') {
                    text_buf.push(' ');
                }
            } else {
                text_buf.push(ch);
            }
        }
    }
    flush_line(
        &mut text_buf,
        cur_heading,
        &cur_href,
        &mut links,
        &mut lines,
        base_url,
    );

    if lines.is_empty() {
        lines.push(BrowserLine {
            text: "(empty page)".into(),
            is_heading: false,
            link_idx: None,
        });
    }
    (lines, links)
}

fn extract_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_lowercase();
    let needle = format!("{name}=");
    let pos = lower.find(&needle)?;
    let rest = tag[pos + needle.len()..].trim_start();
    if let Some(q) = rest.chars().next().filter(|&c| c == '"' || c == '\'') {
        let inner = &rest[1..];
        let end = inner.find(q)?;
        Some(inner[..end].to_string())
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

fn wrap_text(s: &str, width: usize) -> Vec<String> {
    if s.len() <= width {
        return vec![s.to_string()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if !cur.is_empty() && cur.len() + 1 + word.len() > width {
            out.push(cur);
            cur = String::new();
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_urls_and_search_queries() {
        assert_eq!(normalize_url_or_search("news.ycombinator.com"), "https://news.ycombinator.com");
        assert_eq!(
            normalize_url_or_search("rust wgpu tutorial"),
            "https://html.duckduckgo.com/html/?q=rust+wgpu+tutorial"
        );
    }

    #[test]
    fn parses_html_headings_and_numbered_links() {
        let html = "<h1>Hello Steezy</h1><p>Read <a href=\"/docs\">Docs</a></p>";
        let (lines, links) = parse_html_page(html, "https://example.com/app");
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].href, "https://example.com/docs");
        assert!(lines.iter().any(|l| l.is_heading && l.text.contains("Hello Steezy")));
        assert!(lines.iter().any(|l| l.text == "[1] Docs"));
    }
}
