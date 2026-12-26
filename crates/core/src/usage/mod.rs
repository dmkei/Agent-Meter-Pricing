//! Usage collection: providers → ledger → snapshot.

pub mod claude;
pub mod codex;
pub mod common;
pub mod deepseek;
pub mod files;
pub mod gemini;
pub mod grok;
pub mod ledger;
pub mod minimax;
pub mod qwen;
pub mod spend;
pub mod status;
pub mod zai;

use crate::settings::Settings;
use crate::time::DAY;
use common::*;
use files::{Cursor, FileCursors};
use ledger::{Capacity, HistoryDay, Ledger, LedgerData, TokenStats};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use common::{Env, Http, HttpResponse, NoHttp, UsageWindow};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSnapshot {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub plan: Option<String>,
    pub windows: Vec<UsageWindow>,
    /// api | log | estimate | command | none
    pub source: String,
    pub api_error: Option<String>,
    pub scan_error: Option<String>,
    pub command_error: Option<String>,
    pub log_files: usize,
    /// The executable AgentMeter runs for this agent , when one is run.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub exe_path: Option<String>,
    #[serde(default)]
    pub last_sync_at: Option<i64>,
    pub limits_at: Option<i64>,
    /// When the agent's stored login lapses (the agent renews it whenever it runs).
    pub auth_expires_at: Option<i64>,
    pub tokens: TokenStats,
    /// Estimated size of the plan's weekly limit, once enough of it has been used.
    #[serde(default)]
    pub capacity: Option<Capacity>,
    /// An outage the service itself reports.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub service: Option<status::ServiceIssue>,
    /// How far each weekly limit was used, oldest first.
    #[serde(default)]
    pub weeks: Vec<common::WeekPeak>,
    pub history: Vec<HistoryDay>,
    pub detected: bool,
    /// Prepaid account balance (DeepSeek), with the low-balance flag and spend estimate.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub balance: Option<common::Balance>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub at: i64,
    pub providers: Vec<ProviderSnapshot>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CacheFile {
    v: u32,
    saved_at: i64,
    cursors: Vec<(String, Cursor)>,
    ledger: LedgerData,
    provider_state: BTreeMap<String, ProviderState>,
    codex_aggregate_tokens: bool,
    /// Which `HISTORY_REV` the older days were read with.
    history_rev: u32,
}

const CACHE_VERSION: u32 = 2;

/// Raise to have every install read its older logs again, after a fix to how they are read
/// or priced. 1: Codex sessions started in an earlier month; Opus 5.6 and GPT-6.3 prices.
/// 2: Claude's hour-long cache writes, session names and weekly limit peaks.
const HISTORY_REV: u32 = 2;

/// How far back the one-time backfill reads logs (in practice: everything on disk).
const BACKFILL_DAYS: i64 = 36_500;

fn all_providers() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(claude::Claude::default()),
        Box::new(codex::Codex::default()),
        Box::new(gemini::Gemini),
        Box::new(grok::Grok),
        Box::new(minimax::MiniMax),
        Box::new(zai::Zai),
        Box::new(qwen::Qwen::default()),
        Box::new(deepseek::DeepSeek::default()),
    ]
}

/// Below this the rounded percentage is too coarse to scale up from.
const CAPACITY_MIN_PERCENT: f64 = 10.0;

/// The plan's weekly limit in tokens, from this week's reading and the tokens recorded since
/// the week began. None early in a week (the previous estimate stays) and at 100%, where
/// usage may have gone on past the limit.
fn measure_capacity(ledger: &Ledger, id: &str, st: &ProviderState) -> Option<Capacity> {
    let limits = st.limits.as_ref()?;
    let w = limits.windows.iter().find(|w| {
        w.window_minutes == Some(7 * 24 * 60) && !w.minor && !w.stale && w.source != "estimate"
    })?;
    let resets = w.resets_at.filter(|r| *r > limits.at)?;
    if !(CAPACITY_MIN_PERCENT..100.0).contains(&w.used_percent) {
        return None;
    }
    let c = ledger.capacity(id, resets - 7 * DAY, limits.at, w.used_percent)?;
    Some(Capacity {
        plan: st.plan.clone(),
        ..c
    })
}

pub struct RefreshResult {
    pub snapshot: Snapshot,
    /// Weighted tokens per provider processed since the previous refresh.
    pub new_tokens: BTreeMap<String, i64>,
}

/// Earliest re-check of a usage API after new activity shows up in the logs.
const ACTIVE_POLL_MS: i64 = 60_000;
/// A manual refresh asks the API again only if the last ask is at least this old.
const MANUAL_FLOOR_MS: i64 = 15_000;

