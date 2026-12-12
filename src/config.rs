use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Built-in shader presets for the post-processing pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShaderPreset {
    #[default]
    Clean,
    Crt,
    NeonBloom,
    CyberPulse,
    AcidTrip,
    Hyperspace,
    MatrixRain,
    SynthwaveGrid,
    Vortex,
    CyberGlitch,
    Aurora,
    Thermal,
    Fireworks,
    LiquidGold,
    Blacklight,
    Circus,
    ChromaSplit,
    #[serde(alias = "hivemind")]
    Honeycomb,
    Prism,
    Starliner,
    Screensaver,
    Custom,
}

#[allow(dead_code)]
impl ShaderPreset {
    pub const ALL: [ShaderPreset; 20] = [
        ShaderPreset::Clean,
        ShaderPreset::Crt,
        ShaderPreset::NeonBloom,
        ShaderPreset::CyberPulse,
        ShaderPreset::AcidTrip,
        ShaderPreset::Hyperspace,
        ShaderPreset::MatrixRain,
        ShaderPreset::SynthwaveGrid,
        ShaderPreset::Vortex,
        ShaderPreset::CyberGlitch,
        ShaderPreset::Aurora,
        ShaderPreset::Thermal,
        ShaderPreset::Fireworks,
        ShaderPreset::LiquidGold,
        ShaderPreset::Blacklight,
        ShaderPreset::Circus,
        ShaderPreset::ChromaSplit,
        ShaderPreset::Honeycomb,
        ShaderPreset::Prism,
        ShaderPreset::Starliner,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShaderPreset::Clean => "Clean",
            ShaderPreset::Crt => "CRT Phosphor",
            ShaderPreset::NeonBloom => "Neon Bloom",
            ShaderPreset::CyberPulse => "Cyber Pulse",
            ShaderPreset::AcidTrip => "Acid Trip",
            ShaderPreset::Hyperspace => "Hyperspace",
            ShaderPreset::MatrixRain => "Matrix Rain",
            ShaderPreset::SynthwaveGrid => "Synthwave Grid",
            ShaderPreset::Vortex => "Vortex",
            ShaderPreset::CyberGlitch => "Cyber Glitch",
            ShaderPreset::Aurora => "Aurora",
            ShaderPreset::Thermal => "Thermal",
            ShaderPreset::Fireworks => "Fireworks",
            ShaderPreset::LiquidGold => "Liquid Gold",
            ShaderPreset::Blacklight => "Blacklight",
            ShaderPreset::Circus => "Circus",
            ShaderPreset::ChromaSplit => "Chroma Split",
            ShaderPreset::Honeycomb => "Hivemind",
            ShaderPreset::Prism => "Prism",
            ShaderPreset::Starliner => "Starliner",
            ShaderPreset::Screensaver => "Kaleidoscope",
            ShaderPreset::Custom => "Custom WGSL",
        }
    }

    pub fn next(self) -> Self {
        match self {
            ShaderPreset::Clean => ShaderPreset::Crt,
            ShaderPreset::Crt => ShaderPreset::NeonBloom,
            ShaderPreset::NeonBloom => ShaderPreset::CyberPulse,
            ShaderPreset::CyberPulse => ShaderPreset::AcidTrip,
            ShaderPreset::AcidTrip => ShaderPreset::Hyperspace,
            ShaderPreset::Hyperspace => ShaderPreset::MatrixRain,
            ShaderPreset::MatrixRain => ShaderPreset::SynthwaveGrid,
            ShaderPreset::SynthwaveGrid => ShaderPreset::Vortex,
            ShaderPreset::Vortex => ShaderPreset::CyberGlitch,
            ShaderPreset::CyberGlitch => ShaderPreset::Aurora,
            ShaderPreset::Aurora => ShaderPreset::Thermal,
            ShaderPreset::Thermal => ShaderPreset::Fireworks,
            ShaderPreset::Fireworks => ShaderPreset::LiquidGold,
            ShaderPreset::LiquidGold => ShaderPreset::Blacklight,
            ShaderPreset::Blacklight => ShaderPreset::Circus,
            ShaderPreset::Circus => ShaderPreset::ChromaSplit,
            ShaderPreset::ChromaSplit => ShaderPreset::Honeycomb,
            ShaderPreset::Honeycomb => ShaderPreset::Prism,
            ShaderPreset::Prism => ShaderPreset::Starliner,
            ShaderPreset::Starliner => ShaderPreset::Clean,
            ShaderPreset::Screensaver => ShaderPreset::Clean,
            ShaderPreset::Custom => ShaderPreset::Clean,
        }
    }
}

