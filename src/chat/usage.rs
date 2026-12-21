use super::Context;
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use time::OffsetDateTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Usage {
    pub(super) used: u64,
    pub(super) window: u64,
}

impl Usage {
    pub fn new(used: Option<u64>, window: Option<u64>) -> Option<Self> {
        let used = used?;
        let window = window?;
        (window > 0 && used > 0).then_some(Self { used, window })
    }

    pub fn percent(self) -> u8 {
        (u128::from(self.used) * 100 / u128::from(self.window)).min(100) as u8
    }
}

pub(super) fn claude_tokens(usage: &Value) -> Option<u64> {
    let mut total = usage["input_tokens"].as_u64()?;
    for key in ["cache_read_input_tokens", "cache_creation_input_tokens", "output_tokens"] {
        total = total.checked_add(usage[key].as_u64().unwrap_or_default())?;
    }
    Some(total)
}

pub(super) fn codex(info: &Value, fallback: Option<u64>) -> Option<Usage> {
    Usage::new(
        info["last_token_usage"]["total_tokens"].as_u64(),
        info["model_context_window"].as_u64().or(fallback),
    )
}

// Some exec versions expose the snapshot only in the session log. Look up just
// the UUID of this invocation, in its UUIDv7 date partition plus timezone edges.
pub(super) fn rollout(id: &str, fallback: Option<u64>, model: &mut Option<String>) -> Option<Usage> {
    if !super::valid_id(id) || id.as_bytes()[14] != b'7' {
        return None;
    }
    let millis = i64::from_str_radix(&id[..13].replace('-', ""), 16).ok()?;
    let date = OffsetDateTime::from_unix_timestamp(millis / 1000).ok()?.date();
    let mut home = std::env::var_os("CODEX_HOME").map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|p| p.join(".codex")))?;
    home.push("sessions");
    let suffix = format!("-{id}.jsonl");
    for day in [Some(date), date.previous_day(), date.next_day()].into_iter().flatten() {
        let path = home.join(format!("{:04}/{:02}/{:02}", day.year(), u8::from(day.month()), day.day()));
        let Ok(entries) = std::fs::read_dir(path) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("rollout-") || !name.ends_with(&suffix) {
                continue;
            }
            if !entry.file_type().ok()?.is_file() {
                return None;
            }
            let mut file = std::fs::File::open(entry.path()).ok()?;
            let start = file.metadata().ok()?.len().saturating_sub(256 * 1024);
            file.seek(SeekFrom::Start(start)).ok()?;
            let mut buf = Vec::new();
            file.take(256 * 1024).read_to_end(&mut buf).ok()?;
            return rollout_snapshot(&buf, fallback, model);
        }
    }
    None
}

// Read only the current turn in the existing bounded tail. Never infer a
// model from a tool call, an older turn or the assistant's response text.
fn rollout_snapshot(buf: &[u8], fallback: Option<u64>, model: &mut Option<String>) -> Option<Usage> {
    let mut usage = None;
    for line in buf.rsplit(|b| *b == b'\n') {
        if !line.windows(11).any(|s| matches!(s, b"token_count" | b"task_starte" | b"turn_contex")) {
            continue;
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else { continue };
        let payload = &v["payload"];
        match (v["type"].as_str(), payload["type"].as_str()) {
            (Some("event_msg"), Some("task_started")) => break,
            (Some("event_msg"), Some("token_count")) if usage.is_none() => {
                usage = Some(codex(&payload["info"], fallback));
            }
            (Some("turn_context"), _) if model.is_none() => {
                *model = payload["model"].as_str().and_then(super::view::model_name);
            }
            _ => {}
        }
        if model.is_some() && usage.is_some() { break; }
    }
    usage.flatten()
}

#[test]
fn hurrdurr_rollout_uses_current_turn_only() {
    let data = br#"{"type":"turn_context","payload":{"model":"old"}}
{"type":"event_msg","payload":{"type":"task_started"}}
{"type":"turn_context","payload":{"model":"current"}}
{"type":"event_msg","payload":{"type":"token_count","info":{"model_context_window":100,"last_token_usage":{"total_tokens":25}}}}"#;
    let mut model = None;
    assert_eq!(rollout_snapshot(data, None, &mut model).unwrap().percent(), 25);
    assert_eq!(model.as_deref(), Some("current"));
    let mut model = None;
    let new_turn = br#"{"type":"turn_context","payload":{"model":"old"}}
{"type":"event_msg","payload":{"type":"task_started"}}"#;
    assert!(rollout_snapshot(new_turn, None, &mut model).is_none());
    assert!(model.is_none());
}

#[derive(Default)]
pub(super) struct Monitor {
    last: Option<Usage>,
    level: usize,
}

impl Monitor {
    pub fn remind(&mut self) {
        self.level = self.level.min(1);
    }

    pub fn status(&self, ctx: &Context, ui: Option<&super::view::View>) {
        if let (true, Some(usage), Some(view)) = (ctx.enabled, self.last, ui) {
            println!("{}", view.context_line(usage, ctx));
            return;
        }
        match (ctx.enabled, self.last) {
            (false, _) => println!("Context warnings off. Enable in Settings > chat."),
            (true, None) => println!("Context unavailable. Waiting for a usage snapshot and window size."),
            (true, Some(u)) => println!("Context ~{}% ({} / {} tokens)", u.percent(), u.used, u.window),
        }
    }

    pub fn observe(&mut self, usage: Option<Usage>, ctx: &Context, ui: Option<&super::view::View>) -> usize {
        self.last = usage;
        if usage.is_none() || ui.is_some() {
            self.status(ctx, ui);
        }
        let Some(usage) = usage.filter(|_| ctx.enabled) else { return 0 };
        let [a, b, c] = [ctx.warning_threshold, ctx.handoff_threshold, ctx.critical_threshold];
        if !(0 < a && a < b && b < c && c <= 100) {
            eprintln!("Check [context] thresholds. Expected 0 < warn < handoff < critical <= 100.");
            return 0;
        }
        let level = [a, b, c].into_iter().filter(|&t| usage.percent() >= t).count();
        let crossed = level > self.level;
        self.level = level;
        if !crossed {
            return 0;
        }
        if ui.is_none() { self.status(ctx, None); }
        println!("{}", match level {
            1 => "Context is filling up. Consider wrapping up this task.",
            2 => "Consider continuing in a fresh chat with a summary.",
            _ => "Context nearly full. Save a summary before continuing.",
        });
        level
    }
}

#[test]
fn hurrdurr_context_edges_and_recovery() {
    let mut ctx = Context::default();
    let mut monitor = Monitor::default();
    assert_eq!(monitor.observe(Usage::new(Some(99), Some(100)), &ctx, None), 0);
    ctx.enabled = true;
    for (pct, expected) in [(69,0), (70,1), (79,0), (85,2), (89,0), (100,3), (15,0), (95,3)] {
        assert_eq!(monitor.observe(Usage::new(Some(pct), Some(100)), &ctx, None), expected);
    }
    ctx.warning_threshold = 99;
    assert_eq!(monitor.observe(None, &ctx, None), 0);
    assert_eq!(Usage::new(Some(30), Some(0)), None);
    assert!(codex(&serde_json::json!({"input_tokens": 1500}), Some(2000)).is_none());
    assert_eq!(codex(&serde_json::json!({"last_token_usage":{"total_tokens": 3},
        "model_context_window": 4}), None).unwrap().percent(), 75);
}
