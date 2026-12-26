<div align="center">

<img src="docs/screenshots/en/demo.gif" alt="AgentMeter demo: the floating strip, PageUp switching it to the card and back, limits and the run-out forecast updating (time-lapse)" width="100%">

# Agent Meter + Pricing

**English** | [Українська](README.uk.md)

> A macOS-only fork of [AgentMeter](https://github.com/cheapbutsimilar/Agent-Meter) (MIT) that adds a price-per-token table, task-to-model notes and an optional usage recap. No prebuilt releases: [build from source](#build-from-source). The Windows and Linux code, installers and the Antigravity provider were removed.

Live usage limits for **Claude Code · Codex · Gemini CLI · Grok · MiniMax · Z.AI · Qwen · DeepSeek**,<br>
in your Mac menu bar and on your desktop.

![macOS 11+](https://img.shields.io/badge/macOS-11%2B-2B2B2B?style=flat-square&logo=apple&logoColor=white)
![Rust · Tauri 2](https://img.shields.io/badge/Rust-Tauri%202-2B2B2B?style=flat-square&logo=tauri&logoColor=white)
![100% local](https://img.shields.io/badge/100%25%20local-zero%20telemetry-2B2B2B?style=flat-square)
[![MIT](https://img.shields.io/badge/license-MIT-2B2B2B?style=flat-square)](LICENSE)

[Features](#features) &nbsp;·&nbsp;
[Widget](#widget) &nbsp;·&nbsp;
[Dashboard](#dashboard) &nbsp;·&nbsp;
[Install](#install) &nbsp;·&nbsp;
[How it works](#how-it-works) &nbsp;·&nbsp;
[Privacy](#privacy) &nbsp;·&nbsp;
[FAQ](#faq) &nbsp;·&nbsp;
[Development](#development)

</div>

If you use several AI coding agents, it's hard to tell **which limit runs out first** and **whether you'll
make it to the reset**. AgentMeter reads the official limit percentages from each service and the usage logs on
your own machine, and shows them as one line or a small card on the desktop. It works out when a
limit will run out at your current pace, alerts you only when it's urgent, and shows what the same usage would
have cost at API prices.

- **100% local, zero telemetry.** No server, no account and no analytics. Your usage never leaves your computer.
- **Verifiable source build.** Everything builds from this repository: [build it yourself](#build-from-source).
- **Small and light.** Rust + Tauri, reading only new log lines.

## Features

| | |
| --- | --- |
| **Official limit %** | Claude 5-hour, weekly and per-model limits (such as Claude Fable), Codex 5-hour and weekly (account-wide), Gemini CLI daily quotas, straight from each service. While an agent is working, limits are re-checked within a minute. MiniMax (M Plan / Token Plan) and Z.AI (GLM Coding Plan) 5-hour and weekly limits come from their official endpoints with the API key you enter. **Qwen Code has no % limit API, so it is tracked by local tokens and cost instead.** DeepSeek is pay-as-you-go: its prepaid balance (total, granted and topped-up, per currency) comes from the official balance API, with an optional low-balance alert. |
| **Run-out forecast** | Works out when a limit will run out from your recent pace, and shows `▲ runs out in 40m at this pace` when that's before the reset. |
| **Pace mark** | A mark on each bar shows how much of the limit window has passed. If the bar is ahead of the mark, you're going faster than usual. |
| **API-equivalent cost** | Estimates today's, 7-day and 30-day cost at public API prices, e.g. `$44.48 today · 7d $272 · 30d $1,016`. Costs are shown in USD, with CAD or both also available. |
| **Plan capacity** | Estimates how many tokens your plan includes per week and month, how much you used this month, and what that would cost at API prices. Scaled up from the weekly percentage, because the vendors publish no token numbers. |
| **Where tokens go** | The last 7 days split into saving context, re-reading it, answers and new input, the most expensive sessions by name, and what would make your limits last longer. |
| **Weekly limit history** | How far you used each weekly limit, and whether your plan fits. |
| **Outage check** | Marks an agent when the official Claude or OpenAI status page reports a problem. Can be turned off in Alerts. |
| **Budgets and savings** | Optional daily and monthly API-cost budgets with alerts, and a comparison of this month's API-equivalent cost with your subscription fees. |
| **Analytics** | Daily token and cost charts (14 or 30 days), an hour-of-day heatmap, usage by project and model, and CSV export. |
| **Price per token** | A *Models & tasks* page in the dashboard lists the public price per 1M input, output and cache-read tokens for the main Claude, GPT and Gemini models. It reads the same table the cost estimate uses, so the two never disagree. |
| **Task-to-model notes** | Your own short list of which model to use for which task (for example *quick edits → Haiku*), editable in the dashboard and stored only on your computer. |
| **Usage recap** | Optional daily or weekly notification with your API-equivalent spend and busiest model. Off by default; set the hour in Alerts. A sleeping laptop delays a recap but never skips one. |
| **Quiet alerts** | Notifies at thresholds (80% and 95% by default), on resets, and only when a limit will run out within the hour. Each alert fires once per window, even across restarts. |
| **One-click connect** | Missing CLI or login? One button opens a terminal that installs the CLI and runs its login, and AgentMeter picks it up when you're done. |
| **Update prompts** | When a new version ships you see what's new and choose *Update now* or *Later*. Past patch notes are always one click away in Settings. |

## Widget

One widget, two layouts. Press `PageUp` to switch.

- **Card (default)**: a floating card with each agent's limit bars, what's left, time to reset, run-out forecasts,
  and today's tokens and cost. Put it anywhere, on any monitor.
- **Strip**: one line per agent, like `↻02h 5H ▬▬▬ 37%`. It floats on the desktop (a Mac has no taskbar to dock into).

| To | Do |
| --- | --- |
| Switch strip ↔ card | `PageUp`, or the right-click menu |
| Hide / show the widget | Hide button on the widget (next to ⚙); `Shift+PageUp` (`fn` + `Shift` + `↑`) hides it or brings it back |
| Open the dashboard | Double-click the widget, or click the tray icon (on a Mac: the menu bar icon → Open dashboard) |
| Widget settings | The ⚙ button on the widget |
| Lock position · always on top · show remaining | Right-click menu |

The widget steps behind full-screen apps such as videos and games.

<img src="docs/screenshots/en/widget-strip-duo.png" alt="The strip layout: Claude and Codex limits in one line, as a floating strip" width="100%">

<p align="center"><img src="docs/screenshots/en/widget-card.png" alt="The card layout" width="60%"></p>

### Appearance

Pick a theme in Dashboard → **Appearance**. Every value stays within safe ranges, so nothing can break the layout.

<img src="docs/screenshots/en/themes.png" alt="AgentMeter, Nordic, Midnight and Rose themes" width="100%">

- **Mode**: system, light or dark (system follows macOS)
- **Themes**: AgentMeter, Midnight, Nordic, Forest, Graphite and Rose, each in light and dark
- **Colors**: your own accent, background and text colors, with a warning when text contrast drops below 4.5:1
- **Size**: font, dashboard scale (90–125%), and widget opacity, scale, bar length, card width and corner radius

## Dashboard

<img src="docs/screenshots/en/dashboard-overview.png" alt="Dashboard overview" width="100%">

<table>
<tr>
<td width="50%"><img src="docs/screenshots/en/dashboard-analytics.png" alt="Analytics"><p align="center"><b>Analytics</b> · daily charts, hourly heatmap, usage by project and model</p></td>
<td width="50%"><img src="docs/screenshots/en/dashboard-display.png" alt="Widget settings"><p align="center"><b>Widget</b> · turn items on and off with a live preview</p></td>
</tr>
<tr>
<td><img src="docs/screenshots/en/dashboard-appearance.png" alt="Appearance"><p align="center"><b>Appearance</b> · themes, colors, fonts and sizes</p></td>
<td><img src="docs/screenshots/en/dashboard-agents.png" alt="Agents"><p align="center"><b>Agents</b> · login, official APIs, which limits to show</p></td>
</tr>
<tr>
<td><img src="docs/screenshots/en/dashboard-alerts.png" alt="Alerts and shortcuts"><p align="center"><b>Alerts &amp; shortcuts</b> · thresholds, reset and run-out alerts</p></td>
<td><img src="docs/screenshots/en/dashboard-general.png" alt="General"><p align="center"><b>General</b> · language, startup, updates, currency</p></td>
</tr>
</table>

## Install

### macOS

1. [Build from source](#build-from-source) (`cargo tauri build`). This gives you `AgentMeter.app` and a `.dmg` under `target/release/bundle/`.
2. Open the `.dmg` and drag **AgentMeter** into **Applications**.
3. The app isn't notarized by Apple (an independent open-source project), so **Gatekeeper** blocks the first
   launch with *"AgentMeter" can't be opened* / *Apple could not verify…*. Allow it once in either way:
   - **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to AgentMeter, then
     confirm. (On macOS 14 and earlier, Control-click the app in Applications → **Open** → **Open** also works.)
   - Or in Terminal: `xattr -dr com.apple.quarantine /Applications/AgentMeter.app`
4. AgentMeter lives in the **menu bar** (no Dock icon). Click the gauge icon for the menu, and use the floating
   widget in either layout (strip or card). `PageUp` switches them (`fn` + `↑` on a MacBook keyboard), and
   *Always on top* is in the widget's right-click menu.

On a Mac, Claude Code's login is read from the **Keychain** (`Claude Code-credentials`). When that login expires, AgentMeter renews it and saves it back to the same Keychain item, so macOS may ask once
whether AgentMeter may use it: choose **Always Allow**. Until you do, Claude shows no limit bars.

Patch notes are in [CHANGELOG.md](CHANGELOG.md). Self-updates are off by default. They point at this fork's releases, and none are published yet.

> Mac only (macOS 11+, Apple Silicon and Intel). This fork has no Windows or Linux code.

## How it works

There's no AgentMeter server. Everything is read from **log files on your machine** and the **logins each CLI has
already saved**.

| Agent | Tokens & cost (local logs) | Limit % (official API) | Login |
| --- | --- | --- | --- |
| **Claude Code** | `~/.claude/projects/**/*.jsonl` | `api.anthropic.com/api/oauth/usage`: 5-hour, weekly and per-model limits (e.g. Fable); plan from `/api/oauth/profile` | `~/.claude/.credentials.json` · macOS Keychain |
| **Codex CLI** | `~/.codex/sessions/**/rollout-*.jsonl` | `chatgpt.com/backend-api/wham/usage`: account-wide 5-hour and weekly, including other computers and Codex cloud | `~/.codex/auth.json` |
| **Gemini CLI** | `~/.gemini/tmp/*/chats/session-*.jsonl` | Code Assist `retrieveUserQuota`: daily quota per model | `~/.gemini/oauth_creds.json` |
| **Grok** | `~/.grok/**/*.jsonl` | No official API: estimated from a token budget, or a [custom command](#custom-command) | |
| **MiniMax** (M Plan / Token Plan) | none (used through other tools) | `www.minimax.io/v1/token_plan/remains` (China: `api.minimaxi.com`): 5-hour and weekly limits of the `general` bucket, from the `*_remaining_percent` fields | API key in Agents → MiniMax (Global / China) |
| **Z.AI** (GLM Coding Plan) | none (used through other tools) | `api.z.ai/api/monitor/usage/quota/limit` (China: `open.bigmodel.cn`): 5-hour and weekly token limits, monthly web search / reader as a minor window | API key in Agents → Z.AI (Global / China) |
| **Qwen Code** | `~/.qwen/projects/*/chats/*.jsonl` (+ `chats/archive/`; up to 0.3: `~/.qwen/tmp/*/chats/session-*.json`; `QWEN_HOME`, `QWEN_RUNTIME_DIR`) | **No % limit API: local token and cost tracking only.** Chat recording is on unless you turned it off (`general.chatRecording` or `--chat-recording`). Shown as soon as Qwen Code is installed, even before anything is recorded | |
| **DeepSeek** (API · DeepSeek Harness) | `~/.dsh/sessions/*/*/session.v4.jsonl[.zstd]` (DeepSeek Harness; `DSH_HOME`). Without Harness logs: balance only, no usage | `api.deepseek.com/user/balance`: total, granted and topped-up balance per currency (CNY / USD). **No % limits** (pay-as-you-go); spend is only shown as an estimate from balance changes, with the window it was observed over | API key in Agents → DeepSeek |

- Only **new lines** are read. Sessions that were resumed (and copy earlier messages) and duplicate events are
  filtered out.
- Token counts weigh cache reads at 10% (input + output + cache writes + cache reads × 0.1).
- Projects are grouped by the working folder recorded in the logs.
- `CLAUDE_CONFIG_DIR` and `CODEX_HOME` are respected. Other log locations can be added under
  Dashboard → Agents → **Extra log folders**.
- The usage APIs are undocumented internal endpoints and may change. If they fail, log-based tracking keeps
  working, and AgentMeter backs off when a server answers *too many requests* (429).

### Privacy

- **No telemetry, no analytics, no account.** Your usage history stays on your computer.
- Login tokens are only sent to the official endpoints above. When a Claude Code token expires, AgentMeter renews
  it the same way Claude Code does and saves it back to the same file. It does this because Claude Code sessions
  inside the Claude desktop app don't refresh that file. Other CLIs' tokens are read-only.
- The only network requests go to the endpoints in the table, the Claude login refresh (`platform.claude.com`),
  the USD → CAD exchange rate (`open.er-api.com`), the public status pages (`status.claude.com`, `status.openai.com`),
  and update checks (GitHub Releases).
- Session names are read from the agents' own logs and kept only in AgentMeter's data folder on your Mac.
- MiniMax, Z.AI and DeepSeek API keys are kept in AgentMeter's settings file on this computer and are only sent to their official endpoints above. The app's windows never receive a key: they only see a masked form such as `sk-…f3a9`, and keys are never logged.

### Custom command

Point any agent at a command, and its JSON output drives the limit gauge. This is handy when another tool knows
the official limits.

```json
{ "plan": "SuperGrok", "windows": [ { "label": "5H", "usedPercent": 42, "resetsAt": "2026-11-17T12:00:00Z" } ] }
```

## FAQ

<details>
<summary><b>Why is the cost different from my bill?</b></summary>

The cost is what the **same usage would have cost at public API prices**. It isn't your subscription price
(Pro, Max and so on) or anything you were charged. Use it to see how much your subscription saves compared with
the API. Models without a public price are left out.
</details>

<details>
<summary><b>Does it include usage from my other computers?</b></summary>

**Limit percentages**, yes. They come from the official APIs, so they cover your whole account (Claude, Codex,
Gemini). **Tokens and costs** count this computer's logs only.
</details>

<details>
<summary><b>I changed my plan, but the old one still shows.</b></summary>

The plan is re-read from your account every 30 minutes. Wait a little, or log in to the CLI again to update it
right away.
</details>

<details>
<summary><b>What is "Fable", and why don't I see it?</b></summary>

Fable is a Claude model with its own weekly limit, on top of the overall weekly limit. AgentMeter shows such
per-model limits whenever Claude's usage API reports them. Make sure **Model limits (Fable)** is on under
Dashboard → Agents → Claude.
</details>

<details>
<summary><b>The widget disappeared.</b></summary>

Press `Shift+PageUp`, or turn the widget back on from the tray menu. If it's somewhere odd, use Dashboard →
Widget → **Reset position**.
</details>

<details>
<summary><b>PageUp stopped working in other apps.</b></summary>

Global shortcuts take the key away from other apps. Change it to a combination such as `Ctrl+PageUp`, or turn it
off, under Dashboard → Alerts & shortcuts.
</details>

<details>
<summary><b>Too many notifications?</b></summary>

Turn individual alert types off, or all of them, under Dashboard → Alerts & shortcuts. Run-out alerts only fire
when a limit will be empty within the hour and stay empty for 30+ minutes before its reset, once per window.
</details>

## Development

A Rust + [Tauri 2](https://tauri.app) app. The UI is plain HTML, CSS and JS with no build step.

| To | Command |
| --- | --- |
| **Browser preview**: widget and dashboard with demo data, no app build | `cargo run -p agentmeter-devserver` |
| **Run the real app** with your own usage | `cargo tauri dev` |
| **Release build**: `AgentMeter.app` + `.dmg` | `cargo tauri build` |
| Tests | `cargo test --workspace` |
| Regenerate README images ([Playwright](https://playwright.dev)) | `npm run screenshots` |

The browser preview (`http://localhost:1420`) reloads as you save files under `ui/`. The dev app rebuilds and restarts when Rust code changes.

### Build from source

You need [Git](https://git-scm.com) and [Rust](https://rustup.rs) (stable). Install the Xcode command line tools too (`xcode-select --install`).

```bash
git clone https://github.com/dmkei/Agent-Meter-Pricing
```

```bash
cd Agent-Meter-Pricing && cargo run --release -p agentmeter
```

For the installer, run `cargo install tauri-cli --version "^2" --locked`, then `cargo tauri build` in the
repository folder.

<details>
<summary><b>Project layout</b></summary>

```
crates/core/       collectors and logic (no OS dependencies, unit-tested)
  usage/           Claude · Codex · Gemini · Grok · MiniMax · Z.AI · Qwen · DeepSeek collectors, forecasts, the usage ledger
  pricing.rs       API prices per model      settings.rs  settings schema, validation, migrations
src-tauri/         windows, multi-monitor, shortcuts, tray gauge, notifications, updates
ui/widget/         the widget window
ui/dashboard/      the dashboard
ui/update/         the "new version" window
ui/shared/         i18n.js (UI text), tokens.css, theme.js, render.js (widget renderer), util.js, logos.js
crates/devserver/  the browser preview server
scripts/           mock-api.js (demo data), preview.js (README images), make-icons.py
docs/screenshots/  README images; demo-gif.js (demo GIF) and strip-duo.js render them from the real widget UI (reproductions, not recordings)
```
</details>

## Notes

- **Costs are estimates** at public API prices. They're not your subscription price or your bill.
- Claude, Codex (OpenAI), Gemini (Google), Grok (xAI), MiniMax, Z.AI (Zhipu) and Qwen (Alibaba Cloud) and DeepSeek names and logos are trademarks of their owners. AgentMeter
  is an independent project, not affiliated with any of them. Logo SVGs come from
  [@lobehub/icons](https://github.com/lobehub/lobe-icons) (MIT); the DeepSeek whale is a simplified mark drawn for AgentMeter.
- Design: base `#2B2B2B`, key color `#F05C1A`. Bars are light gray normally, orange from the first threshold and
  red from the second. Icons accompany the colors, so status never relies on color alone.

<div align="center"><sub><a href="LICENSE">MIT License</a></sub></div>
