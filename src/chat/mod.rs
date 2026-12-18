mod advisor;
mod agent;
pub(crate) use advisor::Advisor;
mod handoff;
mod usage;

use std::io::{self, Write};
use crate::config::Config;

#[derive(Debug, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Context {
    pub enabled: bool,
    auto_handoff: bool,
    review_summary: bool,
    warn_percent: u8,
    handoff_percent: u8,
    critical_percent: u8,
    codex_window: Option<u64>,
    claude_window: Option<u64>,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_handoff: false,
            review_summary: true,
            warn_percent: 70,
            handoff_percent: 85,
            critical_percent: 95,
            codex_window: None,
            claude_window: None,
        }
    }
}

pub(crate) const OPTIONS: &[(&str, &str, &str)] = &[
    ("context", "enabled", "Context warnings and handoff"),
    ("context", "auto_handoff", "  Auto handoff after a completed turn"),
    ("context", "review_summary", "  Review summary before opening a tab"),
    ("model_advisor", "enabled", "Model and effort recommendations"),
    ("model_advisor", "suggest_downgrade", "  Suggest lower effort for simple tasks"),
    ("model_advisor", "suggest_upgrade", "  Suggest higher effort for complex tasks"),
];
pub(crate) type Switches = [bool; OPTIONS.len()];

pub(crate) fn switches(c: &Config) -> Switches {
    [
        c.context.enabled, c.context.auto_handoff, c.context.review_summary,
        c.model_advisor.enabled, c.model_advisor.suggest_downgrade, c.model_advisor.suggest_upgrade,
    ]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Provider {
    Codex,
    Claude,
}

impl Provider {
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
}

fn input(prompt: &str) -> io::Result<Option<String>> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Ok(None);
    }
    Ok(Some(line.trim().to_owned()))
}

fn valid_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(i, b)| {
        if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() }
    })
}

pub(crate) fn run(args: &[String]) -> io::Result<i32> {
    let provider = match args.first().map(String::as_str) {
        Some("advise") => {
            advisor::preview(&args[1..].join(" "), &Config::load().config.model_advisor, Provider::Codex);
            return Ok(0);
        }
        Some("codex") => Provider::Codex,
        Some("claude") => Provider::Claude,
        other => {
            println!("hurrdurr chat codex|claude [--resume UUID]");
            println!("hurrdurr chat advise TEXT     local preview, no agent call");
            println!("Configure under Settings > chat. Use /context, /handoff or /exit.");
            return Ok(if matches!(other, None | Some("--help" | "-h" | "help")) { 0 } else { 2 });
        }
    };
    let mut profile = advisor::Profile::default();
    let mut pending = None;
    let mut session = match &args[1..] {
        [] => None,
        [flag] if flag == "--receive" => {
            pending = Some(handoff::receive()?);
            println!("Fresh chat. Notes will accompany your first request. /notes to view or /discard to clear.");
            None
        }
        [flag, id] if flag == "--resume" && valid_id(id) => Some(id.clone()),
        _ => return Err(io::Error::other("expected --resume UUID")),
    };
    println!("HurrDurr / {}    /context    /handoff    /exit", provider.name());
    let mut monitor = usage::Monitor::default();
    while let Some(line) = input("> ")? {
        let config = Config::load().config;
        let ctx = &config.context;
        if !ctx.enabled {
            monitor = usage::Monitor::default();
        }
        match line.as_str() {
            "" => continue,
            "/exit" | "/quit" => break,
            "/context" => {
                if let Some(id) = &session {
                    println!("Session {id}");
                }
                monitor.status(ctx.enabled);
                continue;
            }
            cmd if cmd.starts_with("/check ") => {
                advisor::preview(&cmd[7..], &config.model_advisor, provider);
                continue;
            }
            "/handoff" => {
                if let Err(e) = handoff::start(provider, session.as_deref(), ctx, false) {
                    eprintln!("Handoff stopped. {e}");
                }
                continue;
            }
            "/notes" => {
                println!("{}", pending.as_deref().unwrap_or("No pending notes."));
                continue;
            }
            "/discard" => {
                pending = None;
                continue;
            }
            cmd if cmd.starts_with('/') => {
                println!("/context    /handoff    /notes    /discard    /check TEXT    /exit");
                continue;
            }
            _ => {}
        }
        let Some(next) = advisor::choose(&line, &config.model_advisor, provider, &profile)? else {
            continue;
        };
        let prompt = handoff::prompt(pending.as_deref(), &line);
        let reply = match agent::turn(provider, session.as_deref(), &prompt, ctx, &next) {
            Ok(reply) => reply,
            Err(error) => {
                eprintln!("{}: {error}", provider.name());
                continue;
            }
        };
        profile = next;
        pending = None;
        println!("{}", reply.text);
        session = Some(reply.id);
        if ctx.enabled {
            let level = monitor.observe(reply.usage, ctx);
            if level >= 2 {
                if let Err(e) = handoff::start(provider, session.as_deref(), ctx, ctx.auto_handoff) {
                    eprintln!("Handoff stopped. {e}");
                }
            }
        }
    }
    Ok(0)
}
