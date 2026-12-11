use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi::Processor;

/// Clean 90s chrome-gradient ASCII startup banner rendered into each fresh pane.
pub fn build_banner_bytes(shader_name: &str, theme_name: &str) -> Vec<u8> {
    let lines = [
        "",
        "\x1b[38;2;92;238;255m   ███████╗████████╗███████╗███████╗███████╗██╗   ██╗\x1b[0m",
        "\x1b[38;2;120;210;255m   ██╔════╝╚══██╔══╝██╔════╝██╔════╝╚══███╔╝╚██╗ ██╔╝\x1b[0m",
        "\x1b[38;2;160;180;255m   ███████╗   ██║   █████╗  █████╗    ███╔╝  ╚████╔╝ \x1b[0m",
        "\x1b[38;2;195;145;250m   ╚════██║   ██║   ██╔══╝  ██╔══╝   ███╔╝    ╚██╔╝  \x1b[0m",
        "\x1b[38;2;235;110;210m   ███████║   ██║   ███████╗███████╗███████╗   ██║   \x1b[0m",
        "\x1b[38;2;255;77;157m   ╚══════╝   ╚═╝   ╚══════╝╚══════╝╚══════╝   ╚═╝   \x1b[0m",
        "",
        &format!(
            "   \x1b[38;2;92;238;255mSTEEZY\x1b[0m \x1b[38;2;110;118;145m// GPU Native\x1b[0m   \x1b[38;2;110;118;145m|\x1b[0m   Shader: \x1b[38;2;195;145;250m{shader_name}\x1b[0m   \x1b[38;2;110;118;145m|\x1b[0m   Theme: \x1b[38;2;255;209;102m{theme_name}\x1b[0m"
        ),
        "   \x1b[38;2;150;160;185mCtrl+Shift+P\x1b[0m Palette  \x1b[38;2;90;95;120m•\x1b[0m  \x1b[38;2;150;160;185mCtrl+Shift+F\x1b[0m Search  \x1b[38;2;90;95;120m•\x1b[0m  \x1b[38;2;150;160;185mCtrl+Shift+I\x1b[0m Smart Install",
        "   \x1b[38;2;150;160;185mCtrl+Shift+T\x1b[0m New Tab  \x1b[38;2;90;95;120m•\x1b[0m  \x1b[38;2;150;160;185mCtrl+Shift+D/E\x1b[0m Split \x1b[38;2;90;95;120m•\x1b[0m  \x1b[38;2;150;160;185mCtrl+Shift+S\x1b[0m Shader",
        "",
    ];

    let mut out = Vec::new();
    for line in lines {
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out
}

/// Inject the banner directly into the `Term` VT state without touching shell stdin.
pub fn render_banner_into_term<T: EventListener>(
    term: &mut Term<T>,
    shader_name: &str,
    theme_name: &str,
) {
    let bytes = build_banner_bytes(shader_name, theme_name);
    let mut processor: Processor = Processor::new();
    for byte in bytes {
        processor.advance(term, byte);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_contains_steezy_art_and_shortcuts() {
        let bytes = build_banner_bytes("Cyber Pulse", "Steezy Vice");
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("███████╗"));
        assert!(text.contains("STEEZY"));
        assert!(text.contains("Ctrl+Shift+P"));
        assert!(text.contains("Ctrl+Shift+I"));
        assert!(!text.to_lowercase().contains("miami"));
    }
}
