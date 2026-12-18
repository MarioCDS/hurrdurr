# HurrDurr v1.0.0 for Windows x64

Extract the entire ZIP into its own folder. Keep the ConPTY runtime and notices beside the executable. Launch from a terminal with `.\hurrdurr.exe --session hd-v1`. A separate session avoids attaching to a server from an older build. The fork uses Herdr's configuration path by default. To isolate your test settings, set `$env:HERDR_CONFIG_PATH = (Resolve-Path .\example.toml).Path` before launch. The example starts with both assistants disabled.

## Try a guided chat

Press **Ctrl+B**, then **S** to open Settings with the default shortcuts. Go to **chat**. Enable either **Context warnings and handoff** or **Model and effort recommendations**, or both. Click a row or press Space or Enter. Each group has separate automation options. Changes apply when you submit your next line. Both main features and both automatic actions default to off.

In a PowerShell pane, change to your project folder. Use one of these commands with an installed, signed-in native CLI available on PATH. If Windows cannot find codex.exe, HurrDurr also checks the installed OpenAI Codex desktop package. New tabs inherit the launching pane's CLI search path and provider config directory. Session-only credentials and aliases from a shell profile may need separate setup.

```powershell
& $env:HERDR_BIN_PATH chat codex
& $env:HERDR_BIN_PATH chat claude
```

In cmd.exe use `"%HERDR_BIN_PATH%" chat codex` or `"%HERDR_BIN_PATH%" chat claude`. To continue an existing supported conversation use `chat codex --resume UUID` or `chat claude --resume UUID`. Avoid running two writers against the same session.

These are line-based chats in the usual terminal pane. Submit one request per line. Paste a single line at a time. The wrapper runs Codex exec or Claude Code print mode, displays the final answer and resumes the same session on the next request. Agent availability, tool permissions, sandbox restrictions, history and billing follow your provider and its non-interactive CLI. Interactive approvals, native slash commands, full streaming and attachments belong to the providers' own interfaces. Regular shells, independent agent TUIs and desktop chats remain untouched.

## Context and handoff

The context indicator uses the latest reported model usage after a successful turn. The defaults warn at 70%, offer a handoff at 85%, and warn again at 95%. Warnings rearm if usage falls below a threshold. You can dismiss, ask again after another turn, or compact here. No timers run in idle panes.

- `/context` shows the session ID and last reading. Codex uses a last-token snapshot or the tail of the matching local UUIDv7 rollout. Claude uses the last main assistant message including cache tokens and the matching model window. Figures are approximate. Missing telemetry keeps automatic handoff inactive. Window overrides only supply a missing denominator.
- `/handoff` requests a summary from the same agent. This costs one extra turn and can omit details. Automatic handoff skips the initial question. Summary review stays on by default. Enter a line number to replace or delete a line, + to append, y to open, or Enter to cancel. Check important facts and remove sensitive information.
- New tabs use the same local workspace and directory. A short-lived authenticated loopback connection carries the notes directly to the new pane. `/notes` shows them and `/discard` clears them. The fresh provider session starts when you send the first request. The summary accompanies that request as background. The previous chat stays open.
- `/compact` starts fresh in the same pane with a summary. Turning off **Keep previous tab open** uses this mode for handoffs too. The prior provider history is retained and its ID is printed. This is a summarized restart, separate from a provider's native compaction.
- `/settings` lists the switches and config path. `/exit` ends the wrapper. A pane created for a handoff closes when its wrapper exits.

## Model advisor

`/check Fix a typo in README` and `/check Investigate a deadlock across services` preview local suggestions without a provider request. From outside a chat use `.\hurrdurr.exe chat advise "Fix a typo in README"` for a Codex preview.

The advisor uses English keyword rules. A simple edit favors low effort, a complex change favors high effort. Unclear tasks keep your current overrides. Scores are heuristic weights (0.90 and 0.95), not measured probabilities. Accept with s, send anyway with Enter, or cancel with c. Enabling automatic switching applies matching suggestions without asking. Overrides last within this guided chat. `/profile` reports the overrides, not a live account lookup. `/default` clears HurrDurr's flags. Provider session defaults can persist independently.

