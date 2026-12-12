use crate::config::ShaderPreset;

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
}

#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub action: PaletteAction,
}

pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    items: Vec<PaletteItem>,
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
            items: vec![
                PaletteItem {
                    title: "Search: Fuzzy Scrollback & History",
                    subtitle: "Ctrl+Shift+F",
                    action: PaletteAction::OpenFuzzySearch,
                },
                PaletteItem {
                    title: "Package: Smart Install & Add to PATH",
                    subtitle: "Ctrl+Shift+I",
                    action: PaletteAction::OpenSmartInstall,
                },
                PaletteItem {
                    title: "Shell: Enable Auto-Install on Missing Command",
                    subtitle: "Inject command_not_found_handle in pane",
                    action: PaletteAction::EnableAutoInstallHook,
                },
                PaletteItem {
                    title: "Tab: New Tab",
                    subtitle: "Ctrl+Shift+T",
                    action: PaletteAction::NewTab,
                },
                PaletteItem {
                    title: "Tab: Next Tab",
                    subtitle: "Ctrl+Shift+Tab",
                    action: PaletteAction::NextTab,
                },
                PaletteItem {
                    title: "Browser: Toggle Built-In Steezy Web Browser",
                    subtitle: "Ctrl+Shift+G (or OSC 999;browse=<url>)",
                    action: PaletteAction::ToggleBrowser,
                },
                PaletteItem {
                    title: "Media: Stop Playing Terminal Video",
                    subtitle: "Stops OSC 999;play=<file> stream",
                    action: PaletteAction::StopVideo,
                },
                PaletteItem {
                    title: "Editor: Toggle Steezy Modal Editor (Neovim Mode)",
                    subtitle: "Ctrl+Shift+O (or run `stz <file>`)",
                    action: PaletteAction::ToggleEditor,
                },
                PaletteItem {
                    title: "Multiplexer: Toggle Pane Zoom (Maximize)",
                    subtitle: "Ctrl+Shift+Z",
                    action: PaletteAction::TogglePaneZoom,
                },
                PaletteItem {
                    title: "Multiplexer: Toggle Broadcast Input to All Panes",
                    subtitle: "Ctrl+Shift+M",
                    action: PaletteAction::ToggleBroadcast,
                },
                PaletteItem {
                    title: "Multiplexer: Equalize Panes (Reset Split Ratios)",
                    subtitle: "Ctrl+Shift+=",
                    action: PaletteAction::EqualizePanes,
                },
                PaletteItem {
                    title: "Multiplexer: Swap Focused Pane with Next",
                    subtitle: "Reorder splits in current tab",
                    action: PaletteAction::SwapNextPane,
                },
                PaletteItem {
                    title: "Layout: 3-Pane Dev (Main + 2 Side)",
                    subtitle: "Split left + top/bottom right",
                    action: PaletteAction::LayoutDev3,
                },
                PaletteItem {
                    title: "Layout: 2x2 Quad Grid",
                    subtitle: "4 equal panes in active tab",
                    action: PaletteAction::LayoutQuad2x2,
                },
                PaletteItem {
                    title: "Hivemind: Toggle Agent Sidebar",
                    subtitle: "Ctrl+Shift+H · new terminals run in hived (like hive)",
                    action: PaletteAction::ToggleHivemind,
                },
                PaletteItem {
                    title: "Hivemind: New Claude",
                    subtitle: "hived session in the current space",
                    action: PaletteAction::SpawnAgent("claude"),
                },
                PaletteItem {
                    title: "Hivemind: New Codex",
                    subtitle: "hived session in the current space",
                    action: PaletteAction::SpawnAgent("codex"),
                },
                PaletteItem {
                    title: "Hivemind: New Gemini",
                    subtitle: "hived session in the current space",
                    action: PaletteAction::SpawnAgent("gemini"),
                },
                PaletteItem {
                    title: "Hivemind: New OpenCode",
                    subtitle: "hived session in the current space",
                    action: PaletteAction::SpawnAgent("opencode"),
                },
                PaletteItem {
                    title: "Hivemind: Spawn OpenCode in Git Worktree",
                    subtitle: "Isolated branch + split pane",
                    action: PaletteAction::SpawnAgentWorktree("opencode"),
                },
                PaletteItem {
                    title: "Hivemind: Take Control of Session",
                    subtitle: "Ctrl+Shift+A · type here instead of another window",
                    action: PaletteAction::HiveTakeControl,
                },
                PaletteItem {
                    title: "Hivemind: Terminate Focused Session",
                    subtitle: "Stops the agent in hived (closing a pane only detaches)",
                    action: PaletteAction::HiveTerminate,
                },
                PaletteItem {
                    title: "Hivemind: Task Board",
                    subtitle: "hive board for this space: add, assign and spawn tasks",
                    action: PaletteAction::HiveOpenBoard,
                },
                PaletteItem {
                    title: "Hivemind: New Space",
                    subtitle: "A terminal in a space of its own (cd into a repo)",
                    action: PaletteAction::HiveNewSpace,
                },
                PaletteItem {
                    title: "Hivemind: Spawn Claude in Git Worktree",
                    subtitle: "Isolated branch + split pane",
                    action: PaletteAction::SpawnAgentWorktree("claude"),
                },
                PaletteItem {
                    title: "Hivemind: Spawn Codex in Git Worktree",
                    subtitle: "Isolated branch + split pane",
                    action: PaletteAction::SpawnAgentWorktree("codex"),
                },
                PaletteItem {
                    title: "Hivemind: Spawn Gemini in Git Worktree",
                    subtitle: "Isolated branch + split pane",
                    action: PaletteAction::SpawnAgentWorktree("gemini"),
                },
                PaletteItem {
                    title: "Workspace: Spatial Overview (All Tabs & Panes)",
                    subtitle: "Ctrl+Shift+Space",
                    action: PaletteAction::ToggleOverview,
                },
                PaletteItem {
                    title: "Block: Copy Last Command Output",
                    subtitle: "Ctrl+Shift+B",
                    action: PaletteAction::CopyLastBlock,
                },
                PaletteItem {
                    title: "View: Zoom In",
                    subtitle: "Ctrl+=",
                    action: PaletteAction::ZoomIn,
                },
                PaletteItem {
                    title: "View: Zoom Out",
                    subtitle: "Ctrl+-",
                    action: PaletteAction::ZoomOut,
                },
                PaletteItem {
                    title: "View: Reset Zoom",
                    subtitle: "Ctrl+0",
                    action: PaletteAction::ZoomReset,
                },
                PaletteItem {
                    title: "Shader: Load ~/.config/steezy/shaders/custom.wgsl",
                    subtitle: "Hot-reload custom WGSL post shader",
                    action: PaletteAction::LoadCustomShader,
                },
                PaletteItem {
                    title: "Shader: Cycle Post-Process Preset",
                    subtitle: "Ctrl+Shift+S",
                    action: PaletteAction::CycleShader,
                },
                PaletteItem {
                    title: "Shader: Clean",
                    subtitle: "Crisp GPU text + subtle cursor glow",
                    action: PaletteAction::SetShader(ShaderPreset::Clean),
                },
                PaletteItem {
                    title: "Shader: CRT Phosphor",
                    subtitle: "Scanlines, curvature & chromatic aberration",
                    action: PaletteAction::SetShader(ShaderPreset::Crt),
                },
                PaletteItem {
                    title: "Shader: Neon Bloom",
                    subtitle: "Soft phosphor glow + reactive cursor aura",
                    action: PaletteAction::SetShader(ShaderPreset::NeonBloom),
                },
                PaletteItem {
                    title: "Shader: Cyber Pulse",
                    subtitle: "Reactive keystroke & exit-code vignette",
                    action: PaletteAction::SetShader(ShaderPreset::CyberPulse),
                },
                PaletteItem {
                    title: "Shader: Acid Trip",
                    subtitle: "Liquid waves, prism dispersion & iridescent cursor plasma",
                    action: PaletteAction::SetShader(ShaderPreset::AcidTrip),
                },
                PaletteItem {
                    title: "Shader: Hyperspace",
                    subtitle: "Light-speed starfield streaks that surge when you type",
                    action: PaletteAction::SetShader(ShaderPreset::Hyperspace),
                },
                PaletteItem {
                    title: "Shader: Matrix Rain",
                    subtitle: "Falling emerald digital rain behind your code",
                    action: PaletteAction::SetShader(ShaderPreset::MatrixRain),
                },
                PaletteItem {
                    title: "Shader: Synthwave Grid",
                    subtitle: "3D scrolling neon laser horizon & grid",
                    action: PaletteAction::SetShader(ShaderPreset::SynthwaveGrid),
                },
                PaletteItem {
                    title: "Shader: Vortex",
                    subtitle: "Gravitational spiral & accretion ring around cursor",
                    action: PaletteAction::SetShader(ShaderPreset::Vortex),
                },
                PaletteItem {
                    title: "Shader: Cyber Glitch",
                    subtitle: "Scanline jitter & RGB tear on keystrokes/errors",
                    action: PaletteAction::SetShader(ShaderPreset::CyberGlitch),
                },
                PaletteItem {
                    title: "Shader: Aurora",
                    subtitle: "Shimmering northern lights ribbons",
                    action: PaletteAction::SetShader(ShaderPreset::Aurora),
                },
                PaletteItem {
                    title: "Shader: Thermal",
                    subtitle: "Predator infrared heat-map around cursor & text",
                    action: PaletteAction::SetShader(ShaderPreset::Thermal),
                },
                PaletteItem {
                    title: "Theme: Steezy Vice",
                    subtitle: "90s chrome cyan, subtle rose & obsidian",
                    action: PaletteAction::SetTheme("Steezy Vice"),
                },
                PaletteItem {
                    title: "Theme: Steezy Dark",
                    subtitle: "Electric cyan & midnight slate",
                    action: PaletteAction::SetTheme("Steezy Dark"),
                },
                PaletteItem {
                    title: "Theme: Tokyo Night",
                    subtitle: "Deep indigo & neon blue/violet",
                    action: PaletteAction::SetTheme("Tokyo Night"),
                },
                PaletteItem {
                    title: "Theme: Catppuccin Mocha",
                    subtitle: "Warm pastel dark",
                    action: PaletteAction::SetTheme("Catppuccin Mocha"),
                },
                PaletteItem {
                    title: "Theme: Gruvbox Dark",
                    subtitle: "Retro warm amber & olive",
                    action: PaletteAction::SetTheme("Gruvbox Dark"),
                },
                PaletteItem {
                    title: "Pane: Split Horizontal",
                    subtitle: "Ctrl+Shift+D",
                    action: PaletteAction::SplitHorizontal,
                },
                PaletteItem {
                    title: "Pane: Split Vertical",
                    subtitle: "Ctrl+Shift+E",
                    action: PaletteAction::SplitVertical,
                },
                PaletteItem {
                    title: "Pane: Focus Next",
                    subtitle: "Ctrl+Shift+]",
                    action: PaletteAction::NextPane,
                },
                PaletteItem {
                    title: "Pane: Close Current",
                    subtitle: "Ctrl+Shift+W",
                    action: PaletteAction::ClosePane,
                },
                PaletteItem {
                    title: "CIRCUS: Toggle Shitshow Mode (Auto-Cycle Wild Shaders)",
                    subtitle: "Or type 'shitshow' in any shell prompt",
                    action: PaletteAction::ToggleShitshow,
                },
                PaletteItem {
                    title: "Shader: Fireworks",
                    subtitle: "Bursting neon fireworks & cursor sparks",
                    action: PaletteAction::SetShader(ShaderPreset::Fireworks),
                },
                PaletteItem {
                    title: "Shader: Liquid Gold",
                    subtitle: "Molten metallic gold sheen & cursor embers",
                    action: PaletteAction::SetShader(ShaderPreset::LiquidGold),
                },
                PaletteItem {
                    title: "Shader: Blacklight",
                    subtitle: "UV blacklight with fluorescent cyan/violet pop",
                    action: PaletteAction::SetShader(ShaderPreset::Blacklight),
                },
                PaletteItem {
                    title: "Shader: Circus",
                    subtitle: "Spinning big-top rays, falling confetti & rainbow cursor",
                    action: PaletteAction::SetShader(ShaderPreset::Circus),
                },
                PaletteItem {
                    title: "Shader: Honeycomb",
                    subtitle: "Hivemind hex grid: amber cells light up, honey shimmer, cursor glow",
                    action: PaletteAction::SetShader(ShaderPreset::Honeycomb),
                },
                PaletteItem {
                    title: "Theme: Hivemind",
                    subtitle: "Honey gold on warm black",
                    action: PaletteAction::SetTheme("Hivemind"),
                },
                PaletteItem {
                    title: "Shader: Chroma Split",
                    subtitle: "Red/cyan RGB split like a misaligned retro CRT (3D-glasses look)",
                    action: PaletteAction::SetShader(ShaderPreset::ChromaSplit),
                },
                PaletteItem {
                    title: "Arcade: Toggle Combo & WPM Meter",
                    subtitle: "Live typing speed & combo counter in HUD",
                    action: PaletteAction::ToggleArcadeMode,
                },
                PaletteItem {
                    title: "Effect: Toggle Command-Triggered FX (mkdir, rm, git, cd)",
                    subtitle: "GPU shader bursts on shell commands",
                    action: PaletteAction::ToggleCommandFx,
                },
                PaletteItem {
                    title: "Effect: Toggle Screen Shake on Command Error",
                    subtitle: "Micro-shake on non-zero exit code",
                    action: PaletteAction::ToggleErrorShake,
                },
                PaletteItem {
                    title: "Effect: Trigger Idle Kaleidoscope Screensaver",
                    subtitle: "Wakes on any key or mouse move",
                    action: PaletteAction::TriggerScreensaver,
                },
                PaletteItem {
                    title: "Toggle Physics Cursor Trail",
                    subtitle: "Spring-damped velocity cursor",
                    action: PaletteAction::TogglePhysicsCursor,
                },
                PaletteItem {
                    title: "Toggle Command Block Gutter",
                    subtitle: "OSC 133 status bars",
                    action: PaletteAction::ToggleCommandBlocks,
                },
                PaletteItem {
                    title: "Clipboard: Copy",
                    subtitle: "Ctrl+Shift+C",
                    action: PaletteAction::CopySelection,
                },
                PaletteItem {
                    title: "Clipboard: Paste",
                    subtitle: "Ctrl+Shift+V",
                    action: PaletteAction::PasteClipboard,
                },
                PaletteItem {
                    title: "Config: Reload",
                    subtitle: "~/.config/steezy/config.toml",
                    action: PaletteAction::ReloadConfig,
                },
            ],
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.query.clear();
            self.selected = 0;
        }
    }

    pub fn filtered(&self) -> Vec<&PaletteItem> {
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return self.items.iter().collect();
        }
        let mut scored: Vec<(usize, &PaletteItem)> = self
            .items
            .iter()
            .filter_map(|item| fuzzy_score(&q, item.title).map(|s| (s, item)))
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
