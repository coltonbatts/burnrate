# Burnrate — Agent Integration Guide

Burnrate is a 100% local AI subscription quota & time-pacing monitor (5-hour rolling sessions and 7-day weekly caps).
Any AI agent can query Burnrate in **three** zero-setup ways — all backed by the same live local engine (works even when the macOS HUD window is closed).

## 1. MCP Server (Recommended for MCP-capable agents)

Point any MCP client (Claude Desktop, Claude Code, Cursor, Codex, Antigravity, Zed, etc.) to:

```json
{
  "mcpServers": {
    "burnrate": {
      "command": "/Users/YOUR_USERNAME/.local/bin/burnrate",
      "args": ["mcp"]
    }
  }
}
```

### Exposed MCP Tools
- `get_quota_status(provider?)` — Live remaining %, exact reset countdowns (`wallHoursLeft`, `activeHoursLeft`, `resetsAtLocal`), urgency scores, credits, and staleness flags.
- `get_time_plan(provider?, available_hours_today?)` — Prioritized time-wise action plan: which subscriptions to use first, recommended minutes/hour, concrete hour allocation for today, whether to start a 5-hour session now, and 5H-to-weekly bottleneck warnings.
- `get_usage_history(provider?, limit?)` — Completed reset cycles (burned % vs expired-unused %).

### Exposed MCP Resources
- `burnrate://status.json` — Versioned (`schemaVersion: 1`) JSON report.
- `burnrate://status.md` — Concise Markdown status & time plan.
- `burnrate://config.json` — User's active working schedule and pacer settings.

## 2. Standalone CLI (For shell-capable agents)

```bash
burnrate status               # Markdown brief (also refreshes snapshot.json)
burnrate status --json        # Full versioned JSON report
burnrate advise --hours 4     # Time-wise plan allocated across 4 available hours today
burnrate advise --provider claude --json
burnrate history --json       # Past cycle waste ledger
```

## 3. Live Local Files (For file-reading agents without shell/MCP)

Updated atomically whenever the Burnrate HUD refreshes or the CLI runs:
- `~/.config/burnrate/snapshot.json` — Versioned JSON (`schemaVersion: 1`)
- `~/.config/burnrate/status.md` — Ready-to-read Markdown summary
- `~/.config/burnrate/config.json` — Active schedule (`activeStartHour`, `activeEndHour`, `includeWeekends`, `monthlyPlanCostUsd`)
- `~/.config/burnrate/history.json` — Completed cycle history

## Answering User Questions Accurately

1. **Always check `dataFreshness.isStale`** (and `dataAgeSeconds`) first. If stale, mention the age and recommend refreshing CodexBar.
2. **Lead with the weekly finish line** (`weekly`), since unused weekly quota expires permanently, while 5-hour sessions (`fiveHour`) act as throughput gates.
3. **Call out bottlenecks & session starts** (`sessionBottleneck`, `startSessionNow`, `fiveHourFillPctPerSession`) so the user doesn't get stranded by the 5-hour speed bump right before weekly reset.
4. **Give concrete time-wise guidance**: cite exact local reset times, remaining active hours, `recommendedMinutesPerHour`, and `allocatedHours` if the user mentions how many hours they have today.
