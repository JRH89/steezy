//! steezy's built-in text-mode web browser.
//!
//! Pages are fetched with `curl` on a worker thread and parsed into
//! *blocks* (paragraphs, headings, list items, preformatted text) made of
//! inline *spans* (plain text or numbered links). Blocks are word-wrapped
//! into display lines for the current window width by [`SteezyBrowser::relayout`],
//! so links stay inline with the text around them, like a real browser.

use crate::terminal::AppEvent;
use std::process::Command;
use winit::event_loop::EventLoopProxy;

const DEFAULT_WRAP: usize = 100;

/// Start page for the real (Carbonyl) browser.
pub const WEB_HOME: &str = "https://duckduckgo.com";

/// Finds Carbonyl (Chromium in the terminal). It's an npm package, so look in
/// PATH and in mise's node installs, which a desktop-launched steezy may not
/// have on PATH.
pub fn carbonyl_path() -> Option<String> {
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let p = dir.join("carbonyl");
            if p.is_file() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    let home = dirs::home_dir()?;
    let mut candidates = vec![
        home.join(".npm-global/bin/carbonyl"),
        home.join(".local/bin/carbonyl"),
        home.join(".volta/bin/carbonyl"),
    ];
    for root in [".local/share/mise/installs/node", ".nvm/versions/node"] {
        if let Ok(rd) = std::fs::read_dir(home.join(root)) {
            let mut vers: Vec<_> = rd.flatten().map(|e| e.path().join("bin/carbonyl")).collect();
            vers.sort();
            vers.reverse();
            candidates.extend(vers);
        }
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| native_carbonyl(&p).unwrap_or(p).to_string_lossy().into_owned())
}

/// The npm `carbonyl` command is a bash script that needs `node` on PATH just
/// to find the real binary. Go straight to that binary when it's there.
fn native_carbonyl(script: &std::path::Path) -> Option<std::path::PathBuf> {
    let real = std::fs::canonicalize(script).ok()?;
    let pkg = real.parent()?; // .../node_modules/carbonyl
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        _ => return None,
    };
    let os = match std::env::consts::OS {
        "linux" => "linux",
        "macos" => "macos",
        _ => return None,
    };
    let name = format!("@fathyb/carbonyl-{os}-{arch}/build/carbonyl");
    [pkg.join("node_modules").join(&name), pkg.parent()?.join(&name)]
        .into_iter()
        .find(|p| p.is_file())
}
const MAX_WRAP: usize = 140;

#[derive(Debug, Clone)]
pub struct BrowserLink {
    pub index: usize,
    #[allow(dead_code)]
    pub label: String,
    pub href: String,
}

/// A run of inline text with one style.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserSpan {
    pub text: String,
    pub link_idx: Option<usize>,
    pub bold: bool,
    pub code: bool,
    /// The "[n]" number after a link: drawn dim, not underlined.
    pub marker: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    ListItem(usize),
    Pre,
    Quote,
    Rule,
    /// A table row: rows sit on consecutive lines.
    Row,
    /// An empty table row: one blank line.
    Spacer,
}

/// A block-level element: one paragraph, heading, list item...
#[derive(Debug, Clone)]
pub struct BrowserBlock {
    pub kind: BlockKind,
    pub spans: Vec<BrowserSpan>,
}

/// One wrapped display line.
#[derive(Debug, Clone, Default)]
pub struct BrowserLine {
    pub spans: Vec<BrowserSpan>,
    pub is_heading: bool,
    pub is_rule: bool,
    pub indent: usize,
}

impl BrowserLine {
    #[allow(dead_code)]
    pub fn text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}

pub struct SteezyBrowser {
    pub open: bool,
    pub url_input: String,
    pub editing_url: bool,
    pub current_url: String,
    pub title: String,
    pub history: Vec<(String, usize)>,
    pub forward: Vec<(String, usize)>,
    pub blocks: Vec<BrowserBlock>,
    pub lines: Vec<BrowserLine>,
    pub links: Vec<BrowserLink>,
    pub scroll: usize,
    pub loading: bool,
    pub link_jump_buf: String,
    /// Scroll position to restore once the pending page loads (back/forward).
    pending_scroll: usize,
    wrap_cols: usize,
    /// Visible content rows, set by the renderer's layout (for paging/clamping).
    pub view_rows: usize,
}

impl Default for SteezyBrowser {
    fn default() -> Self {
        Self::new()
    }
}

fn message_block(text: impl Into<String>, heading: bool) -> BrowserBlock {
    BrowserBlock {
        kind: if heading { BlockKind::Heading(2) } else { BlockKind::Paragraph },
        spans: vec![BrowserSpan {
            text: text.into(),
            link_idx: None,
            bold: false,
            code: false,
            marker: false,
        }],
    }
}

impl SteezyBrowser {
    pub fn new() -> Self {
        let mut b = Self {
            open: false,
            url_input: String::new(),
            editing_url: false,
            current_url: String::new(),
            title: String::new(),
            history: Vec::new(),
            forward: Vec::new(),
            blocks: Vec::new(),
            lines: Vec::new(),
            links: Vec::new(),
            scroll: 0,
            loading: false,
            link_jump_buf: String::new(),
            pending_scroll: 0,
            wrap_cols: DEFAULT_WRAP,
            view_rows: 30,
        };
        b.set_blocks(vec![
            message_block("steezy browser", true),
            message_block(
                "Press Ctrl+L (or g) and type a URL or a search query. Click links or type their number and press Enter.",
                false,
            ),
        ]);
        b
    }

    fn set_blocks(&mut self, blocks: Vec<BrowserBlock>) {
        self.blocks = blocks;
        self.lines = layout_blocks(&self.blocks, self.wrap_cols);
    }

