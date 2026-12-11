use crate::config::ShaderPreset;

#[derive(Debug, Clone, PartialEq)]
pub struct CommandBurst {
    pub shader: ShaderPreset,
    pub duration_secs: f32,
    pub toast: &'static str,
    pub error_pulse: f32,
    pub success_pulse: f32,
}

/// Match a real shell command to a temporary GPU shader burst effect.
pub fn match_command_fx(cmd: &str) -> Option<CommandBurst> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }
    let first = trimmed.split_whitespace().next()?.to_lowercase();
    let lower = trimmed.to_lowercase();

    // Destruction / delete commands -> Glitch + red shockwave
    if matches!(first.as_str(), "rm" | "rmdir" | "shred" | "unlink")
        || lower.starts_with("git reset --hard")
        || lower.starts_with("git clean")
    {
        return Some(CommandBurst {
            shader: ShaderPreset::CyberGlitch,
            duration_secs: 1.6,
            toast: "💥 OBLITERATED",
            error_pulse: 1.0,
            success_pulse: 0.0,
        });
    }

    // Creation commands -> Fireworks / Aurora burst
    if matches!(first.as_str(), "mkdir" | "touch" | "mktemp") {
        return Some(CommandBurst {
            shader: ShaderPreset::Aurora,
            duration_secs: 1.5,
            toast: "✨ CREATED",
            error_pulse: 0.0,
            success_pulse: 1.0,
        });
    }

    // Ship / deploy / commit commands -> Fireworks celebration
    if lower.starts_with("git push")
        || lower.starts_with("git commit")
        || lower.starts_with("npm publish")
        || lower.starts_with("cargo publish")
    {
        return Some(CommandBurst {
            shader: ShaderPreset::Fireworks,
            duration_secs: 2.2,
            toast: "🚀 SHIPPED",
            error_pulse: 0.0,
            success_pulse: 1.0,
        });
    }

    // Navigation -> Hyperspace warp jump
    if matches!(first.as_str(), "cd" | "z" | "pushd" | "popd") {
        return Some(CommandBurst {
            shader: ShaderPreset::Hyperspace,
            duration_secs: 0.9,
            toast: "🌀 WARP",
            error_pulse: 0.0,
            success_pulse: 0.6,
        });
    }

    // Root / package manager -> Thermal power surge
    if matches!(first.as_str(), "sudo" | "pacman" | "yay" | "paru" | "apt" | "cargo") {
        return Some(CommandBurst {
            shader: ShaderPreset::Thermal,
            duration_secs: 1.4,
            toast: "⚡ POWER SURGE",
            error_pulse: 0.0,
            success_pulse: 0.8,
        });
    }

    // Remote / container -> Matrix Rain
    if matches!(first.as_str(), "ssh" | "docker" | "kubectl") {
        return Some(CommandBurst {
            shader: ShaderPreset::MatrixRain,
            duration_secs: 1.6,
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
        assert_eq!(mk.shader, ShaderPreset::Aurora);
        assert!(mk.success_pulse > 0.0);

        let rm = match_command_fx("rm -rf foo").unwrap();
        assert_eq!(rm.shader, ShaderPreset::CyberGlitch);
        assert!(rm.error_pulse > 0.0);

        let push = match_command_fx("git push origin master").unwrap();
        assert_eq!(push.shader, ShaderPreset::Fireworks);

        assert!(match_command_fx("echo hi").is_none());
    }
}
