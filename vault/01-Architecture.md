# Architecture

## Tech Stack
| Layer | Crate / Tech | Why |
|---|---|---|
| Windowing & Input | `winit` | Native Wayland/X11/macOS/Windows event loop, zero browser bloat |
| GPU Rendering | `wgpu` | Cross-platform Vulkan/Metal/DX12 with full WGSL compute/fragment shader control |
| Text Shaping & Atlas | `glyphon` (`cosmic-text`) | Fast GPU glyph atlas, subpixel/grayscale AA, fallback fonts & emoji |
| VT Emulation & Grid | `alacritty_terminal` | Battle-tested xterm/VT100/truecolor/alt-screen/scrollback/OSC-133 engine |
| PTY | `portable-pty` (or `alacritty_terminal::tty`) | Real shell spawning (`bash`, `zsh`, `fish`) with resize & signal handling |
| Config & Themes | `serde`, `toml`, `notify` | Clean TOML config + live hot-reload |

## Module Layout (`src/`)
- `main.rs` — CLI args, logging, event loop bootstrap
- `app.rs` — `winit` `ApplicationHandler`, window/surface lifecycle, keybindings, pane focus
- `config.rs` — TOML config (`~/.config/steezy/config.toml`), themes, shader preset selection
- `terminal/` — PTY + `alacritty_terminal::Term` wrapper, background reader thread, wakeups via `EventLoopProxy`
- `blocks.rs` — Command block tracker (OSC 133 A/B/C/D + heuristic fallback), exit codes, timestamps, collapse state
- `pane.rs` — Binary split tree (`SplitNode::Leaf | SplitNode::Split`), focus navigation, resize ratios
- `renderer/` — `wgpu` device/surface, offscreen scene texture, cell background/text passes, physics cursor, WGSL post-process pass
- `palette.rs` — `Ctrl+Shift+P` Command Palette state & fuzzy matcher
- `shaders/` — Embedded WGSL shaders (`blit.wgsl`, `crt.wgsl`, `bloom.wgsl`, `cyber_pulse.wgsl`, `quad.wgsl`)

## Threading Model
1. **Main Thread (`winit` event loop):** Handles keyboard/mouse input, updates physics cursor & animations, renders `wgpu` frames on `RedrawRequested`.
2. **PTY Reader Thread (per pane):** Blocking read from PTY fd -> feeds `vte::Processor` into `Arc<FairMutex<Term>>` -> sends `UserEvent::Wakeup(PaneId)` to `winit` `EventLoopProxy`.
3. **Zero-lock-contention rendering:** Renderer locks `Term` briefly to snapshot visible cells/cursor/damage, then releases before issuing `wgpu` draw calls.

## Related
- [[03-Shader-Pipeline]]
- [[04-Agent-Handoff]]