/// RGBA color in 0.0..=1.0 linear/sRGB space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[allow(dead_code)]
impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// Convert sRGB color channels to linear space for sRGB `wgpu` render targets.
    pub fn to_linear_array(self) -> [f32; 4] {
        [
            srgb_to_linear(self.r),
            srgb_to_linear(self.g),
            srgb_to_linear(self.b),
            self.a,
        ]
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub background: Rgba,
    pub foreground: Rgba,
    pub cursor: Rgba,
    pub selection: Rgba,
    pub accent: Rgba,
    pub border_active: Rgba,
    pub border_inactive: Rgba,
    pub block_running: Rgba,
    pub block_success: Rgba,
    pub block_error: Rgba,
    pub ansi: [Rgba; 16],
}

impl Theme {
    pub fn steezy_dark() -> Self {
        Self {
            name: "Steezy Dark".into(),
            background: Rgba::from_u8(13, 15, 22, 245),
            foreground: Rgba::from_u8(228, 232, 245, 255),
            cursor: Rgba::from_u8(125, 249, 255, 255),
            selection: Rgba::from_u8(68, 84, 130, 140),
            accent: Rgba::from_u8(125, 249, 255, 255),
            border_active: Rgba::from_u8(125, 249, 255, 210),
            border_inactive: Rgba::from_u8(42, 47, 65, 180),
            block_running: Rgba::from_u8(125, 249, 255, 220),
            block_success: Rgba::from_u8(80, 250, 155, 200),
            block_error: Rgba::from_u8(255, 85, 115, 230),
            ansi: [
                Rgba::from_u8(24, 27, 38, 255),
                Rgba::from_u8(255, 85, 115, 255),
                Rgba::from_u8(80, 250, 155, 255),
                Rgba::from_u8(255, 209, 102, 255),
                Rgba::from_u8(110, 168, 255, 255),
                Rgba::from_u8(210, 130, 255, 255),
                Rgba::from_u8(125, 249, 255, 255),
                Rgba::from_u8(210, 216, 232, 255),
                Rgba::from_u8(86, 95, 125, 255),
                Rgba::from_u8(255, 120, 145, 255),
                Rgba::from_u8(130, 255, 185, 255),
                Rgba::from_u8(255, 224, 140, 255),
                Rgba::from_u8(150, 195, 255, 255),
                Rgba::from_u8(228, 165, 255, 255),
                Rgba::from_u8(165, 252, 255, 255),
                Rgba::from_u8(245, 248, 255, 255),
            ],
        }
    }

    pub fn tokyo_night() -> Self {
        Self {
            name: "Tokyo Night".into(),
            background: Rgba::from_u8(26, 27, 38, 248),
            foreground: Rgba::from_u8(192, 202, 245, 255),
            cursor: Rgba::from_u8(122, 162, 247, 255),
            selection: Rgba::from_u8(51, 70, 124, 150),
            accent: Rgba::from_u8(187, 154, 247, 255),
            border_active: Rgba::from_u8(122, 162, 247, 210),
            border_inactive: Rgba::from_u8(41, 46, 66, 180),
            block_running: Rgba::from_u8(122, 162, 247, 220),
            block_success: Rgba::from_u8(158, 206, 106, 210),
            block_error: Rgba::from_u8(247, 118, 142, 230),
            ansi: [
                Rgba::from_u8(21, 22, 30, 255),
                Rgba::from_u8(247, 118, 142, 255),
                Rgba::from_u8(158, 206, 106, 255),
                Rgba::from_u8(224, 175, 104, 255),
                Rgba::from_u8(122, 162, 247, 255),
                Rgba::from_u8(187, 154, 247, 255),
                Rgba::from_u8(125, 207, 255, 255),
                Rgba::from_u8(169, 177, 214, 255),
                Rgba::from_u8(65, 72, 104, 255),
                Rgba::from_u8(247, 118, 142, 255),
                Rgba::from_u8(158, 206, 106, 255),
                Rgba::from_u8(224, 175, 104, 255),
                Rgba::from_u8(122, 162, 247, 255),
                Rgba::from_u8(187, 154, 247, 255),
                Rgba::from_u8(125, 207, 255, 255),
                Rgba::from_u8(192, 202, 245, 255),
            ],
        }
    }

