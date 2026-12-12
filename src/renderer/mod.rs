use crate::blocks::BlockStatus;
use crate::browser::SteezyBrowser;
use crate::config::{Config, Rgba, ShaderPreset, Theme};
use crate::editor::{highlight_line, EditorMode, SteezyEditor};
use crate::hivemind::{AgentRow, AgentStatus, HivemindAgentEntry, Shown, SpaceRow, Tone};
use crate::kitty_gfx::KittyImageStore;
use crate::media::VIDEO_IMAGE_ID;
use crate::palette::CommandPalette;
use crate::pane::{PaneId, Rect};
use crate::search::SearchOverlay;
use crate::smart_install::SmartInstallOverlay;
use crate::terminal::{PaneSnapshot, ProgressState};

pub const TAB_BAR_H: f32 = 30.0;
pub const HEADER_H: f32 = 142.0;
/// Hivemind sidebar width: 250px at a 12.5px font, scaled with the font size.
static SIDEBAR_W_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x437A_0000); // 250.0

pub fn hivemind_sidebar_w() -> f32 {
    f32::from_bits(SIDEBAR_W_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

fn set_sidebar_scale(font_size: f32) {
    let w = (250.0 * (font_size / 12.5).max(0.8)).round();
    SIDEBAR_W_BITS.store(w.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub struct HivemindView<'a> {
    /// Set when hived can't be reached.
    pub error: Option<&'a str>,
    pub spaces: &'a [SpaceRow],
    pub agents: &'a [AgentRow],
    /// Local (non-persistent) panes, detected from their screens.
    pub local: &'a [HivemindAgentEntry],
    /// Focused session, for the status line: `#7 claude · steezy · main · working`.
    pub status_line: &'a str,
    /// Hive's tree view: agents under their spaces, no AGENTS list.
    pub tree: bool,
    /// First SPACES / AGENTS row shown (each list shows at most five).
    pub space_scroll: usize,
    pub agent_scroll: usize,
}

/// Rows the SPACES and AGENTS lists show before they scroll.
pub const HIVE_LIST_ROWS: usize = 5;

/// What a click in the Hivemind sidebar hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarHit {
    Space(u64),
    Session(u64),
    New,
    Menu,
    /// The HOTKEYS header: folds the list.
    Hotkeys,
}

/// The "welcome to the hivemind" splash shown when Hivemind opens.
pub struct SplashView<'a> {
    /// Seconds since it appeared.
    pub t: f32,
    /// Fade, 0..=1.
    pub alpha: f32,
    /// e.g. `◐ 3 working · ◆ 1 needs you · 18 agents in 7 spaces`
    pub stats: &'a str,
    /// e.g. `hived 0.6.2`, or why it isn't reachable.
    pub daemon: &'a str,
}

const SPLASH_ART: [&str; 6] = [
    "██╗  ██╗██╗██╗   ██╗███████╗███╗   ███╗██╗███╗   ██╗██████╗ ",
    "██║  ██║██║██║   ██║██╔════╝████╗ ████║██║████╗  ██║██╔══██╗",
    "███████║██║██║   ██║█████╗  ██╔████╔██║██║██╔██╗ ██║██║  ██║",
    "██╔══██║██║╚██╗ ██╔╝██╔══╝  ██║╚██╔╝██║██║██║╚██╗██║██║  ██║",
    "██║  ██║██║ ╚████╔╝ ███████╗██║ ╚═╝ ██║██║██║ ╚████║██████╔╝",
    "╚═╝  ╚═╝╚═╝  ╚═══╝  ╚══════╝╚═╝     ╚═╝╚═╝╚═╝  ╚═══╝╚═════╝ ",
];

const SPLASH_COMB: [&str; 4] = [
    " /  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\",
    " \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/",
    " /  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\",
    " \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/  \\__/",
];

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

fn splash_hash(x: f32) -> f32 {
    (x.sin() * 43758.547).fract().abs()
}

/// A right-click menu at `(x, y)`.
pub struct MenuView<'a> {
    pub x: f32,
    pub y: f32,
    pub items: &'a [&'a str],
}

pub struct TabBarItem<'a> {
    pub title: &'a str,
    pub active: bool,
    pub status: BlockStatus,
    pub has_activity: bool,
}

pub struct OverviewCard<'a> {
    pub tab_idx: usize,
    pub title: &'a str,
    pub active: bool,
    pub status: BlockStatus,
    pub preview_lines: Vec<String>,
}
use alacritty_terminal::vte::ansi::CursorShape;
use bytemuck::{Pod, Zeroable};
use glyphon::{
    fontdb, Attrs, Buffer, Cache, Color as GlyphonColor, Family, FontSystem, Metrics, Resolution,
    Shaping, Style, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight,
};
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ScreenUniform {
    resolution: [f32; 2],
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PostUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub dt: f32,
    pub cursor_pos: [f32; 2],
    pub cursor_vel: [f32; 2],
    pub keystroke_pulse: f32,
    pub error_pulse: f32,
    pub success_pulse: f32,
    pub fx_kind: f32,
    pub fx_pulse: f32,
    pub _pad: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct QuadVertex {
    pos: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct QuadInstance {
    rect: [f32; 4],
    color: [f32; 4],
}

/// Spring-damped physics cursor state for smooth 120fps motion + velocity trail.
#[derive(Debug, Clone)]
pub struct PhysicsCursor {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub initialized: bool,
}

impl Default for PhysicsCursor {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            initialized: false,
        }
    }
}

impl PhysicsCursor {
    pub fn step(&mut self, target_x: f32, target_y: f32, dt: f32, enabled: bool) -> bool {
        if !self.initialized || !enabled {
            self.x = target_x;
            self.y = target_y;
            self.vx = 0.0;
            self.vy = 0.0;
            self.initialized = true;
            return false;
        }
        let dt = dt.clamp(0.001, 0.05);
        let stiffness = 420.0;
        let damping = 32.0;
        let ax = (target_x - self.x) * stiffness - self.vx * damping;
        let ay = (target_y - self.y) * stiffness - self.vy * damping;
        self.vx += ax * dt;
        self.vy += ay * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;

        let dist = ((target_x - self.x).powi(2) + (target_y - self.y).powi(2)).sqrt();
        let speed = (self.vx.powi(2) + self.vy.powi(2)).sqrt();
        dist > 0.25 || speed > 1.0
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ImageUniform {
    rect: [f32; 4],
    resolution: [f32; 2],
    _pad: [f32; 2],
}

pub struct PaneRenderInput<'a> {
    pub _id: PaneId,
    pub rect: Rect,
    pub focused: bool,
    pub snapshot: &'a PaneSnapshot,
    pub block_status: BlockStatus,
    pub kitty_images: &'a KittyImageStore,
    pub progress: ProgressState,
    pub badge: Option<&'a str>,
    pub _title: &'a str,
}

pub struct CachedPaneText {
    hash: u64,
    bg_quads: Vec<QuadInstance>,
    buffers: Vec<(Buffer, f32, f32, Rect)>,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface_config: wgpu::SurfaceConfiguration,

    // Offscreen scene target for two-pass post-processing
    scene_texture: wgpu::Texture,
    scene_view: wgpu::TextureView,
    scene_sampler: wgpu::Sampler,

    // Quad pipeline
    quad_pipeline: wgpu::RenderPipeline,
    quad_vertex_buf: wgpu::Buffer,
    screen_uniform_buf: wgpu::Buffer,
    screen_bind_group: wgpu::BindGroup,

    // Kitty image pipeline
    image_pipeline: wgpu::RenderPipeline,
    image_bind_group_layout: wgpu::BindGroupLayout,
    image_textures: HashMap<u32, (u32, u32, wgpu::TextureView)>,

    // Post-process pipelines
    post_pipelines: HashMap<ShaderPreset, wgpu::RenderPipeline>,
    post_layout: wgpu::PipelineLayout,
    post_uniform_buf: wgpu::Buffer,
    post_bind_group_layout: wgpu::BindGroupLayout,
    post_bind_group: wgpu::BindGroup,

    // Text rendering (glyphon)
    font_system: FontSystem,
    swash_cache: SwashCache,
    _glyphon_cache: Cache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    overlay_atlas: TextAtlas,
    overlay_text_renderer: TextRenderer,
    /// Top layer for right-click menus, above every other overlay.
    menu_atlas: TextAtlas,
    menu_text_renderer: TextRenderer,
    pub last_menu_rects: Vec<Rect>,
    /// Mouse position, for hover highlights.
    pub last_cursor_px: (f32, f32),
    pub last_tab_close_rects: Vec<Rect>,

