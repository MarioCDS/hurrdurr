//! On-demand bridge to local Jujutsu workspaces. No watcher or background process.
use std::io;
use std::process::Command;

fn jj() -> Command {
    let mut cmd = Command::new("jj");
    cmd.args(["--no-pager", "workspace"]);
    cmd
}

fn status(args: &[&str]) -> io::Result<i32> {
    Ok(jj().args(args).status()?.code().unwrap_or(1))
}

fn open(name: &str) -> io::Result<i32> {
    let root = jj().args(["root", "--name", name]).output()?;
    if !root.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&root.stderr));
        return Ok(root.status.code().unwrap_or(1));
    }
    let path = std::str::from_utf8(&root.stdout)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
        .trim_end_matches(['\r', '\n']);
    if !std::path::Path::new(path).is_dir() || !std::path::Path::new(path).is_absolute() {
        return Err(io::Error::other("jj did not return an existing workspace root"));
    }
    super::workspace::run_workspace_command(&[
        "create".into(), "--cwd".into(), path.into(), "--label".into(),
        format!("@/Jujutsu/{name}"), "--focus".into(),
    ])
}

pub(super) fn run(args: &[String]) -> io::Result<i32> {
    match args {
        [op] if op == "list" => status(&["list"]),
        [op, name] if op == "open" => open(name),
        [op, name, dir] if op == "add" => {
            let code = status(&["add", "--name", name, "--", dir])?;
            if code != 0 { return Ok(code); }
            let result = open(name);
            if !matches!(result, Ok(0)) {
                eprintln!("jj created the workspace. Retry with hurrdurr jj open {name}.");
            }
            result
        }
        // Forget only unregisters the workspace. Never delete working files.
        [op, name] if op == "forget" && !name.is_empty() => status(&["forget", "--", name]),
        _ => {
            println!("hurrdurr jj list | add NAME DIRECTORY | open NAME | forget NAME");
            println!("Run inside a local jj repository. Add and open need a running HurrDurr session.");
            Ok(if matches!(args, [op] if matches!(op.as_str(), "help" | "--help" | "-h")) { 0 } else { 2 })
        }
    }
}