    pub fn catppuccin_mocha() -> Self {
        Self {
            name: "Catppuccin Mocha".into(),
            background: Rgba::from_u8(30, 30, 46, 248),
            foreground: Rgba::from_u8(205, 214, 244, 255),
            cursor: Rgba::from_u8(245, 224, 220, 255),
            selection: Rgba::from_u8(88, 91, 112, 150),
            accent: Rgba::from_u8(203, 166, 247, 255),
            border_active: Rgba::from_u8(203, 166, 247, 210),
            border_inactive: Rgba::from_u8(69, 71, 90, 180),
            block_running: Rgba::from_u8(137, 180, 250, 220),
            block_success: Rgba::from_u8(166, 227, 161, 210),
            block_error: Rgba::from_u8(243, 139, 168, 230),
            ansi: [
                Rgba::from_u8(69, 71, 90, 255),
                Rgba::from_u8(243, 139, 168, 255),
                Rgba::from_u8(166, 227, 161, 255),
                Rgba::from_u8(249, 226, 175, 255),
                Rgba::from_u8(137, 180, 250, 255),
                Rgba::from_u8(245, 194, 231, 255),
                Rgba::from_u8(148, 226, 213, 255),
                Rgba::from_u8(186, 194, 222, 255),
                Rgba::from_u8(88, 91, 112, 255),
                Rgba::from_u8(243, 139, 168, 255),
                Rgba::from_u8(166, 227, 161, 255),
                Rgba::from_u8(249, 226, 175, 255),
                Rgba::from_u8(137, 180, 250, 255),
                Rgba::from_u8(245, 194, 231, 255),
                Rgba::from_u8(148, 226, 213, 255),
                Rgba::from_u8(166, 173, 200, 255),
            ],
        }
    }

    pub fn gruvbox_dark() -> Self {
        Self {
            name: "Gruvbox Dark".into(),
            background: Rgba::from_u8(40, 40, 40, 248),
            foreground: Rgba::from_u8(235, 219, 178, 255),
            cursor: Rgba::from_u8(254, 128, 25, 255),
            selection: Rgba::from_u8(80, 73, 69, 160),
            accent: Rgba::from_u8(254, 128, 25, 255),
            border_active: Rgba::from_u8(254, 128, 25, 210),
            border_inactive: Rgba::from_u8(60, 56, 54, 180),
            block_running: Rgba::from_u8(131, 165, 152, 220),
            block_success: Rgba::from_u8(184, 187, 38, 210),
            block_error: Rgba::from_u8(251, 73, 52, 230),
            ansi: [
                Rgba::from_u8(40, 40, 40, 255),
                Rgba::from_u8(204, 36, 29, 255),
                Rgba::from_u8(152, 151, 26, 255),
                Rgba::from_u8(215, 153, 33, 255),
                Rgba::from_u8(69, 133, 136, 255),
                Rgba::from_u8(177, 98, 134, 255),
                Rgba::from_u8(104, 157, 106, 255),
                Rgba::from_u8(168, 153, 132, 255),
                Rgba::from_u8(146, 131, 116, 255),
                Rgba::from_u8(251, 73, 52, 255),
                Rgba::from_u8(184, 187, 38, 255),
                Rgba::from_u8(250, 189, 47, 255),
                Rgba::from_u8(131, 165, 152, 255),
                Rgba::from_u8(211, 134, 155, 255),
                Rgba::from_u8(142, 192, 124, 255),
                Rgba::from_u8(235, 219, 178, 255),
            ],
        }
    }

