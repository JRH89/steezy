#[derive(Default)]
pub struct SmartInstallOverlay {
    pub open: bool,
    pub query: String,
}

impl SmartInstallOverlay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.query.clear();
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
    }
}

/// Sanitize a package/command name to prevent shell injection.
pub fn sanitize_pkg_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '@'))
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Build a shell command that installs `pkg` (if missing) using the available
/// package manager (`yay`, `pacman`, `apt-get`, `cargo`, `uv`, `npm`) and ensures
/// `~/.local/bin` and `~/.cargo/bin` are on `PATH` in the current shell session.
pub fn build_smart_install_command(pkg: &str) -> Option<String> {
    let pkg = sanitize_pkg_name(pkg)?;
    Some(format!(
        "__steezy_pkg='{pkg}'; \
if command -v \"$__steezy_pkg\" >/dev/null 2>&1; then \
  echo \"⚡ steezy: '$__steezy_pkg' already installed at $(command -v \"$__steezy_pkg\")\"; \
else \
  echo \"🌴 steezy: installing '$__steezy_pkg'...\"; \
  if command -v yay >/dev/null 2>&1 && yay -Si \"$__steezy_pkg\" >/dev/null 2>&1; then yay -S --noconfirm \"$__steezy_pkg\"; \
  elif command -v pacman >/dev/null 2>&1 && pacman -Si \"$__steezy_pkg\" >/dev/null 2>&1; then sudo pacman -S --noconfirm \"$__steezy_pkg\"; \
  elif command -v apt-get >/dev/null 2>&1; then sudo apt-get update && sudo apt-get install -y \"$__steezy_pkg\"; \
  elif command -v cargo >/dev/null 2>&1 && cargo search \"$__steezy_pkg\" --limit 1 2>/dev/null | grep -q \"^$__steezy_pkg \"; then cargo install \"$__steezy_pkg\"; \
  elif command -v uv >/dev/null 2>&1; then uv tool install \"$__steezy_pkg\"; \
  elif command -v npm >/dev/null 2>&1; then npm install -g \"$__steezy_pkg\"; \
  else echo \"✖ steezy: no package manager could install '$__steezy_pkg'\"; fi; \
  export PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:$PATH\"; \
  hash -r 2>/dev/null || true; \
  command -v \"$__steezy_pkg\" >/dev/null 2>&1 && echo \"✔ steezy: '$__steezy_pkg' ready on PATH ($(command -v \"$__steezy_pkg\"))\"; \
fi\r"
    ))
}

/// Shell hook for bash/zsh (`command_not_found_handle` / `command_not_found_handler`)
/// so typing any uninstalled command prompts `[Y/n]`, installs it, and updates PATH.
pub fn build_auto_install_hook_snippet() -> &'static str {
    concat!(
        "command_not_found_handle() { ",
        "local cmd=\"$1\"; shift; ",
        "printf '🌴 steezy: \\033[36m%s\\033[0m not found. Install & add to PATH? [Y/n] ' \"$cmd\"; ",
        "read -r ans; ",
        "case \"$ans\" in [nN]*) return 127 ;; esac; ",
        "if command -v yay >/dev/null 2>&1 && yay -Si \"$cmd\" >/dev/null 2>&1; then yay -S --noconfirm \"$cmd\"; ",
        "elif command -v pacman >/dev/null 2>&1 && pacman -Si \"$cmd\" >/dev/null 2>&1; then sudo pacman -S --noconfirm \"$cmd\"; ",
        "elif command -v cargo >/dev/null 2>&1 && cargo search \"$cmd\" --limit 1 2>/dev/null | grep -q \"^$cmd \"; then cargo install \"$cmd\"; ",
        "elif command -v uv >/dev/null 2>&1; then uv tool install \"$cmd\"; ",
        "else echo \"✖ steezy: could not auto-install '$cmd'\"; return 127; fi; ",
        "export PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:$PATH\"; hash -r 2>/dev/null || true; ",
        "command -v \"$cmd\" >/dev/null 2>&1 && \"$cmd\" \"$@\"; ",
        "}; ",
        "command_not_found_handler() { command_not_found_handle \"$@\"; }\r"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_rejects_shell_injection() {
        assert_eq!(sanitize_pkg_name("ripgrep"), Some("ripgrep".into()));
        assert_eq!(sanitize_pkg_name("bat; rm -rf /"), None);
        assert_eq!(sanitize_pkg_name("   "), None);
    }

    #[test]
    fn build_command_includes_path_export() {
        let cmd = build_smart_install_command("fd").unwrap();
        assert!(cmd.contains("export PATH="));
        assert!(cmd.contains("hash -r"));
    }
}
