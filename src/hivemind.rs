use crate::pane::PaneId;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentKind {
    Claude,
    Codex,
    Gemini,
    OpenCode,
    Shell,
}

impl AgentKind {
    pub fn label(self) -> &'static str {
        match self {
            AgentKind::Claude => "claude",
            AgentKind::Codex => "codex",
            AgentKind::Gemini => "gemini",
            AgentKind::OpenCode => "opencode",
            AgentKind::Shell => "shell",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentStatus {
    Shell,
    Working,
    NeedsInput,
    Done,
}

impl AgentStatus {
    pub fn glyph(self) -> &'static str {
        match self {
            AgentStatus::Shell => "○",
            AgentStatus::Working => "◐",
            AgentStatus::NeedsInput => "◆",
            AgentStatus::Done => "●",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AgentStatus::Shell => "idle",
            AgentStatus::Working => "working",
            AgentStatus::NeedsInput => "needs input",
            AgentStatus::Done => "done",
        }
    }
}

#[derive(Debug, Clone)]
pub struct HivemindAgentEntry {
    pub tab_idx: usize,
    pub pane_id: PaneId,
    pub kind: AgentKind,
    pub status: AgentStatus,
    pub title: String,
    pub focused: bool,
}

#[derive(Debug, Clone)]
pub struct HiveTaskSummary {
    pub title: String,
    pub done: bool,
}

/// Inspect recent pane lines + title to infer which AI coding agent is running and its live status.
pub fn detect_agent_state(recent_lines: &[String], title: &str) -> (AgentKind, AgentStatus) {
    let joined = recent_lines.join("\n");
    let lower = joined.to_lowercase();
    let title_lower = title.to_lowercase();

    let kind = if title_lower.contains("claude") || lower.contains("claude code") || lower.contains("anthropic") {
        AgentKind::Claude
    } else if title_lower.contains("codex") || lower.contains("openai codex") {
        AgentKind::Codex
    } else if title_lower.contains("gemini") || lower.contains("gemini cli") || lower.contains("gemini-cli") {
        AgentKind::Gemini
    } else if title_lower.contains("opencode") || lower.contains("opencode") {
        AgentKind::OpenCode
    } else {
        AgentKind::Shell
    };

    // Check bottom lines for interactive approval / input prompts
    let tail = recent_lines
        .iter()
        .take(6)
        .map(|s| s.to_lowercase())
        .collect::<Vec<_>>()
        .join("\n");

    let needs_input = tail.contains("[y/n]")
        || tail.contains("(y/n)")
        || tail.contains("allow ")
        || tail.contains("approve")
        || tail.contains("press enter")
        || tail.contains("do you want to")
        || tail.contains("waiting for input");

    if needs_input {
        return (kind, AgentStatus::NeedsInput);
    }

    let spinner_chars = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    let is_working = joined.chars().any(|c| spinner_chars.contains(&c))
        || tail.contains("thinking")
        || tail.contains("running ")
        || tail.contains("searching")
        || tail.contains("editing ")
        || tail.contains("generating");

    if is_working {
        return (kind, AgentStatus::Working);
    }

    if kind != AgentKind::Shell {
        return (kind, AgentStatus::Done);
    }

    (AgentKind::Shell, AgentStatus::Shell)
}

/// Read `.hive/tasks/*.md` from `dir` if present (compatible with the `hive` repo task board).
pub fn load_hive_tasks(dir: &Path) -> Vec<HiveTaskSummary> {
    let tasks_dir = dir.join(".hive").join("tasks");
    let Ok(entries) = std::fs::read_dir(&tasks_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("md") {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                let title = raw
                    .lines()
                    .find(|l| l.starts_with("# ") || l.starts_with("title:"))
                    .map(|l| l.trim_start_matches("# ").trim_start_matches("title:").trim().to_string())
                    .unwrap_or_else(|| {
                        path.file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("task")
                            .to_string()
                    });
                let done = raw.to_lowercase().contains("status: done")
                    || raw.to_lowercase().contains("status: completed");
                out.push(HiveTaskSummary { title, done });
            }
        }
    }
    out.truncate(8);
    out
}

/// Shell command that creates an isolated git worktree (if inside a git repo) and launches `agent`.
pub fn build_worktree_agent_cmd(agent: &str, wt_id: u64) -> String {
    format!(
        "if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then \
           __wt=\"../.steezy-wt-{wt_id}\"; \
           git worktree add -b \"steezy/{agent}-{wt_id}\" \"$__wt\" >/dev/null 2>&1 && cd \"$__wt\" && echo \"⬡ hivemind: worktree $__wt\"; \
         fi; \
         {agent}\r"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_claude_needs_input_and_working() {
        let lines = vec!["Allow tool bash? [Y/n]".to_string()];
        let (kind, status) = detect_agent_state(&lines, "claude");
        assert_eq!(kind, AgentKind::Claude);
        assert_eq!(status, AgentStatus::NeedsInput);

        let lines2 = vec!["⠋ Thinking about architecture...".to_string()];
        let (kind2, status2) = detect_agent_state(&lines2, "codex");
        assert_eq!(kind2, AgentKind::Codex);
        assert_eq!(status2, AgentStatus::Working);
    }

    #[test]
    fn worktree_cmd_contains_agent_and_branch() {
        let cmd = build_worktree_agent_cmd("claude", 42);
        assert!(cmd.contains("git worktree add"));
        assert!(cmd.contains("steezy/claude-42"));
        assert!(cmd.ends_with("claude\r"));
    }
}
