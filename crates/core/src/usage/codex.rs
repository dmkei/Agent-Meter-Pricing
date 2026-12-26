//! OpenAI Codex CLI
//! * Rollouts: `$CODEX_HOME/sessions/YYYY/MM/DD/rollout-*.jsonl`
//! * `event_msg` records with `payload.type == "token_count"` carry
//!   `info.total_token_usage` / `info.last_token_usage` and
//!   `rate_limits.primary|secondary { used_percent, window_minutes, resets_at }`
//!   (primary = 5-hour window, secondary = weekly window on paid plans).
//! * Limits are also asked from the same endpoint Codex itself uses
//!   (`GET chatgpt.com/backend-api/wham/usage`, with the login Codex stored in `auth.json`),
//!   so use on other computers and in the cloud shows up too. Read-only: the token is never
//!   refreshed or written; if it has expired, the log values are used until Codex runs again.
//! * Codex also runs sessions on its own (memory consolidation when the app starts, guardian
//!   command reviews). Their tokens count, but they are not user activity and their limit
//!   snapshots are not used.

use super::common::*;
use super::files::{dedup_paths, list_files, split_paths, ListOptions};
use super::ledger::{Ledger, Tokens};
use crate::time::{parse_time, DAY};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What we know about a rollout file from its context records.
#[derive(Default)]
struct FileCtx {
    model: Option<String>,
    project: Option<String>,
    session: Option<String>,
    /// A session Codex started by itself.
    background: bool,
}

impl FileCtx {
    fn apply(&mut self, payload: &Value) {
        if let Some(m) = str_of(payload.get("model")) {
            self.model = Some(m.to_string());
        }
        if let Some(p) = str_of(payload.get("cwd")).and_then(project_name) {
            self.project = Some(p);
        }
        // work Codex hands to another thread belongs to the one that asked for it; the first
        // meta is the file's own, later ones are copied history
        if self.session.is_none() {
            self.session = str_of(payload.get("parent_thread_id"))
                .or_else(|| str_of(payload.get("id")))
                .map(String::from);
        }
        if payload.get("source").is_some() || payload.get("thread_source").is_some() {
            self.background = is_background(payload);
        }
    }
}

/// `session_meta.source` is `"cli"`, `"vscode"`, … or `{ "internal": "memory_consolidation" }`;
/// newer builds also write `thread_source`.
fn is_background(meta: &Value) -> bool {
    let internal = match meta.get("source") {
        Some(Value::Object(m)) => m.keys().any(|k| k.eq_ignore_ascii_case("internal")),
        Some(Value::String(s)) => s.to_ascii_lowercase().starts_with("internal"),
        _ => false,
    };
    internal
        || matches!(
            str_of(meta.get("thread_source")),
            Some("memory_consolidation" | "guardian_review")
        )
}

/// The first line of a rollout is its `session_meta`; read it when we resume a file mid-way.
fn read_meta(path: &Path) -> Option<FileCtx> {
    use std::io::{BufRead, Read};
    let f = std::fs::File::open(path).ok()?;
    let mut line = String::new();
    std::io::BufReader::new(f.take(4 << 20))
        .read_line(&mut line)
        .ok()?;
    let rec: Value = serde_json::from_str(line.trim()).ok()?;
    if str_of(rec.get("type")) != Some("session_meta") {
        return None;
    }
    let mut fc = FileCtx::default();
    fc.apply(rec.get("payload")?);
    Some(fc)
}

/// `session_index.jsonl` holds the name of every thread; the last line for an id wins.
fn read_titles(ledger: &mut Ledger, home: &Path) {
    let text = std::fs::read_to_string(home.join("session_index.jsonl")).unwrap_or_default();
    for rec in text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if let (Some(id), Some(name)) = (str_of(rec.get("id")), str_of(rec.get("thread_name"))) {
            ledger.set_title("codex", id, name, true);
        }
    }
}

pub const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";

#[derive(Default)]
pub struct Codex {
    files: HashMap<PathBuf, FileCtx>,
    /// Window id -> when snapshots started contradicting the known value (see `contradicted_by`).
    held: HashMap<String, i64>,
}

impl Codex {
    fn homes(ctx: &Ctx) -> Vec<PathBuf> {
        let mut dirs = vec![];
        if let Some(v) = ctx.env.var("CODEX_HOME") {
            dirs.extend(split_paths(v, &ctx.env.home));
        }
        dirs.push(ctx.env.home.join(".codex"));
        dirs.extend(split_paths(&ctx.cfg.extra_paths, &ctx.env.home));
        dedup_paths(dirs)
    }
}

