# Features & Roadmap

## Why `steezy` > Ghostty
Ghostty nails native speed and standards compliance, but stops at a flat text grid. `steezy` keeps the native Rust + GPU speed and adds:
- **Reactive WGSL Shader Pipeline:** Passes `time`, `keystroke_pulse`, `error_pulse`, `success_pulse`, `cursor_pos`, and `cursor_vel` into every post-process shader, plus custom `.wgsl` loading.
- **Physics Cursor:** Spring-damped cursor trail/morphing that stretches with velocity and settles cleanly.
- **Spatial Workspace Overview (`Ctrl+Shift+Space`):** Bird's-eye grid of all open tabs/panes with live previews & status dots.
- **Command Blocks & Fuzzy Search (`Ctrl+Shift+F`, `Ctrl+Shift+B`):** Left-gutter status bars, fuzzy scrollback search, and one-key last-block output copy.
- **Smart Package Installer (`Ctrl+Shift+I`):** Installs missing CLI tools via `yay`/`pacman`/`apt`/`cargo`/`uv`/`npm` and updates `PATH`.
- **Command Palette (`Ctrl+Shift+P`):** Fuzzy-searchable HUD for themes, shaders, splits, zoom, and shell hooks.

## Phases
### Phase 1 & 2 — *Implemented*
- [x] Native `winit` + `wgpu` two-pass renderer + `glyphon` (`JetBrainsMono Nerd Font` + `omarchy` PUA glyph routing)
- [x] Real PTY shell + `alacritty_terminal` VT state + full xterm modifier keys + `TERM=xterm-256color`
- [x] Physics cursor + WGSL post-process pipeline (`Clean`, `CRT Phosphor`, `Neon Bloom`, `Cyber Pulse`, plus `~/.config/steezy/shaders/custom.wgsl`)
- [x] Tabs + draggable split panes + clickable tab bar + `Ctrl+Click` URLs + scrollback indicator + `Ctrl+=/−/0` zoom
- [x] `Ctrl+Shift+P` Command Palette, `Ctrl+Shift+F` Fuzzy Search, `Ctrl+Shift+I` Smart Install, `Ctrl+Shift+Space` Spatial Overview, `Ctrl+Shift+B` Copy Last Block, `Ctrl+Shift+Up/Down` Jump Blocks
- [x] Automatic `~/.config/steezy/config.toml` hot-reload on file save
- [x] Real-time PTY `Osc133Scanner` stream interception -> automatic `BlockTracker` + `error_pulse` / `success_pulse`
- [x] Kitty keyboard protocol (`CSI u` disambiguation for `nvim` / TUIs)
- [x] Kitty inline graphics protocol (`ESC _ G ...` RGBA/RGB/PNG GPU textures)
- [x] Session persistence daemon (`steezy --daemon <name>`, `steezy --attach <name>`, `steezy --sessions`)
- [x] GPU-native block elements (`▀▄█▌▐░▒▓`) + fading toast HUD + clickable `+` tab button

### Status
All Phase 1, 2, and 3 roadmap items are implemented and unit-tested (`cargo test`: 20/20 passing, 0 warnings).
