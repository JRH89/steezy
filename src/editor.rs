use crate::config::{Rgba, Theme};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Normal,
    Insert,
    Visual,
    Command,
    Search,
}

impl EditorMode {
    pub fn label(self) -> &'static str {
        match self {
            EditorMode::Normal => "NORMAL",
            EditorMode::Insert => "INSERT",
            EditorMode::Visual => "VISUAL",
            EditorMode::Command => "COMMAND",
            EditorMode::Search => "SEARCH",
        }
    }
}

#[derive(Debug, Clone)]
struct UndoState {
    lines: Vec<String>,
    cursor_row: usize,
    cursor_col: usize,
}

pub struct SteezyEditor {
    pub open: bool,
    pub path: Option<PathBuf>,
    pub lines: Vec<String>,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub scroll_row: usize,
    pub mode: EditorMode,
    pub dirty: bool,
    pub command_buf: String,
    pub search_buf: String,
    pub visual_anchor: Option<(usize, usize)>,
    pub register: String,
    pub status_msg: String,
    pending_key: Option<char>,
    undo_stack: Vec<UndoState>,
}

impl Default for SteezyEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl SteezyEditor {
    pub fn new() -> Self {
        Self {
            open: false,
            path: None,
            lines: vec![String::new()],
            cursor_row: 0,
            cursor_col: 0,
            scroll_row: 0,
            mode: EditorMode::Normal,
            dirty: false,
            command_buf: String::new(),
            search_buf: String::new(),
            visual_anchor: None,
            register: String::new(),
            status_msg: "steezy-edit — :w save · :q quit · i insert · v visual · / search".into(),
            pending_key: None,
            undo_stack: Vec::new(),
        }
    }

    pub fn open_file(&mut self, path: &Path) {
        self.open = true;
        self.path = Some(path.to_path_buf());
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.scroll_row = 0;
        self.mode = EditorMode::Normal;
        self.dirty = false;
        self.undo_stack.clear();
        self.visual_anchor = None;
        self.pending_key = None;

        match std::fs::read_to_string(path) {
            Ok(content) => {
                let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
                if lines.is_empty() {
                    lines.push(String::new());
                }
                self.lines = lines;
                self.status_msg = format!("Opened {}", path.display());
            }
            Err(_) => {
                self.lines = vec![String::new()];
                self.status_msg = format!("New file {}", path.display());
            }
        }
    }

    pub fn open_scratch(&mut self) {
        self.open = true;
        self.path = None;
        if self.lines.is_empty() {
            self.lines = vec![String::new()];
        }
        self.mode = EditorMode::Normal;
        self.status_msg = "Scratch buffer — :e <file> to open · :w <file> to save · :q to return".into();
    }