    /// Re-wrap the page for a new width (in character cells). Cheap no-op if unchanged.
    pub fn relayout(&mut self, cols: usize) {
        let cols = cols.clamp(20, MAX_WRAP);
        if cols != self.wrap_cols {
            // Keep roughly the same place in the document.
            let frac = if self.lines.is_empty() {
                0.0
            } else {
                self.scroll as f32 / self.lines.len() as f32
            };
            self.wrap_cols = cols;
            self.lines = layout_blocks(&self.blocks, cols);
            self.scroll = ((frac * self.lines.len() as f32) as usize).min(self.max_scroll());
        }
    }

    pub fn max_scroll(&self) -> usize {
        self.lines.len().saturating_sub(self.view_rows.max(1))
    }

    pub fn scroll_by(&mut self, delta: isize) {
        let next = (self.scroll as isize + delta).max(0) as usize;
        self.scroll = next.min(self.max_scroll());
    }

    pub fn scroll_to_top(&mut self) {
        self.scroll = 0;
    }

    pub fn scroll_to_bottom(&mut self) {
        self.scroll = self.max_scroll();
    }

    pub fn link_href(&self, idx: usize) -> Option<String> {
        self.links.iter().find(|l| l.index == idx).map(|l| l.href.clone())
    }

    /// Navigate to a URL / search query, recording history.
    pub fn navigate(&mut self, raw_input: &str, proxy: EventLoopProxy<AppEvent>) {
        let url = normalize_url_or_search(raw_input);
        if url.is_empty() {
            return;
        }
        if !self.current_url.is_empty() && self.current_url != url {
            self.history.push((self.current_url.clone(), self.scroll));
            self.forward.clear();
        }
        self.load(url, 0, proxy);
    }

    pub fn reload(&mut self, proxy: EventLoopProxy<AppEvent>) {
        if !self.current_url.is_empty() {
            let url = self.current_url.clone();
            let keep = self.scroll;
            self.load(url, keep, proxy);
        }
    }

    pub fn back(&mut self, proxy: EventLoopProxy<AppEvent>) {
        if let Some((prev, scroll)) = self.history.pop() {
            if !self.current_url.is_empty() {
                self.forward.push((self.current_url.clone(), self.scroll));
            }
            self.load(prev, scroll, proxy);
        }
    }

    pub fn go_forward(&mut self, proxy: EventLoopProxy<AppEvent>) {
        if let Some((next, scroll)) = self.forward.pop() {
            if !self.current_url.is_empty() {
                self.history.push((self.current_url.clone(), self.scroll));
            }
            self.load(next, scroll, proxy);
        }
    }

    fn load(&mut self, url: String, restore_scroll: usize, proxy: EventLoopProxy<AppEvent>) {
        self.open = true;
        self.editing_url = false;
        self.url_input = url.clone();
        self.current_url = url.clone();
        self.title.clear();
        self.scroll = 0;
        self.pending_scroll = restore_scroll;
        self.loading = true;
        self.link_jump_buf.clear();
        self.links.clear();
        self.set_blocks(vec![message_block(format!("Loading {url} …"), false)]);

        std::thread::Builder::new()
            .name("steezy-browser-fetch".into())
            .spawn(move || {
                let page = fetch_page(&url);
                let _ = proxy.send_event(AppEvent::BrowserLoaded(url, page));
            })
            .ok();
    }

    pub fn apply_loaded(&mut self, url: String, page: ParsedPage) {
        if self.current_url != url {
            return; // stale response from a page we already left
        }
        self.loading = false;
        self.title = page.title;
        self.links = page.links;
        // Redirects: show where we actually ended up.
        if let Some(final_url) = page.final_url {
            if final_url != self.current_url {
                self.current_url = final_url.clone();
                self.url_input = final_url;
            }
        }
        self.set_blocks(page.blocks);
        self.scroll = self.pending_scroll.min(self.max_scroll());
        self.pending_scroll = 0;
    }
}

/// Everything the worker thread hands back to the UI.
#[derive(Debug, Clone, Default)]
pub struct ParsedPage {
    pub title: String,
    pub blocks: Vec<BrowserBlock>,
    pub links: Vec<BrowserLink>,
    pub final_url: Option<String>,
}

const STATUS_MARKER: &str = "\n__STEEZY_CURL__";

