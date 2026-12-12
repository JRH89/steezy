use crate::pane::PaneId;
use hive_protocol::{
    AgentStatus as HiveAgentStatus, SessionId, SessionInfo, SessionState, WorkspaceId,
    WorkspaceInfo,
};
use std::collections::{BTreeMap, HashMap, HashSet};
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

/// How a row in the Hivemind sidebar is coloured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Working,
    NeedsYou,
    Done,
    Failed,
}

/// What an agent is up to, most urgent last (as in Hive).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Activity {
    Idle,
    /// Finished a turn since you last looked at it.
    Done,
    Working,
    /// Waiting for you: a permission prompt or a question.
    Blocked,
}

impl Activity {
    pub fn dot(self) -> (&'static str, Tone) {
        match self {
            Activity::Idle => ("●", Tone::Done),
            Activity::Done => ("✓", Tone::Done),
            Activity::Working => ("◐", Tone::Working),
            Activity::Blocked => ("◆", Tone::NeedsYou),
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Activity::Idle => "idle",
            Activity::Done => "done",
            Activity::Working => "working",
            Activity::Blocked => "needs you",
        }
    }
}

/// A session's activity, if it runs an agent Hive can read.
pub fn activity(info: &SessionInfo, done: &HashSet<SessionId>) -> Option<Activity> {
    if !info.state.is_alive() {
        return None;
    }
    match info.presence.as_ref()?.status {
        HiveAgentStatus::Blocked => Some(Activity::Blocked),
        HiveAgentStatus::Working => Some(Activity::Working),
        HiveAgentStatus::Idle if done.contains(&info.id) => Some(Activity::Done),
        HiveAgentStatus::Idle => Some(Activity::Idle),
        HiveAgentStatus::Unknown => None,
    }
}

/// Hive lists a session under AGENTS unless it is a plain terminal.
pub fn is_agent(info: &SessionInfo) -> bool {
    info.agent != "shell" || info.presence.is_some()
}

/// The session's dot: agent activity when known, else process state.
pub fn session_dot(info: &SessionInfo, done: &HashSet<SessionId>) -> (&'static str, Tone) {
    if let Some(a) = activity(info, done) {
        return a.dot();
    }
    match &info.state {
        SessionState::Starting | SessionState::Running => ("●", Tone::Muted),
        SessionState::Exited { .. } if crate::hive_link::removed_on_exit(info) => {
            ("○", Tone::Muted)
        }
        _ => ("✕", Tone::Failed),
    }
}

/// Name shown for a session: its label, or the agent it was started as.
pub fn session_name(info: &SessionInfo) -> String {
    if info.label.is_empty() {
        info.agent.clone()
    } else {
        info.label.clone()
    }
}

/// Compact git counts for a space, e.g. `~3 ↑2`; empty when clean.
pub fn git_summary(changed: usize, ahead: u32, behind: u32) -> String {
    let mut parts = Vec::new();
    if changed > 0 {
        parts.push(format!("~{changed}"));
    }
    if ahead > 0 {
        parts.push(format!("↑{ahead}"));
    }
    if behind > 0 {
        parts.push(format!("↓{behind}"));
    }
    parts.join(" ")
}

/// One entry under SPACES.
#[derive(Debug, Clone)]
pub struct SpaceRow {
    pub id: WorkspaceId,
    pub name: String,
    pub count: usize,
    pub branch: String,
    pub git: String,
    pub dot: &'static str,
    pub tone: Tone,
    pub chosen: bool,
}

/// Whether a session is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    No,
    Pane,
    Focused,
}

/// One entry under AGENTS.
#[derive(Debug, Clone)]
pub struct AgentRow {
    pub id: SessionId,
    /// The space it's in.
    pub space: WorkspaceId,
    pub title: String,
    pub detail: String,
    pub worktree: bool,
    pub dot: &'static str,
    pub tone: Tone,
    pub number: usize,
    pub shown: Shown,
    pub alive: bool,
}

/// The space whose root contains `path` (the deepest one if nested).
pub fn space_for_path<'a>(
    workspaces: impl IntoIterator<Item = &'a WorkspaceInfo>,
    path: &Path,
) -> Option<WorkspaceId> {
    workspaces
        .into_iter()
        .filter(|w| path.starts_with(&w.root))
        .max_by_key(|w| w.root.len())
        .map(|w| w.id)
}

/// The branch a space shows: its main checkout's, else any session's.
fn space_branch(sessions: &BTreeMap<SessionId, SessionInfo>, w: WorkspaceId) -> String {
    let mut in_space = sessions.values().filter(|s| s.workspace == w);
    in_space
        .clone()
        .find(|s| s.worktree.is_none() && s.branch.is_some())
        .or_else(|| in_space.find(|s| s.branch.is_some()))
        .and_then(|s| s.branch.clone())
        .unwrap_or_default()
}

