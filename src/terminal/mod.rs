use crate::blocks::{BlockStatus, BlockTracker};
use crate::browser::{BrowserLine, BrowserLink};
use crate::config::{Rgba, Theme};
use crate::kitty_gfx::{DecodedImage, KittyEvent, KittyGfxScanner, KittyImageStore};
use crate::media::{parse_osc999_payload, Osc999Action};
use crate::pane::PaneId;
use crate::search::SearchEntry;
use alacritty_terminal::event::{Event, EventListener, OnResize, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::tty::{self, ChildEvent, EventedPty, EventedReadWrite};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Processor};
use polling::{Event as PollEvent, Events as PollEvents, PollMode, Poller};
use std::borrow::Cow;
use std::io::{Read, Write};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use winit::event_loop::EventLoopProxy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProgressState {
    #[default]
    None,
    Normal(u8),
    Error(u8),
    Indeterminate,
    Paused(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscExtraEvent {
    Cwd(String),
    Progress(ProgressState),
    Notify(String, String),
    UserVar(String, String),
    Badge(Option<String>),
    ClearScrollback,
    RequestAttention(String),
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    Wakeup(PaneId),
    Title(PaneId, String),
    ClipboardStore(String),
    Osc133(PaneId, char, Option<String>),
    Osc999(PaneId, Osc999Action),
    OscExtra(PaneId, OscExtraEvent),
    VideoFrame(PaneId, DecodedImage),
    BrowserLoaded(String, Vec<BrowserLine>, Vec<BrowserLink>),
    KittyGfx(PaneId, KittyEvent),
    Exit(PaneId),
    Hive(crate::hive_link::HiveEvent),
}

#[derive(Clone)]
pub struct EventProxy {
    pub pane_id: PaneId,
    pub proxy: EventLoopProxy<AppEvent>,
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => {
                let _ = self.proxy.send_event(AppEvent::Wakeup(self.pane_id));
            }
            Event::Title(title) => {
                let _ = self.proxy.send_event(AppEvent::Title(self.pane_id, title));
            }
            Event::ClipboardStore(_, text) => {
                let _ = self.proxy.send_event(AppEvent::ClipboardStore(text));
            }
            Event::Exit => {
                let _ = self.proxy.send_event(AppEvent::Exit(self.pane_id));
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TermSize {
    pub cols: usize,
    pub rows: usize,
    pub cell_w: f32,
    pub cell_h: f32,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SnapshotCell {
    pub col: usize,
    pub row: usize,
    pub ch: char,
    pub fg: Rgba,
    pub bg: Option<Rgba>,
    pub selected: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PaneSnapshot {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<SnapshotCell>,
    pub cursor: Option<(usize, usize, CursorShape)>,
    pub display_offset: usize,
}

pub enum PtyMsg {
    Input(Cow<'static, [u8]>),
    Resize(WindowSize),
}

#[allow(dead_code)]
pub struct TerminalPane {
    pub id: PaneId,
    pub term: Arc<FairMutex<Term<EventProxy>>>,
    tx: Sender<PtyMsg>,
    poller: Arc<Poller>,
    pub blocks: BlockTracker,
    pub kitty_images: KittyImageStore,
    pub title: String,
    pub cwd: Option<String>,
    pub progress: ProgressState,
    pub progress_at: Option<std::time::Instant>,
    pub badge_format: Option<String>,
    pub user_vars: std::collections::HashMap<String, String>,
    pub size: TermSize,
    pub last_exit_code: Option<i32>,
    /// A Hive session pane: its term is sized by the Hive link.
    pub hive: bool,
}

impl TerminalPane {
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        id: PaneId,
        cols: usize,
        rows: usize,
        cell_w: f32,
        cell_h: f32,
        scrollback_lines: usize,
        shell: Option<&str>,
        working_dir: Option<&std::path::Path>,
        initial_cmd: Option<&[String]>,
        banner_shader: &str,
        banner_theme: &str,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Result<Self, std::io::Error> {
        let size = TermSize {
            cols: cols.max(10),
            rows: rows.max(4),
            cell_w,
            cell_h,
        };

        let term_config = TermConfig {
            scrolling_history: scrollback_lines,
            ..TermConfig::default()
        };

        let listener = EventProxy {
            pane_id: id,
            proxy,
        };
        let term = Arc::new(FairMutex::new(Term::new(term_config, &size, listener.clone())));
        let _ = (banner_shader, banner_theme);

        let mut tty_opts = tty::Options::default();
        tty_opts
            .env
            .entry("TERM".to_string())
            .or_insert_with(|| "xterm-256color".to_string());
        tty_opts
            .env
            .entry("COLORTERM".to_string())
            .or_insert_with(|| "truecolor".to_string());
        tty_opts
            .env
            .entry("TERM_PROGRAM".to_string())
            .or_insert_with(|| "steezy".to_string());
        tty_opts
            .env
            .entry("TERM_PROGRAM_VERSION".to_string())
            .or_insert_with(|| env!("CARGO_PKG_VERSION").to_string());
        tty_opts
            .env
            .entry("STEEZY".to_string())
            .or_insert_with(|| "1".to_string());
        if let Some(dir) = working_dir {
            tty_opts.working_directory = Some(dir.to_path_buf());
        }
        if let Some(cmd) = initial_cmd {
            if let Some((prog, args)) = cmd.split_first() {
                tty_opts.shell = Some(tty::Shell::new(prog.clone(), args.to_vec()));
            }
        } else if let Some(sh) = shell {
            tty_opts.shell = Some(tty::Shell::new(sh.to_string(), Vec::new()));
        } else if let Ok(sh) = std::env::var("SHELL") {
            tty_opts.shell = Some(tty::Shell::new(sh, Vec::new()));
        }

        let win_size = WindowSize {
            num_lines: size.rows as u16,
            num_cols: size.cols as u16,
            cell_width: size.cell_w.round().max(1.0) as u16,
            cell_height: size.cell_h.round().max(1.0) as u16,
        };

        let mut pty = tty::new(&tty_opts, win_size, id.0)?;
        let (tx, rx) = mpsc::channel::<PtyMsg>();
        let poller = Arc::new(Poller::new()?);
        unsafe {
            pty.register(&poller, PollEvent::readable(0), PollMode::Level)?;
        }

        let term_thread = term.clone();
        let poller_thread = poller.clone();
        let proxy_thread = listener.proxy.clone();

        std::thread::Builder::new()
            .name(format!("steezy-pty-{}", id.0))
            .spawn(move || {
                let mut processor: Processor = Processor::new();
                let mut scanner = Osc133Scanner::default();
                let mut gfx_scanner = KittyGfxScanner::default();
                let mut buf = [0u8; 16384];
                let mut events = PollEvents::new();

                loop {
                    // Drain outgoing writes & resizes
                    while let Ok(msg) = rx.try_recv() {
                        match msg {
                            PtyMsg::Input(bytes) => {
                                let _ = pty.writer().write_all(&bytes);
                                let _ = pty.writer().flush();
                            }
                            PtyMsg::Resize(ws) => {
                                pty.on_resize(ws);
                            }
                        }
                    }

                    // Drain available PTY reads
                    let mut read_any = false;
                    loop {
                        match pty.reader().read(&mut buf) {
                            Ok(0) => {
                                let _ = proxy_thread.send_event(AppEvent::Exit(id));
                                return;
                            }
                            Ok(n) => {
                                read_any = true;
                                for ev in scanner.feed(&buf[..n]) {
                                    match ev {
                                        OscScanEvent::Osc133(marker, arg) => {
                                            let _ = proxy_thread
                                                .send_event(AppEvent::Osc133(id, marker, arg));
                                        }
                                        OscScanEvent::Osc999(act) => {
                                            let _ = proxy_thread
                                                .send_event(AppEvent::Osc999(id, act));
                                        }
                                        OscScanEvent::OscExtra(extra) => {
                                            let _ = proxy_thread
                                                .send_event(AppEvent::OscExtra(id, extra));
                                        }
                                    }
                                }
                                for gfx_ev in gfx_scanner.feed(&buf[..n]) {
                                    let _ = proxy_thread
                                        .send_event(AppEvent::KittyGfx(id, gfx_ev));
                                }
                                let mut t = term_thread.lock();
                                processor.advance(&mut *t, &buf[..n]);
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                            Err(_) => {
                                let _ = proxy_thread.send_event(AppEvent::Exit(id));
                                return;
                            }
                        }
                    }

                    if read_any {
                        let _ = proxy_thread.send_event(AppEvent::Wakeup(id));
                    }

                    if let Some(ChildEvent::Exited(_)) = pty.next_child_event() {
                        let _ = proxy_thread.send_event(AppEvent::Exit(id));
                        return;
                    }

                    events.clear();
                    if poller_thread.wait(&mut events, None).is_err() {
                        break;
                    }
                }
            })?;

        Ok(Self {
            id,
            term,
            tx,
            poller,
            blocks: BlockTracker::new(),
            kitty_images: KittyImageStore::default(),
            title: "steezy".into(),
            cwd: None,
            progress: ProgressState::None,
            progress_at: None,
            badge_format: None,
            user_vars: std::collections::HashMap::new(),
            size,
            last_exit_code: None,
            hive: false,
        })
    }

    pub fn attach(
        id: PaneId,
        session_name: &str,
        cols: usize,
        rows: usize,
        cell_w: f32,
        cell_h: f32,
        scrollback_lines: usize,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Result<Self, std::io::Error> {
        let size = TermSize {
            cols: cols.max(10),
            rows: rows.max(4),
            cell_w,
            cell_h,
        };
        let (term, tx, poller) =
            crate::session::attach_session_stream(session_name, id, size, scrollback_lines, proxy)?;
        Ok(Self {
            id,
            term,
            tx,
            poller,
            blocks: BlockTracker::new(),
            kitty_images: KittyImageStore::default(),
            title: format!("session:{session_name}"),
            cwd: None,
            progress: ProgressState::None,
            progress_at: None,
            badge_format: None,
            user_vars: std::collections::HashMap::new(),
            size,
            last_exit_code: None,
            hive: false,
        })
    }

    /// A pane showing a `hived` session: output arrives through the Hive link
    /// into `term`, and input and resizes go out through `tx`.
    pub fn from_hive(
        id: PaneId,
        term: Arc<FairMutex<Term<EventProxy>>>,
        tx: Sender<PtyMsg>,
        size: TermSize,
        title: String,
    ) -> Result<Self, std::io::Error> {
        Ok(Self {
            id,
            term,
            tx,
            poller: Arc::new(Poller::new()?),
            blocks: BlockTracker::new(),
            kitty_images: KittyImageStore::default(),
            title,
            cwd: None,
            progress: ProgressState::None,
            progress_at: None,
            badge_format: None,
            user_vars: std::collections::HashMap::new(),
            size,
            last_exit_code: None,
            hive: true,
        })
    }

    pub fn send_bytes(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let _ = self.tx.send(PtyMsg::Input(bytes.into()));
        let _ = self.poller.notify();
    }

    pub fn resize(&mut self, cols: usize, rows: usize, cell_w: f32, cell_h: f32) {
        let cols = cols.max(4);
        let rows = rows.max(2);
        if self.size.cols == cols
            && self.size.rows == rows
            && (self.size.cell_w - cell_w).abs() < 0.1
            && (self.size.cell_h - cell_h).abs() < 0.1
        {
            return;
        }
        self.size = TermSize {
            cols,
            rows,
            cell_w,
            cell_h,
        };
        let win_size = WindowSize {
            num_lines: rows as u16,
            num_cols: cols as u16,
            cell_width: cell_w.round().max(1.0) as u16,
            cell_height: cell_h.round().max(1.0) as u16,
        };
        let _ = self.tx.send(PtyMsg::Resize(win_size));
        let _ = self.poller.notify();
        // Hive panes resize their own term (only when they control it).
        if !self.hive {
            self.term.lock().resize(self.size);
        }
    }

    pub fn scroll_lines(&self, delta: i32) {
        self.term
            .lock()
            .scroll_display(alacritty_terminal::grid::Scroll::Delta(delta));
    }

    pub fn scroll_to_line(&self, line_idx: i32) {
        let mut term = self.term.lock();
        let current = term.grid().display_offset() as i32;
        let target_offset = (-line_idx).max(0);
        let delta = target_offset - current;
        if delta != 0 {
            term.scroll_display(alacritty_terminal::grid::Scroll::Delta(delta));
        }
    }

    /// Extract a URL (`http://...` or `https://...`) at `(col, row)` in the visible viewport.
    pub fn url_at_cell(&self, col: usize, row: usize) -> Option<String> {
        let term = self.term.lock();
        let display_offset = term.grid().display_offset() as i32;
        let line_idx = row as i32 - display_offset;
        let cols = term.columns();
        if col >= cols {
            return None;
        }
        let mut line = String::with_capacity(cols);
        for c in 0..cols {
            let ch = term.grid()[Line(line_idx)][Column(c)].c;
            line.push(if ch == '\0' { ' ' } else { ch });
        }
        extract_url_at(&line, col)
    }

    /// Copy the text of the most recent command block (or last non-empty output lines).
    pub fn last_block_text(&self) -> Option<String> {
        let term = self.term.lock();
        let grid = term.grid();
        let cols = term.columns();
        let (start_line, end_line) = if let Some(block) = self.blocks.blocks().last() {
            let start = block.output_start_line.unwrap_or(block.command_start_line);
            let end = block.end_line.unwrap_or(grid.cursor.point.line.0);
            (start, end)
        } else {
            let bottom = grid.bottommost_line().0;
            ((bottom - 20).max(grid.topmost_line().0), bottom)
        };
        let mut out = Vec::new();
        for l in start_line..=end_line {
            let mut s = String::with_capacity(cols);
            for c in 0..cols {
                let ch = grid[Line(l)][Column(c)].c;
                s.push(if ch == '\0' { ' ' } else { ch });
            }
            let trimmed = s.trim_end();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        }
        if out.is_empty() {
            None
        } else {
            Some(out.join("\n"))
        }
    }

    pub fn collect_searchable_lines(&self) -> Vec<SearchEntry> {
        let term = self.term.lock();
        let grid = term.grid();
        let cols = term.columns();
        let top = grid.topmost_line().0;
        let bottom = grid.bottommost_line().0;
        let mut entries = Vec::new();
        for line_idx in (top..=bottom).rev() {
            let mut s = String::with_capacity(cols);
            for col in 0..cols {
                let ch = grid[Line(line_idx)][Column(col)].c;
                s.push(if ch == '\0' { ' ' } else { ch });
            }
            let trimmed = s.trim_end().to_string();
            if !trimmed.is_empty() {
                entries.push(SearchEntry {
                    line_idx,
                    text: trimmed,
                });
            }
        }
        entries
    }

    pub fn start_selection(&self, col: usize, row: usize) {
        let mut term = self.term.lock();
        let display_offset = term.grid().display_offset() as i32;
        let point = Point::new(Line(row as i32 - display_offset), Column(col));
        term.selection = Some(Selection::new(SelectionType::Simple, point, Side::Left));
    }

    pub fn update_selection(&self, col: usize, row: usize) {
        let mut term = self.term.lock();
        let display_offset = term.grid().display_offset() as i32;
        let point = Point::new(Line(row as i32 - display_offset), Column(col));
        if let Some(sel) = term.selection.as_mut() {
            sel.update(point, Side::Right);
        }
    }

    pub fn clear_selection(&self) {
        self.term.lock().selection = None;
    }

    pub fn selection_text(&self) -> Option<String> {
        self.term.lock().selection_to_string()
    }

    pub fn jump_prev_block(&self) {
        let current_top = -(self.term.lock().grid().display_offset() as i32);
        if let Some(line) = self.blocks.prev_block_line(current_top) {
            self.scroll_to_line(line);
        }
    }

    pub fn jump_next_block(&self) {
        let current_top = -(self.term.lock().grid().display_offset() as i32);
        if let Some(line) = self.blocks.next_block_line(current_top) {
            self.scroll_to_line(line);
        } else {
            self.scroll_to_line(0);
        }
    }

    pub fn record_enter(&mut self) {
        let term = self.term.lock();
        let cursor_line = term.grid().cursor.point.line.0;
        let mut cmd = String::new();
        let cols = term.columns();
        for c in 0..cols {
            let ch = term.grid()[Line(cursor_line)][Column(c)].c;
            cmd.push(ch);
        }
        drop(term);
        self.blocks.on_enter_fallback(cursor_line, cmd.trim().to_string());
    }

    pub fn snapshot(&self, theme: &Theme) -> PaneSnapshot {
        let term = self.term.lock();
        let content = term.renderable_content();
        let display_offset = content.display_offset;
        let cols = term.columns();
        let rows = term.screen_lines();

        let cursor_point = content.cursor.point;
        let cursor_shape = content.cursor.shape;
        let cursor = if cursor_shape == CursorShape::Hidden {
            None
        } else {
            let vis_row = cursor_point.line.0 + display_offset as i32;
            if vis_row >= 0 && (vis_row as usize) < rows {
                Some((cursor_point.column.0, vis_row as usize, cursor_shape))
            } else {
                None
            }
        };

        let mut cells = Vec::with_capacity(cols * rows);
        for indexed in content.display_iter {
            let vis_row = indexed.point.line.0 + display_offset as i32;
            if vis_row < 0 || (vis_row as usize) >= rows {
                continue;
            }
            let row = vis_row as usize;
            let col = indexed.point.column.0;
            let cell = indexed.cell;
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }

            let selected = content
                .selection
                .as_ref()
                .is_some_and(|s| s.contains_cell(&indexed, cursor_point, cursor_shape));

            let mut fg = resolve_color(cell.fg, &content.colors, theme, true);
            let mut bg = resolve_bg_color(cell.bg, &content.colors, theme);

            if cell.flags.contains(Flags::INVERSE) {
                let old_fg = fg;
                fg = bg.unwrap_or(theme.background);
                bg = Some(old_fg);
            }

            if selected {
                bg = Some(theme.selection);
            }

            cells.push(SnapshotCell {
                col,
                row,
                ch: cell.c,
                fg,
                bg,
                selected,
                bold: cell.flags.contains(Flags::BOLD),
                italic: cell.flags.contains(Flags::ITALIC),
                underline: cell.flags.contains(Flags::UNDERLINE),
            });
        }

        PaneSnapshot {
            cols,
            rows,
            cells,
            cursor,
            display_offset,
        }
    }

    pub fn active_block_status(&self) -> BlockStatus {
        self.blocks
            .blocks()
            .last()
            .map(|b| b.status)
            .unwrap_or(BlockStatus::Prompting)
    }
}

fn resolve_color(
    color: Color,
    colors: &alacritty_terminal::term::color::Colors,
    theme: &Theme,
    is_fg: bool,
) -> Rgba {
    match color {
        Color::Spec(rgb) => Rgba::from_u8(rgb.r, rgb.g, rgb.b, 255),
        Color::Indexed(idx) => {
            if let Some(rgb) = colors[idx as usize] {
                Rgba::from_u8(rgb.r, rgb.g, rgb.b, 255)
            } else if (idx as usize) < 16 {
                theme.ansi[idx as usize]
            } else {
                xterm_256_color(idx)
            }
        }
        Color::Named(named) => {
            if let Some(rgb) = colors[named] {
                return Rgba::from_u8(rgb.r, rgb.g, rgb.b, 255);
            }
            match named {
                NamedColor::Foreground | NamedColor::BrightForeground => theme.foreground,
                NamedColor::Background => theme.background,
                NamedColor::Cursor => theme.cursor,
                NamedColor::Black => theme.ansi[0],
                NamedColor::Red => theme.ansi[1],
                NamedColor::Green => theme.ansi[2],
                NamedColor::Yellow => theme.ansi[3],
                NamedColor::Blue => theme.ansi[4],
                NamedColor::Magenta => theme.ansi[5],
                NamedColor::Cyan => theme.ansi[6],
                NamedColor::White => theme.ansi[7],
                NamedColor::BrightBlack => theme.ansi[8],
                NamedColor::BrightRed => theme.ansi[9],
                NamedColor::BrightGreen => theme.ansi[10],
                NamedColor::BrightYellow => theme.ansi[11],
                NamedColor::BrightBlue => theme.ansi[12],
                NamedColor::BrightMagenta => theme.ansi[13],
                NamedColor::BrightCyan => theme.ansi[14],
                NamedColor::BrightWhite => theme.ansi[15],
                _ => {
                    if is_fg {
                        theme.foreground
                    } else {
                        theme.background
                    }
                }
            }
        }
    }
}

fn resolve_bg_color(
    color: Color,
    colors: &alacritty_terminal::term::color::Colors,
    theme: &Theme,
) -> Option<Rgba> {
    match color {
        Color::Named(NamedColor::Background) => None,
        _ => Some(resolve_color(color, colors, theme, false)),
    }
}

fn xterm_256_color(idx: u8) -> Rgba {
    if idx < 16 {
        return Theme::steezy_dark().ansi[idx as usize];
    }
    if idx >= 232 {
        let v = 8 + (idx - 232) * 10;
        return Rgba::from_u8(v, v, v, 255);
    }
    let idx = idx - 16;
    let r = idx / 36;
    let g = (idx % 36) / 6;
    let b = idx % 6;
    let conv = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
    Rgba::from_u8(conv(r), conv(g), conv(b), 255)
}

fn extract_url_at(line: &str, col: usize) -> Option<String> {
    let chars: Vec<char> = line.chars().collect();
    if col >= chars.len() || chars[col].is_whitespace() {
        return None;
    }
    let mut start = col;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let mut end = col;
    while end + 1 < chars.len() && !chars[end + 1].is_whitespace() {
        end += 1;
    }
    let token: String = chars[start..=end].iter().collect();
    let trimmed = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | ',' | ';'));
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Streaming scanner for OSC 133, OSC 999, OSC 7, OSC 9/9;4, OSC 777, and OSC 1337.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscScanEvent {
    Osc133(char, Option<String>),
    Osc999(Osc999Action),
    OscExtra(OscExtraEvent),
}

#[derive(Default)]
pub struct Osc133Scanner {
    state: OscState,
    buf: Vec<u8>,
}

#[derive(Default, PartialEq)]
enum OscState {
    #[default]
    Ground,
    Esc,
    Osc,
    OscEsc,
}

impl Osc133Scanner {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<OscScanEvent> {
        let mut out = Vec::new();
        for &b in bytes {
            match self.state {
                OscState::Ground => {
                    if b == 0x1b {
                        self.state = OscState::Esc;
                    }
                }
                OscState::Esc => {
                    if b == b']' {
                        self.buf.clear();
                        self.state = OscState::Osc;
                    } else if b == 0x1b {
                        self.state = OscState::Esc;
                    } else {
                        self.state = OscState::Ground;
                    }
                }
                OscState::Osc => {
                    if b == 0x07 {
                        if let Some(ev) = parse_osc_payload(&self.buf) {
                            out.push(ev);
                        }
                        self.buf.clear();
                        self.state = OscState::Ground;
                    } else if b == 0x1b {
                        self.state = OscState::OscEsc;
                    } else if self.buf.len() < 512 {
                        self.buf.push(b);
                    } else {
                        self.buf.clear();
                        self.state = OscState::Ground;
                    }
                }
                OscState::OscEsc => {
                    if b == b'\\' {
                        if let Some(ev) = parse_osc_payload(&self.buf) {
                            out.push(ev);
                        }
                        self.buf.clear();
                        self.state = OscState::Ground;
                    } else {
                        self.buf.clear();
                        self.state = OscState::Ground;
                    }
                }
            }
        }
        out
    }
}

fn parse_osc_payload(buf: &[u8]) -> Option<OscScanEvent> {
    if let Some(act) = parse_osc999_payload(buf) {
        return Some(OscScanEvent::Osc999(act));
    }
    let s = std::str::from_utf8(buf).ok()?;
    if let Some(rest) = s.strip_prefix("133;") {
        let mut chars = rest.chars();
        let marker = chars.next()?;
        let after = chars.as_str().strip_prefix(';').map(|x| x.to_string());
        return Some(OscScanEvent::Osc133(marker, after));
    }
    if let Some(raw_url) = s.strip_prefix("7;") {
        let path = decode_osc7_path(raw_url);
        if !path.is_empty() {
            return Some(OscScanEvent::OscExtra(OscExtraEvent::Cwd(path)));
        }
        return None;
    }
    if let Some(rest) = s.strip_prefix("9;") {
        if let Some(prog) = rest.strip_prefix("4;") {
            let mut parts = prog.splitn(2, ';');
            let state_num = parts.next()?.trim().parse::<u8>().ok()?;
            let pct = parts
                .next()
                .and_then(|p| p.trim().parse::<u8>().ok())
                .unwrap_or(0)
                .min(100);
            let st = match state_num {
                0 => ProgressState::None,
                1 => ProgressState::Normal(pct),
                2 => ProgressState::Error(pct),
                3 => ProgressState::Indeterminate,
                4 => ProgressState::Paused(pct),
                _ => return None,
            };
            return Some(OscScanEvent::OscExtra(OscExtraEvent::Progress(st)));
        }
        if !rest.trim().is_empty() {
            return Some(OscScanEvent::OscExtra(OscExtraEvent::Notify(
                "Terminal".into(),
                rest.trim().to_string(),
            )));
        }
        return None;
    }
    if let Some(rest) = s.strip_prefix("777;notify;") {
        let mut parts = rest.splitn(2, ';');
        let title = parts.next().unwrap_or("Notification").trim();
        let body = parts.next().unwrap_or("").trim();
        return Some(OscScanEvent::OscExtra(OscExtraEvent::Notify(
            title.to_string(),
            body.to_string(),
        )));
    }
    if let Some(rest) = s.strip_prefix("1337;") {
        if rest == "ClearScrollback" {
            return Some(OscScanEvent::OscExtra(OscExtraEvent::ClearScrollback));
        }
        if let Some(dir) = rest.strip_prefix("CurrentDir=") {
            return Some(OscScanEvent::OscExtra(OscExtraEvent::Cwd(dir.to_string())));
        }
        if let Some(kind) = rest.strip_prefix("RequestAttention=") {
            return Some(OscScanEvent::OscExtra(OscExtraEvent::RequestAttention(
                kind.trim().to_string(),
            )));
        }
        if let Some(b64) = rest.strip_prefix("SetBadgeFormat=") {
            use base64::Engine as _;
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok());
            let badge = decoded.filter(|t| !t.trim().is_empty());
            return Some(OscScanEvent::OscExtra(OscExtraEvent::Badge(badge)));
        }
        if let Some(uv) = rest.strip_prefix("SetUserVar=") {
            if let Some((name, b64)) = uv.split_once('=') {
                use base64::Engine as _;
                let val = base64::engine::general_purpose::STANDARD
                    .decode(b64.trim())
                    .ok()
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .unwrap_or_default();
                return Some(OscScanEvent::OscExtra(OscExtraEvent::UserVar(
                    name.to_string(),
                    val,
                )));
            }
        }
    }
    None
}

fn decode_osc7_path(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_scheme = if let Some(after_file) = trimmed.strip_prefix("file://") {
        // file://host/path -> /path
        if let Some(slash) = after_file.find('/') {
            &after_file[slash..]
        } else {
            after_file
        }
    } else {
        trimmed
    };
    let mut out = String::with_capacity(without_scheme.len());
    let bytes = without_scheme.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val as char);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_url_finds_link_under_cursor() {
        let line = "see https://github.com/ghostty-org/ghostty for info";
        assert_eq!(
            extract_url_at(line, 10),
            Some("https://github.com/ghostty-org/ghostty".into())
        );
        assert_eq!(extract_url_at(line, 0), None);
    }

    #[test]
    fn osc133_scanner_parses_bel_and_st_sequences() {
        let mut s = Osc133Scanner::default();
        let events = s.feed(b"hello\x1b]133;A\x07cmd\x1b]133;D;127\x1b\\done");
        assert_eq!(
            events,
            vec![
                OscScanEvent::Osc133('A', None),
                OscScanEvent::Osc133('D', Some("127".to_string()))
            ]
        );
    }

    #[test]
    fn osc_scanner_parses_progress_cwd_notify_and_iterm2_vars() {
        let mut s = Osc133Scanner::default();
        let events = s.feed(
            b"\x1b]7;file://host/home/jrh89/my%20dir\x07\
              \x1b]9;4;1;42\x07\
              \x1b]777;notify;Build;Finished!\x07\
              \x1b]1337;SetUserVar=branch=bWFpbg==\x07\
              \x1b]1337;SetBadgeFormat=cHJvZA==\x07",
        );
        assert_eq!(
            events,
            vec![
                OscScanEvent::OscExtra(OscExtraEvent::Cwd("/home/jrh89/my dir".into())),
                OscScanEvent::OscExtra(OscExtraEvent::Progress(ProgressState::Normal(42))),
                OscScanEvent::OscExtra(OscExtraEvent::Notify(
                    "Build".into(),
                    "Finished!".into()
                )),
                OscScanEvent::OscExtra(OscExtraEvent::UserVar("branch".into(), "main".into())),
                OscScanEvent::OscExtra(OscExtraEvent::Badge(Some("prod".into()))),
            ]
        );
    }
}