    pub fn save(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err("No file name (use :w <path>)".into());
        };
        let mut out = self.lines.join("\n");
        out.push('\n');
        std::fs::write(&path, out).map_err(|e| format!("Save failed: {e}"))?;
        self.dirty = false;
        self.status_msg = format!("Written {} ({} lines)", path.display(), self.lines.len());
        Ok(())
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(UndoState {
            lines: self.lines.clone(),
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
        });
        if self.undo_stack.len() > 200 {
            self.undo_stack.remove(0);
        }
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.lines = prev.lines;
            self.cursor_row = prev.cursor_row.min(self.lines.len().saturating_sub(1));
            self.cursor_col = prev.cursor_col.min(self.current_line_len());
            self.dirty = true;
            self.status_msg = "Undone".into();
        }
    }

    fn current_line_len(&self) -> usize {
        self.lines
            .get(self.cursor_row)
            .map(|l| l.chars().count())
            .unwrap_or(0)
    }

    fn clamp_cursor(&mut self) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.cursor_row = self.cursor_row.min(self.lines.len() - 1);
        let len = self.current_line_len();
        let max_col = if self.mode == EditorMode::Insert {
            len
        } else {
            len.saturating_sub(1)
        };
        self.cursor_col = self.cursor_col.min(max_col);
    }

    pub fn ensure_visible(&mut self, visible_rows: usize) {
        let vr = visible_rows.max(1);
        if self.cursor_row < self.scroll_row {
            self.scroll_row = self.cursor_row;
        } else if self.cursor_row >= self.scroll_row + vr {
            self.scroll_row = self.cursor_row + 1 - vr;
        }
    }

    pub fn extension(&self) -> &str {
        self.path
            .as_ref()
            .and_then(|p| p.extension())
            .and_then(|s| s.to_str())
            .unwrap_or("")
    }

    /// Process a key input in the editor. Returns `true` if the editor wants to close (`:q` / `:wq`).
    pub fn handle_key(&mut self, ch: Option<char>, special: EditorKey, ctrl: bool) -> bool {
        match self.mode {
            EditorMode::Normal => self.handle_normal(ch, special, ctrl),
            EditorMode::Insert => {
                self.handle_insert(ch, special);
                false
            }
            EditorMode::Visual => {
                self.handle_visual(ch, special);
                false
            }
            EditorMode::Command => self.handle_command(ch, special),
            EditorMode::Search => {
                self.handle_search(ch, special);
                false
            }
        }
    }

    fn handle_normal(&mut self, ch: Option<char>, special: EditorKey, ctrl: bool) -> bool {
        if ctrl {
            match ch {
                Some('d') => {
                    self.cursor_row = (self.cursor_row + 15).min(self.lines.len() - 1);
                    self.clamp_cursor();
                    return false;
                }
                Some('u') => {
                    self.cursor_row = self.cursor_row.saturating_sub(15);
                    self.clamp_cursor();
                    return false;
                }
                _ => {}
            }
        }

        match special {
            EditorKey::Left => {
                self.cursor_col = self.cursor_col.saturating_sub(1);
                return false;
            }
            EditorKey::Right => {
                self.cursor_col += 1;
                self.clamp_cursor();
                return false;
            }
            EditorKey::Up => {
                self.cursor_row = self.cursor_row.saturating_sub(1);
                self.clamp_cursor();
                return false;
            }
            EditorKey::Down => {
                self.cursor_row += 1;
                self.clamp_cursor();
                return false;
            }
            EditorKey::Escape => {
                self.pending_key = None;
                return false;
            }
            _ => {}
        }

        let Some(c) = ch else { return false };

        if let Some(prev) = self.pending_key.take() {
            match (prev, c) {
                ('g', 'g') => {
                    self.cursor_row = 0;
                    self.cursor_col = 0;
                }
                ('d', 'd') => {
                    self.push_undo();
                    let removed = self.lines.remove(self.cursor_row);
                    self.register = removed;
                    if self.lines.is_empty() {
                        self.lines.push(String::new());
                    }
                    self.dirty = true;
                    self.clamp_cursor();
                }
                ('y', 'y') => {
                    self.register = self.lines[self.cursor_row].clone();
                    self.status_msg = "Yanked 1 line".into();
                }
                _ => {}
            }
            return false;
        }

        match c {
            'h' => self.cursor_col = self.cursor_col.saturating_sub(1),
            'j' => {
                self.cursor_row += 1;
                self.clamp_cursor();
            }
            'k' => {
                self.cursor_row = self.cursor_row.saturating_sub(1);
                self.clamp_cursor();
            }
            'l' => {
                self.cursor_col += 1;
                self.clamp_cursor();
            }
            '0' => self.cursor_col = 0,
            '$' => {
                self.cursor_col = self.current_line_len().saturating_sub(1);
            }
            'w' => self.move_word_forward(),
            'b' => self.move_word_backward(),
            'G' => {
                self.cursor_row = self.lines.len().saturating_sub(1);
                self.clamp_cursor();
            }
            'g' | 'd' | 'y' => self.pending_key = Some(c),
            'i' => self.mode = EditorMode::Insert,
            'I' => {
                self.cursor_col = 0;
                self.mode = EditorMode::Insert;
            }
            'a' => {
                if self.current_line_len() > 0 {
                    self.cursor_col = (self.cursor_col + 1).min(self.current_line_len());
                }
                self.mode = EditorMode::Insert;
            }
            'A' => {
                self.cursor_col = self.current_line_len();
                self.mode = EditorMode::Insert;
            }
            'o' => {
                self.push_undo();
                self.cursor_row += 1;
                self.lines.insert(self.cursor_row, String::new());
                self.cursor_col = 0;
                self.dirty = true;
                self.mode = EditorMode::Insert;
            }
            'O' => {
                self.push_undo();
                self.lines.insert(self.cursor_row, String::new());
                self.cursor_col = 0;
                self.dirty = true;
                self.mode = EditorMode::Insert;
            }
            'x' => {
                let line = &mut self.lines[self.cursor_row];
                let mut chars: Vec<char> = line.chars().collect();
                if self.cursor_col < chars.len() {
                    self.push_undo();
                    let removed = chars.remove(self.cursor_col);
                    self.register = removed.to_string();
                    self.lines[self.cursor_row] = chars.into_iter().collect();
                    self.dirty = true;
                    self.clamp_cursor();
                }
            }
            'p' => {
                if !self.register.is_empty() {
                    self.push_undo();
                    self.cursor_row = (self.cursor_row + 1).min(self.lines.len());
                    self.lines.insert(self.cursor_row, self.register.clone());
                    self.cursor_col = 0;
                    self.dirty = true;
                }
            }
            'u' => self.undo(),
            'v' => {
                self.visual_anchor = Some((self.cursor_row, self.cursor_col));
                self.mode = EditorMode::Visual;
            }
            ':' => {
                self.command_buf.clear();
                self.mode = EditorMode::Command;
            }
            '/' => {
                self.search_buf.clear();
                self.mode = EditorMode::Search;
            }
            'n' => self.jump_next_search(),
            _ => {}
        }
        false
    }

    fn handle_insert(&mut self, ch: Option<char>, special: EditorKey) {
        match special {
            EditorKey::Escape => {
                self.mode = EditorMode::Normal;
                self.clamp_cursor();
            }
            EditorKey::Left => self.cursor_col = self.cursor_col.saturating_sub(1),
            EditorKey::Right => {
                self.cursor_col = (self.cursor_col + 1).min(self.current_line_len());
            }
            EditorKey::Up => {
                self.cursor_row = self.cursor_row.saturating_sub(1);
                self.clamp_cursor();
            }
            EditorKey::Down => {
                self.cursor_row = (self.cursor_row + 1).min(self.lines.len() - 1);
                self.clamp_cursor();
            }
            EditorKey::Enter => {
                self.push_undo();
                let cur = self.lines[self.cursor_row].clone();
                let chars: Vec<char> = cur.chars().collect();
                let split = self.cursor_col.min(chars.len());
                let left: String = chars[..split].iter().collect();
                let right: String = chars[split..].iter().collect();
                self.lines[self.cursor_row] = left;
                self.cursor_row += 1;
                self.lines.insert(self.cursor_row, right);
                self.cursor_col = 0;
                self.dirty = true;
            }
            EditorKey::Backspace => {
                if self.cursor_col > 0 {
                    self.push_undo();
                    let mut chars: Vec<char> = self.lines[self.cursor_row].chars().collect();
                    chars.remove(self.cursor_col - 1);
                    self.lines[self.cursor_row] = chars.into_iter().collect();
                    self.cursor_col -= 1;
                    self.dirty = true;
                } else if self.cursor_row > 0 {
                    self.push_undo();
                    let cur = self.lines.remove(self.cursor_row);
                    self.cursor_row -= 1;
                    let prev_len = self.lines[self.cursor_row].chars().count();
                    self.lines[self.cursor_row].push_str(&cur);
                    self.cursor_col = prev_len;
                    self.dirty = true;
                }
            }
            EditorKey::Tab => {
                self.insert_str("    ");
            }
            EditorKey::Char => {
                if let Some(c) = ch {
                    let mut buf = [0u8; 4];
                    self.insert_str(c.encode_utf8(&mut buf));
                }
            }
        }
    }

    fn insert_str(&mut self, s: &str) {
        self.push_undo();
        let mut chars: Vec<char> = self.lines[self.cursor_row].chars().collect();
        let idx = self.cursor_col.min(chars.len());
        let added: Vec<char> = s.chars().collect();
        let n = added.len();
        chars.splice(idx..idx, added);
        self.lines[self.cursor_row] = chars.into_iter().collect();
        self.cursor_col += n;
        self.dirty = true;
    }

    fn handle_visual(&mut self, ch: Option<char>, special: EditorKey) {
        match special {
            EditorKey::Escape => {
                self.visual_anchor = None;
                self.mode = EditorMode::Normal;
                return;
            }
            EditorKey::Left => self.cursor_col = self.cursor_col.saturating_sub(1),
            EditorKey::Right => {
                self.cursor_col += 1;
                self.clamp_cursor();
            }
            EditorKey::Up => {
                self.cursor_row = self.cursor_row.saturating_sub(1);
                self.clamp_cursor();
            }
            EditorKey::Down => {
                self.cursor_row += 1;
                self.clamp_cursor();
            }
            _ => {}
        }
        if let Some(c) = ch {
            match c {
                'h' => self.cursor_col = self.cursor_col.saturating_sub(1),
                'j' => {
                    self.cursor_row += 1;
                    self.clamp_cursor();
                }
                'k' => {
                    self.cursor_row = self.cursor_row.saturating_sub(1);
                    self.clamp_cursor();
                }
                'l' => {
                    self.cursor_col += 1;
                    self.clamp_cursor();
                }
                'y' => {
                    if let Some((ar, _)) = self.visual_anchor {
                        let (r0, r1) = (ar.min(self.cursor_row), ar.max(self.cursor_row));
                        self.register = self.lines[r0..=r1].join("\n");
                        self.status_msg = format!("Yanked {} line(s)", r1 - r0 + 1);
                    }
                    self.visual_anchor = None;
                    self.mode = EditorMode::Normal;
                }
                'd' => {
                    if let Some((ar, _)) = self.visual_anchor {
                        self.push_undo();
                        let (r0, r1) = (ar.min(self.cursor_row), ar.max(self.cursor_row));
                        self.register = self.lines[r0..=r1].join("\n");
                        self.lines.drain(r0..=r1);
                        if self.lines.is_empty() {
                            self.lines.push(String::new());
                        }
                        self.cursor_row = r0.min(self.lines.len() - 1);
                        self.dirty = true;
                        self.clamp_cursor();
                    }
                    self.visual_anchor = None;
                    self.mode = EditorMode::Normal;
                }
                _ => {}
            }
        }
    }

    fn handle_command(&mut self, ch: Option<char>, special: EditorKey) -> bool {
        match special {
            EditorKey::Escape => {
                self.command_buf.clear();
                self.mode = EditorMode::Normal;
            }
            EditorKey::Backspace => {
                self.command_buf.pop();
            }
            EditorKey::Enter => {
                let cmd = self.command_buf.trim().to_string();
                self.command_buf.clear();
                self.mode = EditorMode::Normal;
                return self.execute_ex_command(&cmd);
            }
            EditorKey::Char => {
                if let Some(c) = ch {
                    self.command_buf.push(c);
                }
            }
            _ => {}
        }
        false
    }

    fn execute_ex_command(&mut self, cmd: &str) -> bool {
        if cmd == "q" || cmd == "q!" {
            if cmd == "q" && self.dirty {
                self.status_msg = "Unsaved changes! Use :wq or :q!".into();
                return false;
            }
            self.open = false;
            return true;
        }
        if cmd == "w" {
            if let Err(e) = self.save() {
                self.status_msg = e;
            }
            return false;
        }
        if cmd == "wq" || cmd == "x" {
            match self.save() {
                Ok(()) => {
                    self.open = false;
                    return true;
                }
                Err(e) => {
                    self.status_msg = e;
                    return false;
                }
            }
        }
        if let Some(rest) = cmd.strip_prefix("w ") {
            let p = PathBuf::from(rest.trim());
            self.path = Some(p);
            if let Err(e) = self.save() {
                self.status_msg = e;
            }
            return false;
        }
        if let Some(rest) = cmd.strip_prefix("e ") {
            let p = PathBuf::from(rest.trim());
            self.open_file(&p);
            return false;
        }
        if let Ok(line_num) = cmd.parse::<usize>() {
            self.cursor_row = line_num.saturating_sub(1).min(self.lines.len() - 1);
            self.clamp_cursor();
            return false;
        }
        self.status_msg = format!("Unknown command: :{cmd}");
        false
    }

    fn handle_search(&mut self, ch: Option<char>, special: EditorKey) {
        match special {
            EditorKey::Escape => {
                self.mode = EditorMode::Normal;
            }
            EditorKey::Backspace => {
                self.search_buf.pop();
            }
            EditorKey::Enter => {
                self.mode = EditorMode::Normal;
                self.jump_next_search();
            }
            EditorKey::Char => {
                if let Some(c) = ch {
                    self.search_buf.push(c);
                }
            }
            _ => {}
        }
    }

    fn jump_next_search(&mut self) {
        if self.search_buf.is_empty() {
            return;
        }
        let q = self.search_buf.to_lowercase();
        let total = self.lines.len();
        for offset in 1..=total {
            let idx = (self.cursor_row + offset) % total;
            if let Some(col) = self.lines[idx].to_lowercase().find(&q) {
                self.cursor_row = idx;
                self.cursor_col = col;
                self.status_msg = format!("/{} (line {})", self.search_buf, idx + 1);
                return;
            }
        }
        self.status_msg = format!("Pattern not found: {}", self.search_buf);
    }

    fn move_word_forward(&mut self) {
        let chars: Vec<char> = self.lines[self.cursor_row].chars().collect();
        let mut c = self.cursor_col;
        while c < chars.len() && !chars[c].is_whitespace() {
            c += 1;
        }
        while c < chars.len() && chars[c].is_whitespace() {
            c += 1;
        }
        if c >= chars.len() && self.cursor_row + 1 < self.lines.len() {
            self.cursor_row += 1;
            self.cursor_col = 0;
        } else {
            self.cursor_col = c.min(chars.len().saturating_sub(1));
        }
    }

    fn move_word_backward(&mut self) {
        if self.cursor_col == 0 {
            if self.cursor_row > 0 {
                self.cursor_row -= 1;
                self.cursor_col = self.current_line_len().saturating_sub(1);
            }
            return;
        }
        let chars: Vec<char> = self.lines[self.cursor_row].chars().collect();
        let mut c = self.cursor_col.saturating_sub(1);
        while c > 0 && chars[c].is_whitespace() {
            c -= 1;
        }
        while c > 0 && !chars[c - 1].is_whitespace() {
            c -= 1;
        }
        self.cursor_col = c;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKey {
    Char,
    Enter,
    Backspace,
    Tab,
    Escape,
    Left,
    Right,
    Up,
    Down,
}

/// Lightweight syntax highlighter returning `(token, color)` spans for a code line.
pub fn highlight_line(line: &str, ext: &str, theme: &Theme) -> Vec<(String, Rgba)> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//")
        || trimmed.starts_with('#') && matches!(ext, "py" | "sh" | "bash" | "zsh" | "toml" | "yaml" | "yml" | "")
        || trimmed.starts_with("--") && ext == "sql"
    {
        return vec![(line.to_string(), theme.ansi[8])];
    }

    let keywords: &[&str] = &[
        "fn", "let", "mut", "pub", "struct", "enum", "impl", "match", "if", "else", "for", "while",
        "loop", "return", "use", "mod", "crate", "self", "Self", "true", "false", "async", "await",
        "const", "static", "type", "where", "trait", "def", "class", "import", "from", "function",
        "export", "var", "in", "of", "as",
    ];

    let mut spans: Vec<(String, Rgba)> = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            spans.push((s, theme.ansi[2]));
        } else if ch.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_') {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            spans.push((s, theme.ansi[3]));
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let col = if keywords.contains(&word.as_str()) {
                theme.ansi[5]
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                theme.ansi[6]
            } else {
                theme.foreground
            };
            spans.push((word, col));
        } else {
            let mut s = String::new();
            s.push(ch);
            spans.push((s, theme.foreground));
            i += 1;
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vim_insert_undo_and_search() {
        let mut ed = SteezyEditor::new();
        ed.open_scratch();
        ed.handle_key(Some('i'), EditorKey::Char, false);
        for c in "hello steezy".chars() {
            ed.handle_key(Some(c), EditorKey::Char, false);
        }
        ed.handle_key(None, EditorKey::Escape, false);
        assert_eq!(ed.mode, EditorMode::Normal);
        assert_eq!(ed.lines[0], "hello steezy");

        ed.handle_key(Some('u'), EditorKey::Char, false);
        assert_eq!(ed.lines[0], "hello steez");
    }

    #[test]
    fn syntax_highlighter_colors_keywords_and_strings() {
        let theme = Theme::steezy_vice();
        let spans = highlight_line("let x = \"hi\";", "rs", &theme);
        assert!(spans.iter().any(|(s, c)| s == "let" && *c == theme.ansi[5]));
        assert!(spans.iter().any(|(s, c)| s == "\"hi\"" && *c == theme.ansi[2]));
    }
}
