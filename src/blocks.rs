use std::time::Instant;

/// Lifecycle state of a tracked command block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockStatus {
    /// Prompt is active, user is typing a command.
    Prompting,
    /// Command is currently executing.
    Running,
    /// Command finished with an exit code.
    Finished(i32),
}

/// A structured command + output block in a pane's history.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CommandBlock {
    pub id: u64,
    /// Absolute line index (from bottom/top depending on grid; we track monotonic line numbers or visible offsets).
    pub prompt_line: i32,
    pub command_start_line: i32,
    pub output_start_line: Option<i32>,
    pub end_line: Option<i32>,
    pub command_text: String,
    pub status: BlockStatus,
    pub started_at: Instant,
    pub finished_at: Option<Instant>,
    pub collapsed: bool,
}

#[allow(dead_code)]
impl CommandBlock {
    pub fn duration_ms(&self) -> Option<u128> {
        self.finished_at
            .map(|end| end.saturating_duration_since(self.started_at).as_millis())
    }
}

/// Tracks command blocks per pane using OSC 133 shell integration
/// (`A` = prompt start, `B` = command start, `C` = output start, `D;code` = command finished)
/// as well as a lightweight Enter-key heuristic fallback when OSC 133 isn't configured.
#[derive(Debug, Default)]
pub struct BlockTracker {
    next_id: u64,
    blocks: Vec<CommandBlock>,
    uses_osc133: bool,
}

#[allow(dead_code)]
impl BlockTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn blocks(&self) -> &[CommandBlock] {
        &self.blocks
    }

    pub fn prev_block_line(&self, before_line: i32) -> Option<i32> {
        self.blocks
            .iter()
            .rev()
            .map(|b| b.prompt_line)
            .find(|&l| l < before_line)
    }

    pub fn next_block_line(&self, after_line: i32) -> Option<i32> {
        self.blocks
            .iter()
            .map(|b| b.prompt_line)
            .find(|&l| l > after_line)
    }

    pub fn last_finished_status(&self) -> Option<i32> {
        self.blocks.iter().rev().find_map(|b| match b.status {
            BlockStatus::Finished(code) => Some(code),
            _ => None,
        })
    }

    /// Handle an OSC 133 event. Returns `Some(exit_code)` when a command finishes.
    pub fn on_osc133(&mut self, marker: char, arg: Option<&str>, line: i32) -> Option<i32> {
        self.uses_osc133 = true;
        match marker {
            'A' => {
                self.finish_dangling(line, 0);
                self.next_id += 1;
                self.blocks.push(CommandBlock {
                    id: self.next_id,
                    prompt_line: line,
                    command_start_line: line,
                    output_start_line: None,
                    end_line: None,
                    command_text: String::new(),
                    status: BlockStatus::Prompting,
                    started_at: Instant::now(),
                    finished_at: None,
                    collapsed: false,
                });
                None
            }
            'B' => {
                if let Some(last) = self.blocks.last_mut() {
                    last.command_start_line = line;
                }
                None
            }
            'C' => {
                if let Some(last) = self.blocks.last_mut() {
                    last.output_start_line = Some(line);
                    last.status = BlockStatus::Running;
                    last.started_at = Instant::now();
                }
                None
            }
            'D' => {
                let code = arg
                    .and_then(|s| s.split(';').next())
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                if let Some(last) = self.blocks.last_mut() {
                    last.end_line = Some(line);
                    last.status = BlockStatus::Finished(code);
                    last.finished_at = Some(Instant::now());
                    return Some(code);
                }
                None
            }
            _ => None,
        }
    }

    /// Fallback heuristic when the shell hasn't emitted OSC 133:
    /// Pressing Enter starts a running block at the current line if none is active.
    pub fn on_enter_fallback(&mut self, line: i32, command_line_text: String) {
        if self.uses_osc133 {
            return;
        }
        self.finish_dangling(line, 0);
        self.next_id += 1;
        self.blocks.push(CommandBlock {
            id: self.next_id,
            prompt_line: line,
            command_start_line: line,
            output_start_line: Some(line + 1),
            end_line: None,
            command_text: command_line_text,
            status: BlockStatus::Running,
            started_at: Instant::now(),
            finished_at: None,
            collapsed: false,
        });
    }

    fn finish_dangling(&mut self, line: i32, default_code: i32) {
        if let Some(last) = self.blocks.last_mut() {
            if matches!(last.status, BlockStatus::Running | BlockStatus::Prompting) {
                last.end_line = Some((line - 1).max(last.command_start_line));
                last.status = BlockStatus::Finished(default_code);
                last.finished_at = Some(Instant::now());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc133_lifecycle_tracks_exit_code() {
        let mut tracker = BlockTracker::new();
        assert_eq!(tracker.on_osc133('A', None, 0), None);
        assert_eq!(tracker.on_osc133('B', None, 0), None);
        assert_eq!(tracker.on_osc133('C', None, 1), None);
        assert_eq!(tracker.blocks().len(), 1);
        assert_eq!(tracker.blocks()[0].status, BlockStatus::Running);

        let code = tracker.on_osc133('D', Some("127"), 5);
        assert_eq!(code, Some(127));
        assert_eq!(tracker.blocks()[0].status, BlockStatus::Finished(127));
        assert_eq!(tracker.last_finished_status(), Some(127));
    }

    #[test]
    fn fallback_ignored_once_osc133_is_active() {
        let mut tracker = BlockTracker::new();
        tracker.on_osc133('A', None, 0);
        tracker.on_enter_fallback(0, "ls".into());
        assert_eq!(tracker.blocks().len(), 1);
        assert_eq!(tracker.blocks()[0].status, BlockStatus::Prompting);
    }

    #[test]
    fn block_jump_finds_prev_and_next() {
        let mut tracker = BlockTracker::new();
        tracker.on_enter_fallback(-20, "echo 1".into());
        tracker.on_enter_fallback(-10, "echo 2".into());
        tracker.on_enter_fallback(0, "echo 3".into());
        assert_eq!(tracker.prev_block_line(0), Some(-10));
        assert_eq!(tracker.prev_block_line(-10), Some(-20));
        assert_eq!(tracker.next_block_line(-20), Some(-10));
    }
}