/// SPACES as Hive lists them: every space with sessions, plus the chosen one.
pub fn build_space_rows(
    workspaces: &BTreeMap<WorkspaceId, WorkspaceInfo>,
    sessions: &BTreeMap<SessionId, SessionInfo>,
    git: &HashMap<WorkspaceId, String>,
    done: &HashSet<SessionId>,
    chosen: Option<WorkspaceId>,
) -> Vec<SpaceRow> {
    workspaces
        .values()
        .filter_map(|w| {
            let ids: Vec<&SessionInfo> = sessions.values().filter(|s| s.workspace == w.id).collect();
            let is_chosen = Some(w.id) == chosen;
            if ids.is_empty() && !is_chosen {
                return None;
            }
            let busiest = ids
                .iter()
                .filter_map(|s| activity(s, done))
                .filter(|a| *a != Activity::Idle)
                .max();
            let (dot, tone) = match busiest {
                Some(a) => a.dot(),
                None if is_chosen => ("●", Tone::Working),
                None => ("·", Tone::Muted),
            };
            Some(SpaceRow {
                id: w.id,
                name: w.name.clone(),
                count: ids.len(),
                branch: space_branch(sessions, w.id),
                git: git.get(&w.id).cloned().unwrap_or_default(),
                dot,
                tone,
                chosen: is_chosen,
            })
        })
        .collect()
}

/// Sorts SPACES and AGENTS into Hive's saved space order (space roots,
/// from Hive's `space-order` file); unlisted spaces follow by id.
pub fn apply_space_order(
    workspaces: &BTreeMap<WorkspaceId, WorkspaceInfo>,
    order: &[String],
    spaces: &mut [SpaceRow],
    agents: &mut [AgentRow],
) {
    let rank = |w: WorkspaceId| {
        workspaces
            .get(&w)
            .and_then(|i| order.iter().position(|r| *r == i.root))
            .unwrap_or(usize::MAX)
    };
    spaces.sort_by_key(|s| (rank(s.id), s.id));
    agents.sort_by_key(|a| (rank(a.space), a.space, a.id));
    for (i, a) in agents.iter_mut().enumerate() {
        a.number = i + 1;
    }
}