impl Provider for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }
    fn name(&self) -> &'static str {
        "Codex"
    }

    fn scan(&mut self, ctx: &mut Ctx, now: i64) -> usize {
        let since = now - ctx.lookback_days * DAY;
        let mut files = 0;
        let mut snaps = Vec::new();
        for home in Self::homes(ctx) {
            read_titles(ctx.ledger, &home);
            for sub in ["sessions", "archived_sessions"] {
                let root = home.join(sub);
                // Folders are named after the day a session started, and a session can go on for
                // weeks: only the file's own date says whether it has anything new.
                let list = list_files(
                    &root,
                    &ListOptions {
                        matches: &|n| n.ends_with(".jsonl"),
                        skip_dir: None,
                        modified_since: since,
                        max_depth: 4,
                    },
                );
                for f in list {
                    files += 1;
                    if !self.files.contains_key(&f.path) {
                        // cache the miss too, or old rollouts get reopened on every scan
                        let fc = read_meta(&f.path).unwrap_or_default();
                        self.files.insert(f.path.clone(), fc);
                    }
                    let ledger = &mut *ctx.ledger;
                    let snaps = &mut snaps;
                    let files_ctx = &mut self.files;
                    let path = f.path.clone();
                    let _ = ctx.cursors.read_jsonl(
                        &f,
                        &[b"\"token_count\"", b"\"turn_context\"", b"\"session_meta\""],
                        now,
                        &mut |rec, offset| {
                            on_record(ledger, snaps, files_ctx, &path, rec, offset, now)
                        },
                    );
                }
            }
        }
        apply_snaps(ctx.state, &mut self.held, snaps);
        files
    }

    fn has_api(&self) -> bool {
        true
    }

    fn poll(&mut self, ctx: &mut Ctx, now: i64) {
        let auth = Self::homes(ctx)
            .into_iter()
            .filter_map(|h| std::fs::read(h.join("auth.json")).ok())
            .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
            .next();
        let Some(auth) = auth else {
            ctx.state.api_error = Some("Codex login not found".into());
            return;
        };
        let Some(token) = str_of(auth.pointer("/tokens/access_token")) else {
            ctx.state.api_error = Some(
                "Logged in with an API key, so there are no plan limits (log in with a ChatGPT account to see them)"
                    .into(),
            );
            return;
        };
        ctx.state.auth_expires_at = jwt_expiry(token);
        if ctx.state.auth_expires_at.is_some_and(|e| e < now) {
            ctx.state.api_error = Some(
                "Login expired. Run Codex once to renew it (using log values meanwhile)".into(),
            );
            return;
        }
        let mut headers = vec![
            ("Authorization", format!("Bearer {token}")),
            ("Accept", "application/json".to_string()),
            ("User-Agent", "codex-cli".to_string()),
        ];
        if let Some(acc) = str_of(auth.pointer("/tokens/account_id")) {
            headers.push(("chatgpt-account-id", acc.to_string()));
        }
        match fetch_json(ctx.http, "GET", USAGE_URL, &headers, None) {
            Err(e) => {
                ctx.state.api_error = Some(format!(
                    "Connection failed: {}",
                    e.chars().take(120).collect::<String>()
                ))
            }
            Ok(r) if r.status == 429 => {
                ctx.state.api_error = Some("Too many requests (retrying shortly)".into());
                ctx.backoff = true;
            }
            Ok(r) if r.status == 401 || r.status == 403 => {
                ctx.state.api_error = Some(
                    "Login expired. Run Codex once to renew it (using log values meanwhile)".into(),
                );
            }
            Ok(r) => match (r.ok(), r.json) {
                (true, Some(j)) => {
                    let windows = parse_usage_api(&j, now);
                    if windows.is_empty() {
                        ctx.state.api_error = Some("The usage response had no limits".into());
                        return;
                    }
                    ctx.state.api_error = None;
                    for w in &windows {
                        ctx.state.record_sample(&w.id, now, w.used_percent);
                    }
                    ctx.state.limits = Some(Limits { at: now, windows });
                    if let Some(plan) = str_of(j.get("plan_type")) {
                        ctx.state.plan = Some(plan.to_string());
                    }
                    // the account-wide reading settles any held contradiction
                    self.held.clear();
                }
                _ => ctx.state.api_error = Some(format!("Usage API error ({})", r.status)),
            },
        }
    }

    fn windows(&self, st: &ProviderState, _now: i64) -> Vec<UsageWindow> {
        st.limits
            .as_ref()
            .map(|l| l.windows.clone())
            .unwrap_or_default()
    }
}

