use crate::config::ShaderPreset;
use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteAction {
    NewTab,
    NextTab,
    ToggleOverview,
    ToggleHivemind,
    ToggleEditor,
    ToggleBrowser,
    StopVideo,
    TogglePaneZoom,
    ToggleBroadcast,
    EqualizePanes,
    SwapNextPane,
    LayoutDev3,
    LayoutQuad2x2,
    SpawnAgentWorktree(&'static str),
    SpawnAgent(&'static str),
    HiveTakeControl,
    HiveTerminate,
    HiveOpenBoard,
    HiveNewSpace,
    HiveReview,
    HiveNewWith,
    HiveSplitRightWith,
    HiveSplitDownWith,
    HiveWorktreeTerminal,
    HiveSearchSessions,
    HiveRestore,
    HiveNextSpace,
    HivePrevSpace,
    HiveMoveSpaceUp,
    HiveMoveSpaceDown,
    HiveSidebarTree,
    HiveRenameTab,
    HiveRename,
    HiveRenameSpace,
    HiveCloseSpace,
    HiveRunTask,
    HiveLayout,
    HiveNotes,
    HiveSettings,
    HiveHelp,
    HivePullRequest,
    HiveUsage,
    SplitHorizontal,
    SplitVertical,
    ClosePane,
    NextPane,
    OpenFuzzySearch,
    OpenSmartInstall,
    EnableAutoInstallHook,
    CopyLastBlock,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    CycleShader,
    LoadCustomShader,
    SetShader(ShaderPreset),
    SetTheme(&'static str),
    TogglePhysicsCursor,
    ToggleCommandBlocks,
    ToggleArcadeMode,
    ToggleErrorShake,
    ToggleCommandFx,
    TriggerScreensaver,
    ToggleShitshow,
    ReloadConfig,
    CopySelection,
    PasteClipboard,
    PromptSubmit,
    PromptCancel,
    /// The chosen entry of a `Prompt::Pick` list (index into that list).
    PromptPick(usize),
}

/// A question the palette asks instead of listing commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    /// Type a new name for a Hive space.
    RenameSpace(u64),
    /// Confirm closing a Hive space and ending its sessions.
    CloseSpace(u64),
    /// Type a new label for a Hive session.
    RenameSession(u64),
    /// Confirm terminating a Hive session.
    Terminate(u64),
    /// Type a new name for a tab (by tab id).
    RenameTab(u64),
    /// Pick one of a list the app supplied; answers `PromptPick(index)`.
    Pick,
}

#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub title: Cow<'static, str>,
    pub subtitle: Cow<'static, str>,
    pub action: PaletteAction,
}

pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub prompt: Option<Prompt>,
    items: Vec<PaletteItem>,
    prompt_items: Vec<PaletteItem>,
}

