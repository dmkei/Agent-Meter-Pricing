//! Outages reported on the official status pages, so a service that is down isn't mistaken
//! for a login problem. Only the parts the coding agents depend on are looked at.

use super::common::{fetch_json, str_of, Http};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How often the status pages are asked.
pub const EVERY_MS: i64 = 5 * 60_000;

/// A problem on a status page.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceIssue {
    /// "Claude Code: partial outage"
    pub text: String,
    /// The status page, for people.
    pub url: String,
}

struct Page {
    provider: &'static str,
    url: &'static str,
    parts: &'static [&'static str],
}

const PAGES: &[Page] = &[
    Page {
        provider: "claude",
        url: "https://status.claude.com",
        parts: &["Claude Code", "Claude API (api.anthropic.com)"],
    },
    Page {
        provider: "codex",
        url: "https://status.openai.com",
        parts: &["Codex API", "CLI", "VS Code extension", "Codex in ChatGPT Desktop"],
    },
];

/// Worst last; anything else (operational, planned maintenance) is not a problem.
const LEVELS: &[(&str, &str)] = &[
    ("degraded_performance", "degraded performance"),
    ("partial_outage", "partial outage"),
    ("major_outage", "major outage"),
];

/// The worst problem among `parts`, from a status page's `api/v2/summary.json`.
fn worst(summary: &Value, parts: &[&str]) -> Option<String> {
    let components = summary.get("components")?.as_array()?;
    components
        .iter()
        .filter_map(|c| {
            let name = str_of(c.get("name")).filter(|n| parts.contains(n))?;
            let status = str_of(c.get("status"))?;
            let level = LEVELS.iter().position(|(id, _)| *id == status)?;
            Some((level, name))
        })
        .max_by_key(|(level, _)| *level)
        .map(|(level, name)| {
            let name = name.split(" (").next().unwrap_or(name);
            let name = if name == "CLI" { "Codex CLI" } else { name };
            format!("{name}: {}", LEVELS[level].1)
        })
}

/// Ask this provider's status page. None when all is well, or when the page can't be read.
pub fn check(http: &dyn Http, provider: &str) -> Option<ServiceIssue> {
    let page = PAGES.iter().find(|p| p.provider == provider)?;
    let url = format!("{}/api/v2/summary.json", page.url);
    let res = fetch_json(http, "GET", &url, &[], None).ok()?;
    let text = worst(res.json.as_ref().filter(|_| res.ok())?, page.parts)?;
    Some(ServiceIssue {
        text,
        url: page.url.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_parts_agents_use_count() {
        let page = |code: &str, api: &str| {
            json!({ "components": [
                { "name": "Claude for Government", "status": "major_outage" },
                { "name": "Claude Code", "status": code },
                { "name": "Claude API (api.anthropic.com)", "status": api },
            ] })
        };
        let parts = PAGES[0].parts;
        assert_eq!(worst(&page("operational", "under_maintenance"), parts), None);
        assert_eq!(
            worst(&page("degraded_performance", "major_outage"), parts).unwrap(),
            "Claude API: major outage"
        );
        assert_eq!(worst(&json!({}), parts), None);
    }
}
