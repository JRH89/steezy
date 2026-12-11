# steezy Design Specification

**Date:** 2026-12-10
**Status:** Approved for implementation

## Intent & Why
Build **steezy**, a native, GPU-accelerated terminal emulator that matches Ghostty's native speed and minimalism while beating it on visual flair, interactivity, and workflow ergonomics:
1. **Reactive WGSL Shader Pipeline** (physics cursor, keystroke/exit-code reactive pulses, hot-swappable CRT/Bloom/Cyber presets).
2. **Command Blocks** (OSC 133 + heuristic tracking, status gutter, duration, block navigation/copy).
3. **Native Pane Splits + Command Palette HUD** (`Ctrl+Shift+P` fuzzy overlay for themes, shaders, splits, config).

## Constraints & Non-Goals
- **No WebView / No Tauri / No Electron.** Pure native Rust + `winit` + `wgpu`.
- **Non-goal (MVP):** Custom font rasterizer from scratch (use `glyphon` / `cosmic-text`), full tmux-style network daemon (save for Phase 3).

## Approach Selected
**Native Rust + `wgpu` + `alacritty_terminal` + `glyphon` + `winit`**.
- `alacritty_terminal` provides battle-tested VT/xterm emulation and PTY management.
- `wgpu` renders a two-pass pipeline: Scene (backgrounds, blocks, text, physics cursor, palette) -> Post-process WGSL shader.
- `glyphon` handles fast GPU glyph atlas caching and text shaping.

## Verification Plan
- Unit tests for `config`, `blocks` (OSC 133 state transitions & exit codes), `pane` (split tree operations & focus navigation), `palette` (fuzzy filtering), and WGSL shader syntax/pipeline validation.
- Headless `cargo test` + `cargo build` verification.
