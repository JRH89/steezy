# Shader Pipeline (`wgpu` + WGSL)

## Two-Pass Architecture
1. **Pass 1 — Scene Pass (Offscreen `Rgba16Float` / `Bgra8UnormSrgb` texture):**
   - Renders pane backgrounds, command-block gutter accents, selection highlights, `glyphon` terminal text, physics cursor quad + trail, and the Command Palette overlay.
2. **Pass 2 — Post-Process Pass (Swapchain surface):**
   - Fullscreen triangle sampling the Pass 1 texture with a uniform buffer (`ShaderUniforms`).

## `ShaderUniforms` (16-byte aligned for WGSL)
```wgsl
struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    dt: f32,
    cursor_pos: vec2<f32>,     // normalized 0..1
    cursor_vel: vec2<f32>,
    keystroke_pulse: f32,      // decays 1.0 -> 0.0 on keypress
    error_pulse: f32,          // decays 1.0 -> 0.0 on non-zero exit
    success_pulse: f32,        // decays 1.0 -> 0.0 on zero exit
    _pad: f32,
};
```

## Built-in Presets
1. `clean` — Crisp passthrough with subtle cursor glow
2. `crt` — Subtle curvature, scanlines, chromatic aberration, phosphor vignette
3. `neon_bloom` — Soft glow around bright/colored terminal glyphs + reactive cursor aura
4. `cyber_pulse` — Subtle vignette that pulses on keypress and flashes a soft edge tint on command failure/success