A model changes only when you configure a supported ID for that provider and task class. Without IDs, the advisor recommends a model tier and adjusts effort only. A CLI may reject a model or effort. HurrDurr leaves a failed request for manual correction and never automatically resubmits it. Some switches can affect costs or context size.

## Configuration

Merge these entries into the existing sections in the file shown by `/settings`. Set thresholds in increasing order between 1 and 100. Remove the comment markers and supply valid model IDs if you want to enable model changes.

```toml
[context]
enabled = false
warning_threshold = 70
handoff_threshold = 85
critical_threshold = 95
automatic_handoff = false
review_summary = true
preserve_previous_chat = true
# codex_window = 0  # replace with the actual size if the agent omits it
# claude_window = 0

[model_advisor]
enabled = false
classifier = "local"
suggest_downgrade = true
suggest_upgrade = true
automatic_switching = false
minimum_confidence = 0.85
# codex_simple_model = "your-small-model"
# codex_complex_model = "your-large-model"
# claude_simple_model = "your-small-model"
# claude_complex_model = "your-large-model"
```

This portable build is unsigned. It uses Herdr identifiers for compatibility. Avoid installing upstream updates over the fork.

## Other Windows features

1. **Agent reminders.** Right-click an idle agent in the Agents list to mark it Done again. Right-click a Done agent to clear it. A manually restored marker survives passive redraws and focus. It clears with a new agent state or when the client ends. Working and blocked agents keep their true status.
2. **Numbered tabs.** Set `show_tab_numbers = true` in the existing `[ui]` section. Rename a tab and look for the current number next to its title. Automatic tab titles are left alone.
3. **Nested folders.** In Spaces, right-click a workspace, choose Rename and enter `@/Work/Client/API`. Rename a second space to `@/Work/Client/Tests`. In the expanded sidebar click Work or Client to collapse and expand the folder. The full name, including the path, is visible in the API and saved workspace name. Rename it to `API` to move it back out. Folders are inferred from names, scoped to each machine and appear while they have members.
4. **Sync input.** Split a tab. Focus the first pane, right-click a second pane and choose **Sync input with focused pane**. Repeat on another pane to add it. Check the **SYNC** count. Try harmless text before pressing Enter. Keys and pasted text go to all linked panes, including commands and secrets. Mouse events, image paste and popup input stay separate. Use the configured prefix followed by Escape, or right-click and choose **Stop synced input** before entering anything private. Switching away from the group, zooming a pane or losing a target disarms sync. Use Herdr's menu override if an application owns right-click.
5. **Right sidebar.** Set `sidebar_right = true` under `[ui]`. Drag the inner divider to resize. Both UI options default to false. The narrow mobile layout keeps its own header.

To try the two optional settings without editing an existing config, run these commands from a new PowerShell tab in the extracted directory. The environment change applies to this shell and its children. The included sample uses a fresh named session.

```powershell
$env:HERDR_CONFIG_PATH = (Resolve-Path .\example.toml).Path
.\hurrdurr.exe --session hd-demo
```

Closing a client normally detaches it. After saving your work, end the named session and its processes with `.\hurrdurr.exe --session hd-demo server stop` or replace `hd-demo` with `hd-v1` for the first example.

## Optional Jujutsu commands

Use a recent [jj CLI](https://docs.jj-vcs.dev/latest/cli-reference/) on PATH. It is not bundled. The v0.5.0 checks used jj 0.48.0. Use a short repository path on Windows if jj fails while writing its index. From a local jj repository, with the named server already running, use the commands below. Adjust the executable path to where you extracted the package.

```powershell
hurrdurr.exe --session hd-v1 jj list
hurrdurr.exe --session hd-v1 jj add review ..\review
hurrdurr.exe --session hd-v1 jj open review
```

Add creates a jj workspace and opens it in a Space under Jujutsu. Open creates another Space for an existing workspace. `jj forget NAME` unregisters it from Jujutsu and leaves its directory and any open Space in place. These commands do not change Git worktree menus or start a background watcher.

[Source and commit history](https://github.com/MarioCDS/hurrdurr/commits/windows-light/) · [Upstream](https://github.com/herdrdev/herdr/tree/v0.9.5) · Apache-2.0. See LICENSE and THIRD-PARTY-NOTICES.
