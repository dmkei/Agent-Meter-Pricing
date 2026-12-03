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