    // Cached cell metrics & hit rects
    pub cell_w: f32,
    pub cell_h: f32,
    cached_panes: HashMap<PaneId, CachedPaneText>,
    pub last_tab_rects: Vec<Rect>,
    pub last_new_tab_rect: Option<Rect>,
    pub last_overview_rects: Vec<(usize, Rect)>,
    pub last_hivemind_agent_rects: Vec<(usize, PaneId, Rect)>,
    pub last_hivemind_hits: Vec<(SidebarHit, Rect)>,
    /// Where the SPACES and AGENTS lists are, for the mouse wheel.
    pub hivemind_space_list: Option<Rect>,
    pub hivemind_agent_list: Option<Rect>,
    /// How far each list can scroll.
    pub hivemind_scroll_max: (usize, usize),
    pub last_browser_link_rects: Vec<(usize, Rect)>,
    primary_font_family: String,
    omarchy_faces: Vec<(fontdb::ID, String)>,
}

impl Renderer {
    pub fn new(window: Arc<Window>, config: &Config) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window.clone())
            .expect("create wgpu surface");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("no suitable GPU adapter found");

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("steezy-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .expect("create wgpu device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        let (scene_texture, scene_view) =
            create_scene_texture(&device, surface_config.width, surface_config.height, format);

        let scene_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        // Quad pipeline
        let quad_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("quad-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/quad.wgsl").into()),
        });

        let screen_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("screen-uniform"),
            contents: bytemuck::bytes_of(&ScreenUniform {
                resolution: [surface_config.width as f32, surface_config.height as f32],
                _pad: [0.0; 2],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let screen_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let screen_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen-bg"),
            layout: &screen_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen_uniform_buf.as_entire_binding(),
            }],
        });

        let quad_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("quad-layout"),
            bind_group_layouts: &[&screen_bgl],
            push_constant_ranges: &[],
        });

        let quad_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("quad-pipeline"),
            layout: Some(&quad_layout),
            vertex: wgpu::VertexState {
                module: &quad_shader,
                entry_point: Some("vs_main"),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<QuadVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        }],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<QuadInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &[
                            wgpu::VertexAttribute {
                                offset: 0,
                                shader_location: 1,
                                format: wgpu::VertexFormat::Float32x4,
                            },
                            wgpu::VertexAttribute {
                                offset: 16,
                                shader_location: 2,
                                format: wgpu::VertexFormat::Float32x4,
                            },
                        ],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &quad_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let quad_verts = [
            QuadVertex { pos: [0.0, 0.0] },
            QuadVertex { pos: [1.0, 0.0] },
            QuadVertex { pos: [0.0, 1.0] },
            QuadVertex { pos: [1.0, 0.0] },
            QuadVertex { pos: [1.0, 1.0] },
            QuadVertex { pos: [0.0, 1.0] },
        ];
        let quad_vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("quad-verts"),
            contents: bytemuck::cast_slice(&quad_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        // Kitty image pipeline
        let image_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("image-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/image.wgsl").into()),
        });
        let image_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("image-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let image_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("image-layout"),
            bind_group_layouts: &[&image_bind_group_layout],
            push_constant_ranges: &[],
        });
        let image_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("image-pipeline"),
            layout: Some(&image_layout),
            vertex: wgpu::VertexState {
                module: &image_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &image_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Post-process pipelines
        let post_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("post-uniform"),
            contents: bytemuck::bytes_of(&PostUniforms {
                resolution: [surface_config.width as f32, surface_config.height as f32],
                time: 0.0,
                dt: 0.016,
                cursor_pos: [0.5, 0.5],
                cursor_vel: [0.0, 0.0],
                keystroke_pulse: 0.0,
                error_pulse: 0.0,
                success_pulse: 0.0,
                fx_kind: 0.0,
                fx_pulse: 0.0,
                _pad: [0.0; 3],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let post_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("post-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        let post_bind_group = create_post_bind_group(
            &device,
            &post_bind_group_layout,
            &scene_view,
            &scene_sampler,
            &post_uniform_buf,
        );

        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post-layout"),
            bind_group_layouts: &[&post_bind_group_layout],
            push_constant_ranges: &[],
        });

        let mut post_pipelines = HashMap::new();
        for (preset, src) in [
            (ShaderPreset::Clean, include_str!("../shaders/post_clean.wgsl")),
            (ShaderPreset::Crt, include_str!("../shaders/post_crt.wgsl")),
            (ShaderPreset::NeonBloom, include_str!("../shaders/post_bloom.wgsl")),
            (ShaderPreset::CyberPulse, include_str!("../shaders/post_cyber.wgsl")),
            (ShaderPreset::AcidTrip, include_str!("../shaders/post_acid.wgsl")),
            (ShaderPreset::Hyperspace, include_str!("../shaders/post_hyperspace.wgsl")),
            (ShaderPreset::MatrixRain, include_str!("../shaders/post_matrix.wgsl")),
            (ShaderPreset::SynthwaveGrid, include_str!("../shaders/post_synthwave.wgsl")),
            (ShaderPreset::Vortex, include_str!("../shaders/post_vortex.wgsl")),
            (ShaderPreset::CyberGlitch, include_str!("../shaders/post_glitch.wgsl")),
            (ShaderPreset::Aurora, include_str!("../shaders/post_aurora.wgsl")),
            (ShaderPreset::Thermal, include_str!("../shaders/post_thermal.wgsl")),
            (ShaderPreset::Fireworks, include_str!("../shaders/post_fireworks.wgsl")),
            (ShaderPreset::LiquidGold, include_str!("../shaders/post_gold.wgsl")),
            (ShaderPreset::Blacklight, include_str!("../shaders/post_blacklight.wgsl")),
            (ShaderPreset::Circus, include_str!("../shaders/post_circus.wgsl")),
            (ShaderPreset::ChromaSplit, include_str!("../shaders/post_chroma.wgsl")),
            (ShaderPreset::Honeycomb, include_str!("../shaders/post_honeycomb.wgsl")),
            (ShaderPreset::Prism, include_str!("../shaders/post_prism.wgsl")),
            (ShaderPreset::Starliner, include_str!("../shaders/post_starliner.wgsl")),
            (ShaderPreset::Screensaver, include_str!("../shaders/post_screensaver.wgsl")),
        ] {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(preset.label()),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(preset.label()),
                layout: Some(&post_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
            post_pipelines.insert(preset, pipeline);
        }

        // Glyphon setup
        let mut font_system = FontSystem::new();
        let swash_cache = SwashCache::new();
        let glyphon_cache = Cache::new(&device);
        let mut viewport = Viewport::new(&device, &glyphon_cache);
        viewport.update(
            &queue,
            Resolution {
                width: surface_config.width,
                height: surface_config.height,
            },
        );
        let mut atlas = TextAtlas::new(&device, &queue, &glyphon_cache, format);
        let text_renderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);

        let mut overlay_atlas = TextAtlas::new(&device, &queue, &glyphon_cache, format);
        let overlay_text_renderer = TextRenderer::new(
            &mut overlay_atlas,
            &device,
            wgpu::MultisampleState::default(),
            None,
        );

        let mut menu_atlas = TextAtlas::new(&device, &queue, &glyphon_cache, format);
        let menu_text_renderer = TextRenderer::new(
            &mut menu_atlas,
            &device,
            wgpu::MultisampleState::default(),
            None,
        );

        let omarchy_faces: Vec<(fontdb::ID, String)> = font_system
            .db()
            .faces()
            .filter_map(|f| {
                f.families.iter().find_map(|(name, _)| {
                    if name.eq_ignore_ascii_case("omarchy")
                        || name.eq_ignore_ascii_case("Omarchy Logo Small")
                    {
                        Some((f.id, name.clone()))
                    } else {
                        None
                    }
                })
            })
            .collect();

        let primary_font_family = if config.font_family == "monospace" {
            if font_system
                .db()
                .faces()
                .any(|f| f.families.iter().any(|(n, _)| n == "JetBrainsMono Nerd Font"))
            {
                "JetBrainsMono Nerd Font".to_string()
            } else {
                "monospace".to_string()
            }
        } else {
            config.font_family.clone()
        };

        let (cell_w, cell_h) = measure_cell(
            &mut font_system,
            &primary_font_family,
            config.font_size,
            config.line_height,
        );
        set_sidebar_scale(config.font_size);

        Self {
            surface,
            device,
            queue,
            surface_config,
            scene_texture,
            scene_view,
            scene_sampler,
            quad_pipeline,
            quad_vertex_buf,
            screen_uniform_buf,
            screen_bind_group,
            image_pipeline,
            image_bind_group_layout,
            image_textures: HashMap::new(),
            post_pipelines,
            post_layout,
            post_uniform_buf,
            post_bind_group_layout,
            post_bind_group,
            font_system,
            swash_cache,
            _glyphon_cache: glyphon_cache,
            viewport,
            atlas,
            text_renderer,
            overlay_atlas,
            overlay_text_renderer,
            menu_atlas,
            menu_text_renderer,
            last_menu_rects: Vec::new(),
            last_cursor_px: (-1.0, -1.0),
            last_tab_close_rects: Vec::new(),
            cell_w,
            cell_h,
            cached_panes: HashMap::new(),
            last_tab_rects: Vec::new(),
            last_new_tab_rect: None,
            last_overview_rects: Vec::new(),
            last_hivemind_agent_rects: Vec::new(),
            last_hivemind_hits: Vec::new(),
            hivemind_space_list: None,
            hivemind_agent_list: None,
            hivemind_scroll_max: (0, 0),
            last_browser_link_rects: Vec::new(),
            primary_font_family,
            omarchy_faces,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface.configure(&self.device, &self.surface_config);

        let (tex, view) = create_scene_texture(
            &self.device,
            width,
            height,
            self.surface_config.format,
        );
        self.scene_texture = tex;
        self.scene_view = view;
        self.post_bind_group = create_post_bind_group(
            &self.device,
            &self.post_bind_group_layout,
            &self.scene_view,
            &self.scene_sampler,
            &self.post_uniform_buf,
        );

        self.queue.write_buffer(
            &self.screen_uniform_buf,
            0,
            bytemuck::bytes_of(&ScreenUniform {
                resolution: [width as f32, height as f32],
                _pad: [0.0; 2],
            }),
        );
        self.viewport.update(&self.queue, Resolution { width, height });
    }

    pub fn update_metrics(&mut self, config: &Config) {
        let (cw, ch) = measure_cell(
            &mut self.font_system,
            &self.primary_font_family,
            config.font_size,
            config.line_height,
        );
        self.cell_w = cw;
        self.cell_h = ch;
        set_sidebar_scale(config.font_size);
    }

    pub fn load_custom_shader(&mut self, src: &str) {
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("custom-wgsl"),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            });
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("custom-wgsl-pipeline"),
                layout: Some(&self.post_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.surface_config.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
        self.post_pipelines.insert(ShaderPreset::Custom, pipeline);
    }

    /// Lay the browser page out for the current window (wrap width + visible rows).
    pub fn layout_browser(&self, br: &mut SteezyBrowser) {
        let sw = self.surface_config.width as f32;
        let sh = self.surface_config.height as f32;
        let content_top = TAB_BAR_H + 8.0 + 30.0 + 12.0;
        br.view_rows = (((sh - content_top - 12.0) / self.cell_h).floor() as usize).max(1);
        let cols = ((sw - 22.0 * 2.0 - 12.0) / self.cell_w.max(1.0)).floor() as usize;
        br.relayout(cols);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        config: &Config,
        theme: &Theme,
        tabs: &[TabBarItem<'_>],
        panes: &[PaneRenderInput<'_>],
        cursor_phys: &PhysicsCursor,
        palette: &CommandPalette,
        search: &SearchOverlay,
        smart_install: &SmartInstallOverlay,
        overview_cards: Option<&[OverviewCard<'_>]>,
        hivemind: Option<&HivemindView<'_>>,
        editor: Option<&SteezyEditor>,
        browser: Option<&SteezyBrowser>,
        mux_badge: &str,
        shake_offset: [f32; 2],
        screensaver_active: bool,
        toast: Option<(&str, f32)>,
        menu: Option<&MenuView<'_>>,
        splash: Option<&SplashView<'_>>,
        uniforms: PostUniforms,
    ) {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.surface_config);
                return;
            }
            Err(e) => {
                log::warn!("surface error: {e:?}");
                return;
            }
        };
        let swap_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.queue
            .write_buffer(&self.post_uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut bg_quads: Vec<QuadInstance> = Vec::with_capacity(256);
        let mut image_draws: Vec<wgpu::BindGroup> = Vec::new();
        let mut overlay_quads: Vec<QuadInstance> = Vec::with_capacity(32);
        let mut editor_buffers: Vec<(Buffer, f32, f32, Rect)> = Vec::new();
        let mut active_pane_ids: Vec<PaneId> = Vec::new();
        let mut overlay_buffers: Vec<(Buffer, f32, f32, Rect)> = Vec::new();

        let line_h = (config.font_size * config.line_height).ceil();
        let metrics = Metrics::new(config.font_size, line_h);
        let pad = config.padding_px;

        let multi_pane = panes.len() > 1;
        let mut header_in_pane = false;
        self.last_browser_link_rects.clear();
        if let Some(br) = browser {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            let br_rect = Rect {
                x: 0.0,
                y: TAB_BAR_H,
                w: sw,
                h: (sh - TAB_BAR_H).max(1.0),
            };
            bg_quads.push(QuadInstance {
                rect: [br_rect.x, br_rect.y, br_rect.w, br_rect.h],
                color: theme.background.to_linear_array(),
            });

            // Address bar
            let bar_y = TAB_BAR_H + 8.0;
            let bar_h = 30.0;
            bg_quads.push(QuadInstance {
                rect: [14.0, bar_y, (sw - 28.0).max(100.0), bar_h],
                color: Rgba::from_u8(24, 21, 38, 250).to_linear_array(),
            });
            if br.editing_url {
                bg_quads.push(QuadInstance {
                    rect: [14.0, bar_y + bar_h - 2.0, (sw - 28.0).max(100.0), 2.0],
                    color: theme.accent.to_linear_array(),
                });
            }
            let primary_family = if self.primary_font_family == "monospace" {
                Family::Monospace
            } else {
                Family::Name(&self.primary_font_family)
            };
            let url_txt = if br.editing_url {
                format!(" > {}_", br.url_input)
            } else if !br.link_jump_buf.is_empty() {
                format!(" {}   [link #{}]", br.url_input, br.link_jump_buf)
            } else {
                let status = if br.loading { "loading… · ".to_string() } else if br.title.is_empty() { String::new() } else { format!("{} · ", br.title) };
                format!(
                    " {}   {}Ctrl+L url · j/k scroll · b/f back/fwd · r reload · Esc close",
                    br.url_input, status
                )
            };
            let mut ubuf = Buffer::new(&mut self.font_system, Metrics::new(13.0, 20.0));
            ubuf.set_size(&mut self.font_system, Some((sw - 44.0).max(80.0)), Some(26.0));
            ubuf.set_text(
                &mut self.font_system,
                &url_txt,
                Attrs::new().family(primary_family).color(to_glyphon_color(
                    if br.editing_url { theme.accent } else { theme.foreground },
                )),
                Shaping::Basic,
            );
            ubuf.shape_until_scroll(&mut self.font_system, false);
            editor_buffers.push((ubuf, 22.0, bar_y + 5.0, br_rect));

            let content_top = bar_y + bar_h + 12.0;
            let content_left = 22.0;
            let visible_rows = (((sh - content_top - 12.0) / self.cell_h).floor() as usize).max(1);
            let link_col = theme.ansi[12];
            let code_col = theme.ansi[11];
            for (idx, line) in br.lines.iter().skip(br.scroll).take(visible_rows).enumerate() {
                let ry = content_top + idx as f32 * self.cell_h;
                let lx = content_left + line.indent as f32 * self.cell_w;
                if line.is_rule {
                    bg_quads.push(QuadInstance {
                        rect: [content_left, ry + self.cell_h * 0.5, (sw - 2.0 * content_left).max(1.0), 1.0],
                        color: theme.border_inactive.to_linear_array(),
                    });
                    continue;
                }
                if line.spans.is_empty() {
                    continue;
                }
                // Clickable rects per link span (monospace: columns * cell_w).
                let mut col = 0usize;
                for span in &line.spans {
                    let w = span.text.chars().count();
                    if let Some(lidx) = span.link_idx.filter(|_| !span.marker) {
                        let x = lx + col as f32 * self.cell_w;
                        let width = w as f32 * self.cell_w;
                        self.last_browser_link_rects.push((
                            lidx,
                            Rect { x, y: ry, w: width, h: self.cell_h },
                        ));
                        let hovered = Rect { x, y: ry, w: width, h: self.cell_h }
                            .contains(self.last_cursor_px.0, self.last_cursor_px.1);
                        // Underline links; brighter on hover.
                        let mut u = link_col;
                        u.a = if hovered { 0.9 } else { 0.35 };
                        bg_quads.push(QuadInstance {
                            rect: [x, ry + self.cell_h - 2.0, width, 1.0],
                            color: u.to_linear_array(),
                        });
                    }
                    col += w;
                }
                let base = Attrs::new().family(primary_family);
                let spans: Vec<(&str, Attrs)> = line
                    .spans
                    .iter()
                    .map(|sp| {
                        let c = if sp.marker {
                            Rgba { a: 0.4, ..theme.foreground }
                        } else if line.is_heading {
                            theme.accent
                        } else if sp.link_idx.is_some() {
                            link_col
                        } else if sp.code {
                            code_col
                        } else {
                            theme.foreground
                        };
                        let mut at = base.clone().color(to_glyphon_color(c));
                        if sp.bold || line.is_heading {
                            at = at.weight(Weight::BOLD);
                        }
                        (sp.text.as_str(), at)
                    })
                    .collect();
                let mut lbuf = Buffer::new(&mut self.font_system, metrics);
                lbuf.set_size(&mut self.font_system, Some((sw - lx - 12.0).max(80.0)), Some(self.cell_h + 2.0));
                lbuf.set_rich_text(&mut self.font_system, spans, base, Shaping::Advanced);
                lbuf.shape_until_scroll(&mut self.font_system, false);
                editor_buffers.push((lbuf, lx, ry, br_rect));
            }
            // Scrollbar
            if br.lines.len() > visible_rows {
                let track_h = sh - content_top - 12.0;
                let thumb_h = (track_h * visible_rows as f32 / br.lines.len() as f32).max(20.0);
                let max = br.lines.len().saturating_sub(visible_rows).max(1) as f32;
                let thumb_y = content_top + (track_h - thumb_h) * (br.scroll as f32 / max).min(1.0);
                let mut c = theme.accent;
                c.a = 0.45;
                bg_quads.push(QuadInstance { rect: [sw - 8.0, thumb_y, 4.0, thumb_h], color: c.to_linear_array() });
            }
        } else if let Some(ed) = editor {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            let ed_rect = Rect {
                x: 0.0,
                y: TAB_BAR_H,
                w: sw,
                h: (sh - TAB_BAR_H).max(1.0),
            };
            let status_h = 26.0;
            let gutter_w = 58.0;
            let code_top = TAB_BAR_H + 8.0 + shake_offset[1];
            let code_left = gutter_w + 10.0 + shake_offset[0];
            let visible_rows = (((sh - TAB_BAR_H - status_h - 16.0) / self.cell_h).floor() as usize).max(1);

            // Background & gutter
            bg_quads.push(QuadInstance {
                rect: [ed_rect.x, ed_rect.y, ed_rect.w, ed_rect.h],
                color: theme.background.to_linear_array(),
            });
            bg_quads.push(QuadInstance {
                rect: [0.0, TAB_BAR_H, gutter_w, (sh - TAB_BAR_H - status_h).max(1.0)],
                color: Rgba::from_u8(10, 9, 18, 240).to_linear_array(),
            });

            let ext = ed.extension();
            let primary_family = if self.primary_font_family == "monospace" {
                Family::Monospace
            } else {
                Family::Name(&self.primary_font_family)
            };

            for vis_r in 0..visible_rows {
                let line_idx = ed.scroll_row + vis_r;
                if line_idx >= ed.lines.len() {
                    break;
                }
                let ry = code_top + vis_r as f32 * self.cell_h;
                if line_idx == ed.cursor_row {
                    bg_quads.push(QuadInstance {
                        rect: [gutter_w, ry, (sw - gutter_w).max(1.0), self.cell_h],
                        color: Rgba::from_u8(34, 30, 56, 160).to_linear_array(),
                    });
                }

                // Line number
                let mut lnbuf = Buffer::new(&mut self.font_system, metrics);
                lnbuf.set_size(&mut self.font_system, Some(gutter_w - 8.0), Some(self.cell_h + 2.0));
                lnbuf.set_text(
                    &mut self.font_system,
                    &format!("{:>4}", line_idx + 1),
                    Attrs::new().family(primary_family).color(to_glyphon_color(
                        if line_idx == ed.cursor_row {
                            theme.accent
                        } else {
                            theme.ansi[8]
                        },
                    )),
                    Shaping::Basic,
                );
                lnbuf.shape_until_scroll(&mut self.font_system, false);
                editor_buffers.push((lnbuf, 6.0, ry, ed_rect));

                // Syntax-highlighted code line
                let line_text = &ed.lines[line_idx];
                if !line_text.is_empty() {
                    let spans = highlight_line(line_text, ext, theme);
                    let built: Vec<(String, Attrs)> = spans
                        .into_iter()
                        .map(|(txt, col)| {
                            (
                                txt,
                                Attrs::new().family(primary_family).color(to_glyphon_color(col)),
                            )
                        })
                        .collect();
                    let span_refs: Vec<(&str, Attrs)> =
                        built.iter().map(|(s, a)| (s.as_str(), a.clone())).collect();
                    let mut cbuf = Buffer::new(&mut self.font_system, metrics);
                    cbuf.set_size(
                        &mut self.font_system,
                        Some((sw - code_left - 12.0).max(40.0)),
                        Some(self.cell_h + 4.0),
                    );
                    cbuf.set_rich_text(
                        &mut self.font_system,
                        span_refs,
                        Attrs::new().family(primary_family),
                        Shaping::Advanced,
                    );
                    cbuf.shape_until_scroll(&mut self.font_system, false);
                    editor_buffers.push((cbuf, code_left, ry, ed_rect));
                }
            }

            // Editor cursor
            let cw = if ed.mode == EditorMode::Insert { 2.0 } else { self.cell_w };
            let mut ccol = theme.cursor;
            ccol.a = 0.78;
            bg_quads.push(QuadInstance {
                rect: [cursor_phys.x, cursor_phys.y, cw, self.cell_h],
                color: ccol.to_linear_array(),
            });

            // Bottom Vim status bar
            let sy = sh - status_h;
            overlay_quads.push(QuadInstance {
                rect: [0.0, sy, sw, status_h],
                color: Rgba::from_u8(16, 14, 28, 250).to_linear_array(),
            });
            let mode_col = match ed.mode {
                EditorMode::Normal => theme.accent,
                EditorMode::Insert => theme.block_success,
                EditorMode::Visual => theme.ansi[5],
                EditorMode::Command | EditorMode::Search => theme.ansi[3],
            };
            overlay_quads.push(QuadInstance {
                rect: [0.0, sy, 92.0, status_h],
                color: mode_col.to_linear_array(),
            });
            let mut mbuf = Buffer::new(&mut self.font_system, Metrics::new(12.0, 18.0));
            mbuf.set_size(&mut self.font_system, Some(90.0), Some(20.0));
            mbuf.set_text(
                &mut self.font_system,
                &format!(" {} ", ed.mode.label()),
                Attrs::new()
                    .family(primary_family)
                    .weight(Weight::BOLD)
                    .color(to_glyphon_color(theme.background)),
                Shaping::Basic,
            );
            mbuf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((mbuf, 8.0, sy + 4.0, ed_rect));

            let fname = ed
                .path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("[scratch]");
            let dirty_mark = if ed.dirty { " [+]" } else { "" };
            let right_info = match ed.mode {
                EditorMode::Command => format!(":{}", ed.command_buf),
                EditorMode::Search => format!("/{}", ed.search_buf),
                _ => format!(
                    "{fname}{dirty_mark}   |   {}   |   Ln {}, Col {}",
                    ed.status_msg,
                    ed.cursor_row + 1,
                    ed.cursor_col + 1
                ),
            };
            let mut ibuf = Buffer::new(&mut self.font_system, Metrics::new(12.0, 18.0));
            ibuf.set_size(&mut self.font_system, Some((sw - 110.0).max(80.0)), Some(20.0));
            ibuf.set_text(
                &mut self.font_system,
                &right_info,
                Attrs::new()
                    .family(primary_family)
                    .color(to_glyphon_color(theme.foreground)),
                Shaping::Basic,
            );
            ibuf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((ibuf, 102.0, sy + 4.0, ed_rect));
        } else {
        // The pinned header sits inside the terminal frame, as when it was
        // printed into the terminal: the one pane along the top extends up
        // behind it. With several panes along the top the header gets a frame
        // of its own (drawn with the header below).
        let content_top = TAB_BAR_H + if hivemind.is_some() { 0.0 } else { HEADER_H };
        let top_row = panes
            .iter()
            .filter(|p| (p.rect.y - content_top).abs() < 1.5)
            .count();
        header_in_pane = top_row == 1;
        for (pane_idx, pane) in panes.iter().enumerate() {
            // Pane border & subtle focus glow
            let border_col = if pane.focused {
                theme.border_active
            } else {
                theme.border_inactive
            };
            let mut frame = pane.rect;
            if header_in_pane && (pane.rect.y - content_top).abs() < 1.5 {
                frame.y = TAB_BAR_H + 2.0;
                frame.h += pane.rect.y - frame.y;
            }
            push_framed(&mut bg_quads, [frame.x, frame.y, frame.w, frame.h], 1.0, border_col, theme.background);

            // Command block left-gutter status accent
            if config.command_blocks {
                let status_col = match pane.block_status {
                    BlockStatus::Prompting => theme.accent,
                    BlockStatus::Running => theme.block_running,
                    BlockStatus::Finished(0) => theme.block_success,
                    BlockStatus::Finished(_) => theme.block_error,
                };
                bg_quads.push(QuadInstance {
                    rect: [
                        pane.rect.x + 3.0,
                        pane.rect.y + 6.0,
                        3.0,
                        (pane.rect.h - 12.0).max(0.0),
                    ],
                    color: status_col.to_linear_array(),
                });
            }

            // OSC 9;4 pane progress bar along bottom edge
            if pane.progress != ProgressState::None {
                let bar_w = (pane.rect.w - 4.0).max(0.0);
                let (frac, col, x_off) = match pane.progress {
                    ProgressState::Normal(p) => (p as f32 / 100.0, theme.accent, 0.0),
                    ProgressState::Error(p) => (p.max(15) as f32 / 100.0, theme.block_error, 0.0),
                    ProgressState::Paused(p) => (p.max(15) as f32 / 100.0, theme.block_running, 0.0),
                    ProgressState::Indeterminate => {
                        let phase = (uniforms.time * 0.9).fract();
                        (0.28, theme.accent, phase * bar_w * 0.72)
                    }
                    ProgressState::None => (0.0, theme.accent, 0.0),
                };
                overlay_quads.push(QuadInstance {
                    rect: [
                        pane.rect.x + 2.0 + x_off,
                        pane.rect.y + pane.rect.h - 4.0,
                        (bar_w * frac).max(6.0).min(bar_w - x_off),
                        3.0,
                    ],
                    color: col.to_linear_array(),
                });
            }

            // iTerm2 OSC 1337 faint corner badge
            if let Some(badge) = pane.badge {
                if !badge.trim().is_empty() {
                    let mut bbuf = Buffer::new(&mut self.font_system, Metrics::new(15.0, 20.0));
                    let bw = (pane.rect.w * 0.45).max(80.0);
                    bbuf.set_size(&mut self.font_system, Some(bw), Some(48.0));
                    bbuf.set_text(
                        &mut self.font_system,
                        badge,
                        Attrs::new()
                            .family(Family::Monospace)
                            .weight(Weight::BOLD)
                            .color(to_glyphon_color(Rgba::from_u8(210, 220, 245, 75))),
                        Shaping::Basic,
                    );
                    bbuf.shape_until_scroll(&mut self.font_system, false);
                    overlay_buffers.push((
                        bbuf,
                        pane.rect.x + pane.rect.w - bw - 12.0,
                        pane.rect.y + pane.rect.h - 30.0,
                        pane.rect,
                    ));
                }
            }

            let origin_x = pane.rect.x + pad + shake_offset[0];
            let origin_y = pane.rect.y + pad + shake_offset[1];
            active_pane_ids.push(pane._id);

            // Upload & queue Kitty inline images for this pane
            for placement in &pane.kitty_images.placements {
                if let Some(img) = pane.kitty_images.images.get(&placement.image_id) {
                    let needs_upload = img.id == VIDEO_IMAGE_ID
                        || self
                            .image_textures
                            .get(&img.id)
                            .is_none_or(|(w, h, _)| *w != img.width || *h != img.height);
                    if needs_upload {
                        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                            label: Some("kitty-img"),
                            size: wgpu::Extent3d {
                                width: img.width.max(1),
                                height: img.height.max(1),
                                depth_or_array_layers: 1,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: wgpu::TextureFormat::Rgba8UnormSrgb,
                            usage: wgpu::TextureUsages::TEXTURE_BINDING
                                | wgpu::TextureUsages::COPY_DST,
                            view_formats: &[],
                        });
                        self.queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &tex,
                                mip_level: 0,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            &img.rgba,
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(4 * img.width),
                                rows_per_image: Some(img.height),
                            },
                            wgpu::Extent3d {
                                width: img.width,
                                height: img.height,
                                depth_or_array_layers: 1,
                            },
                        );
                        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                        self.image_textures.insert(img.id, (img.width, img.height, view));
                    }
                    if let Some((_, _, view)) = self.image_textures.get(&img.id) {
                        let ubuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("img-uniform"),
                            contents: bytemuck::bytes_of(&ImageUniform {
                                rect: [
                                    origin_x + placement.col as f32 * self.cell_w,
                                    origin_y + placement.row as f32 * self.cell_h,
                                    placement.cols as f32 * self.cell_w,
                                    placement.rows as f32 * self.cell_h,
                                ],
                                resolution: [
                                    self.surface_config.width as f32,
                                    self.surface_config.height as f32,
                                ],
                                _pad: [0.0; 2],
                            }),
                            usage: wgpu::BufferUsages::UNIFORM,
                        });
                        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("img-bg"),
                            layout: &self.image_bind_group_layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: ubuf.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: wgpu::BindingResource::TextureView(view),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 2,
                                    resource: wgpu::BindingResource::Sampler(&self.scene_sampler),
                                },
                            ],
                        });
                        image_draws.push(bg);
                    }
                }
            }

            let pane_hash = hash_pane_snapshot(pane.snapshot, pane.rect, config.font_size, shake_offset, &theme.name);
            let needs_rebuild = self
                .cached_panes
                .get(&pane._id)
                .is_none_or(|c| c.hash != pane_hash);

            if needs_rebuild {
                let mut pane_quads: Vec<QuadInstance> = Vec::with_capacity(64);
                let mut pane_buffers: Vec<(Buffer, f32, f32, Rect)> = Vec::new();

                // Cell backgrounds, selection, and underlines
                for cell in &pane.snapshot.cells {
                    if let Some(bg) = cell.bg {
                        pane_quads.push(QuadInstance {
                            rect: [
                                origin_x + cell.col as f32 * self.cell_w,
                                origin_y + cell.row as f32 * self.cell_h,
                                self.cell_w + 0.5,
                                self.cell_h + 0.5,
                            ],
                            color: bg.to_linear_array(),
                        });
                    }
                    if cell.underline {
                        pane_quads.push(QuadInstance {
                            rect: [
                                origin_x + cell.col as f32 * self.cell_w,
                                origin_y + (cell.row as f32 + 1.0) * self.cell_h - 2.0,
                                self.cell_w,
                                1.5,
                            ],
                            color: cell.fg.to_linear_array(),
                        });
                    }
                }

                // Build grid-locked text runs per row so wide/PUA icons never shift subsequent columns.
                #[derive(Clone, PartialEq)]
                struct SpanStyle {
                    fg: Rgba,
                    bold: bool,
                    italic: bool,
                    custom_face_idx: Option<usize>,
                }
                struct GridRun {
                    start_col: usize,
                    row: usize,
                    spans: Vec<(String, SpanStyle)>,
                }

                let mut row_cells: Vec<Vec<(usize, char, SpanStyle)>> =
                    vec![Vec::new(); pane.snapshot.rows];
                for cell in &pane.snapshot.cells {
                    if cell.row >= pane.snapshot.rows {
                        continue;
                    }
                    let ch = if cell.ch == '\0' { ' ' } else { cell.ch };
                    if let Some((bx, by, bw, bh, alpha)) = block_element_rect(
                        ch,
                        origin_x + cell.col as f32 * self.cell_w,
                        origin_y + cell.row as f32 * self.cell_h,
                        self.cell_w,
                        self.cell_h,
                    ) {
                        let mut col = cell.fg;
                        col.a *= alpha;
                        pane_quads.push(QuadInstance {
                            rect: [bx, by, bw, bh],
                            color: col.to_linear_array(),
                        });
                        continue;
                    }
                    if emit_box_drawing_quads(
                        ch,
                        origin_x + cell.col as f32 * self.cell_w,
                        origin_y + cell.row as f32 * self.cell_h,
                        self.cell_w,
                        self.cell_h,
                        cell.fg.to_linear_array(),
                        &mut pane_quads,
                    ) {
                        continue;
                    }
                    let custom_face_idx = if ('\u{E000}'..='\u{F8FF}').contains(&ch) {
                        find_custom_font_for_char(&mut self.font_system, &self.omarchy_faces, ch)
                    } else {
                        None
                    };
                    row_cells[cell.row].push((
                        cell.col,
                        ch,
                        SpanStyle {
                            fg: cell.fg,
                            bold: cell.bold,
                            italic: cell.italic,
                            custom_face_idx,
                        },
                    ));
                }

                let primary_family = if self.primary_font_family == "monospace" {
                    Family::Monospace
                } else {
                    Family::Name(&self.primary_font_family)
                };

                let mut runs: Vec<GridRun> = Vec::new();
                for (r_idx, cells) in row_cells.into_iter().enumerate() {
                    let mut cur_run: Option<GridRun> = None;
                    let mut expected_col = 0usize;
                    for (col, ch, style) in cells {
                        if !ch.is_ascii() {
                            if let Some(run) = cur_run.take() {
                                runs.push(run);
                            }
                            let mut s = String::with_capacity(4);
                            s.push(ch);
                            runs.push(GridRun {
                                start_col: col,
                                row: r_idx,
                                spans: vec![(s, style)],
                            });
                            expected_col = col + 1;
                        } else {
                            let same_cont = cur_run.as_ref().is_some_and(|_| col == expected_col);
                            if !same_cont {
                                if let Some(run) = cur_run.take() {
                                    runs.push(run);
                                }
                                cur_run = Some(GridRun {
                                    start_col: col,
                                    row: r_idx,
                                    spans: Vec::new(),
                                });
                            }
                            let run = cur_run.as_mut().unwrap();
                            if let Some((last_str, last_style)) = run.spans.last_mut() {
                                if *last_style == style {
                                    last_str.push(ch);
                                    expected_col = col + 1;
                                    continue;
                                }
                            }
                            let mut s = String::with_capacity(16);
                            s.push(ch);
                            run.spans.push((s, style));
                            expected_col = col + 1;
                        }
                    }
                    if let Some(run) = cur_run {
                        runs.push(run);
                    }
                }

                for run in runs {
                    let rx = origin_x + run.start_col as f32 * self.cell_w;
                    let ry = origin_y + run.row as f32 * self.cell_h;
                    let max_w = (pane.rect.w - (rx - pane.rect.x) - pad).max(self.cell_w * 2.0);
                    let mut buf = Buffer::new(&mut self.font_system, metrics);
                    buf.set_size(&mut self.font_system, Some(max_w), Some(self.cell_h + 4.0));

                    let built: Vec<(String, Attrs)> = run
                        .spans
                        .into_iter()
                        .map(|(text, style)| {
                            let c = to_glyphon_color(style.fg);
                            let fam = style
                                .custom_face_idx
                                .map(|idx| Family::Name(self.omarchy_faces[idx].1.as_str()))
                                .unwrap_or(primary_family);
                            let mut attrs = Attrs::new().family(fam).color(c);
                            if style.bold {
                                attrs = attrs.weight(Weight::BOLD);
                            }
                            if style.italic {
                                attrs = attrs.style(Style::Italic);
                            }
                            (text, attrs)
                        })
                        .collect();
                    let span_refs: Vec<(&str, Attrs)> =
                        built.iter().map(|(s, a)| (s.as_str(), a.clone())).collect();
                    buf.set_rich_text(
                        &mut self.font_system,
                        span_refs,
                        Attrs::new().family(primary_family),
                        Shaping::Advanced,
                    );
                    buf.shape_until_scroll(&mut self.font_system, false);
                    pane_buffers.push((buf, rx, ry, pane.rect));
                }

                self.cached_panes.insert(
                    pane._id,
                    CachedPaneText {
                        hash: pane_hash,
                        bg_quads: pane_quads,
                        buffers: pane_buffers,
                    },
                );
            }

            if let Some(cached) = self.cached_panes.get(&pane._id) {
                bg_quads.extend_from_slice(&cached.bg_quads);
            }

            // Physics cursor + trail on focused pane
            if pane.focused {
                if pane.snapshot.display_offset > 0 {
                    let sb_text = format!(" ↑ {} ", pane.snapshot.display_offset);
                    let sb_w = sb_text.len() as f32 * 7.5 + 8.0;
                    overlay_quads.push(QuadInstance {
                        rect: [pane.rect.x + pane.rect.w - sb_w - 8.0, pane.rect.y + 8.0, sb_w, 20.0],
                        color: theme.accent.to_linear_array(),
                    });
                    let mut sbuf = Buffer::new(&mut self.font_system, Metrics::new(11.5, 16.0));
                    sbuf.set_size(&mut self.font_system, Some(sb_w), Some(20.0));
                    sbuf.set_text(
                        &mut self.font_system,
                        &sb_text,
                        Attrs::new()
                            .family(Family::Monospace)
                            .color(to_glyphon_color(theme.background)),
                        Shaping::Basic,
                    );
                    sbuf.shape_until_scroll(&mut self.font_system, false);
                    overlay_buffers.push((
                        sbuf,
                        pane.rect.x + pane.rect.w - sb_w - 4.0,
                        pane.rect.y + 10.0,
                        pane.rect,
                    ));
                }

                if let Some((_, _, shape)) = pane.snapshot.cursor {
                    let cx = cursor_phys.x;
                    let cy = cursor_phys.y;
                    if config.physics_cursor {
                        let speed = (cursor_phys.vx.powi(2) + cursor_phys.vy.powi(2)).sqrt();
                        if speed > 12.0 {
                            let trail_w = (self.cell_w + (cursor_phys.vx.abs() * 0.035)).min(self.cell_w * 3.5);
                            let trail_x = if cursor_phys.vx > 0.0 {
                                cx - (trail_w - self.cell_w)
                            } else {
                                cx
                            };
                            let mut trail_col = theme.cursor;
                            trail_col.a = 0.28;
                            bg_quads.push(QuadInstance {
                                rect: [trail_x, cy + 1.0, trail_w, self.cell_h - 2.0],
                                color: trail_col.to_linear_array(),
                            });
                        }
                    }

                    let (cw, ch, cy_off) = match shape {
                        CursorShape::Beam => (2.0, self.cell_h, 0.0),
                        CursorShape::Underline => (self.cell_w, 2.5, self.cell_h - 2.5),
                        _ => (self.cell_w, self.cell_h, 0.0),
                    };
                    let mut ccol = theme.cursor;
                    ccol.a = 0.72;
                    bg_quads.push(QuadInstance {
                        rect: [cx, cy + cy_off, cw, ch],
                        color: ccol.to_linear_array(),
                    });
                }
            }

            if multi_pane {
                let p_lbl = format!(" {} ", pane_idx + 1);
                let pw = 24.0;
                let px = pane.rect.x + pane.rect.w - pw - 8.0;
                let py = pane.rect.y + 6.0;
                overlay_quads.push(QuadInstance {
                    rect: [px, py, pw, 18.0],
                    color: if pane.focused {
                        theme.accent.to_linear_array()
                    } else {
                        Rgba::from_u8(32, 28, 48, 210).to_linear_array()
                    },
                });
                let mut pbuf = Buffer::new(&mut self.font_system, Metrics::new(11.0, 16.0));
                pbuf.set_size(&mut self.font_system, Some(pw), Some(18.0));
                pbuf.set_text(
                    &mut self.font_system,
                    &p_lbl,
                    Attrs::new()
                        .family(Family::Monospace)
                        .weight(Weight::BOLD)
                        .color(to_glyphon_color(if pane.focused {
                            theme.background
                        } else {
                            theme.ansi[8]
                        })),
                    Shaping::Basic,
                );
                pbuf.shape_until_scroll(&mut self.font_system, false);
                overlay_buffers.push((pbuf, px + 2.0, py + 1.0, pane.rect));
            }
        }
        }

        // Top Tab Bar + Shader/Theme HUD badge
        let sw = self.surface_config.width as f32;
        // With Hivemind open the tab bar sits over the terminals only; the
        // sidebar runs the full height beside it.
        let bar_x = if hivemind.is_some() { hivemind_sidebar_w() } else { 0.0 };
        overlay_quads.push(QuadInstance {
            rect: [bar_x, 0.0, sw - bar_x, TAB_BAR_H],
            color: theme.background.to_linear_array(),
        });
        overlay_quads.push(QuadInstance {
            rect: [bar_x, TAB_BAR_H - 1.0, sw - bar_x, 1.0],
            color: theme.border_inactive.to_linear_array(),
        });

        let mut tab_x = bar_x + 8.0;
        let max_tab_x = (sw - 340.0).max(bar_x + 200.0);
        self.last_tab_rects.clear();
        self.last_tab_close_rects.clear();
        let (hx, hy) = self.last_cursor_px;
        for (idx, tab) in tabs.iter().enumerate() {
            let label = format!(" {} {} ", idx + 1, tab.title);
            let tw = (label.chars().count() as f32 * 7.8 + 40.0).clamp(110.0, 220.0);
            if tab_x + tw > max_tab_x {
                break;
            }
            let tab_rect = Rect {
                x: tab_x,
                y: 3.0,
                w: tw,
                h: TAB_BAR_H - 4.0,
            };
            self.last_tab_rects.push(tab_rect);
            let close_rect = Rect {
                x: tab_x + tw - 20.0,
                y: 6.0,
                w: 16.0,
                h: TAB_BAR_H - 10.0,
            };
            self.last_tab_close_rects.push(close_rect);
            let hovered = tab_rect.contains(hx, hy);
            let bg_col = if tab.active {
                Rgba { a: 0.9, ..theme.selection }
            } else if hovered {
                Rgba { a: 0.45, ..theme.selection }
            } else {
                Rgba { a: 0.2, ..theme.selection }
            };
            overlay_quads.push(QuadInstance {
                rect: [tab_x, 3.0, tw, TAB_BAR_H - 4.0],
                color: bg_col.to_linear_array(),
            });
            if tab.active {
                overlay_quads.push(QuadInstance {
                    rect: [tab_x, TAB_BAR_H - 2.5, tw, 2.5],
                    color: theme.accent.to_linear_array(),
                });
            }
            let dot_col = match tab.status {
                BlockStatus::Prompting => theme.accent,
                BlockStatus::Running => theme.block_running,
                BlockStatus::Finished(0) => theme.block_success,
                BlockStatus::Finished(_) => theme.block_error,
            };
            overlay_quads.push(QuadInstance {
                rect: [tab_x + 7.0, 11.5, 6.0, 6.0],
                color: dot_col.to_linear_array(),
            });
            if !tab.active && tab.has_activity {
                overlay_quads.push(QuadInstance {
                    rect: [tab_x + tw - 28.0, 11.5, 6.0, 6.0],
                    color: theme.block_running.to_linear_array(),
                });
            }
            // Close button: shown on the active and the hovered tab.
            if tab.active || hovered {
                let over = close_rect.contains(hx, hy);
                if over {
                    overlay_quads.push(QuadInstance {
                        rect: [close_rect.x, close_rect.y, close_rect.w, close_rect.h],
                        color: Rgba { a: 0.6, ..theme.block_error }.to_linear_array(),
                    });
                }
                let mut xbuf = Buffer::new(&mut self.font_system, Metrics::new(12.0, 18.0));
                xbuf.set_size(&mut self.font_system, Some(16.0), Some(20.0));
                xbuf.set_text(
                    &mut self.font_system,
                    "×",
                    Attrs::new().family(Family::Monospace).color(to_glyphon_color(
                        if over { theme.foreground } else { theme.ansi[8] },
                    )),
                    Shaping::Advanced,
                );
                xbuf.shape_until_scroll(&mut self.font_system, false);
                overlay_buffers.push((xbuf, close_rect.x + 4.0, 6.0, close_rect));
            }

            let mut tbuf = Buffer::new(&mut self.font_system, Metrics::new(12.0, 18.0));
            tbuf.set_size(&mut self.font_system, Some(tw - 46.0), Some(20.0));
            tbuf.set_text(
                &mut self.font_system,
                &label,
                Attrs::new().family(Family::Monospace).color(to_glyphon_color(
                    if tab.active {
                        theme.foreground
                    } else {
                        theme.ansi[8]
                    },
                )),
                Shaping::Basic,
            );
            tbuf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((
                tbuf,
                tab_x + 14.0,
                6.0,
                Rect {
                    x: tab_x,
                    y: 3.0,
                    w: tw,
                    h: TAB_BAR_H - 4.0,
                },
            ));
            tab_x += tw + 4.0;
        }

        // '+' New Tab button
        self.last_new_tab_rect = if tab_x + 28.0 <= max_tab_x + 28.0 {
            let plus_rect = Rect {
                x: tab_x,
                y: 4.0,
                w: 24.0,
                h: 22.0,
            };
            overlay_quads.push(QuadInstance {
                rect: [plus_rect.x, plus_rect.y, plus_rect.w, plus_rect.h],
                color: Rgba::from_u8(24, 20, 40, 210).to_linear_array(),
            });
            let mut pbuf = Buffer::new(&mut self.font_system, Metrics::new(14.0, 18.0));
            pbuf.set_size(&mut self.font_system, Some(24.0), Some(20.0));
            pbuf.set_text(
                &mut self.font_system,
                " +",
                Attrs::new()
                    .family(Family::Monospace)
                    .color(to_glyphon_color(theme.accent)),
                Shaping::Basic,
            );
            pbuf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((pbuf, plus_rect.x + 2.0, plus_rect.y + 2.0, plus_rect));
            Some(plus_rect)
        } else {
            None
        };

        let hud_text = if mux_badge.is_empty() {
            format!(
                " {}  |  {}  |  Ctrl+Shift+P ",
                config.shader.label(),
                theme.name
            )
        } else {
            format!(
                " {}  |  {}  |  {}  |  Ctrl+Shift+P ",
                mux_badge,
                config.shader.label(),
                theme.name
            )
        };
        let hud_w = (hud_text.len() as f32 * 7.6).min((sw - 20.0).max(120.0));
        let hud_x = (sw - hud_w - 8.0).max(8.0);
        let hud_y = 4.0;
        overlay_quads.push(QuadInstance {
            rect: [hud_x, hud_y, hud_w, 22.0],
            color: Rgba::from_u8(20, 15, 36, 230).to_linear_array(),
        });
        let mut hud_buf = Buffer::new(&mut self.font_system, Metrics::new(11.5, 18.0));
        hud_buf.set_size(&mut self.font_system, Some(hud_w), Some(22.0));
        hud_buf.set_text(
            &mut self.font_system,
            &hud_text,
            Attrs::new()
                .family(Family::Monospace)
                .color(to_glyphon_color(theme.accent)),
            Shaping::Basic,
        );
        hud_buf.shape_until_scroll(&mut self.font_system, false);
        overlay_buffers.push((
            hud_buf,
            hud_x + 4.0,
            hud_y + 2.0,
            Rect {
                x: hud_x,
                y: hud_y,
                w: hud_w,
                h: 22.0,
            },
        ));

        // Pinned STEEZY header (never scrolls off screen), at the top of the
        // terminal area, beside the Hivemind sidebar when it is open.
        // With Hivemind open it sits at the bottom of the sidebar instead.
        let show_header = browser.is_none() && editor.is_none() && hivemind.is_none();
        let hdr_x = if hivemind.is_some() { hivemind_sidebar_w() } else { 0.0 };
        let header_rect = Rect {
            x: hdr_x,
            y: TAB_BAR_H,
            w: (sw - hdr_x).max(1.0),
            h: HEADER_H,
        };
        if show_header && !header_in_pane {
            // Several panes along the top: frame the header like a pane.
            let (x, y, w, h) = (hdr_x + 4.0, TAB_BAR_H + 2.0, (sw - hdr_x - 8.0).max(1.0), HEADER_H - 4.0);
            push_framed(&mut bg_quads, [x, y, w, h], 1.0, theme.border_inactive, theme.background);
        }
        if show_header {
        let banner_art: [(&str, (u8, u8, u8)); 6] = [
            ("███████╗████████╗███████╗███████╗███████╗██╗   ██╗", (92, 238, 255)),
            ("██╔════╝╚══██╔══╝██╔════╝██╔════╝╚══███╔╝╚██╗ ██╔╝", (120, 210, 255)),
            ("███████╗   ██║   █████╗  █████╗    ███╔╝  ╚████╔╝ ", (160, 180, 255)),
            ("╚════██║   ██║   ██╔══╝  ██╔══╝   ███╔╝    ╚██╔╝  ", (195, 145, 250)),
            ("███████║   ██║   ███████╗███████╗███████╗   ██║   ", (235, 110, 210)),
            ("╚══════╝   ╚═╝   ╚══════╝╚══════╝╚══════╝   ╚═╝   ", (255, 77, 157)),
        ];
        for (i, (line, (r, g, b))) in banner_art.iter().enumerate() {
            let mut lbuf = Buffer::new(&mut self.font_system, Metrics::new(11.5, 13.5));
            lbuf.set_size(&mut self.font_system, Some((sw - 24.0).max(100.0)), Some(16.0));
            lbuf.set_text(
                &mut self.font_system,
                line,
                Attrs::new()
                    .family(Family::Monospace)
                    .color(to_glyphon_color(Rgba::from_u8(*r, *g, *b, 255))),
                Shaping::Basic,
            );
            lbuf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((lbuf, hdr_x + 16.0, TAB_BAR_H + 16.0 + i as f32 * 13.5, header_rect));
        }
        let info_line = format!(
            "STEEZY // GPU Native   |   Shader: {}   |   Theme: {}",
            config.shader.label(),
            theme.name
        );
        let mut ibuf = Buffer::new(&mut self.font_system, Metrics::new(12.0, 16.0));
        ibuf.set_size(&mut self.font_system, Some((sw - 24.0).max(100.0)), Some(18.0));
        ibuf.set_text(
            &mut self.font_system,
            &info_line,
            Attrs::new()
                .family(Family::Monospace)
                .color(to_glyphon_color(theme.accent)),
            Shaping::Basic,
        );
        ibuf.shape_until_scroll(&mut self.font_system, false);
        overlay_buffers.push((ibuf, hdr_x + 16.0, TAB_BAR_H + 101.0, header_rect));

        let keys_line = "Ctrl+Shift+P Palette  •  Ctrl+Shift+F Search  •  Ctrl+Shift+I Smart Install  •  Ctrl+Shift+H Hivemind  •  Ctrl+Shift+G Browser  •  Ctrl+Shift+S Shader";
        let mut kbuf = Buffer::new(&mut self.font_system, Metrics::new(11.0, 15.0));
        kbuf.set_size(&mut self.font_system, Some((sw - 24.0).max(100.0)), Some(18.0));
        kbuf.set_text(
            &mut self.font_system,
            keys_line,
            Attrs::new()
                .family(Family::Monospace)
                .color(to_glyphon_color(Rgba { a: 0.75, ..theme.foreground })),
            Shaping::Basic,
        );
        kbuf.shape_until_scroll(&mut self.font_system, false);
        overlay_buffers.push((kbuf, hdr_x + 16.0, TAB_BAR_H + 120.0, header_rect));
        }

        // Command Palette Overlay (Ctrl+Shift+P)
        if palette.open {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            let pw = (sw * 0.56).clamp(380.0, 680.0);
            let items = palette.filtered();
            let visible_count = items.len().min(9);
            let ph = 64.0 + visible_count as f32 * 34.0;
            let px = (sw - pw) * 0.5;
            let py = (sh * 0.14).max(32.0);

            // Dim backdrop
            overlay_quads.push(QuadInstance {
                rect: [0.0, 0.0, sw, sh],
                color: Rgba::from_u8(6, 8, 14, 150).to_linear_array(),
            });
            // Border + Panel
            overlay_quads.push(QuadInstance {
                rect: [px - 1.5, py - 1.5, pw + 3.0, ph + 3.0],
                color: theme.accent.to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [px, py, pw, ph],
                color: Rgba::from_u8(16, 19, 29, 250).to_linear_array(),
            });
            // Search input box
            overlay_quads.push(QuadInstance {
                rect: [px + 12.0, py + 12.0, pw - 24.0, 34.0],
                color: Rgba::from_u8(26, 30, 44, 255).to_linear_array(),
            });

            let mut search_buf = Buffer::new(&mut self.font_system, Metrics::new(14.0, 20.0));
            search_buf.set_size(&mut self.font_system, Some(pw - 36.0), Some(30.0));
            let prompt_str = if palette.query.is_empty() {
                "> Type a command, theme, or shader...".to_string()
            } else {
                format!("> {}", palette.query)
            };
            let prompt_col = if palette.query.is_empty() {
                theme.ansi[8]
            } else {
                theme.foreground
            };
            search_buf.set_text(
                &mut self.font_system,
                &prompt_str,
                Attrs::new()
                    .family(Family::Monospace)
                    .color(to_glyphon_color(prompt_col)),
                Shaping::Basic,
            );
            search_buf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((
                search_buf,
                px + 20.0,
                py + 19.0,
                Rect {
                    x: px,
                    y: py,
                    w: pw,
                    h: ph,
                },
            ));

            for (idx, item) in items.iter().take(9).enumerate() {
                let iy = py + 56.0 + idx as f32 * 34.0;
                if idx == palette.selected {
                    overlay_quads.push(QuadInstance {
                        rect: [px + 10.0, iy, pw - 20.0, 30.0],
                        color: Rgba::from_u8(46, 58, 92, 230).to_linear_array(),
                    });
                }
                let mut row_buf = Buffer::new(&mut self.font_system, Metrics::new(13.0, 18.0));
                row_buf.set_size(&mut self.font_system, Some(pw - 36.0), Some(28.0));
                let title_col = if idx == palette.selected {
                    theme.accent
                } else {
                    theme.foreground
                };
                row_buf.set_rich_text(
                    &mut self.font_system,
                    [
                        (
                            item.title.as_ref(),
                            Attrs::new()
                                .family(Family::Monospace)
                                .color(to_glyphon_color(title_col)),
                        ),
                        (
                            "  —  ",
                            Attrs::new()
                                .family(Family::Monospace)
                                .color(to_glyphon_color(theme.ansi[8])),
                        ),
                        (
                            item.subtitle.as_ref(),
                            Attrs::new()
                                .family(Family::Monospace)
                                .color(to_glyphon_color(theme.ansi[8])),
                        ),
                    ],
                    Attrs::new().family(Family::Monospace),
                    Shaping::Basic,
                );
                row_buf.shape_until_scroll(&mut self.font_system, false);
                overlay_buffers.push((
                    row_buf,
                    px + 20.0,
                    iy + 6.0,
                    Rect {
                        x: px,
                        y: py,
                        w: pw,
                        h: ph,
                    },
                ));
            }
        }

        // Fuzzy Scrollback Search Overlay (Ctrl+Shift+F)
        if search.open {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            let pw = (sw * 0.68).clamp(420.0, 820.0);
            let items = search.filtered();
            let visible_count = items.len().min(10);
            let ph = 64.0 + visible_count as f32 * 30.0;
            let px = (sw - pw) * 0.5;
            let py = (sh * 0.14).max(38.0);

            overlay_quads.push(QuadInstance {
                rect: [0.0, 0.0, sw, sh],
                color: Rgba::from_u8(6, 6, 14, 150).to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [px - 1.5, py - 1.5, pw + 3.0, ph + 3.0],
                color: theme.cursor.to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [px, py, pw, ph],
                color: Rgba::from_u8(16, 14, 28, 250).to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [px + 12.0, py + 12.0, pw - 24.0, 34.0],
                color: Rgba::from_u8(26, 22, 44, 255).to_linear_array(),
            });

            let mut search_buf = Buffer::new(&mut self.font_system, Metrics::new(14.0, 20.0));
            search_buf.set_size(&mut self.font_system, Some(pw - 36.0), Some(30.0));
            let prompt_str = if search.query.is_empty() {
                "🔍 Fuzzy search scrollback & history... (Enter: jump, Tab: paste)".to_string()
            } else {
                format!("🔍 {}", search.query)
            };
            search_buf.set_text(
                &mut self.font_system,
                &prompt_str,
                Attrs::new()
                    .family(Family::Monospace)
                    .color(to_glyphon_color(if search.query.is_empty() {
                        theme.ansi[8]
                    } else {
                        theme.foreground
                    })),
                Shaping::Basic,
            );
            search_buf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((
                search_buf,
                px + 20.0,
                py + 19.0,
                Rect {
                    x: px,
                    y: py,
                    w: pw,
                    h: ph,
                },
            ));

            for (idx, entry) in items.iter().take(10).enumerate() {
                let iy = py + 54.0 + idx as f32 * 30.0;
                if idx == search.selected {
                    overlay_quads.push(QuadInstance {
                        rect: [px + 10.0, iy, pw - 20.0, 26.0],
                        color: Rgba::from_u8(54, 34, 88, 230).to_linear_array(),
                    });
                }
                let mut row_buf = Buffer::new(&mut self.font_system, Metrics::new(12.5, 18.0));
                row_buf.set_size(&mut self.font_system, Some(pw - 36.0), Some(24.0));
                row_buf.set_text(
                    &mut self.font_system,
                    &entry.text,
                    Attrs::new().family(Family::Monospace).color(to_glyphon_color(
                        if idx == search.selected {
                            theme.cursor
                        } else {
                            theme.foreground
                        },
                    )),
                    Shaping::Basic,
                );
                row_buf.shape_until_scroll(&mut self.font_system, false);
                overlay_buffers.push((
                    row_buf,
                    px + 20.0,
                    iy + 4.0,
                    Rect {
                        x: px,
                        y: py,
                        w: pw,
                        h: ph,
                    },
                ));
            }
        }

        // Smart Package Install Overlay (Ctrl+Shift+I)
        if smart_install.open {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            let pw = (sw * 0.54).clamp(380.0, 640.0);
            let ph = 92.0;
            let px = (sw - pw) * 0.5;
            let py = (sh * 0.18).max(44.0);

            overlay_quads.push(QuadInstance {
                rect: [0.0, 0.0, sw, sh],
                color: Rgba::from_u8(6, 6, 14, 150).to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [px - 1.5, py - 1.5, pw + 3.0, ph + 3.0],
                color: theme.block_success.to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [px, py, pw, ph],
                color: Rgba::from_u8(16, 14, 28, 250).to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [px + 12.0, py + 12.0, pw - 24.0, 34.0],
                color: Rgba::from_u8(26, 22, 44, 255).to_linear_array(),
            });

            let mut pkg_buf = Buffer::new(&mut self.font_system, Metrics::new(14.0, 20.0));
            pkg_buf.set_size(&mut self.font_system, Some(pw - 36.0), Some(30.0));
            let prompt_str = if smart_install.query.is_empty() {
                "📦 Type package/tool name (e.g. ripgrep, bat, jq)...".to_string()
            } else {
                format!("📦 install & add to PATH: {}", smart_install.query)
            };
            pkg_buf.set_text(
                &mut self.font_system,
                &prompt_str,
                Attrs::new()
                    .family(Family::Monospace)
                    .color(to_glyphon_color(if smart_install.query.is_empty() {
                        theme.ansi[8]
                    } else {
                        theme.foreground
                    })),
                Shaping::Basic,
            );
            pkg_buf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((
                pkg_buf,
                px + 20.0,
                py + 19.0,
                Rect {
                    x: px,
                    y: py,
                    w: pw,
                    h: ph,
                },
            ));

            let mut hint_buf = Buffer::new(&mut self.font_system, Metrics::new(11.5, 16.0));
            hint_buf.set_size(&mut self.font_system, Some(pw - 36.0), Some(24.0));
            hint_buf.set_text(
                &mut self.font_system,
                "Uses yay / pacman / apt / cargo / uv / npm & exports ~/.local/bin + ~/.cargo/bin",
                Attrs::new()
                    .family(Family::Monospace)
                    .color(to_glyphon_color(theme.ansi[8])),
                Shaping::Basic,
            );
            hint_buf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((
                hint_buf,
                px + 16.0,
                py + 58.0,
                Rect {
                    x: px,
                    y: py,
                    w: pw,
                    h: ph,
                },
            ));
        }

        // Hivemind sidebar (Ctrl+Shift+H), laid out like Hive's: SPACES,
        // "+ new" / "menu", then AGENTS.
        self.last_hivemind_agent_rects.clear();
        self.last_hivemind_hits.clear();
        self.hivemind_space_list = None;
        self.hivemind_agent_list = None;
        if let Some(hm) = hivemind {
            let sh = self.surface_config.height as f32;
            // Scale with the terminal font, like Hive does in its terminal.
            let ui = (config.font_size / 12.5).max(0.8);
            let sbw = hivemind_sidebar_w();
            let cw = self.cell_w;
            let ui_family = if self.primary_font_family == "monospace" {
                Family::Monospace
            } else {
                Family::Name(&self.primary_font_family)
            };
            let sb_top = 0.0;
            let sb_rect = Rect {
                x: 0.0,
                y: sb_top,
                w: sbw,
                h: (sh - sb_top).max(1.0),
            };
            // Same glass as a pane: theme background over the accent border
            // colour, which also leaves a 1px border on the right.
            overlay_quads.push(QuadInstance {
                rect: [sb_rect.x, sb_rect.y, sb_rect.w, sb_rect.h],
                color: theme.background.to_linear_array(),
            });
            // 1px border on the top and right, as separate strips.
            overlay_quads.push(QuadInstance {
                rect: [sb_rect.x, sb_rect.y, sb_rect.w, 1.0],
                color: theme.border_active.to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [sb_rect.x + sb_rect.w - 1.0, sb_rect.y, 1.0, sb_rect.h],
                color: theme.border_active.to_linear_array(),
            });
            let cursor_row = Rgba { a: 0.45, ..theme.selection };
            let muted = theme.ansi[8];
            let tone_col = |t: Tone| match t {
                Tone::Muted => theme.ansi[8],
                Tone::Working => theme.accent,
                Tone::NeedsYou => theme.ansi[3],
                Tone::Done => theme.block_success,
                Tone::Failed => theme.ansi[1],
            };
            let fs = &mut self.font_system;
            // Text at (x, y); `right` aligns its end to x instead.
            let mut text = |s: &str, x: f32, y: f32, w: f32, col: Rgba, bold: bool, right: bool| {
                let size = config.font_size;
                let mut b = Buffer::new(fs, Metrics::new(size, 18.0 * ui));
                b.set_size(fs, Some(w), Some(20.0 * ui));
                let mut attrs = Attrs::new().family(ui_family).color(to_glyphon_color(col));
                if bold {
                    attrs = attrs.weight(Weight::BOLD);
                }
                b.set_text(fs, s, attrs, Shaping::Advanced);
                if right {
                    for line in b.lines.iter_mut() {
                        line.set_align(Some(glyphon::cosmic_text::Align::Right));
                    }
                }
                b.shape_until_scroll(fs, false);
                overlay_buffers.push((b, x, y, sb_rect));
            };
            let left = 14.0;
            let inner_w = sbw - left - 12.0;
            let line_h = 19.0 * ui.round();
            // The STEEZY header sits above the status line.
            let hdr_h = 132.0;
            let status_top = sh - 30.0 * ui;
            // Lists stop where the header's smallest size would start.
            let bottom = (status_top - hdr_h).max(sb_top + 200.0);
            let scrollbar = |quads: &mut Vec<QuadInstance>, top: f32, h: f32, first: usize, total: usize| {
                if total <= HIVE_LIST_ROWS || h <= 0.0 {
                    return;
                }
                let x = sbw - 6.0;
                quads.push(QuadInstance { rect: [x, top, 3.0, h], color: Rgba { a: 0.25, ..muted }.to_linear_array() });
                let th = (h * HIVE_LIST_ROWS as f32 / total as f32).max(12.0);
                let ty = top + (h - th) * first as f32 / (total - HIVE_LIST_ROWS) as f32;
                quads.push(QuadInstance { rect: [x, ty, 3.0, th], color: theme.accent.to_linear_array() });
            };

            let mut y = sb_top + 14.0;
            text("SPACES", left, y, inner_w, muted, true, false);
            y += line_h * 1.6;

            // SPACES: two lines each, at most about half the height.
            let spaces_bottom = if hm.tree { bottom - line_h * 3.0 } else { sb_top + (bottom - sb_top) * 0.55 };
            let space_first = hm.space_scroll.min(hm.spaces.len().saturating_sub(HIVE_LIST_ROWS));
            let spaces_top = y - 2.0;
            for sp in hm.spaces.iter().skip(space_first).take(HIVE_LIST_ROWS) {
                if y + line_h * 2.0 > spaces_bottom {
                    break;
                }
                let rect = Rect { x: 6.0, y: y - 2.0, w: sbw - 13.0, h: line_h * 2.0 + 2.0 };
                if sp.chosen {
                    overlay_quads.push(QuadInstance {
                        rect: [rect.x, rect.y, rect.w, rect.h],
                        color: cursor_row.to_linear_array(),
                    });
                }
                self.last_hivemind_hits.push((SidebarHit::Space(sp.id), rect));
                text(sp.dot, left, y, 20.0 * ui, tone_col(sp.tone), false, false);
                text(&sp.name, left + 20.0 * ui, y, inner_w - 44.0 * ui, theme.foreground, sp.chosen, false);
                if sp.count > 0 {
                    text(&sp.count.to_string(), left, y, inner_w, muted, false, true);
                }
                text(&sp.branch, left + 20.0 * ui, y + line_h, inner_w - 20.0 * ui, muted, false, false);
                if !sp.git.is_empty() {
                    // After the branch name, like "main ~4".
                    let bx = left + 20.0 * ui + (sp.branch.chars().count() as f32 + 1.0) * cw;
                    text(&sp.git, bx, y + line_h, (inner_w - bx + left).max(30.0), theme.accent, false, false);
                }
                y += line_h * 2.0 + 4.0;
                if hm.tree {
                    // The space's agents, one line each, under it.
                    for a in hm.agents.iter().filter(|a| a.space == sp.id) {
                        if y + line_h > spaces_bottom {
                            break;
                        }
                        let rect = Rect { x: 6.0, y: y - 2.0, w: sbw - 13.0, h: line_h + 2.0 };
                        self.last_hivemind_hits.push((SidebarHit::Session(a.id), rect));
                        if a.shown != Shown::No {
                            overlay_quads.push(QuadInstance {
                                rect: [rect.x + 18.0 * ui, rect.y + 2.0, 2.0, line_h - 2.0],
                                color: if a.shown == Shown::Focused { theme.accent } else { Rgba { a: 0.5, ..theme.accent } }
                                    .to_linear_array(),
                            });
                        }
                        text(a.dot, left + 20.0 * ui, y, 20.0 * ui, tone_col(a.tone), false, false);
                        let col = match (a.shown == Shown::Focused, a.alive) {
                            (true, _) => theme.accent,
                            (false, true) => theme.foreground,
                            (false, false) => muted,
                        };
                        let label = if a.worktree { format!("wt {}", a.detail) } else { a.detail.clone() };
                        text(&label, left + 38.0 * ui, y, inner_w - 62.0 * ui, col, a.shown == Shown::Focused, false);
                        if a.number <= 9 {
                            text(&a.number.to_string(), left, y, inner_w, muted, false, true);
                        }
                        y += line_h + 2.0;
                    }
                }
            }
            let spaces_rect = Rect { x: 0.0, y: spaces_top, w: sbw, h: (y - spaces_top).max(0.0) };
            self.hivemind_space_list = Some(spaces_rect);
            scrollbar(&mut overlay_quads, spaces_rect.y, spaces_rect.h - 4.0, space_first, hm.spaces.len());
            if hm.spaces.is_empty() {
                text("no spaces yet", left + 20.0 * ui, y, inner_w, muted, false, false);
                y += line_h;
            }

            // "+ new" and "menu" on one row, then a rule.
            y += line_h * 0.6;
            let half = (sbw - 12.0) / 2.0;
            let new_rect = Rect { x: 6.0, y: y - 2.0, w: half, h: line_h + 2.0 };
            let menu_rect = Rect { x: 6.0 + half, y: y - 2.0, w: half, h: line_h + 2.0 };
            text("+ new", left, y, half, theme.accent, false, false);
            text("● menu", left, y, inner_w, theme.accent, false, true);
            self.last_hivemind_hits.push((SidebarHit::New, new_rect));
            self.last_hivemind_hits.push((SidebarHit::Menu, menu_rect));
            y += line_h + 6.0;
            overlay_quads.push(QuadInstance {
                rect: [0.0, y, sbw - 1.0, 1.0],
                color: theme.border_inactive.to_linear_array(),
            });
            y += 12.0;

            let flat_agents: &[AgentRow] = if hm.tree { &[] } else { hm.agents };
            if !hm.tree {
                text("AGENTS", left, y, inner_w, muted, true, false);
                y += line_h * 1.6;
            }
            if hm.agents.is_empty() && !hm.tree {
                text("none: run one in a tab", left + 20.0 * ui, y, inner_w, muted, false, false);
                y += line_h;
            }
            let agent_first = hm.agent_scroll.min(flat_agents.len().saturating_sub(HIVE_LIST_ROWS));
            let agents_top = y - 2.0;
            for a in flat_agents.iter().skip(agent_first).take(HIVE_LIST_ROWS) {
                if y + line_h * 2.0 > bottom {
                    break;
                }
                let rect = Rect { x: 6.0, y: y - 2.0, w: sbw - 13.0, h: line_h * 2.0 + 2.0 };
                self.last_hivemind_hits.push((SidebarHit::Session(a.id), rect));
                if a.shown != Shown::No {
                    overlay_quads.push(QuadInstance {
                        rect: [rect.x, rect.y + 2.0, 3.0, line_h],
                        color: if a.shown == Shown::Focused { theme.accent } else { Rgba { a: 0.5, ..theme.accent } }
                            .to_linear_array(),
                    });
                }
                text(a.dot, left, y, 20.0 * ui, tone_col(a.tone), false, false);
                let title_col = match (a.shown == Shown::Focused, a.alive) {
                    (true, _) => theme.accent,
                    (false, true) => theme.foreground,
                    (false, false) => muted,
                };
                text(&a.title, left + 20.0 * ui, y, inner_w - 44.0 * ui, title_col, a.shown == Shown::Focused, false);
                if a.number <= 9 {
                    text(&a.number.to_string(), left, y, inner_w, muted, false, true);
                }
                let mut x2 = left + 20.0 * ui;
                if a.worktree {
                    text("wt", x2, y + line_h, 24.0 * ui, Rgba { a: 0.7, ..theme.accent }, false, false);
                    x2 += 22.5 * ui;
                }
                text(&a.detail, x2, y + line_h, inner_w - (x2 - left), muted, false, false);
                y += line_h * 2.0 + 4.0;
            }

            let agents_rect = Rect { x: 0.0, y: agents_top, w: sbw, h: (y - agents_top).max(0.0) };
            self.hivemind_agent_list = (!flat_agents.is_empty()).then_some(agents_rect);
            scrollbar(&mut overlay_quads, agents_rect.y, agents_rect.h - 4.0, agent_first, flat_agents.len());
            self.hivemind_scroll_max = (
                hm.spaces.len().saturating_sub(HIVE_LIST_ROWS),
                flat_agents.len().saturating_sub(HIVE_LIST_ROWS),
            );

            // Local panes: not in hived, status read from their screens.
            if !hm.local.is_empty() && y + line_h * 2.5 < bottom {
                y += 6.0;
                text("LOCAL · closes with window", left, y, inner_w, muted, true, false);
                y += line_h * 1.4;
                for agent in hm.local.iter() {
                    if y + line_h > bottom {
                        break;
                    }
                    let row_rect = Rect { x: 6.0, y: y - 2.0, w: sbw - 13.0, h: line_h + 2.0 };
                    self.last_hivemind_agent_rects.push((agent.tab_idx, agent.pane_id, row_rect));
                    if agent.focused {
                        overlay_quads.push(QuadInstance {
                            rect: [row_rect.x, row_rect.y, row_rect.w, row_rect.h],
                            color: cursor_row.to_linear_array(),
                        });
                    }
                    let st_col = match agent.status {
                        AgentStatus::Shell => theme.ansi[8],
                        AgentStatus::Working => theme.accent,
                        AgentStatus::NeedsInput => theme.ansi[3],
                        AgentStatus::Done => theme.block_success,
                    };
                    let name = if agent.kind == crate::hivemind::AgentKind::Shell {
                        agent.title.as_str()
                    } else {
                        agent.kind.label()
                    };
                    text(agent.status.glyph(), left, y, 20.0 * ui, st_col, false, false);
                    text(name, left + 20.0 * ui, y, inner_w - 20.0 * ui, theme.foreground, false, false);
                    y += line_h + 3.0;
                }
            }

            // Status line at the bottom, like Hive's.
            let msg = hm.error.unwrap_or(hm.status_line);
            if !msg.is_empty() {
                overlay_quads.push(QuadInstance {
                    rect: [0.0, sh - 26.0 * ui, sbw - 1.0, 1.0],
                    color: theme.border_inactive.to_linear_array(),
                });
                text(
                    msg,
                    left - 4.0,
                    sh - 21.0 * ui,
                    sbw - left - 4.0,
                    if hm.error.is_some() { theme.ansi[1] } else { muted },
                    false,
                    false,
                );
            }

            // The STEEZY header, shrunk to the sidebar's width; it starts
            // right under the lists and fills the room down to the status line.
            {
                let hdr_top = (y + 14.0).min(bottom);
                overlay_quads.push(QuadInstance {
                    rect: [0.0, hdr_top, sbw - 1.0, 1.0],
                    color: theme.border_inactive.to_linear_array(),
                });
                let art: [(&str, (u8, u8, u8)); 6] = [
                    ("███████╗████████╗███████╗███████╗███████╗██╗   ██╗", (92, 238, 255)),
                    ("██╔════╝╚══██╔══╝██╔════╝██╔════╝╚══███╔╝╚██╗ ██╔╝", (120, 210, 255)),
                    ("███████╗   ██║   █████╗  █████╗    ███╔╝  ╚████╔╝ ", (160, 180, 255)),
                    ("╚════██║   ██║   ██╔══╝  ██╔══╝   ███╔╝    ╚██╔╝  ", (195, 145, 250)),
                    ("███████║   ██║   ███████╗███████╗███████╗   ██║   ", (235, 110, 210)),
                    ("╚══════╝   ╚═╝   ╚══════╝╚══════╝╚══════╝   ╚═╝   ", (255, 77, 157)),
                ];
                // Monospace cells are about 0.6em wide; fit 50 of them.
                let avail = sbw - left * 2.0;
                let art_size = (avail / (50.0 * 0.6)).clamp(5.0, 11.5);
                let art_lh = art_size * 1.17;
                let mut hy = hdr_top + 10.0;
                for (line, (r, g, b)) in art.iter() {
                    let mut lbuf = Buffer::new(fs, Metrics::new(art_size, art_lh));
                    lbuf.set_size(fs, Some(sbw), Some(art_lh + 2.0));
                    lbuf.set_text(
                        fs,
                        line,
                        Attrs::new().family(Family::Monospace).color(to_glyphon_color(Rgba::from_u8(*r, *g, *b, 255))),
                        Shaping::Basic,
                    );
                    lbuf.shape_until_scroll(fs, false);
                    overlay_buffers.push((lbuf, left, hy, sb_rect));
                    hy += art_lh;
                }
                hy += 6.0;
                // Small text, sized from the terminal font.
                let small_size = config.font_size.max(12.0);
                let small = |s: &str, col: Rgba, y: f32, fs: &mut glyphon::FontSystem, out: &mut Vec<_>| {
                    let mut b = Buffer::new(fs, Metrics::new(small_size, small_size * 1.25));
                    b.set_size(fs, Some(avail + 10.0), Some(small_size * 1.5));
                    b.set_text(fs, s, Attrs::new().family(Family::Monospace).color(to_glyphon_color(col)), Shaping::Basic);
                    b.shape_until_scroll(fs, false);
                    out.push((b, left, y, sb_rect));
                };
                let info = format!("GPU Native · {} · {}", config.shader.label(), theme.name);
                small(&info, theme.accent, hy, fs, &mut overlay_buffers);
                hy += small_size * 1.5;
                hy += 8.0;
                // HOTKEYS: a header that folds the list away.
                let collapsed = config.hotkeys_collapsed;
                let head = if collapsed { "HOTKEYS  +" } else { "HOTKEYS  -" };
                small(head, theme.accent, hy, fs, &mut overlay_buffers);
                self.last_hivemind_hits.push((
                    SidebarHit::Hotkeys,
                    Rect { x: 6.0, y: hy - 3.0, w: sbw - 13.0, h: small_size * 1.5 + 4.0 },
                ));
                hy += small_size * 1.5;
                // Hotkeys, as many as fit, in groups.
                let keys_col = Rgba { a: 0.8, ..theme.foreground };
                let groups: [(&str, &[(&str, &str)]); 5] = [
                    ("HIVEMIND", &[
                        ("Alt+1-9", "focus agent"),
                        ("Alt+↑↓", "space"),
                        ("Alt+←→", "tab"),
                        ("Ctrl+Sh+H", "hivemind"),
                        ("Ctrl+Sh+A", "take control"),
                    ]),
                    ("TABS & PANES", &[
                        ("Ctrl+Sh+T", "new tab"),
                        ("Ctrl+Sh+Tab", "next tab"),
                        ("Ctrl+Sh+D/E", "split"),
                        ("Ctrl+Sh+]", "next pane"),
                        ("Alt+arrows", "move panes"),
                        ("Ctrl+Sh+W", "close pane"),
                    ]),
                    ("CLIPBOARD", &[
                        ("Ctrl+Sh+C/V", "copy/paste"),
                        ("Super+C/V", "copy/paste"),
                    ]),
                    ("TOOLS", &[
                        ("Ctrl+Sh+P", "palette"),
                        ("Ctrl+Sh+F", "search"),
                        ("Ctrl+Sh+I", "smart install"),
                        ("Ctrl+Sh+G", "browser"),
                        ("Ctrl+Sh+S", "next shader"),
                    ]),
                    ("VIEW", &[
                        ("Ctrl+ =/-", "font size"),
                        ("Ctrl+0", "font reset"),
                    ]),
                ];
                let row_h = small_size * 1.3;
                let key_w = 12.0 * small_size * 0.6;
                let limit = status_top - 4.0;
                'groups: for (title, rows) in groups.iter() {
                    if collapsed || hy + row_h * 2.0 > limit {
                        break;
                    }
                    hy += 4.0;
                    small(title, muted, hy, fs, &mut overlay_buffers);
                    hy += row_h;
                    for (key, what) in rows.iter() {
                        if hy + row_h > limit {
                            break 'groups;
                        }
                        small(key, theme.accent, hy, fs, &mut overlay_buffers);
                        let mut b = Buffer::new(fs, Metrics::new(small_size, small_size * 1.25));
                        b.set_size(fs, Some((avail - key_w).max(40.0)), Some(small_size * 1.5));
                        b.set_text(fs, what, Attrs::new().family(Family::Monospace).color(to_glyphon_color(keys_col)), Shaping::Basic);
                        b.shape_until_scroll(fs, false);
                        overlay_buffers.push((b, left + key_w, hy, sb_rect));
                        hy += row_h;
                    }
                }
            }

        }

        // Spatial Workspace Overview (Ctrl+Shift+Space)
        self.last_overview_rects.clear();
        if let Some(cards) = overview_cards {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            overlay_quads.push(QuadInstance {
                rect: [0.0, TAB_BAR_H, sw, (sh - TAB_BAR_H).max(1.0)],
                color: Rgba::from_u8(8, 7, 14, 232).to_linear_array(),
            });

            let cols = if cards.len() <= 1 {
                1
            } else if cards.len() <= 4 {
                2
            } else {
                3
            };
            let rows = cards.len().div_ceil(cols).max(1);
            let pad = 22.0;
            let card_w = ((sw - pad * (cols as f32 + 1.0)) / cols as f32).max(160.0);
            let card_h = (((sh - TAB_BAR_H) - pad * (rows as f32 + 1.0)) / rows as f32).max(120.0);

            for (i, card) in cards.iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                let cx = pad + col as f32 * (card_w + pad);
                let cy = TAB_BAR_H + pad + row as f32 * (card_h + pad);
                let crect = Rect {
                    x: cx,
                    y: cy,
                    w: card_w,
                    h: card_h,
                };
                self.last_overview_rects.push((card.tab_idx, crect));

                let border = if card.active {
                    theme.accent
                } else {
                    theme.border_inactive
                };
                push_framed(&mut overlay_quads, [cx - 1.5, cy - 1.5, card_w + 3.0, card_h + 3.0], 1.5, border, theme.background);

                let dot = match card.status {
                    BlockStatus::Prompting => theme.accent,
                    BlockStatus::Running => theme.block_running,
                    BlockStatus::Finished(0) => theme.block_success,
                    BlockStatus::Finished(_) => theme.block_error,
                };
                overlay_quads.push(QuadInstance {
                    rect: [cx + 12.0, cy + 14.0, 8.0, 8.0],
                    color: dot.to_linear_array(),
                });

                let mut title_buf = Buffer::new(&mut self.font_system, Metrics::new(14.0, 20.0));
                title_buf.set_size(&mut self.font_system, Some(card_w - 38.0), Some(24.0));
                title_buf.set_text(
                    &mut self.font_system,
                    &format!("{}  {}", card.tab_idx + 1, card.title),
                    Attrs::new()
                        .family(Family::Monospace)
                        .weight(Weight::BOLD)
                        .color(to_glyphon_color(theme.foreground)),
                    Shaping::Basic,
                );
                title_buf.shape_until_scroll(&mut self.font_system, false);
                overlay_buffers.push((title_buf, cx + 28.0, cy + 8.0, crect));

                let preview = card.preview_lines.join("\n");
                let mut pbuf = Buffer::new(&mut self.font_system, Metrics::new(11.5, 16.0));
                pbuf.set_size(&mut self.font_system, Some(card_w - 24.0), Some(card_h - 46.0));
                pbuf.set_text(
                    &mut self.font_system,
                    &preview,
                    Attrs::new()
                        .family(Family::Monospace)
                        .color(to_glyphon_color(theme.ansi[7])),
                    Shaping::Basic,
                );
                pbuf.shape_until_scroll(&mut self.font_system, false);
                overlay_buffers.push((pbuf, cx + 12.0, cy + 36.0, crect));
            }
        }

        // Fading Toast HUD (bottom-right)
        if let Some((msg, alpha)) = toast {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            let tw = (msg.len() as f32 * 8.0 + 24.0).clamp(140.0, 420.0);
            let th = 28.0;
            let tx = (sw - tw - 16.0).max(12.0);
            let ty = (sh - th - 16.0).max(TAB_BAR_H + 8.0);
            let mut border = theme.accent;
            border.a *= alpha;
            let mut bg = Rgba::from_u8(16, 14, 28, 240);
            bg.a *= alpha;
            let mut fg = theme.foreground;
            fg.a *= alpha;

            overlay_quads.push(QuadInstance {
                rect: [tx - 1.0, ty - 1.0, tw + 2.0, th + 2.0],
                color: border.to_linear_array(),
            });
            overlay_quads.push(QuadInstance {
                rect: [tx, ty, tw, th],
                color: bg.to_linear_array(),
            });
            let mut tbuf = Buffer::new(&mut self.font_system, Metrics::new(12.5, 18.0));
            tbuf.set_size(&mut self.font_system, Some(tw - 16.0), Some(22.0));
            tbuf.set_text(
                &mut self.font_system,
                msg,
                Attrs::new()
                    .family(Family::Monospace)
                    .color(to_glyphon_color(fg)),
                Shaping::Basic,
            );
            tbuf.shape_until_scroll(&mut self.font_system, false);
            overlay_buffers.push((
                tbuf,
                tx + 10.0,
                ty + 5.0,
                Rect {
                    x: tx,
                    y: ty,
                    w: tw,
                    h: th,
                },
            ));
        }

        // Prepare glyphon text areas
        let cached_iter = active_pane_ids
            .iter()
            .filter_map(|id| self.cached_panes.get(id))
            .flat_map(|c| c.buffers.iter());
        let term_areas: Vec<TextArea> = editor_buffers
            .iter()
            .chain(cached_iter)
            .map(|(buf, left, top, rect)| TextArea {
                buffer: buf,
                left: *left,
                top: *top,
                scale: 1.0,
                bounds: TextBounds {
                    left: rect.x as i32,
                    top: rect.y as i32,
                    right: (rect.x + rect.w) as i32,
                    bottom: (rect.y + rect.h) as i32,
                },
                default_color: to_glyphon_color(theme.foreground),
                custom_glyphs: &[],
            })
            .collect();

        let _ = self.text_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            term_areas,
            &mut self.swash_cache,
        );

        // Right-click menu (top layer)
        let mut menu_quads: Vec<QuadInstance> = Vec::new();
        let mut menu_buffers: Vec<(Buffer, f32, f32, Rect)> = Vec::new();
        self.last_menu_rects.clear();
        if let Some(sp) = splash {
            self.draw_splash(sp, theme, hivemind.is_some(), &mut menu_quads, &mut menu_buffers);
        }
        if let Some(m) = menu {
            let sw = self.surface_config.width as f32;
            let sh = self.surface_config.height as f32;
            let item_h = 24.0;
            let longest = m.items.iter().map(|i| i.chars().count()).max().unwrap_or(4);
            let mw = (longest as f32 * 7.6 + 28.0).max(150.0);
            let mh = item_h * m.items.len() as f32 + 8.0;
            let mx = m.x.min(sw - mw - 4.0).max(4.0);
            let my = m.y.min(sh - mh - 4.0).max(4.0);
            menu_quads.push(QuadInstance {
                rect: [mx - 1.0, my - 1.0, mw + 2.0, mh + 2.0],
                color: theme.border_active.to_linear_array(),
            });
            menu_quads.push(QuadInstance {
                rect: [mx, my, mw, mh],
                color: Rgba { a: 1.0, ..theme.background }.to_linear_array(),
            });
            let (cx, cy) = (self.last_cursor_px.0, self.last_cursor_px.1);
            for (i, item) in m.items.iter().enumerate() {
                let r = Rect {
                    x: mx + 4.0,
                    y: my + 4.0 + i as f32 * item_h,
                    w: mw - 8.0,
                    h: item_h,
                };
                if r.contains(cx, cy) {
                    menu_quads.push(QuadInstance {
                        rect: [r.x, r.y, r.w, r.h],
                        color: Rgba { a: 0.9, ..theme.selection }.to_linear_array(),
                    });
                }
                let mut b = Buffer::new(&mut self.font_system, Metrics::new(12.5, 18.0));
                b.set_size(&mut self.font_system, Some(r.w - 12.0), Some(20.0));
                b.set_text(
                    &mut self.font_system,
                    item,
                    Attrs::new()
                        .family(Family::Monospace)
                        .color(to_glyphon_color(theme.foreground)),
                    Shaping::Advanced,
                );
                b.shape_until_scroll(&mut self.font_system, false);
                menu_buffers.push((b, r.x + 8.0, r.y + 3.0, r));
                self.last_menu_rects.push(r);
            }
        }
        let menu_areas: Vec<TextArea> = menu_buffers
            .iter()
            .map(|(buf, left, top, rect)| TextArea {
                buffer: buf,
                left: *left,
                top: *top,
                scale: 1.0,
                bounds: TextBounds {
                    left: rect.x as i32,
                    top: rect.y as i32,
                    right: (rect.x + rect.w) as i32,
                    bottom: (rect.y + rect.h) as i32,
                },
                default_color: to_glyphon_color(theme.foreground),
                custom_glyphs: &[],
            })
            .collect();
        let _ = self.menu_text_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.menu_atlas,
            &self.viewport,
            menu_areas,
            &mut self.swash_cache,
        );
        let menu_inst_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("menu-quads"),
                contents: bytemuck::cast_slice(if menu_quads.is_empty() {
                    &[QuadInstance { rect: [0.0; 4], color: [0.0; 4] }][..]
                } else {
                    &menu_quads[..]
                }),
                usage: wgpu::BufferUsages::VERTEX,
            });

        let overlay_areas: Vec<TextArea> = overlay_buffers
            .iter()
            .map(|(buf, left, top, rect)| TextArea {
                buffer: buf,
                left: *left,
                top: *top,
                scale: 1.0,
                bounds: TextBounds {
                    left: rect.x as i32,
                    top: rect.y as i32,
                    right: (rect.x + rect.w) as i32,
                    bottom: (rect.y + rect.h) as i32,
                },
                default_color: to_glyphon_color(theme.foreground),
                custom_glyphs: &[],
            })
            .collect();

        let _ = self.overlay_text_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.overlay_atlas,
            &self.viewport,
            overlay_areas,
            &mut self.swash_cache,
        );

        let bg_inst_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("bg-quads"),
                contents: bytemuck::cast_slice(&bg_quads),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let overlay_inst_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("overlay-quads"),
                contents: bytemuck::cast_slice(&overlay_quads),
                usage: wgpu::BufferUsages::VERTEX,
            });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("steezy-encoder"),
            });

        // Pass 1a: Backgrounds + Terminal Text -> scene_view
        let clear_lin = theme.background.to_linear_array();
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene-pass-1a"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scene_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear_lin[0] as f64,
                            g: clear_lin[1] as f64,
                            b: clear_lin[2] as f64,
                            a: clear_lin[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            if !bg_quads.is_empty() {
                pass.set_pipeline(&self.quad_pipeline);
                pass.set_bind_group(0, &self.screen_bind_group, &[]);
                pass.set_vertex_buffer(0, self.quad_vertex_buf.slice(..));
                pass.set_vertex_buffer(1, bg_inst_buf.slice(..));
                pass.draw(0..6, 0..bg_quads.len() as u32);
            }

            if !image_draws.is_empty() {
                pass.set_pipeline(&self.image_pipeline);
                for bg in &image_draws {
                    pass.set_bind_group(0, bg, &[]);
                    pass.draw(0..6, 0..1);
                }
            }

            let _ = self
                .text_renderer
                .render(&self.atlas, &self.viewport, &mut pass);
        }

        // Pass 1b: HUD & Command Palette Overlay -> scene_view
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene-pass-1b"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scene_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            if !overlay_quads.is_empty() {
                pass.set_pipeline(&self.quad_pipeline);
                pass.set_bind_group(0, &self.screen_bind_group, &[]);
                pass.set_vertex_buffer(0, self.quad_vertex_buf.slice(..));
                pass.set_vertex_buffer(1, overlay_inst_buf.slice(..));
                pass.draw(0..6, 0..overlay_quads.len() as u32);
            }

            let _ = self
                .overlay_text_renderer
                .render(&self.overlay_atlas, &self.viewport, &mut pass);
        }

        // Pass 1c: right-click menu on top of everything -> scene_view
        if !menu_quads.is_empty() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene-pass-1c"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scene_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.quad_pipeline);
            pass.set_bind_group(0, &self.screen_bind_group, &[]);
            pass.set_vertex_buffer(0, self.quad_vertex_buf.slice(..));
            pass.set_vertex_buffer(1, menu_inst_buf.slice(..));
            pass.draw(0..6, 0..menu_quads.len() as u32);
            let _ = self
                .menu_text_renderer
                .render(&self.menu_atlas, &self.viewport, &mut pass);
        }

        // Pass 2: Post-process WGSL shader -> swapchain
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post-process-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swap_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            let active_preset = if screensaver_active {
                ShaderPreset::Screensaver
            } else {
                config.shader
            };
            let pipeline = self
                .post_pipelines
                .get(&active_preset)
                .or_else(|| self.post_pipelines.get(&ShaderPreset::Clean))
                .expect("post pipeline exists");
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.post_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }

        self.queue.submit(Some(encoder.finish()));
        frame.present();
        self.atlas.trim();
        self.overlay_atlas.trim();
        self.menu_atlas.trim();
    }
}