    pub fn steezy_vice() -> Self {
        Self {
            name: "Steezy Vice".into(),
            background: Rgba::from_u8(14, 13, 22, 246),
            foreground: Rgba::from_u8(232, 234, 246, 255),
            cursor: Rgba::from_u8(92, 238, 255, 255),
            selection: Rgba::from_u8(92, 72, 130, 135),
            accent: Rgba::from_u8(92, 238, 255, 255),
            border_active: Rgba::from_u8(92, 238, 255, 200),
            border_inactive: Rgba::from_u8(46, 42, 64, 175),
            block_running: Rgba::from_u8(92, 238, 255, 220),
            block_success: Rgba::from_u8(80, 245, 165, 205),
            block_error: Rgba::from_u8(255, 77, 157, 230),
            ansi: [
                Rgba::from_u8(22, 21, 34, 255),
                Rgba::from_u8(255, 77, 157, 255),
                Rgba::from_u8(80, 245, 165, 255),
                Rgba::from_u8(255, 209, 102, 255),
                Rgba::from_u8(110, 168, 255, 255),
                Rgba::from_u8(195, 145, 250, 255),
                Rgba::from_u8(92, 238, 255, 255),
                Rgba::from_u8(220, 224, 240, 255),
                Rgba::from_u8(92, 96, 124, 255),
                Rgba::from_u8(255, 120, 180, 255),
                Rgba::from_u8(130, 250, 195, 255),
                Rgba::from_u8(255, 224, 140, 255),
                Rgba::from_u8(150, 195, 255, 255),
                Rgba::from_u8(218, 175, 255, 255),
                Rgba::from_u8(150, 245, 255, 255),
                Rgba::from_u8(245, 248, 255, 255),
            ],
        }
    }

    /// Hive's own TUI look: dark slate, white text, honey accents, green for done.
    pub fn hivemind() -> Self {
        Self {
            name: "Hivemind".into(),
            background: Rgba::from_u8(26, 27, 38, 246),
            foreground: Rgba::from_u8(230, 231, 238, 255),
            cursor: Rgba::from_u8(245, 184, 50, 255),
            selection: Rgba::from_u8(58, 58, 78, 170),
            accent: Rgba::from_u8(245, 184, 50, 255),
            border_active: Rgba::from_u8(122, 150, 235, 220),
            border_inactive: Rgba::from_u8(52, 52, 70, 200),
            block_running: Rgba::from_u8(245, 184, 50, 220),
            block_success: Rgba::from_u8(110, 200, 140, 210),
            block_error: Rgba::from_u8(240, 100, 120, 230),
            ansi: [
                Rgba::from_u8(42, 42, 58, 255),
                Rgba::from_u8(240, 100, 120, 255),
                Rgba::from_u8(110, 200, 140, 255),
                Rgba::from_u8(245, 184, 50, 255),
                Rgba::from_u8(122, 150, 235, 255),
                Rgba::from_u8(200, 140, 230, 255),
                Rgba::from_u8(110, 205, 220, 255),
                Rgba::from_u8(200, 202, 212, 255),
                Rgba::from_u8(140, 142, 158, 255),
                Rgba::from_u8(250, 130, 145, 255),
                Rgba::from_u8(140, 222, 165, 255),
                Rgba::from_u8(250, 205, 100, 255),
                Rgba::from_u8(150, 175, 245, 255),
                Rgba::from_u8(220, 170, 245, 255),
                Rgba::from_u8(145, 225, 235, 255),
                Rgba::from_u8(245, 246, 250, 255),
            ],
        }
    }

