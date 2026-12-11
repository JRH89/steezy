# Agent Handoff

> **Purpose:** Any AI agent or developer picking up `steezy` should read this note first, then [[01-Architecture]] and [[02-Features-and-Roadmap]].

## Current Status
- **Phase:** Full multiplexer + built-in GPU modal editor (`stz` / `Ctrl+Shift+O`) + Hivemind Mode + Arcade WPM/Combo + Error Shake + Kaleidoscope Screensaver + 15 WGSL shaders + Kitty gfx/kbd + OSC 133 (`cargo test`: 27/27 passing, 0 warnings, installed at `~/.cargo/bin/steezy` & `~/.cargo/bin/stz`)
- **Workspace:** `/home/jrh89/Projects/steezy`
- **Target OS:** Linux (Wayland/X11), portable via `winit` + `wgpu`

## Build & Test Commands
```bash
cargo test
cargo build
cargo run
```

## Implemented Modules
- `src/main.rs` — Entry point, CLI args (`--dir`, `-e`, `--app-id`), `winit` event loop bootstrap
- `src/app.rs` — `ApplicationHandler<AppEvent>`, tabs + split panes, keyboard/mouse/clipboard, shortcuts, animation loop
- `src/banner.rs` — 90s chrome-gradient `STEEZY` ASCII startup banner injected into fresh panes
- `src/config.rs` — TOML config (`~/.config/steezy/config.toml`), 5 built-in themes (default: `Steezy Vice`), 4 `ShaderPreset`s
- `src/blocks.rs` — `BlockTracker` (OSC 133 state machine + Enter-key fallback)
- `src/pane.rs` — `Tab` + `SplitNode` binary split tree & layout solver
- `src/palette.rs` — `CommandPalette` (`Ctrl+Shift+P`) with fuzzy matching
- `src/search.rs` — `SearchOverlay` (`Ctrl+Shift+F`) for fuzzy scrollback & history search
- `src/smart_install.rs` — `SmartInstallOverlay` (`Ctrl+Shift+I`) + `command_not_found_handle` auto-installer & `PATH` updater
- `src/terminal/mod.rs` — `TerminalPane` (`alacritty_terminal` + PTY event loop + `PaneSnapshot`)
- `src/renderer/mod.rs` — Two-pass `wgpu` + `glyphon` renderer, top tab bar, overlays, & `PhysicsCursor`
- `src/shaders/` — `quad.wgsl`, `post_clean.wgsl`, `post_crt.wgsl`, `post_bloom.wgsl`, `post_cyber.wgsl`

## Key Decisions & Constraints
1. **No Tauri / No WebView:** User explicitly rejected Tauri. Must remain 100% native Rust + `wgpu`.
2. **VT Engine:** `alacritty_terminal` v0.24 for full xterm/VT compatibility.
3. **Obsidian Vault:** Maintained in `vault/` inside the repo so documentation stays versioned with the code.

## High-Priority Next Steps for Incoming Agents
1. **Live OSC 133 Hook:** `BlockTracker::on_osc133` is implemented and unit-tested, but `TerminalPane` currently only triggers `on_enter_fallback`. Intercept OSC 133 sequences from the PTY stream (or `vte` hook) to feed `on_osc133` and trigger `App::error_pulse` / `App::success_pulse` in real time.
2. **Interactive GUI Smoke Test:** Run `cargo run` in an active Wayland/X11 session and verify visual rendering of the Miami '92 banner, tab bar, all 4 shaders, pane splits, `Ctrl+Shift+F`, `Ctrl+Shift+I`, and `Ctrl+Shift+P`.
3. **Phase 2:** See [[02-Features-and-Roadmap]] (custom WGSL file hot-reload, block collapse/copy, URL click-open).
