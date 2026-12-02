//! The usage recap notification: when one is due, and what it says.
//!
//! Pure functions only, so the schedule and the wording are unit-tested without a window
//! system. The app decides *where* to show it; this module decides *whether* and *what*.

use crate::usage::ledger::Breakdown;
use crate::usage::Snapshot;
use chrono::NaiveDate;

/// Whole days between two sends of the weekly recap.
const WEEK_DAYS: i64 = 7;

/// Whether a recap should go out now.
///
/// `last` is the day the previous one was sent. A daily recap goes out once per calendar day
/// from `hour` on; a weekly one once the last send is 7 days old. Anchoring to the last send
/// rather than to a weekday means a sleeping laptop delays a recap but never skips one.
pub fn due(mode: &str, hour: u32, today: NaiveDate, now_hour: u32, last: Option<NaiveDate>) -> bool {
    if now_hour < hour {
        return false;
    }
    match (mode, last) {
        ("daily", Some(l)) => today > l,
        ("weekly", Some(l)) => (today - l).num_days() >= WEEK_DAYS,
        ("daily" | "weekly", None) => true,
        _ => false,
    }
}

/// Parse the `YYYY-MM-DD` day stored with the last send (see `time::day_key`).
pub fn parse_day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// Spend and the busiest models, summed over every enabled agent.
#[derive(Debug, Clone, Default)]
pub struct Totals {
    pub cost_today: f64,
    pub cost_week: f64,
    /// Models over the last 7 days, biggest first.
    pub models: Vec<Breakdown>,
}

/// Fold the enabled agents of a snapshot into one set of totals.
pub fn totals(snap: &Snapshot) -> Totals {
    let mut t = Totals::default();
    for p in snap.providers.iter().filter(|p| p.enabled) {
        t.cost_today += p.tokens.cost_today;
        t.cost_week += p.tokens.cost_week;
        for m in &p.tokens.models {
            match t.models.iter_mut().find(|x| x.name == m.name) {
                Some(x) => {
                    x.w += m.w;
                    x.cost += m.cost;
                }
                None => t.models.push(m.clone()),
            }
        }
    }
    t.models.sort_by(|a, b| b.cost.total_cmp(&a.cost));
    t
}

fn usd(v: f64) -> String {
    if v >= 100.0 {
        format!("${v:.0}")
    } else {
        format!("${v:.2}")
    }
}

