use crate::arcade::ArcadeTracker;
use crate::browser::SteezyBrowser;
use crate::cmd_fx::match_command_fx;
use crate::config::{Config, ShaderPreset, Theme};
use crate::editor::{EditorKey, SteezyEditor};
use crate::hive_link::{HiveEvent, HiveLink, Launch, LinkStatus};
use crate::hivemind::{
    activity, build_agent_rows, build_space_rows, detect_agent_state, space_for_path,
    HivemindAgentEntry, Shown,
};
use crate::kitty_gfx::ImagePlacement;
use crate::media::{Osc999Action, VideoPlayer, VIDEO_IMAGE_ID};
use crate::web_view::WebView;
use crate::palette::{CommandPalette, PaletteAction};
use crate::pane::{find_neighbor_pane, FocusDir, PaneId, Rect, SplitDir, Tab};
use crate::renderer::{
    HivemindView, MenuView, OverviewCard, SidebarHit, SplashView, PaneRenderInput, PhysicsCursor, PostUniforms, Renderer, TabBarItem,
    HEADER_H, TAB_BAR_H,
};
use crate::search::SearchOverlay;
use crate::smart_install::{
    build_auto_install_hook_snippet, build_smart_install_command, SmartInstallOverlay,
};
use crate::terminal::{
    AppEvent, OscExtraEvent, PaneSnapshot, ProgressState, TermSize as PaneTermSize, TerminalPane,
};
use alacritty_terminal::term::TermMode;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Instant, SystemTime};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

/// What a right-click menu item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    CloseTab(u64),
    CloseOtherTabs(u64),
    RenameTab(u64),
    SplitWith(SplitDir),
    MoveSpace(u64, isize),
    NewTab,
    SplitRight,
    SplitDown,
    OpenSession(u64),
    OpenSpace(u64),
    NewTerminalIn(u64),
    RenameSpace(u64),
    CloseSpace(u64),
    RenameSession(u64),
    SplitSession(u64, SplitDir),
    TerminateAsk(u64),
}

struct ContextMenu {
    x: f32,
    y: f32,
    items: Vec<(&'static str, MenuAction)>,
}

pub struct App {
    proxy: EventLoopProxy<AppEvent>,
    config: Config,
    theme: Theme,
    working_dir: Option<PathBuf>,
    initial_cmd: Option<Vec<String>>,
    app_id: Option<String>,
    attach_session: Option<String>,
    // `renderer` must drop before `window` so `wgpu::Surface` is destroyed before the Wayland window.
    renderer: Option<Renderer>,
    window: Option<Arc<Window>>,

    panes: HashMap<PaneId, TerminalPane>,
    tabs: Vec<Tab>,
    active_tab: usize,
    next_pane_id: u64,
    next_tab_id: u64,

    palette: CommandPalette,
    search: SearchOverlay,
    smart_install: SmartInstallOverlay,
    editor: SteezyEditor,
    browser: SteezyBrowser,
    video_players: HashMap<PaneId, VideoPlayer>,
    web_views: HashMap<PaneId, (WebView, u64)>,
    initial_play: Option<String>,
    standalone_editor: bool,
    overview_open: bool,
    hivemind_open: bool,
    /// Tab the browser belongs to; it only shows on that tab.
    browser_tab: Option<u64>,
    /// Browser hidden because you switched away from its tab.
    browser_parked: bool,
    /// Your theme while Hivemind shows Hive's look; restored when Hivemind closes.
    theme_before_hive: Option<Theme>,
    context_menu: Option<ContextMenu>,
    /// When the "welcome to the hivemind" splash appeared.
    hive_splash: Option<Instant>,
    /// Connection to Hive's daemon; started the first time Hivemind opens.
    hive: Option<HiveLink>,
    /// The space Hivemind shows; the tab bar lists its tabs (Hive's model).
    shown_space: Option<u64>,
    /// Agents that finished a turn while you weren't looking (Hive's ✓).
    hive_done: std::collections::HashSet<u64>,
    /// First row shown in the sidebar's SPACES / AGENTS lists.
    hive_space_scroll: usize,
    /// Agent sessions whose tabs you closed: they don't reopen by themselves.
    closed_sessions: std::collections::HashSet<u64>,
    hive_agent_scroll: usize,
    hive_last_status: HashMap<u64, hive_protocol::AgentStatus>,
    /// What each entry of an open palette pick list stands for.
    pick: Vec<Pick>,
    /// Hive's space order (space roots), shared with Hive's `space-order`.
    space_order: Vec<String>,
    /// The active tab's space last frame, so a `cd` can carry the view.
    last_tab_space: Option<(u64, Option<u64>)>,
    /// The focused Hive session last frame (for the shared-folder warning).
    last_focus_session: Option<u64>,
    /// Tab indices in tab-bar order, as last drawn.
    shown_tabs: Vec<usize>,
    broadcast_input: bool,
    dragging_divider: Option<(Vec<bool>, SplitDir, Rect)>,
    modifiers: ModifiersState,
    cursor_pos_px: (f64, f64),
    mouse_selecting: bool,
    /// Button held down while an app has mouse reporting on (for drags).
    mouse_report_btn: Option<u8>,
    last_mouse_cell: Option<(usize, usize)>,

    // Animation & reactive shader state
    start_time: Instant,
    last_frame: Instant,
    last_activity: Instant,
    last_config_check: Instant,
    config_mtime: Option<SystemTime>,
    /// Last seen change of Omarchy's colors.toml, for the Omarchy theme.
    omarchy_mtime: Option<SystemTime>,
    cursor_phys: PhysicsCursor,
    arcade: ArcadeTracker,
    manual_screensaver: bool,
    shitshow_mode: bool,
    last_shitshow_swap: Instant,
    fx_kind: f32,
    fx_pulse: f32,
    typed_line: String,
    keystroke_pulse: f32,
    error_pulse: f32,
    success_pulse: f32,
    toast: Option<(String, Instant)>,
}

impl App {
    pub fn new(
        proxy: EventLoopProxy<AppEvent>,
        config: Config,
        working_dir: Option<PathBuf>,
        initial_cmd: Option<Vec<String>>,
        app_id: Option<String>,
        attach_session: Option<String>,
        edit_file: Option<PathBuf>,
        edit_scratch: bool,
        browse_url: Option<String>,
        play_video: Option<String>,
    ) -> Self {
        let theme = config.active_theme();
        let hive_theme = config.hive_theme();
        let now = Instant::now();
        let mut editor = SteezyEditor::new();
        let standalone_editor = edit_file.is_some() || edit_scratch;
        if let Some(ref path) = edit_file {
            editor.open_file(path);
        } else if edit_scratch {
            editor.open_scratch();
        }
        let hivemind_at_start = config.hivemind
            && initial_cmd.is_none()
            && attach_session.is_none()
            && !standalone_editor;
        let hive_at_start = hivemind_at_start.then(|| HiveLink::start(proxy.clone()));
        let mut browser = SteezyBrowser::new();
        if let Some(ref url) = browse_url {
            browser.navigate(url, proxy.clone());
        }
        Self {
            proxy,
            config,
            theme: if hivemind_at_start { hive_theme } else { theme.clone() },
            working_dir,
            initial_cmd,
            app_id,
            attach_session,
            window: None,
            renderer: None,
            panes: HashMap::new(),
            tabs: vec![Tab::new(1, PaneId(1))],
            active_tab: 0,
            next_pane_id: 2,
            next_tab_id: 2,
            palette: CommandPalette::new(),
            search: SearchOverlay::new(),
            smart_install: SmartInstallOverlay::new(),
            editor,
            browser,
            video_players: HashMap::new(),
            web_views: HashMap::new(),
            initial_play: play_video,
            standalone_editor,
            overview_open: false,
            hivemind_open: hivemind_at_start,
            browser_tab: None,
            browser_parked: false,
            theme_before_hive: hivemind_at_start.then(|| theme.clone()),
            context_menu: None,
            hive_splash: None,
            hive: hive_at_start,
            shown_space: None,
            hive_done: std::collections::HashSet::new(),
            hive_space_scroll: 0,
            closed_sessions: load_closed_sessions(),
            hive_agent_scroll: 0,
            hive_last_status: HashMap::new(),
            pick: Vec::new(),
            space_order: load_space_order(),
            last_tab_space: None,
            last_focus_session: None,
            shown_tabs: Vec::new(),
            broadcast_input: false,
            dragging_divider: None,
            modifiers: ModifiersState::empty(),
            cursor_pos_px: (0.0, 0.0),
            mouse_selecting: false,
            mouse_report_btn: None,
            last_mouse_cell: None,
            start_time: now,
            last_frame: now,
            last_activity: now,
            last_config_check: now,
            omarchy_mtime: None,
            config_mtime: Config::config_path()
                .and_then(|p| std::fs::metadata(p).ok())
                .and_then(|m| m.modified().ok()),
            cursor_phys: PhysicsCursor::default(),
            arcade: ArcadeTracker::default(),
            manual_screensaver: false,
            shitshow_mode: false,
            last_shitshow_swap: now,
            fx_kind: 0.0,
            fx_pulse: 0.0,
            typed_line: String::new(),
            keystroke_pulse: 0.0,
            error_pulse: 0.0,
            success_pulse: 0.0,
            toast: None,
        }
    }

    fn toggle_pane_zoom(&mut self) {
        let tab = &mut self.tabs[self.active_tab];
        if tab.zoomed_pane.is_some() {
            tab.zoomed_pane = None;
            self.relayout_active_tab();
            self.show_toast("Pane Zoom: OFF");
        } else {
            tab.zoomed_pane = Some(tab.focused_pane);
            self.relayout_active_tab();
            self.show_toast("Pane Zoom: MAXIMIZED");
        }
    }

    fn toggle_broadcast(&mut self) {
        self.broadcast_input = !self.broadcast_input;
        self.show_toast(if self.broadcast_input {
            "BROADCAST INPUT: ALL PANES"
        } else {
            "Broadcast Input: OFF"
        });
    }

    fn focus_direction(&mut self, dir: FocusDir) {
        let area = self.content_area();
        let tab = &mut self.tabs[self.active_tab];
        if tab.zoomed_pane.is_some() {
            return;
        }
        let layouts = tab.layouts(area, 4.0);
        if let Some(next_id) = find_neighbor_pane(&layouts, tab.focused_pane, dir) {
            tab.focused_pane = next_id;
            self.request_redraw();
        }
    }

    fn apply_layout_dev3(&mut self) {
        self.tabs[self.active_tab].zoomed_pane = None;
        self.split_focused(SplitDir::Horizontal);
        self.split_focused(SplitDir::Vertical);
        self.show_toast("Layout: 3-Pane Dev");
    }

    fn apply_layout_quad(&mut self) {
        self.tabs[self.active_tab].zoomed_pane = None;
        let first = self.focused_pane();
        self.split_focused(SplitDir::Horizontal);
        let right = self.focused_pane();
        self.tabs[self.active_tab].focused_pane = first;
        self.split_focused(SplitDir::Vertical);
        self.tabs[self.active_tab].focused_pane = right;
        self.split_focused(SplitDir::Vertical);
        self.tabs[self.active_tab].focused_pane = first;
        self.show_toast("Layout: 2x2 Quad Grid");
    }

    /// Switch to Hive's look once; you can still pick another theme inside Hivemind.
    fn enter_hive_theme(&mut self) {
        if self.theme_before_hive.is_none() {
            let prev = std::mem::replace(&mut self.theme, self.config.hive_theme());
            self.theme_before_hive = Some(prev);
        }
    }

    /// A theme you chose. Inside Hivemind it becomes Hivemind's theme
    /// (closing Hivemind goes back to your usual one).
    fn pick_theme(&mut self, name: &str) {
        self.theme = Theme::by_name(name);
        if self.hivemind_open {
            self.config.hivemind_theme = Some(name.to_string());
        } else {
            self.config.theme = name.to_string();
        }
        self.config.save();
    }

    /// Shaders with a theme of their own bring it along when chosen.
    fn shader_changed(&mut self) {
        let paired = match self.config.shader {
            ShaderPreset::Prism => Some("Prism"),
            ShaderPreset::Starliner => Some("Starliner"),
            _ => None,
        };
        if let Some(name) = paired.filter(|n| self.theme.name != *n) {
            self.pick_theme(name);
        }
    }

    /// Apply a theme loaded from config/Omarchy without knocking Hivemind's look off.
    fn apply_base_theme(&mut self, t: Theme) {
        if self.hivemind_open && self.theme_before_hive.is_some() {
            self.theme_before_hive = Some(t);
        } else {
            self.theme = t;
        }
    }

    fn toggle_hivemind(&mut self) {
        self.hivemind_open = !self.hivemind_open;
        if self.hivemind_open {
            self.ensure_hive();
            self.enter_hive_theme();
            self.hive_splash = None;
            self.success_pulse = 1.0;
            self.fx_pulse = 1.0;
        } else {
            self.hive_splash = None;
            if let Some(t) = self.theme_before_hive.take() {
                self.theme = t;
            }
        }
        self.config.hivemind = self.hivemind_open;
        self.config.save();
        self.relayout_active_tab();
        if !self.hivemind_open {
            self.show_toast("Hivemind OFF: new terminals are local (hived sessions keep running)");
        } else {
            self.request_redraw();
        }
    }

    /// Starts (or restarts, after a failure) the link to Hive's daemon.
    fn ensure_hive(&mut self) -> HiveLink {
        let failed = self.hive.as_ref().is_none_or(|h| {
            h.with_state(|s| matches!(s.status, Some(LinkStatus::Failed(_))))
        });
        if failed {
            self.hive = Some(HiveLink::start(self.proxy.clone()));
        }
        self.hive.clone().expect("hive link started")
    }

    /// Hivemind is on and its daemon is (or may soon be) reachable.
    fn hive_usable(&self) -> bool {
        self.hivemind_open
            && self.hive.as_ref().is_some_and(|h| {
                h.with_state(|s| !matches!(s.status, Some(LinkStatus::Failed(_))))
            })
    }

    /// The daemon session shown in `pane`, if it is a Hive pane.
    fn hive_session_of(&self, pane: PaneId) -> Option<u64> {
        self.hive.as_ref().and_then(|h| h.session_of(pane))
    }

    fn focused_cwd(&self) -> Option<PathBuf> {
        let id = self.focused_pane();
        if let (Some(h), Some(sid)) = (self.hive.as_ref(), self.hive_session_of(id)) {
            if let Some(cwd) = h.with_state(|s| s.sessions.get(&sid).map(|i| i.cwd.clone())) {
                return Some(PathBuf::from(cwd));
            }
        }
        self.panes
            .get(&id)
            .and_then(|p| p.cwd.clone())
            .map(PathBuf::from)
            .or_else(|| self.working_dir.clone())
            .or_else(|| std::env::current_dir().ok())
    }

    /// The Hive space of the focused pane: its session's, else the one its
    /// directory is in.
    fn current_space(&self) -> Option<u64> {
        let h = self.hive.as_ref()?;
        if let Some(sid) = self.hive_session_of(self.focused_pane()) {
            if let Some(ws) = h.with_state(|s| s.sessions.get(&sid).map(|i| i.workspace)) {
                return Some(ws);
            }
        }
        let cwd = self.focused_cwd()?;
        h.with_state(|s| space_for_path(s.workspaces.values(), &cwd))
    }

    fn pane_size(&self, cols: usize, rows: usize) -> PaneTermSize {
        let (cell_w, cell_h) = self
            .renderer
            .as_ref()
            .map(|r| (r.cell_w, r.cell_h))
            .unwrap_or((9.0, 18.0));
        PaneTermSize {
            cols: cols.max(4),
            rows: rows.max(2),
            cell_w,
            cell_h,
        }
    }

    /// The pane for a new tab or split: a `hived` session when `launch` is
    /// given or Hivemind is on, a local PTY otherwise.
    fn make_pane(
        &mut self,
        id: PaneId,
        cols: usize,
        rows: usize,
        launch: Option<Launch>,
    ) -> Result<TerminalPane, std::io::Error> {
        let launch = match launch {
            Some(l) => Some(l),
            None if self.hive_usable() => Some(Launch {
                cwd: self.focused_cwd(),
                workspace: self.current_space(),
                ..Launch::agent("shell")
            }),
            None => None,
        };
        let Some(launch) = launch else {
            return self.spawn_pane_with_banner(id, cols, rows, None);
        };
        let link = self.ensure_hive();
        let size = self.pane_size(cols, rows);
        let title = launch.agent.clone();
        let (term, tx) =
            link.open_new(id, launch, size, self.config.scrollback_lines, self.proxy.clone());
        TerminalPane::from_hive(id, term, tx, size, title)
    }

    /// Starts `agent` (a Hive agent id) in the current space, in a split.
    fn spawn_hive_agent(&mut self, agent: &str, worktree: bool) {
        self.ensure_hive();
        let launch = Launch {
            cwd: self.focused_cwd(),
            worktree,
            workspace: self.current_space(),
            ..Launch::agent(agent)
        };
        self.split_with(SplitDir::Horizontal, Some(launch));
        self.show_toast(if worktree {
            format!("Hivemind: starting {agent} in a new worktree")
        } else {
            format!("Hivemind: starting {agent}")
        });
    }

    /// Shows a daemon session: focuses its pane, or opens it in a new tab.
    fn open_hive_session(&mut self, session: u64) {
        self.open_hive_session_in(session, None);
    }

    /// Opens a Hive session: focuses it if already open, otherwise in a new
    /// tab, or beside the focused pane when `split` is given.
    fn open_hive_session_in(&mut self, session: u64, split: Option<SplitDir>) {
        if self.closed_sessions.remove(&session) {
            save_closed_sessions(&self.closed_sessions);
        }
        let Some(link) = self.hive.clone() else {
            return;
        };
        // Ended when an earlier hived stopped: can't attach, so relaunch.
        let lost = link.with_state(|s| {
            s.sessions
                .get(&session)
                .is_some_and(|i| i.state == hive_protocol::SessionState::Lost)
        });
        if lost {
            self.relaunch(session);
            return;
        }
        if let Some(pane) = link.pane_of(session) {
            if let Some(idx) = self.tabs.iter().position(|t| {
                let mut ids = Vec::new();
                t.split_tree.pane_ids(&mut ids);
                ids.contains(&pane)
            }) {
                self.select_tab(idx);
                self.tabs[self.active_tab].focused_pane = pane;
                self.request_redraw();
                return;
            }
        }
        let Some(renderer) = self.renderer.as_ref() else {
            return;
        };
        let area = self.content_area();
        let pad = self.config.padding_px * 2.0;
        let cols = ((area.w - pad) / renderer.cell_w).floor().max(10.0) as usize;
        let rows = ((area.h - pad) / renderer.cell_h).floor().max(4.0) as usize;
        let pane_id = PaneId(self.next_pane_id);
        self.next_pane_id += 1;
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;
        let size = self.pane_size(cols, rows);
        let title = link
            .with_state(|s| s.sessions.get(&session).map(crate::hivemind::session_name))
            .unwrap_or_else(|| format!("s{session}"));
        let (term, tx) = link.open_existing(
            pane_id,
            session,
            size,
            self.config.scrollback_lines,
            self.proxy.clone(),
        );
        let space = link.with_state(|s| s.sessions.get(&session).map(|i| i.workspace));
        match TerminalPane::from_hive(pane_id, term, tx, size, title) {
            Ok(pane) => {
                self.panes.insert(pane_id, pane);
                if let Some(dir) = split.filter(|_| !self.tabs.is_empty()) {
                    let tab = &mut self.tabs[self.active_tab];
                    if tab.split_tree.split_pane(tab.focused_pane, pane_id, dir) {
                        tab.focused_pane = pane_id;
                    }
                } else {
                    self.tabs.push(Tab::new(tab_id, pane_id));
                    self.active_tab = self.tabs.len() - 1;
                    // Show the session's space, so its tab is in the tab bar.
                    if space.is_some() {
                        self.shown_space = space;
                    }
                }
                self.relayout_active_tab();
            }
            Err(e) => log::error!("Failed to open hive session: {e}"),
        }
    }

