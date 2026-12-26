//! Where the tokens of the last 7 days went: per session, and by kind of token.

use super::ledger::{EventRec, Ledger};
use crate::pricing;
use crate::time::{DAY, HOUR};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Requests carrying at least this much context count as "long".
const LONG_CONTEXT: i64 = 150_000;
/// Cache writes smaller than this are ordinary growth, not a chat saved all over again.
const REBUILD_MIN: i64 = 20_000;
const MAX_SESSIONS: usize = 25;

/// One conversation (its subagents included).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStat {
    pub id: String,
    pub title: Option<String>,
    pub project: Option<String>,
    /// The model that used the most tokens.
    pub model: Option<String>,
    pub w: i64,
    pub cost: f64,
    pub cost_partial: bool,
    pub requests: i64,
    pub last: i64,
    /// The largest context a single request carried.
    pub peak_context: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Kind {
    pub tokens: i64,
    pub cost: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Spend {
    pub requests: i64,
    pub input: Kind,
    pub output: Kind,
    pub cache_read: Kind,
    pub cache_write: Kind,
    /// Requests with a long context, and what they cost.
    pub long: Kind,
    pub long_requests: i64,
    /// A chat's context saved again instead of being read from the cache.
    pub rebuilt: Kind,
    pub rebuilds: i64,
    /// The part of `rebuilt` after a break of over an hour, when the cache has run out.
    pub rebuilt_idle: Kind,
    /// The part of `rebuilt` right after changing the model (each has its own cache).
    pub rebuilt_switch: Kind,
}

fn context(r: &EventRec) -> i64 {
    r.input + r.cache_read + r.cache_write
}

impl Ledger {
    /// The sessions of the last 7 days, the most expensive first.
    pub fn sessions(&self, provider: &str, now: i64) -> Vec<SessionStat> {
        let mut found: HashMap<&str, (SessionStat, BTreeMap<&str, i64>)> = HashMap::new();
        for r in self.events_since(provider, now - 7 * DAY) {
            let Some(id) = r.session.as_deref() else {
                continue;
            };
            let (s, models) = found.entry(id).or_default();
            s.w += r.w;
            s.cost += r.cost.unwrap_or(0.0);
            s.cost_partial |= r.cost.is_none();
            s.requests += 1;
            s.peak_context = s.peak_context.max(context(r));
            if r.ts >= s.last {
                s.last = r.ts;
                s.project = r.project.clone().or(s.project.take());
            }
            if let Some(m) = &r.model {
                *models.entry(m).or_default() += r.w;
            }
        }
        let mut out: Vec<SessionStat> = found
            .into_iter()
            .map(|(id, (s, models))| SessionStat {
                id: id.to_string(),
                title: self.title(provider, id),
                model: models
                    .into_iter()
                    .max_by_key(|(_, w)| *w)
                    .map(|(m, _)| m.to_string()),
                ..s
            })
            .collect();
        out.sort_by(|a, b| b.cost.total_cmp(&a.cost).then(b.w.cmp(&a.w)));
        out.truncate(MAX_SESSIONS);
        out
    }

    /// The last 7 days by kind of token, with the two things that cost the most: very long
    /// chats, and chats whose context had to be saved to the cache again.
    pub fn spend(&self, provider: &str, now: i64) -> Spend {
        let mut events: Vec<&EventRec> = self.events_since(provider, now - 7 * DAY).collect();
        events.sort_by_key(|r| r.ts);
        let mut before: HashMap<&str, (i64, Option<&str>)> = HashMap::new();
        let mut out = Spend::default();
        for r in events {
            let [input, output, write, read] =
                pricing::parts(provider, r.model.as_deref(), &r.tokens()).unwrap_or_default();
            let add = |kind: &mut Kind, tokens: i64, cost: f64| {
                kind.tokens += tokens;
                kind.cost += cost;
            };
            out.requests += 1;
            add(&mut out.input, r.input, input);
            add(&mut out.output, r.output, output);
            add(&mut out.cache_write, r.cache_write, write);
            add(&mut out.cache_read, r.cache_read, read);
            if context(r) >= LONG_CONTEXT {
                out.long_requests += 1;
                add(&mut out.long, r.w, r.cost.unwrap_or(0.0));
            }
            if let Some(id) = r.session.as_deref() {
                let model = r.model.as_deref();
                let prev = before.insert(id, (r.ts, model));
                let resaved = r.cache_write >= REBUILD_MIN && r.cache_write > r.cache_read;
                if let Some((ts, last_model)) = prev.filter(|_| resaved) {
                    out.rebuilds += 1;
                    add(&mut out.rebuilt, r.cache_write, write);
                    if last_model != model {
                        add(&mut out.rebuilt_switch, r.cache_write, write);
                    } else if r.ts - ts > HOUR {
                        add(&mut out.rebuilt_idle, r.cache_write, write);
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::ledger::Tokens;
    use super::*;

    #[test]
    fn sessions_and_costly_habits() {
        let now = 100 * DAY;
        let mut l = Ledger::new(8, 0);
        let mut add = |key: &str, session: &str, ts: i64, t: Tokens| {
            l.record("claude", key, ts, t, Some("claude-opus-5-6"), Some("app"), now);
            l.tag_session("claude", key, session);
        };
        let write = |n: f64| Tokens {
            cache_write: n,
            cache_write_1h: n,
            ..Default::default()
        };
        let read = Tokens {
            cache_read: 200_000.0,
            output: 1000.0,
            ..Default::default()
        };
        add("a1", "a", now - 5 * HOUR, write(100_000.0));
        add("a2", "a", now - 5 * HOUR + 1000, read);
        // back after a break: the same context is saved again
        add("a3", "a", now - 2 * HOUR, write(100_000.0));
        add("b1", "b", now - HOUR, write(30_000.0));
        // older than the 7 days
        add("c1", "c", now - 7 * DAY - HOUR, write(900_000.0));
        l.set_title("claude", "a", "Guessed", false);
        l.set_title("claude", "a", "Mine", true);
        l.set_title("claude", "a", "Guessed again", false);

        let s = l.sessions("claude", now);
        assert_eq!(s.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(s[0].title.as_deref(), Some("Mine"));
        assert_eq!((s[0].requests, s[0].peak_context), (3, 200_000));
        assert_eq!(s[1].title, None);
        // two saves at $8, the read at $0.20 and the output at $20 per 1M
        assert!((s[0].cost - (1.6 + 0.04 + 0.02)).abs() < 1e-9, "{}", s[0].cost);

        let sp = l.spend("claude", now);
        assert_eq!((sp.requests, sp.long_requests, sp.rebuilds), (4, 1, 1));
        assert!((sp.rebuilt.cost - 0.8).abs() < 1e-9);
        assert_eq!((sp.rebuilt_idle.tokens, sp.rebuilt_switch.tokens), (100_000, 0));
        let parts = sp.input.cost + sp.output.cost + sp.cache_read.cost + sp.cache_write.cost;
        assert!((parts - l.stats("claude", now).cost_week).abs() < 1e-9);

        // survives a restart
        let mut back = Ledger::new(8, 0);
        assert!(back.load(l.to_data()));
        assert_eq!(back.sessions("claude", now)[0].title.as_deref(), Some("Mine"));
    }
}