/// Title and body of the recap, or `None` when there was nothing to report.
/// Amounts are API-equivalent USD, like the rest of the app.
pub fn compose(mode: &str, t: &Totals, en: bool) -> Option<(String, String)> {
    let spend = if mode == "weekly" { t.cost_week } else { t.cost_today };
    if spend <= 0.0 {
        return None;
    }
    let (title, label) = match (mode == "weekly", en) {
        (false, true) => ("AgentMeter · today", "Today"),
        (false, false) => ("AgentMeter · 오늘", "오늘"),
        (true, true) => ("AgentMeter · this week", "7 days"),
        (true, false) => ("AgentMeter · 이번 주", "7일"),
    };
    let mut body = if mode == "weekly" {
        format!("{label} {}", usd(t.cost_week))
    } else {
        format!("{label} {} · 7d {}", usd(t.cost_today), usd(t.cost_week))
    };
    let total: f64 = t.models.iter().map(|m| m.cost).sum();
    if let Some(top) = t.models.first().filter(|m| m.cost > 0.0 && total > 0.0) {
        let share = (top.cost / total * 100.0).round() as i64;
        let sep = if en { "Top model" } else { "가장 많이 쓴 모델" };
        body.push_str(&format!(" · {sep}: {} ({share}%)", top.name));
    }
    Some((title.to_string(), body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn model(name: &str, cost: f64) -> Breakdown {
        Breakdown {
            name: name.into(),
            w: 1,
            cost,
        }
    }

    #[test]
    fn parses_the_stored_day() {
        assert_eq!(parse_day("2026-12-02"), Some(d(2026, 12, 2)));
        assert_eq!(parse_day("garbage"), None);
    }

    #[test]
    fn off_and_unknown_modes_never_fire() {
        assert!(!due("off", 18, d(2026, 12, 2), 20, None));
        assert!(!due("hourly", 18, d(2026, 12, 2), 20, None));
    }

    #[test]
    fn daily_waits_for_the_hour_and_fires_once_a_day() {
        let today = d(2026, 12, 2);
        assert!(!due("daily", 18, today, 17, None), "too early");
        assert!(due("daily", 18, today, 18, None));
        assert!(due("daily", 18, today, 23, Some(d(2026, 12, 1))));
        assert!(!due("daily", 18, today, 23, Some(today)), "already sent today");
    }

    #[test]
    fn a_sleeping_laptop_delays_the_weekly_recap_but_never_skips_it() {
        let last = d(2026, 11, 25);
        assert!(!due("weekly", 9, d(2026, 12, 1), 10, Some(last)), "6 days");
        assert!(due("weekly", 9, d(2026, 12, 2), 10, Some(last)), "7 days");
        assert!(due("weekly", 9, d(2026, 12, 5), 10, Some(last)), "late is still due");
        assert!(due("weekly", 9, d(2026, 12, 2), 9, None), "first one");
    }

    fn agent(id: &str, enabled: bool, today: f64, week: f64, models: Vec<Breakdown>) -> serde_json::Value {
        let mut tokens = serde_json::to_value(crate::usage::ledger::TokenStats::default()).unwrap();
        tokens["costToday"] = today.into();
        tokens["costWeek"] = week.into();
        tokens["models"] = serde_json::to_value(models).unwrap();
        serde_json::json!({
            "id": id, "name": id, "enabled": enabled, "plan": null, "windows": [],
            "source": "log", "apiError": null, "scanError": null, "commandError": null,
            "logFiles": 0, "limitsAt": null, "authExpiresAt": null, "tokens": tokens,
            "history": [], "detected": true
        })
    }

    #[test]
    fn totals_merge_models_across_enabled_agents_and_rank_by_cost() {
        let snap: Snapshot = serde_json::from_value(serde_json::json!({
            "at": 0,
            "providers": [
                agent("claude", true, 3.0, 20.0, vec![model("opus", 4.0), model("sonnet", 1.0)]),
                agent("codex", true, 1.0, 5.0, vec![model("sonnet", 2.5)]),
                agent("gemini", false, 99.0, 99.0, vec![model("flash", 99.0)]),
            ]
        }))
        .unwrap();
        let t = totals(&snap);
        assert_eq!(t.cost_today, 4.0, "disabled agents are left out");
        assert_eq!(t.cost_week, 25.0);
        let names: Vec<_> = t.models.iter().map(|m| (m.name.as_str(), m.cost)).collect();
        assert_eq!(names, vec![("opus", 4.0), ("sonnet", 3.5)]);
    }

    #[test]
    fn daily_text_names_spend_and_top_model() {
        let t = Totals {
            cost_today: 12.5,
            cost_week: 80.0,
            models: vec![model("claude-opus-5-5", 9.0), model("claude-haiku-5-5", 1.0)],
        };
        let (title, body) = compose("daily", &t, true).unwrap();
        assert_eq!(title, "AgentMeter · today");
        assert_eq!(body, "Today $12.50 · 7d $80.00 · Top model: claude-opus-5-5 (90%)");
    }

    #[test]
    fn weekly_text_and_korean() {
        let t = Totals {
            cost_today: 0.0,
            cost_week: 272.4,
            models: vec![model("sonnet", 1.0)],
        };
        let (_, body) = compose("weekly", &t, true).unwrap();
        assert_eq!(body, "7 days $272 · Top model: sonnet (100%)");
        let (title, _) = compose("weekly", &t, false).unwrap();
        assert_eq!(title, "AgentMeter · 이번 주");
    }

    #[test]
    fn nothing_to_report_means_no_notification() {
        assert!(compose("daily", &Totals::default(), true).is_none());
        let quiet_today = Totals {
            cost_week: 50.0,
            ..Default::default()
        };
        assert!(compose("daily", &quiet_today, true).is_none());
        assert!(compose("weekly", &quiet_today, true).is_some());
    }
}