    /// The Hive space a tab belongs to: that of its first Hive pane.
    fn tab_space(&self, idx: usize) -> Option<u64> {
        let h = self.hive.as_ref()?;
        let tab = self.tabs.get(idx)?;
        let mut ids = Vec::new();
        tab.split_tree.pane_ids(&mut ids);
        ids.iter()
            .find_map(|p| h.session_of(*p))
            .and_then(|sid| h.with_state(|s| s.sessions.get(&sid).map(|i| i.workspace)))
            .or(tab.space)
            .or_else(|| {
                // A plain terminal: the space its directory is in.
                let cwd = self.panes.get(&tab.focused_pane)?.cwd.clone()?;
                h.with_state(|s| space_for_path(s.workspaces.values(), std::path::Path::new(&cwd)))
            })
    }

    /// Tabs the tab bar shows: in Hivemind, the shown space's tabs plus
    /// local tabs (which belong to no space); otherwise every tab.
    fn visible_tabs(&self) -> Vec<usize> {
        let all: Vec<usize> = (0..self.tabs.len()).collect();
        if !self.hivemind_open || self.shown_space.is_none() {
            return all;
        }
        let shown: Vec<usize> = all
            .into_iter()
            .filter(|i| {
                let sp = self.tab_space(*i);
                sp.is_none() || sp == self.shown_space
            })
            .collect();
        // A space with no tabs shows none, not every space's tabs.
        shown
    }

    /// Shows space `id`, as clicking it in Hive does: its tabs, or its
    /// sessions opened as tabs, or a new terminal in it.
    fn switch_space(&mut self, id: u64) {
        self.shown_space = Some(id);
        if let Some(idx) = (0..self.tabs.len()).find(|i| self.tab_space(*i) == Some(id)) {
            self.select_tab(idx);
            self.request_redraw();
            return;
        }
        let Some(link) = self.hive.clone() else { return };
        let (sessions, root) = link.with_state(|s| {
            let ids: Vec<u64> = s
                .sessions
                .values()
                .filter(|i| i.workspace == id && i.state.is_alive())
                .filter(|i| !self.closed_sessions.contains(&i.id))
                .map(|i| i.id)
                .collect();
            (ids, s.workspaces.get(&id).map(|w| PathBuf::from(&w.root)))
        });
        if sessions.is_empty() {
            let mut launch = Launch::agent("shell");
            launch.cwd = root;
            launch.workspace = Some(id);
            self.new_tab_with(Some(launch));
        } else {
            for sid in sessions {
                self.open_hive_session(sid);
            }
        }
        self.request_redraw();
    }

    /// Hive's "+ new": a terminal in a new space of its own.
    fn new_hive_space(&mut self) {
        self.ensure_hive();
        let mut launch = Launch::agent("shell");
        launch.cwd = dirs::home_dir();
        launch.new_space = true;
        self.new_tab_with(Some(launch));
        self.show_toast("New space: cd into a repo and the space becomes it");
    }

    /// Opens Hive's task board (`hive board`) in a new tab of this space.
    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// Hive's own config (agents, integrations, layouts).
    fn hive_config(&self) -> hive_core::config::Config {
        let paths = hive_core::paths::Paths::resolve();
        hive_core::config::Config::load(&paths.config_file).unwrap_or_default()
    }

    fn space_root(&self) -> Option<PathBuf> {
        let id = self.current_space()?;
        self.hive
            .as_ref()?
            .with_state(|s| s.workspaces.get(&id).map(|w| PathBuf::from(&w.root)))
    }

    fn space_label(&self) -> String {
        let id = self.current_space();
        self.hive
            .as_ref()
            .and_then(|h| h.with_state(|s| id.and_then(|i| s.workspaces.get(&i)).map(|w| w.name.clone())))
            .unwrap_or_else(|| "here".into())
    }

    /// Starts `launch` in a new tab or beside the focused pane.
    fn launch_in(&mut self, launch: Launch, place: Place) {
        self.ensure_hive();
        match place {
            Place::Tab => self.new_tab_with(Some(launch)),
            Place::Right => self.split_with(SplitDir::Horizontal, Some(launch)),
            Place::Down => self.split_with(SplitDir::Vertical, Some(launch)),
        }
        self.request_redraw();
    }

    /// Like Hive's tool panes: shows the running session already doing
    /// this, or starts `argv` as agent `agent` in this space.
    fn open_tool(&mut self, agent: &str, argv: Vec<String>, label: String, cwd: Option<PathBuf>, place: Place) {
        let cwd = cwd.or_else(|| self.focused_cwd());
        if let (Some(h), Some(dir)) = (self.hive.as_ref(), cwd.as_ref()) {
            let dir = dir.display().to_string();
            let open = h.with_state(|s| {
                s.sessions
                    .values()
                    .find(|i| {
                        i.agent == agent
                            && i.state == hive_protocol::SessionState::Running
                            && i.cwd == dir
                            && i.command.get(1..) == argv.get(1..)
                    })
                    .map(|i| i.id)
            });
            if let Some(id) = open {
                return self.open_hive_session(id);
            }
        }
        let mut l = Launch::tool(agent, argv, label);
        l.cwd = cwd;
        l.workspace = self.current_space();
        self.launch_in(l, place);
    }

    /// Review (lazygit, tig or git diff) or pull request checks, with
    /// Hive's `[integrations.review]` / `[integrations.github]` commands.
    fn open_review(&mut self, github: bool) {
        let cfg = self.hive_config();
        let tool = if github { &cfg.integrations.github } else { &cfg.integrations.review };
        let argv: Vec<String> = if !tool.command.is_empty() {
            tool.command.clone()
        } else if github {
            ["gh", "pr", "checks", "--watch"].map(String::from).to_vec()
        } else {
            let path = std::env::var_os("PATH").unwrap_or_default();
            let has = |c: &str| hive_core::launch::find_executable(c, &path).is_some();
            let a: &[&str] = if has("lazygit") {
                &["lazygit"]
            } else if has("tig") {
                &["tig", "status"]
            } else {
                &["git", "-p", "diff", "HEAD"]
            };
            a.iter().map(|s| s.to_string()).collect()
        };
        let place = place_of(tool.open_in);
        let cwd = self.focused_cwd();
        let name = cwd.as_deref().map(hive_workspace::default_name).unwrap_or_default();
        let (agent, word) = if github { ("checks", "checks") } else { ("review", "review") };
        self.open_tool(agent, argv, format!("{word} · {name}"), cwd, place);
    }

    /// Token usage and cost (`[integrations.usage]`, ccusage by default).
    fn open_usage(&mut self) {
        let cfg = self.hive_config();
        let tool = &cfg.integrations.usage;
        let argv: Vec<String> = if tool.command.is_empty() {
            ["ccusage", "blocks", "--live"].map(String::from).to_vec()
        } else {
            tool.command.clone()
        };
        let path = std::env::var_os("PATH").unwrap_or_default();
        if hive_core::launch::find_executable(&argv[0], &path).is_none() {
            return self.show_toast(format!(
                "{} isn't installed: `npm i -g ccusage`, or set [integrations.usage] command",
                argv[0]
            ));
        }
        let place = place_of(tool.open_in);
        self.open_tool("usage", argv, "usage".into(), None, place);
    }

    /// Hive's notes app on the space's Obsidian vault.
    fn open_notes(&mut self) {
        let Some(cwd) = self.focused_cwd() else { return };
        let root = self.space_root().unwrap_or_else(|| cwd.clone());
        let Some(vault) = hive_workspace::find_obsidian_vault(&cwd, &root) else {
            return self.show_toast(format!(
                "No Obsidian vault (a folder with .obsidian/) in {}",
                self.space_label()
            ));
        };
        let cfg = self.hive_config();
        let obsidian = &cfg.integrations.obsidian;
        let argv: Vec<String> = if obsidian.agent.is_empty() {
            vec!["hive".into(), "notes".into(), ".".into()]
        } else {
            match cfg.agent(&obsidian.agent) {
                Some(def) => std::iter::once(def.command).chain(def.args).collect(),
                None => {
                    return self.show_toast(format!(
                        "[integrations.obsidian] agent `{}` is not defined",
                        obsidian.agent
                    ))
                }
            }
        };
        let label = format!("notes · {}", hive_workspace::default_name(&vault));
        let place = place_of(obsidian.open_in);
        self.open_tool("notes", argv, label, Some(vault), place);
    }

    /// Hive's "Run task": just / npm / make / cargo tasks, picked from a list.
    fn pick_task(&mut self) {
        let dirs: Vec<PathBuf> = [self.focused_cwd(), self.space_root()].into_iter().flatten().collect();
        let Some((tasks, dir)) = dirs
            .into_iter()
            .map(|d| (hive_workspace::find_tasks(&d), d))
            .find(|(t, _)| !t.is_empty())
        else {
            return self.show_toast("No tasks found (justfile, package.json, Makefile or Cargo.toml)");
        };
        let entries = tasks.iter().map(|t| (t.title.clone(), dir.display().to_string())).collect();
        self.pick = tasks
            .into_iter()
            .map(|t| Pick::Task { argv: t.argv, title: t.title, dir: dir.clone() })
            .collect();
        self.palette.open_pick(entries);
    }

    /// Hive's layouts (`[layouts.<name>]`): the one meant for this space
    /// opens straight away; otherwise pick one.
    fn pick_layout(&mut self) {
        let cfg = self.hive_config();
        if cfg.layouts.is_empty() {
            return self.show_toast("No layouts yet: add a [layouts.<name>] to Hive's config.toml");
        }
        let space = self.space_label();
        let meant = cfg.layouts.iter().find(|(_, l)| l.spaces.contains(&space)).map(|(n, _)| n.clone());
        if let Some(name) = meant.or_else(|| (cfg.layouts.len() == 1).then(|| cfg.layouts.keys().next().cloned()).flatten()) {
            return self.apply_layout(&name);
        }
        let entries = cfg
            .layouts
            .iter()
            .map(|(n, l)| (n.clone(), format!("{} pane(s)", l.panes.len())))
            .collect();
        self.pick = cfg.layouts.keys().map(|n| Pick::Layout(n.clone())).collect();
        self.palette.open_pick(entries);
    }

    fn apply_layout(&mut self, name: &str) {
        let cfg = self.hive_config();
        let Some(layout) = cfg.layouts.get(name).cloned() else { return };
        if layout.panes.is_empty() {
            return self.show_toast(format!("layout {name} has no panes"));
        }
        let root = self.space_root().or_else(|| self.focused_cwd());
        let ws = self.current_space();
        for (i, p) in layout.panes.iter().enumerate() {
            let label = (!p.label.is_empty()).then(|| p.label.clone());
            let mut l = if p.run.is_empty() {
                let mut l = Launch::agent(&p.agent);
                l.label = label;
                l
            } else {
                Launch::tool("layout", p.run.clone(), label.unwrap_or_else(|| p.run.join(" ")))
            };
            l.cwd = root.clone();
            l.workspace = ws;
            let place = match (i, p.split) {
                (0, _) => Place::Tab,
                (_, hive_core::config::SplitDir::Right) => Place::Right,
                (_, hive_core::config::SplitDir::Down) => Place::Down,
            };
            self.launch_in(l, place);
        }
        self.show_toast(format!("Opening layout {name}"));
    }

    /// Hive's settings live in its config.toml: open it in an editor.
    fn open_hive_settings(&mut self) {
        let paths = hive_core::paths::Paths::resolve();
        let editor = std::env::var("VISUAL")
            .or_else(|_| std::env::var("EDITOR"))
            .unwrap_or_else(|_| "nano".into());
        let mut argv: Vec<String> = editor.split_whitespace().map(String::from).collect();
        argv.push(paths.config_file.display().to_string());
        let dir = paths.config_file.parent().map(|p| p.to_path_buf());
        self.open_tool("settings", argv, "settings".into(), dir, Place::Tab);
    }

    /// Hive's "New terminal with…": pick an agent (or a shell).
    fn pick_new_with(&mut self, place: Place, worktree: bool) {
        let cfg = self.hive_config();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut agents: Vec<(String, String)> = cfg
            .agents()
            .into_iter()
            .filter(|(_, d)| hive_core::launch::find_executable(&d.command, &path).is_some())
            .map(|(n, d)| (n, std::iter::once(d.command).chain(d.args).collect::<Vec<_>>().join(" ")))
            .collect();
        agents.sort_by_key(|(n, _)| (n != "shell", n.clone()));
        if !agents.iter().any(|(n, _)| n == "shell") {
            agents.insert(0, ("shell".into(), "a terminal".into()));
        }
        self.pick = agents
            .iter()
            .map(|(n, _)| Pick::Agent { agent: n.clone(), place, worktree })
            .collect();
        self.palette.open_pick(agents);
    }

    /// Hive's worktree terminal: a shell in its own git worktree and branch.
    fn new_worktree_terminal(&mut self) {
        let repo = self.current_space().and_then(|id| {
            self.hive.as_ref().and_then(|h| h.with_state(|s| s.workspaces.get(&id).map(|w| w.is_repo)))
        });
        if repo != Some(true) {
            return self.show_toast(
                "This space isn't a git repository, so it can't have worktrees. cd into a repo first",
            );
        }
        let mut l = Launch::agent("shell");
        l.cwd = self.focused_cwd();
        l.workspace = self.current_space();
        l.worktree = true;
        self.launch_in(l, Place::Tab);
    }

    /// Hive's session search: every session in every space.
    fn search_sessions(&mut self) {
        let Some(h) = self.hive.clone() else {
            return self.show_toast("Hivemind isn't connected");
        };
        let rows: Vec<(u64, String, String)> = h.with_state(|s| {
            s.sessions
                .values()
                .map(|i| {
                    let space = s.workspaces.get(&i.workspace).map(|w| w.name.clone()).unwrap_or_default();
                    let state = if i.state.is_alive() { "running" } else { "ended" };
                    (
                        i.id,
                        format!("#{} {}", i.id, crate::hivemind::session_name(i)),
                        format!("{space} · {} · {state}", i.branch.clone().unwrap_or_default()),
                    )
                })
                .collect()
        });
        if rows.is_empty() {
            return self.show_toast("No sessions yet");
        }
        self.pick = rows.iter().map(|(id, _, _)| Pick::Session(*id)).collect();
        self.palette.open_pick(rows.into_iter().map(|(_, t, d)| (t, d)).collect());
    }

    /// Hive's "Restore sessions": relaunch every session that ended when
    /// an earlier hived stopped.
    fn restore_sessions(&mut self) {
        let Some(h) = self.hive.clone() else { return };
        let lost: Vec<u64> = h.with_state(|s| {
            s.sessions
                .values()
                .filter(|i| i.state == hive_protocol::SessionState::Lost)
                .map(|i| i.id)
                .collect()
        });
        if lost.is_empty() {
            return self.show_toast("No ended sessions to restore");
        }
        let n = lost.len();
        for id in lost {
            self.relaunch(id);
        }
        self.show_toast(format!("Restoring {n} session(s)…"));
    }

    /// Starts an ended session again in a new tab (resuming its agent's
    /// conversation where it can) and removes the ended one.
    fn relaunch(&mut self, id: u64) {
        let Some(h) = self.hive.clone() else { return };
        let cfg = self.hive_config();
        let size = hive_protocol::TermSize { rows: 24, cols: 80 };
        let Some(req) = h.with_state(|s| {
            s.sessions
                .get(&id)
                .map(|i| crate::hive_link::relaunch_request(i, &cfg, &s.workspaces, size))
        }) else {
            return;
        };
        let mut l = Launch::agent(&req.agent);
        l.request = Some(Box::new(req));
        l.replaces = Some(id);
        self.launch_in(l, Place::Tab);
    }

    /// Spaces in sidebar order (Hive's order file, then id).
    fn ordered_spaces(&self, all: bool) -> Vec<u64> {
        let Some(h) = self.hive.as_ref() else { return Vec::new() };
        let shown = self.shown_space;
        h.with_state(|s| {
            let mut ids: Vec<u64> = s
                .workspaces
                .values()
                .filter(|w| all || Some(w.id) == shown || s.sessions.values().any(|i| i.workspace == w.id))
                .map(|w| w.id)
                .collect();
            let rank = |id: &u64| {
                s.workspaces
                    .get(id)
                    .and_then(|w| self.space_order.iter().position(|r| *r == w.root))
                    .unwrap_or(usize::MAX)
            };
            ids.sort_by_key(|id| (rank(id), *id));
            ids
        })
    }

    /// Alt+↑/↓: the previous or next space.
    fn step_space(&mut self, delta: isize) {
        let spaces = self.ordered_spaces(false);
        if spaces.is_empty() {
            return;
        }
        let cur = self.shown_space.or_else(|| self.current_space());
        let i = cur.and_then(|c| spaces.iter().position(|&x| x == c)).map_or(0, |i| {
            (i as isize + delta).rem_euclid(spaces.len() as isize) as usize
        });
        self.switch_space(spaces[i]);
    }

    /// The session numbered `n` in the AGENTS panel (Alt+N focuses it).
    fn agent_by_number(&self, n: usize) -> Option<u64> {
        let h = self.hive.as_ref()?;
        h.with_state(|st| {
            let mut spaces = build_space_rows(&st.workspaces, &st.sessions, &st.git, &self.hive_done, None);
            let mut agents = build_agent_rows(&st.workspaces, &st.sessions, &self.hive_done, |_| Shown::No);
            crate::hivemind::apply_space_order(&st.workspaces, &self.space_order, &mut spaces, &mut agents);
            agents.iter().find(|a| a.number == n).map(|a| a.id)
        })
    }

    /// Alt+←/→: the previous or next tab in this space.
    fn step_tab(&mut self, delta: isize) {
        let tabs = self.visible_tabs();
        if tabs.is_empty() {
            return;
        }
        let i = tabs.iter().position(|&t| t == self.active_tab).map_or(0, |i| {
            (i as isize + delta).rem_euclid(tabs.len() as isize) as usize
        });
        self.select_tab(tabs[i]);
        self.request_redraw();
    }

