# Patch notes

<!--
  The in-app "Patch notes" come from this file.
  - Add one user-facing line per change under "## Next version".
  - History from before this fork lives in the original project:
    https://github.com/cheapbutsimilar/Agent-Meter
-->

## Next version

- Added a Models & tasks page: price per 1M tokens for the main models, and your own notes on which model to use for which task
- Added an optional daily or weekly usage recap notification (off by default, set in Alerts)
- The app is now English only
- Removed Windows and Linux support and the Antigravity provider; the app is macOS only
- Added an all-time usage record: daily totals are now kept for good and filled once from every log already on disk. "All time" is a third option of the period switch (widget, dashboard, Overview) and of the Analytics range
- Fixed the dashboard Overview and Agents pages going blank when an agent reported an error
- Costs can now be shown in USD, CAD or both (live USD → CAD rate); the KRW option is gone
- Removed the Korean font choices; the app uses the Mac system font
- Analytics shows the total for the chosen range, and the All range lines up agents with different history lengths by date
- Added a hide button on the widget (next to ⚙); Shift+PageUp brings it back
- Claude limits no longer disappear when the Claude Code login in Keychain expires: the app renews it and saves it back to Keychain
- Added API-equivalent spend by model, and receipts for any day, any month or all time, with sharing on Threads
- Added optional daily and monthly API budgets with alerts, a comparison with the previous period, and subscription savings
- Added widget order, a Refresh and a Quit button on the widget, a Reconnect button when a login expires, and an option to show the app in the Dock
- Codex sessions that report only a total are now counted, without a cost estimate
- Update checks now point at this fork's releases
- Added a Plan capacity card to Overview: estimated tokens per week and month your plan includes, how much of that you used this month, and what it would cost at API prices
- Fixed Codex usage going missing for sessions started in an earlier month and still in use; the missed days are read again once
- Corrected prices for Claude Opus 5.6 (was priced as Opus 5) and added GPT-6.3 Astra; recorded costs are updated