pub struct UsageService {
    ledger: Ledger,
    cursors: FileCursors,
    providers: Vec<Box<dyn Provider>>,
    states: BTreeMap<String, ProviderState>,
    api_due: HashMap<String, i64>,
    /// When each provider's usage API was last asked.
    api_last: HashMap<String, i64>,
    cmd_due: HashMap<String, i64>,
    backoff: HashMap<String, i64>,
    /// The last answer of each status page, and when they were asked.
    service: HashMap<String, Option<status::ServiceIssue>>,
    service_at: i64,
    cache_path: Option<PathBuf>,
    lookback_days: i64,
    env: Env,
    http: Box<dyn Http>,
    last_save: i64,
}

impl UsageService {
    pub fn new(
        cache_path: Option<PathBuf>,
        env: Env,
        http: Box<dyn Http>,
        credit_since: i64,
    ) -> Self {
        let lookback_days = 8;
        let providers = all_providers();
        let states = providers
            .iter()
            .map(|p| (p.id().to_string(), ProviderState::default()))
            .collect();
        Self {
            ledger: Ledger::new(lookback_days, credit_since),
            cursors: FileCursors::default(),
            providers,
            states,
            api_due: HashMap::new(),
            api_last: HashMap::new(),
            cmd_due: HashMap::new(),
            backoff: HashMap::new(),
            service: HashMap::new(),
            service_at: 0,
            cache_path,
            lookback_days,
            env,
            http,
            last_save: 0,
        }
    }

    pub fn set_credit_since(&mut self, ts: i64) {
        self.ledger.credit_since = ts;
    }

    pub fn load(&mut self) {
        let Some(path) = &self.cache_path else { return };
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let Ok(data) = serde_json::from_slice::<CacheFile>(&bytes) else {
            return;
        };
        if data.v != CACHE_VERSION || !self.ledger.load(data.ledger) {
            return; // older format: rebuild from the logs (lookback window)
        }
        let mut cursors = data.cursors;
        if !data.codex_aggregate_tokens {
            // Re-read previously consumed Codex rollouts so total-only events are recovered.
            // Existing detailed events are de-duplicated by their original ledger keys.
            cursors.retain(|(path, _)| {
                !Path::new(path).file_name().is_some_and(|name| name.to_string_lossy().starts_with("rollout-"))
            });
        }
        if data.history_rev < HISTORY_REV {
            cursors.clear(); // the recent logs too; events already recorded are not doubled
            for p in &self.providers {
                self.ledger.reset_backfill(p.id());
            }
        }
        self.cursors.load(cursors);
        self.ledger.reprice();
        for (id, st) in data.provider_state {
            self.states.insert(id, st);
        }
    }

