# HurrDurr v0.5.0 for Windows x64

HurrDurr is a Windows fork of Herdr 0.9.5. It retains the upstream terminal, scrollback, agent manifests, configuration and endpoint formats. The compiled Windows package is portable and unsigned.

## Start a separate test session

Extract the entire ZIP. Keep hurrdurr.exe, conpty and THIRD-PARTY-NOTICES together. Open Windows Terminal in the extracted folder.

```powershell
.\hurrdurr.exe --session hurrdurr
```

This keeps the server separate from Herdr's default session. It still shares Herdr configuration and integration paths. The executable reports both versions with `--version`. Herdr names in protocol information, help examples, environment variables, config paths and integrations are expected. Substitute `hurrdurr.exe` when following upstream commands. Avoid `update` unless you intend to install upstream Herdr over this fork.

## Try the features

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

Closing a client normally detaches it. After saving your work, end the named session and its processes with `.\hurrdurr.exe --session hd-demo server stop` or replace `hd-demo` with `hurrdurr` for the first example.

## Optional Jujutsu commands

Use a recent [jj CLI](https://docs.jj-vcs.dev/latest/cli-reference/) on PATH. It is not bundled. I tested jj 0.48.0. Use a short repository path on Windows if jj fails while writing its index. From a local jj repository, with the named server already running, use the commands below. Adjust the executable path to where you extracted the package.

```powershell
hurrdurr.exe --session hurrdurr jj list
hurrdurr.exe --session hurrdurr jj add review ..\review
hurrdurr.exe --session hurrdurr jj open review
```

Add creates a jj workspace and opens it in a Space under Jujutsu. Open creates another Space for an existing workspace. `jj forget NAME` unregisters it from Jujutsu and leaves its directory and any open Space in place. These commands do not change Git worktree menus or start a background watcher.

[Source and commit history](https://github.com/MarioCDS/hurrdurr/commits/windows-light/) · [Upstream](https://github.com/herdrdev/herdr/tree/v0.9.5) · Apache-2.0. See LICENSE and THIRD-PARTY-NOTICES.
