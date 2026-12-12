//! Hivemind's link to Hive's daemon (`hived`).
//!
//! In Hivemind mode every new terminal is a `hived` session, exactly as in
//! Hive: agents keep running when steezy closes, `hive attach`, `hive spawn`,
//! `hive msg`, `hive mcp` and the Hive TUI all see the same sessions, and
//! status, spaces, branches and worktrees come from the daemon itself.
//!
//! One long-lived connection carries attaches, output and broadcasts. Session
//! creation uses a short connection of its own, because the daemon's replies
//! to it can't otherwise be told apart from other errors.

use crate::kitty_gfx::KittyGfxScanner;
use crate::pane::PaneId;
use crate::terminal::{AppEvent, EventProxy, OscScanEvent, Osc133Scanner, PtyMsg, TermSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::vte::ansi::Processor;
use hive_core::client::Client;
use hive_core::paths::Paths;
use hive_protocol::{
    ClientMessage, CreateSession, NewWorktree, ServerMessage, SessionId,
    SessionInfo, SessionState, TermSize as HiveSize, WorkspaceId, WorkspaceInfo,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use winit::event_loop::EventLoopProxy;

const CLIENT_NAME: &str = "steezy";

/// Connection state shown in the sidebar header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkStatus {
    Connecting,
    Connected { daemon_version: String },
    Failed(String),
}

/// Messages from the link to the UI thread.
#[derive(Debug, Clone)]
pub enum HiveEvent {
    /// Session or workspace list changed; redraw the sidebar.
    Changed,
    /// The session shown in this pane ended or was removed.
    PaneEnded(PaneId),
    /// The session for this pane could not be started.
    CreateFailed(PaneId),
    /// Something the user should see.
    Notice(String),
    /// The daemon can't be reached; these panes have nothing behind them.
    LinkLost(Vec<PaneId>),
}

/// One steezy pane showing a daemon session.
struct Route {
    pane: PaneId,
    term: Arc<FairMutex<Term<EventProxy>>>,
    listener: EventProxy,
    scrollback: usize,
    processor: Processor,
    osc: Osc133Scanner,
    gfx: KittyGfxScanner,
    /// Size of the steezy pane (what we ask the PTY to be when in control).
    pane_size: TermSize,
    controller: bool,
}

/// What the UI reads every frame.
#[derive(Default)]
pub struct HiveState {
    pub status: Option<LinkStatus>,
    pub sessions: BTreeMap<SessionId, SessionInfo>,
    pub workspaces: BTreeMap<WorkspaceId, WorkspaceInfo>,
    /// Per repository space: changed files and commits ahead/behind (`~3 ↑2`).
    pub git: HashMap<WorkspaceId, String>,
}

#[derive(Default)]
struct Shared {
    view: HiveState,
    routes: HashMap<SessionId, Route>,
    /// Panes whose session is still being created, with input typed meanwhile.
    waiting: HashMap<PaneId, Waiting>,
}

struct Waiting {
    term: Arc<FairMutex<Term<EventProxy>>>,
    listener: EventProxy,
    scrollback: usize,
    pane_size: TermSize,
    input: Vec<u8>,
}

/// What to start in a new session.
#[derive(Debug, Clone)]
pub struct Launch {
    /// Hive agent id (`shell`, `claude`, `codex`, ...).
    pub agent: String,
    pub cwd: Option<std::path::PathBuf>,
    pub worktree: bool,
    pub workspace: Option<WorkspaceId>,
    /// Put the session in a new space of its own (Hive's "+ new").
    pub new_space: bool,
    /// Typed into the session once it starts, e.g. `hive board\r`.
    pub input: Option<String>,
    /// Run this argv instead of the agent's command (Hive's tool panes:
    /// review, checks, tasks, usage, notes, layouts).
    pub run: Option<Vec<String>>,
    /// Session label; `None` uses the agent's or command's name.
    pub label: Option<String>,
    /// A ready request (restoring an ended session); overrides the rest.
    pub request: Option<Box<CreateSession>>,
    /// An ended session this one replaces: removed once this one starts.
    pub replaces: Option<SessionId>,
}

impl Launch {
    pub fn agent(agent: &str) -> Launch {
        Launch {
            agent: agent.to_string(),
            cwd: None,
            worktree: false,
            workspace: None,
            new_space: false,
            input: None,
            run: None,
            label: None,
            request: None,
            replaces: None,
        }
    }

    /// A Hive tool pane: `argv` run as agent `agent` (e.g. "review").
    pub fn tool(agent: &str, argv: Vec<String>, label: String) -> Launch {
        let mut l = Launch::agent(agent);
        l.run = Some(argv);
        l.label = Some(label);
        l
    }
}

/// Agents the Hive TUI keeps after a clean exit, so their output can be read.
const KEPT_AGENTS: [&str; 4] = ["checks", "task", "usage", "layout"];

/// The request that starts an ended session again, like Hive's "Restore":
/// same command, place and label; the agent resumes its conversation where
/// it can (`claude --continue`, `codex resume --last`).
pub fn relaunch_request(
    info: &SessionInfo,
    config: &hive_core::config::Config,
    workspaces: &BTreeMap<WorkspaceId, WorkspaceInfo>,
    size: HiveSize,
) -> CreateSession {
    let mut env: Vec<(String, String)> = std::env::vars().collect();
    if let Some(def) = config.agent(&info.agent) {
        env.retain(|(k, _)| !def.env.contains_key(k));
        env.extend(def.env);
    }
    env.retain(|(k, _)| k != "STEEZY_PANE");
    let running = info
        .presence
        .as_ref()
        .and_then(|p| hive_agents::catalog::by_id(&p.agent));
    let resume = running
        .and_then(|k| hive_agents::catalog::resume_args(k.id))
        .unwrap_or(&[]);
    let mut command = info.command.clone();
    match running {
        Some(k) if k.id == info.agent => {
            if !resume.iter().all(|a| command.contains(&a.to_string())) {
                command.extend(resume.iter().map(|a| a.to_string()));
            }
        }
        Some(k) if is_posix_shell(&info.command) => {
            let mut argv: Vec<String> = match config.agent(k.id) {
                Some(def) => std::iter::once(def.command).chain(def.args).collect(),
                None => vec![k.command.to_string()],
            };
            argv.extend(resume.iter().map(|a| a.to_string()));
            let line: Vec<String> = argv.iter().map(|a| sh_quote(a)).collect();
            command = vec![info.command[0].clone(), "-c".into(), format!("exec {}", line.join(" "))];
        }
        _ => {}
    }
    CreateSession {
        agent: info.agent.clone(),
        label: info.label.clone(),
        command,
        cwd: info.cwd.clone(),
        env,
        size,
        workspace: Some(info.workspace).filter(|w| workspaces.contains_key(w)),
        worktree: None,
        new_space: false,
        parent_session: info.parent_session,
        role: info.role.clone(),
        task_id: info.task_id.clone(),
    }
}

fn is_posix_shell(command: &[String]) -> bool {
    let Some(first) = command.first() else {
        return false;
    };
    let name = std::path::Path::new(first)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let alone = command.len() == 1 || (command.len() == 3 && command[1] == "-c");
    alone && matches!(name, "sh" | "bash" | "zsh" | "dash" | "ksh" | "ash")
}

fn sh_quote(word: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "-_./=:@%+,".contains(c);
    if !word.is_empty() && word.chars().all(safe) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

#[derive(Clone)]
pub struct HiveLink {
    tx: UnboundedSender<Cmd>,
    shared: Arc<Mutex<Shared>>,
}

enum Cmd {
    Send(ClientMessage),
    Create { pane: PaneId, launch: Launch, size: HiveSize },
}

fn hive_size(s: TermSize) -> HiveSize {
    HiveSize {
        rows: s.rows.min(u16::MAX as usize) as u16,
        cols: s.cols.min(u16::MAX as usize) as u16,
    }
    .clamped()
}

fn new_term(size: TermSize, scrollback: usize, listener: EventProxy) -> Term<EventProxy> {
    let cfg = TermConfig {
        scrolling_history: scrollback,
        ..TermConfig::default()
    };
    Term::new(cfg, &size, listener)
}

/// Whether Hive removes a session when it ends: a clean quit (exit 0, or
/// Ctrl+C). A failure stays so its last screen can be read.
pub fn removed_on_exit(info: &SessionInfo) -> bool {
    if KEPT_AGENTS.contains(&info.agent.as_str()) {
        return false;
    }
    match &info.state {
        SessionState::Exited { code, signal } => {
            matches!(code, Some(0 | 130)) || signal.as_deref() == Some("Interrupt")
        }
        _ => false,
    }
}

impl HiveLink {
    /// Connects to `hived` in the background, starting it if needed.
    pub fn start(proxy: EventLoopProxy<AppEvent>) -> HiveLink {
        let (tx, mut rx) = unbounded_channel::<Cmd>();
        let shared = Arc::new(Mutex::new(Shared::default()));
        shared.lock().unwrap().view.status = Some(LinkStatus::Connecting);
        let link = HiveLink {
            tx,
            shared: shared.clone(),
        };

        // Git status of every repository space, like Hive's git_status.
        let git_shared = shared.clone();
        let git_proxy = proxy.clone();
        std::thread::Builder::new()
            .name("steezy-hive-git".into())
            .spawn(move || loop {
                let roots: Vec<(WorkspaceId, String)> = {
                    let s = git_shared.lock().unwrap();
                    if matches!(s.view.status, Some(LinkStatus::Failed(_))) {
                        return;
                    }
                    s.view
                        .workspaces
                        .values()
                        .filter(|w| w.is_repo)
                        .map(|w| (w.id, w.root.clone()))
                        .collect()
                };
                let mut git = HashMap::new();
                for (id, root) in roots {
                    if let Some(c) = hive_workspace::status_counts(std::path::Path::new(&root)) {
                        let text = crate::hivemind::git_summary(c.changed, c.ahead, c.behind);
                        if !text.is_empty() {
                            git.insert(id, text);
                        }
                    }
                }
                let changed = {
                    let mut s = git_shared.lock().unwrap();
                    let changed = s.view.git != git;
                    s.view.git = git;
                    changed
                };
                if changed {
                    let _ = git_proxy.send_event(AppEvent::Hive(HiveEvent::Changed));
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
            })
            .expect("spawn hive git thread");

        let send_tx = link.tx.clone();
        std::thread::Builder::new()
            .name("steezy-hive".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        set_status(&shared, &proxy, LinkStatus::Failed(e.to_string()));
                        lose_all(&shared, &proxy);
                        return;
                    }
                };
                rt.block_on(async move {
                    let paths = Paths::resolve();
                    let client = match Client::connect_or_start(&paths, CLIENT_NAME, true).await {
                        Ok(c) => c,
                        Err(e) => {
                            set_status(&shared, &proxy, LinkStatus::Failed(e.to_string()));
                            lose_all(&shared, &proxy);
                            return;
                        }
                    };
                    set_status(
                        &shared,
                        &proxy,
                        LinkStatus::Connected {
                            daemon_version: client.daemon.version.clone(),
                        },
                    );
                    let (mut reader, mut writer) = client.into_split();

                    // Writer: drains commands. Creates run on their own connection.
                    let w_shared = shared.clone();
                    let w_proxy = proxy.clone();
                    let w_paths = paths.clone();
                    let w_tx = send_tx.clone();
                    let send_tx = send_tx.clone();
                    tokio::spawn(async move {
                        let _ = writer.send(&ClientMessage::ListWorkspaces).await;
                        let _ = writer.send(&ClientMessage::ListSessions).await;
                        while let Some(cmd) = rx.recv().await {
                            match cmd {
                                Cmd::Send(msg) => {
                                    if writer.send(&msg).await.is_err() {
                                        break;
                                    }
                                }
                                Cmd::Create { pane, launch, size } => {
                                    let shared = w_shared.clone();
                                    let proxy = w_proxy.clone();
                                    let paths = w_paths.clone();
                                    let tx = w_tx.clone();
                                    tokio::spawn(async move {
                                        create_session(&paths, &shared, &proxy, &tx, pane, launch, size)
                                            .await;
                                    });
                                }
                            }
                        }
                    });

                    loop {
                        match reader.recv().await {
                            Ok(Some(msg)) => on_message(&shared, &proxy, &send_tx, msg),
                            Ok(None) => {
                                set_status(&shared, &proxy, LinkStatus::Failed("hived closed the connection".into()));
                                break;
                            }
                            Err(e) => {
                                set_status(&shared, &proxy, LinkStatus::Failed(e.to_string()));
                                break;
                            }
                        }
                    }
                    lose_all(&shared, &proxy);
                });
            })
            .expect("spawn hive link thread");
        link
    }

    fn send(&self, msg: ClientMessage) {
        let _ = self.tx.send(Cmd::Send(msg));
    }

    /// Runs `f` with the current sessions, workspaces and status.
    pub fn with_state<R>(&self, f: impl FnOnce(&HiveState) -> R) -> R {
        f(&self.shared.lock().unwrap().view)
    }

    pub fn session_of(&self, pane: PaneId) -> Option<SessionId> {
        let s = self.shared.lock().unwrap();
        s.routes.iter().find(|(_, r)| r.pane == pane).map(|(id, _)| *id)
    }

    pub fn pane_of(&self, session: SessionId) -> Option<PaneId> {
        self.shared.lock().unwrap().routes.get(&session).map(|r| r.pane)
    }

    pub fn is_controller(&self, pane: PaneId) -> bool {
        let s = self.shared.lock().unwrap();
        s.routes.values().any(|r| r.pane == pane && r.controller)
            || s.waiting.contains_key(&pane)
    }

    /// Builds the terminal for a pane that shows a daemon session. Returns
    /// the emulator and the input channel `TerminalPane` writes to.
    fn pane_io(
        &self,
        pane: PaneId,
        size: TermSize,
        scrollback: usize,
        proxy: EventLoopProxy<AppEvent>,
    ) -> (Arc<FairMutex<Term<EventProxy>>>, std::sync::mpsc::Sender<PtyMsg>, EventProxy) {
        let listener = EventProxy {
            pane_id: pane,
            proxy,
        };
        let term = Arc::new(FairMutex::new(new_term(size, scrollback, listener.clone())));
        let (tx, rx) = std::sync::mpsc::channel::<PtyMsg>();
        let link = self.clone();
        std::thread::Builder::new()
            .name(format!("steezy-hive-pane-{}", pane.0))
            .spawn(move || link.forward_pane_input(pane, rx))
            .expect("spawn hive pane thread");
        (term, tx, listener)
    }

    /// Starts a new session for `pane` and attaches to it once it exists.
    pub fn open_new(
        &self,
        pane: PaneId,
        launch: Launch,
        size: TermSize,
        scrollback: usize,
        proxy: EventLoopProxy<AppEvent>,
    ) -> (Arc<FairMutex<Term<EventProxy>>>, std::sync::mpsc::Sender<PtyMsg>) {
        let (term, tx, listener) = self.pane_io(pane, size, scrollback, proxy);
        self.shared.lock().unwrap().waiting.insert(
            pane,
            Waiting {
                term: term.clone(),
                listener,
                scrollback,
                pane_size: size,
                input: launch.input.clone().unwrap_or_default().into_bytes(),
            },
        );
        let _ = self.tx.send(Cmd::Create {
            pane,
            launch,
            size: hive_size(size),
        });
        (term, tx)
    }

    /// Attaches `pane` to an existing session.
    pub fn open_existing(
        &self,
        pane: PaneId,
        session: SessionId,
        size: TermSize,
        scrollback: usize,
        proxy: EventLoopProxy<AppEvent>,
    ) -> (Arc<FairMutex<Term<EventProxy>>>, std::sync::mpsc::Sender<PtyMsg>) {
        let (term, tx, listener) = self.pane_io(pane, size, scrollback, proxy);
        self.shared.lock().unwrap().routes.insert(
            session,
            Route {
                pane,
                term: term.clone(),
                listener,
                scrollback,
                processor: Processor::new(),
                osc: Osc133Scanner::default(),
                gfx: KittyGfxScanner::default(),
                pane_size: size,
                controller: false,
            },
        );
        self.send(ClientMessage::Attach {
            session,
            size: hive_size(size),
            force: false,
        });
        (term, tx)
    }

    /// Takes input control of the session in `pane` from another window.
    pub fn take_control(&self, pane: PaneId) -> bool {
        let Some((session, size)) = ({
            let s = self.shared.lock().unwrap();
            s.routes
                .iter()
                .find(|(_, r)| r.pane == pane)
                .map(|(id, r)| (*id, r.pane_size))
        }) else {
            return false;
        };
        self.send(ClientMessage::Attach {
            session,
            size: hive_size(size),
            force: true,
        });
        true
    }

    /// Terminates and removes a session (its pane closes when it ends).
    pub fn kill(&self, session: SessionId) {
        self.send(ClientMessage::KillSession(session));
    }

    pub fn rename_session(&self, session: SessionId, label: String) {
        self.send(ClientMessage::RenameSession { session, label });
    }

    pub fn rename_space(&self, workspace: WorkspaceId, name: String) {
        self.send(ClientMessage::RenameWorkspace { workspace, name });
    }

    /// Like Hive's "Close space": ends every session in it; with none
    /// left, hived forgets the space.
    pub fn close_space(&self, workspace: WorkspaceId) {
        let ids: Vec<SessionId> = self.with_state(|s| {
            s.sessions
                .values()
                .filter(|i| i.workspace == workspace)
                .map(|i| i.id)
                .collect()
        });
        if ids.is_empty() {
            self.send(ClientMessage::RemoveWorkspace(workspace));
        }
        for id in ids {
            self.kill(id);
        }
    }

    /// Input and resizes from one pane until the pane is dropped; then detaches.
    fn forward_pane_input(&self, pane: PaneId, rx: Receiver<PtyMsg>) {
        while let Ok(msg) = rx.recv() {
            let mut s = self.shared.lock().unwrap();
            let session = s.routes.iter().find(|(_, r)| r.pane == pane).map(|(id, _)| *id);
            match (msg, session) {
                (PtyMsg::Input(bytes), Some(session)) => {
                    drop(s);
                    self.send(ClientMessage::Input {
                        session,
                        data: bytes.into_owned(),
                    });
                }
                (PtyMsg::Input(bytes), None) => {
                    if let Some(w) = s.waiting.get_mut(&pane) {
                        w.input.extend_from_slice(&bytes);
                    }
                }
                (PtyMsg::Resize(ws), session) => {
                    let size = TermSize {
                        cols: ws.num_cols as usize,
                        rows: ws.num_lines as usize,
                        cell_w: ws.cell_width as f32,
                        cell_h: ws.cell_height as f32,
                    };
                    if let Some(w) = s.waiting.get_mut(&pane) {
                        w.pane_size = size;
                        w.term.lock().resize(size);
                    }
                    let mut send = None;
                    if let Some(id) = session {
                        if let Some(r) = s.routes.get_mut(&id) {
                            r.pane_size = size;
                            // A watcher keeps the controller's size; only
                            // Resized/Resync from hived change it.
                            if r.controller {
                                r.term.lock().resize(size);
                                send = Some(id);
                            }
                        }
                    }
                    drop(s);
                    if let Some(session) = send {
                        self.send(ClientMessage::Resize {
                            session,
                            size: hive_size(size),
                        });
                    }
                }
            }
        }
        // The pane closed: detach, leaving the session running in hived.
        let session = {
            let mut s = self.shared.lock().unwrap();
            s.waiting.remove(&pane);
            let id = s.routes.iter().find(|(_, r)| r.pane == pane).map(|(id, _)| *id);
            if let Some(id) = id {
                s.routes.remove(&id);
            }
            id
        };
        if let Some(session) = session {
            self.send(ClientMessage::Detach {
                session: Some(session),
            });
        }
    }
}

