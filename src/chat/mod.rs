mod advisor;
mod agent;
pub(crate) use advisor::Advisor;
mod handoff;
mod progress;
mod usage;
mod view;

use std::io::{self, Write};
use crate::config::Config;

#[derive(Debug, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Context {
    pub enabled: bool,
    automatic_handoff: bool,
    review_summary: bool,
    preserve_previous_chat: bool,
    warning_threshold: u8,
    handoff_threshold: u8,
    critical_threshold: u8,
    codex_window: Option<u64>,
    claude_window: Option<u64>,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            enabled: false,
            automatic_handoff: false,
            review_summary: true,
            preserve_previous_chat: true,
            warning_threshold: 70,
            handoff_threshold: 85,
            critical_threshold: 95,
            codex_window: None,
            claude_window: None,
        }
    }
}

pub(crate) const OPTIONS: &[(&str, &str, &str)] = &[
    ("context", "enabled", "Context warnings and handoff"),
    ("context", "automatic_handoff", "Auto handoff after a completed turn"),
    ("context", "review_summary", "Review summary before opening a tab"),
    ("context", "preserve_previous_chat", "Keep previous tab open"),
    ("model_advisor", "enabled", "Model and effort recommendations"),
    ("model_advisor", "suggest_downgrade", "Suggest lower effort for simple tasks"),
    ("model_advisor", "suggest_upgrade", "Suggest higher effort for complex tasks"),
    ("model_advisor", "automatic_switching", "Automatically apply suggestions"),
];
pub(crate) type Switches = [bool; OPTIONS.len()];

pub(crate) fn switches(c: &Config) -> Switches {
    [
        c.context.enabled, c.context.automatic_handoff, c.context.review_summary,
        c.context.preserve_previous_chat, c.model_advisor.enabled, c.model_advisor.suggest_downgrade, c.model_advisor.suggest_upgrade,
        c.model_advisor.automatic_switching,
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
            println!("hurrdurr chat codex|claude [--resume UUID] [--plain]");
            println!("hurrdurr chat advise TEXT     local preview, no agent call");
            println!("Configure under Settings > chat. Use /context, /handoff or /exit.");
            return Ok(if matches!(other, None | Some("--help" | "-h" | "help")) { 0 } else { 2 });
        }
    };
    let mut profile = advisor::Profile::default();
    let mut pending = None;
    let (params, plain) = match &args[1..] {
        [rest @ .., flag] if flag == "--plain" => (rest, true),
        params => (params, false),
    };
    let mut session = match params {
        [] => None,
        [flag] if flag == "--receive" => {
            pending = Some(handoff::receive()?);
            println!("Fresh chat. Notes will accompany your first request. /notes to view or /discard to clear.");
            None
        }
        [flag, id] if flag == "--resume" && valid_id(id) => Some(id.clone()),
        _ => return Err(io::Error::other("expected --resume UUID")),
    };
    let mut monitor = usage::Monitor::default();
    let mut rich = !plain && view::available();
    let mut prompt_text = "> ".to_owned();
    if rich {
        let config = Config::load().config;
        let ui = view::View::new(&config);
        ui.header(provider, config.context.enabled, session.is_some());
        prompt_text = ui.prompt();
    } else {
        println!("HurrDurr / {}    /context    /handoff    /exit", provider.name());
        println!("One request per line. /help for commands. Settings > chat controls both assistants.");
    }
    while let Some(line) = input(&prompt_text)? {
        let checked = line == "/check" || line.starts_with("/check ");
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
                let ui = rich.then(|| view::View::new(&config));
                monitor.status(ctx, ui.as_ref());
                continue;
            }
            "/plain" | "/rich" => {
                rich = line == "/rich" && view::available();
                if rich {
                    prompt_text = view::View::new(&config).prompt();
                    println!("Formatted replies on.");
                } else {
                    prompt_text = "> ".to_owned();
                    println!("Plain Markdown. Use /rich in a color terminal to switch back.");
                }
                continue;
            }
            _ if checked => {}
            "/profile" => {
                println!("HurrDurr overrides  {}", profile.display());
                continue;
            }
            "/default" => {
                profile = advisor::Profile::default();
                println!("No model or effort flags on subsequent requests unless switched again.");
                continue;
            }
            "/handoff" | "/compact" => {
                handoff::handle(provider, &mut session, &mut pending, ctx, &mut monitor,
                    false, line == "/compact");
                continue;
            }
            "/settings" => {
                for ((_, _, label), enabled) in OPTIONS.iter().zip(switches(&config)) {
                    println!("[{}] {label}", if enabled { "x" } else { " " });
                }
                println!("Change under Settings > chat or in {}", crate::config::config_path().display());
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
                println!("/context   /handoff   /compact   /notes   /discard   /exit");
                println!("/check TEXT   /profile   /default   /settings   /plain   /rich");
                println!("/check lets you apply the suggestion, change effort, keep settings or cancel.");
                continue;
            }
            _ => {}
        }
        let task = if checked {
            match line.strip_prefix("/check ").map(str::trim) {
                Some(task) if !task.is_empty() => task.to_owned(),
                _ => input("Task to check > ")?.unwrap_or_default(),
            }
        } else {
            line
        };
        if task.is_empty() {
            continue;
        }
        let next = if checked {
            advisor::check(&task, &config.model_advisor, provider, &profile)?
        } else {
            advisor::choose(&task, &config.model_advisor, provider, &profile)?
        };
        let Some(next) = next else { continue };
        let prompt = handoff::prompt(pending.as_deref(), &task);
        let reply = match agent::turn(provider, session.as_deref(), &prompt, ctx, &next, false) {
            Ok(reply) => reply,
            Err(error) => {
                eprintln!("{}: {error}", provider.name());
                continue;
            }
        };
        profile = next;
        pending = None;
        let ui = rich.then(|| view::View::new(&config));
        if let Some(view) = &ui {
            view.response(provider, &reply, &profile)?;
            prompt_text = view.prompt();
        } else {
            println!("{}", reply.text);
        }
        session = Some(reply.id);
        if ctx.enabled {
            // Honor a settings change made while this turn was in flight.
            let latest = Config::load().config.context;
            if latest.enabled && monitor.observe(reply.usage, &latest, ui.as_ref()) >= 2 {
                handoff::handle(provider, &mut session, &mut pending, &latest, &mut monitor,
                    latest.automatic_handoff && ctx.automatic_handoff, false);
            }
        }
    }
    Ok(0)
}
