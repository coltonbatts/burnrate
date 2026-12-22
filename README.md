# Burnrate

**Stop letting paid AI quota quietly expire unused.**

If you're paying for multiple AI subscriptions—Claude, Codex, Gemini/Antigravity, etc.—they all reset on different rolling 5-hour windows and 7-day weekly caps. It's way too easy to forget about one until the night before reset, try to cram, and slam into the 5-hour rate limit while 40% of your weekly allowance evaporates.

Burnrate is a 100% local macOS menu bar HUD, floating widget, CLI, and MCP server that tracks your live reset timers, calibrates to your actual working hours, and tells you what to use next before usage expires.

<p align="center">
  <img src="assets/burnrate-hero.jpg" alt="Burnrate macOS HUD and CLI preview" width="100%" />
</p>

## Why I built this

Most usage monitors just show you a percentage bar. A percentage bar doesn't tell you:

- *Do I have enough 5-hour slots left in my work week to actually finish my weekly cap?*
- *Should I kick off a 5-hour session on Claude right now so the clock starts rolling?*
- *If I have 4 hours to build today, how should I split my time across subscriptions?*

Burnrate treats the **weekly reset as the real finish line** and the **5-hour window as a throughput gate**. It reads your local [CodexBar](https://github.com/steipete/CodexBar) snapshot (read-only), learns your personal burn speed from local history, and turns raw percentages into concrete pacing advice—both in a tiny glass HUD on your screen and directly inside any AI agent you use.

## How it works

<p align="center">
  <img src="assets/burnrate-architecture.jpg" alt="Burnrate local-first architecture" width="100%" />
</p>

Everything runs locally in Rust. No cloud accounts, no API keys, no telemetry, zero outbound network calls.

1. **macOS Floating HUD + Menu Bar** — Compact or expanded translucent HUD, live menu bar countdown for your most urgent window, smart local reset nudges (with snooze/dismiss), and a cycle-by-cycle history ledger of burned vs. expired quota.
2. **Standalone CLI (`burnrate`)** — Works even when the GUI app is closed. Run `burnrate advise --hours 4` to get an instant time-split for your day.
3. **Built-in MCP Server (`burnrate mcp`)** — Point Claude Code, Claude Desktop, Cursor, Codex, Antigravity, or any MCP-capable agent at Burnrate and just ask: *"How much time do I have left on each subscription, and what should I be using right now?"*

## Quick Start

### 1. Run the macOS HUD

Requires Rust (`1.88+`) and Node.js.

```bash
npm install

# Dev mode (floating HUD + menu bar indicator)
npm run tauri dev

# Build a macOS .app bundle
npm run tauri build
```

*(If you haven't accepted the full Xcode license on macOS, prefix with `DEVELOPER_DIR=/Library/Developer/CommandLineTools`.)*

### 2. Install the standalone CLI & MCP server

```bash
cargo build --release --bin burnrate-cli --manifest-path src-tauri/Cargo.toml
mkdir -p ~/.local/bin
cp src-tauri/target/release/burnrate-cli ~/.local/bin/burnrate
```

Try it out:

```bash
burnrate status                # Live Markdown summary (also refreshes snapshot.json)
burnrate advise --hours 4      # Allocate 4 working hours across your subscriptions today
burnrate advise --json         # Versioned JSON (schemaVersion: 1) for scripts & agents
burnrate history               # Burned % vs. expired-unused % over past cycles
```

### 3. Point any AI agent at Burnrate (MCP)

Add this to your MCP config (Claude Desktop, Claude Code, Cursor, Codex, Antigravity, etc.):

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

Exposed MCP tools:
- `get_quota_status` — Live remaining %, local reset times, active hours left, urgency scores, and staleness checks.
- `get_time_plan` — Prioritized time-wise plan (supports `available_hours_today` and `provider` filters), plus 5H bottleneck and `startSessionNow` warnings.
- `get_usage_history` — Completed reset cycles so an agent can spot which subscriptions you routinely underuse.

If an agent doesn't support MCP or shell execution, point it straight at `~/.config/burnrate/snapshot.json` or `~/.config/burnrate/status.md`—both are updated atomically on every refresh. See [AGENTS.md](AGENTS.md) for the full agent integration spec.

## Data Sources & Privacy

- **CodexBar (Automatic, Read-Only):** Watches CodexBar's local macOS widget snapshot and `~/Library/Application Support/com.steipete.codexbar/history/*.json`.
- **Manual / Custom JSON:** Don't use CodexBar? Edit `~/.config/burnrate/models.json` right inside the `03 ADAPTER` tab, or toggle `MOCK` mode to test offline.
- **State Directory:** Everything Burnrate writes lives cleanly in `~/.config/burnrate/` (`config.json`, `history.json`, `nudges.json`, `last_seen.json`, `snapshot.json`, `status.md`).

## Tests

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

## License

MIT