fn create_scene_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene-texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn create_post_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    scene_view: &wgpu::TextureView,
    scene_sampler: &wgpu::Sampler,
    uniform_buf: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("post-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(scene_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(scene_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: uniform_buf.as_entire_binding(),
            },
        ],
    })
}

impl Renderer {
    /// "Welcome to the hivemind": honeycomb, shimmering HIVEMIND letters, a
    /// buzzing bee and live stats, centred over the terminal area.
    fn draw_splash(
        &mut self,
        sp: &SplashView<'_>,
        theme: &Theme,
        sidebar: bool,
        quads: &mut Vec<QuadInstance>,
        bufs: &mut Vec<(Buffer, f32, f32, Rect)>,
    ) {
        let sw = self.surface_config.width as f32;
        let sh = self.surface_config.height as f32;
        let left = if sidebar { hivemind_sidebar_w() } else { 0.0 };
        let a = sp.alpha.clamp(0.0, 1.0);
        // Fills most of the terminal area; pops in slightly larger, then settles.
        let avail_w = (sw - left - 32.0).max(200.0);
        let avail_h = (sh - TAB_BAR_H - 32.0).max(200.0);
        let fit = (avail_w * 0.9 / (7.5 * 76.0)).min(avail_h * 0.9 / (15.0 * 19.0));
        let scale = fit.clamp(0.8, 3.2);
        let pop = scale * (1.0 + 0.06 * (1.0 - (sp.t / 0.35).min(1.0)).powi(2));
        let char_w = 7.5 * pop;
        let line_h = 15.0 * pop;
        let box_w = (char_w * 76.0).min(sw - left - 16.0);
        let box_h = line_h * 19.0;
        let bx = left + ((sw - left) - box_w) / 2.0;
        let by = (TAB_BAR_H + (sh - TAB_BAR_H - box_h) / 2.0).max(TAB_BAR_H + 8.0);
        let rect = Rect { x: bx, y: by, w: box_w, h: box_h };

        let honey = Rgba::from_u8(255, 196, 46, 255);
        let amber = Rgba::from_u8(255, 132, 24, 255);
        let fade = |c: Rgba| Rgba { a: c.a * a, ..c };

        // Backdrop with a glowing border that breathes.
        quads.push(QuadInstance {
            rect: [bx - 3.0, by - 3.0, box_w + 6.0, box_h + 6.0],
            color: fade(honey).to_linear_array(),
        });
        quads.push(QuadInstance {
            rect: [bx, by, box_w, box_h],
            color: fade(Rgba { a: 0.96, ..theme.background }).to_linear_array(),
        });

        let font_size = 12.5 * pop;
        let mut line = |spans: Vec<(String, Rgba)>, x: f32, y: f32, bold: bool| {
            let fs = &mut self.font_system;
            let mut b = Buffer::new(fs, Metrics::new(font_size, line_h));
            b.set_size(fs, Some(box_w), Some(line_h + 4.0));
            let base = Attrs::new().family(Family::Monospace);
            let base = if bold { base.weight(Weight::BOLD) } else { base };
            b.set_rich_text(
                fs,
                spans.iter().map(|(t, c)| (t.as_str(), base.color(to_glyphon_color(fade(*c))))),
                base,
                Shaping::Advanced,
            );
            b.shape_until_scroll(fs, false);
            bufs.push((b, x, y, rect));
        };
        let centered_x = |len: usize| bx + (box_w - len as f32 * char_w) / 2.0;

        // Honeycomb above and below; cells light up at random and pulse.
        let cols = ((box_w - 16.0) / char_w) as usize;
        let comb_row = |row: usize, flip: bool| -> Vec<(String, Rgba)> {
            let src: Vec<char> = SPLASH_COMB[row % 4].chars().take(cols).collect();
            src.chunks(3)
                .enumerate()
                .map(|(i, ch)| {
                    let cell = (i / 2) as f32 + row as f32 * 17.0 + if flip { 101.0 } else { 0.0 };
                    // Fixed pattern and fixed colours: no time-based shifting.
                    let lit = splash_hash(cell * 12.9) > 0.72;
                    let col = if lit {
                        if splash_hash(cell * 3.1) > 0.5 { honey } else { amber }
                    } else {
                        theme.ansi[8]
                    };
                    (ch.iter().collect::<String>(), col)
                })
                .collect()
        };
        let mut y = by + line_h * 0.7;
        for r in 0..2 {
            line(comb_row(r, false), bx + 8.0, y, false);
            y += line_h;
        }

        // The bee, buzzing along a wobbly path above the letters.
        let span = box_w - 80.0;
        let bee_x = bx + 30.0 + (sp.t * 0.45).fract() * span;
        let bee_y = y + 2.0 * pop + (sp.t * 9.0).sin() * 4.0 * pop;
        let wing = if (sp.t * 20.0) as i32 % 2 == 0 { "~" } else { "=" };
        line(
            vec![
                (format!("{wing}{wing}"), theme.ansi[8]),
                ("(".into(), theme.foreground),
                ("@".into(), honey),
                (")>".into(), theme.foreground),
            ],
            bee_x,
            bee_y,
            true,
        );
        y += line_h * 1.3;

        // HIVEMIND, with a diagonal shimmer sweeping honey -> accent.
        let art_x = centered_x(SPLASH_ART[0].chars().count());
        for (row, art) in SPLASH_ART.iter().enumerate() {
            let chars: Vec<char> = art.chars().collect();
            let spans = chars
                .chunks(2)
                .enumerate()
                .map(|(i, ch)| {
                    // Static left-to-right gradient: mint -> cyan -> lime -> honey,
                    // with the base row in tan -> amber. Never animates.
                    let x = (i * 2) as f32 / chars.len().max(1) as f32;
                    let col = if row >= 4 {
                        gradient(&[(0.0, Rgba::from_u8(200, 188, 140, 255)), (0.5, Rgba::from_u8(200, 188, 140, 255)), (0.62, Rgba::from_u8(240, 150, 60, 255)), (1.0, amber)], x)
                    } else {
                        gradient(&[(0.0, Rgba::from_u8(180, 240, 170, 255)), (0.28, Rgba::from_u8(110, 250, 255, 255)), (0.45, Rgba::from_u8(140, 250, 220, 255)), (0.6, Rgba::from_u8(200, 235, 150, 255)), (0.8, Rgba::from_u8(255, 214, 70, 255)), (1.0, honey)], x)
                    };
                    (ch.iter().collect::<String>(), col)
                })
                .collect();
            line(spans, art_x, y, true);
            y += line_h;
        }
        y += line_h * 0.6;

        // Typed-out tagline.
        let tag = "W E L C O M E   T O   T H E   H I V E M I N D";
        let shown = ((sp.t / 0.9) * tag.len() as f32).min(tag.len() as f32) as usize;
        let mut typed: String = tag.chars().take(shown).collect();
        if shown < tag.len() && (sp.t * 8.0) as i32 % 2 == 0 {
            typed.push('▌');
        }
        line(vec![(typed, theme.foreground)], centered_x(tag.len()), y, true);
        y += line_h * 1.5;
        line(vec![(sp.stats.to_string(), honey)], centered_x(sp.stats.chars().count()), y, false);
        y += line_h;
        line(vec![(sp.daemon.to_string(), theme.ansi[8])], centered_x(sp.daemon.chars().count()), y, false);
        y += line_h * 1.3;
        let hint = "click a space · + new for a fresh one · Ctrl+Shift+A takes control";
        line(vec![(hint.to_string(), theme.ansi[8])], centered_x(hint.chars().count()), y, false);
        y += line_h * 1.1;
        for r in 2..4 {
            line(comb_row(r, true), bx + 8.0, y, false);
            y += line_h;
        }
    }
}