fn on_record(
    ledger: &mut Ledger,
    snaps: &mut Vec<Snap>,
    files: &mut HashMap<PathBuf, FileCtx>,
    file: &Path,
    rec: &Value,
    offset: u64,
    now: i64,
) {
    let Some(payload) = rec.get("payload").filter(|p| p.is_object()) else {
        return;
    };
    let kind = str_of(rec.get("type"));
    if kind == Some("turn_context") || kind == Some("session_meta") {
        files.entry(file.to_path_buf()).or_default().apply(payload);
        return;
    }
    if kind != Some("event_msg") || str_of(payload.get("type")) != Some("token_count") {
        return;
    }
    let Some(ts) = rec.get("timestamp").and_then(parse_time) else {
        return;
    };
    let background = files.get(file).map(|f| f.background).unwrap_or(false);

    if let Some(last) = payload
        .pointer("/info/last_token_usage")
        .filter(|v| v.is_object())
    {
        let total = payload.pointer("/info/total_token_usage");
        let cached =
            num(last.get("cached_input_tokens")).max(num(last.get("cache_read_input_tokens")));
        // The cumulative total identifies a turn: duplicate emissions and copied history
        // in resumed sessions map to the same key.
        let mut key = match total
            .and_then(|t| t.get("total_tokens"))
            .and_then(|v| v.as_i64())
        {
            Some(cum) => format!(
                "{cum}:{}:{}",
                last.get("total_tokens")
                    .and_then(|v| v.as_i64())
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                last.get("input_tokens")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0)
            ),
            None => format!(
                "{}@{offset}",
                file.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
        };
        let mut t = Tokens {
            input: (num(last.get("input_tokens")) - cached).max(0.0),
            cache_read: cached,
            output: num(last.get("output_tokens")),
            cache_write: 0.0,
            ..Default::default()
        };
        // Some desktop/remote sessions report only total_tokens. Count those tokens
        // without assuming a price or inventing an input/output split.
        if t.input == 0.0 && t.output == 0.0 && t.cache_read == 0.0 {
            t.unclassified = num(last.get("total_tokens"));
            if t.unclassified > 0.0 {
                key = format!("aggregate:{}:{key}", file.file_name().unwrap_or_default().to_string_lossy());
            }
        }
        let record = if background {
            Ledger::record_background
        } else {
            Ledger::record
        };
        record(
            ledger,
            "codex",
            &key,
            ts,
            t,
            files.get(file).and_then(|f| f.model.as_deref()),
            files.get(file).and_then(|f| f.project.as_deref()),
            now,
        );
        if let Some(id) = files.get(file).and_then(|f| f.session.as_deref()) {
            ledger.tag_session("codex", &key, id);
        }
    }

    if background {
        return;
    }
    if let Some(rl) = payload.get("rate_limits").filter(|r| r.is_object()) {
        let limit_id = str_of(rl.get("limit_id"));
        if limit_id.is_none() || limit_id == Some("codex") {
            let windows = parse_rate_limits(rl, ts);
            if !windows.is_empty() {
                snaps.push(Snap {
                    ts,
                    windows,
                    plan: str_of(rl.get("plan_type")).map(String::from),
                });
            }
        }
    }
}

/// A limit snapshot found while scanning; applied in time order once all files are read.
struct Snap {
    ts: i64,
    windows: Vec<UsageWindow>,
    plan: Option<String>,
}

/// How long a contradicting reading is ignored before we believe it (an early reset by
/// OpenAI looks exactly like a foreign snapshot, but keeps coming).
const HOLD_MS: i64 = 30 * 60_000;

fn apply_snaps(state: &mut ProviderState, held: &mut HashMap<String, i64>, mut snaps: Vec<Snap>) {
    snaps.sort_by_key(|s| s.ts);
    for snap in snaps {
        if state.limits.as_ref().is_some_and(|l| snap.ts < l.at) {
            continue;
        }
        let prev = state
            .limits
            .as_ref()
            .map(|l| l.windows.clone())
            .unwrap_or_default();
        let windows: Vec<UsageWindow> = snap
            .windows
            .into_iter()
            .map(|w| match contradicted_by(&w, &prev, snap.ts) {
                Some(old) => {
                    let since = *held.entry(w.id.clone()).or_insert(snap.ts);
                    if snap.ts - since >= HOLD_MS {
                        held.remove(&w.id);
                        w
                    } else {
                        old
                    }
                }
                None => {
                    held.remove(&w.id);
                    w
                }
            })
            .collect();
        for w in &windows {
            state.record_sample(&w.id, snap.ts, w.used_percent);
        }
        state.limits = Some(Limits {
            at: snap.ts,
            windows,
        });
        if let Some(plan) = snap.plan {
            state.plan = Some(plan);
        }
        state.record_week();
    }
}

/// Usage inside a window can't go down before that window resets. A snapshot saying so
/// (0% with a brand-new reset time while the known window is still running) usually belongs
/// to some other quota: returns the value we had, to keep for up to `HOLD_MS`.
fn contradicted_by(new: &UsageWindow, prev: &[UsageWindow], ts: i64) -> Option<UsageWindow> {
    let old = prev.iter().find(|o| o.id == new.id)?;
    let still_running = old.resets_at.map(|r| ts < r - 60_000).unwrap_or(false);
    let reset_moved = match (old.resets_at, new.resets_at) {
        (Some(o), Some(n)) => n > o + 10 * 60_000,
        _ => false,
    };
    (still_running && reset_moved && new.used_percent + 5.0 < old.used_percent).then(|| old.clone())
}