    /// Moves a space up (-1) or down the sidebar; saved where Hive keeps
    /// its order, so both show spaces the same way.
    fn move_space(&mut self, id: u64, delta: isize) {
        let shown = self.ordered_spaces(false);
        let Some(i) = shown.iter().position(|&x| x == id) else { return };
        let j = i as isize + delta;
        if j < 0 || j as usize >= shown.len() {
            return;
        }
        let target = shown[j as usize];
        let mut order = self.ordered_spaces(true);
        let (Some(from), Some(to)) = (
            order.iter().position(|&x| x == id),
            order.iter().position(|&x| x == target),
        ) else {
            return;
        };
        order.remove(from);
        order.insert(to, id);
        let Some(h) = self.hive.as_ref() else { return };
        self.space_order = h.with_state(|s| {
            order.iter().filter_map(|w| s.workspaces.get(w).map(|i| i.root.clone())).collect()
        });
        save_space_order(&self.space_order);
        self.request_redraw();
    }

    /// Spaces follow you: when the active tab's session `cd`s into another
    /// space, the sidebar and tab bar follow it there.
    fn follow_hive_space(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        let now = (tab.id, self.tab_space(self.active_tab));
        if let Some((tab_id, was)) = self.last_tab_space {
            if tab_id == now.0 && was != now.1 && now.1.is_some() {
                self.shown_space = now.1;
            }
        }
        self.last_tab_space = Some(now);
    }

    /// Like Hive: warns when the focused agent shares its directory with
    /// another running agent (not isolated by a worktree).
    fn warn_shared_dir(&mut self) {
        let focused = self.hive_session_of(self.focused_pane());
        if focused == self.last_focus_session {
            return;
        }
        self.last_focus_session = focused;
        let (Some(id), Some(h)) = (focused, self.hive.as_ref()) else { return };
        let shared: Vec<u64> = h.with_state(|s| {
            let agent = |i: &&hive_protocol::SessionInfo| i.state.is_alive() && crate::hivemind::is_agent(i);
            let Some(me) = s.sessions.get(&id).filter(agent) else { return Vec::new() };
            s.sessions
                .values()
                .filter(agent)
                .filter(|o| o.id != id && o.cwd == me.cwd)
                .map(|o| o.id)
                .collect()
        });
        if !shared.is_empty() {
            let ids: Vec<String> = shared.iter().map(|i| format!("#{i}")).collect();
            self.show_toast(format!(
                "Same directory as {}: agents may overwrite each other. \"New worktree terminal\" gives one its own",
                ids.join(", ")
            ));
        }
    }

    fn show_help(&mut self) {
        let keys: &[(&str, &str)] = &[
            ("Ctrl+Shift+H", "Hivemind on/off"),
            ("Ctrl+Shift+P", "Command palette: every action, including all of Hive's"),
            ("Alt+↑ / Alt+↓", "Previous / next space"),
            ("Alt+← / Alt+→", "Previous / next tab"),
            ("Alt+1…9", "Agent by number (tab outside Hivemind)"),
            ("Ctrl+Shift+A", "Take control of a session another window controls"),
            ("Ctrl+Shift+T", "New tab"),
            ("Right-click a space", "Open, new terminal, rename, move, close"),
            ("Right-click an agent", "Open, rename, split, terminate"),
            ("Right-click a tab", "Rename, split (with…), close"),
            ("+ new", "A terminal in a new space of its own"),
            ("Palette: New terminal with…", "Pick an agent for a new tab or split"),
            ("Palette: Search sessions", "Every session in every space"),
            ("Palette: Restore ended sessions", "Relaunch agents that died with an old hived"),
            ("Palette: Layout / Run task / Notes", "Hive's layouts, project tasks and notes vault"),
            ("Palette: Review / PR checks / Usage", "Hive's tool panes beside your agents"),
        ];
        self.pick = keys.iter().map(|_| Pick::Nothing).collect();
        self.palette
            .open_pick(keys.iter().map(|(k, d)| (k.to_string(), d.to_string())).collect());
    }

    fn run_pick(&mut self, pick: Pick) {
        match pick {
            Pick::Nothing => {}
            Pick::Session(id) => self.open_hive_session(id),
            Pick::Layout(name) => self.apply_layout(&name),
            Pick::Agent { agent, place, worktree } => {
                let mut l = Launch::agent(&agent);
                l.cwd = self.focused_cwd();
                l.workspace = self.current_space();
                l.worktree = worktree;
                self.launch_in(l, place);
            }
            Pick::Task { argv, title, dir } => {
                let place = place_of(self.hive_config().integrations.tasks.open_in);
                self.open_tool("task", argv, format!("task · {title}"), Some(dir), place);
            }
        }
        self.request_redraw();
    }

    fn open_hive_board(&mut self) {
        let hive = std::env::var_os("PATH")
            .and_then(|p| std::env::split_paths(&p).map(|d| d.join("hive")).find(|f| f.is_file()));
        let Some(hive) = hive else {
            return self.show_toast("Hive isn't installed: the board needs the `hive` command");
        };
        let label = format!("board · {}", self.space_label());
        let cwd = self.space_root().or_else(|| self.focused_cwd());
        self.open_tool("board", vec![hive.display().to_string(), "board".into()], label, cwd, Place::Right);
    }