fn fetch_page(url: &str) -> ParsedPage {
    let write_out = format!("{STATUS_MARKER}%{{http_code}}\t%{{content_type}}\t%{{url_effective}}");
    let output = Command::new("curl")
        .args([
            "-sSL",
            "--compressed",
            "--max-time",
            "15",
            "--max-filesize",
            "20000000",
            "-A",
            "Mozilla/5.0 (X11; Linux x86_64) steezy/0.1",
            "-H",
            "Accept: text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5",
            "-w",
            &write_out,
            url,
        ])
        .output();

    let error_page = |msg: String| ParsedPage {
        title: "Error".into(),
        blocks: vec![message_block("Couldn't load page", true), message_block(msg, false)],
        ..Default::default()
    };

    let out = match output {
        Ok(o) => o,
        Err(e) => return error_page(format!("Failed to run curl: {e}")),
    };
    let raw = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return error_page(format!(
            "{url}\n\ncurl exit {}: {}",
            out.status.code().unwrap_or(-1),
            stderr.trim()
        ));
    }
    let (body, meta) = match raw.rfind(STATUS_MARKER) {
        Some(pos) => (&raw[..pos], &raw[pos + STATUS_MARKER.len()..]),
        None => (raw.as_str(), ""),
    };
    let mut meta_parts = meta.splitn(3, '\t');
    let code: u16 = meta_parts.next().and_then(|c| c.parse().ok()).unwrap_or(0);
    let ctype = meta_parts.next().unwrap_or("").to_lowercase();
    let final_url = meta_parts
        .next()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let base = final_url.clone().unwrap_or_else(|| url.to_string());

    let mut page = if ctype.starts_with("text/plain")
        || ctype.contains("json")
        || ctype.starts_with("text/markdown")
    {
        ParsedPage {
            blocks: vec![BrowserBlock {
                kind: BlockKind::Pre,
                spans: vec![BrowserSpan {
                    text: body.to_string(),
                    link_idx: None,
                    bold: false,
                    code: true,
                    marker: false,
                }],
            }],
            ..Default::default()
        }
    } else if !ctype.is_empty()
        && !ctype.contains("html")
        && !ctype.contains("xml")
        && !ctype.starts_with("text/")
    {
        ParsedPage {
            title: "Unsupported content".into(),
            blocks: vec![
                message_block("Can't display this content", true),
                message_block(format!("Content-Type: {ctype}"), false),
            ],
            ..Default::default()
        }
    } else {
        parse_html_page(body, &base)
    };
    if code >= 400 {
        page.blocks.insert(0, message_block(format!("HTTP {code}"), true));
    }
    page.final_url = final_url;
    page
}

pub fn normalize_url_or_search(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    let lower = t.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        t.to_string()
    } else if lower.starts_with("localhost") || (!t.contains(' ') && t.contains('.') && !t.ends_with('.')) {
        let scheme = if lower.starts_with("localhost") { "http" } else { "https" };
        format!("{scheme}://{t}")
    } else {
        format!("https://html.duckduckgo.com/html/?q={}", url_encode(t))
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolve `href` against the page URL per the usual relative-URL rules.
pub fn resolve_href(base_url: &str, href: &str) -> String {
    let href = href.trim();
    let lower = href.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return unwrap_redirector(href);
    }
    let scheme_end = base_url.find("://").map(|p| p + 3).unwrap_or(0);
    let scheme = if scheme_end > 3 { &base_url[..scheme_end - 3] } else { "https" };
    let rest = &base_url[scheme_end..];
    let host_end = rest.find(['/', '?', '#']).map(|i| scheme_end + i).unwrap_or(base_url.len());
    let origin = &base_url[..host_end];

    if let Some(stripped) = href.strip_prefix("//") {
        return unwrap_redirector(&format!("{scheme}://{stripped}"));
    }
    // Base without query/fragment.
    let base_path_end = base_url[host_end..]
        .find(['?', '#'])
        .map(|i| host_end + i)
        .unwrap_or(base_url.len());
    let base_no_query = &base_url[..base_path_end];

    let joined = if href.starts_with('/') {
        format!("{origin}{href}")
    } else if href.starts_with('?') || href.starts_with('#') || href.is_empty() {
        format!("{base_no_query}{href}")
    } else {
        let path = &base_url[host_end..base_path_end];
        let dir = match path.rfind('/') {
            Some(i) => &path[..=i],
            None => "/",
        };
        format!("{origin}{dir}{href}")
    };
    unwrap_redirector(&normalize_dots(&joined))
}

/// Collapse `/./` and `/../` segments in the path of an absolute URL.
fn normalize_dots(url: &str) -> String {
    let scheme_end = match url.find("://") {
        Some(p) => p + 3,
        None => return url.to_string(),
    };
    let host_end = url[scheme_end..].find('/').map(|i| scheme_end + i);
    let Some(host_end) = host_end else { return url.to_string() };
    let tail_start = url[host_end..].find(['?', '#']).map(|i| host_end + i).unwrap_or(url.len());
    let path = &url[host_end..tail_start];
    if !path.contains("/.") {
        return url.to_string();
    }
    let mut segs: Vec<&str> = Vec::new();
    let parts: Vec<&str> = path.split('/').collect();
    for (i, seg) in parts.iter().enumerate() {
        match *seg {
            "." => {
                if i == parts.len() - 1 {
                    segs.push("");
                }
            }
            ".." => {
                if segs.len() > 1 {
                    segs.pop();
                }
                if i == parts.len() - 1 {
                    segs.push("");
                }
            }
            s => segs.push(s),
        }
    }
    let mut p = segs.join("/");
    if !p.starts_with('/') {
        p.insert(0, '/');
    }
    format!("{}{}{}", &url[..host_end], p, &url[tail_start..])
}

/// DuckDuckGo's HTML results wrap targets in `/l/?uddg=<encoded>`; follow them directly.
fn unwrap_redirector(url: &str) -> String {
    if url.contains("duckduckgo.com/l/") {
        if let Some(pos) = url.find("uddg=") {
            let enc = &url[pos + 5..];
            let enc = enc.split('&').next().unwrap_or(enc);
            let dec = url_decode(enc);
            if dec.starts_with("http") {
                return dec;
            }
        }
    }
    url.to_string()
}

// ---------------------------------------------------------------------------
// HTML parsing
// ---------------------------------------------------------------------------

struct Builder<'a> {
    base: &'a str,
    blocks: Vec<BrowserBlock>,
    links: Vec<BrowserLink>,
    cur_kind: BlockKind,
    cur: Vec<BrowserSpan>,
    /// Pending whitespace between inline runs.
    pending_space: bool,
    href: Option<String>,
    link_label: String,
    link_idx: Option<usize>,
    bold: usize,
    code: usize,
    pre: usize,
    heading: Option<u8>,
    quote: usize,
    lists: Vec<Option<usize>>, // None = <ul>, Some(n) = <ol> next number
    /// Depth of open <td>/<th>: block tags inside cells flow inline.
    cell: usize,
}