impl Default for CommandPalette {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandPalette {
    pub fn new() -> Self {
        Self {
            open: false,
            query: String::new(),
            selected: 0,
            prompt: None,
            prompt_items: Vec::new(),
            items: vec![
                PaletteItem {
                    title: "Search: Fuzzy Scrollback & History".into(),
                    subtitle: "Ctrl+Shift+F".into(),
                    action: PaletteAction::OpenFuzzySearch,
                },
                PaletteItem {
                    title: "Package: Smart Install & Add to PATH".into(),
                    subtitle: "Ctrl+Shift+I".into(),
                    action: PaletteAction::OpenSmartInstall,
                },
                PaletteItem {
                    title: "Shell: Enable Auto-Install on Missing Command".into(),
                    subtitle: "Inject command_not_found_handle in pane".into(),
                    action: PaletteAction::EnableAutoInstallHook,
                },
                PaletteItem {
                    title: "Tab: New Tab".into(),
                    subtitle: "Ctrl+Shift+T".into(),
                    action: PaletteAction::NewTab,
                },
                PaletteItem {
                    title: "Tab: Next Tab".into(),
                    subtitle: "Ctrl+Shift+Tab".into(),
                    action: PaletteAction::NextTab,
                },
                PaletteItem {
                    title: "Browser: Toggle Built-In Steezy Web Browser".into(),
                    subtitle: "Ctrl+Shift+G (or OSC 999;browse=<url>)".into(),
                    action: PaletteAction::ToggleBrowser,
                },
                PaletteItem {
                    title: "Media: Stop Playing Terminal Video".into(),
                    subtitle: "Stops OSC 999;play=<file> stream".into(),
                    action: PaletteAction::StopVideo,
                },
                PaletteItem {
                    title: "Editor: Toggle Steezy Modal Editor (Neovim Mode)".into(),
                    subtitle: "Ctrl+Shift+O (or run `stz <file>`)".into(),
                    action: PaletteAction::ToggleEditor,
                },
                PaletteItem {
                    title: "Multiplexer: Toggle Pane Zoom (Maximize)".into(),
                    subtitle: "Ctrl+Shift+Z".into(),
                    action: PaletteAction::TogglePaneZoom,
                },
                PaletteItem {
                    title: "Multiplexer: Toggle Broadcast Input to All Panes".into(),
                    subtitle: "Ctrl+Shift+M".into(),
                    action: PaletteAction::ToggleBroadcast,
                },
                PaletteItem {
                    title: "Multiplexer: Equalize Panes (Reset Split Ratios)".into(),
                    subtitle: "Ctrl+Shift+=".into(),
                    action: PaletteAction::EqualizePanes,
                },
                PaletteItem {
                    title: "Multiplexer: Swap Focused Pane with Next".into(),
                    subtitle: "Reorder splits in current tab".into(),
                    action: PaletteAction::SwapNextPane,
                },
                PaletteItem {
                    title: "Layout: 3-Pane Dev (Main + 2 Side)".into(),
                    subtitle: "Split left + top/bottom right".into(),
                    action: PaletteAction::LayoutDev3,
                },
                PaletteItem {
                    title: "Layout: 2x2 Quad Grid".into(),
                    subtitle: "4 equal panes in active tab".into(),
                    action: PaletteAction::LayoutQuad2x2,
                },
                PaletteItem {
                    title: "Hivemind: Toggle Agent Sidebar".into(),
                    subtitle: "Ctrl+Shift+H · new terminals run in hived (like hive)".into(),
                    action: PaletteAction::ToggleHivemind,
                },
                PaletteItem {
                    title: "Hivemind: New Claude".into(),
                    subtitle: "hived session in the current space".into(),
                    action: PaletteAction::SpawnAgent("claude"),
                },
                PaletteItem {
                    title: "Hivemind: New Codex".into(),
                    subtitle: "hived session in the current space".into(),
                    action: PaletteAction::SpawnAgent("codex"),
                },
                PaletteItem {
                    title: "Hivemind: New Gemini".into(),
                    subtitle: "hived session in the current space".into(),
                    action: PaletteAction::SpawnAgent("gemini"),
                },
                PaletteItem {
                    title: "Hivemind: New OpenCode".into(),
                    subtitle: "hived session in the current space".into(),
                    action: PaletteAction::SpawnAgent("opencode"),
                },
                PaletteItem {
                    title: "Hivemind: Spawn OpenCode in Git Worktree".into(),
                    subtitle: "Isolated branch + split pane".into(),
                    action: PaletteAction::SpawnAgentWorktree("opencode"),
                },
                PaletteItem {
                    title: "Hivemind: Take Control of Session".into(),
                    subtitle: "Ctrl+Shift+A · type here instead of another window".into(),
                    action: PaletteAction::HiveTakeControl,
                },
                PaletteItem {
                    title: "Hivemind: Terminate Focused Session".into(),
                    subtitle: "Stops the agent in hived (closing a pane only detaches)".into(),
                    action: PaletteAction::HiveTerminate,
                },
                PaletteItem {
                    title: "Hivemind: New terminal with…".into(),
                    subtitle: "Pick an agent or a shell for a new tab".into(),
                    action: PaletteAction::HiveNewWith,
                },
                PaletteItem {
                    title: "Hivemind: Split right with…".into(),
                    subtitle: "Pick an agent for a split on the right".into(),
                    action: PaletteAction::HiveSplitRightWith,
                },
                PaletteItem {
                    title: "Hivemind: Split below with…".into(),
                    subtitle: "Pick an agent for a split below".into(),
                    action: PaletteAction::HiveSplitDownWith,
                },
                PaletteItem {
                    title: "Hivemind: New worktree terminal".into(),
                    subtitle: "A terminal in its own git worktree and branch".into(),
                    action: PaletteAction::HiveWorktreeTerminal,
                },
                PaletteItem {
                    title: "Hivemind: Search sessions".into(),
                    subtitle: "Every session in every space".into(),
                    action: PaletteAction::HiveSearchSessions,
                },
                PaletteItem {
                    title: "Hivemind: Restore ended sessions".into(),
                    subtitle: "Relaunch agents that ended with an earlier hived, resuming them".into(),
                    action: PaletteAction::HiveRestore,
                },
                PaletteItem {
                    title: "Hivemind: Next space".into(),
                    subtitle: "Alt+↓".into(),
                    action: PaletteAction::HiveNextSpace,
                },
                PaletteItem {
                    title: "Hivemind: Previous space".into(),
                    subtitle: "Alt+↑".into(),
                    action: PaletteAction::HivePrevSpace,
                },
                PaletteItem {
                    title: "Hivemind: Move space up".into(),
                    subtitle: "Reorder the sidebar (shared with Hive)".into(),
                    action: PaletteAction::HiveMoveSpaceUp,
                },
                PaletteItem {
                    title: "Hivemind: Move space down".into(),
                    subtitle: "Reorder the sidebar (shared with Hive)".into(),
                    action: PaletteAction::HiveMoveSpaceDown,
                },
                PaletteItem {
                    title: "Hivemind: Toggle sidebar tree".into(),
                    subtitle: "Agents listed under their spaces".into(),
                    action: PaletteAction::HiveSidebarTree,
                },
                PaletteItem {
                    title: "Hivemind: Rename tab".into(),
                    subtitle: "Name this tab".into(),
                    action: PaletteAction::HiveRenameTab,
                },
                PaletteItem {
                    title: "Hivemind: Rename session".into(),
                    subtitle: "Name the focused session".into(),
                    action: PaletteAction::HiveRename,
                },
                PaletteItem {
                    title: "Hivemind: Rename space".into(),
                    subtitle: "Name the shown space".into(),
                    action: PaletteAction::HiveRenameSpace,
                },
                PaletteItem {
                    title: "Hivemind: Close space".into(),
                    subtitle: "End every session in the shown space".into(),
                    action: PaletteAction::HiveCloseSpace,
                },
                PaletteItem {
                    title: "Hivemind: Run task".into(),
                    subtitle: "Pick a just / npm / make / cargo task and run it beside the agent".into(),
                    action: PaletteAction::HiveRunTask,
                },
                PaletteItem {
                    title: "Hivemind: Layout".into(),
                    subtitle: "Open a [layouts.<name>] from Hive's config".into(),
                    action: PaletteAction::HiveLayout,
                },
                PaletteItem {
                    title: "Hivemind: Notes".into(),
                    subtitle: "Hive's notes app on this space's Obsidian vault".into(),
                    action: PaletteAction::HiveNotes,
                },
                PaletteItem {
                    title: "Hivemind: Settings".into(),
                    subtitle: "Edit Hive's config.toml".into(),
                    action: PaletteAction::HiveSettings,
                },
                PaletteItem {
                    title: "Hivemind: Help".into(),
                    subtitle: "Keys and where everything is".into(),
                    action: PaletteAction::HiveHelp,
                },
                PaletteItem {
                    title: "Hivemind: Task Board".into(),
                    subtitle: "hive board for this space: add, assign and spawn tasks".into(),
                    action: PaletteAction::HiveOpenBoard,
                },
                PaletteItem {
                    title: "Hivemind: New Space".into(),
                    subtitle: "A terminal in a space of its own (cd into a repo)".into(),
                    action: PaletteAction::HiveNewSpace,
                },
                PaletteItem {
                    title: "Hivemind: Spawn Claude in Git Worktree".into(),
                    subtitle: "Isolated branch + split pane".into(),
                    action: PaletteAction::SpawnAgentWorktree("claude"),
                },
                PaletteItem {
                    title: "Hivemind: Spawn Codex in Git Worktree".into(),
                    subtitle: "Isolated branch + split pane".into(),
                    action: PaletteAction::SpawnAgentWorktree("codex"),
                },
                PaletteItem {
                    title: "Hivemind: Spawn Gemini in Git Worktree".into(),
                    subtitle: "Isolated branch + split pane".into(),
                    action: PaletteAction::SpawnAgentWorktree("gemini"),
                },
                PaletteItem {
                    title: "Workspace: Spatial Overview (All Tabs & Panes)".into(),
                    subtitle: "Ctrl+Shift+Space".into(),
                    action: PaletteAction::ToggleOverview,
                },
                PaletteItem {
                    title: "Block: Copy Last Command Output".into(),
                    subtitle: "Ctrl+Shift+B".into(),
                    action: PaletteAction::CopyLastBlock,
                },
                PaletteItem {
                    title: "View: Zoom In".into(),
                    subtitle: "Ctrl+=".into(),
                    action: PaletteAction::ZoomIn,
                },
                PaletteItem {
                    title: "View: Zoom Out".into(),
                    subtitle: "Ctrl+-".into(),
                    action: PaletteAction::ZoomOut,
                },
                PaletteItem {
                    title: "View: Reset Zoom".into(),
                    subtitle: "Ctrl+0".into(),
                    action: PaletteAction::ZoomReset,
                },
                PaletteItem {
                    title: "Shader: Load ~/.config/steezy/shaders/custom.wgsl".into(),
                    subtitle: "Hot-reload custom WGSL post shader".into(),
                    action: PaletteAction::LoadCustomShader,
                },
                PaletteItem {
                    title: "Shader: Cycle Post-Process Preset".into(),
                    subtitle: "Ctrl+Shift+S".into(),
                    action: PaletteAction::CycleShader,
                },
                PaletteItem {
                    title: "Shader: Clean".into(),
                    subtitle: "Crisp GPU text + subtle cursor glow".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Clean),
                },
                PaletteItem {
                    title: "Shader: CRT Phosphor".into(),
                    subtitle: "Scanlines, curvature & chromatic aberration".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Crt),
                },
                PaletteItem {
                    title: "Shader: Neon Bloom".into(),
                    subtitle: "Soft phosphor glow + reactive cursor aura".into(),
                    action: PaletteAction::SetShader(ShaderPreset::NeonBloom),
                },
                PaletteItem {
                    title: "Shader: Cyber Pulse".into(),
                    subtitle: "Reactive keystroke & exit-code vignette".into(),
                    action: PaletteAction::SetShader(ShaderPreset::CyberPulse),
                },
                PaletteItem {
                    title: "Shader: Acid Trip".into(),
                    subtitle: "Liquid waves, prism dispersion & iridescent cursor plasma".into(),
                    action: PaletteAction::SetShader(ShaderPreset::AcidTrip),
                },
                PaletteItem {
                    title: "Shader: Hyperspace".into(),
                    subtitle: "Light-speed starfield streaks that surge when you type".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Hyperspace),
                },
                PaletteItem {
                    title: "Shader: Matrix Rain".into(),
                    subtitle: "Falling emerald digital rain behind your code".into(),
                    action: PaletteAction::SetShader(ShaderPreset::MatrixRain),
                },
                PaletteItem {
                    title: "Shader: Synthwave Grid".into(),
                    subtitle: "3D scrolling neon laser horizon & grid".into(),
                    action: PaletteAction::SetShader(ShaderPreset::SynthwaveGrid),
                },
                PaletteItem {
                    title: "Shader: Vortex".into(),
                    subtitle: "Gravitational spiral & accretion ring around cursor".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Vortex),
                },
                PaletteItem {
                    title: "Shader: Cyber Glitch".into(),
                    subtitle: "Scanline jitter & RGB tear on keystrokes/errors".into(),
                    action: PaletteAction::SetShader(ShaderPreset::CyberGlitch),
                },
                PaletteItem {
                    title: "Shader: Aurora".into(),
                    subtitle: "Shimmering northern lights ribbons".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Aurora),
                },
                PaletteItem {
                    title: "Shader: Thermal".into(),
                    subtitle: "Predator infrared heat-map around cursor & text".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Thermal),
                },
                PaletteItem {
                    title: "Theme: Steezy Vice".into(),
                    subtitle: "90s chrome cyan, subtle rose & obsidian".into(),
                    action: PaletteAction::SetTheme("Steezy Vice"),
                },
                PaletteItem {
                    title: "Theme: Steezy Dark".into(),
                    subtitle: "Electric cyan & midnight slate".into(),
                    action: PaletteAction::SetTheme("Steezy Dark"),
                },
                PaletteItem {
                    title: "Theme: Tokyo Night".into(),
                    subtitle: "Deep indigo & neon blue/violet".into(),
                    action: PaletteAction::SetTheme("Tokyo Night"),
                },
                PaletteItem {
                    title: "Theme: Catppuccin Mocha".into(),
                    subtitle: "Warm pastel dark".into(),
                    action: PaletteAction::SetTheme("Catppuccin Mocha"),
                },
                PaletteItem {
                    title: "Theme: Gruvbox Dark".into(),
                    subtitle: "Retro warm amber & olive".into(),
                    action: PaletteAction::SetTheme("Gruvbox Dark"),
                },
                PaletteItem {
                    title: "Pane: Split Horizontal".into(),
                    subtitle: "Ctrl+Shift+D".into(),
                    action: PaletteAction::SplitHorizontal,
                },
                PaletteItem {
                    title: "Pane: Split Vertical".into(),
                    subtitle: "Ctrl+Shift+E".into(),
                    action: PaletteAction::SplitVertical,
                },
                PaletteItem {
                    title: "Pane: Focus Next".into(),
                    subtitle: "Ctrl+Shift+]".into(),
                    action: PaletteAction::NextPane,
                },
                PaletteItem {
                    title: "Pane: Close Current".into(),
                    subtitle: "Ctrl+Shift+W".into(),
                    action: PaletteAction::ClosePane,
                },
                PaletteItem {
                    title: "CIRCUS: Toggle Shitshow Mode (Auto-Cycle Wild Shaders)".into(),
                    subtitle: "Or type 'shitshow' in any shell prompt".into(),
                    action: PaletteAction::ToggleShitshow,
                },
                PaletteItem {
                    title: "Shader: Fireworks".into(),
                    subtitle: "Bursting neon fireworks & cursor sparks".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Fireworks),
                },
                PaletteItem {
                    title: "Shader: Liquid Gold".into(),
                    subtitle: "Molten metallic gold sheen & cursor embers".into(),
                    action: PaletteAction::SetShader(ShaderPreset::LiquidGold),
                },
                PaletteItem {
                    title: "Shader: Blacklight".into(),
                    subtitle: "UV blacklight with fluorescent cyan/violet pop".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Blacklight),
                },
                PaletteItem {
                    title: "Shader: Circus".into(),
                    subtitle: "Spinning big-top rays, falling confetti & rainbow cursor".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Circus),
                },
                PaletteItem {
                    title: "Hivemind: Review changes".into(),
                    subtitle: "lazygit, tig or git diff in the focused space (like Hive)".into(),
                    action: PaletteAction::HiveReview,
                },
                PaletteItem {
                    title: "Hivemind: Pull request checks".into(),
                    subtitle: "gh pr checks --watch".into(),
                    action: PaletteAction::HivePullRequest,
                },
                PaletteItem {
                    title: "Hivemind: Usage".into(),
                    subtitle: "Token usage and cost (ccusage blocks --live)".into(),
                    action: PaletteAction::HiveUsage,
                },
                PaletteItem {
                    title: "Shader: Hivemind".into(),
                    subtitle: "The welcome splash's colours: text in a cyan to honey to amber gradient".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Honeycomb),
                },
                PaletteItem {
                    title: "Shader: Prism".into(),
                    subtitle: "STEEZY's logo gradient: comet cursor trail, prism keystroke rings, sweeping edge light".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Prism),
                },
                PaletteItem {
                    title: "Theme: Prism".into(),
                    subtitle: "STEEZY's logo colours: cyan, periwinkle, violet and pink".into(),
                    action: PaletteAction::SetTheme("Prism"),
                },
                PaletteItem {
                    title: "Shader: Starliner".into(),
                    subtitle: "Luxury starship: silver glow, quasar mkdir, black-hole rm, side-on warp for cd".into(),
                    action: PaletteAction::SetShader(ShaderPreset::Starliner),
                },
                PaletteItem {
                    title: "Theme: Starliner".into(),
                    subtitle: "Silver and graphite, sleek and minimal".into(),
                    action: PaletteAction::SetTheme("Starliner"),
                },
                PaletteItem {
                    title: "Theme: Omarchy".into(),
                    subtitle: "Matches your current Omarchy theme (follows theme switches)".into(),
                    action: PaletteAction::SetTheme("Omarchy"),
                },
                PaletteItem {
                    title: "Theme: Hivemind".into(),
                    subtitle: "Deep teal with cyan, honey and amber (matches the welcome splash)".into(),
                    action: PaletteAction::SetTheme("Hivemind"),
                },
                PaletteItem {
                    title: "Shader: Chroma Split".into(),
                    subtitle: "Red/cyan RGB split like a misaligned retro CRT (3D-glasses look)".into(),
                    action: PaletteAction::SetShader(ShaderPreset::ChromaSplit),
                },
                PaletteItem {
                    title: "Arcade: Toggle Combo & WPM Meter".into(),
                    subtitle: "Live typing speed & combo counter in HUD".into(),
                    action: PaletteAction::ToggleArcadeMode,
                },
                PaletteItem {
                    title: "Effect: Toggle Command-Triggered FX (mkdir, rm, git, cd)".into(),
                    subtitle: "GPU shader bursts on shell commands".into(),
                    action: PaletteAction::ToggleCommandFx,
                },
                PaletteItem {
                    title: "Effect: Toggle Screen Shake on Command Error".into(),
                    subtitle: "Micro-shake on non-zero exit code".into(),
                    action: PaletteAction::ToggleErrorShake,
                },
                PaletteItem {
                    title: "Effect: Trigger Idle Kaleidoscope Screensaver".into(),
                    subtitle: "Wakes on any key or mouse move".into(),
                    action: PaletteAction::TriggerScreensaver,
                },
                PaletteItem {
                    title: "Toggle Physics Cursor Trail".into(),
                    subtitle: "Spring-damped velocity cursor".into(),
                    action: PaletteAction::TogglePhysicsCursor,
                },
                PaletteItem {
                    title: "Toggle Command Block Gutter".into(),
                    subtitle: "OSC 133 status bars".into(),
                    action: PaletteAction::ToggleCommandBlocks,
                },
                PaletteItem {
                    title: "Clipboard: Copy".into(),
                    subtitle: "Ctrl+Shift+C".into(),
                    action: PaletteAction::CopySelection,
                },
                PaletteItem {
                    title: "Clipboard: Paste".into(),
                    subtitle: "Ctrl+Shift+V".into(),
                    action: PaletteAction::PasteClipboard,
                },
                PaletteItem {
                    title: "Config: Reload".into(),
                    subtitle: "~/.config/steezy/config.toml".into(),
                    action: PaletteAction::ReloadConfig,
                },
            ],
        }
    }

    /// Opens the palette as a question: a name to type or a yes/no.
    pub fn open_prompt(&mut self, prompt: Prompt, initial: String) {
        self.open = true;
        self.prompt = Some(prompt);
        self.query = initial;
        self.selected = 0;
        self.prompt_items = match prompt {
            Prompt::RenameSpace(_) => vec![PaletteItem {
                title: "Rename space".into(),
                subtitle: "Type the new name, Enter to save, Esc to cancel".into(),
                action: PaletteAction::PromptSubmit,
            }],
            Prompt::Pick => Vec::new(),
            Prompt::RenameTab(_) => vec![PaletteItem {
                title: "Rename tab".into(),
                subtitle: "Type the new name, Enter to save, Esc to cancel".into(),
                action: PaletteAction::PromptSubmit,
            }],
            Prompt::RenameSession(_) => vec![PaletteItem {
                title: "Rename".into(),
                subtitle: "Type the new name, Enter to save, Esc to cancel".into(),
                action: PaletteAction::PromptSubmit,
            }],
            Prompt::Terminate(_) => vec![
                PaletteItem {
                    title: "Terminate".into(),
                    subtitle: "Stops the agent and ends the session".into(),
                    action: PaletteAction::PromptSubmit,
                },
                PaletteItem {
                    title: "Cancel".into(),
                    subtitle: "Keep it running".into(),
                    action: PaletteAction::PromptCancel,
                },
            ],
            Prompt::CloseSpace(_) => vec![
                PaletteItem {
                    title: "Close the space".into(),
                    subtitle: "Ends every session in it".into(),
                    action: PaletteAction::PromptSubmit,
                },
                PaletteItem {
                    title: "Cancel".into(),
                    subtitle: "Keep it".into(),
                    action: PaletteAction::PromptCancel,
                },
            ],
        };
    }

    /// Opens the palette as a searchable list of `(title, subtitle)`;
    /// choosing entry `i` answers `PaletteAction::PromptPick(i)`.
    pub fn open_pick(&mut self, entries: Vec<(String, String)>) {
        self.open = true;
        self.prompt = Some(Prompt::Pick);
        self.query.clear();
        self.selected = 0;
        self.prompt_items = entries
            .into_iter()
            .enumerate()
            .map(|(i, (t, sub))| PaletteItem {
                title: t.into(),
                subtitle: sub.into(),
                action: PaletteAction::PromptPick(i),
            })
            .collect();
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.prompt = None;
        if self.open {
            self.query.clear();
            self.selected = 0;
        }
    }

    pub fn filtered(&self) -> Vec<&PaletteItem> {
        let q = self.query.trim().to_lowercase();
        let source = match self.prompt {
            Some(Prompt::Pick) => &self.prompt_items,
            Some(_) => return self.prompt_items.iter().collect(),
            None => &self.items,
        };
        if q.is_empty() {
            return source.iter().collect();
        }
        let mut scored: Vec<(usize, &PaletteItem)> = source
            .iter()
            .filter_map(|item| fuzzy_score(&q, &item.title).map(|s| (s, item)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().map(|(_, item)| item).collect()
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.filtered().len();
        if len == 0 {
            self.selected = 0;
            return;
        }
        let next = (self.selected as isize + delta).rem_euclid(len as isize);
        self.selected = next as usize;
    }

    pub fn confirm(&mut self) -> Option<PaletteAction> {
        let action = self.filtered().get(self.selected).map(|i| i.action.clone());
        self.open = false;
        self.query.clear();
        self.selected = 0;
        action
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
    fn fuzzy_filters_shaders_and_themes() {
        let mut p = CommandPalette::new();
        p.query = "crt".into();
        let res = p.filtered();
        assert!(!res.is_empty());
        assert_eq!(res[0].action, PaletteAction::SetShader(ShaderPreset::Crt));
    }

    #[test]
    fn confirm_closes_palette_and_returns_action() {
        let mut p = CommandPalette::new();
        p.toggle();
        p.query = "gruv".into();
        let act = p.confirm();
        assert_eq!(act, Some(PaletteAction::SetTheme("Gruvbox Dark")));
        assert!(!p.open);
    }
}

#[cfg(test)]
mod pick_tests {
    use super::*;

    #[test]
    fn pick_lists_filter_and_answer_with_their_index() {
        let mut p = CommandPalette::new();
        p.open_pick(vec![
            ("claude".into(), "claude".into()),
            ("codex".into(), "codex".into()),
            ("shell".into(), "a terminal".into()),
        ]);
        assert_eq!(p.filtered().len(), 3);
        p.query = "sh".into();
        let f = p.filtered();
        assert_eq!(f[0].title, "shell");
        assert_eq!(f[0].action, PaletteAction::PromptPick(2));
    }

    #[test]
    fn text_prompts_keep_the_typed_name() {
        let mut p = CommandPalette::new();
        p.open_prompt(Prompt::RenameSpace(4), "steezy".into());
        assert_eq!(p.query, "steezy");
        p.query = "anything".into();
        assert_eq!(p.filtered()[0].action, PaletteAction::PromptSubmit);
    }
}
