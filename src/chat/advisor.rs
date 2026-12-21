use super::{input, Provider};
use std::io;

#[derive(Debug, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Advisor {
    pub enabled: bool,
    pub suggest_downgrade: bool,
    pub suggest_upgrade: bool,
    pub automatic_switching: bool,
    minimum_confidence: f64,
    classifier: Option<String>,
    codex_simple_model: Option<String>,
    codex_complex_model: Option<String>,
    claude_simple_model: Option<String>,
    claude_complex_model: Option<String>,
}

impl Default for Advisor {
    fn default() -> Self {
        Self {
            enabled: false,
            suggest_downgrade: true,
            suggest_upgrade: true,
            automatic_switching: false,
            minimum_confidence: 0.85,
            classifier: None,
            codex_simple_model: None,
            codex_complex_model: None,
            claude_simple_model: None,
            claude_complex_model: None,
        }
    }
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Profile {
    pub(super) model: Option<String>,
    pub(super) effort: Option<&'static str>,
}

impl Profile {
    pub fn display(&self) -> String {
        format!("{} / {} effort", self.model.as_deref().unwrap_or("provider model"),
            self.effort.unwrap_or("provider"))
    }

    pub fn apply(&self, cmd: &mut std::process::Command, provider: Provider) {
        if let Some(model) = &self.model {
            cmd.args(["--model", model]);
        }
        if let Some(effort) = self.effort {
            match provider {
                Provider::Codex => {
                    cmd.arg("-c").arg(format!("model_reasoning_effort=\"{effort}\""));
                }
                Provider::Claude => { cmd.args(["--effort", effort]); }
            }
        }
    }
}

impl Advisor {
    fn recommendation(&self, hint: &Hint, provider: Provider) -> Option<Profile> {
        if !(0.0..=1.0).contains(&self.minimum_confidence)
            || hint.confidence() < self.minimum_confidence || self.classifier.as_deref().unwrap_or("local") != "local"
        {
            return None;
        }
        let (model, effort) = match hint.task {
            Task::Simple if self.suggest_downgrade => (
                if provider == Provider::Codex { &self.codex_simple_model } else { &self.claude_simple_model },
                "low"
            ),
            Task::Complex if self.suggest_upgrade => (
                if provider == Provider::Codex { &self.codex_complex_model } else { &self.claude_complex_model },
                "high"
            ),
            _ => return None,
        };
        if let Some(name) = model {
            if name.is_empty() || name.starts_with('-') || name.len() > 128 ||
                !name.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.:/[]".contains(&c)) {
                return None;
            }
        }
        Some(Profile { model: model.clone(), effort: Some(effort) })
    }
}

impl Hint {
    // Relative policy weights, not statistically calibrated probabilities.
    fn confidence(&self) -> f64 {
        match self.task {
            Task::Simple => 0.90,
            Task::Complex => 0.95,
        }
    }

    fn show(&self, next: &Profile) {
        println!("{} ({})", self.task.label(), self.reason);
        let tier = match self.task { Task::Simple => "smaller", Task::Complex => "stronger" };
        if next.model.is_none() {
            println!("Consider a {tier} model. No model ID configured, so only effort will change.");
        }
        println!("Suggested  {}", next.display());
    }
}

pub(super) fn preview(line: &str, advisor: &Advisor, provider: Provider) {
    if let Some(hint) = classify(line) {
        if let Some(next) = advisor.recommendation(&hint, provider) {
            hint.show(&next);
            return;
        }
    }
    println!("No recommendation. Keep your current settings.");
}

// An explicit check never authorizes a send by itself. Automatic switching
// applies only to ordinary chat input. A manual effort overrides the suggested
// effort while retaining its model, or the current model if there is no suggestion.
fn resolve(
    key: &str,
    current: &Profile,
    suggested: Option<&Profile>,
    checked: bool,
) -> Option<Profile> {
    let choice = key.trim().to_ascii_lowercase();
    let effort = match choice.as_str() {
        "s" | "y" | "yes" | "apply" => return suggested.cloned(),
        "k" | "keep" => return Some(current.clone()),
        "" if !checked => return Some(current.clone()),
        "l" | "low" => "low",
        "m" | "medium" => "medium",
        "h" | "high" => "high",
        "x" | "xhigh" => "xhigh",
        _ => return None,
    };
    Some(Profile {
        model: suggested.and_then(|p| p.model.clone()).or_else(|| current.model.clone()),
        effort: Some(effort),
    })
}