/// AGENTS: every space's agents, grouped by space in SPACES order.
pub fn build_agent_rows(
    workspaces: &BTreeMap<WorkspaceId, WorkspaceInfo>,
    sessions: &BTreeMap<SessionId, SessionInfo>,
    done: &HashSet<SessionId>,
    shown: impl Fn(SessionId) -> Shown,
) -> Vec<AgentRow> {
    let mut order: Vec<&SessionInfo> = sessions.values().filter(|s| is_agent(s)).collect();
    order.sort_by_key(|s| (s.workspace, s.id));
    order
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let space = workspaces.get(&s.workspace).map(|w| w.name.clone()).unwrap_or_default();
            let name = session_name(s);
            let spot = s.branch.clone().unwrap_or_else(|| {
                s.cwd.trim_end_matches('/').rsplit('/').next().unwrap_or("/").to_string()
            });
            let mut detail = Vec::new();
            if !space.is_empty() {
                detail.push(name.clone());
            }
            if spot != space {
                detail.push(spot);
            }
            match s.presence.as_ref().filter(|_| s.state.is_alive()) {
                Some(p) if p.label != s.label && name == s.label => detail.push(p.label.clone()),
                Some(_) => {}
                None if s.label != s.agent => detail.push(s.agent.clone()),
                None => {}
            }
            let (dot, tone) = session_dot(s, done);
            AgentRow {
                id: s.id,
                space: s.workspace,
                title: if space.is_empty() { name } else { space },
                detail: detail.join(" · "),
                worktree: s.worktree.is_some(),
                dot,
                tone,
                number: i + 1,
                shown: shown(s.id),
                alive: s.state.is_alive(),
            }
        })
        .collect()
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

    fn info(id: SessionId, ws: WorkspaceId) -> SessionInfo {
        SessionInfo {
            id,
            agent: "shell".into(),
            label: "zsh".into(),
            command: vec!["zsh".into()],
            cwd: "/r".into(),
            state: SessionState::Running,
            size: hive_protocol::TermSize::DEFAULT,
            created_at: 0,
            attached_clients: 0,
            workspace: ws,
            branch: Some("main".into()),
            worktree: None,
            presence: None,
            parent_session: None,
            role: None,
            task_id: None,
        }
    }

    fn claude(mut s: SessionInfo, status: HiveAgentStatus) -> SessionInfo {
        s.agent = "claude".into();
        s.label = "claude".into();
        s.presence = Some(hive_protocol::AgentPresence {
            agent: "claude".into(),
            label: "Claude Code".into(),
            status,
            message: None,
            source: hive_protocol::PresenceSource::Launched,
        });
        s
    }

    fn spaces() -> BTreeMap<WorkspaceId, WorkspaceInfo> {
        let mut ws = BTreeMap::new();
        for (id, root, name) in [(1, "/r", "r"), (2, "/r/sub", "sub"), (3, "/other", "other")] {
            ws.insert(id, WorkspaceInfo { id, name: name.into(), root: root.into(), is_repo: true });
        }
        ws
    }

    #[test]
    fn space_order_follows_hives_file() {
        let ws = spaces();
        let mut sessions = BTreeMap::new();
        for (id, w) in [(1, 1), (2, 3), (3, 2)] {
            sessions.insert(id, claude(info(id, w), HiveAgentStatus::Idle));
        }
        let none = HashSet::new();
        let mut rows = build_space_rows(&ws, &sessions, &HashMap::new(), &none, None);
        let mut agents = build_agent_rows(&ws, &sessions, &none, |_| Shown::No);
        let order = vec!["/other".to_string(), "/r".to_string()];
        apply_space_order(&ws, &order, &mut rows, &mut agents);
        let ids: Vec<WorkspaceId> = rows.iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![3, 1, 2], "listed roots first, the rest by id");
        let a: Vec<(WorkspaceId, usize)> = agents.iter().map(|a| (a.space, a.number)).collect();
        assert_eq!(a, vec![(3, 1), (1, 2), (2, 3)], "agents follow and are renumbered");
    }

    #[test]
    fn hive_tools_are_kept_after_a_clean_exit() {
        let mut s = info(1, 1);
        s.state = SessionState::Exited { code: Some(0), signal: None };
        assert!(crate::hive_link::removed_on_exit(&s));
        for kept in ["checks", "task", "usage", "layout"] {
            s.agent = kept.into();
            assert!(!crate::hive_link::removed_on_exit(&s), "{kept} stays");
        }
    }

    #[test]
    fn relaunch_resumes_the_agent() {
        let ws = spaces();
        let cfg = hive_core::config::Config::default();
        let size = hive_protocol::TermSize::DEFAULT;
        // claude typed into a shell: rerun through that shell, resuming.
        let mut s = claude(info(5, 1), HiveAgentStatus::Idle);
        s.agent = "shell".into();
        s.command = vec!["/bin/bash".into()];
        s.state = SessionState::Lost;
        let req = crate::hive_link::relaunch_request(&s, &cfg, &ws, size);
        assert_eq!(req.command[0], "/bin/bash");
        assert_eq!(req.command[1], "-c");
        assert!(req.command[2].starts_with("exec claude"), "{:?}", req.command);
        assert!(req.command[2].contains("--continue"), "{:?}", req.command);
        assert_eq!(req.workspace, Some(1));
        assert_eq!(req.cwd, "/r");
    }

    #[test]
    fn activity_and_agents_follow_hive_rules() {
        let none = HashSet::new();
        let shell = info(1, 1);
        assert!(!is_agent(&shell));
        assert_eq!(session_dot(&shell, &none).0, "●");
        let busy = claude(info(2, 1), HiveAgentStatus::Working);
        assert!(is_agent(&busy));
        assert_eq!(activity(&busy, &none), Some(Activity::Working));
        let idle = claude(info(3, 1), HiveAgentStatus::Idle);
        assert_eq!(activity(&idle, &none), Some(Activity::Idle));
        assert_eq!(activity(&idle, &HashSet::from([3])), Some(Activity::Done));
        let mut failed = info(4, 1);
        failed.state = SessionState::Exited { code: Some(1), signal: None };
        assert_eq!(session_dot(&failed, &none).1, Tone::Failed);
        assert_eq!(git_summary(3, 2, 0), "~3 ↑2");
        assert_eq!(git_summary(0, 0, 0), "");
    }

    #[test]
    fn spaces_and_agents_like_hive_sidebar() {
        let ws = spaces();
        assert_eq!(space_for_path(ws.values(), Path::new("/r/sub/x")), Some(2));
        assert_eq!(space_for_path(ws.values(), Path::new("/nope")), None);
        let mut sessions = BTreeMap::new();
        sessions.insert(7, claude(info(7, 3), HiveAgentStatus::Blocked));
        sessions.insert(8, info(8, 3));
        let git = HashMap::from([(3, "~4".to_string())]);
        let rows = build_space_rows(&ws, &sessions, &git, &HashSet::new(), Some(1));
        // The chosen space shows even when empty; other empty spaces don't.
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["r", "other"]);
        assert_eq!((rows[1].count, rows[1].dot, rows[1].git.as_str()), (2, "◆", "~4"));
        assert_eq!(rows[1].branch, "main");
        let agents = build_agent_rows(&ws, &sessions, &HashSet::new(), |id| {
            if id == 7 { Shown::Focused } else { Shown::No }
        });
        // Only the agent, titled by its space, with "name · branch" below.
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].title, "other");
        assert_eq!(agents[0].detail, "claude · main · Claude Code");
        assert_eq!(agents[0].shown, Shown::Focused);
    }
}