impl<'a> Builder<'a> {
    fn new(base: &'a str) -> Self {
        Self {
            base,
            blocks: Vec::new(),
            links: Vec::new(),
            cur_kind: BlockKind::Paragraph,
            cur: Vec::new(),
            pending_space: false,
            href: None,
            link_label: String::new(),
            link_idx: None,
            bold: 0,
            code: 0,
            pre: 0,
            heading: None,
            quote: 0,
            lists: Vec::new(),
            cell: 0,
        }
    }

    fn default_kind(&self) -> BlockKind {
        if self.pre > 0 {
            BlockKind::Pre
        } else if let Some(h) = self.heading {
            BlockKind::Heading(h)
        } else if self.quote > 0 {
            BlockKind::Quote
        } else {
            BlockKind::Paragraph
        }
    }

    /// End the current block (if it has content) and start a new one of `kind`.
    fn break_block(&mut self, next: BlockKind) {
        // Trim trailing whitespace.
        if self.cur_kind != BlockKind::Pre {
            if let Some(last) = self.cur.last_mut() {
                let t = last.text.trim_end().to_string();
                last.text = t;
            }
            self.cur.retain(|s| !s.text.is_empty());
        }
        let has_text = self.cur.iter().any(|s| !s.text.trim().is_empty());
        if has_text {
            let spans = std::mem::take(&mut self.cur);
            self.blocks.push(BrowserBlock { kind: self.cur_kind, spans });
        }
        self.cur.clear();
        self.cur_kind = next;
        self.pending_space = false;
    }

    fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let in_pre = self.pre > 0;
        let mut out = String::new();
        if in_pre {
            out.push_str(text);
        } else {
            for ch in text.chars() {
                if ch.is_whitespace() {
                    self.pending_space = true;
                } else {
                    if self.pending_space {
                        let at_start = self.cur.is_empty() && out.is_empty();
                        if !at_start {
                            out.push(' ');
                        }
                        self.pending_space = false;
                    }
                    out.push(ch);
                }
            }
        }
        if out.is_empty() {
            return;
        }
        let bold = self.bold > 0 || self.heading.is_some();
        let code = self.code > 0 || in_pre;
        // The space before a link belongs to the text around it, so the
        // link's underline starts at its first letter.
        if self.link_idx.is_some() && !in_pre && out.starts_with(' ') {
            self.append(" ", None, bold, code);
            out.remove(0);
        }
        if self.link_idx.is_some() {
            self.link_label.push_str(&out);
        }
        self.append(&out, self.link_idx, bold, code);
    }

    fn append(&mut self, text: &str, link_idx: Option<usize>, bold: bool, code: bool) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.cur.last_mut() {
            if (last.link_idx, last.bold, last.code, last.marker) == (link_idx, bold, code, false) {
                last.text.push_str(text);
                return;
            }
        }
        self.cur.push(BrowserSpan { text: text.to_string(), link_idx, bold, code, marker: false });
    }

    fn open_link(&mut self, href: Option<String>) {
        self.close_link();
        let Some(href) = href else { return };
        let h = href.trim();
        let lower = h.to_lowercase();
        if h.is_empty() || h.starts_with('#') || lower.starts_with("javascript:") || lower.starts_with("mailto:") || lower.starts_with("tel:") {
            return;
        }
        if self.cur.last().is_some_and(|l| l.link_idx.is_some() && l.text.starts_with('[')) {
            self.pending_space = true;
        }
        let idx = self.links.len() + 1;
        self.links.push(BrowserLink {
            index: idx,
            label: String::new(),
            href: resolve_href(self.base, h),
        });
        self.href = Some(href);
        self.link_idx = Some(idx);
        self.link_label.clear();
    }

    fn close_link(&mut self) {
        if let Some(idx) = self.link_idx.take() {
            let label = self.link_label.trim().to_string();
            if label.is_empty() {
                // Image-only / empty link: drop it so numbering stays dense.
                self.links.truncate(idx - 1);
                self.cur.retain(|s| s.link_idx != Some(idx));
                self.href = None;
                return;
            }
            if let Some(l) = self.links.get_mut(idx - 1) {
                l.label = label;
            }
            // Append a compact "[n]" marker after the link text.
            let marker = format!("[{idx}]");
            self.cur.push(BrowserSpan {
                text: marker,
                link_idx: Some(idx),
                bold: false,
                code: false,
                marker: true,
            });
        }
        self.href = None;
    }

    fn finish(mut self) -> (Vec<BrowserBlock>, Vec<BrowserLink>) {
        self.close_link();
        let k = self.cur_kind;
        self.break_block(k);
        (self.blocks, self.links)
    }
}