fn decide(
    line: &str,
    advisor: &Advisor,
    provider: Provider,
    current: &Profile,
    checked: bool,
) -> io::Result<Option<Profile>> {
    if !checked && !advisor.enabled {
        return Ok(Some(Profile::default()));
    }
    let hint = classify(line);
    let next = hint.as_ref().and_then(|h| advisor.recommendation(h, provider));
    if !checked && next.as_ref().is_none_or(|p| p == current) {
        return Ok(Some(current.clone()));
    }
    println!("Current    {}", current.display());
    if let (Some(hint), Some(suggestion)) = (&hint, &next) {
        hint.show(suggestion);
        if !checked && advisor.automatic_switching {
            println!("Automatic switching enabled. Applying suggestion.");
            return Ok(next);
        }
        println!("[s] Apply recommendation and send");
    } else {
        println!("No clear recommendation. Choose an effort or keep the current profile.");
    }
    println!("Set effort and send    [l] low   [m] medium   [h] high   [x] extra high");
    let prompt = if checked {
        "[k] Send with current settings   [Enter/c] Cancel > "
    } else {
        "[Enter/k] Send with current settings   [c] Cancel > "
    };
    let choice = input(prompt)?;
    let selected = choice.as_deref().and_then(|s| resolve(s, current, next.as_ref(), checked));
    if let Some(selected) = &selected {
        println!("Sending with {}", selected.display());
    } else {
        println!("Cancelled. Nothing sent.");
    }
    Ok(selected)
}

pub(super) fn choose(
    line: &str,
    advisor: &Advisor,
    provider: Provider,
    current: &Profile,
) -> io::Result<Option<Profile>> {
    decide(line, advisor, provider, current, false)
}

pub(super) fn check(
    line: &str,
    advisor: &Advisor,
    provider: Provider,
    current: &Profile,
) -> io::Result<Option<Profile>> {
    decide(line, advisor, provider, current, true)
}

#[test]
fn hurrdurr_check_needs_consent_and_can_override_effort() {
    let initial = Profile { model: Some("initial".into()), effort: Some("medium") };
    let next = Profile { model: Some("recommended".into()), effort: Some("high") };
    for key in ["", "c", "no", "unknown", "/exit"] {
        assert_eq!(resolve(key, &initial, Some(&next), true), None);
    }
    assert_eq!(resolve("s", &initial, None, true), None);
    assert_eq!(resolve("Y", &initial, Some(&next), true), Some(next.clone()));
    assert_eq!(resolve("k", &initial, Some(&next), true), Some(initial.clone()));
    assert_eq!(resolve("", &initial, Some(&next), false), Some(initial.clone()));
    for (key, effort) in [("l","low"), ("medium","medium"), ("h","high"), ("x","xhigh")] {
        let p = resolve(key, &initial, Some(&next), true).unwrap();
        assert_eq!(p.model, next.model);
        assert_eq!(p.effort, Some(effort));
    }
    assert_eq!(resolve("l", &initial, None, true).unwrap().model, initial.model);
}

#[test]
fn hurrdurr_auto_switch_is_opt_in_and_respects_disabled_advisor() {
    let provider = Provider::Codex;
    let initial = Profile::default();
    let mut policy = Advisor::default();
    assert!(!policy.automatic_switching);
    policy.automatic_switching = true;
    let choose_task = |s, p: &Advisor| choose(s, p, provider, &initial).unwrap().unwrap();
    assert_eq!(choose_task("fix typo", &policy), initial);
    policy.enabled = true;
    assert_eq!(choose_task("fix typo", &policy).effort, Some("low"));
    assert_eq!(choose_task("debug a deadlock", &policy).effort, Some("high"));
    assert_eq!(choose_task("next", &policy), initial);
    policy.suggest_downgrade = false;
    assert_eq!(choose_task("fix typo", &policy), initial);
}

#[test]
fn hurrdurr_recommendations_respect_policy_and_provider_flags() {
    let mut config = Advisor::default();
    let simple = classify("correct this typo").unwrap();
    let complex = classify("audit authentication").unwrap();
    config.suggest_upgrade = false;
    assert!(config.recommendation(&complex, Provider::Claude).is_none());
    config.codex_simple_model = Some("mini-test".into());
    let mut cmd = std::process::Command::new("unused");
    config.recommendation(&simple, Provider::Codex).unwrap().apply(&mut cmd, Provider::Codex);
    assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["--model", "mini-test", "-c", "model_reasoning_effort=\"low\""]);
    config.suggest_upgrade = true;
    let mut cmd = std::process::Command::new("unused");
    config.recommendation(&complex, Provider::Claude).unwrap().apply(&mut cmd, Provider::Claude);
    assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["--effort", "high"]);
    config.minimum_confidence = 1.0;
    assert!(config.recommendation(&simple, Provider::Codex).is_none());
    config.minimum_confidence = 0.5;
    config.codex_simple_model = Some("--no".into());
    assert!(config.recommendation(&simple, Provider::Codex).is_none());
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
