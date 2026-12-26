//! Token ledger: de-duplicated usage events per provider.
//!
//! * Recent events (lookback window) are stored individually under a provider-specific key,
//!   so re-reads, resumed sessions and rewritten files never double count; re-recording a
//!   key with new numbers applies only the difference.
//! * Each event carries its model, project and estimated API cost, which feed the model /
//!   project breakdowns, the hour-of-day heatmap and the cost figures.
//! * Daily totals (tokens + cost) are kept for good: they are the all-time record, filled
//!   once from every log still on disk (see [`Ledger::merge_backfill`]).

use super::spend::{SessionStat, Spend};
use crate::pricing;
use crate::time::{day_key, local_date, local_hour, DAY, HOUR};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, Default)]
pub struct Tokens {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
    /// The part of `cache_write` kept for an hour, which costs more than the usual 5 minutes.
    pub cache_write_1h: f64,
    /// Tokens reported without an input/output or cache breakdown.
    pub unclassified: f64,
}

/// Cache reads cost a fraction of fresh input, so they count at 10% to keep providers with
/// aggressive prompt caching comparable.
pub fn weigh(t: &Tokens) -> i64 {
    (t.input + t.output + t.cache_write + t.cache_read * 0.1 + t.unclassified).round() as i64
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// One usage event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EventRec {
    pub ts: i64,
    pub w: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cache_write_1h: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Estimated USD at API list prices; `None` when the model has no known price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
    /// The conversation it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

impl EventRec {
    pub(super) fn tokens(&self) -> Tokens {
        let known = self.input + self.output + self.cache_read + self.cache_write;
        Tokens {
            input: self.input as f64,
            output: self.output as f64,
            cache_read: self.cache_read as f64,
            cache_write: self.cache_write as f64,
            cache_write_1h: self.cache_write_1h as f64,
            unclassified: if known == 0 { self.w as f64 } else { 0.0 },
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DayTotals {
    pub w: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub n: i64,
    pub cost: f64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub models: BTreeMap<String, ModelTotals>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ModelTotals {
    pub w: i64,
    pub cost: f64,
}

impl DayTotals {
    fn add_model(&mut self, rec: &EventRec, sign: i64) {
        let name = rec.model.as_deref().unwrap_or("(unknown)");
        let model = self.models.entry(name.to_string()).or_default();
        model.w += sign * rec.w;
        model.cost += sign as f64 * rec.cost.unwrap_or(0.0);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Breakdown {
    pub name: String,
    pub w: i64,
    pub cost: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenStats {
    pub today: i64,
    pub today_detail: DayTotals,
    pub last5h: i64,
    pub week: i64,
    pub cost_today: f64,
    pub cost5h: f64,
    pub cost_week: f64,
    pub cost30d: f64,
    /// Everything recorded so far (the daily totals), and the first day with usage.
    pub all_time: i64,
    pub cost_all: f64,
    pub since: Option<String>,
    /// Weighted tokens in the last 7 days whose model has no known price.
    pub unpriced_week: i64,
    pub last_event_at: Option<i64>,
    /// Top models / projects over the last 7 days.
    pub models: Vec<Breakdown>,
    pub projects: Vec<Breakdown>,
    pub models_week: Vec<Breakdown>,
    pub models_all: Vec<Breakdown>,
    /// 7 rows (6 days ago → today) × 24 local hours of weighted tokens.
    pub heatmap: Vec<Vec<i64>>,
    /// The last 7 days by session and by kind of token.
    #[serde(default)]
    pub sessions: Vec<SessionStat>,
    #[serde(default)]
    pub spend: Spend,
}

/// Estimated size of a plan's weekly limit (the vendors publish only percentages).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Capacity {
    /// Weighted tokens in a full week (cache reads count as 10%).
    pub week_tokens: i64,
    /// The same at API list prices; `cost_partial` when some models had no known price.
    pub week_cost: f64,
    pub cost_partial: bool,
    /// How much of the limit was used when this was measured, when, and on which plan.
    pub percent: f64,
    pub at: i64,
    pub plan: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryDay {
    pub day: String,
    pub w: i64,
    pub cost: f64,
    pub models: BTreeMap<String, ModelTotals>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LedgerData {
    pub v: u32,
    pub events: BTreeMap<String, Vec<(String, EventRec)>>,
    pub daily: BTreeMap<String, BTreeMap<String, DayTotals>>,
    pub last_event_at: BTreeMap<String, i64>,
    pub pending: BTreeMap<String, i64>,
    /// Providers whose older logs were already read into the daily totals.
    pub backfilled: BTreeSet<String>,
    pub model_history: bool,
    pub titles: BTreeMap<String, BTreeMap<String, Title>>,
}

/// A conversation's name.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Title {
    pub text: String,
    /// Given by the user, not generated.
    pub own: bool,
}

const LEDGER_VERSION: u32 = 2;

#[derive(Debug)]
pub struct Ledger {
    pub lookback_ms: i64,
    pub credit_since: i64,
    events: HashMap<String, HashMap<String, EventRec>>,
    daily: HashMap<String, BTreeMap<String, DayTotals>>,
    last_event_at: HashMap<String, i64>,
    pending: BTreeMap<String, i64>,
    backfilled: BTreeSet<String>,
    titles: BTreeMap<String, BTreeMap<String, Title>>,
    pub dirty: bool,
}

impl Ledger {
    pub fn new(lookback_days: i64, credit_since: i64) -> Self {
        Self {
            lookback_ms: lookback_days * DAY,
            credit_since,
            events: HashMap::new(),
            daily: HashMap::new(),
            last_event_at: HashMap::new(),
            pending: BTreeMap::new(),
            backfilled: BTreeSet::new(),
            titles: BTreeMap::new(),
            dirty: false,
        }
    }

    /// Whether this provider's older logs were already read into the daily totals.
    pub fn is_backfilled(&self, provider: &str) -> bool {
        self.backfilled.contains(provider)
    }

    /// Have the next refresh read this provider's older logs again.
    pub fn reset_backfill(&mut self, provider: &str) {
        self.backfilled.remove(provider);
    }

    /// Apply the current price table to the recorded events, so a price added or corrected
    /// in an update also fixes the days still tracked event by event.
    pub fn reprice(&mut self) {
        let mut changed = vec![];
        for (provider, events) in &self.events {
            for (key, r) in events {
                let cost = pricing::cost(provider, r.model.as_deref(), &r.tokens());
                if cost != r.cost {
                    changed.push((provider.clone(), key.clone(), EventRec { cost, ..r.clone() }));
                }
            }
        }
        for (provider, key, rec) in changed {
            let prev = self
                .events
                .get_mut(&provider)
                .and_then(|m| m.insert(key, rec.clone()));
            if let Some(p) = prev {
                self.add_daily(&provider, &p, -1);
            }
            self.add_daily(&provider, &rec, 1);
            self.dirty = true;
        }
    }

    /// Take the daily totals a full read of the logs produced (`other`) for the days up to
    /// and including `last_day`. Per day the larger total wins: a full read beats a day this
    /// ledger only saw part of, and a day whose logs have since been deleted keeps what was
    /// recorded. Days after `last_day` are left alone (their events are tracked here).
    pub fn merge_backfill(&mut self, provider: &str, other: &Ledger, last_day: &str) {
        if let Some(days) = other.daily.get(provider) {
            let mine = self.daily.entry(provider.to_string()).or_default();
            for (day, t) in days.range(..=last_day.to_string()) {
                if mine.get(day).is_none_or(|m| {
                    t.w > m.w || (t.w == m.w && t.n == m.n)
                }) {
                    mine.insert(day.clone(), t.clone());
                } else if let Some(saved) = mine.get_mut(day) {
                    let scanned_tokens: i64 = t.models.values().map(|m| m.w).sum();
                    let attributed_tokens: i64 = saved.models.values().map(|m| m.w).sum();
                    let scanned_cost: f64 = t.models.values().map(|m| m.cost).sum();
                    if scanned_tokens > attributed_tokens && scanned_cost <= saved.cost + 1e-8 {
                        saved.models = t.models.clone();
                    }
                }
            }
        }
        self.backfilled.insert(provider.to_string());
        self.dirty = true;
    }

    fn add_daily(&mut self, provider: &str, rec: &EventRec, sign: i64) {
        let d = self
            .daily
            .entry(provider.to_string())
            .or_default()
            .entry(day_key(rec.ts))
            .or_default();
        d.w += sign * rec.w;
        d.input += sign * rec.input;
        d.output += sign * rec.output;
        d.cache_read += sign * rec.cache_read;
        d.cache_write += sign * rec.cache_write;
        d.n += sign;
        d.cost += sign as f64 * rec.cost.unwrap_or(0.0);
        d.add_model(rec, sign);
    }

    /// Like [`Ledger::record`], for work the agent started on its own (Codex memory
    /// consolidation, command reviews): counted in the totals, but not as user activity.
    #[allow(clippy::too_many_arguments)]
    pub fn record_background(
        &mut self,
        provider: &str,
        key: &str,
        ts: i64,
        t: Tokens,
        model: Option<&str>,
        project: Option<&str>,
        now: i64,
    ) -> i64 {
        let prev = self.last_event_at.get(provider).copied();
        let delta = self.record(provider, key, ts, t, model, project, now);
        match prev {
            Some(p) => {
                self.last_event_at.insert(provider.to_string(), p);
            }
            None => {
                self.last_event_at.remove(provider);
            }
        }
        delta
    }

    /// Record an event; returns the weighted delta applied (0 for duplicates / stale events).
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &mut self,
        provider: &str,
        key: &str,
        ts: i64,
        t: Tokens,
        model: Option<&str>,
        project: Option<&str>,
        now: i64,
    ) -> i64 {
        if key.is_empty() || ts < now - self.lookback_ms || ts > now + DAY {
            return 0;
        }
        let rec = EventRec {
            ts,
            w: weigh(&t),
            input: t.input.round() as i64,
            output: t.output.round() as i64,
            cache_read: t.cache_read.round() as i64,
            cache_write: t.cache_write.round() as i64,
            cache_write_1h: t.cache_write_1h.round() as i64,
            model: model.map(String::from),
            project: project.filter(|p| !p.is_empty()).map(String::from),
            cost: pricing::cost(provider, model, &t),
            session: None,
        };
        if rec.w <= 0 && rec.input + rec.output + rec.cache_read + rec.cache_write <= 0 {
            return 0;
        }
        let prev = self.events.get(provider).and_then(|m| m.get(key)).cloned();
        if let Some(p) = &prev {
            if p.w == rec.w
                && p.input == rec.input
                && p.output == rec.output
                && p.cache_write_1h == rec.cache_write_1h
            {
                return 0;
            }
            self.add_daily(provider, p, -1);
        }
        self.add_daily(provider, &rec, 1);
        let delta = rec.w - prev.as_ref().map(|p| p.w).unwrap_or(0);
        let rec = EventRec {
            session: prev.and_then(|p| p.session),
            ..rec
        };
        self.events
            .entry(provider.to_string())
            .or_default()
            .insert(key.to_string(), rec);
        let last = self.last_event_at.entry(provider.to_string()).or_insert(0);
        if ts > *last {
            *last = ts;
        }
        if ts >= self.credit_since && delta > 0 {
            *self.pending.entry(provider.to_string()).or_insert(0) += delta;
        }
        self.dirty = true;
        delta
    }

    /// Say which conversation a recorded event belongs to. The first one stays: a resumed
    /// session copies the events of the one it continues.
    pub fn tag_session(&mut self, provider: &str, key: &str, session: &str) {
        let rec = self.events.get_mut(provider).and_then(|m| m.get_mut(key));
        if let Some(r) = rec.filter(|r| r.session.is_none()) {
            r.session = Some(session.to_string());
            self.dirty = true;
        }
    }

    /// Name a conversation. A generated title never replaces the user's own.
    pub fn set_title(&mut self, provider: &str, session: &str, text: &str, own: bool) {
        let titles = self.titles.entry(provider.to_string()).or_default();
        let text: String = text.trim().chars().take(120).collect();
        if text.is_empty() || titles.get(session).is_some_and(|t| t.own && !own) {
            return;
        }
        titles.insert(session.to_string(), Title { text, own });
    }

    pub(super) fn title(&self, provider: &str, session: &str) -> Option<String> {
        Some(self.titles.get(provider)?.get(session)?.text.clone())
    }

    /// Whether an event is already recorded under this key.
    pub fn contains(&self, provider: &str, key: &str) -> bool {
        self.events
            .get(provider)
            .is_some_and(|m| m.contains_key(key))
    }

    /// The key of a recorded event that starts with `prefix` (the first in order, if several
    /// do), for events whose key an earlier version built differently.
    pub fn key_with_prefix(&self, provider: &str, prefix: &str) -> Option<String> {
        let keys = self.events.get(provider)?.keys();
        keys.filter(|k| k.starts_with(prefix)).min().cloned()
    }

    /// Time of the newest user event recorded for a provider.
    pub fn last_event(&self, provider: &str) -> Option<i64> {
        self.last_event_at.get(provider).copied().filter(|t| *t > 0)
    }

    /// Weighted tokens recorded since the previous call (used for "tokens are flowing").
    pub fn take_pending(&mut self) -> BTreeMap<String, i64> {
        std::mem::take(&mut self.pending)
    }

    pub fn prune(&mut self, now: i64) {
        let cutoff = now - self.lookback_ms;
        for m in self.events.values_mut() {
            m.retain(|_, r| r.ts >= cutoff);
        }
        for (provider, titles) in self.titles.iter_mut() {
            let events = self.events.get(provider).into_iter().flat_map(|m| m.values());
            let live: BTreeSet<&str> = events.filter_map(|r| r.session.as_deref()).collect();
            titles.retain(|id, _| live.contains(id.as_str()));
        }
    }

    pub(super) fn events_since<'a>(
        &'a self,
        provider: &str,
        from: i64,
    ) -> impl Iterator<Item = &'a EventRec> + 'a {
        self.events
            .get(provider)
            .into_iter()
            .flat_map(|m| m.values())
            .filter(move |r| r.ts >= from)
    }

    /// Sum of weighted tokens in `[from, to)`.
    pub fn sum(&self, provider: &str, from: i64, to: i64) -> i64 {
        self.events_since(provider, from)
            .filter(|r| r.ts < to)
            .map(|r| r.w)
            .sum()
    }

    /// What 100% of a limit window holds, going by the tokens recorded since `from` and the
    /// share of the limit (`percent`) they had used up at `at`.
    pub fn capacity(&self, provider: &str, from: i64, at: i64, percent: f64) -> Option<Capacity> {
        let (mut w, mut cost, mut unpriced) = (0i64, 0.0, 0i64);
        for r in self.events_since(provider, from).filter(|r| r.ts <= at) {
            w += r.w;
            cost += r.cost.unwrap_or(0.0);
            if r.cost.is_none() {
                unpriced += r.w;
            }
        }
        (w > 0 && percent > 0.0).then(|| Capacity {
            week_tokens: (w as f64 / percent * 100.0).round() as i64,
            week_cost: cost / percent * 100.0,
            cost_partial: unpriced > 0,
            percent,
            at,
            plan: None,
        })
    }

    pub fn stats(&self, provider: &str, now: i64) -> TokenStats {
        let today = self
            .daily
            .get(provider)
            .and_then(|d| d.get(&day_key(now)))
            .cloned()
            .unwrap_or_default();
        let week_from = now - 7 * DAY;
        let mut models: BTreeMap<String, Breakdown> = BTreeMap::new();
        let mut projects: BTreeMap<String, Breakdown> = BTreeMap::new();
        let mut heatmap = vec![vec![0i64; 24]; 7];
        let today_date = local_date(now);
        let (mut week, mut cost_week, mut unpriced, mut last5h, mut cost5h) = (0, 0.0, 0, 0, 0.0);
        for r in self.events_since(provider, week_from) {
            week += r.w;
            cost_week += r.cost.unwrap_or(0.0);
            if r.cost.is_none() {
                unpriced += r.w;
            }
            if r.ts >= now - 5 * HOUR {
                last5h += r.w;
                cost5h += r.cost.unwrap_or(0.0);
            }
            let add = |map: &mut BTreeMap<String, Breakdown>, name: &str| {
                let b = map.entry(name.to_string()).or_insert_with(|| Breakdown {
                    name: name.to_string(),
                    ..Default::default()
                });
                b.w += r.w;
                b.cost += r.cost.unwrap_or(0.0);
            };
            add(&mut models, r.model.as_deref().unwrap_or("(unknown)"));
            if let Some(p) = &r.project {
                add(&mut projects, p);
            }
            if let (Some(t), Some(d)) = (today_date, local_date(r.ts)) {
                let ago = (t - d).num_days();
                if (0..7).contains(&ago) {
                    heatmap[(6 - ago) as usize][local_hour(r.ts) as usize] += r.w;
                }
            }
        }
        let top = |m: BTreeMap<String, Breakdown>| {
            let mut v: Vec<Breakdown> = m.into_values().collect();
            v.sort_by_key(|b| std::cmp::Reverse(b.w));
            v.truncate(8);
            v
        };
        let cost30d = self.history(provider, 30, now).iter().map(|d| d.cost).sum();
        let days = self.daily.get(provider);
        let all = days.into_iter().flat_map(|d| d.values());
        let all_time = all.clone().map(|d| d.w).sum();
        let cost_all = all.map(|d| d.cost).sum();
        let mut models_all = BTreeMap::<String, Breakdown>::new();
        for day in days.into_iter().flat_map(|d| d.values()) {
            for (name, totals) in &day.models {
                let model = models_all.entry(name.clone()).or_insert_with(|| Breakdown {
                    name: name.clone(),
                    ..Default::default()
                });
                model.w += totals.w;
                model.cost += totals.cost;
            }
        }
        let models_week = models.values().cloned().collect();
        let since = days.and_then(|d| d.iter().find(|(_, t)| t.w > 0).map(|(k, _)| k.clone()));
        TokenStats {
            today: today.w,
            cost_today: today.cost,
            today_detail: today,
            last5h,
            week,
            cost5h,
            cost_week,
            cost30d,
            all_time,
            cost_all,
            since,
            unpriced_week: unpriced,
            last_event_at: self.last_event_at.get(provider).copied().filter(|t| *t > 0),
            models: top(models),
            models_week,
            models_all: models_all.into_values().collect(),
            projects: top(projects),
            heatmap,
            sessions: self.sessions(provider, now),
            spend: self.spend(provider, now),
        }
    }

    /// Daily totals for the last `days` days, oldest first.
    pub fn history(&self, provider: &str, days: i64, now: i64) -> Vec<HistoryDay> {
        let by_day = self.daily.get(provider);
        let today = local_date(now);
        (0..days)
            .rev()
            .map(|i| {
                let k = today
                    .and_then(|date| date.checked_sub_signed(chrono::Duration::days(i)))
                    .map(|date| date.to_string())
                    .unwrap_or_else(|| day_key(now - i * DAY));
                let d = by_day.and_then(|d| d.get(&k));
                HistoryDay {
                    day: k,
                    w: d.map(|d| d.w).unwrap_or(0),
                    cost: d.map(|d| d.cost).unwrap_or(0.0),
                    models: d.map(|d| d.models.clone()).unwrap_or_default(),
                }
            })
            .collect()
    }

    /// Daily totals from the first recorded day (at least the last 30 days), oldest first.
    pub fn history_all(&self, provider: &str, now: i64) -> Vec<HistoryDay> {
        let first = self
            .daily
            .get(provider)
            .and_then(|d| d.iter().find(|(_, t)| t.w > 0).map(|(k, _)| k.clone()));
        let span = first
            .and_then(|k| chrono::NaiveDate::parse_from_str(&k, "%Y-%m-%d").ok())
            .zip(local_date(now))
            .map(|(f, t)| (t - f).num_days() + 1)
            .unwrap_or(0);
        self.history(provider, span.clamp(30, 3660), now)
    }

    /// All stored days (for CSV export), oldest first.
    pub fn all_days(&self, provider: &str) -> Vec<(String, DayTotals)> {
        self.daily
            .get(provider)
            .map(|d| d.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default()
    }

    pub fn to_data(&self) -> LedgerData {
        LedgerData {
            v: LEDGER_VERSION,
            model_history: true,
            titles: self.titles.clone(),
            events: self
                .events
                .iter()
                .map(|(p, m)| {
                    (
                        p.clone(),
                        m.iter().map(|(k, r)| (k.clone(), r.clone())).collect(),
                    )
                })
                .collect(),
            daily: self
                .daily
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            last_event_at: self
                .last_event_at
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect(),
            pending: self.pending.clone(),
            backfilled: self.backfilled.clone(),
        }
    }

    /// Returns false when the data is from an incompatible version (it is then ignored).
    pub fn load(&mut self, mut data: LedgerData) -> bool {
        if data.v != LEDGER_VERSION {
            return false;
        }
        // Recover estimates for retained events when a Codex model gains a list price.
        if let Some(events) = data.events.get_mut("codex") {
            for (_, event) in events.iter_mut().filter(|(_, event)| event.cost.is_none() && event.input + event.output + event.cache_read + event.cache_write > 0) {
                let tokens = Tokens {
                    input: event.input as f64,
                    output: event.output as f64,
                    cache_read: event.cache_read as f64,
                    cache_write: event.cache_write as f64,
                    ..Default::default()
                };
                if let Some(cost) = pricing::cost("codex", event.model.as_deref(), &tokens) {
                    event.cost = Some(cost);
                    if let Some(day) = data.daily.get_mut("codex")
                        .and_then(|days| days.get_mut(&day_key(event.ts))) {
                        day.cost += cost;
                        if data.model_history {
                            let name = event.model.as_deref().unwrap_or("(unknown)");
                            day.models.entry(name.to_string()).or_default().cost += cost;
                        }
                    }
                    self.dirty = true;
                }
            }
        }
        if !data.model_history {
            for (provider, events) in &data.events {
                if let Some(days) = data.daily.get_mut(provider) {
                    for (_, event) in events {
                        if let Some(day) = days.get_mut(&day_key(event.ts)) {
                            day.add_model(event, 1);
                        }
                    }
                }
            }
            data.backfilled.clear();
            self.dirty = true;
        }
        self.events = data
            .events
            .into_iter()
            .map(|(p, v)| (p, v.into_iter().collect()))
            .collect();
        self.daily = data.daily.into_iter().collect();
        self.last_event_at = data.last_event_at.into_iter().collect();
        self.pending = data.pending;
        self.titles = data.titles;
        self.backfilled = data.backfilled;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_missing_codex_cost_once() {
        let now = 100 * DAY;
        let mut ledger = Ledger::new(8, 0);
        let tokens = Tokens {
            input: 1_000_000.0,
            output: 100_000.0,
            cache_read: 1_000_000.0,
            ..Default::default()
        };
        ledger.record("codex", "turn", now, tokens, None, None, now);
        let mut data = ledger.to_data();
        data.events.get_mut("codex").unwrap()[0].1.model = Some("gpt-6.2-sol".into());
        for _ in 0..2 {
            assert!(ledger.load(data));
            let stats = ledger.stats("codex", now);
            assert!((stats.cost_all - 3.10).abs() < 1e-9);
            assert!((stats.cost_week - 3.10).abs() < 1e-9);
            assert_eq!(stats.unpriced_week, 0);
            data = ledger.to_data();
        }
    }

    #[test]
    fn backfill_keeps_old_days_and_the_larger_total() {
        let t = |i: f64| Tokens {
            input: i,
            ..Default::default()
        };
        let now = 100 * DAY;
        let mut l = Ledger::new(8, 0);
        // a day the app saw only part of, and one inside the tracked window
        l.record("claude", "a", now - 9 * DAY, t(100.0), None, None, now);
        l.record("claude", "b", now - DAY, t(50.0), None, None, now);
        let mut full = Ledger::new(36_500, i64::MAX);
        full.record("claude", "old", now - 60 * DAY, t(1000.0), None, None, now);
        full.record("claude", "a", now - 9 * DAY, t(100.0), None, None, now);
        full.record("claude", "a2", now - 9 * DAY, t(20.0), None, None, now);
        full.record("claude", "b", now - DAY, t(999.0), None, None, now);
        assert!(!l.is_backfilled("claude"));
        l.merge_backfill("claude", &full, &day_key(now - 8 * DAY));
        assert!(l.is_backfilled("claude"));
        let st = l.stats("claude", now);
        assert_eq!(st.all_time, 1000 + 120 + 50, "old day added, partial day completed, recent day kept");
        assert_eq!(st.since.as_deref(), Some(day_key(now - 60 * DAY).as_str()));
        // pruning drops old events but never the daily record
        l.prune(now + 400 * DAY);
        assert_eq!(l.stats("claude", now).all_time, 1170);
        assert_eq!(l.history_all("claude", now).len(), 61);
        // survives a save and load
        let mut back = Ledger::new(8, 0);
        assert!(back.load(l.to_data()));
        assert!(back.is_backfilled("claude"));
    }

    #[test]
    fn legacy_model_history_backfills_without_losing_totals() {
        let now = 100 * DAY;
        let old = now - 60 * DAY;
        let missing = now - 59 * DAY;
        let tokens = Tokens {
            input: 1_000_000.0,
            ..Default::default()
        };
        let mut original = Ledger::new(36_500, i64::MAX);
        original.record("claude", "old", old, tokens.clone(), Some("claude-opus-5-5"), None, now);
        original.record("claude", "missing", missing, tokens.clone(), Some("claude-opus-5-5"), None, now);
        original.record("claude", "today", now, tokens.clone(), Some("claude-opus-5-5"), None, now);
        let mut legacy = original.to_data();
        legacy.model_history = false;
        legacy.backfilled.insert("claude".into());
        legacy.events.get_mut("claude").unwrap().retain(|(_, event)| event.ts == now);
        for day in legacy.daily.get_mut("claude").unwrap().values_mut() {
            day.models.clear();
        }

        let mut upgraded = Ledger::new(8, i64::MAX);
        assert!(upgraded.load(legacy));
        assert!(!upgraded.is_backfilled("claude"));
        let mut logs = Ledger::new(36_500, i64::MAX);
        logs.record("claude", "old", old, tokens, Some("claude-opus-5-5"), None, now);
        upgraded.merge_backfill("claude", &logs, &day_key(now - 8 * DAY));
        upgraded.prune(now + 9 * DAY);

        let mut reloaded = Ledger::new(8, i64::MAX);
        assert!(reloaded.load(upgraded.to_data()));
        let stats = reloaded.stats("claude", now);
        assert_eq!(stats.all_time, 3_000_000);
        assert_eq!(stats.cost_all, original.stats("claude", now).cost_all);
        assert_eq!(stats.models_all.len(), 1);
        assert_eq!(stats.models_all[0].w, 2_000_000);
        let history = reloaded.history_all("claude", now);
        assert_eq!(history.last().unwrap().models["claude-opus-5-5"].w, 1_000_000);
    }

    #[test]
    fn deltas_cost_and_breakdowns() {
        let mut l = Ledger::new(8, 1000);
        let now = 10 * DAY;
        let t = |i: f64| Tokens {
            input: i,
            ..Default::default()
        };
        assert_eq!(
            l.record("x", "k", 500, t(100.0), None, None, now),
            0,
            "outside lookback"
        );
        let ts = now - HOUR;
        assert_eq!(
            l.record(
                "claude",
                "k2",
                ts,
                t(1_000_000.0),
                Some("claude-opus-5-5"),
                Some("app"),
                now
            ),
            1_000_000
        );
        assert_eq!(
            l.record(
                "claude",
                "k2",
                ts,
                t(1_000_000.0),
                Some("claude-opus-5-5"),
                Some("app"),
                now
            ),
            0,
            "duplicate"
        );
        assert_eq!(
            l.record(
                "claude",
                "k3",
                ts,
                t(500_000.0),
                Some("mystery-model"),
                Some("lib"),
                now
            ),
            500_000
        );
        let s = l.stats("claude", now);
        assert_eq!(s.week, 1_500_000);
        assert!(
            (s.cost_week - 4.0).abs() < 1e-9,
            "only the priced model counts: {}",
            s.cost_week
        );
        assert_eq!(s.unpriced_week, 500_000);
        assert_eq!(s.projects[0].name, "app");
        assert_eq!(s.models.len(), 2);
        assert_eq!(s.heatmap.len(), 7);
        assert_eq!(
            s.heatmap[6].iter().sum::<i64>() + s.heatmap[5].iter().sum::<i64>(),
            1_500_000
        );
        assert_eq!(l.take_pending().get("claude"), Some(&1_500_000));
        assert_eq!(
            weigh(&Tokens {
                input: 1000.0,
                output: 500.0,
                cache_read: 10000.0,
                cache_write: 2000.0,
                ..Default::default()
            }),
            4500
        );

        // re-recording with new numbers moves the daily totals by the difference
        l.record(
            "claude",
            "k2",
            ts,
            t(2_000_000.0),
            Some("claude-opus-5-5"),
            None,
            now,
        );
        let h = l.history("claude", 1, now);
        assert_eq!(h[0].w + l.history("claude", 2, now)[0].w, 2_500_000);
    }
}