/// `wham/usage` response: `rate_limit.primary_window|secondary_window
/// { used_percent, limit_window_seconds, reset_at (unix s), reset_after_seconds }`.
pub fn parse_usage_api(j: &Value, now: i64) -> Vec<UsageWindow> {
    let Some(rl) = j.get("rate_limit").filter(|r| r.is_object()) else {
        return vec![];
    };
    let mut out = vec![];
    for (slot, key) in [
        ("primary", "primary_window"),
        ("secondary", "secondary_window"),
    ] {
        let Some(w) = rl.get(key).filter(|w| w.is_object()) else {
            continue;
        };
        let Some(pct) = w
            .get("used_percent")
            .and_then(|v| v.as_f64())
            .and_then(clamp_pct)
        else {
            continue;
        };
        let mins = w
            .get("limit_window_seconds")
            .and_then(|v| v.as_f64())
            .map(|s| (s / 60.0).round() as i64)
            .unwrap_or(0);
        let resets = w
            .get("reset_at")
            .filter(|v| v.as_f64().is_some_and(|x| x > 0.0))
            .and_then(parse_time)
            .or_else(|| {
                w.get("reset_after_seconds")
                    .and_then(|v| v.as_f64())
                    .filter(|s| *s > 0.0)
                    .map(|s| now + (s * 1000.0) as i64)
            });
        out.push(make_window(slot, pct, mins, resets, "api"));
    }
    out
}

fn make_window(slot: &str, pct: f64, mins: i64, resets: Option<i64>, source: &str) -> UsageWindow {
    let label = if mins > 0 {
        window_label(mins)
    } else if slot == "primary" {
        "5H".into()
    } else {
        "WK".into()
    };
    let id = match mins {
        300 => "5h".to_string(),
        10080 => "7d".to_string(),
        _ => slot.to_string(),
    };
    let mut uw = UsageWindow::new(&id, &label, pct, resets, source);
    uw.window_minutes = (mins > 0).then_some(mins);
    uw
}

pub fn parse_rate_limits(rl: &Value, event_ts: i64) -> Vec<UsageWindow> {
    let mut out = vec![];
    for slot in ["primary", "secondary"] {
        let Some(w) = rl.get(slot).filter(|w| w.is_object()) else {
            continue;
        };
        let Some(pct) = w
            .get("used_percent")
            .and_then(|v| v.as_f64())
            .and_then(clamp_pct)
        else {
            continue;
        };
        let mins = w
            .get("window_minutes")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let resets = match (w.get("resets_at"), w.get("resets_in_seconds")) {
            (Some(v), _) if !v.is_null() => parse_time(v),
            (_, Some(v)) if !v.is_null() => v.as_f64().map(|s| event_ts + (s * 1000.0) as i64),
            _ => None,
        };
        out.push(make_window(slot, pct, mins, resets, "log"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn snap(ts: i64, pct: f64, resets: i64) -> Snap {
        Snap {
            ts,
            windows: vec![UsageWindow::new("5h", "5H", pct, Some(resets), "log")],
            plan: None,
        }
    }

    #[test]
    fn contradicting_snapshots_are_held_then_believed() {
        let t0 = 1_800_000_000_000;
        let mut st = ProviderState::default();
        let mut held = HashMap::new();
        let used = |st: &ProviderState| st.limits.as_ref().unwrap().windows[0].used_percent;

        apply_snaps(&mut st, &mut held, vec![snap(t0, 60.0, t0 + 200 * MIN)]);
        // a stray 0% with a fresh window: ignored
        apply_snaps(
            &mut st,
            &mut held,
            vec![snap(t0 + MIN, 0.0, t0 + 300 * MIN)],
        );
        assert_eq!(used(&st), 60.0);
        // a real reading in between restarts the clock
        apply_snaps(
            &mut st,
            &mut held,
            vec![snap(t0 + 20 * MIN, 61.0, t0 + 200 * MIN)],
        );
        apply_snaps(
            &mut st,
            &mut held,
            vec![snap(t0 + 40 * MIN, 0.0, t0 + 340 * MIN)],
        );
        assert_eq!(used(&st), 61.0);
        // the drop keeps coming for 30 minutes (an early reset): believe it
        apply_snaps(
            &mut st,
            &mut held,
            vec![snap(t0 + 71 * MIN, 1.0, t0 + 340 * MIN)],
        );
        assert_eq!(used(&st), 1.0);
    }
}
