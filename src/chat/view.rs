//! Decorations only. The provider text, conversation history and handoff
//! payload never contain our terminal escapes.
use super::{advisor::Profile, agent::Reply, usage::Usage, Context, Provider};
use crate::app::state::Palette;
use ratatui::style::Color;
use std::fmt::Write as _;
use std::io::{self, IsTerminal, Write};

mod markdown;
mod syntax;

const RESET: &str = "\x1b[0m";

pub(super) struct View {
    palette: Palette,
    width: usize,
}

pub(super) fn available() -> bool {
    io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && std::env::var_os("TERM").is_none_or(|v| v != "dumb")
        && crate::platform::chat_ansi_supported()
}

fn color(out: &mut String, c: Color, bg: bool) {
    let n = if bg { 48 } else { 38 };
    match c {
        Color::Rgb(r, g, b) => { let _ = write!(out, "\x1b[{n};2;{r};{g};{b}m"); }
        Color::Indexed(i) => { let _ = write!(out, "\x1b[{n};5;{i}m"); }
        Color::Reset => out.push_str(if bg { "\x1b[49m" } else { "\x1b[39m" }),
        _ => {
            let code = match c {
                Color::Black => 30, Color::Red => 31, Color::Green => 32,
                Color::Yellow => 33, Color::Blue => 34, Color::Magenta => 35,
                Color::Cyan => 36, Color::Gray => 37, Color::DarkGray => 90,
                Color::LightRed => 91, Color::LightGreen => 92, Color::LightYellow => 93,
                Color::LightBlue => 94, Color::LightMagenta => 95, Color::LightCyan => 96,
                _ => 97,
            };
            let _ = write!(out, "\x1b[{}m", if bg { code + 10 } else { code });
        }
    }
}

fn paint(out: &mut String, ink: Color, text: &str) {
    color(out, ink, false);
    out.push_str(text);
    out.push_str("\x1b[39m");
}

fn pill(out: &mut String, bg: Color, fg: Color, label: &str) {
    color(out, bg, true);
    color(out, fg, false);
    out.push(' ');
    out.push_str(label);
    out.push(' ');
    out.push_str(RESET);
}

// Metadata belongs on a single short line and must never carry control sequences.
pub(super) fn model_name(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty() && s.len() <= 128 && s.bytes().all(|b| {
        b.is_ascii_alphanumeric() || b"-_.:/[]@+".contains(&b)
    })).then(|| s.to_owned())
}

impl View {
    pub fn new(cfg: &crate::config::Config) -> Self {
        Self {
            palette: crate::app::client_palette_from_config(cfg),
            width: crate::platform::terminal_grid_size().map_or(80, |(w, _)| usize::from(w)),
        }
    }

    pub fn header(&self, provider: Provider, enabled: bool, resumed: bool) {
        let p = &self.palette;
        let mut line = String::new();
        pill(&mut line, p.accent, p.panel_bg, "HurrDurr");
        line.push_str("  ");
        paint(&mut line, p.text, provider.name());
        if resumed { paint(&mut line, p.teal, "  resumed"); }
        if self.width >= 55 {
            paint(&mut line, p.overlay1, if enabled { "   /context   /handoff" } else { "   context off" });
        }
        if self.width >= 70 { paint(&mut line, p.overlay1, "   /help   /exit"); }
        line.push('\n');
        paint(&mut line, p.subtext0, "One request per line.");
        if self.width >= 60 { paint(&mut line, p.overlay1, "   /plain for raw Markdown"); }
        println!("\n{line}\n");
    }

    pub fn prompt(&self) -> String {
        let mut buf = String::new();
        paint(&mut buf, self.palette.accent, "❯ ");
        buf
    }

    fn badges(&self, provider: Provider, reply: &Reply, profile: &Profile) -> String {
        let p = &self.palette;
        let mut buf = String::new();
        let (name, accent) = match provider {
            Provider::Codex => ("CODEX", p.teal),
            Provider::Claude => ("CLAUDE", p.peach),
        };
        pill(&mut buf, accent, p.panel_bg, name);
        let model = reply.model.as_deref().or(profile.model.as_deref()).unwrap_or("provider default");
        let effort = profile.effort;
        let limit = self.width.saturating_sub(14 + effort.map_or(0, |e| e.len() + 10)).clamp(8, 64);
        buf.push(' ');
        // Model names and validated override IDs are ASCII.
        if let Some(prefix) = model.get(..limit).filter(|_| model.len() > limit) {
            pill(&mut buf, p.surface0, p.text, &format!("{prefix}…"));
        } else {
            pill(&mut buf, p.surface0, p.text, model);
        }
        if let Some(e) = effort {
            buf.push(' ');
            pill(&mut buf, p.surface0, p.mauve, &format!("{e} effort"));
        }
        buf
    }

    pub fn response(&self, provider: Provider, reply: &Reply, profile: &Profile) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        writeln!(stdout, "\n{}\n", self.badges(provider, reply, profile))?;
        markdown::render(self, &reply.text, &mut stdout)?;
        writeln!(stdout, "{RESET}")
    }

    pub fn context_line(&self, usage: Usage, ctx: &Context) -> String {
        let p = &self.palette;
        let pct = usage.percent();
        let ink = if pct >= ctx.critical_threshold { p.red }
            else if pct >= ctx.handoff_threshold { p.peach }
            else if pct >= ctx.warning_threshold { p.yellow }
            else { p.teal };
        let mut buf = String::new();
        paint(&mut buf, ink, &format!("Context ~{pct}%"));
        let detail = format!("{} / {} tokens", usage.used, usage.window);
        let show_numbers = self.width >= 28 + detail.len();
        let reserved = 18 + if show_numbers { 2 + detail.len() } else { 0 };
        let slots = self.width.saturating_sub(reserved).min(24);
        if slots >= 5 {
            buf.push_str("  ");
            let filled = (usize::from(pct) * slots + 50) / 100;
            paint(&mut buf, ink, &"━".repeat(filled));
            paint(&mut buf, p.surface1, &"─".repeat(slots - filled));
        }
        if show_numbers {
            buf.push_str("  ");
            paint(&mut buf, p.subtext0, &detail);
        }
        buf.push_str(RESET);
        buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hurrdurr_chat_badges_and_context_are_truthful() {
        let mut view = View { palette: Palette::catppuccin(), width: 90 };
        let mut reply = Reply::default();
        let profile = Profile::default();
        assert!(view.badges(Provider::Codex, &reply, &profile).contains("provider default"));
        reply.model = model_name("claude-test");
        assert!(view.badges(Provider::Claude, &reply, &profile).contains("claude-test"));
        assert_eq!(model_name("a\x1b[31m"), None);
        let usage = Usage::new(Some(500), Some(1000)).unwrap();
        let bar = view.context_line(usage, &Context::default());
        assert_eq!(bar.matches('━').count(), 12);
        assert!(bar.contains("500 / 1000 tokens"));
        view.width = 22;
        let narrow = view.context_line(usage, &Context::default());
        assert!(narrow.contains("Context ~50%"));
        assert!(!narrow.contains("tokens"));
    }
}