    /// Persist offsets & ledger (at most every 30 s unless `force`).
    pub fn save(&mut self, now: i64, force: bool) {
        if !force && now - self.last_save < 30_000 {
            return;
        }
        self.last_save = now;
        let Some(path) = &self.cache_path else { return };
        let data = CacheFile {
            v: CACHE_VERSION,
            saved_at: now,
            cursors: self.cursors.to_vec(),
            ledger: self.ledger.to_data(),
            provider_state: self.states.clone(),
            codex_aggregate_tokens: true,
            history_rev: HISTORY_REV,
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        if let Ok(bytes) = serde_json::to_vec(&data) {
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, path);
                self.ledger.dirty = false;
            }
        }
    }

    /// Once per provider: read every log still on disk into the daily totals, so the
    /// all-time record starts with the history from before AgentMeter was installed.
    /// Uses fresh provider instances, a scratch ledger and scratch file cursors, so the
    /// live tracking state is untouched; returns whether anything was merged.
    fn backfill(&mut self, settings: &Settings, now: i64) -> bool {
        let last_day = crate::time::day_key(now - self.lookback_days * DAY);
        let mut merged = false;
        for mut p in all_providers() {
            let id = p.id();
            let cfg = settings.provider(id);
            if !cfg.enabled || self.ledger.is_backfilled(id) {
                continue;
            }
            let mut scratch = Ledger::new(BACKFILL_DAYS, i64::MAX);
            let mut cursors = FileCursors::default();
            let mut state = ProviderState::default();
            let mut ctx = Ctx {
                ledger: &mut scratch,
                cursors: &mut cursors,
                state: &mut state,
                cfg: &cfg,
                env: &self.env,
                http: self.http.as_ref(),
                lookback_days: BACKFILL_DAYS,
                backoff: false,
                force: false,
            };
            p.scan(&mut ctx, now);
            self.ledger.merge_backfill(id, &scratch, &last_day);
            let known = self.states.entry(id.to_string()).or_default();
            state.weeks.into_iter().for_each(|w| known.add_week(w));
            merged = true;
        }
        merged
    }

    /// One polling round. `force_api` ignores API intervals (manual refresh).
    /// Usage APIs are asked every `poll_api_sec`, or after `ACTIVE_POLL_MS` when the logs
    /// show new activity; a 429 doubles the wait (up to 4×).
    pub fn refresh(&mut self, settings: &Settings, force_api: bool, now: i64) -> RefreshResult {
        let api_every = settings.poll_api_sec.max(60) as i64 * 1000;
        let backfilled = self.backfill(settings, now);
        for p in self.providers.iter_mut() {
            let id = p.id().to_string();
            let cfg = settings.provider(&id);
            if !cfg.enabled {
                continue;
            }
            let state = self.states.entry(id.clone()).or_default();
            let mut ctx = Ctx {
                ledger: &mut self.ledger,
                cursors: &mut self.cursors,
                state,
                cfg: &cfg,
                env: &self.env,
                http: self.http.as_ref(),
                lookback_days: self.lookback_days,
                backoff: false,
                force: force_api,
            };
            let files = p.scan(&mut ctx, now);
            ctx.state.log_files = files;
            ctx.state.scan_error = None;

            let due = self.api_due.get(&id).copied().unwrap_or(0);
            let last = self.api_last.get(&id).copied().unwrap_or(0);
            let mul = self.backoff.get(&id).copied().unwrap_or(1);
            // New activity in the logs since the last check: the limit has moved, so look
            // again soon instead of waiting out the whole interval (not while backing off).
            let active = mul == 1
                && now - last >= ACTIVE_POLL_MS
                && ctx.ledger.last_event(&id).is_some_and(|t| t > last);
            // a manual refresh still respects a short floor, so clicking can't cause a 429
            let manual = force_api && now - last >= MANUAL_FLOOR_MS;
            // The CLI may renew its own session while the widget is running.
            let reconnect = matches!(id.as_str(), "claude" | "codex")
                && mul == 1 && now - last >= ACTIVE_POLL_MS
                && ctx.state.api_error.as_deref().is_some_and(|message| {
                    let lower = message.to_ascii_lowercase();
                    lower.contains("login expired") || lower.contains("login not found")
                });
            if p.has_api() && cfg.use_api && (manual || active || reconnect || now >= due) {
                self.api_due.insert(id.clone(), now + api_every * mul);
                self.api_last.insert(id.clone(), now);
                p.poll(&mut ctx, now);
                if ctx.state.api_error.is_none() {
                    ctx.state.last_sync_at = Some(now);
                }
                let mul = if ctx.backoff { (mul * 2).min(4) } else { 1 };
                self.backoff.insert(id.clone(), mul);
                if mul > 1 {
                    self.api_due.insert(id.clone(), now + api_every * mul);
                }
            }
            if !cfg.command.trim().is_empty()
                && (force_api || now >= self.cmd_due.get(&id).copied().unwrap_or(0))
            {
                self.cmd_due.insert(id.clone(), now + api_every);
                match run_command(&cfg.command, Duration::from_secs(20)) {
                    Ok(v) => {
                        ctx.state.command_error = None;
                        ctx.state.command = Some(CommandLimits {
                            at: now,
                            windows: normalize_command_windows(&v),
                            plan: str_of(v.get("plan")).map(String::from),
                        });
                    }
                    Err(e) => ctx.state.command_error = Some(e),
                }
            }
        }
        if !settings.service_status {
            self.service.clear();
            self.service_at = 0;
        } else if now - self.service_at >= status::EVERY_MS {
            self.service_at = now;
            for p in &self.providers {
                let id = p.id();
                if settings.provider(id).enabled {
                    let issue = status::check(self.http.as_ref(), id);
                    self.service.insert(id.to_string(), issue);
                }
            }
        }
        for (id, st) in self.states.iter_mut() {
            st.record_week();
            if let Some(c) = measure_capacity(&self.ledger, id, st) {
                st.capacity = Some(c);
            }
        }
        self.ledger.prune(now);
        self.cursors.prune(now, self.lookback_days * DAY * 2);
        let new_tokens = self.ledger.take_pending();
        let snapshot = self.snapshot(settings, now);
        self.save(now, backfilled);
        RefreshResult {
            snapshot,
            new_tokens,
        }
    }

    pub fn snapshot(&self, settings: &Settings, now: i64) -> Snapshot {
        let providers = self
            .providers
            .iter()
            .map(|p| {
                let id = p.id();
                let cfg = settings.provider(id);
                let st = self.states.get(id).cloned().unwrap_or_default();
                let (windows, source) = match st
                    .command
                    .as_ref()
                    .filter(|c| !cfg.command.trim().is_empty() && !c.windows.is_empty())
                {
                    Some(c) => (c.windows.clone(), "command".to_string()),
                    None => {
                        let w = p.windows(&st, now);
                        match w.first().map(|f| f.source.clone()) {
                            Some(src) => (w, src),
                            None => {
                                let b = budget_windows(&self.ledger, id, &cfg, now);
                                let src = if b.is_empty() { "none" } else { "estimate" };
                                (b, src.to_string())
                            }
                        }
                    }
                };
                let mut windows = apply_resets(windows, now);
                for w in windows.iter_mut() {
                    enrich_window(w, st.samples.get(&w.id), now);
                }
                let tokens = self.ledger.stats(id, now);
                let detected = !windows.is_empty()
                    || st.log_files > 0
                    || tokens.week > 0
                    || st.exe_path.is_some()
                    || st.installed;
                ProviderSnapshot {
                    id: id.to_string(),
                    name: p.name().to_string(),
                    enabled: cfg.enabled,
                    plan: st
                        .command
                        .as_ref()
                        .and_then(|c| c.plan.clone())
                        .filter(|_| !cfg.command.trim().is_empty())
                        .or(st.plan.clone()),
                    windows,
                    source,
                    api_error: if cfg.use_api && p.has_api() {
                        st.api_error.clone()
                    } else {
                        None
                    },
                    auth_expires_at: st.auth_expires_at.filter(|_| cfg.use_api && p.has_api()),
                    scan_error: st.scan_error.clone(),
                    command_error: if cfg.command.trim().is_empty() {
                        None
                    } else {
                        st.command_error.clone()
                    },
                    log_files: st.log_files,
                    exe_path: st.exe_path.clone().filter(|_| cfg.use_api),
                    last_sync_at: st.last_sync_at.or_else(|| st.limits.as_ref().map(|l| l.at)),
                    limits_at: st.limits.as_ref().map(|l| l.at),
                    tokens,
                    // another plan has other limits: wait for a new measurement
                    capacity: st.capacity.clone().filter(|c| c.plan == st.plan),
                    service: self.service.get(id).cloned().flatten().filter(|_| cfg.enabled),
                    weeks: st.weeks.clone(),
                    history: self.ledger.history_all(id, now),
                    detected,
                    // only readings taken with the key set now (a new key shows nothing until
                    // it has been asked with, rather than the previous account's balance)
                    balance: st
                        .balance
                        .clone()
                        .filter(|_| {
                            cfg.use_api
                                && p.has_api()
                                && st.balance_key.is_some()
                                && st.balance_key == deepseek::key_fingerprint(&cfg.api_key)
                        })
                        .map(|mut b| {
                            b.low = deepseek::low_balance(&b, &cfg);
                            b.spend = deepseek::spend_estimates(&st.balance_samples, now);
                            b
                        }),
                }
            })
            .collect();
        Snapshot { at: now, providers }
    }

    /// Daily totals of every provider as CSV (UTF-8 with BOM so Excel reads it).
    pub fn export_csv(&self) -> String {
        let mut out = String::from("\u{feff}date,agent,weighted_tokens,input,output,cache_read,cache_write,requests,est_cost_usd\n");
        let mut rows = vec![];
        for p in &self.providers {
            for (day, d) in self.ledger.all_days(p.id()) {
                if d.n == 0 && d.w == 0 {
                    continue;
                }
                rows.push(format!(
                    "{day},{},{},{},{},{},{},{},{:.4}",
                    p.name(),
                    d.w,
                    d.input,
                    d.output,
                    d.cache_read,
                    d.cache_write,
                    d.n,
                    d.cost
                ));
            }
        }
        rows.sort();
        out.push_str(&rows.join("\n"));
        out.push('\n');
        out
    }

    /// Test / debug access: swap in a provider with the same id (a scripted
    /// stand-in, for tests).
    pub fn replace_provider(&mut self, provider: Box<dyn Provider>) {
        if let Some(p) = self.providers.iter_mut().find(|p| p.id() == provider.id()) {
            *p = provider;
        }
    }

    /// Test / debug access.
    pub fn state_mut(&mut self, id: &str) -> &mut ProviderState {
        self.states.entry(id.to_string()).or_default()
    }
}