fn set_status(shared: &Arc<Mutex<Shared>>, proxy: &EventLoopProxy<AppEvent>, status: LinkStatus) {
    shared.lock().unwrap().view.status = Some(status);
    let _ = proxy.send_event(AppEvent::Hive(HiveEvent::Changed));
}

/// Hands every pane on this link back to the app once the daemon is gone.
fn lose_all(shared: &Arc<Mutex<Shared>>, proxy: &EventLoopProxy<AppEvent>) {
    let panes: Vec<PaneId> = {
        let mut s = shared.lock().unwrap();
        let mut panes: Vec<PaneId> = s.routes.drain().map(|(_, r)| r.pane).collect();
        panes.extend(s.waiting.drain().map(|(p, _)| p));
        panes
    };
    if !panes.is_empty() {
        let _ = proxy.send_event(AppEvent::Hive(HiveEvent::LinkLost(panes)));
    }
}

fn notice(proxy: &EventLoopProxy<AppEvent>, msg: impl Into<String>) {
    let _ = proxy.send_event(AppEvent::Hive(HiveEvent::Notice(msg.into())));
}

async fn create_session(
    paths: &Paths,
    shared: &Arc<Mutex<Shared>>,
    proxy: &EventLoopProxy<AppEvent>,
    tx: &UnboundedSender<Cmd>,
    pane: PaneId,
    launch: Launch,
    size: HiveSize,
) {
    let fail = |msg: String| {
        shared.lock().unwrap().waiting.remove(&pane);
        notice(proxy, format!("Hivemind: {msg}"));
        let _ = proxy.send_event(AppEvent::Hive(HiveEvent::CreateFailed(pane)));
    };
    let config = hive_core::config::Config::load(&paths.config_file).unwrap_or_default();
    let built = if let Some(req) = launch.request.clone() {
        Ok(*req)
    } else if let Some(argv) = launch.run.clone().filter(|a| !a.is_empty()) {
        let def = hive_core::config::AgentDef {
            command: argv[0].clone(),
            args: argv[1..].to_vec(),
            env: Default::default(),
        };
        hive_core::launch::request_for(
            &def,
            &launch.agent,
            launch.label.clone(),
            launch.cwd.clone(),
            &[],
            size,
        )
    } else {
        hive_core::launch::create_request(
            &config,
            &launch.agent,
            launch.label.clone(),
            launch.cwd.clone(),
            &[],
            size,
        )
    };
    let mut req: CreateSession = match built {
        Ok(r) => r,
        Err(e) => return fail(e.to_string()),
    };
    if launch.request.is_none() {
        req.workspace = launch.workspace;
        req.new_space = launch.new_space;
        if launch.worktree {
            // Worktrees need a git repo; elsewhere start in place, like the
            // old shell snippet did.
            let in_repo = std::path::Path::new(&req.cwd);
            if hive_workspace::discover(in_repo).is_some() {
                req.worktree = Some(NewWorktree { branch: None });
            } else {
                notice(proxy, "Hivemind: not a git repo, so no worktree: starting here instead");
            }
        }
    }
    req.env.retain(|(k, _)| k != "STEEZY_PANE");
    let mut client = match Client::connect(paths, CLIENT_NAME).await {
        Ok(c) => c,
        Err(e) => return fail(e.to_string()),
    };
    if let Err(e) = client.send(&ClientMessage::CreateSession(req)).await {
        return fail(e.to_string());
    }
    let info = match client
        .recv_until(|m| match m {
            ServerMessage::SessionCreated(info) => Some(info),
            _ => None,
        })
        .await
    {
        Ok(info) => info,
        Err(e) => return fail(e.to_string()),
    };

    let attach = {
        let mut s = shared.lock().unwrap();
        s.view.sessions.insert(info.id, info.clone());
        match s.waiting.remove(&pane) {
            Some(w) => {
                let size = w.pane_size;
                let input = w.input;
                s.routes.insert(
                    info.id,
                    Route {
                        pane,
                        term: w.term,
                        listener: w.listener,
                        scrollback: w.scrollback,
                        processor: Processor::new(),
                        osc: Osc133Scanner::default(),
                        gfx: KittyGfxScanner::default(),
                        pane_size: size,
                        controller: false,
                    },
                );
                // Queued under the lock: keys typed now (which see the
                // route) can't reach hived before Attach and this input.
                let _ = tx.send(Cmd::Send(ClientMessage::Attach {
                    session: info.id,
                    size: hive_size(size),
                    force: false,
                }));
                if !input.is_empty() {
                    let _ = tx.send(Cmd::Send(ClientMessage::Input {
                        session: info.id,
                        data: input,
                    }));
                }
                true
            }
            // The pane closed before the session came up; leave it in hived.
            None => false,
        }
    };
    let _ = attach;
    if let Some(old) = launch.replaces {
        let _ = tx.send(Cmd::Send(ClientMessage::KillSession(old)));
    }
    let _ = proxy.send_event(AppEvent::Hive(HiveEvent::Changed));
}