    /// Notes agents that finish a turn unseen (✓), and clears it when seen.
    fn track_hive_done(&mut self) {
        let Some(h) = self.hive.clone() else { return };
        let seen: std::collections::HashSet<u64> = self
            .tabs
            .get(self.active_tab)
            .map(|t| {
                let mut ids = Vec::new();
                t.split_tree.pane_ids(&mut ids);
                ids.into_iter().filter_map(|p| h.session_of(p)).collect()
            })
            .unwrap_or_default();
        let now: HashMap<u64, hive_protocol::AgentStatus> = h.with_state(|s| {
            s.sessions
                .values()
                .filter(|i| i.state.is_alive())
                .filter_map(|i| i.presence.as_ref().map(|p| (i.id, p.status)))
                .collect()
        });
        let mut notify: Vec<(u64, &'static str)> = Vec::new();
        for (id, st) in &now {
            let was = self.hive_last_status.get(id).copied();
            if was == Some(hive_protocol::AgentStatus::Working)
                && *st == hive_protocol::AgentStatus::Idle
                && !seen.contains(id)
            {
                self.hive_done.insert(*id);
                notify.push((*id, "finished"));
            }
            if was.is_some()
                && was != Some(hive_protocol::AgentStatus::Blocked)
                && *st == hive_protocol::AgentStatus::Blocked
                && !seen.contains(id)
            {
                notify.push((*id, "needs you"));
            }
        }
        if !notify.is_empty() {
            self.desktop_notify(&h, &notify);
        }
        self.hive_done.retain(|id| now.contains_key(id) && !seen.contains(id));
        self.hive_last_status = now;
    }

    /// Hive's desktop notifications (`[integrations.desktop_notify]`): an
    /// agent you aren't viewing finished or needs input.
    fn desktop_notify(&self, h: &HiveLink, events: &[(u64, &'static str)]) {
        let cfg = self.hive_config();
        let n = &cfg.integrations.desktop_notify;
        if !n.enabled || n.command.is_empty() {
            return;
        }
        for (id, what) in events {
            let (title, body) = h
                .with_state(|s| {
                    s.sessions.get(id).map(|i| {
                        let space = s.workspaces.get(&i.workspace).map(|w| w.name.clone()).unwrap_or_default();
                        (
                            format!("{} {what}", crate::hivemind::session_name(i)),
                            format!("#{id} {space} ({})", i.branch.clone().unwrap_or_default()),
                        )
                    })
                })
                .unwrap_or_else(|| (format!("#{id} {what}"), String::new()));
            let _ = std::process::Command::new(&n.command[0])
                .args(&n.command[1..])
                .arg(title)
                .arg(body)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        }
    }

    fn hive_take_control(&mut self) {
        let pane = self.focused_pane();
        if self.hive.as_ref().is_some_and(|h| h.take_control(pane)) {
            self.show_toast("Hivemind: took control of this session");
        } else {
            self.show_toast("Not a Hive session");
        }
    }

    fn hive_terminate_focused(&mut self) {
        let pane = self.focused_pane();
        match (self.hive.as_ref(), self.hive_session_of(pane)) {
            (Some(h), Some(sid)) => {
                h.kill(sid);
                self.show_toast(format!("Hivemind: terminating session {sid}"));
            }
            _ => self.show_toast("Not a Hive session"),
        }
    }

    /// Keeps the browser on the tab it was opened in: hides it on other
    /// tabs (new ones included) and brings it back on its own tab.
    fn sync_browser_tab(&mut self) {
        let Some(cur) = self.tabs.get(self.active_tab).map(|t| t.id) else {
            return;
        };
        if self.browser.open {
            match self.browser_tab {
                Some(t) if t != cur && !self.browser_parked => {
                    self.browser.open = false;
                    self.browser.editing_url = false;
                    self.browser_parked = true;
                }
                _ => {
                    self.browser_tab = Some(cur);
                    self.browser_parked = false;
                }
            }
        } else if self.browser_parked {
            if self.browser_tab == Some(cur) {
                self.browser.open = true;
                self.browser_parked = false;
            }
        } else {
            self.browser_tab = None;
        }
    }

    fn sync_web_views(&mut self) {
        let mut updates: Vec<(PaneId, crate::web_view::WebFrame, String)> = Vec::new();
        for (&id, (wv, last_seq)) in self.web_views.iter_mut() {
            if let Some(frame) = wv.current_frame() {
                if frame.seq != *last_seq {
                    *last_seq = frame.seq;
                    updates.push((id, frame, wv.current_url()));
                }
            }
        }
        for (id, frame, url) in updates {
            if let Some(pane) = self.panes.get_mut(&id) {
                if !url.is_empty() {
                    pane.title = url;
                }
                let img = crate::kitty_gfx::DecodedImage {
                    id: VIDEO_IMAGE_ID,
                    width: frame.width,
                    height: frame.height,
                    rgba: (*frame.rgba).clone(),
                };
                pane.kitty_images.images.insert(VIDEO_IMAGE_ID, img);
                if !pane
                    .kitty_images
                    .placements
                    .iter()
                    .any(|p| p.image_id == VIDEO_IMAGE_ID)
                {
                    pane.kitty_images.placements.push(ImagePlacement {
                        image_id: VIDEO_IMAGE_ID,
                        col: 0,
                        row: 0,
                        cols: pane.size.cols,
                        rows: pane.size.rows,
                    });
                }
            }
        }
        // Clean up web_views for closed panes.
        self.web_views.retain(|id, _| self.panes.contains_key(id));
    }

    /// Opens a crisp offscreen Chromium browser tab (or falls back to Carbonyl).
    fn open_web_tab(&mut self, url: Option<&str>) -> bool {
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        let target = url
            .map(crate::browser::normalize_url_or_search)
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| crate::browser::WEB_HOME.to_string());
        let area = self.content_area();
        let pad = self.config.padding_px * 2.0;
        let cols = ((area.w - pad) / renderer.cell_w).floor().max(10.0) as usize;
        let rows = ((area.h - pad) / renderer.cell_h).floor().max(4.0) as usize;
        let px_w = (area.w - pad).max(320.0) as u32;
        let px_h = (area.h - pad).max(240.0) as u32;

        if let Some(wv) = WebView::spawn(&target, px_w, px_h, self.proxy.clone()) {
            let pane_id = PaneId(self.next_pane_id);
            self.next_pane_id += 1;
            let tab_id = self.next_tab_id;
            self.next_tab_id += 1;
            let cmd = vec![
                "sh".to_string(),
                "-c".to_string(),
                "while :; do sleep 3600; done".to_string(),
            ];
            if let Ok(mut pane) = self.spawn_pane_with_banner(pane_id, cols, rows, Some(&cmd)) {
                pane.title = target;
                self.panes.insert(pane_id, pane);
                self.web_views.insert(pane_id, (wv, 0));
                self.tabs.push(Tab::new(tab_id, pane_id));
                self.active_tab = self.tabs.len() - 1;
                self.relayout_active_tab();
                self.request_redraw();
                return true;
            }
        }

        let Some(bin) = crate::browser::carbonyl_path() else {
            return false;
        };
        let pane_id = PaneId(self.next_pane_id);
        self.next_pane_id += 1;
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;
        let cmd = vec![bin, target];
        match self.spawn_pane_with_banner(pane_id, cols, rows, Some(&cmd)) {
            Ok(pane) => {
                self.panes.insert(pane_id, pane);
                self.tabs.push(Tab::new(tab_id, pane_id));
                self.active_tab = self.tabs.len() - 1;
                self.relayout_active_tab();
                self.request_redraw();
                true
            }
            Err(e) => {
                log::error!("Failed to start carbonyl: {e}");
                false
            }
        }
    }

    /// Ctrl+Shift+G: a real browser tab, or the built-in text reader when
    /// Carbonyl isn't installed (or the reader is already showing).
    fn open_browser(&mut self) {
        if self.browser.open || !self.open_web_tab(None) {
            self.toggle_browser();
        }
    }

    fn toggle_browser(&mut self) {
        if self.browser.open {
            self.browser.open = false;
            self.browser.editing_url = false;
        } else {
            self.browser.open = true;
            if self.browser.current_url.is_empty() {
                self.browser
                    .navigate("https://news.ycombinator.com", self.proxy.clone());
            }
        }
        self.request_redraw();
    }

    fn start_video_for_pane(&mut self, id: PaneId, raw_path: &str) {
        self.stop_video_for_pane(id);
        if let Some(player) = VideoPlayer::spawn(id, raw_path, self.proxy.clone()) {
            self.video_players.insert(id, player);
            self.show_toast(format!("Playing video: {raw_path}"));
        } else {
            self.show_toast(format!("Failed to play video: {raw_path}"));
        }
    }

    fn stop_video_for_pane(&mut self, id: PaneId) {
        self.video_players.remove(&id);
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.kitty_images.images.remove(&VIDEO_IMAGE_ID);
            pane.kitty_images
                .placements
                .retain(|p| p.image_id != VIDEO_IMAGE_ID);
        }
        self.request_redraw();
    }

    /// App shortcuts (Ctrl+Shift+T new tab, tab switching...) still work
    /// over the browser; it only keeps the Ctrl+Shift keys it uses itself.
    fn browser_passthrough(&self, event: &winit::event::KeyEvent) -> bool {
        let m = self.modifiers;
        if m.control_key() && m.shift_key() {
            return !matches!(
                event.physical_key,
                PhysicalKey::Code(KeyCode::KeyP | KeyCode::KeyS | KeyCode::KeyG)
            );
        }
        m.control_key() && matches!(event.logical_key, Key::Named(NamedKey::Tab))
    }

    fn handle_browser_key(&mut self, event: &winit::event::KeyEvent) {
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        if ctrl && shift {
            if let PhysicalKey::Code(KeyCode::KeyP) = event.physical_key {
                self.palette.toggle();
                self.request_redraw();
                return;
            }
            if let PhysicalKey::Code(KeyCode::KeyS) = event.physical_key {
                self.config.shader = self.config.shader.next();
                self.shader_changed();
                self.show_toast(format!("Shader: {}", self.config.shader.label()));
                return;
            }
            if let PhysicalKey::Code(KeyCode::KeyG) = event.physical_key {
                self.browser.open = false;
                self.browser.editing_url = false;
                self.request_redraw();
                return;
            }
        }
        if ctrl {
            if let PhysicalKey::Code(KeyCode::KeyL) = event.physical_key {
                self.browser.editing_url = true;
                self.browser.url_input = self.browser.current_url.clone();
                self.request_redraw();
                return;
            }
        }
        if self.browser.editing_url {
            match &event.logical_key {
                Key::Named(NamedKey::Escape) => {
                    self.browser.editing_url = false;
                }
                Key::Named(NamedKey::Enter) => {
                    let target = self.browser.url_input.clone();
                    if !target.trim().is_empty() {
                        self.browser.navigate(&target, self.proxy.clone());
                    } else {
                        self.browser.editing_url = false;
                    }
                }
                Key::Named(NamedKey::Backspace) => {
                    self.browser.url_input.pop();
                }
                _ => {
                    if !ctrl {
                        if let Some(text) = event.text.as_deref() {
                            self.browser.url_input.push_str(text);
                        }
                    }
                }
            }
            self.request_redraw();
            return;
        }

        let page = self.browser.view_rows.saturating_sub(2).max(1) as isize;
        let proxy = self.proxy.clone();
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                if self.browser.link_jump_buf.is_empty() {
                    self.browser.open = false;
                } else {
                    self.browser.link_jump_buf.clear();
                }
            }
            Key::Named(NamedKey::ArrowDown) => self.browser.scroll_by(1),
            Key::Named(NamedKey::ArrowUp) => self.browser.scroll_by(-1),
            Key::Named(NamedKey::PageDown) | Key::Named(NamedKey::Space) => {
                self.browser.scroll_by(if shift { -page } else { page })
            }
            Key::Named(NamedKey::PageUp) => self.browser.scroll_by(-page),
            Key::Named(NamedKey::Home) => self.browser.scroll_to_top(),
            Key::Named(NamedKey::End) => self.browser.scroll_to_bottom(),
            Key::Named(NamedKey::ArrowLeft) => self.browser.back(proxy),
            Key::Named(NamedKey::ArrowRight) => self.browser.go_forward(proxy),
            Key::Named(NamedKey::Backspace) => {
                if self.browser.link_jump_buf.pop().is_none() {
                    self.browser.back(proxy);
                }
            }
            Key::Named(NamedKey::Enter) => {
                if let Ok(idx) = self.browser.link_jump_buf.parse::<usize>() {
                    if let Some(href) = self.browser.link_href(idx) {
                        self.browser.navigate(&href, proxy);
                    } else {
                        self.show_toast(format!("No link #{idx}"));
                    }
                }
                self.browser.link_jump_buf.clear();
            }
            Key::Character(s) => {
                if let Some(ch) = s.chars().next() {
                    if ch.is_ascii_digit() {
                        self.browser.link_jump_buf.push(ch);
                    } else {
                        match ch {
                            'q' => self.browser.open = false,
                            'j' => self.browser.scroll_by(1),
                            'k' => self.browser.scroll_by(-1),
                            'd' => self.browser.scroll_by(page / 2),
                            'u' => self.browser.scroll_by(-page / 2),
                            'G' => self.browser.scroll_to_bottom(),
                            'b' | 'H' => self.browser.back(proxy),
                            'f' | 'L' => self.browser.go_forward(proxy),
                            'r' => self.browser.reload(proxy),
                            'o' => {
                                let url = self.browser.current_url.clone();
                                if !url.is_empty() {
                                    let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
                                    self.show_toast("Opened in system browser");
                                }
                            }
                            'g' | '/' => {
                                self.browser.editing_url = true;
                                self.browser.url_input.clear();
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
        self.request_redraw();
    }

    fn spawn_agent_worktree(&mut self, agent: &str) {
        self.spawn_hive_agent(agent, true);
    }

    fn toggle_shitshow(&mut self) {
        self.shitshow_mode = !self.shitshow_mode;
        self.last_shitshow_swap = Instant::now();
        if self.shitshow_mode {
            self.config.shader = ShaderPreset::Circus;
            self.config.arcade_mode = true;
            self.success_pulse = 1.0;
            self.show_toast("CIRCUS MODE ENGAGED");
        } else {
            self.config.shader = ShaderPreset::Clean;
            self.show_toast("Shitshow Mode: OFF");
        }
    }

    fn try_magic_keyword(&mut self, word: &str) -> bool {
        match match_magic_keyword(word) {
            Some(MagicEffect::Shitshow) => {
                self.shitshow_mode = true;
                self.last_shitshow_swap = Instant::now();
                self.config.shader = ShaderPreset::Circus;
                self.config.arcade_mode = true;
                self.success_pulse = 1.0;
                self.show_toast("CIRCUS MODE ENGAGED");
                true
            }
            Some(MagicEffect::Shader(preset, msg)) => {
                self.shitshow_mode = false;
                self.config.shader = preset;
                self.shader_changed();
                self.success_pulse = 1.0;
                self.show_toast(msg);
                true
            }
            Some(MagicEffect::Chill) => {
                self.shitshow_mode = false;
                self.config.shader = ShaderPreset::Clean;
                self.show_toast("CHILL MODE");
                true
            }
            None => false,
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
        self.request_redraw();
    }

    /// The pane under (px, py) in the active tab and the 1-based cell there.
    fn pane_cell_at(&self, px: f32, py: f32, clamp_to: Option<PaneId>) -> Option<(PaneId, usize, usize)> {
        let r = self.renderer.as_ref()?;
        let mut layouts = Vec::new();
        self.tabs
            .get(self.active_tab)?
            .split_tree
            .collect_layouts(self.content_area(), 4.0, &mut layouts);
        let (id, rect) = match clamp_to {
            Some(want) => layouts.into_iter().find(|(id, _)| *id == want)?,
            None => layouts.into_iter().find(|(_, rect)| rect.contains(px, py))?,
        };
        let pad = self.config.padding_px;
        let cols = ((rect.w - pad * 2.0) / r.cell_w).floor().max(1.0);
        let rows = ((rect.h - pad * 2.0) / r.cell_h).floor().max(1.0);
        let col = ((px - rect.x - pad) / r.cell_w).floor().clamp(0.0, cols - 1.0) as usize + 1;
        let row = ((py - rect.y - pad) / r.cell_h).floor().clamp(0.0, rows - 1.0) as usize + 1;
        Some((id, col, row))
    }

    /// Whether the mouse should go to the app in the terminal (it turned on
    /// mouse reporting, no steezy overlay is up, Shift isn't held for selecting).
    fn mouse_goes_to_app(&self, pane: PaneId) -> bool {
        if self.modifiers.shift_key()
            || self.browser.open
            || self.editor.open
            || self.palette.open
            || self.search.open
            || self.smart_install.open
            || self.context_menu.is_some()
            || self.overview_open
        {
            return false;
        }
        self.panes
            .get(&pane)
            .is_some_and(|p| p.term.lock().mode().intersects(TermMode::MOUSE_MODE))
    }

    /// Sends one mouse event to the app in `pane` (SGR or legacy X10 encoding).
    fn send_mouse_report(&self, pane: PaneId, mut code: u8, col: usize, row: usize, release: bool) {
        let Some(p) = self.panes.get(&pane) else { return };
        if self.modifiers.alt_key() {
            code += 8;
        }
        if self.modifiers.control_key() {
            code += 16;
        }
        let sgr = p.term.lock().mode().contains(TermMode::SGR_MOUSE);
        let bytes = if sgr {
            format!("\x1b[<{};{};{}{}", code, col, row, if release { 'm' } else { 'M' }).into_bytes()
        } else {
            let b = if release { 3 + (code & !3) } else { code };
            let enc = |v: usize| (32 + v.min(223)) as u8;
            vec![0x1b, b'[', b'M', 32 + b, enc(col), enc(row)]
        };
        p.send_bytes(bytes);
    }

    fn focused_pane(&self) -> PaneId {
        self.tabs[self.active_tab].focused_pane
    }

    fn content_area(&self) -> Rect {
        let left = if self.hivemind_open {
            crate::renderer::hivemind_sidebar_w()
        } else {
            0.0
        };
        // With Hivemind open the header lives in the sidebar.
        let top = TAB_BAR_H + if self.hivemind_open { 0.0 } else { HEADER_H };
        let Some(w) = self.window.as_ref() else {
            return Rect {
                x: left,
                y: top,
                w: (800.0 - left).max(1.0),
                h: 600.0,
            };
        };
        let size = w.inner_size();
        Rect {
            x: left,
            y: top,
            w: (size.width as f32 - left).max(1.0),
            h: (size.height as f32 - top).max(1.0),
        }
    }

    fn spawn_pane_with_banner(
        &mut self,
        id: PaneId,
        cols: usize,
        rows: usize,
        initial_cmd: Option<&[String]>,
    ) -> Result<TerminalPane, std::io::Error> {
        let renderer = self.renderer.as_ref().expect("renderer initialized");
        TerminalPane::spawn(
            id,
            cols,
            rows,
            renderer.cell_w,
            renderer.cell_h,
            self.config.scrollback_lines,
            self.config.shell.as_deref(),
            self.working_dir.as_deref(),
            initial_cmd,
            self.config.shader.label(),
            &self.theme.name,
            self.proxy.clone(),
        )
    }

    fn spawn_initial_pane(&mut self, width: u32, height: u32) {
        let Some(renderer) = self.renderer.as_ref() else {
            return;
        };
        let pad = self.config.padding_px * 2.0;
        let cols = ((width as f32 - pad) / renderer.cell_w).floor().max(10.0) as usize;
        let rows = (((height as f32 - TAB_BAR_H - HEADER_H) - pad) / renderer.cell_h)
            .floor()
            .max(4.0) as usize;

        let cmd = self.initial_cmd.take();
        let attach = self.attach_session.take();
        let res = if let Some(sess) = attach {
            TerminalPane::attach(
                PaneId(1),
                &sess,
                cols,
                rows,
                renderer.cell_w,
                renderer.cell_h,
                self.config.scrollback_lines,
                self.proxy.clone(),
            )
        } else if cmd.is_none() && self.hive_usable() {
            self.make_pane(PaneId(1), cols, rows, None)
        } else {
            self.spawn_pane_with_banner(PaneId(1), cols, rows, cmd.as_deref())
        };
        match res {
            Ok(pane) => {
                self.panes.insert(PaneId(1), pane);
                self.tabs = vec![Tab::new(1, PaneId(1))];
                self.active_tab = 0;
            }
            Err(e) => {
                log::error!("Failed to spawn initial PTY pane: {e}");
            }
        }
    }

    fn relayout_active_tab(&mut self) {
        let Some(renderer) = self.renderer.as_ref() else {
            return;
        };
        let cell_w = renderer.cell_w;
        let cell_h = renderer.cell_h;
        let area = self.content_area();
        let layouts = self.tabs[self.active_tab].layouts(area, 4.0);
        let pad = self.config.padding_px * 2.0;
        for (id, rect) in layouts {
            if let Some(pane) = self.panes.get_mut(&id) {
                let cols = ((rect.w - pad) / cell_w).floor().max(4.0) as usize;
                let rows = ((rect.h - pad) / cell_h).floor().max(2.0) as usize;
                pane.resize(cols, rows, cell_w, cell_h);
            }
        }
    }

    fn new_tab(&mut self) {
        self.new_tab_with(None);
    }

    fn new_tab_with(&mut self, launch: Option<Launch>) {
        let Some(renderer) = self.renderer.as_ref() else {
            return;
        };
        let pane_id = PaneId(self.next_pane_id);
        self.next_pane_id += 1;
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

        let area = self.content_area();
        let pad = self.config.padding_px * 2.0;
        let cols = ((area.w - pad) / renderer.cell_w).floor().max(10.0) as usize;
        let rows = ((area.h - pad) / renderer.cell_h).floor().max(4.0) as usize;

        match self.make_pane(pane_id, cols, rows, launch) {
            Ok(pane) => {
                self.panes.insert(pane_id, pane);
                let mut tab = Tab::new(tab_id, pane_id);
                if self.hivemind_open {
                    tab.space = self.shown_space.or_else(|| self.current_space());
                }
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
                self.relayout_active_tab();
            }
            Err(e) => log::error!("Failed to create new tab: {e}"),
        }
    }

    fn next_tab(&mut self) {
        let shown = self.visible_tabs();
        if shown.len() > 1 {
            let pos = shown.iter().position(|&i| i == self.active_tab).unwrap_or(0);
            self.select_tab(shown[(pos + 1) % shown.len()]);
        }
    }

    fn select_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            if let Some(sp) = self.tab_space(idx) {
                self.shown_space = Some(sp);
            }
            self.active_tab = idx;
            self.tabs[self.active_tab].has_activity = false;
            self.relayout_active_tab();
        }
    }

    fn equalize_panes(&mut self) {
        self.tabs[self.active_tab].split_tree.equalize();
        self.relayout_active_tab();
        self.show_toast("Panes equalized");
    }

    fn swap_next_pane(&mut self) {
        let tab = &mut self.tabs[self.active_tab];
        let mut ids = Vec::new();
        tab.split_tree.pane_ids(&mut ids);
        if ids.len() < 2 {
            return;
        }
        let cur = tab.focused_pane;
        if let Some(pos) = ids.iter().position(|&id| id == cur) {
            let next = ids[(pos + 1) % ids.len()];
            tab.split_tree.swap_panes(cur, next);
            self.relayout_active_tab();
            self.show_toast("Swapped pane");
        }
    }

    fn split_focused(&mut self, dir: SplitDir) {
        self.split_with(dir, None);
    }

    fn split_with(&mut self, dir: SplitDir, launch: Option<Launch>) {
        let new_id = PaneId(self.next_pane_id);
        self.next_pane_id += 1;

        match self.make_pane(new_id, 80, 24, launch) {
            Ok(pane) => {
                let tab = &mut self.tabs[self.active_tab];
                if tab.split_tree.split_pane(tab.focused_pane, new_id, dir) {
                    self.panes.insert(new_id, pane);
                    tab.focused_pane = new_id;
                    self.relayout_active_tab();
                }
            }
            Err(e) => log::error!("Failed to split pane: {e}"),
        }
    }

    fn close_pane(&mut self, id: PaneId, event_loop: &ActiveEventLoop) {
        let Some(tab_idx) = self.tabs.iter().position(|t| {
            let mut ids = Vec::new();
            t.split_tree.pane_ids(&mut ids);
            ids.contains(&id)
        }) else {
            return;
        };

        let tree = self.tabs[tab_idx].split_tree.clone();
        match tree.remove_pane(id) {
            Ok(next_tree) => {
                self.tabs[tab_idx].split_tree = next_tree;
                self.panes.remove(&id);
                self.video_players.remove(&id);
                if self.tabs[tab_idx].focused_pane == id {
                    let mut ids = Vec::new();
                    self.tabs[tab_idx].split_tree.pane_ids(&mut ids);
                    if let Some(&first) = ids.first() {
                        self.tabs[tab_idx].focused_pane = first;
                    }
                }
                self.relayout_active_tab();
            }
            Err(()) => {
                // Last pane in this tab
                if self.tabs.len() <= 1 {
                    event_loop.exit();
                    return;
                }
                self.tabs.remove(tab_idx);
                self.panes.remove(&id);
                self.video_players.remove(&id);
                // Stay on the same tab when one to its left closes.
                if tab_idx < self.active_tab {
                    self.active_tab -= 1;
                }
                if self.active_tab >= self.tabs.len() {
                    self.active_tab = self.tabs.len() - 1;
                }
                self.tabs[self.active_tab].has_activity = false;
                self.relayout_active_tab();
            }
        }
    }

    /// Closes every pane in tab `idx` (Hive sessions are only detached).
    fn close_tab(&mut self, idx: usize, event_loop: &ActiveEventLoop) {
        let Some(tab) = self.tabs.get(idx) else { return };
        let mut ids = Vec::new();
        tab.split_tree.pane_ids(&mut ids);
        for id in ids {
            self.user_close_pane(id, event_loop);
        }
    }

    /// You closed a pane: a Hive shell under it ends; an agent keeps
    /// running but won't reopen by itself (open it from AGENTS).
    fn user_close_pane(&mut self, id: PaneId, event_loop: &ActiveEventLoop) {
        if let (Some(h), Some(sid)) = (self.hive.clone(), self.hive_session_of(id)) {
            let agent = h.with_state(|s| s.sessions.get(&sid).map(crate::hivemind::is_agent)).unwrap_or(false);
            if agent {
                self.closed_sessions.insert(sid);
                save_closed_sessions(&self.closed_sessions);
            } else {
                h.kill(sid);
            }
        }
        self.close_pane(id, event_loop);
    }

    fn close_other_tabs(&mut self, keep: usize, event_loop: &ActiveEventLoop) {
        let mut ids = Vec::new();
        for (i, tab) in self.tabs.iter().enumerate() {
            if i != keep {
                tab.split_tree.pane_ids(&mut ids);
            }
        }
        for id in ids {
            self.user_close_pane(id, event_loop);
        }
    }

    fn run_menu_action(&mut self, action: MenuAction, event_loop: &ActiveEventLoop) {
        match action {
            MenuAction::CloseTab(id) => {
                if let Some(i) = self.tab_index(id) {
                    self.close_tab(i, event_loop);
                }
            }
            MenuAction::CloseOtherTabs(id) => {
                if let Some(i) = self.tab_index(id) {
                    self.close_other_tabs(i, event_loop);
                }
            }
            MenuAction::RenameTab(id) => {
                let name = self
                    .tab_index(id)
                    .map(|i| self.tabs[i].title.clone())
                    .unwrap_or_default();
                self.palette.open_prompt(crate::palette::Prompt::RenameTab(id), name);
            }
            MenuAction::SplitWith(dir) => {
                let place = if dir == SplitDir::Horizontal { Place::Right } else { Place::Down };
                self.pick_new_with(place, false);
            }
            MenuAction::MoveSpace(id, delta) => self.move_space(id, delta),
            MenuAction::NewTab => self.new_tab(),
            MenuAction::SplitRight => self.split_focused(SplitDir::Horizontal),
            MenuAction::SplitDown => self.split_focused(SplitDir::Vertical),
            MenuAction::OpenSession(id) => self.open_hive_session(id),
            MenuAction::OpenSpace(id) => self.switch_space(id),
            MenuAction::NewTerminalIn(id) => {
                self.shown_space = Some(id);
                let root = self.hive.as_ref().and_then(|h| {
                    h.with_state(|s| s.workspaces.get(&id).map(|w| PathBuf::from(&w.root)))
                });
                let mut launch = Launch::agent("shell");
                launch.cwd = root;
                launch.workspace = Some(id);
                self.new_tab_with(Some(launch));
            }
            MenuAction::RenameSpace(id) => {
                let name = self
                    .hive
                    .as_ref()
                    .and_then(|h| h.with_state(|s| s.workspaces.get(&id).map(|w| w.name.clone())))
                    .unwrap_or_default();
                self.palette.open_prompt(crate::palette::Prompt::RenameSpace(id), name);
            }
            MenuAction::RenameSession(id) => {
                let name = self
                    .hive
                    .as_ref()
                    .and_then(|h| {
                        h.with_state(|s| s.sessions.get(&id).map(crate::hivemind::session_name))
                    })
                    .unwrap_or_default();
                self.palette.open_prompt(crate::palette::Prompt::RenameSession(id), name);
            }
            MenuAction::SplitSession(id, dir) => self.open_hive_session_in(id, Some(dir)),
            MenuAction::TerminateAsk(id) => {
                self.palette.open_prompt(crate::palette::Prompt::Terminate(id), String::new());
            }
            MenuAction::CloseSpace(id) => {
                self.palette.open_prompt(crate::palette::Prompt::CloseSpace(id), String::new());
            }
        }
        self.request_redraw();
    }

    /// Right-click: a menu for the tab or Hivemind session under the mouse.
    fn open_context_menu(&mut self, px: f32, py: f32) {
        let Some(r) = self.renderer.as_ref() else { return };
        let mut items: Vec<(&'static str, MenuAction)> = Vec::new();
        if py <= TAB_BAR_H {
            if let Some(idx) = r
                .last_tab_rects
                .iter()
                .position(|rect| rect.contains(px, py))
                .and_then(|p| self.shown_tabs.get(p).copied())
            {
                self.select_tab(idx);
                let id = self.tabs[idx].id;
                items.push(("Rename", MenuAction::RenameTab(id)));
                items.push(("Split right", MenuAction::SplitRight));
                items.push(("Split below", MenuAction::SplitDown));
                if self.hive_usable() {
                    items.push(("Split right with…", MenuAction::SplitWith(SplitDir::Horizontal)));
                    items.push(("Split below with…", MenuAction::SplitWith(SplitDir::Vertical)));
                }
                items.push(("New tab", MenuAction::NewTab));
                items.push(("Close tab", MenuAction::CloseTab(id)));
                if self.tabs.len() > 1 {
                    items.push(("Close other tabs", MenuAction::CloseOtherTabs(id)));
                }
            } else {
                items.push(("New tab", MenuAction::NewTab));
            }
        } else if self.hivemind_open && px <= crate::renderer::hivemind_sidebar_w() {
            match r
                .last_hivemind_hits
                .iter()
                .find(|(_, rect)| rect.contains(px, py))
                .map(|(h, _)| *h)
            {
                Some(SidebarHit::Session(id)) => {
                    items.push(("Open", MenuAction::OpenSession(id)));
                    items.push(("Rename", MenuAction::RenameSession(id)));
                    items.push(("Split right", MenuAction::SplitSession(id, SplitDir::Horizontal)));
                    items.push(("Split below", MenuAction::SplitSession(id, SplitDir::Vertical)));
                    items.push(("Terminate…", MenuAction::TerminateAsk(id)));
                }
                Some(SidebarHit::Space(id)) => {
                    items.push(("Open", MenuAction::OpenSpace(id)));
                    items.push(("New terminal here", MenuAction::NewTerminalIn(id)));
                    items.push(("Rename", MenuAction::RenameSpace(id)));
                    items.push(("Move up", MenuAction::MoveSpace(id, -1)));
                    items.push(("Move down", MenuAction::MoveSpace(id, 1)));
                    items.push(("Close space…", MenuAction::CloseSpace(id)));
                }
                _ => {}
            }
        } else {
            items.push(("Split right", MenuAction::SplitRight));
            items.push(("Split down", MenuAction::SplitDown));
            items.push(("New tab", MenuAction::NewTab));
        }
        self.context_menu = (!items.is_empty()).then_some(ContextMenu { x: px, y: py, items });
        self.request_redraw();
    }

    fn focus_next_pane(&mut self) {
        let tab = &mut self.tabs[self.active_tab];
        let mut ids = Vec::new();
        tab.split_tree.pane_ids(&mut ids);
        if ids.len() <= 1 {
            return;
        }
        if let Some(pos) = ids.iter().position(|&id| id == tab.focused_pane) {
            tab.focused_pane = ids[(pos + 1) % ids.len()];
        }
    }

    fn open_fuzzy_search(&mut self) {
        let focused = self.focused_pane();
        if let Some(pane) = self.panes.get(&focused) {
            let entries = pane.collect_searchable_lines();
            self.palette.open = false;
            self.smart_install.close();
            self.search.open_with(entries);
        }
    }

    fn execute_palette_action(&mut self, action: PaletteAction, event_loop: &ActiveEventLoop) {
        match action {
            PaletteAction::PromptSubmit
            | PaletteAction::PromptCancel
            | PaletteAction::PromptPick(_) => {}
            PaletteAction::HiveNewWith => self.pick_new_with(Place::Tab, false),
            PaletteAction::HiveSplitRightWith => self.pick_new_with(Place::Right, false),
            PaletteAction::HiveSplitDownWith => self.pick_new_with(Place::Down, false),
            PaletteAction::HiveWorktreeTerminal => self.new_worktree_terminal(),
            PaletteAction::HiveSearchSessions => self.search_sessions(),
            PaletteAction::HiveRestore => self.restore_sessions(),
            PaletteAction::HiveNextSpace => self.step_space(1),
            PaletteAction::HivePrevSpace => self.step_space(-1),
            PaletteAction::HiveMoveSpaceUp => {
                if let Some(id) = self.shown_space.or_else(|| self.current_space()) {
                    self.move_space(id, -1);
                }
            }
            PaletteAction::HiveMoveSpaceDown => {
                if let Some(id) = self.shown_space.or_else(|| self.current_space()) {
                    self.move_space(id, 1);
                }
            }
            PaletteAction::HiveSidebarTree => {
                self.config.hive_sidebar_tree = !self.config.hive_sidebar_tree;
                self.config.save();
                self.show_toast(if self.config.hive_sidebar_tree {
                    "Sidebar: agents under their spaces"
                } else {
                    "Sidebar: separate AGENTS list"
                });
            }
            PaletteAction::HiveRenameTab => {
                let id = self.tabs.get(self.active_tab).map(|t| t.id);
                if let Some(id) = id {
                    self.run_menu_action(MenuAction::RenameTab(id), event_loop);
                }
            }
            PaletteAction::HiveRename => {
                if let Some(sid) = self.hive_session_of(self.focused_pane()) {
                    self.run_menu_action(MenuAction::RenameSession(sid), event_loop);
                } else {
                    self.show_toast("Not a Hive session");
                }
            }
            PaletteAction::HiveRenameSpace => {
                if let Some(id) = self.shown_space.or_else(|| self.current_space()) {
                    self.run_menu_action(MenuAction::RenameSpace(id), event_loop);
                }
            }
            PaletteAction::HiveCloseSpace => {
                if let Some(id) = self.shown_space.or_else(|| self.current_space()) {
                    self.run_menu_action(MenuAction::CloseSpace(id), event_loop);
                }
            }
            PaletteAction::HiveRunTask => self.pick_task(),
            PaletteAction::HiveLayout => self.pick_layout(),
            PaletteAction::HiveNotes => self.open_notes(),
            PaletteAction::HiveSettings => self.open_hive_settings(),
            PaletteAction::HiveHelp => self.show_help(),
            PaletteAction::HiveReview => self.open_review(false),
            PaletteAction::HivePullRequest => self.open_review(true),
            PaletteAction::HiveUsage => self.open_usage(),
            PaletteAction::NewTab => self.new_tab(),
            PaletteAction::NextTab => self.next_tab(),
            PaletteAction::ToggleOverview => {
                self.overview_open = !self.overview_open;
            }
            PaletteAction::ToggleHivemind => {
                self.toggle_hivemind();
            }
            PaletteAction::ToggleEditor => {
                if self.editor.open {
                    self.editor.open = false;
                } else {
                    self.editor.open_scratch();
                }
            }
            PaletteAction::ToggleBrowser => {
                self.open_browser();
            }
            PaletteAction::StopVideo => {
                let id = self.focused_pane();
                self.stop_video_for_pane(id);
                self.show_toast("Stopped video playback");
            }
            PaletteAction::TogglePaneZoom => {
                self.toggle_pane_zoom();
            }
            PaletteAction::ToggleBroadcast => {
                self.toggle_broadcast();
            }
            PaletteAction::EqualizePanes => {
                self.equalize_panes();
            }
            PaletteAction::SwapNextPane => {
                self.swap_next_pane();
            }
            PaletteAction::LayoutDev3 => {
                self.apply_layout_dev3();
            }
            PaletteAction::LayoutQuad2x2 => {
                self.apply_layout_quad();
            }
            PaletteAction::SpawnAgentWorktree(agent) => {
                self.spawn_agent_worktree(agent);
            }
            PaletteAction::SpawnAgent(agent) => self.spawn_hive_agent(agent, false),
            PaletteAction::HiveTakeControl => self.hive_take_control(),
            PaletteAction::HiveTerminate => self.hive_terminate_focused(),
            PaletteAction::HiveOpenBoard => self.open_hive_board(),
            PaletteAction::HiveNewSpace => self.new_hive_space(),
            PaletteAction::SplitHorizontal => self.split_focused(SplitDir::Horizontal),
            PaletteAction::SplitVertical => self.split_focused(SplitDir::Vertical),
            PaletteAction::ClosePane => self.user_close_pane(self.focused_pane(), event_loop),
            PaletteAction::NextPane => self.focus_next_pane(),
            PaletteAction::OpenFuzzySearch => self.open_fuzzy_search(),
            PaletteAction::OpenSmartInstall => {
                self.palette.open = false;
                self.search.close();
                self.smart_install.toggle();
            }
            PaletteAction::EnableAutoInstallHook => {
                if let Some(pane) = self.panes.get(&self.focused_pane()) {
                    pane.send_bytes(build_auto_install_hook_snippet().as_bytes().to_vec());
                }
            }
            PaletteAction::CopyLastBlock => self.copy_last_block(),
            PaletteAction::ZoomIn => self.adjust_zoom(1.0),
            PaletteAction::ZoomOut => self.adjust_zoom(-1.0),
            PaletteAction::ZoomReset => self.reset_zoom(),
            PaletteAction::CycleShader => {
                self.config.shader = self.config.shader.next();
                self.shader_changed();
                self.config.save();
                self.show_toast(format!("Shader: {}", self.config.shader.label()));
            }
            PaletteAction::LoadCustomShader => self.load_custom_shader(),
            PaletteAction::SetShader(preset) => {
                self.config.shader = preset;
                self.shader_changed();
                self.config.save();
                self.show_toast(format!("Shader: {}", preset.label()));
            }
            PaletteAction::SetTheme(name) => {
                self.pick_theme(name);
                self.show_toast(format!("Theme: {name}"));
            }
            PaletteAction::TogglePhysicsCursor => {
                self.config.physics_cursor = !self.config.physics_cursor;
                self.config.save();
                self.show_toast(format!(
                    "Physics Cursor: {}",
                    if self.config.physics_cursor { "ON" } else { "OFF" }
                ));
            }
            PaletteAction::ToggleCommandBlocks => {
                self.config.command_blocks = !self.config.command_blocks;
                self.config.save();
                self.show_toast(format!(
                    "Command Blocks: {}",
                    if self.config.command_blocks { "ON" } else { "OFF" }
                ));
            }
            PaletteAction::ToggleArcadeMode => {
                self.config.arcade_mode = !self.config.arcade_mode;
                self.config.save();
                self.show_toast(format!(
                    "Arcade WPM/Combo: {}",
                    if self.config.arcade_mode { "ON" } else { "OFF" }
                ));
            }
            PaletteAction::ToggleErrorShake => {
                self.config.error_shake = !self.config.error_shake;
                self.config.save();
                self.show_toast(format!(
                    "Error Screen Shake: {}",
                    if self.config.error_shake { "ON" } else { "OFF" }
                ));
            }
            PaletteAction::ToggleCommandFx => {
                self.config.command_fx = !self.config.command_fx;
                self.config.save();
                self.show_toast(format!(
                    "Command FX: {}",
                    if self.config.command_fx { "ON" } else { "OFF" }
                ));
            }
            PaletteAction::TriggerScreensaver => {
                self.manual_screensaver = true;
            }
            PaletteAction::ToggleShitshow => {
                self.toggle_shitshow();
            }
            PaletteAction::ReloadConfig => {
                self.config = Config::load();
                self.theme = self.config.active_theme();
                if let Some(r) = self.renderer.as_mut() {
                    r.update_metrics(&self.config);
                }
                self.relayout_active_tab();
                self.show_toast("Config reloaded");
            }
            PaletteAction::CopySelection => self.copy_selection(),
            PaletteAction::PasteClipboard => self.paste_clipboard(),
        }
        self.request_redraw();
    }

    fn copy_selection(&self) {
        if let Some(pane) = self.panes.get(&self.focused_pane()) {
            if let Some(text) = pane.selection_text() {
                crate::clip::set(&text);
            }
        }
    }

    fn copy_last_block(&mut self) {
        let text = self
            .panes
            .get(&self.focused_pane())
            .and_then(|p| p.last_block_text());
        if let Some(text) = text {
            crate::clip::set(&text);
            self.show_toast("Copied last block output");
        }
    }

    fn adjust_zoom(&mut self, delta: f32) {
        self.config.font_size = (self.config.font_size + delta).clamp(8.0, 36.0);
        self.config.save();
        if let Some(r) = self.renderer.as_mut() {
            r.update_metrics(&self.config);
        }
        self.relayout_active_tab();
        self.show_toast(format!("Font: {}px", self.config.font_size));
    }

    fn reset_zoom(&mut self) {
        self.config.font_size = Config::default().font_size;
        self.config.save();
        if let Some(r) = self.renderer.as_mut() {
            r.update_metrics(&self.config);
        }
        self.relayout_active_tab();
        self.show_toast(format!("Font reset: {}px", self.config.font_size));
    }

    fn load_custom_shader(&mut self) {
        let Some(path) = dirs::config_dir().map(|d| d.join("steezy").join("shaders").join("custom.wgsl")) else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(src) => {
                if let Some(r) = self.renderer.as_mut() {
                    r.load_custom_shader(&src);
                    self.config.shader = ShaderPreset::Custom;
                }
                self.show_toast("Loaded custom.wgsl");
            }
            Err(e) => {
                log::warn!("Could not read custom shader at {:?}: {e}", path);
                self.show_toast("No custom.wgsl found");
            }
        }
    }

    fn paste_clipboard(&self) {
        {
            if let Some(text) = crate::clip::get() {
                if let Some(pane) = self.panes.get(&self.focused_pane()) {
                    let bracketed = pane.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
                    if bracketed {
                        pane.send_bytes(b"\x1b[200~".to_vec());
                        pane.send_bytes(text.into_bytes());
                        pane.send_bytes(b"\x1b[201~".to_vec());
                    } else {
                        pane.send_bytes(text.into_bytes());
                    }
                }
            }
        }
    }

    fn request_redraw(&self) {
        if let Some(w) = self.window.as_ref() {
            w.request_redraw();
        }
    }

    fn answer_prompt(&mut self, prompt: crate::palette::Prompt, typed: String) {
        use crate::palette::Prompt;
        if let Prompt::RenameTab(id) = prompt {
            if let Some(i) = self.tab_index(id) {
                let tab = &mut self.tabs[i];
                tab.named = !typed.is_empty();
                if !typed.is_empty() {
                    tab.title = typed;
                }
            }
            self.request_redraw();
            return;
        }
        let Some(h) = self.hive.as_ref() else { return };
        match prompt {
            Prompt::RenameTab(_) | Prompt::Pick => {}
            Prompt::RenameSpace(id) => {
                if !typed.is_empty() {
                    h.rename_space(id, typed);
                }
            }
            Prompt::RenameSession(id) => h.rename_session(id, typed),
            Prompt::Terminate(id) => {
                h.kill(id);
                self.show_toast(format!("Hivemind: terminating session {id}"));
            }
            Prompt::CloseSpace(id) => {
                h.close_space(id);
                if self.shown_space == Some(id) {
                    self.shown_space = None;
                }
                self.show_toast("Hivemind: closing space".to_string());
            }
        }
        self.request_redraw();
    }

    fn handle_palette_key(&mut self, event: &winit::event::KeyEvent, event_loop: &ActiveEventLoop) {
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.palette.open = false;
                self.palette.prompt = None;
            }
            Key::Named(NamedKey::ArrowUp) => self.palette.move_selection(-1),
            Key::Named(NamedKey::ArrowDown) => self.palette.move_selection(1),
            Key::Named(NamedKey::Enter) => {
                let prompt = self.palette.prompt.take();
                let typed = self.palette.query.trim().to_string();
                let action = self.palette.confirm();
                if let Some(PaletteAction::PromptPick(i)) = action {
                    let picks = std::mem::take(&mut self.pick);
                    if let Some(p) = picks.into_iter().nth(i) {
                        self.run_pick(p);
                    }
                } else if let Some(prompt) = prompt {
                    if action == Some(PaletteAction::PromptSubmit) {
                        self.answer_prompt(prompt, typed);
                    }
                } else if let Some(action) = action {
                    self.execute_palette_action(action, event_loop);
                }
            }
            Key::Named(NamedKey::Backspace) => {
                self.palette.query.pop();
                self.palette.selected = 0;
            }
            _ => {
                if let Some(text) = &event.text {
                    for ch in text.chars() {
                        if !ch.is_control() {
                            self.palette.query.push(ch);
                            self.palette.selected = 0;
                        }
                    }
                }
            }
        }
        self.request_redraw();
    }

    fn handle_search_key(&mut self, event: &winit::event::KeyEvent) {
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => self.search.close(),
            Key::Named(NamedKey::ArrowUp) => self.search.move_selection(-1),
            Key::Named(NamedKey::ArrowDown) => self.search.move_selection(1),
            Key::Named(NamedKey::Enter) => {
                if let Some(entry) = self.search.selected_entry() {
                    if let Some(pane) = self.panes.get(&self.focused_pane()) {
                        pane.scroll_to_line(entry.line_idx);
                    }
                }
                self.search.close();
            }
            Key::Named(NamedKey::Tab) => {
                if let Some(entry) = self.search.selected_entry() {
                    if let Some(pane) = self.panes.get(&self.focused_pane()) {
                        pane.send_bytes(entry.text.trim().as_bytes().to_vec());
                    }
                }
                self.search.close();
            }
            Key::Named(NamedKey::Backspace) => {
                self.search.query.pop();
                self.search.selected = 0;
            }
            _ => {
                if let Some(text) = &event.text {
                    for ch in text.chars() {
                        if !ch.is_control() {
                            self.search.query.push(ch);
                            self.search.selected = 0;
                        }
                    }
                }
            }
        }
        self.request_redraw();
    }

    fn handle_smart_install_key(&mut self, event: &winit::event::KeyEvent) {
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => self.smart_install.close(),
            Key::Named(NamedKey::Enter) => {
                if let Some(cmd) = build_smart_install_command(&self.smart_install.query) {
                    if let Some(pane) = self.panes.get(&self.focused_pane()) {
                        pane.send_bytes(cmd.into_bytes());
                    }
                }
                self.smart_install.close();
            }
            Key::Named(NamedKey::Backspace) => {
                self.smart_install.query.pop();
            }
            _ => {
                if let Some(text) = &event.text {
                    for ch in text.chars() {
                        if !ch.is_control() {
                            self.smart_install.query.push(ch);
                        }
                    }
                }
            }
        }
        self.request_redraw();
    }

