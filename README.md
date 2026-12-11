# steezy

**A native Rust + `wgpu` GPU-accelerated terminal multiplexer with 13 reactive WGSL shaders, Hivemind AI agent mode, physics cursor, and circus mode.**

Zero WebView. Zero Tauri. 100% native GPU speed.

## Features
- **13 Reactive WGSL Shaders + Custom `.wgsl` Hot-Reload:** `Clean`, `CRT Phosphor`, `Neon Bloom`, `Cyber Pulse`, `Acid Trip`, `Hyperspace`, `Matrix Rain`, `Synthwave Grid`, `Vortex`, `Cyber Glitch`, `Aurora`, `Thermal`, `Fireworks`, plus an idle **Kaleidoscope Screensaver** and `~/.config/steezy/shaders/custom.wgsl`.
- **Full GPU Multiplexer:** Tabs (`Ctrl+Shift+T`), splits (`Ctrl+Shift+D/E`), draggable dividers, pane zoom (`Ctrl+Shift+Z`), broadcast input (`Ctrl+Shift+M`), directional focus (`Alt+Arrow`), spatial overview (`Ctrl+Shift+Space`), and persistent sessions (`steezy --session <name>`).
- **Hivemind Mode (`Ctrl+Shift+H`):** Live AI coding agent sidebar (`claude`, `codex`, `gemini`, `opencode`), screen-detected status (`◐ working`, `◆ needs input`, `● done`), one-click git worktree spawning, and `.hive/tasks/*.md` integration.
- **Cloud-Walk Ergonomics:** Fuzzy scrollback search (`Ctrl+Shift+F`), smart missing-package installer + `PATH` updater (`Ctrl+Shift+I`), command blocks (`Ctrl+Shift+B` copy, `Ctrl+Shift+Up/Down` jump), Arcade WPM/combo HUD, error screen-shake, Kitty inline graphics + `CSI u`, and real-time `Osc133Scanner`.
- **Magic Shell Prompt Keywords:** Type `shitshow`, `warp`, `trip`, `matrix`, `fireworks`, `vortex`, `glitch`, or `chill` at any shell prompt.

## Install

### Cargo (Recommended)
```bash
cargo install --path .
```

### npm
```bash
npm install -g steezy-term
```

### Arch Linux (`pacman` / `makepkg` / AUR)
```bash
# Local makepkg
cd packaging && makepkg -si

# AUR (after publishing packaging/aur/PKGBUILD)
yay -S steezy
```

### macOS (Homebrew)
```bash
brew install --build-from-source ./Formula/steezy.rb
# Or once tapped: brew install jrh89/steezy/steezy
```

### Windows (WinGet)
```powershell
winget install jrh89.steezy
```

### Install Script (build + desktop entry + default terminal)
```bash
./scripts/install.sh
```

## Keybindings
| Shortcut | Action |
|---|---|
| `Ctrl+Shift+P` | Command Palette |
| `Ctrl+Shift+S` | Cycle WGSL Shader |
| `Ctrl+Shift+H` | Toggle Hivemind Agent Sidebar |
| `Ctrl+Shift+Space` | Spatial Workspace Overview |
| `Ctrl+Shift+F` | Fuzzy Scrollback & History Search |
| `Ctrl+Shift+I` | Smart Package Install + Add to PATH |
| `Ctrl+Shift+T` / `Alt+1..9` | New Tab / Switch Tab |
| `Ctrl+Shift+D` / `Ctrl+Shift+E` | Split Horizontal / Vertical |
| `Alt+Arrow` | Focus Neighbor Pane |
| `Ctrl+Shift+Z` | Maximize / Zoom Pane |
| `Ctrl+Shift+M` | Broadcast Input to All Panes |
| `Ctrl+Shift+B` | Copy Last Command Block Output |
| `Ctrl+Shift+Up/Down` | Jump Between Command Blocks |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Font Zoom |
| `Ctrl+Click` | Open URL |
