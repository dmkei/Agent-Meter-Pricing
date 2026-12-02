//! One-click "connect": opens a terminal that installs an agent's CLI if needed and starts
//! its login, then watches for the login to land and refreshes usage.
//! AgentMeter itself never sees passwords; it only reads the files the CLIs write.

use crate::state::{AppState, UsageCmd};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

struct Agent {
    id: &'static str,
    name: &'static str,
    exe: &'static str,
    /// npm package; empty when the agent only ships an official installer.
    npm: &'static str,
    /// Official installer (bash) and the folder it installs into, used when there is no
    /// npm package or no Node.js. Empty: Node.js is required.
    official_sh: &'static str,
    official_dir_sh: &'static str,
    /// What to run once the CLI exists.
    login: &'static str,
    hint: &'static str,
}

/// The connect terminal's text.
struct Msg {
    connecting: &'static str,
    installing: &'static str,
    failed: &'static str,
    done: &'static str,
    official: &'static str,
    need_node: &'static str,
}

const EN: Msg = Msg {
    connecting: "login setup",
    installing: " isn't installed, installing it first.",
    failed: "Installation failed. Check the messages above.",
    done: "AgentMeter notices when the login is done. You can close this window afterwards.",
    official: "Installing with the official installer...",
    need_node: "Node.js is needed. Install the LTS version from https://nodejs.org, then press [Connect] again.",
};

const AGENTS: [Agent; 3] = [
    Agent {
        id: "claude",
        name: "Claude Code",
        exe: "claude",
        npm: "@anthropic-ai/claude-code",
        official_sh: "curl -fsSL https://claude.ai/install.sh | bash",
        official_dir_sh: "$HOME/.local/bin",
        login: "claude",
        hint: "Log in with your Claude account. If no login screen appears, type /login.",
    },
    Agent {
        id: "codex",
        name: "Codex",
        exe: "codex",
        npm: "@openai/codex",
        official_sh: "",
        official_dir_sh: "",
        login: "codex login",
        hint: "Log in with your ChatGPT account in the browser that opens.",
    },
    Agent {
        id: "gemini",
        name: "Gemini CLI",
        exe: "gemini",
        npm: "@google/gemini-cli",
        official_sh: "",
        official_dir_sh: "",
        login: "gemini",
        hint: "Choose 'Login with Google' and log in in the browser.",
    },
];

fn agent(id: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|a| a.id == id)
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Files whose presence means the CLI is logged in (same places the collectors read).
fn login_files(id: &str) -> Vec<PathBuf> {
    let h = home();
    match id {
        "claude" => {
            let mut dirs: Vec<PathBuf> = env_dir("CLAUDE_CONFIG_DIR").into_iter().collect();
            dirs.push(h.join(".config").join("claude"));
            dirs.push(h.join(".claude"));
            dirs.into_iter()
                .map(|d| d.join(".credentials.json"))
                .collect()
        }
        "codex" => vec![env_dir("CODEX_HOME")
            .unwrap_or_else(|| h.join(".codex"))
            .join("auth.json")],
        "gemini" => vec![env_dir("GEMINI_CLI_HOME")
            .unwrap_or(h)
            .join(".gemini")
            .join("oauth_creds.json")],
        _ => vec![],
    }
}

