use super::input;
use std::io;

#[derive(Default, Debug, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Advisor {
    pub enabled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Task {
    Simple,
    Complex,
}

impl Task {
    pub fn label(self) -> &'static str {
        match self {
            Self::Simple => "Simple task",
            Self::Complex => "Complex task",
        }
    }
}

pub(super) struct Hint {
    pub task: Task,
    pub reason: &'static str,
}

// A short prompt by itself is insufficient evidence for a downgrade.
// Classify only the current request, never history, notes or terminal output.
pub(super) fn classify(line: &str) -> Option<Hint> {
    let normalized = line.to_lowercase();
    let mut simple = false;
    let mut actions = 0;
    let mut wide = false;
    let mut risky = false;
    let mut words = 0;
    let mut multiple = false;
    let mut ambiguous = false;
    for word in normalized.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        words += 1;
        match word {
            "migration" | "migrate" | "authentication" | "authorization" | "security"
            | "concurrency" | "deadlock" | "race" | "rollback" | "production" | "payments"
            | "encryption" | "regression" | "architecture" | "redesign" | "distributed"
            | "corruption" | "transactions" => risky = true,
            "typo" | "typos" | "spelling" | "grammar" | "punctuation" | "rephrase"
            | "capitalize" | "translate" | "proofread" | "whitespace" => simple = true,
            "across" | "multiple" | "entire" | "repository" | "codebase" | "endpoints"
            | "workspaces" | "services" | "modules" | "platforms" => wide = true,
            "implement" | "refactor" | "optimize" | "debug" | "benchmark" | "profile"
            | "verify" | "test" | "design" | "integrate" | "investigate" | "rewrite"
            | "deploy" | "build" | "audit" | "diagnose" | "port" => actions += 1,
            "and" | "then" | "also" | "plus" => multiple = true,
            "not" | "never" | "except" | "avoid" | "without" => ambiguous = true,
            _ => {}
        }
    }
    let reason = if risky && (!simple || wide || actions > 0) {
        "sensitive operation or system-level change"
    } else if actions >= 2 && (multiple || wide) {
        "several implementation or verification steps"
    } else if wide && actions > 0 {
        "changes spanning multiple components"
    } else if simple && !risky && !wide && !multiple && !ambiguous && actions == 0
        && words <= 30 && line.len() <= 240 && !line.contains([';', '\n', '{', '\u{60}'])
    {
        return Some(Hint { task: Task::Simple, reason: "a focused text edit" });
    } else {
        return None;
    };
    Some(Hint { task: Task::Complex, reason })
}

pub(super) fn preview(line: &str) {
    if let Some(hint) = classify(line) {
        println!("{} ({})", hint.task.label(), hint.reason);
    } else {
        println!("No clear signal. Keep your current settings.");
    }
}

pub(super) fn confirm(line: &str, advisor: &Advisor) -> io::Result<bool> {
    if advisor.enabled {
        if let Some(hint) = classify(line) {
            println!("{} ({})", hint.task.label(), hint.reason);
            return Ok(matches!(input("Send [Enter] or cancel [c] > ")?.as_deref(), Some("" | "y")));
        }
    }
    Ok(true)
}

#[test]
fn hurrdurr_local_classifier_abstains_when_unclear() {
    for s in ["", "hi", "What did we change?", "use the typographer", "do not fix that typo",
        "fix spelling and change the parser", "translate the word authentication"] {
        assert!(classify(s).is_none(), "{s}");
    }
    for s in ["Fix a typo in README.", "Please proofread this.", "Correct the spelling of colour"] {
        assert_eq!(classify(s).unwrap().task, Task::Simple);
    }
    for s in ["Debug a race condition", "Migrate authentication", "Refactor across modules",
        "Implement and benchmark the renderer", "fix a typo and deploy to production"] {
        assert_eq!(classify(s).unwrap().task, Task::Complex);
    }
}

#[test]
fn hurrdurr_advisor_and_context_are_independent() {
    use crate::config::{Config, ConfigEdit};
    let mut text = String::new();
    for (group, value, context, advisor) in [
        ("context", true, true, false), ("model_advisor", true, true, true),
        ("context", false, false, true), ("model_advisor", false, false, false),
    ] {
        text = ConfigEdit::Chat(group, "enabled", value).apply(&text);
        let config: Config = toml::from_str(&text).unwrap();
        assert_eq!(config.context.enabled, context);
        assert_eq!(config.model_advisor.enabled, advisor);
    }
}