fn gradient(stops: &[(f32, Rgba)], x: f32) -> Rgba {
    let x = x.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if x <= b {
            let t = if b > a { (x - a) / (b - a) } else { 0.0 };
            return mix(ca, cb, t);
        }
    }
    stops.last().map(|s| s.1).unwrap_or(Rgba::from_u8(255, 255, 255, 255))
}

/// A filled box with a border drawn as four edge strips. Never paint the
/// border as a full rect under a translucent fill: blending happens in linear
/// light, so even 4% of a bright border shows through and washes dark
/// backgrounds out.
fn push_framed(quads: &mut Vec<QuadInstance>, r: [f32; 4], t: f32, border: Rgba, fill: Rgba) {
    let [x, y, w, h] = r;
    quads.push(QuadInstance { rect: [x + t, y + t, (w - 2.0 * t).max(0.0), (h - 2.0 * t).max(0.0)], color: fill.to_linear_array() });
    let b = border.to_linear_array();
    quads.push(QuadInstance { rect: [x, y, w, t], color: b });
    quads.push(QuadInstance { rect: [x, y + h - t, w, t], color: b });
    quads.push(QuadInstance { rect: [x, y + t, t, (h - 2.0 * t).max(0.0)], color: b });
    quads.push(QuadInstance { rect: [x + w - t, y + t, t, (h - 2.0 * t).max(0.0)], color: b });
}

