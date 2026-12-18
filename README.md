# HurrDurr for Windows x64

HurrDurr is a Windows-focused fork of [Herdr](https://github.com/herdrdev/herdr) 0.9.5. Credit for the original terminal runtime, integrations and documentation belongs to its contributors. The fork uses its own executable, data directories, environment variables and session names.

See the [Windows setup and guided chat guide](HURRDURR.md). Run `hurrdurr.exe --session hd-v11` to start a local session.

## Terminal workspace reference

<p align="center">
  <img src="assets/logo.png" alt="hurrdurr" width="100" />
</p>

<p align="center">
  <a href="https://github.com/MarioCDS/hurrdurr">github.com/MarioCDS/hurrdurr</a> · <a href="#install">install</a> · <a href="https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/quick-start.mdx">quick start</a> · <a href="https://github.com/MarioCDS/hurrdurr/blob/windows-light/HURRDURR.md">docs</a>
</p>

<p align="center">
  English · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-666666?labelColor=333333" alt="Apache 2.0 license" /></a>
  <a href="https://github.com/MarioCDS/hurrdurr/releases"><img src="https://img.shields.io/github/downloads/MarioCDS/hurrdurr/total?labelColor=333333&color=666666" alt="total GitHub release downloads" /></a>
  <a href="https://github.com/MarioCDS/hurrdurr/stargazers"><img src="https://img.shields.io/github/stars/MarioCDS/hurrdurr?labelColor=333333&color=666666&logo=github" alt="GitHub stars" /></a>
  <a href="https://github.com/MarioCDS/hurrdurr/releases/latest"><img src="https://img.shields.io/github/v/release/MarioCDS/hurrdurr?label=release&labelColor=333333&color=666666" alt="latest stable release" /></a>
  <a href="https://formulae.brew.sh/formula/hurrdurr"><img src="https://img.shields.io/homebrew/v/hurrdurr?label=homebrew&labelColor=333333&color=666666" alt="Homebrew version" /></a>
  <a href="https://x.com/MarioCDS"><img src="https://img.shields.io/badge/follow-%40MarioCDS-000000?logo=x&logoColor=white" alt="follow @MarioCDS on X" /></a>
</p>

---

https://github.com/user-attachments/assets/043ec09f-4bdd-41d5-aee0-8fda6b83e267

**the runtime your coding agents live on.**

- **detach without stopping work** — hurrdurr keeps terminals running in a background server when you close the client or lose your SSH connection. after a server or machine restart, hurrdurr restores the saved layout and can resume supported agent sessions; the original processes do not survive. [session state →](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/session-state.mdx)
- **several machines, one window** — keep local work and saved ssh machines together, with a combined agent list and independent reconnects. [remote machines →](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/connecting-machines.mdx)
- **never hunt for the stuck one** — every pane is marked working, blocked, or idle. when an agent stops and needs an answer, hurrdurr says so.
- **agent-native** — agents drive hurrdurr through the cli and socket api: they can spawn panes, prompt each other, and wait until another agent is genuinely blocked. [agent skill →](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/agent-skill.mdx)
- **runs what you already run** — claude code, codex, cursor, opencode, grok and the rest. hurrdurr doesn't wrap or replace them; it owns their terminals. building an agent? [add hurrdurr support →](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/add-hurrdurr-support.mdx)
- **keyboard and mouse, both first-class** — tmux-style prefix keys *and* click, drag, split. pick per moment, not per tool.
- **plugins** — extend panes and workflows. [browse the marketplace →](https://github.com/MarioCDS/hurrdurr/plugins/)
- **one rust binary, no electron** — runs in whatever terminal you already use.

---

## Install

Extract the Windows x64 ZIP with its ConPTY folder intact. Launch `Start HurrDurr.cmd` or run `.\hurrdurr.exe --session hd-v11` in Windows Terminal.

Use **Ctrl+B**, then **S** to open Settings. Under **chat**, choose context warnings, model recommendations or both. In a PowerShell pane, run `& $env:HURRDURR_BIN_PATH chat codex` or `& $env:HURRDURR_BIN_PATH chat claude`. Use `/check Fix a typo in README` to see the choices. Press Enter to cancel or S to apply and send.

See [the setup guide](HURRDURR.md) for all shortcuts and configuration. Previous installations have separate runtime data. The local package can be used alongside them.

## docs

everything lives at [github.com/MarioCDS/hurrdurr/docs](https://github.com/MarioCDS/hurrdurr/blob/windows-light/HURRDURR.md): [quick start](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/quick-start.mdx) · [concepts](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/concepts.mdx) · [supported agents](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/agents.mdx) · [keyboard](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/keyboard.mdx) · [configuration](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/configuration.mdx) · [session state](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/session-state.mdx) · [connecting machines](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/connecting-machines.mdx) · [remote](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/persistence-remote.mdx) · [integrations](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/integrations.mdx) · [add hurrdurr support to your agent](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/add-hurrdurr-support.mdx) · [plugins](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/plugins.mdx) · [socket api](https://github.com/MarioCDS/hurrdurr/blob/windows-light/docs/next/website/src/content/docs/socket-api.mdx)

## thanks

every past sponsor and backer is listed in [SPONSORS.md](./SPONSORS.md) — thank you 🐑

enterprise / partnership: hey@github.com/MarioCDS/hurrdurr

## agent instructions

if you are an ai agent helping with this repository, read [`AGENTS.md`](./AGENTS.md) before making changes and read [`CONTRIBUTING.md`](./CONTRIBUTING.md) before opening issues or PRs.

## development

```bash
git clone https://github.com/MarioCDS/hurrdurr
cd hurrdurr
cargo build --release

just test        # unit tests
just check       # formatting, tests, and maintenance checks
```

## license

HurrDurr is licensed under the [Apache License 2.0](LICENSE).