    /// The Prism shader's theme: the STEEZY logo's cyan, periwinkle,
    /// violet and pink on deep indigo.
    pub fn prism() -> Self {
        Self {
            name: "Prism".into(),
            background: Rgba::from_u8(20, 19, 34, 246),
            foreground: Rgba::from_u8(232, 232, 245, 255),
            cursor: Rgba::from_u8(92, 238, 255, 255),
            selection: Rgba::from_u8(70, 60, 110, 170),
            accent: Rgba::from_u8(92, 238, 255, 255),
            border_active: Rgba::from_u8(195, 145, 250, 220),
            border_inactive: Rgba::from_u8(55, 50, 85, 200),
            block_running: Rgba::from_u8(160, 180, 255, 220),
            block_success: Rgba::from_u8(92, 238, 255, 210),
            block_error: Rgba::from_u8(255, 77, 157, 230),
            ansi: [
                Rgba::from_u8(40, 38, 62, 255),
                Rgba::from_u8(255, 77, 157, 255),
                Rgba::from_u8(110, 235, 190, 255),
                Rgba::from_u8(255, 200, 120, 255),
                Rgba::from_u8(120, 160, 255, 255),
                Rgba::from_u8(195, 145, 250, 255),
                Rgba::from_u8(92, 238, 255, 255),
                Rgba::from_u8(205, 205, 225, 255),
                Rgba::from_u8(130, 128, 165, 255),
                Rgba::from_u8(255, 120, 185, 255),
                Rgba::from_u8(150, 245, 210, 255),
                Rgba::from_u8(255, 220, 160, 255),
                Rgba::from_u8(160, 190, 255, 255),
                Rgba::from_u8(220, 180, 255, 255),
                Rgba::from_u8(150, 245, 255, 255),
                Rgba::from_u8(248, 248, 255, 255),
            ],
        }
    }

    /// The Starliner shader's theme: silver and graphite, quiet and sleek.
    pub fn starliner() -> Self {
        Self {
            name: "Starliner".into(),
            background: Rgba::from_u8(13, 14, 18, 246),
            foreground: Rgba::from_u8(218, 222, 230, 255),
            cursor: Rgba::from_u8(235, 240, 248, 255),
            selection: Rgba::from_u8(60, 66, 80, 170),
            accent: Rgba::from_u8(196, 206, 222, 255),
            border_active: Rgba::from_u8(150, 160, 178, 220),
            border_inactive: Rgba::from_u8(44, 47, 56, 200),
            block_running: Rgba::from_u8(158, 190, 240, 220),
            block_success: Rgba::from_u8(150, 205, 195, 210),
            block_error: Rgba::from_u8(225, 115, 125, 230),
            ansi: [
                Rgba::from_u8(34, 36, 44, 255),
                Rgba::from_u8(225, 115, 125, 255),
                Rgba::from_u8(150, 205, 175, 255),
                Rgba::from_u8(230, 200, 150, 255),
                Rgba::from_u8(140, 170, 230, 255),
                Rgba::from_u8(185, 165, 225, 255),
                Rgba::from_u8(140, 200, 220, 255),
                Rgba::from_u8(196, 200, 210, 255),
                Rgba::from_u8(105, 110, 125, 255),
                Rgba::from_u8(240, 145, 155, 255),
                Rgba::from_u8(175, 225, 200, 255),
                Rgba::from_u8(245, 220, 180, 255),
                Rgba::from_u8(170, 195, 245, 255),
                Rgba::from_u8(210, 195, 240, 255),
                Rgba::from_u8(175, 220, 235, 255),
                Rgba::from_u8(245, 247, 252, 255),
            ],
        }
    }

