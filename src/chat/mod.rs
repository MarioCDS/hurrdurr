mod agent;
mod usage;

use std::io::{self, Write};
use crate::config::Config;

#[derive(Debug, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Context {
    pub enabled: bool,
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
            warn_percent: 70,
            handoff_percent: 85,
            critical_percent: 95,
            codex_window: None,
            claude_window: None,
        }
    }
}

pub(crate) const OPTIONS: &[(&str, &str, &str)] = &[
    ("context", "enabled", "Context warnings"),
];
pub(crate) type Switches = [bool; OPTIONS.len()];

pub(crate) fn switches(c: &Config) -> Switches {
    [c.context.enabled]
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
        Some("codex") => Provider::Codex,
        Some("claude") => Provider::Claude,
        other => {
            println!("hurrdurr chat codex|claude [--resume UUID]");
            println!("Configure under Settings > chat. Use /context or /exit.");
            return Ok(if matches!(other, None | Some("--help" | "-h" | "help")) { 0 } else { 2 });
        }
    };
    let mut session = match &args[1..] {
        [] => None,
        [flag, id] if flag == "--resume" && valid_id(id) => Some(id.clone()),
        _ => return Err(io::Error::other("expected --resume UUID")),
    };
    println!("HurrDurr / {}    /context    /exit", provider.name());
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
            cmd if cmd.starts_with('/') => {
                println!("/context    /exit");
                continue;
            }
            _ => {}
        }
        let reply = match agent::turn(provider, session.as_deref(), &line, ctx) {
            Ok(reply) => reply,
            Err(error) => {
                eprintln!("{}: {error}", provider.name());
                continue;
            }
        };
        println!("{}", reply.text);
        session = Some(reply.id);
        if ctx.enabled {
            monitor.observe(reply.usage, ctx);
        }
    }
    Ok(0)
}