fn to_glyphon_color(c: Rgba) -> GlyphonColor {
    GlyphonColor::rgba(
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8,
        (c.a * 255.0).round() as u8,
    )
}

fn hash_pane_snapshot(
    snap: &PaneSnapshot,
    rect: Rect,
    font_size: f32,
    shake_offset: [f32; 2],
    theme_name: &str,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    snap.rows.hash(&mut h);
    rect.x.to_bits().hash(&mut h);
    rect.y.to_bits().hash(&mut h);
    rect.w.to_bits().hash(&mut h);
    rect.h.to_bits().hash(&mut h);
    font_size.to_bits().hash(&mut h);
    shake_offset[0].to_bits().hash(&mut h);
    shake_offset[1].to_bits().hash(&mut h);
    theme_name.hash(&mut h);
    for c in &snap.cells {
        c.col.hash(&mut h);
        c.row.hash(&mut h);
        c.ch.hash(&mut h);
        c.fg.r.to_bits().hash(&mut h);
        c.fg.g.to_bits().hash(&mut h);
        c.fg.b.to_bits().hash(&mut h);
        c.bg.map(|b| (b.r.to_bits(), b.g.to_bits(), b.b.to_bits(), b.a.to_bits())).hash(&mut h);
        c.bold.hash(&mut h);
        c.italic.hash(&mut h);
        c.underline.hash(&mut h);
    }
    h.finish()
}