    /// Where Omarchy keeps the current theme's palette.
    pub fn omarchy_colors_path() -> Option<PathBuf> {
        dirs::state_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join(".local").join("state")))
            .map(|d| d.join("omarchy").join("current").join("theme").join("colors.toml"))
    }

    /// Matches the current Omarchy theme, read from its `colors.toml`.
    /// Falls back to Steezy Dark when there is no Omarchy theme.
    pub fn omarchy() -> Self {
        Self::omarchy_colors_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|raw| Self::from_omarchy_colors(&raw))
            .unwrap_or_else(Self::steezy_dark)
    }

    /// Builds a theme from an Omarchy `colors.toml` (Omarchy v4 format).
    pub fn from_omarchy_colors(raw: &str) -> Option<Self> {
        let table: toml::Table = toml::from_str(raw).ok()?;
        let hex = |key: &str| -> Option<Rgba> {
            let s = table.get(key)?.as_str()?.trim().trim_start_matches('#');
            if s.len() < 6 || !s.is_ascii() {
                return None;
            }
            let n = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
            Some(Rgba::from_u8(n(0)?, n(2)?, n(4)?, 255))
        };
        let pick = |keys: &[&str], fallback: Rgba| {
            keys.iter().find_map(|k| hex(k)).unwrap_or(fallback)
        };
        let alpha = |c: Rgba, a: u8| Rgba { a: a as f32 / 255.0, ..c };
        let background = hex("background")?;
        let foreground = hex("foreground")?;
        let accent = pick(&["accent", "blue"], foreground);
        let muted = pick(&["muted", "dark_foreground"], foreground);
        let red = pick(&["red"], accent);
        let green = pick(&["green"], accent);
        let yellow = pick(&["yellow"], accent);
        let blue = pick(&["blue"], accent);
        let magenta = pick(&["magenta"], accent);
        let cyan = pick(&["cyan"], accent);
        Some(Self {
            name: "Omarchy".into(),
            background: alpha(background, 246),
            foreground,
            cursor: pick(&["cursor", "accent"], accent),
            selection: alpha(pick(&["selection", "lighter_background"], muted), 160),
            accent,
            border_active: alpha(accent, 200),
            border_inactive: alpha(muted, 175),
            block_running: alpha(accent, 220),
            block_success: alpha(green, 210),
            block_error: alpha(red, 230),
            ansi: [
                pick(&["lighter_background", "dark_background"], background),
                red,
                green,
                yellow,
                blue,
                magenta,
                cyan,
                foreground,
                muted,
                pick(&["bright_red"], red),
                pick(&["bright_green"], green),
                pick(&["bright_yellow"], yellow),
                pick(&["bright_blue"], blue),
                pick(&["bright_magenta"], magenta),
                pick(&["bright_cyan"], cyan),
                pick(&["bright_foreground", "light_foreground"], foreground),
            ],
        })
    }

    pub fn by_name(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "omarchy" | "system" => Self::omarchy(),
            "hivemind" | "hive" | "honey" => Self::hivemind(),
            "prism" => Self::prism(),
            "starliner" => Self::starliner(),
            "steezy vice" | "steezy_vice" | "vice" => Self::steezy_vice(),
            "tokyo night" | "tokyo_night" | "tokyonight" => Self::tokyo_night(),
            "catppuccin mocha" | "catppuccin_mocha" | "catppuccin" => Self::catppuccin_mocha(),
            "gruvbox dark" | "gruvbox_dark" | "gruvbox" => Self::gruvbox_dark(),
            _ => Self::steezy_dark(),
        }
    }
}

static SAVED: std::sync::Mutex<Option<toml::Table>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub font_family: String,
    pub font_size: f32,
    pub line_height: f32,
    pub padding_px: f32,
    pub theme: String,
    pub shader: ShaderPreset,
    pub physics_cursor: bool,
    pub command_blocks: bool,
    pub arcade_mode: bool,
    pub error_shake: bool,
    pub command_fx: bool,
    pub screensaver_secs: f32,
    pub scrollback_lines: usize,
    pub shell: Option<String>,
    /// Start with Hivemind on: terminals run in Hive's daemon.
    pub hivemind: bool,
    /// Hivemind sidebar lists agents under their spaces (Hive's tree view).
    pub hive_sidebar_tree: bool,
    /// Theme picked inside Hivemind; used instead of the Hivemind theme
    /// whenever Hivemind opens.
    pub hivemind_theme: Option<String>,
    /// The sidebar's hotkey list is folded away.
    pub hotkeys_collapsed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            font_family: "monospace".into(),
            font_size: 14.0,
            line_height: 1.25,
            padding_px: 12.0,
            theme: "Steezy Vice".into(),
            shader: ShaderPreset::CyberPulse,
            physics_cursor: true,
            command_blocks: true,
            arcade_mode: true,
            error_shake: true,
            command_fx: true,
            screensaver_secs: 1800.0,
            scrollback_lines: 10_000,
            shell: None,
            hivemind: false,
            hive_sidebar_tree: false,
            hivemind_theme: None,
            hotkeys_collapsed: false,
        }
    }
}