/// Parse an HTML document into blocks + numbered links.
pub fn parse_html_page(html: &str, base_url: &str) -> ParsedPage {
    let mut b = Builder::new(base_url);
    let mut title = String::new();
    let mut in_title = false;
    let mut skip_depth: Vec<String> = Vec::new();

    let bytes = html.as_bytes();
    let mut i = 0;
    let mut text_start = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        // Flush text before the tag.
        if text_start < i && skip_depth.is_empty() {
            let txt = decode_entities(&html[text_start..i]);
            if in_title {
                title.push_str(&txt);
            } else {
                b.push_text(&txt);
            }
        }
        // Comments / doctype / CDATA
        if html[i..].starts_with("<!--") {
            let end = html[i + 4..].find("-->").map(|p| i + 4 + p + 3).unwrap_or(bytes.len());
            i = end;
            text_start = i;
            continue;
        }
        if html[i..].starts_with("<!") || html[i..].starts_with("<?") {
            let end = html[i..].find('>').map(|p| i + p + 1).unwrap_or(bytes.len());
            i = end;
            text_start = i;
            continue;
        }
        // Find tag end, respecting quoted attribute values.
        let mut j = i + 1;
        let mut quote: Option<u8> = None;
        while j < bytes.len() {
            let c = bytes[j];
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == b'"' || c == b'\'' => quote = Some(c),
                None if c == b'>' => break,
                None => {}
            }
            j += 1;
        }
        let tag = &html[i + 1..j.min(bytes.len())];
        i = (j + 1).min(bytes.len());
        text_start = i;

        let closing = tag.starts_with('/');
        let name_part = tag.trim_start_matches('/');
        let name: String = name_part
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect::<String>()
            .to_ascii_lowercase();
        if name.is_empty() {
            // Stray '<' in text: emit literally.
            if skip_depth.is_empty() {
                b.push_text(&format!("<{tag}"));
            }
            continue;
        }

        // Raw-text elements: jump straight to the closing tag.
        if !closing && matches!(name.as_str(), "script" | "style" | "noscript" | "template" | "svg" | "math" | "iframe" | "object" | "canvas" | "select" | "button" | "textarea") {
            if tag.trim_end().ends_with('/') {
                continue;
            }
            let close = format!("</{name}");
            let lower_rest = html[i..].to_ascii_lowercase();
            match lower_rest.find(&close) {
                Some(p) => {
                    let after = i + p;
                    let end = html[after..].find('>').map(|q| after + q + 1).unwrap_or(bytes.len());
                    // For buttons/selects keep a short label so forms aren't invisible.
                    if name == "button" {
                        let inner = strip_tags(&html[i..after]);
                        let inner = inner.trim();
                        if !inner.is_empty() && inner.len() < 40 {
                            b.push_text(&format!(" [{inner}] "));
                        }
                    }
                    i = end;
                }
                None => i = bytes.len(),
            }
            text_start = i;
            continue;
        }
        if !skip_depth.is_empty() {
            if closing && skip_depth.last().map(|s| s == &name).unwrap_or(false) {
                skip_depth.pop();
            } else if !closing && skip_depth.last().map(|s| s == &name).unwrap_or(false) {
                skip_depth.push(name.clone());
            }
            continue;
        }
        // Elements whose content is hidden.
        if !closing && !is_void(&name) && attr_hidden(tag) {
            skip_depth.push(name.clone());
            continue;
        }

        match (closing, name.as_str()) {
            (false, "title") => in_title = true,
            (true, "title") => in_title = false,
            (false, "a") => b.open_link(extract_attr(tag, "href")),
            (true, "a") => b.close_link(),
            (false, "br") => {
                if b.pre > 0 {
                    b.push_text("\n");
                } else {
                    let k = b.cur_kind;
                    b.break_block(k);
                }
            }
            (false, "hr") => {
                let k = b.default_kind();
                b.break_block(BlockKind::Rule);
                b.blocks.push(BrowserBlock { kind: BlockKind::Rule, spans: Vec::new() });
                b.cur_kind = k;
            }
            (false, "img") => {
                if let Some(alt) = extract_attr(tag, "alt") {
                    let alt = decode_entities(alt.trim());
                    if !alt.is_empty() && alt.len() < 80 {
                        b.push_text(&format!(" [img: {alt}] "));
                    }
                }
            }
            (false, "input") => {
                let ty = extract_attr(tag, "type").unwrap_or_default().to_lowercase();
                if ty == "submit" || ty == "button" {
                    if let Some(v) = extract_attr(tag, "value").filter(|v| !v.trim().is_empty()) {
                        b.push_text(&format!(" [{}] ", v.trim()));
                    }
                } else if ty != "hidden" && ty != "checkbox" && ty != "radio" {
                    b.push_text(" [____] ");
                }
            }
            (false, "b" | "strong") => b.bold += 1,
            (true, "b" | "strong") => b.bold = b.bold.saturating_sub(1),
            (false, "code" | "kbd" | "samp" | "tt") => b.code += 1,
            (true, "code" | "kbd" | "samp" | "tt") => b.code = b.code.saturating_sub(1),
            (false, "pre") => {
                b.pre += 1;
                b.break_block(BlockKind::Pre);
            }
            (true, "pre") => {
                b.break_block(BlockKind::Paragraph);
                b.pre = b.pre.saturating_sub(1);
                b.cur_kind = b.default_kind();
            }
            (false, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                let lvl = name.as_bytes()[1] - b'0';
                b.heading = Some(lvl);
                b.break_block(BlockKind::Heading(lvl));
            }
            (true, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
                b.heading = None;
                let k = b.default_kind();
                b.break_block(k);
            }
            (false, "blockquote") => {
                b.quote += 1;
                b.break_block(BlockKind::Quote);
            }
            (true, "blockquote") => {
                b.quote = b.quote.saturating_sub(1);
                let k = b.default_kind();
                b.break_block(k);
            }
            (false, "ul" | "menu") => {
                b.lists.push(None);
                let k = b.default_kind();
                b.break_block(k);
            }
            (false, "ol") => {
                let start = extract_attr(tag, "start").and_then(|s| s.parse().ok()).unwrap_or(1);
                b.lists.push(Some(start));
                let k = b.default_kind();
                b.break_block(k);
            }
            (true, "ul" | "ol" | "menu") => {
                b.lists.pop();
                let k = b.default_kind();
                b.break_block(k);
            }
            (false, "li") => {
                let depth = b.lists.len().max(1);
                let marker = match b.lists.last_mut() {
                    Some(Some(n)) => {
                        let m = format!("{n}. ");
                        *n += 1;
                        m
                    }
                    _ => "• ".to_string(),
                };
                b.break_block(BlockKind::ListItem(depth));
                b.cur.push(BrowserSpan { text: marker, link_idx: None, bold: false, code: false, marker: false });
            }
            (false, "td" | "th") => {
                // Table cells flow inline, separated by a space.
                b.cell += 1;
                b.pending_space = true;
            }
            (true, "td" | "th") => {
                b.cell = b.cell.saturating_sub(1);
                b.pending_space = true;
            }
            (false, "tr") => {
                b.cell = 0;
                let k = if b.default_kind() == BlockKind::Paragraph { BlockKind::Row } else { b.default_kind() };
                b.break_block(k);
            }
            (true, "tr") if b.cur_kind == BlockKind::Row && !b.cur.iter().any(|s| !s.text.trim().is_empty()) => {
                b.cur.clear();
                if b.blocks.last().is_some_and(|l| l.kind == BlockKind::Row) {
                    b.blocks.push(BrowserBlock { kind: BlockKind::Spacer, spans: Vec::new() });
                }
                b.cell = 0;
                b.cur_kind = b.default_kind();
            }
            (true, "tr") | (_, "table") => {
                b.cell = 0;
                let k = b.default_kind();
                b.break_block(k);
            }
            (false, "dt") => {
                let k = b.default_kind();
                b.break_block(k);
                b.bold += 1;
            }
            (true, "dt") => b.bold = b.bold.saturating_sub(1),
            (_, n) if is_block(n) => {
                let k = b.default_kind();
                if b.cell > 0 && !matches!(n, "p") {
                    b.pending_space = true;
                } else if b.pre > 0 {
                    b.push_text("\n");
                } else {
                    b.break_block(k);
                }
            }
            _ => {}
        }
    }
    if text_start < bytes.len() && skip_depth.is_empty() {
        let txt = decode_entities(&html[text_start..]);
        b.push_text(&txt);
    }

    let (mut blocks, links) = b.finish();
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if blocks.is_empty() {
        blocks.push(message_block("(empty page)", false));
    }
    ParsedPage { title, blocks, links, final_url: None }
}