fn block_element_rect(ch: char, x: f32, y: f32, w: f32, h: f32) -> Option<(f32, f32, f32, f32, f32)> {
    match ch {
        '▀' => Some((x, y, w, h * 0.5, 1.0)),
        '▄' => Some((x, y + h * 0.5, w, h * 0.5, 1.0)),
        '█' => Some((x, y, w, h, 1.0)),
        '▌' => Some((x, y, w * 0.5, h, 1.0)),
        '▐' => Some((x + w * 0.5, y, w * 0.5, h, 1.0)),
        '░' => Some((x, y, w, h, 0.25)),
        '▒' => Some((x, y, w, h, 0.50)),
        '▓' => Some((x, y, w, h, 0.75)),
        _ => None,
    }
}

/// Draw crisp GPU-native box-drawing lines so TUI borders (`btop`, `lazygit`, `tmux`) have zero gaps.
fn emit_box_drawing_quads(
    ch: char,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
    out: &mut Vec<QuadInstance>,
) -> bool {
    // (left, right, up, down, thickness)
    let (l, r, u, d, t) = match ch {
        '─' => (true, true, false, false, 1.5),
        '━' => (true, true, false, false, 3.0),
        '│' => (false, false, true, true, 1.5),
        '┃' => (false, false, true, true, 3.0),
        '┌' | '╭' => (false, true, false, true, 1.5),
        '┏' => (false, true, false, true, 3.0),
        '┐' | '╮' => (true, false, false, true, 1.5),
        '┓' => (true, false, false, true, 3.0),
        '└' | '╰' => (false, true, true, false, 1.5),
        '┗' => (false, true, true, false, 3.0),
        '┘' | '╯' => (true, false, true, false, 1.5),
        '┛' => (true, false, true, false, 3.0),
        '├' => (false, true, true, true, 1.5),
        '┣' => (false, true, true, true, 3.0),
        '┤' => (true, false, true, true, 1.5),
        '┫' => (true, false, true, true, 3.0),
        '┬' => (true, true, false, true, 1.5),
        '┳' => (true, true, false, true, 3.0),
        '┴' => (true, true, true, false, 1.5),
        '┻' => (true, true, true, false, 3.0),
        '┼' => (true, true, true, true, 1.5),
        '╋' => (true, true, true, true, 3.0),
        _ => return false,
    };

    let cx = x + (w - t) * 0.5;
    let cy = y + (h - t) * 0.5;
    if l {
        out.push(QuadInstance {
            rect: [x, cy, cx + t - x, t],
            color,
        });
    }
    if r {
        out.push(QuadInstance {
            rect: [cx, cy, x + w - cx, t],
            color,
        });
    }
    if u {
        out.push(QuadInstance {
            rect: [cx, y, t, cy + t - y],
            color,
        });
    }
    if d {
        out.push(QuadInstance {
            rect: [cx, cy, t, y + h - cy],
            color,
        });
    }
    true
}