impl Config {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("steezy").join("config.toml"))
    }

    /// Load config from `~/.config/steezy/config.toml`, falling back to defaults if absent or invalid.
    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let cfg: Self = match std::fs::read_to_string(&path) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_else(|e| {
                log::warn!("Invalid config at {:?}: {e}; using defaults", path);
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        cfg.remember_saved();
        cfg
    }

    fn as_table(&self) -> Option<toml::Table> {
        toml::Table::try_from(self).ok()
    }

    /// What this window last loaded or saved, so a save writes only what
    /// this window changed and leaves other windows' changes alone.
    fn remember_saved(&self) {
        *SAVED.lock().unwrap_or_else(|e| e.into_inner()) = self.as_table();
    }

    /// Persist current config (theme, shader, font size, toggles) to `~/.config/steezy/config.toml`.
    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Some(mine) = self.as_table() else { return };
        // Start from the file as it is now (another window may have saved),
        // then apply only the settings this window changed.
        let mut out: toml::Table = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| toml::from_str(&raw).ok())
            .unwrap_or_else(|| mine.clone());
        let mut saved = SAVED.lock().unwrap_or_else(|e| e.into_inner());
        for (k, v) in &mine {
            if saved.as_ref().and_then(|t| t.get(k)) != Some(v) {
                out.insert(k.clone(), v.clone());
            }
        }
        // Settings this window cleared (None) are gone from `mine`.
        if let Some(t) = saved.as_ref() {
            for k in t.keys() {
                if !mine.contains_key(k) {
                    out.remove(k);
                }
            }
        }
        *saved = Some(mine);
        if let Ok(serialized) = toml::to_string_pretty(&out) {
            if let Err(e) = std::fs::write(&path, serialized) {
                log::warn!("Failed to save config to {:?}: {e}", path);
            }
        }
    }

    /// The theme Hivemind opens with: the one you picked in it, else Hivemind's.
    pub fn hive_theme(&self) -> Theme {
        self.hivemind_theme.as_deref().map_or_else(Theme::hivemind, Theme::by_name)
    }

    pub fn active_theme(&self) -> Theme {
        Theme::by_name(&self.theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_preset_cycles_cleanly() {
        let mut s = ShaderPreset::Clean;
        for expected in [
            ShaderPreset::Crt,
            ShaderPreset::NeonBloom,
            ShaderPreset::CyberPulse,
            ShaderPreset::AcidTrip,
            ShaderPreset::Hyperspace,
            ShaderPreset::MatrixRain,
            ShaderPreset::SynthwaveGrid,
            ShaderPreset::Vortex,
            ShaderPreset::CyberGlitch,
            ShaderPreset::Aurora,
            ShaderPreset::Thermal,
            ShaderPreset::Fireworks,
            ShaderPreset::LiquidGold,
            ShaderPreset::Blacklight,
            ShaderPreset::Circus,
            ShaderPreset::ChromaSplit,
            ShaderPreset::Honeycomb,
            ShaderPreset::Prism,
            ShaderPreset::Starliner,
            ShaderPreset::Clean,
        ] {
            s = s.next();
            assert_eq!(s, expected);
        }
    }

    #[test]
    fn theme_lookup_resolves_all_builtins() {
        assert_eq!(Theme::by_name("tokyo_night").name, "Tokyo Night");
        assert_eq!(Theme::by_name("catppuccin").name, "Catppuccin Mocha");
        assert_eq!(Theme::by_name("gruvbox").name, "Gruvbox Dark");
        assert_eq!(Theme::by_name("unknown").name, "Steezy Dark");
        assert_eq!(Theme::by_name("hivemind").name, "Hivemind");
        let om = Theme::from_omarchy_colors(
            "mode = \"dark\"\naccent = \"#7aa2f7\"\nmuted = \"#414868\"\nbackground = \"#1a1b26\"\nforeground = \"#a9b1d6\"\nred = \"#f7768e\"\n",
        )
        .expect("parses omarchy colors");
        assert_eq!(om.name, "Omarchy");
        assert_eq!(om.accent, Rgba::from_u8(0x7a, 0xa2, 0xf7, 255));
        assert_eq!(om.ansi[1], Rgba::from_u8(0xf7, 0x76, 0x8e, 255));
        assert!(Theme::from_omarchy_colors("nope = 1").is_none());
    }

    #[test]
    fn toml_partial_config_uses_defaults() {
        let cfg: Config = toml::from_str(
            r#"
            font_size = 16.0
            shader = "crt"
            "#,
        )
        .unwrap();
        assert_eq!(cfg.font_size, 16.0);
        assert_eq!(cfg.shader, ShaderPreset::Crt);
        assert!(cfg.physics_cursor);
        assert!(cfg.command_blocks);
    }
}