    fn handle_terminal_key(&mut self, event: &winit::event::KeyEvent, event_loop: &ActiveEventLoop) {
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        let alt = self.modifiers.alt_key();

        // Omarchy's universal clipboard: Super+C / Super+V arrive as
        // Ctrl+Insert / Shift+Insert.
        if let PhysicalKey::Code(KeyCode::Insert) = event.physical_key {
            if ctrl && !shift {
                self.copy_selection();
                return;
            }
            if shift && !ctrl {
                self.paste_clipboard();
                return;
            }
        }

        if alt && !ctrl {
            if let PhysicalKey::Code(code) = event.physical_key {
                let idx = match code {
                    KeyCode::Digit1 => Some(0),
                    KeyCode::Digit2 => Some(1),
                    KeyCode::Digit3 => Some(2),
                    KeyCode::Digit4 => Some(3),
                    KeyCode::Digit5 => Some(4),
                    KeyCode::Digit6 => Some(5),
                    KeyCode::Digit7 => Some(6),
                    KeyCode::Digit8 => Some(7),
                    KeyCode::Digit9 => Some(8),
                    _ => None,
                };
                if let Some(i) = idx {
                    if self.hivemind_open {
                        if let Some(id) = self.agent_by_number(i + 1) {
                            self.open_hive_session(id);
                        }
                    } else if let Some(&tab) = self.visible_tabs().get(i) {
                        self.select_tab(tab);
                    }
                    self.request_redraw();
                    return;
                }
                // Hive's keys: Alt+↑/↓ switch spaces, Alt+←/→ switch tabs.
                if self.hivemind_open {
                    match code {
                        KeyCode::ArrowUp => return self.step_space(-1),
                        KeyCode::ArrowDown => return self.step_space(1),
                        KeyCode::ArrowLeft => return self.step_tab(-1),
                        KeyCode::ArrowRight => return self.step_tab(1),
                        _ => {}
                    }
                }
                let dir = match code {
                    KeyCode::ArrowLeft => Some(FocusDir::Left),
                    KeyCode::ArrowRight => Some(FocusDir::Right),
                    KeyCode::ArrowUp => Some(FocusDir::Up),
                    KeyCode::ArrowDown => Some(FocusDir::Down),
                    _ => None,
                };
                if let Some(d) = dir {
                    self.focus_direction(d);
                    return;
                }
            }
        }

        // Font Zoom (Ctrl+=, Ctrl+-, Ctrl+0)
        if ctrl && !shift {
            if let PhysicalKey::Code(code) = event.physical_key {
                match code {
                    KeyCode::Equal => {
                        self.adjust_zoom(1.0);
                        self.request_redraw();
                        return;
                    }
                    KeyCode::Minus => {
                        self.adjust_zoom(-1.0);
                        self.request_redraw();
                        return;
                    }
                    KeyCode::Digit0 => {
                        self.reset_zoom();
                        self.request_redraw();
                        return;
                    }
                    _ => {}
                }
            }
        }

        // Steezy global shortcuts (Ctrl+Shift+...)
        if ctrl && shift {
            if let PhysicalKey::Code(code) = event.physical_key {
                match code {
                    KeyCode::Space => {
                        self.overview_open = !self.overview_open;
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyH => {
                        self.toggle_hivemind();
                        return;
                    }
                    KeyCode::KeyA => {
                        self.hive_take_control();
                        return;
                    }
                    KeyCode::KeyO => {
                        if self.editor.open {
                            self.editor.open = false;
                        } else {
                            self.editor.open_scratch();
                        }
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyG => {
                        self.open_browser();
                        return;
                    }
                    KeyCode::Equal => {
                        self.equalize_panes();
                        return;
                    }
                    KeyCode::KeyZ => {
                        self.toggle_pane_zoom();
                        return;
                    }
                    KeyCode::KeyM => {
                        self.toggle_broadcast();
                        return;
                    }
                    KeyCode::KeyB => {
                        self.copy_last_block();
                        return;
                    }
                    KeyCode::ArrowUp => {
                        if let Some(pane) = self.panes.get(&self.focused_pane()) {
                            pane.jump_prev_block();
                            self.request_redraw();
                        }
                        return;
                    }
                    KeyCode::ArrowDown => {
                        if let Some(pane) = self.panes.get(&self.focused_pane()) {
                            pane.jump_next_block();
                            self.request_redraw();
                        }
                        return;
                    }
                    KeyCode::KeyP => {
                        self.search.close();
                        self.smart_install.close();
                        self.palette.toggle();
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyF => {
                        self.open_fuzzy_search();
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyI => {
                        self.palette.open = false;
                        self.search.close();
                        self.smart_install.toggle();
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyT => {
                        self.new_tab();
                        self.request_redraw();
                        return;
                    }
                    KeyCode::Tab => {
                        self.next_tab();
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyS => {
                        self.config.shader = self.config.shader.next();
                self.shader_changed();
                        self.config.save();
                        self.show_toast(format!("Shader: {}", self.config.shader.label()));
                        return;
                    }
                    KeyCode::KeyD => {
                        self.split_focused(SplitDir::Horizontal);
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyE => {
                        self.split_focused(SplitDir::Vertical);
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyW => {
                        self.user_close_pane(self.focused_pane(), event_loop);
                        self.request_redraw();
                        return;
                    }
                    KeyCode::BracketRight => {
                        self.focus_next_pane();
                        self.request_redraw();
                        return;
                    }
                    KeyCode::KeyC => {
                        self.copy_selection();
                        return;
                    }
                    KeyCode::KeyV => {
                        self.paste_clipboard();
                        return;
                    }
                    _ => {}
                }
            }
        }

        let focused = self.focused_pane();
        let (app_cursor, kitty_disambiguate, alt_screen) = {
            let Some(pane) = self.panes.get(&focused) else {
                return;
            };
            let mode = *pane.term.lock().mode();
            (
                mode.contains(TermMode::APP_CURSOR),
                mode.contains(TermMode::DISAMBIGUATE_ESC_CODES),
                mode.contains(TermMode::ALT_SCREEN),
            )
        };
        let bytes = encode_key_event(event, self.modifiers, app_cursor, kitty_disambiguate);
        if !bytes.is_empty() {
            if !alt_screen {
                if bytes == b"\r" {
                    let word = self.typed_line.clone();
                    self.typed_line.clear();
                    if self.try_magic_keyword(&word) {
                        if let Some(pane) = self.panes.get(&focused) {
                            pane.send_bytes(b"\x15".to_vec()); // Ctrl+U clears the line cleanly
                        }
                        return;
                    }
                    if self.config.command_fx {
                        if let Some(burst) = match_command_fx(&word) {
                            self.fx_kind = burst.fx_kind;
                            self.fx_pulse = 1.0;
                            self.error_pulse = self.error_pulse.max(burst.error_pulse);
                            self.success_pulse = self.success_pulse.max(burst.success_pulse);
                            self.show_toast(burst.toast);
                        }
                    }
                } else if bytes == b"\x7f" {
                    self.typed_line.pop();
                } else if bytes == b"\x03" || bytes == b"\x15" {
                    self.typed_line.clear();
                } else if bytes.iter().all(|&b| (0x20..0x7f).contains(&b)) {
                    if let Ok(s) = std::str::from_utf8(&bytes) {
                        if self.typed_line.len() < 64 {
                            self.typed_line.push_str(s);
                        }
                    }
                }
            } else {
                self.typed_line.clear();
            }

            if self.broadcast_input {
                let mut ids = Vec::new();
                self.tabs[self.active_tab].split_tree.pane_ids(&mut ids);
                for id in ids {
                    if let Some(p) = self.panes.get_mut(&id) {
                        if bytes == b"\r" {
                            p.record_enter();
                        }
                        p.clear_selection();
                        p.send_bytes(bytes.clone());
                    }
                }
            } else if let Some(pane) = self.panes.get_mut(&focused) {
                if bytes == b"\r" {
                    pane.record_enter();
                }
                pane.clear_selection();
                pane.send_bytes(bytes);
            }
            self.arcade.record_keystroke(Instant::now());
            self.keystroke_pulse = 1.0;
            self.request_redraw();
        }
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = WindowAttributes::default()
            .with_title(self.app_id.as_deref().unwrap_or("steezy"))
            .with_inner_size(winit::dpi::LogicalSize::new(1220.0, 780.0));
        #[cfg(target_os = "linux")]
        {
            // Without a class, Hyprland/Omarchy window rules can't match us.
            use winit::platform::wayland::WindowAttributesExtWayland;
            let app_id = self.app_id.as_deref().unwrap_or("steezy");
            attrs = attrs.with_name(app_id, app_id);
        }
        if let Some(icon) = load_window_icon() {
            attrs = attrs.with_window_icon(Some(icon));
        }
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("create steezy window"),
        );
        let size = window.inner_size();
        let renderer = Renderer::new(window.clone(), &self.config);
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.spawn_initial_pane(size.width, size.height);
        if let Some(path) = self.initial_play.take() {
            let id = self.focused_pane();
            self.start_video_for_pane(id, &path);
        }
        self.request_redraw();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Wakeup(id) => {
                for (idx, tab) in self.tabs.iter_mut().enumerate() {
                    if idx != self.active_tab {
                        let mut ids = Vec::new();
                        tab.split_tree.pane_ids(&mut ids);
                        if ids.contains(&id) {
                            tab.has_activity = true;
                        }
                    }
                }
                self.request_redraw();
            }
            AppEvent::Title(id, title) => {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.title = title.clone();
                }
                for tab in &mut self.tabs {
                    if tab.focused_pane == id && !tab.named {
                        tab.title = title.clone();
                    }
                }
                if id == self.focused_pane() {
                    if let Some(w) = self.window.as_ref() {
                        w.set_title(&format!("steezy — {title}"));
                    }
                }
            }
            AppEvent::ClipboardStore(text) => crate::clip::set(&text),
            AppEvent::Osc133(id, marker, arg) => {
                if let Some(pane) = self.panes.get_mut(&id) {
                    let line = pane.term.lock().grid().cursor.point.line.0;
                    if let Some(code) = pane.blocks.on_osc133(marker, arg.as_deref(), line) {
                        pane.last_exit_code = Some(code);
                        if code == 0 {
                            self.success_pulse = 1.0;
                        } else {
                            self.error_pulse = 1.0;
                        }
                    }
                    self.request_redraw();
                }
            }
            AppEvent::KittyGfx(id, ev) => {
                if let Some(pane) = self.panes.get_mut(&id) {
                    let (col, row) = {
                        let t = pane.term.lock();
                        let p = t.grid().cursor.point;
                        let off = t.grid().display_offset() as i32;
                        (p.column.0, (p.line.0 + off).max(0) as usize)
                    };
                    pane.kitty_images.apply(ev, col, row);
                    self.request_redraw();
                }
            }
            AppEvent::Osc999(id, act) => match act {
                Osc999Action::PlayVideo(path) => {
                    self.start_video_for_pane(id, &path);
                }
                Osc999Action::StopVideo => {
                    self.stop_video_for_pane(id);
                }
                Osc999Action::Browse(url) => {
                    if !self.open_web_tab(Some(&url)) {
                        self.browser.navigate(&url, self.proxy.clone());
                    }
                    self.request_redraw();
                }
            },
            AppEvent::VideoFrame(id, img) => {
                if let Some(pane) = self.panes.get_mut(&id) {
                    pane.kitty_images.images.insert(VIDEO_IMAGE_ID, img);
                    if !pane
                        .kitty_images
                        .placements
                        .iter()
                        .any(|p| p.image_id == VIDEO_IMAGE_ID)
                    {
                        let (col, row) = {
                            let t = pane.term.lock();
                            let p = t.grid().cursor.point;
                            let off = t.grid().display_offset() as i32;
                            (p.column.0, (p.line.0 + off).max(0) as usize)
                        };
                        pane.kitty_images.placements.push(ImagePlacement {
                            image_id: VIDEO_IMAGE_ID,
                            col,
                            row,
                            cols: 64,
                            rows: 20,
                        });
                    }
                    self.request_redraw();
                }
            }
            AppEvent::BrowserLoaded(url, page) => {
                self.browser.apply_loaded(url, page);
                self.request_redraw();
            }
            AppEvent::OscExtra(id, extra) => {
                match extra {
                    OscExtraEvent::Cwd(path) => {
                        if let Some(pane) = self.panes.get_mut(&id) {
                            pane.cwd = Some(path);
                        }
                    }
                    OscExtraEvent::Progress(st) => {
                        if let Some(pane) = self.panes.get_mut(&id) {
                            pane.progress = st;
                            pane.progress_at = if st == ProgressState::None {
                                None
                            } else {
                                Some(Instant::now())
                            };
                        }
                        self.request_redraw();
                    }
                    OscExtraEvent::Notify(title, body) => {
                        let msg = if body.is_empty() {
                            title
                        } else {
                            format!("{title}: {body}")
                        };
                        self.show_toast(msg);
                    }
                    OscExtraEvent::UserVar(name, val) => {
                        if let Some(pane) = self.panes.get_mut(&id) {
                            pane.user_vars.insert(name, val);
                        }
                        self.request_redraw();
                    }
                    OscExtraEvent::Badge(badge) => {
                        if let Some(pane) = self.panes.get_mut(&id) {
                            pane.badge_format = badge;
                        }
                        self.request_redraw();
                    }
                    OscExtraEvent::ClearScrollback => {
                        if let Some(pane) = self.panes.get(&id) {
                            pane.term.lock().grid_mut().clear_history();
                        }
                        self.request_redraw();
                    }
                    OscExtraEvent::RequestAttention(kind) => {
                        if kind.eq_ignore_ascii_case("fireworks") {
                            self.fx_kind = 3.0;
                            self.fx_pulse = 1.0;
                        } else if !kind.eq_ignore_ascii_case("no") {
                            self.show_toast("Attention requested");
                        }
                        self.request_redraw();
                    }
                }
            }
            AppEvent::Exit(id) => {
                self.close_pane(id, event_loop);
                self.request_redraw();
            }
            AppEvent::Hive(ev) => {
                match ev {
                    HiveEvent::Changed => {}
                    HiveEvent::Notice(msg) => self.show_toast(msg),
                    HiveEvent::PaneEnded(pane) => {
                        if self.panes.contains_key(&pane) {
                            self.close_pane(pane, event_loop);
                        }
                    }
                    HiveEvent::CreateFailed(pane) => {
                        // Never quit steezy over a session that didn't start.
                        if self.panes.len() == 1 && self.panes.contains_key(&pane) {
                            let (cols, rows) = (self.panes[&pane].size.cols, self.panes[&pane].size.rows);
                            if let Ok(local) = self.spawn_pane_with_banner(pane, cols, rows, None) {
                                self.panes.insert(pane, local);
                            }
                        } else if self.panes.contains_key(&pane) {
                            self.close_pane(pane, event_loop);
                        }
                    }
                    HiveEvent::LinkLost(panes) => {
                        // Keep the layout: swap each dead pane for a local shell.
                        let mut swapped = 0;
                        for id in panes {
                            let Some(old) = self.panes.get(&id) else { continue };
                            let (cols, rows) = (old.size.cols, old.size.rows);
                            if let Ok(pane) = self.spawn_pane_with_banner(id, cols, rows, None) {
                                self.panes.insert(id, pane);
                                swapped += 1;
                            }
                        }
                        let why = self
                            .hive
                            .as_ref()
                            .and_then(|h| {
                                h.with_state(|s| match &s.status {
                                    Some(LinkStatus::Failed(e)) => Some(e.clone()),
                                    _ => None,
                                })
                            })
                            .unwrap_or_else(|| "connection lost".into());
                        if swapped > 0 {
                            self.show_toast(format!(
                                "hived unavailable ({why}); {swapped} pane(s) now local shells"
                            ));
                        } else {
                            self.show_toast(format!("hived unavailable: {why}"));
                        }
                        self.relayout_active_tab();
                    }
                }
                self.request_redraw();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        self.sync_browser_tab();
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(r) = self.renderer.as_mut() {
                    r.resize(size.width, size.height);
                }
                self.relayout_active_tab();
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && self.hive_splash.take().is_some() {
                    self.request_redraw();
                }
                if event.state == ElementState::Pressed && self.context_menu.is_some() {
                    self.context_menu = None;
                    self.request_redraw();
                    if matches!(event.logical_key, Key::Named(NamedKey::Escape)) {
                        return;
                    }
                }
                if event.state == ElementState::Pressed {
                    self.last_activity = Instant::now();
                    if self.manual_screensaver {
                        self.manual_screensaver = false;
                        self.request_redraw();
                        return;
                    }
                    if self.palette.open {
                        self.handle_palette_key(&event, event_loop);
                    } else if self.search.open {
                        self.handle_search_key(&event);
                    } else if self.smart_install.open {
                        self.handle_smart_install_key(&event);
                    } else if self.browser.open && !self.browser_passthrough(&event) {
                        self.handle_browser_key(&event);
                    } else if self.editor.open {
                        let ctrl = self.modifiers.control_key();
                        let shift = self.modifiers.shift_key();
                        if ctrl && shift {
                            if let PhysicalKey::Code(KeyCode::KeyP) = event.physical_key {
                                self.palette.toggle();
                                self.request_redraw();
                                return;
                            }
                            if let PhysicalKey::Code(KeyCode::KeyS) = event.physical_key {
                                self.config.shader = self.config.shader.next();
                self.shader_changed();
                                self.show_toast(format!("Shader: {}", self.config.shader.label()));
                                return;
                            }
                            if let PhysicalKey::Code(KeyCode::KeyO) = event.physical_key {
                                self.editor.open = false;
                                if self.standalone_editor {
                                    event_loop.exit();
                                }
                                self.request_redraw();
                                return;
                            }
                        }
                        let (ch, special) = match &event.logical_key {
                            Key::Named(NamedKey::Escape) => (None, EditorKey::Escape),
                            Key::Named(NamedKey::Enter) => (None, EditorKey::Enter),
                            Key::Named(NamedKey::Backspace) => (None, EditorKey::Backspace),
                            Key::Named(NamedKey::Tab) => (None, EditorKey::Tab),
                            Key::Named(NamedKey::ArrowLeft) => (None, EditorKey::Left),
                            Key::Named(NamedKey::ArrowRight) => (None, EditorKey::Right),
                            Key::Named(NamedKey::ArrowUp) => (None, EditorKey::Up),
                            Key::Named(NamedKey::ArrowDown) => (None, EditorKey::Down),
                            _ => {
                                let c = event
                                    .text
                                    .as_deref()
                                    .and_then(|s| s.chars().next())
                                    .or_else(|| match &event.logical_key {
                                        Key::Character(s) => s.chars().next(),
                                        _ => None,
                                    });
                                (c, EditorKey::Char)
                            }
                        };
                        let should_close = self.editor.handle_key(ch, special, ctrl);
                        self.arcade.record_keystroke(Instant::now());
                        self.keystroke_pulse = 1.0;
                        if should_close && self.standalone_editor {
                            event_loop.exit();
                        }
                        self.request_redraw();
                    } else if self.overview_open {
                        if matches!(event.logical_key, Key::Named(NamedKey::Escape | NamedKey::Enter)) {
                            self.overview_open = false;
                            self.request_redraw();
                        } else if let Key::Character(s) = &event.logical_key {
                            if let Some(idx) = s.chars().next().and_then(|c| c.to_digit(10)) {
                                if idx >= 1 {
                                    self.select_tab((idx - 1) as usize);
                                    self.overview_open = false;
                                    self.request_redraw();
                                }
                            }
                        }
                    } else {
                        self.handle_terminal_key(&event, event_loop);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.last_activity = Instant::now();
                if self.manual_screensaver {
                    self.manual_screensaver = false;
                    self.request_redraw();
                }
                let was_in_tabs = self.cursor_pos_px.1 as f32 <= TAB_BAR_H + 4.0;
                self.cursor_pos_px = (position.x, position.y);
                // Hover highlights on tabs and in an open menu.
                if self.context_menu.is_some()
                    || was_in_tabs
                    || position.y as f32 <= TAB_BAR_H + 4.0
                {
                    self.request_redraw();
                }
                // Drags and motion for apps that asked for them.
                {
                    let id = self.focused_pane();
                    let (px, py) = (position.x as f32, position.y as f32);
                    let mode = self.panes.get(&id).map(|p| *p.term.lock().mode());
                    if let Some(mode) = mode {
                        let want = match self.mouse_report_btn {
                            Some(b) if mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) => Some(32 + b),
                            None if mode.contains(TermMode::MOUSE_MOTION) && py > TAB_BAR_H => Some(35),
                            _ => None,
                        };
                        if let Some(code) = want {
                            if self.mouse_goes_to_app(id) || self.mouse_report_btn.is_some() {
                                if let Some((id, col, row)) = self.pane_cell_at(px, py, Some(id)) {
                                    if self.last_mouse_cell != Some((col, row)) {
                                        self.last_mouse_cell = Some((col, row));
                                        self.send_mouse_report(id, code, col, row, false);
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some((path, dir, rect)) = self.dragging_divider.clone() {
                    let ratio = match dir {
                        SplitDir::Horizontal => (position.x as f32 - rect.x) / rect.w.max(1.0),
                        SplitDir::Vertical => (position.y as f32 - rect.y) / rect.h.max(1.0),
                    };
                    self.tabs[self.active_tab]
                        .split_tree
                        .set_ratio_at_path(&path, ratio);
                    self.relayout_active_tab();
                    self.request_redraw();
                } else if self.mouse_selecting {
                    let area = self.content_area();
                    let focused = self.focused_pane();
                    if let Some(r) = self.renderer.as_ref() {
                        let mut layouts = Vec::new();
                        self.tabs[self.active_tab]
                            .split_tree
                            .collect_layouts(area, 4.0, &mut layouts);
                        if let Some((_, rect)) = layouts.iter().find(|(id, _)| *id == focused) {
                            let col = ((position.x as f32 - rect.x - self.config.padding_px)
                                / r.cell_w)
                                .floor()
                                .max(0.0) as usize;
                            let row = ((position.y as f32 - rect.y - self.config.padding_px)
                                / r.cell_h)
                                .floor()
                                .max(0.0) as usize;
                            if let Some(pane) = self.panes.get(&focused) {
                                pane.update_selection(col, row);
                                self.request_redraw();
                            }
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Pressed && self.hive_splash.take().is_some() {
                    self.request_redraw();
                    return;
                }
                // Apps with mouse reporting (Carbonyl, vim, htop...) get clicks.
                {
                    let px = self.cursor_pos_px.0 as f32;
                    let py = self.cursor_pos_px.1 as f32;
                    let in_chrome = py <= TAB_BAR_H
                        || (self.hivemind_open && px <= crate::renderer::hivemind_sidebar_w());
                    let code = match button {
                        MouseButton::Left => Some(0u8),
                        MouseButton::Middle => Some(1),
                        MouseButton::Right => Some(2),
                        _ => None,
                    };
                    if let Some(code) = code {
                        if state == ElementState::Pressed && !in_chrome {
                            if let Some((id, col, row)) = self.pane_cell_at(px, py, None) {
                                if self.mouse_goes_to_app(id) {
                                    self.tabs[self.active_tab].focused_pane = id;
                                    self.send_mouse_report(id, code, col, row, false);
                                    self.mouse_report_btn = Some(code);
                                    self.request_redraw();
                                    return;
                                }
                            }
                        } else if state == ElementState::Released && self.mouse_report_btn.is_some() {
                            self.mouse_report_btn = None;
                            let id = self.focused_pane();
                            if let Some((id, col, row)) = self.pane_cell_at(px, py, Some(id)) {
                                self.send_mouse_report(id, code, col, row, true);
                            }
                            return;
                        }
                    }
                }
                // An open menu takes the next click: run an item, or dismiss.
                if self.context_menu.is_some() && state == ElementState::Pressed {
                    let px = self.cursor_pos_px.0 as f32;
                    let py = self.cursor_pos_px.1 as f32;
                    let hit = self.renderer.as_ref().and_then(|r| {
                        r.last_menu_rects.iter().position(|rect| rect.contains(px, py))
                    });
                    let menu = self.context_menu.take();
                    if button == MouseButton::Left {
                        if let (Some(i), Some(menu)) = (hit, menu) {
                            if let Some((_, action)) = menu.items.get(i) {
                                self.run_menu_action(*action, event_loop);
                            }
                        }
                        self.request_redraw();
                        return;
                    }
                    self.request_redraw();
                    if button != MouseButton::Right {
                        return;
                    }
                }
                if button == MouseButton::Right && state == ElementState::Pressed {
                    let px = self.cursor_pos_px.0 as f32;
                    let py = self.cursor_pos_px.1 as f32;
                    let in_chrome = py <= TAB_BAR_H
                        || (self.hivemind_open && px <= crate::renderer::hivemind_sidebar_w());
                    // In a terminal, apps with mouse reporting get the click.
                    let mouse_app = self
                        .panes
                        .get(&self.focused_pane())
                        .is_some_and(|p| p.term.lock().mode().intersects(TermMode::MOUSE_MODE));
                    if in_chrome || !mouse_app {
                        self.open_context_menu(px, py);
                        return;
                    }
                }
                if button == MouseButton::Middle && state == ElementState::Pressed {
                    let px = self.cursor_pos_px.0 as f32;
                    let py = self.cursor_pos_px.1 as f32;
                    if py <= TAB_BAR_H {
                        let hit_idx = self
                            .renderer
                            .as_ref()
                            .and_then(|r| r.last_tab_rects.iter().position(|rect| rect.contains(px, py)))
                            .and_then(|p| self.shown_tabs.get(p).copied());
                        if let Some(idx) = hit_idx {
                            self.close_tab(idx, event_loop);
                            self.request_redraw();
                            return;
                        }
                    }
                }
                if button == MouseButton::Left {
                    if state == ElementState::Pressed {
                        let px = self.cursor_pos_px.0 as f32;
                        let py = self.cursor_pos_px.1 as f32;

                        // Clickable browser links
                        if self.browser.open && py > TAB_BAR_H {
                            let link_href = self.renderer.as_ref().and_then(|r| {
                                r.last_browser_link_rects
                                    .iter()
                                    .find(|(_, rect)| rect.contains(px, py))
                                    .and_then(|(idx, _)| self.browser.link_href(*idx))
                            });
                            if let Some(href) = link_href {
                                self.browser.navigate(&href, self.proxy.clone());
                                self.request_redraw();
                            }
                            return;
                        }

                        // Clickable overview cards
                        if self.overview_open {
                            if let Some(r) = self.renderer.as_ref() {
                                if let Some((tab_idx, _)) =
                                    r.last_overview_rects.iter().find(|(_, rect)| rect.contains(px, py))
                                {
                                    let idx = *tab_idx;
                                    self.select_tab(idx);
                                    self.overview_open = false;
                                    self.request_redraw();
                                    return;
                                }
                            }
                        }

                        // Clickable tab pills & '+' button in top bar
                        if py <= TAB_BAR_H {
                            let close_hit = self.renderer.as_ref().and_then(|r| {
                                r.last_tab_close_rects
                                    .iter()
                                    .position(|rect| rect.contains(px, py))
                            })
                            .and_then(|p| self.shown_tabs.get(p).copied());
                            if let Some(idx) = close_hit {
                                self.close_tab(idx, event_loop);
                                self.request_redraw();
                                return;
                            }
                            if let Some(r) = self.renderer.as_ref() {
                                if let Some(idx) = r
                                    .last_tab_rects
                                    .iter()
                                    .position(|rect| rect.contains(px, py))
                                    .and_then(|p| self.shown_tabs.get(p).copied())
                                {
                                    self.select_tab(idx);
                                    self.request_redraw();
                                    return;
                                }
                                if r.last_new_tab_rect.is_some_and(|rect| rect.contains(px, py)) {
                                    self.new_tab();
                                    self.request_redraw();
                                    return;
                                }
                            }
                        }

                        // Clickable Hivemind sidebar items
                        if self.hivemind_open && px <= crate::renderer::hivemind_sidebar_w() {
                            let agent_hit = self.renderer.as_ref().and_then(|r| {
                                r.last_hivemind_agent_rects
                                    .iter()
                                    .find(|(_, _, rect)| rect.contains(px, py))
                                    .map(|(t, p, _)| (*t, *p))
                            });
                            if let Some((tab_idx, pane_id)) = agent_hit {
                                self.select_tab(tab_idx);
                                self.tabs[self.active_tab].focused_pane = pane_id;
                                self.request_redraw();
                                return;
                            }
                            let hit = self.renderer.as_ref().and_then(|r| {
                                r.last_hivemind_hits
                                    .iter()
                                    .find(|(_, rect)| rect.contains(px, py))
                                    .map(|(h, _)| *h)
                            });
                            match hit {
                                Some(SidebarHit::Space(id)) => self.switch_space(id),
                                Some(SidebarHit::Session(id)) => self.open_hive_session(id),
                                Some(SidebarHit::New) => self.new_hive_space(),
                                Some(SidebarHit::Menu) => self.palette.toggle(),
                                Some(SidebarHit::Hotkeys) => {
                                    self.config.hotkeys_collapsed = !self.config.hotkeys_collapsed;
                                    self.config.save();
                                }
                                None => {}
                            }
                            self.request_redraw();
                            return;
                        }

                        let area = self.content_area();
                        if let Some((path, dir, rect)) = self.tabs[self.active_tab]
                            .split_tree
                            .hit_test_divider(area, 4.0, px, py, 5.0)
                        {
                            self.dragging_divider = Some((path, dir, rect));
                            return;
                        }

                        if let Some(r) = self.renderer.as_ref() {
                            let mut layouts = Vec::new();
                            self.tabs[self.active_tab]
                                .split_tree
                                .collect_layouts(area, 4.0, &mut layouts);
                            for (id, rect) in layouts {
                                if rect.contains(px, py) {
                                    self.tabs[self.active_tab].focused_pane = id;
                                    let col = ((px - rect.x - self.config.padding_px) / r.cell_w)
                                        .floor()
                                        .max(0.0)
                                        as usize;
                                    let row = ((py - rect.y - self.config.padding_px) / r.cell_h)
                                        .floor()
                                        .max(0.0)
                                        as usize;
                                    if self.modifiers.control_key() {
                                        if let Some(pane) = self.panes.get(&id) {
                                            if let Some(url) = pane.url_at_cell(col, row) {
                                                let _ = std::process::Command::new("xdg-open")
                                                    .arg(url)
                                                    .spawn();
                                                return;
                                            }
                                        }
                                    }
                                    if let Some(pane) = self.panes.get(&id) {
                                        pane.start_selection(col, row);
                                    }
                                    self.mouse_selecting = true;
                                    break;
                                }
                            }
                            self.request_redraw();
                        }
                    } else {
                        self.mouse_selecting = false;
                        self.dragging_divider = None;
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (y * 3.0).round() as i32,
                    MouseScrollDelta::PixelDelta(pos) => (pos.y / 16.0).round() as i32,
                };
                if lines != 0 {
                    let (px, py) = (self.cursor_pos_px.0 as f32, self.cursor_pos_px.1 as f32);
                    let over = |r: Option<crate::pane::Rect>| {
                        r.is_some_and(|r| px >= r.x && px <= r.x + r.w && py >= r.y && py <= r.y + r.h)
                    };
                    let lists = self.renderer.as_ref().filter(|_| self.hivemind_open).map(|r| {
                        (over(r.hivemind_space_list), over(r.hivemind_agent_list), r.hivemind_scroll_max)
                    });
                    // One row per notch; wheel down shows later rows.
                    let step = |cur: usize, max: usize| {
                        if lines > 0 { cur.saturating_sub(1) } else { (cur + 1).min(max) }
                    };
                    if let Some((true, _, (max, _))) = lists {
                        self.hive_space_scroll = step(self.hive_space_scroll.min(max), max);
                        self.request_redraw();
                    } else if let Some((_, true, (_, max))) = lists {
                        self.hive_agent_scroll = step(self.hive_agent_scroll.min(max), max);
                        self.request_redraw();
                    } else if self.browser.open {
                        self.browser.scroll_by(-(lines as isize));
                        self.request_redraw();
                    } else if let Some((id, col, row)) = {
                        let (px, py) = (self.cursor_pos_px.0 as f32, self.cursor_pos_px.1 as f32);
                        self.pane_cell_at(px, py, None).filter(|(id, _, _)| self.mouse_goes_to_app(*id))
                    } {
                        // Wheel goes to the app: one event per notch.
                        let code = if lines > 0 { 64 } else { 65 };
                        for _ in 0..(lines.unsigned_abs() / 3).max(1) {
                            self.send_mouse_report(id, code, col, row, false);
                        }
                    } else if let Some(pane) = self.panes.get(&self.focused_pane()) {
                        pane.scroll_lines(lines);
                        self.request_redraw();
                    }
                }
            }
            WindowEvent::DroppedFile(path) => {
                let quoted = shell_quote_path(&path);
                let id = self.focused_pane();
                if let Some(pane) = self.panes.get(&id) {
                    pane.send_bytes(format!("{quoted} ").into_bytes());
                    self.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                self.sync_browser_tab();
                self.sync_web_views();
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.05);
                self.last_frame = now;
                let elapsed = now.duration_since(self.start_time).as_secs_f32();

                if now.duration_since(self.last_config_check).as_secs_f32() > 2.0 {
                    self.last_config_check = now;
                    if let Some(mtime) = Config::config_path()
                        .and_then(|p| std::fs::metadata(p).ok())
                        .and_then(|m| m.modified().ok())
                    {
                        if self.config_mtime != Some(mtime) {
                            self.config_mtime = Some(mtime);
                            self.config = Config::load();
                            let t = self.config.active_theme();
                            self.apply_base_theme(t);
                            if let Some(r) = self.renderer.as_mut() {
                                r.update_metrics(&self.config);
                            }
                            self.relayout_active_tab();
                        }
                    }
                    // The Omarchy theme follows Omarchy theme switches.
                    if matches!(self.config.theme.to_lowercase().as_str(), "omarchy" | "system") {
                        let mtime = crate::config::Theme::omarchy_colors_path()
                            .and_then(|p| std::fs::metadata(p).ok())
                            .and_then(|m| m.modified().ok());
                        if mtime != self.omarchy_mtime {
                            if self.omarchy_mtime.is_some() {
                                // Mid-switch the file can be missing or half
                                // written: keep the current colours then.
                                if let Some(t) = crate::config::Theme::omarchy_colors_path()
                                    .and_then(|p| std::fs::read_to_string(p).ok())
                                    .and_then(|raw| crate::config::Theme::from_omarchy_colors(&raw))
                                {
                                    self.apply_base_theme(t);
                                }
                            }
                            self.omarchy_mtime = mtime;
                        }
                    }
                }

                self.keystroke_pulse = (self.keystroke_pulse - dt * 4.5).max(0.0);
                self.error_pulse = (self.error_pulse - dt * 1.8).max(0.0);
                self.success_pulse = (self.success_pulse - dt * 2.2).max(0.0);
                self.fx_pulse = (self.fx_pulse - dt * 0.9).max(0.0);

                // Clear OSC 9;4 progress bars after 15s without updates
                for pane in self.panes.values_mut() {
                    if let Some(since) = pane.progress_at {
                        if now.duration_since(since).as_secs_f32() >= 15.0 {
                            pane.progress = ProgressState::None;
                            pane.progress_at = None;
                        }
                    }
                }

                let area = self.content_area();
                let focused = self.focused_pane();
                if self.hivemind_open {
                    self.track_hive_done();
                    self.follow_hive_space();
                    self.warn_shared_dir();
                }
                let current_space = if self.hivemind_open { self.current_space() } else { None };
                let shown_tabs = self.visible_tabs();
                self.shown_tabs = shown_tabs.clone();
                let (Some(window), Some(renderer)) =
                    (self.window.as_ref(), self.renderer.as_mut())
                else {
                    return;
                };
                let size = window.inner_size();
                let layouts = self.tabs[self.active_tab].layouts(area, 4.0);

                let mut snapshots: Vec<(PaneId, Rect, PaneSnapshot)> =
                    Vec::with_capacity(layouts.len());
                for (id, rect) in layouts {
                    if let Some(pane) = self.panes.get(&id) {
                        snapshots.push((id, rect, pane.snapshot(&self.theme)));
                    }
                }

                if self.shitshow_mode && now.duration_since(self.last_shitshow_swap).as_secs_f32() >= 3.5 {
                    self.last_shitshow_swap = now;
                    self.config.shader = match self.config.shader {
                        ShaderPreset::Circus => ShaderPreset::AcidTrip,
                        ShaderPreset::AcidTrip => ShaderPreset::Fireworks,
                        ShaderPreset::Fireworks => ShaderPreset::Hyperspace,
                        ShaderPreset::Hyperspace => ShaderPreset::Vortex,
                        ShaderPreset::Vortex => ShaderPreset::CyberGlitch,
                        ShaderPreset::CyberGlitch => ShaderPreset::LiquidGold,
                        ShaderPreset::LiquidGold => ShaderPreset::Blacklight,
                        ShaderPreset::Blacklight => ShaderPreset::SynthwaveGrid,
                        _ => ShaderPreset::Circus,
                    };
                    self.keystroke_pulse = 1.0;
                }

                let screensaver_active = self.manual_screensaver
                    || (self.config.screensaver_secs > 0.0
                        && now.duration_since(self.last_activity).as_secs_f32()
                            >= self.config.screensaver_secs);

                let mut animating = self.keystroke_pulse > 0.005
                    || self.error_pulse > 0.005
                    || self.success_pulse > 0.005
                    || self.fx_pulse > 0.005
                    || screensaver_active
                    || self.shitshow_mode
                    || matches!(
                        self.config.shader,
                        ShaderPreset::AcidTrip
                            | ShaderPreset::Hyperspace
                            | ShaderPreset::MatrixRain
                            | ShaderPreset::SynthwaveGrid
                            | ShaderPreset::Vortex
                            | ShaderPreset::CyberGlitch
                            | ShaderPreset::Aurora
                            | ShaderPreset::Thermal
                            | ShaderPreset::Fireworks
                            | ShaderPreset::LiquidGold
                            | ShaderPreset::Blacklight
                            | ShaderPreset::Circus
                            | ShaderPreset::ChromaSplit
                            | ShaderPreset::Prism
                            | ShaderPreset::Starliner
                    );

                if self.editor.open {
                    let vis_rows = (((size.height as f32 - TAB_BAR_H - 42.0) / renderer.cell_h)
                        .floor() as usize)
                        .max(1);
                    self.editor.ensure_visible(vis_rows);
                    let tx = 58.0 + 10.0 + self.editor.cursor_col as f32 * renderer.cell_w;
                    let ty = TAB_BAR_H
                        + 8.0
                        + (self.editor.cursor_row.saturating_sub(self.editor.scroll_row)) as f32
                            * renderer.cell_h;
                    if self
                        .cursor_phys
                        .step(tx, ty, dt, self.config.physics_cursor)
                    {
                        animating = true;
                    }
                } else if let Some((_, rect, snap)) =
                    snapshots.iter().find(|(id, _, _)| *id == focused)
                {
                    if let Some((c_col, c_row, _)) = snap.cursor {
                        let tx = rect.x + self.config.padding_px + c_col as f32 * renderer.cell_w;
                        let ty = rect.y + self.config.padding_px + c_row as f32 * renderer.cell_h;
                        if self
                            .cursor_phys
                            .step(tx, ty, dt, self.config.physics_cursor)
                        {
                            animating = true;
                        }
                    }
                }

                let tab_items: Vec<TabBarItem<'_>> = shown_tabs
                    .iter()
                    .map(|&idx| (idx, &self.tabs[idx]))
                    .map(|(idx, t)| {
                        let status = self
                            .panes
                            .get(&t.focused_pane)
                            .map(|p| p.active_block_status())
                            .unwrap_or(crate::blocks::BlockStatus::Prompting);
                        TabBarItem {
                            title: &t.title,
                            active: idx == self.active_tab,
                            status,
                            has_activity: t.has_activity,
                        }
                    })
                    .collect();

                let badge_strings: HashMap<PaneId, String> = snapshots
                    .iter()
                    .filter_map(|(id, _, _)| {
                        let pane = self.panes.get(id)?;
                        resolve_badge_text(pane).map(|s| (*id, s))
                    })
                    .collect();

                let inputs: Vec<PaneRenderInput<'_>> = snapshots
                    .iter()
                    .map(|(id, rect, snap)| {
                        let pane = &self.panes[id];
                        if pane.progress == ProgressState::Indeterminate {
                            animating = true;
                        }
                        PaneRenderInput {
                            _id: *id,
                            rect: *rect,
                            focused: *id == focused,
                            snapshot: snap,
                            block_status: pane.active_block_status(),
                            kitty_images: &pane.kitty_images,
                            progress: pane.progress,
                            badge: badge_strings.get(id).map(|s| s.as_str()),
                            _title: &pane.title,
                        }
                    })
                    .collect();

                let sw = size.width.max(1) as f32;
                let sh = size.height.max(1) as f32;
                let uniforms = PostUniforms {
                    resolution: [sw, sh],
                    time: elapsed,
                    dt,
                    cursor_pos: [self.cursor_phys.x / sw, self.cursor_phys.y / sh],
                    cursor_vel: [self.cursor_phys.vx / sw, self.cursor_phys.vy / sh],
                    keystroke_pulse: self.keystroke_pulse,
                    error_pulse: self.error_pulse,
                    success_pulse: self.success_pulse,
                    fx_kind: self.fx_kind,
                    fx_pulse: self.fx_pulse,
                    _pad: [0.0; 3],
                };

                let overview_cards: Option<Vec<OverviewCard<'_>>> = if self.overview_open {
                    Some(
                        self.tabs
                            .iter()
                            .enumerate()
                            .map(|(idx, t)| {
                                let (status, preview_lines) = self
                                    .panes
                                    .get(&t.focused_pane)
                                    .map(|p| {
                                        let lines: Vec<String> = p
                                            .collect_searchable_lines()
                                            .into_iter()
                                            .take(8)
                                            .map(|e| e.text)
                                            .collect();
                                        (p.active_block_status(), lines)
                                    })
                                    .unwrap_or((crate::blocks::BlockStatus::Prompting, Vec::new()));
                                OverviewCard {
                                    tab_idx: idx,
                                    title: &t.title,
                                    active: idx == self.active_tab,
                                    status,
                                    preview_lines,
                                }
                            })
                            .collect(),
                    )
                } else {
                    None
                };

                let toast_view = self.toast.as_ref().and_then(|(msg, since)| {
                    let age = now.duration_since(*since).as_secs_f32();
                    if age >= 1.8 {
                        None
                    } else {
                        animating = true;
                        let alpha = if age < 1.2 { 1.0 } else { (1.8 - age) / 0.6 };
                        Some((msg.as_str(), alpha.clamp(0.0, 1.0)))
                    }
                });

                // Which panes show daemon sessions (looked up before reading
                // the link's state, which holds the same lock).
                let mut hive_panes: HashMap<PaneId, u64> = HashMap::new();
                if let Some(h) = self.hive.as_ref() {
                    for pid in self.panes.keys() {
                        if let Some(sid) = h.session_of(*pid) {
                            hive_panes.insert(*pid, sid);
                        }
                    }
                }
                let hivemind_agents: Vec<HivemindAgentEntry> = if self.hivemind_open {
                    let mut list = Vec::new();
                    for (t_idx, tab) in self.tabs.iter().enumerate() {
                        let mut ids = Vec::new();
                        tab.split_tree.pane_ids(&mut ids);
                        for pid in ids {
                            if hive_panes.contains_key(&pid) {
                                continue;
                            }
                            if let Some(p) = self.panes.get(&pid) {
                                let lines: Vec<String> = p
                                    .collect_searchable_lines()
                                    .into_iter()
                                    .take(15)
                                    .map(|e| e.text)
                                    .collect();
                                let (kind, status) = detect_agent_state(&lines, &p.title);
                                list.push(HivemindAgentEntry {
                                    tab_idx: t_idx,
                                    pane_id: pid,
                                    kind,
                                    status,
                                    title: p.title.clone(),
                                    focused: t_idx == self.active_tab && pid == focused,
                                });
                            }
                        }
                    }
                    list
                } else {
                    Vec::new()
                };

                let focused_session = hive_panes.get(&focused).copied();
                let active_sessions: std::collections::HashSet<u64> = self
                    .tabs
                    .get(self.active_tab)
                    .map(|t| {
                        let mut ids = Vec::new();
                        t.split_tree.pane_ids(&mut ids);
                        ids.into_iter().filter_map(|p| hive_panes.get(&p).copied()).collect()
                    })
                    .unwrap_or_default();
                let chosen_space = self.shown_space.or(current_space);
                let hive_done = &self.hive_done;
                let space_order = &self.space_order;
                let (hive_error, hive_spaces, hive_agents, hive_status) =
                    match (self.hivemind_open, self.hive.as_ref()) {
                        (true, Some(h)) => h.with_state(|st| {
                            let error = match &st.status {
                                Some(LinkStatus::Failed(e)) => Some(format!("hived offline: {e}")),
                                Some(LinkStatus::Connecting) | None => {
                                    Some("connecting to hived…".to_string())
                                }
                                _ => None,
                            };
                            let spaces = build_space_rows(
                                &st.workspaces,
                                &st.sessions,
                                &st.git,
                                hive_done,
                                chosen_space,
                            );
                            let mut spaces = spaces;
                            let mut agents = build_agent_rows(&st.workspaces, &st.sessions, hive_done, |id| {
                                if Some(id) == focused_session {
                                    Shown::Focused
                                } else if active_sessions.contains(&id) {
                                    Shown::Pane
                                } else {
                                    Shown::No
                                }
                            });
                            crate::hivemind::apply_space_order(&st.workspaces, space_order, &mut spaces, &mut agents);
                            // "#7 claude · steezy · main · working · 18 active"
                            let alive = st.sessions.values().filter(|i| i.state.is_alive()).count();
                            let mut status = String::new();
                            if let Some(i) = focused_session.and_then(|id| st.sessions.get(&id)) {
                                let mut parts = vec![format!("#{} {}", i.id, crate::hivemind::session_name(i))];
                                if let Some(w) = st.workspaces.get(&i.workspace) {
                                    parts.push(w.name.clone());
                                }
                                if let Some(b) = &i.branch {
                                    parts.push(b.clone());
                                }
                                if let Some(a) = activity(i, hive_done) {
                                    parts.push(a.word().to_string());
                                }
                                status = parts.join(" · ");
                            }
                            if status.is_empty() {
                                status = format!("{alive} active");
                            }
                            (error, spaces, agents, status)
                        }),
                        _ => (None, Vec::new(), Vec::new(), String::new()),
                    };
                let hivemind_view = if self.hivemind_open {
                    Some(HivemindView {
                        error: hive_error.as_deref(),
                        spaces: &hive_spaces,
                        agents: &hive_agents,
                        local: &hivemind_agents,
                        status_line: &hive_status,
                        tree: self.config.hive_sidebar_tree,
                        space_scroll: self.hive_space_scroll,
                        agent_scroll: self.hive_agent_scroll,
                    })
                } else {
                    None
                };

                let mut mux_parts: Vec<String> = Vec::new();
                if self.shitshow_mode {
                    mux_parts.push("SHITSHOW".into());
                }
                if self.tabs[self.active_tab].zoomed_pane.is_some() {
                    mux_parts.push("ZOOMED".into());
                }
                if self.broadcast_input {
                    mux_parts.push("BROADCAST".into());
                }
                if hive_panes.contains_key(&focused)
                    && !self.hive.as_ref().is_some_and(|h| h.is_controller(focused))
                {
                    mux_parts.push("WATCHING (Ctrl+Shift+A)".into());
                }
                if self.config.arcade_mode {
                    if let Some(lbl) = self.arcade.hud_label(now) {
                        mux_parts.push(lbl);
                    }
                }
                let mux_badge = mux_parts.join(" · ");

                let shake_offset = if self.config.error_shake && self.error_pulse > 0.01 {
                    let mag = self.error_pulse * 7.0;
                    [(elapsed * 85.0).sin() * mag, (elapsed * 110.0).cos() * mag]
                } else {
                    [0.0, 0.0]
                };

                const SPLASH_SECS: f32 = 3.6;
                let splash_t = self
                    .hive_splash
                    .map(|at| now.duration_since(at).as_secs_f32())
                    .filter(|t| *t < SPLASH_SECS && self.hivemind_open);
                if self.hive_splash.is_some() && splash_t.is_none() {
                    self.hive_splash = None;
                }
                let (splash_stats, splash_daemon) = match (splash_t, self.hive.as_ref()) {
                    (Some(_), Some(h)) => h.with_state(|st| {
                        let alive: Vec<_> = st.sessions.values().filter(|i| i.state.is_alive()).collect();
                        let status_of = |want| {
                            alive
                                .iter()
                                .filter(|i| i.presence.as_ref().is_some_and(|p| p.status == want))
                                .count()
                        };
                        let working = status_of(hive_protocol::AgentStatus::Working);
                        let blocked = status_of(hive_protocol::AgentStatus::Blocked);
                        let agents = alive.iter().filter(|i| crate::hivemind::is_agent(i)).count();
                        let spaces = st.workspaces.len();
                        let mut parts = Vec::new();
                        if working > 0 {
                            parts.push(format!("◐ {working} working"));
                        }
                        if blocked > 0 {
                            parts.push(format!("◆ {blocked} need you"));
                        }
                        parts.push(format!("{agents} agents in {spaces} spaces"));
                        let daemon = match &st.status {
                            Some(LinkStatus::Connected { daemon_version }) => {
                                format!("hived {daemon_version} · {} sessions alive", alive.len())
                            }
                            Some(LinkStatus::Failed(e)) => format!("hived offline: {e}"),
                            _ => "waking the hive…".to_string(),
                        };
                        (parts.join(" · "), daemon)
                    }),
                    _ => (String::new(), String::new()),
                };
                let splash_view = splash_t.map(|t| SplashView {
                    t,
                    alpha: (t / 0.25).min(1.0).min((SPLASH_SECS - t) / 0.6),
                    stats: &splash_stats,
                    daemon: &splash_daemon,
                });
                if splash_view.is_some() {
                    animating = true;
                }
                let menu_labels: Vec<&str> = self
                    .context_menu
                    .as_ref()
                    .map(|m| m.items.iter().map(|(l, _)| *l).collect())
                    .unwrap_or_default();
                let menu_view = self.context_menu.as_ref().map(|m| MenuView {
                    x: m.x,
                    y: m.y,
                    items: &menu_labels,
                });
                if self.browser.open {
                    renderer.layout_browser(&mut self.browser);
                }
                renderer.last_cursor_px =
                    (self.cursor_pos_px.0 as f32, self.cursor_pos_px.1 as f32);
                renderer.render(
                    &self.config,
                    &self.theme,
                    &tab_items,
                    &inputs,
                    &self.cursor_phys,
                    &self.palette,
                    &self.search,
                    &self.smart_install,
                    overview_cards.as_deref(),
                    hivemind_view.as_ref(),
                    if self.editor.open {
                        Some(&self.editor)
                    } else {
                        None
                    },
                    if self.browser.open {
                        Some(&self.browser)
                    } else {
                        None
                    },
                    &mux_badge,
                    shake_offset,
                    screensaver_active,
                    toast_view,
                    menu_view.as_ref(),
                    splash_view.as_ref(),
                    uniforms,
                );

                if animating {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

/// Encode a `winit` key press into VT/xterm (or Kitty CSI u) escape bytes for the PTY.
pub fn encode_key_event(
    event: &winit::event::KeyEvent,
    mods: ModifiersState,
    app_cursor: bool,
    kitty_disambiguate: bool,
) -> Vec<u8> {
    let ctrl = mods.control_key();
    let alt = mods.alt_key();
    let shift = mods.shift_key();

    // xterm / Kitty modifier parameter: 1 + (shift?1:0) + (alt?2:0) + (ctrl?4:0)
    let mod_param = 1
        + if shift { 1 } else { 0 }
        + if alt { 2 } else { 0 }
        + if ctrl { 4 } else { 0 };

    if kitty_disambiguate && (ctrl || alt) {
        if let Key::Character(s) = &event.logical_key {
            if let Some(ch) = s.chars().next() {
                let cp = ch.to_ascii_lowercase() as u32;
                return format!("\x1b[{cp};{mod_param}u").into_bytes();
            }
        }
        if let Key::Named(named) = &event.logical_key {
            let kitty_code = match named {
                NamedKey::Escape => Some(27),
                NamedKey::Enter => Some(13),
                NamedKey::Tab => Some(9),
                NamedKey::Backspace => Some(127),
                _ => None,
            };
            if let Some(cp) = kitty_code {
                return format!("\x1b[{cp};{mod_param}u").into_bytes();
            }
        }
    }

    match &event.logical_key {
        Key::Named(named) => {
            if let Some(dir_ch) = match named {
                NamedKey::ArrowUp => Some(b'A'),
                NamedKey::ArrowDown => Some(b'B'),
                NamedKey::ArrowRight => Some(b'C'),
                NamedKey::ArrowLeft => Some(b'D'),
                NamedKey::Home => Some(b'H'),
                NamedKey::End => Some(b'F'),
                _ => None,
            } {
                if mod_param > 1 {
                    return format!("\x1b[1;{}{}", mod_param, dir_ch as char).into_bytes();
                }
                let prefix = if app_cursor && matches!(named, NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::ArrowRight | NamedKey::ArrowLeft) {
                    b'O'
                } else {
                    b'['
                };
                return vec![0x1b, prefix, dir_ch];
            }

            if *named == NamedKey::Tab && shift {
                return b"\x1b[Z".to_vec();
            }
            if *named == NamedKey::Backspace && ctrl {
                return vec![0x17]; // Ctrl+W / word erase in bash
            }

            let seq: &[u8] = match named {
                NamedKey::Enter => b"\r",
                NamedKey::Backspace => b"\x7f",
                NamedKey::Tab => b"\t",
                NamedKey::Escape => b"\x1b",
                NamedKey::PageUp => b"\x1b[5~",
                NamedKey::PageDown => b"\x1b[6~",
                NamedKey::Insert => b"\x1b[2~",
                NamedKey::Delete => b"\x1b[3~",
                NamedKey::F1 => b"\x1bOP",
                NamedKey::F2 => b"\x1bOQ",
                NamedKey::F3 => b"\x1bOR",
                NamedKey::F4 => b"\x1bOS",
                NamedKey::F5 => b"\x1b[15~",
                NamedKey::F6 => b"\x1b[17~",
                NamedKey::F7 => b"\x1b[18~",
                NamedKey::F8 => b"\x1b[19~",
                NamedKey::F9 => b"\x1b[20~",
                NamedKey::F10 => b"\x1b[21~",
                NamedKey::F11 => b"\x1b[23~",
                NamedKey::F12 => b"\x1b[24~",
                NamedKey::Space => {
                    if ctrl {
                        b"\x00"
                    } else {
                        b" "
                    }
                }
                _ => b"",
            };
            if !seq.is_empty() && alt {
                let mut out = vec![0x1b];
                out.extend_from_slice(seq);
                return out;
            }
            return seq.to_vec();
        }
        Key::Character(s) => {
            if ctrl {
                if let Some(ch) = s.chars().next() {
                    let lower = ch.to_ascii_lowercase();
                    let code = if lower.is_ascii_lowercase() {
                        Some((lower as u8) - b'a' + 1)
                    } else {
                        match ch {
                            '[' => Some(0x1b),
                            '\\' => Some(0x1c),
                            ']' => Some(0x1d),
                            '^' => Some(0x1e),
                            '_' | '-' => Some(0x1f),
                            '@' => Some(0x00),
                            _ => None,
                        }
                    };
                    if let Some(c) = code {
                        return if alt { vec![0x1b, c] } else { vec![c] };
                    }
                }
            }
            if let Some(text) = &event.text {
                let mut out = Vec::new();
                if alt {
                    out.push(0x1b);
                }
                out.extend_from_slice(text.as_bytes());
                return out;
            }
        }
        _ => {}
    }
    Vec::new()
}

#[derive(Debug, PartialEq)]
enum MagicEffect {
    Shitshow,
    Shader(ShaderPreset, &'static str),
    Chill,
}

fn match_magic_keyword(raw: &str) -> Option<MagicEffect> {
    match raw.trim().to_lowercase().as_str() {
        "shitshow" | "disco" | "circus" => Some(MagicEffect::Shitshow),
        "warp" | "hyperspace" => Some(MagicEffect::Shader(
            ShaderPreset::Hyperspace,
            "WARP DRIVE ENGAGED",
        )),
        "trip" | "lsd" | "acid" => {
            Some(MagicEffect::Shader(ShaderPreset::AcidTrip, "ACID TRIP"))
        }
        "matrix" => Some(MagicEffect::Shader(
            ShaderPreset::MatrixRain,
            "MATRIX MODE",
        )),
        "fireworks" | "party" => Some(MagicEffect::Shader(
            ShaderPreset::Fireworks,
            "FIREWORKS ENGAGED",
        )),
        "vortex" => Some(MagicEffect::Shader(ShaderPreset::Vortex, "VORTEX")),
        "glitch" => Some(MagicEffect::Shader(
            ShaderPreset::CyberGlitch,
            "CYBER GLITCH",
        )),
        "chill" => Some(MagicEffect::Chill),
        _ => None,
    }
}

pub fn shell_quote_path(path: &std::path::Path) -> String {
    let s = path.to_string_lossy();
    if s.bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'.' | b'_' | b'-'))
    {
        s.into_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

pub fn expand_badge_template(
    tmpl: &str,
    title: &str,
    cwd: Option<&str>,
    user_vars: &HashMap<String, String>,
) -> String {
    let mut out = String::with_capacity(tmpl.len());
    let mut rest = tmpl.replace("\\n", "\n");
    while let Some(start) = rest.find("\\(") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find(')') {
            let key = &after_open[..end];
            let val = match key {
                "session.title" => title,
                "session.path" => cwd.unwrap_or(""),
                _ => key
                    .strip_prefix("user.")
                    .and_then(|u| user_vars.get(u).map(|s| s.as_str()))
                    .unwrap_or(""),
            };
            out.push_str(val);
            rest = after_open[end + 1..].to_string();
        } else {
            out.push_str("\\(");
            rest = after_open.to_string();
        }
    }
    out.push_str(&rest);
    out
}

fn load_window_icon() -> Option<winit::window::Icon> {
    let bytes = include_bytes!("../assets/steezy-icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    winit::window::Icon::from_rgba(img.into_raw(), w, h).ok()
}

fn resolve_badge_text(pane: &TerminalPane) -> Option<String> {
    let tmpl = pane.badge_format.as_deref()?;
    let expanded = expand_badge_template(tmpl, &pane.title, pane.cwd.as_deref(), &pane.user_vars);
    if expanded.trim().is_empty() {
        None
    } else {
        Some(expanded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_keywords_trigger_expected_modes() {
        assert_eq!(match_magic_keyword("shitshow"), Some(MagicEffect::Shitshow));
        assert_eq!(match_magic_keyword("chill"), Some(MagicEffect::Chill));
        assert!(matches!(
            match_magic_keyword("warp"),
            Some(MagicEffect::Shader(ShaderPreset::Hyperspace, _))
        ));
        assert_eq!(match_magic_keyword("git status"), None);
    }

    #[test]
    fn shell_quote_path_handles_spaces_and_quotes() {
        assert_eq!(
            shell_quote_path(std::path::Path::new("/tmp/foo.rs")),
            "/tmp/foo.rs"
        );
        assert_eq!(
            shell_quote_path(std::path::Path::new("/tmp/my file's.txt")),
            "'/tmp/my file'\\''s.txt'"
        );
    }

    #[test]
    fn badge_template_expands_user_vars_and_session_fields() {
        let mut vars = HashMap::new();
        vars.insert("cluster".into(), "prod".into());
        let out = expand_badge_template(
            "\\(user.cluster) @ \\(session.path)\\n\\(user.missing)",
            "zsh",
            Some("/home/jrh89"),
            &vars,
        );
        assert_eq!(out, "prod @ /home/jrh89\n");
    }
}

/// Where a new session goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Tab,
    Right,
    Down,
}

fn place_of(open_in: hive_core::config::OpenIn) -> Place {
    match open_in {
        hive_core::config::OpenIn::Tab => Place::Tab,
        hive_core::config::OpenIn::Split => Place::Right,
    }
}

/// What an entry of a palette pick list stands for.
enum Pick {
    Nothing,
    Session(u64),
    Layout(String),
    Agent { agent: String, place: Place, worktree: bool },
    Task { argv: Vec<String>, title: String, dir: PathBuf },
}

fn closed_sessions_file() -> Option<PathBuf> {
    dirs::state_dir().map(|d| d.join("steezy").join("closed-sessions"))
}

fn load_closed_sessions() -> std::collections::HashSet<u64> {
    closed_sessions_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| t.split_whitespace().filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_default()
}

fn save_closed_sessions(ids: &std::collections::HashSet<u64>) {
    let Some(path) = closed_sessions_file() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
    let _ = std::fs::write(path, text.join("\n"));
}

fn space_order_file() -> PathBuf {
    hive_core::paths::Paths::resolve().state_dir.join("space-order")
}

/// Hive's saved space order: one space root per line.
fn load_space_order() -> Vec<String> {
    std::fs::read_to_string(space_order_file())
        .map(|t| t.lines().filter(|l| !l.is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

fn save_space_order(roots: &[String]) {
    let path = space_order_file();
    let mut text = roots.join("\n");
    text.push('\n');
    let tmp = path.with_extension("tmp");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, &path)) {
        log::warn!("couldn't save the space order to {}: {e}", path.display());
    }
}
