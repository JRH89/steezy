#[derive(Debug, Clone, PartialEq)]
pub struct CommandBurst {
    /// 1.0 = create, 2.0 = destroy, 3.0 = warp/cd, 4.0 = ship, 5.0 = power/root, 6.0 = jacked-in
    pub fx_kind: f32,
    pub toast: &'static str,
    pub error_pulse: f32,
    pub success_pulse: f32,
}

/// Match a real shell command to a native in-shader GPU effect kind.
pub fn match_command_fx(cmd: &str) -> Option<CommandBurst> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }
    let first = trimmed.split_whitespace().next()?.to_lowercase();
    let lower = trimmed.to_lowercase();

    // Destruction / delete commands
    if matches!(first.as_str(), "rm" | "rmdir" | "shred" | "unlink")
        || lower.starts_with("git reset --hard")
        || lower.starts_with("git clean")
    {
        return Some(CommandBurst {
            fx_kind: 2.0,
            toast: "💥 OBLITERATED",
            error_pulse: 1.0,
            success_pulse: 0.0,
        });
    }

    // Creation commands
    if matches!(first.as_str(), "mkdir" | "touch" | "mktemp") {
        return Some(CommandBurst {
            fx_kind: 1.0,
            toast: "✨ CREATED",
            error_pulse: 0.0,
            success_pulse: 1.0,
        });
    }

    // Ship / deploy / commit commands
    if lower.starts_with("git push")
        || lower.starts_with("git commit")
        || lower.starts_with("npm publish")
        || lower.starts_with("cargo publish")
    {
        return Some(CommandBurst {
            fx_kind: 4.0,
            toast: "🚀 SHIPPED",
            error_pulse: 0.0,
            success_pulse: 1.0,
        });
    }

    // Navigation
    if matches!(first.as_str(), "cd" | "z" | "pushd" | "popd") {
        return Some(CommandBurst {
            fx_kind: 3.0,
            toast: "🌀 WARP",
            error_pulse: 0.0,
            success_pulse: 0.6,
        });
    }

    // Root / package manager
    if matches!(first.as_str(), "sudo" | "pacman" | "yay" | "paru" | "apt" | "cargo") {
        return Some(CommandBurst {
            fx_kind: 5.0,
            toast: "⚡ POWER SURGE",
            error_pulse: 0.0,
            success_pulse: 0.8,
        });
    }

    // Remote / container
    if matches!(first.as_str(), "ssh" | "docker" | "kubectl") {
        return Some(CommandBurst {
            fx_kind: 6.0,
            toast: "🟩 JACKED IN",
            error_pulse: 0.0,
            success_pulse: 0.8,
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mkdir_and_rm_trigger_distinct_fx() {
        let mk = match_command_fx("mkdir -p foo/bar").unwrap();
        assert_eq!(mk.fx_kind, 1.0);
        assert!(mk.success_pulse > 0.0);

        let rm = match_command_fx("rm -rf foo").unwrap();
        assert_eq!(rm.fx_kind, 2.0);
        assert!(rm.error_pulse > 0.0);

        let push = match_command_fx("git push origin master").unwrap();
        assert_eq!(push.fx_kind, 4.0);

        assert!(match_command_fx("echo hi").is_none());
    }
}