fn is_void(name: &str) -> bool {
    matches!(name, "br" | "hr" | "img" | "input" | "meta" | "link" | "base" | "col" | "area" | "wbr" | "source" | "track" | "embed")
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div" | "section" | "article" | "header" | "footer" | "nav" | "main" | "aside"
            | "tr" | "table" | "tbody" | "thead" | "tfoot" | "dd" | "dl" | "figure" | "figcaption"
            | "form" | "fieldset" | "center" | "address" | "details" | "summary" | "caption" | "body" | "html"
    )
}

fn attr_hidden(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    let has_hidden_attr = lower
        .split_whitespace()
        .skip(1)
        .any(|a| a == "hidden" || a == "hidden/" || a.starts_with("hidden="));
    let aria = lower.contains("aria-hidden=\"true\"");
    let style = extract_attr(tag, "style")
        .map(|s| {
            let s = s.to_ascii_lowercase().replace(' ', "");
            s.contains("display:none") || s.contains("visibility:hidden")
        })
        .unwrap_or(false);
    has_hidden_attr || aria || style
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out)
}

fn extract_attr(tag: &str, name: &str) -> Option<String> {
    // Walk attributes properly so `data-href=` doesn't match `href=`.
    let bytes = tag.as_bytes();
    let mut i = tag.find(|c: char| c.is_whitespace())?;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let ks = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'>' {
            i += 1;
        }
        let key = &tag[ks..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut val: Option<&str> = None;
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                let vs = i + 1;
                let ve = tag[vs..].find(q as char).map(|p| vs + p).unwrap_or(bytes.len());
                val = Some(&tag[vs..ve]);
                i = (ve + 1).min(bytes.len());
            } else {
                let vs = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                val = Some(&tag[vs..i]);
            }
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(decode_entities(val.unwrap_or("")));
        }
        if ks == i {
            i += 1;
        }
    }
    None
}

pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        let end = after.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let ent = &after[..e];
            let ch = if let Some(num) = ent.strip_prefix('#') {
                let n = if let Some(hex) = num.strip_prefix(['x', 'X']) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    num.parse::<u32>().ok()
                };
                n.and_then(char::from_u32).map(|c| c.to_string())
            } else {
                named_entity(ent).map(|s| s.to_string())
            };
            ch.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push_str(&c);
                rest = &after[e + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn named_entity(name: &str) -> Option<&'static str> {
    Some(match name {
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
        "laquo" => "«",
        "raquo" => "»",
        "middot" => "·",
        "bull" => "•",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "deg" => "°",
        "times" => "×",
        "rarr" => "→",
        "larr" => "←",
        "uarr" => "↑",
        "darr" => "↓",
        "euro" => "€",
        "pound" => "£",
        "yen" => "¥",
        "cent" => "¢",
        "sect" => "§",
        "para" => "¶",
        "shy" => "",
        "zwj" | "zwnj" => "",
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

fn char_w(s: &str) -> usize {
    s.chars().count()
}

/// Word-wrap blocks into display lines `cols` wide, with spacing between blocks.
pub fn layout_blocks(blocks: &[BrowserBlock], cols: usize) -> Vec<BrowserLine> {
    let mut out: Vec<BrowserLine> = Vec::new();
    let mut prev_kind: Option<BlockKind> = None;
    for block in blocks {
        // Vertical spacing: blank line between paragraphs/headings, none between list items.
        let tight = matches!(
            (prev_kind, block.kind),
            (Some(BlockKind::ListItem(_)), BlockKind::ListItem(_))
                | (Some(BlockKind::Pre), BlockKind::Pre)
                | (Some(BlockKind::Row), BlockKind::Row)
                | (Some(BlockKind::Spacer), _)
                | (_, BlockKind::Spacer)
        );
        if prev_kind.is_some() && !tight && out.last().map(|l| !l.spans.is_empty() || l.is_rule).unwrap_or(false) {
            out.push(BrowserLine::default());
        }
        prev_kind = Some(block.kind);

        let (indent, hanging) = match block.kind {
            BlockKind::ListItem(d) => {
                let base = 2 * (d.saturating_sub(1)).min(6);
                let marker_w = block.spans.first().map(|s| char_w(&s.text)).unwrap_or(2);
                (base, base + marker_w)
            }
            BlockKind::Quote => (2, 2),
            BlockKind::Pre => (2, 2),
            _ => (0, 0),
        };
        let is_heading = matches!(block.kind, BlockKind::Heading(_));

        if block.kind == BlockKind::Spacer {
            if out.last().is_some_and(|l| !l.spans.is_empty()) {
                out.push(BrowserLine::default());
            }
            continue;
        }
        if block.kind == BlockKind::Rule {
            out.push(BrowserLine { is_rule: true, ..Default::default() });
            continue;
        }

        if block.kind == BlockKind::Pre {
            // Preserve line breaks; hard-wrap long lines.
            let width = cols.saturating_sub(indent).max(10);
            let mut line = BrowserLine { indent, ..Default::default() };
            let mut col = 0;
            for span in &block.spans {
                let mut seg = String::new();
                let flush_seg = |seg: &mut String, line: &mut BrowserLine| {
                    if !seg.is_empty() {
                        line.spans.push(BrowserSpan { text: std::mem::take(seg), ..span.clone() });
                    }
                };
                for ch in span.text.chars() {
                    if ch == '\r' {
                        continue;
                    }
                    if ch == '\n' || col >= width {
                        flush_seg(&mut seg, &mut line);
                        out.push(std::mem::replace(&mut line, BrowserLine { indent, ..Default::default() }));
                        col = 0;
                        if ch == '\n' {
                            continue;
                        }
                    }
                    let ch = if ch == '\t' { ' ' } else { ch };
                    seg.push(ch);
                    col += 1;
                }
                flush_seg(&mut seg, &mut line);
            }
            // Trim leading/trailing blank lines of the pre block.
            out.push(line);
            continue;
        }

        let mut line = BrowserLine { indent, is_heading, ..Default::default() };
        let mut col = 0usize;
        let mut width = cols.saturating_sub(indent).max(10);
        let mut first_line = true;

        // Tokenize spans into words (keeping the separating spaces) with their style.
        for span in &block.spans {
            let mut word = String::new();
            let emit = |word: &mut String, trailing_space: bool, line: &mut BrowserLine, col: &mut usize, width: &mut usize, first_line: &mut bool, out: &mut Vec<BrowserLine>| {
                if word.is_empty() && !trailing_space {
                    return;
                }
                let w = char_w(word);
                if *col > 0 && *col + w > *width && !word.is_empty() {
                    // Strip trailing space from the line we're closing.
                    if let Some(last) = line.spans.last_mut() {
                        while last.text.ends_with(' ') {
                            last.text.pop();
                        }
                    }
                    out.push(std::mem::replace(
                        line,
                        BrowserLine { indent: hanging, is_heading, ..Default::default() },
                    ));
                    *col = 0;
                    if *first_line {
                        *first_line = false;
                        *width = cols.saturating_sub(hanging).max(10);
                    }
                }
                // Hard-break words longer than the line.
                let mut piece = std::mem::take(word);
                while char_w(&piece) > *width {
                    let split: String = piece.chars().take(width.saturating_sub(*col).max(1)).collect();
                    let remainder: String = piece.chars().skip(char_w(&split)).collect();
                    push_styled(line, &split, span);
                    out.push(std::mem::replace(
                        line,
                        BrowserLine { indent: hanging, is_heading, ..Default::default() },
                    ));
                    *col = 0;
                    if *first_line {
                        *first_line = false;
                        *width = cols.saturating_sub(hanging).max(10);
                    }
                    piece = remainder;
                }
                if trailing_space && *col + char_w(&piece) < *width {
                    piece.push(' ');
                }
                if *col == 0 {
                    let t = piece.trim_start().to_string();
                    piece = t;
                }
                *col += char_w(&piece);
                push_styled(line, &piece, span);
            };
            for ch in span.text.chars() {
                if ch == ' ' {
                    emit(&mut word, true, &mut line, &mut col, &mut width, &mut first_line, &mut out);
                } else {
                    word.push(ch);
                }
            }
            emit(&mut word, false, &mut line, &mut col, &mut width, &mut first_line, &mut out);
        }
        if !line.spans.is_empty() {
            out.push(line);
        }
    }
    // Drop trailing blank lines.
    while out.last().map(|l| l.spans.is_empty() && !l.is_rule).unwrap_or(false) {
        out.pop();
    }
    out
}

fn push_styled(line: &mut BrowserLine, text: &str, style: &BrowserSpan) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = line.spans.last_mut() {
        if last.link_idx == style.link_idx && last.bold == style.bold && last.code == style.code && last.marker == style.marker {
            last.text.push_str(text);
            return;
        }
    }
    line.spans.push(BrowserSpan {
        text: text.to_string(),
        link_idx: style.link_idx,
        bold: style.bold,
        code: style.code,
        marker: style.marker,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lines: &[BrowserLine]) -> Vec<String> {
        lines.iter().map(|l| l.text()).collect()
    }

    #[test]
    fn normalizes_urls_and_search_queries() {
        assert_eq!(normalize_url_or_search("news.ycombinator.com"), "https://news.ycombinator.com");
        assert_eq!(
            normalize_url_or_search("rust wgpu tutorial"),
            "https://html.duckduckgo.com/html/?q=rust+wgpu+tutorial"
        );
        assert_eq!(normalize_url_or_search("c++ & rust"), "https://html.duckduckgo.com/html/?q=c%2B%2B+%26+rust");
        assert_eq!(normalize_url_or_search("localhost:3000"), "http://localhost:3000");
    }

    #[test]
    fn links_stay_inline_with_text() {
        let html = "<h1>Hello Steezy</h1><p>Read the <a href=\"/docs\">Docs</a> today.</p>";
        let page = parse_html_page(html, "https://example.com/app");
        assert_eq!(page.links.len(), 1);
        assert_eq!(page.links[0].href, "https://example.com/docs");
        assert_eq!(page.links[0].label, "Docs");
        let lines = layout_blocks(&page.blocks, 80);
        let t = texts(&lines);
        assert_eq!(t[0], "Hello Steezy");
        assert!(lines[0].is_heading);
        assert_eq!(t[2], "Read the Docs[1] today.");
    }

    #[test]
    fn hn_style_row_is_one_line() {
        let html = r#"<table><tr><td><span class="rank">1.</span></td><td><span class="titleline"><a href="https://x.com/a">GPT Astra</a> <span>(<a href="from?site=openai.com">openai.com</a>)</span></span></td></tr>
<tr><td></td><td>1277 points by <a href="user?id=sfk">sfk</a> <a href="item?id=1">10 hours ago</a> | <a href="item?id=1">717 comments</a></td></tr></table>"#;
        let page = parse_html_page(html, "https://news.ycombinator.com/");
        let t = texts(&layout_blocks(&page.blocks, 120));
        assert_eq!(t.len(), 2, "{t:?}");
        assert!(t[0].contains("1.") && t[0].contains("GPT Astra[1]") && t[0].contains("(openai.com[2])"), "{t:?}");
        assert!(t[1].starts_with("1277 points by sfk[3]"), "{t:?}");
        assert_eq!(page.links[2].href, "https://news.ycombinator.com/user?id=sfk");
    }

    #[test]
    fn wraps_long_paragraphs() {
        let html = format!("<p>{}</p>", "word ".repeat(50));
        let page = parse_html_page(&html, "https://e.com/");
        let lines = layout_blocks(&page.blocks, 30);
        assert!(lines.len() > 5);
        assert!(lines.iter().all(|l| l.text().chars().count() <= 30));
    }

    #[test]
    fn skips_scripts_styles_and_hidden() {
        let html = "<style>p{}</style><script>if (a < b) {}</script><div hidden>secret</div><p>ok</p>";
        let page = parse_html_page(html, "https://e.com/");
        let t = texts(&layout_blocks(&page.blocks, 80));
        assert_eq!(t, vec!["ok"]);
    }

    #[test]
    fn lists_and_entities() {
        let html = "<ul><li>a &amp; b</li><li>&#8212; &hellip;</li></ul><ol start=3><li>x</li></ol>";
        let page = parse_html_page(html, "https://e.com/");
        let t = texts(&layout_blocks(&page.blocks, 80));
        assert_eq!(t, vec!["• a & b", "• — …", "3. x"]);
    }

    #[test]
    fn resolves_relative_hrefs() {
        assert_eq!(resolve_href("https://e.com/a/b.html", "c.html"), "https://e.com/a/c.html");
        assert_eq!(resolve_href("https://e.com/a/b/", "../c"), "https://e.com/a/c");
        assert_eq!(resolve_href("https://e.com/a?x=1", "?y=2"), "https://e.com/a?y=2");
        assert_eq!(resolve_href("https://e.com", "x"), "https://e.com/x");
        assert_eq!(resolve_href("http://e.com/a", "//cdn.com/z"), "http://cdn.com/z");
        assert_eq!(
            resolve_href("https://html.duckduckgo.com/html/", "//duckduckgo.com/l/?uddg=https%3A%2F%2Frust-lang.org%2F&rut=x"),
            "https://rust-lang.org/"
        );
    }

    #[test]
    fn attr_extraction_is_exact() {
        assert_eq!(extract_attr(r#"a data-href="/no" href="/yes""#, "href").as_deref(), Some("/yes"));
        assert_eq!(extract_attr("a href=/bare class=x", "href").as_deref(), Some("/bare"));
    }

    #[test]
    fn pre_preserves_lines() {
        let html = "<pre>fn main() {\n    hi();\n}</pre>";
        let page = parse_html_page(html, "https://e.com/");
        let t = texts(&layout_blocks(&page.blocks, 80));
        assert_eq!(t, vec!["fn main() {", "    hi();", "}"]);
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn dump_live() {
        let url = std::env::var("STZ_URL").unwrap_or("https://news.ycombinator.com".into());
        let p = super::fetch_page(&url);
        for l in super::layout_blocks(&p.blocks, 110).iter().take(40) { println!("|{}", l.text()); }
        println!("title={} links={}", p.title, p.links.len());
    }
}

#[cfg(test)]
mod carbonyl_lookup {
    #[test]
    #[ignore]
    fn finds_carbonyl() {
        println!("carbonyl={:?}", super::carbonyl_path());
    }
}
