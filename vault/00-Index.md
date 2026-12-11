# steezy — Knowledge & Handoff Vault

> A native Rust + `wgpu` GPU-accelerated terminal emulator designed to be faster, sharper, and **cooler than Ghostty**.

## Quick Links
- [[01-Architecture]] — Crate stack, module boundaries, threading & PTY/VT pipeline
- [[02-Features-and-Roadmap]] — What makes `steezy` cooler than Ghostty & phased roadmap
- [[03-Shader-Pipeline]] — WGSL post-processing, reactive uniforms, and shader presets
- [[04-Agent-Handoff]] — **Start here if you are an agent picking up this repo**

## Design Spec
- Repo spec: `../docs/superpowers/specs/2026-12-10-steezy-design.md`

## Core Pillars
1. **Native GPU Speed (Zero WebView / Zero Tauri):** Pure Rust + `winit` + `wgpu` (Vulkan/Metal/DX12) + `alacritty_terminal` + `glyphon`/`cosmic-text`.
2. **Shader-First Living Canvas:** 120fps physics cursor trail, reactive exit-code/keystroke pulses, and hot-swappable WGSL post-processing shaders (CRT, Bloom, Glass/Vignette, Clean).
3. **Structured Command Blocks:** Automatic OSC 133 (plus heuristic prompt fallback) command/output grouping with status badges, collapse/expand, and one-key copy/jump.
4. **Spatial Splits & Command Palette HUD:** `Ctrl+Shift+P` fuzzy command palette for instant theme switching, shader cycling, pane splits, and live config reload.
