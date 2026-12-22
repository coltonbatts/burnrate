use std::env;
use std::process::ExitCode;

use burnrate_lib::agent::{
    collect_headless_snapshot_and_report, filter_report_by_provider, render_markdown_brief,
    run_mcp_stdio_server,
};
use burnrate_lib::storage;

const HELP: &str = "\
burnrate — Local-first AI subscription quota & time-pacing CLI + MCP server

USAGE:
  burnrate status [--json] [--provider <name>]
  burnrate advise [--json] [--provider <name>] [--hours <available_hours_today>]
  burnrate history [--json] [--provider <name>] [--limit <n>]
  burnrate mcp
  burnrate paths [--json]
  burnrate --help | --version

COMMANDS:
  status    Show live remaining quota %, reset countdowns, and active hours left.
            Also refreshes ~/.config/burnrate/snapshot.json and status.md.
  advise    Show prioritized time-wise pacing plan so no usage expires unused.
            Pass --hours <N> to allocate concrete hours across subscriptions today.
  history   Show completed quota cycle ledger (burned % vs expired-unused %).
  mcp       Run a Model Context Protocol (MCP) stdio server for any MCP-capable agent.
  paths     Print local Burnrate file paths (snapshot.json, status.md, config.json).
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if matches!(args[0].as_str(), "-V" | "--version" | "version") {
        println!("burnrate {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let cmd = args[0].as_str();
    let rest = &args[1..];

    let mut as_json = false;
    let mut provider: Option<String> = None;
    let mut hours: Option<f64> = None;
    let mut limit: usize = 25;

    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--json" | "-j" => as_json = true,
            "--provider" | "-p" => {
                if let Some(val) = rest.get(i + 1) {
                    provider = Some(val.clone());
                    i += 1;
                } else {
                    eprintln!("error: --provider requires a value");
                    return ExitCode::FAILURE;
                }
            }
            "--hours" | "-H" => {
                if let Some(val) = rest.get(i + 1) {
                    match val.parse::<f64>() {
                        Ok(h) if h.is_finite() && h > 0.0 => hours = Some(h),
                        _ => {
                            eprintln!("error: --hours must be a positive number");
                            return ExitCode::FAILURE;
                        }
                    }
                    i += 1;
                } else {
                    eprintln!("error: --hours requires a number");
                    return ExitCode::FAILURE;
                }
            }
            "--limit" | "-n" => {
                if let Some(val) = rest.get(i + 1) {
                    match val.parse::<usize>() {
                        Ok(n) if n > 0 => limit = n.clamp(1, 200),
                        _ => {
                            eprintln!("error: --limit must be a positive integer");
                            return ExitCode::FAILURE;
                        }
                    }
                    i += 1;
                } else {
                    eprintln!("error: --limit requires an integer");
                    return ExitCode::FAILURE;
                }
            }
            "-h" | "--help" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("error: unknown argument '{other}'\nRun `burnrate --help` for usage.");
                return ExitCode::FAILURE;
            }
        }
        i += 1;
    }

    match cmd {
        "status" | "advise" | "plan" => {
            let (_, mut report, _) = collect_headless_snapshot_and_report(hours, true);
            if let Some(ref p) = provider {
                report = filter_report_by_provider(report, p);
            }
            if as_json {
                match serde_json::to_string_pretty(&report) {
                    Ok(s) => println!("{s}"),
                    Err(e) => {
                        eprintln!("error serializing report: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            } else {
                print!("{}", render_markdown_brief(&report));
            }
            ExitCode::SUCCESS
        }
        "history" => {
            let (_, report, mut history) = collect_headless_snapshot_and_report(None, false);
            if let Some(ref p) = provider {
                let q = p.to_ascii_lowercase();
                history.retain(|h| {
                    h.provider.to_ascii_lowercase().contains(&q)
                        || h.provider_label.to_ascii_lowercase().contains(&q)
                });
            }
            history.truncate(limit);

            if as_json {
                let payload = serde_json::json!({
                    "summary": report.recent_waste_summary,
                    "cycles": history
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_default()
                );
            } else {
                println!(
                    "# Burnrate Cycle History (last {}d: {:.1}% burned / {:.1}% expired unused across {} cycles)\n",
                    report.recent_waste_summary.lookback_days,
                    report.recent_waste_summary.avg_burned_percent,
                    report.recent_waste_summary.avg_expired_unused_percent,
                    report.recent_waste_summary.total_cycles
                );
                for entry in &history {
                    println!(
                        "- {} · {} · reset {} · {:.1}% burned / {:.1}% expired",
                        entry.provider_label,
                        entry.window_label,
                        entry.resets_at.format("%Y-%m-%d %H:%M UTC"),
                        entry.burned_percent,
                        entry.expired_unused_percent
                    );
                }
            }
            ExitCode::SUCCESS
        }
        "mcp" => match run_mcp_stdio_server() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("MCP server error: {e}");
                ExitCode::FAILURE
            }
        },
        "paths" => {
            let payload = serde_json::json!({
                "configDir": storage::config_dir().display().to_string(),
                "snapshotJson": storage::snapshot_file_path().display().to_string(),
                "statusMarkdown": storage::status_markdown_file_path().display().to_string(),
                "configJson": storage::config_file_path().display().to_string(),
                "historyJson": storage::history_file_path().display().to_string(),
                "modelsJson": storage::custom_models_file_path().display().to_string(),
            });
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_default()
                );
            } else {
                println!("snapshot.json : {}", storage::snapshot_file_path().display());
                println!("status.md     : {}", storage::status_markdown_file_path().display());
                println!("config.json   : {}", storage::config_file_path().display());
                println!("history.json  : {}", storage::history_file_path().display());
                println!("models.json   : {}", storage::custom_models_file_path().display());
            }
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("error: unknown command '{other}'\nRun `burnrate --help` for usage.");
            ExitCode::FAILURE
        }
    }
}