fn logged_in(id: &str) -> bool {
    if login_files(id).iter().any(|p| p.is_file()) {
        return true;
    }
    if id == "claude" {
        return std::process::Command::new("security")
            .args(["find-generic-password", "-s", "Claude Code-credentials"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
    false
}

/// The newest modification time of the login files (to notice a fresh login).
fn login_stamp(id: &str) -> Option<std::time::SystemTime> {
    login_files(id)
        .iter()
        .filter_map(|p| p.metadata().ok()?.modified().ok())
        .max()
}

/// PATH as this process saw it at start, plus the folders installers put CLIs in
/// (a CLI installed after AgentMeter started is still found).
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    let h = home();
    dirs.push(h.join(".local").join("bin"));
    dirs.push(h.join(".npm-global").join("bin"));
    dirs.push(PathBuf::from("/usr/local/bin"));
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    // apps started from Finder or at login get a bare PATH (/usr/bin:/bin:…), so
    // also look where the official installers and the usual Node/Bun setups put CLIs
    dirs.push(h.join(".claude").join("local"));
    dirs.push(h.join(".bun").join("bin"));
    dirs.push(h.join(".volta").join("bin"));
    dirs.push(h.join("Library").join("pnpm"));
    dirs.push(PathBuf::from("/opt/local/bin"));
    dirs
}

fn find_exe(name: &str) -> Option<PathBuf> {
    search_dirs()
        .into_iter()
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// `{ claude: { cli, login, supported }, … }` for the dashboard.
pub fn status() -> Value {
    let mut out = serde_json::Map::new();
    for a in &AGENTS {
        out.insert(
            a.id.into(),
            json!({ "supported": true, "cli": find_exe(a.exe).is_some(), "login": logged_in(a.id) }),
        );
    }
    out.insert("grok".into(), json!({ "supported": false }));
    Value::Object(out)
}

fn texts(a: &Agent) -> (&'static Msg, &'static str) {
    (&EN, a.hint)
}

fn sh_script(a: &Agent) -> String {
    let (m, hint) = texts(a);
    let no_node = if !a.official_sh.is_empty() {
        format!(
            "  echo \"{}\"\n  {}\n  export PATH=\"{}:$PATH\"\n",
            m.official, a.official_sh, a.official_dir_sh
        )
    } else {
        format!("  echo \"{}\"\n  exit 0\n", m.need_node)
    };
    let s = format!(
        "#!/bin/bash\n\
         export PATH=\"$HOME/.local/bin:/usr/local/bin:/opt/homebrew/bin:$PATH\"\n\
         echo \"[AgentMeter] {name} {connecting}\"\n\
         if ! command -v {exe} >/dev/null; then\n\
         \x20 echo \"{name}{installing}\"\n\
         \x20 if {npm_ok}; then npm install -g {npm}; else\n{no_node}  fi\n\
         fi\n\
         if ! command -v {exe} >/dev/null; then echo \"{failed}\"; exit 1; fi\n\
         echo\n\
         echo \"{hint}\"\n\
         echo \"{done}\"\n\
         echo\n\
         {login}\n",
        name = a.name,
        exe = a.exe,
        npm = a.npm,
        npm_ok = if a.npm.is_empty() {
            "false"
        } else {
            "command -v npm >/dev/null"
        },
        login = a.login,
        connecting = m.connecting,
        installing = m.installing,
        failed = m.failed,
        done = m.done,
    );
    s
}

fn open_terminal(path: &Path) -> std::io::Result<()> {
    std::process::Command::new("open")
        .args(["-a", "Terminal"])
        .arg(path)
        .spawn()?;
    Ok(())
}

/// Start the connect flow for one agent; returns once the terminal is open.
pub fn connect(app: &AppHandle, id: &str) -> Result<(), String> {
    let a = agent(id).ok_or("This agent has no login to connect")?;
    let dir = app.state::<AppState>().data_dir.join("setup");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("connect-{}.command", a.id));
    std::fs::write(&path, sh_script(a)).map_err(|e| e.to_string())?;
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
    }
    open_terminal(&path).map_err(|e| format!("Couldn't open a terminal: {e}"))?;
    watch(app.clone(), a.id);
    Ok(())
}

/// Poll for the login files to appear or change (up to 15 minutes), then refresh.
fn watch(app: AppHandle, id: &'static str) {
    let before = login_stamp(id);
    std::thread::spawn(move || {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(15 * 60) {
            std::thread::sleep(Duration::from_secs(2));
            let now = login_stamp(id);
            if now.is_some() && now != before && logged_in(id) {
                // give the CLI a moment to finish writing
                std::thread::sleep(Duration::from_secs(1));
                app.state::<AppState>()
                    .send_usage(UsageCmd::Refresh { force: true });
                let _ = app.emit(
                    "event",
                    json!({ "type": "setup", "agent": id, "status": status() }),
                );
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_well_formed() {
        let dir = std::env::temp_dir().join("agentmeter-setup-test");
        std::fs::create_dir_all(&dir).unwrap();
        for a in AGENTS.iter() {
            let sh = sh_script(a);
            let p = dir.join(format!("{}.sh", a.id));
            std::fs::write(&p, &sh).unwrap();
            let ok = std::process::Command::new("bash")
                .arg("-n")
                .arg(&p)
                .status()
                .unwrap();
            assert!(ok.success(), "bash syntax: {}", a.id);
            assert!(sh.contains(a.login));
        }
    }
}