fn find_custom_font_for_char(
    font_system: &mut FontSystem,
    faces: &[(fontdb::ID, String)],
    ch: char,
) -> Option<usize> {
    for (idx, (id, _)) in faces.iter().enumerate() {
        if let Some(font) = font_system.get_font(*id) {
            if font.as_swash().charmap().map(ch) != 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn measure_cell(
    font_system: &mut FontSystem,
    family_name: &str,
    font_size: f32,
    line_height: f32,
) -> (f32, f32) {
    let ch = (font_size * line_height).ceil();
    let mut buf = Buffer::new(font_system, Metrics::new(font_size, ch));
    let fam = if family_name == "monospace" {
        Family::Monospace
    } else {
        Family::Name(family_name)
    };
    buf.set_text(
        font_system,
        "MMMMMMMMMM",
        Attrs::new().family(fam),
        Shaping::Advanced,
    );
    buf.shape_until_scroll(font_system, false);
    let cw = buf
        .layout_runs()
        .next()
        .map(|r| r.line_w / 10.0)
        .filter(|w| *w > 1.0)
        .unwrap_or(font_size * 0.6);
    (cw, ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_uniforms_matches_wgsl_alignment() {
        assert_eq!(std::mem::size_of::<PostUniforms>(), 64);
    }

    #[test]
    fn physics_cursor_converges_to_target() {
        let mut c = PhysicsCursor::default();
        c.step(0.0, 0.0, 0.016, true);
        for _ in 0..120 {
            c.step(100.0, 50.0, 0.016, true);
        }
        assert!((c.x - 100.0).abs() < 0.5);
        assert!((c.y - 50.0).abs() < 0.5);
    }
}