/// Resets a route's emulator to `size` and replays `snapshot` into it.
fn replay(route: &mut Route, size: HiveSize, snapshot: &[u8]) {
    let term_size = TermSize {
        cols: size.cols as usize,
        rows: size.rows as usize,
        cell_w: route.pane_size.cell_w,
        cell_h: route.pane_size.cell_h,
    };
    let mut t = route.term.lock();
    *t = new_term(term_size, route.scrollback, route.listener.clone());
    route.processor = Processor::new();
    route.processor.advance(&mut *t, snapshot);
}

fn on_message(
    shared: &Arc<Mutex<Shared>>,
    proxy: &EventLoopProxy<AppEvent>,
    tx: &UnboundedSender<Cmd>,
    msg: ServerMessage,
) {
    let mut s = shared.lock().unwrap();
    match msg {
        ServerMessage::Output { session, data } => {
            if let Some(r) = s.routes.get_mut(&session) {
                let pane = r.pane;
                for ev in r.osc.feed(&data) {
                    let e = match ev {
                        OscScanEvent::Osc133(m, a) => AppEvent::Osc133(pane, m, a),
                        OscScanEvent::Osc999(act) => AppEvent::Osc999(pane, act),
                        OscScanEvent::OscExtra(x) => AppEvent::OscExtra(pane, x),
                    };
                    let _ = proxy.send_event(e);
                }
                for ev in r.gfx.feed(&data) {
                    let _ = proxy.send_event(AppEvent::KittyGfx(pane, ev));
                }
                {
                    let mut t = r.term.lock();
                    r.processor.advance(&mut *t, &data);
                }
                let _ = proxy.send_event(AppEvent::Wakeup(pane));
            }
        }
        ServerMessage::Attached {
            session,
            snapshot,
            controller,
        } => {
            let id = session.id;
            let size = session.size;
            s.view.sessions.insert(id, session);
            let mut resize = None;
            if let Some(r) = s.routes.get_mut(&id) {
                r.controller = controller;
                replay(r, size, &snapshot);
                if controller {
                    let want = hive_size(r.pane_size);
                    r.term.lock().resize(r.pane_size);
                    if want != size {
                        resize = Some(want);
                    }
                }
                let _ = proxy.send_event(AppEvent::Wakeup(r.pane));
            }
            drop(s);
            if !controller {
                notice(proxy, "Hivemind: watching — another window has control (Ctrl+Shift+A takes it)");
            }
            if let Some(size) = resize {
                let _ = tx.send(Cmd::Send(ClientMessage::Resize { session: id, size }));
            }
            let _ = proxy.send_event(AppEvent::Hive(HiveEvent::Changed));
            return;
        }
        ServerMessage::Resync {
            session,
            size,
            snapshot,
        } => {
            if let Some(r) = s.routes.get_mut(&session) {
                replay(r, size, &snapshot);
                if r.controller {
                    r.term.lock().resize(r.pane_size);
                }
                let _ = proxy.send_event(AppEvent::Wakeup(r.pane));
            }
        }
        ServerMessage::Resized { session, size } => {
            if let Some(r) = s.routes.get_mut(&session) {
                if !r.controller {
                    let ts = TermSize {
                        cols: size.cols as usize,
                        rows: size.rows as usize,
                        cell_w: r.pane_size.cell_w,
                        cell_h: r.pane_size.cell_h,
                    };
                    r.term.lock().resize(ts);
                    let _ = proxy.send_event(AppEvent::Wakeup(r.pane));
                }
            }
        }
        ServerMessage::ControlLost { session } => {
            if let Some(r) = s.routes.get_mut(&session) {
                r.controller = false;
                drop(s);
                notice(proxy, "Hivemind: another window took control (Ctrl+Shift+A takes it back)");
                return;
            }
        }
        ServerMessage::ControlReleased { session } => {
            if s.routes.contains_key(&session) {
                drop(s);
                notice(proxy, "Hivemind: control is free — Ctrl+Shift+A to type here");
                return;
            }
        }
        ServerMessage::SessionList(list) => {
            s.view.sessions = list.into_iter().map(|i| (i.id, i)).collect();
        }
        ServerMessage::SessionCreated(info) | ServerMessage::SessionUpdated(info) => {
            let ended = !info.state.is_alive()
                && s.view
                    .sessions
                    .get(&info.id)
                    .is_none_or(|old| old.state.is_alive());
            let id = info.id;
            let remove = removed_on_exit(&info);
            s.view.sessions.insert(id, info);
            if ended {
                if let Some(r) = s.routes.remove(&id) {
                    let _ = proxy.send_event(AppEvent::Hive(HiveEvent::PaneEnded(r.pane)));
                    // Like Hive: a session you quit leaves the list; a failure stays.
                    if remove {
                        let _ = tx.send(Cmd::Send(ClientMessage::KillSession(id)));
                    }
                }
            }
        }
        ServerMessage::SessionRemoved(id) => {
            s.view.sessions.remove(&id);
            if let Some(r) = s.routes.remove(&id) {
                let _ = proxy.send_event(AppEvent::Hive(HiveEvent::PaneEnded(r.pane)));
            }
        }
        ServerMessage::WorkspaceList(list) => {
            s.view.workspaces = list.into_iter().map(|w| (w.id, w)).collect();
        }
        ServerMessage::WorkspaceCreated(w) | ServerMessage::WorkspaceUpdated(w) => {
            s.view.workspaces.insert(w.id, w);
        }
        ServerMessage::WorkspaceRemoved(id) => {
            s.view.workspaces.remove(&id);
        }
        ServerMessage::Error { message } => {
            drop(s);
            notice(proxy, format!("hived: {message}"));
            return;
        }
        ServerMessage::ShuttingDown => {
            s.view.status = Some(LinkStatus::Failed("hived is shutting down".into()));
        }
        _ => {}
    }
    drop(s);
    let _ = proxy.send_event(AppEvent::Hive(HiveEvent::Changed));
}
