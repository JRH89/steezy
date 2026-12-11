#[derive(Debug, Clone)]
pub struct SearchEntry {
    /// Grid line index (0 = bottom screen top, negative = scrollback).
    pub line_idx: i32,
    pub text: String,
}

#[derive(Default)]
pub struct SearchOverlay {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    entries: Vec<SearchEntry>,
}

impl SearchOverlay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open_with(&mut self, entries: Vec<SearchEntry>) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.entries = entries;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.selected = 0;
    }

    pub fn filtered(&self) -> Vec<&SearchEntry> {
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return self.entries.iter().take(50).collect();
        }
        let mut scored: Vec<(usize, &SearchEntry)> = self
            .entries
            .iter()
            .filter_map(|e| fuzzy_score(&q, &e.text).map(|s| (s, e)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().take(50).map(|(_, e)| e).collect()
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.filtered().len().min(10);
        if len == 0 {
            self.selected = 0;
            return;
        }
        self.selected = (self.selected as isize + delta).rem_euclid(len as isize) as usize;
    }

    pub fn selected_entry(&self) -> Option<SearchEntry> {
        self.filtered().get(self.selected).map(|e| (*e).clone())
    }
}

fn fuzzy_score(query: &str, haystack: &str) -> Option<usize> {
    let h = haystack.to_lowercase();
    if h.contains(query) {
        return Some(1000 + query.len() * 10);
    }
    let mut qi = query.chars().peekable();
    let mut score = 0usize;
    let mut streak = 0usize;
    for hc in h.chars() {
        if let Some(&qc) = qi.peek() {
            if hc == qc {
                qi.next();
                streak += 1;
                score += 10 + streak * 5;
            } else {
                streak = 0;
            }
        } else {
            break;
        }
    }
    if qi.peek().is_none() {
        Some(score)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_search_ranks_matching_lines() {
        let mut s = SearchOverlay::new();
        s.open_with(vec![
            SearchEntry {
                line_idx: -10,
                text: "cargo test --release".into(),
            },
            SearchEntry {
                line_idx: -5,
                text: "git status -sb".into(),
            },
        ]);
        s.query = "crgt".into();
        let res = s.filtered();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].line_idx, -10);
    }
}
