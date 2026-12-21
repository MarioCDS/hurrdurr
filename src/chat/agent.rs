use super::{usage, valid_id, Context, Provider};
use serde_json::Value;
use std::io::{self, BufRead, Write};
use std::process::{Command, Stdio};

#[derive(Default)]
pub(super) struct Reply {
    pub id: String,
    pub text: String,
    pub usage: Option<usage::Usage>,
    pub model: Option<String>,
}

#[derive(Default)]
struct Stream {
    reply: Reply,
    done: bool,
    error: Option<String>,
    last_tokens: Option<u64>,
    last_model: String,
}

// Agent output is untrusted terminal text, including in review prompts.
pub(super) fn plain(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

impl Stream {
    fn read(&mut self, provider: Provider, v: &Value, ctx: &Context) {
        let kind = v["type"].as_str().unwrap_or_default();
        let reply = &mut self.reply;
        if provider == Provider::Codex
            && matches!(kind, "thread.started" | "turn.started" | "turn.completed")
        {
            if let Some(model) = v["model"].as_str().and_then(super::view::model_name) {
                reply.model = Some(model);
            }
        }
        match (provider, kind) {
            (Provider::Codex, "thread.started") => {
                reply.id = v["thread_id"].as_str().unwrap_or_default().into();
            }
            (Provider::Codex, "item.completed") if v["item"]["type"] == "agent_message" => {
                if let Some(text) = v["item"]["text"].as_str() {
                    reply.text = plain(text);
                }
            }
            (Provider::Codex, "turn.completed") => {
                self.done = true;
                // Turn totals may include many tool calls. Only use the last context snapshot.
                if ctx.enabled {
                    reply.usage = usage::codex(&v["usage"], ctx.codex_window);
                }
            }
            (Provider::Codex, "turn.failed") => {
                self.error = Some(plain(v["error"]["message"].as_str().unwrap_or("turn failed")));
            }
            (Provider::Claude, "assistant") if v["parent_tool_use_id"].is_null() => {
                let message = &v["message"];
                reply.model = message["model"].as_str().and_then(super::view::model_name);
                if ctx.enabled {
                    self.last_model = message["model"].as_str().unwrap_or_default().into();
                    self.last_tokens = usage::claude_tokens(&message["usage"]);
                }
            }
            (Provider::Claude, "result") => {
                self.done = true;
                reply.id = v["session_id"].as_str().unwrap_or_default().into();
                reply.text = plain(v["result"].as_str().unwrap_or_default());
                if v["is_error"] == true || v["subtype"] != "success" {
                    self.error = Some(reply.text.clone());
                }
                if reply.model.is_none() {
                    if let Some(models) = v["modelUsage"].as_object().filter(|m| m.len() == 1) {
                        reply.model = models.keys().next().and_then(|s| super::view::model_name(s));
                    }
                }
                if ctx.enabled {
                    let window = v["modelUsage"][self.last_model.as_str()]["contextWindow"]
                        .as_u64().or(ctx.claude_window);
                    reply.usage = usage::Usage::new(self.last_tokens, window);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn turn(
    provider: Provider,
    session: Option<&str>,
    prompt: &str,
    ctx: &Context,
    profile: &super::advisor::Profile,
    summarizing: bool,
) -> io::Result<Reply> {
    let _status = super::progress::Progress::start(summarizing);
    let mut cmd = Command::new(provider.name());
    match provider {
        Provider::Codex => {
            cmd.arg("exec");
            if summarizing { cmd.args(["--sandbox", "read-only"]); }
            if let Some(id) = session {
                cmd.args(["resume", id]);
            }
            profile.apply(&mut cmd, provider);
            cmd.args(["--json", "--skip-git-repo-check", "-"]);
        }
        Provider::Claude => {
            profile.apply(&mut cmd, provider);
            if summarizing { cmd.args(["--tools", ""]); }
            cmd.args(["-p", "--verbose", "--output-format", "stream-json"]);
            if let Some(id) = session {
                cmd.args(["--resume", id]);
            }
        }
    }
    let launch = |command: &mut Command| {
        command
            .env_remove("HURRDURR_HANDOFF")
            .env_remove("HURRDURR_CHAT")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
    };
    // Retry only before a process has started. Never replay a failed agent turn.
    let mut child = match launch(&mut cmd) {
        Err(e) if e.kind() == io::ErrorKind::NotFound && provider == Provider::Codex => {
            let path = crate::platform::packaged_codex().ok_or(e)?;
            launch(Command::new(path).args(cmd.get_args()))?
        }
        result => result?,
    };
    let mut stream = Stream::default();
    let result = (|| -> io::Result<()> {
        child.stdin.take().unwrap().write_all(prompt.as_bytes())?;
        let reader = io::BufReader::new(child.stdout.take().unwrap());
        for line in reader.lines() {
            let line = line?;
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                stream.read(provider, &value, ctx);
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    if let Some(error) = stream.error {
        return Err(io::Error::other(format!("turn failed {error}")));
    }
    let mut reply = stream.reply;
    if !status.success() || !stream.done || !valid_id(&reply.id) || reply.text.trim().is_empty()
        || session.is_some_and(|id| id != reply.id)
    {
        return Err(io::Error::other(format!("incomplete or mismatched session ({status})")));
    }
    if ctx.enabled && provider == Provider::Codex && reply.usage.is_none() {
        reply.usage = usage::rollout(&reply.id, ctx.codex_window, &mut reply.model);
    }
    Ok(reply)
}

#[test]
fn hurrdurr_agent_stream_ignores_nested_usage_and_control_codes() {
    let ctx = Context { enabled: true, ..Default::default() };
    let mut stream = Stream::default();
    for line in [
        r#"{"type":"assistant","message":{"model":"a","usage":{"input_tokens":10,"cache_read_input_tokens":61,"output_tokens":5}}}"#,
        r#"{"type":"assistant","parent_tool_use_id":"tool","message":{"model":"b","usage":{"input_tokens":1}}}"#,
        r#"{"type":"result","subtype":"success","result":"ok\u001b","modelUsage":{"a":{"contextWindow":100}}}"#,
    ] {
        stream.read(Provider::Claude, &serde_json::from_str(line).unwrap(), &ctx);
    }
    assert_eq!(stream.reply.text, "ok");
    assert_eq!(stream.reply.model.as_deref(), Some("a"));
    assert_eq!(stream.reply.usage.unwrap().percent(), 76);
}
