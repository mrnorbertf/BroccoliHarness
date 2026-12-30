use anyhow::{Context, Result, ensure};
use indexmap::IndexSet;
use regex::Regex;
use serde_json::Value;
use std::cmp::Ordering;
use std::fs::{self, DirBuilder, Metadata};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const USAGE_FIELDS: &[&str] = &[
    "model",
    "inputTokens",
    "cachedInputTokens",
    "outputTokens",
    "waitMs",
    "elapsedMs",
    "costUsd",
];
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(value) => value.clone(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.as_f64().map(number).unwrap_or_default(),
        Value::Array(values) => values.iter().map(text).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

pub(crate) fn number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else if value.is_infinite() {
        if value.is_sign_positive() {
            "Infinity"
        } else {
            "-Infinity"
        }
        .to_owned()
    } else if !(1e-6..1e21).contains(&value.abs()) {
        let scientific = format!("{value:e}");
        let (digits, exponent) = scientific.split_once('e').expect("scientific number");
        if exponent.starts_with('-') {
            scientific
        } else {
            format!("{digits}e+{exponent}")
        }
    } else {
        value.to_string()
    }
}

fn whitespace(character: char) -> bool {
    (character.is_whitespace() && character != '\u{85}') || character == '\u{feff}'
}

fn plain_text(value: &str) -> String {
    let joined = value
        .split(whitespace)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut result = String::with_capacity(joined.len());
    for character in joined.chars() {
        match character {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '~' | '|' => {
                result.push('\\');
                result.push(character);
            }
            _ => result.push(character),
        }
    }
    result
}

fn plain(value: &Value) -> String {
    plain_text(&text(value))
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::String(value) => !value.is_empty(),
        Value::Number(value) => value.as_f64().is_some_and(|number| number != 0.0),
        _ => true,
    }
}

fn append<const N: usize>(lines: &mut Vec<String>, values: [&str; N]) {
    lines.extend(values.into_iter().map(str::to_owned));
}

pub(crate) fn usage_valid(usage: &Value) -> Result<()> {
    static MODEL: OnceLock<Regex> = OnceLock::new();
    let fields = usage.as_object().context("Invalid usage fields")?;
    ensure!(
        fields
            .keys()
            .all(|key| USAGE_FIELDS.contains(&key.as_str())),
        "Invalid usage fields"
    );
    let model_pattern = MODEL.get_or_init(|| {
        Regex::new(r"(?i-u)^[a-z0-9][a-z0-9._:-]{0,95}$").expect("valid model regex")
    });
    for (key, value) in fields {
        let valid = if key == "model" {
            value.as_str().is_some_and(|value| {
                model_pattern.is_match(value) && !value.to_ascii_lowercase().starts_with("sk-")
            })
        } else {
            value.as_f64().is_some_and(|value| {
                value.is_finite()
                    && value >= 0.0
                    && (!key.ends_with("Tokens")
                        || (value.fract() == 0.0 && value <= MAX_SAFE_INTEGER))
            })
        };
        ensure!(valid, "Invalid usage value");
    }
    if let (Some(cached), Some(input)) = (
        usage["cachedInputTokens"].as_f64(),
        usage["inputTokens"].as_f64(),
    ) {
        ensure!(cached <= input, "Invalid cached usage");
    }
    Ok(())
}

fn usage_row(lines: &mut Vec<String>, label: &str, values: impl IntoIterator<Item = String>) {
    let cells = std::iter::once(label.to_owned())
        .chain(values)
        .map(|value| plain_text(&value))
        .collect::<Vec<_>>();
    lines.push(format!("| {} |", cells.join(" | ")));
}

fn usage_lines(history: &[Value], lines: &mut Vec<String>) -> Result<()> {
    append(lines, ["## Observed client usage", ""]);
    let empty = serde_json::json!({});
    let observations = history
        .iter()
        .filter(|event| {
            truthy(&event["usage"]) || (truthy(&event["eventId"]) && event["action"] != "work")
        })
        .map(|event| {
            (
                &event["eventId"],
                event
                    .get("usage")
                    .filter(|value| !value.is_null())
                    .unwrap_or(&empty),
            )
        })
        .collect::<Vec<_>>();
    if observations.is_empty() {
        append(
            lines,
            [
                "Model, tokens, wait, execution time and cost unavailable.",
                "",
            ],
        );
        return Ok(());
    }
    append(
        lines,
        [
            "| Event | Model | Input | Cached input | Output | Wait (ms) | Execution (ms) | Cost (USD) |",
            "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |",
        ],
    );
    for (label, usage) in &observations {
        usage_valid(usage)?;
        usage_row(
            lines,
            &label.as_str().map(str::to_owned).unwrap_or_else(|| {
                if label.is_null() {
                    "unavailable".into()
                } else {
                    text(label)
                }
            }),
            USAGE_FIELDS.iter().map(|key| {
                usage
                    .get(*key)
                    .map_or_else(|| "unavailable".to_owned(), text)
            }),
        );
    }
    usage_row(
        lines,
        "Observed total",
        USAGE_FIELDS.iter().map(|key| {
            let values = observations
                .iter()
                .filter_map(|(_, usage)| usage.get(*key))
                .collect::<Vec<_>>();
            if values.is_empty() {
                return "unavailable".into();
            }
            let mut total = if *key == "model" {
                values
                    .iter()
                    .filter_map(|value| value.as_str())
                    .collect::<IndexSet<_>>()
                    .into_iter()
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                number(values.iter().filter_map(|value| value.as_f64()).sum())
            };
            if values.len() != observations.len() {
                total.push_str(" (partial)");
            }
            total
        }),
    );
    append(
        lines,
        [
            "",
            "Input includes cached input. Totals cover reported client events only.",
            "",
        ],
    );
    Ok(())
}

fn local_stat(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn folder(root: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && id.len() <= 63
            && id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
        "Invalid task ID"
    );
    let dir = format!(".work/reports/{id}");
    for path in [".work", ".work/reports", dir.as_str()] {
        let full = root.join(path);
        if local_stat(&full)?.is_none() {
            let mut builder = DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&full) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error).with_context(|| format!("Cannot create {path}")),
            }
        }
        ensure!(
            local_stat(&full)?.is_some_and(|metadata| metadata.is_dir()),
            "Expected local directory {path}"
        );
    }
    Ok(root.join(dir))
}

fn run_name(name: &str) -> bool {
    name.strip_prefix("run-").is_some_and(|suffix| {
        !suffix.is_empty()
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    })
}

fn numeric_sort(left: &str, right: &str) -> Ordering {
    let (mut left, mut right) = (left.as_bytes(), right.as_bytes());
    while let (Some(a), Some(b)) = (left.first(), right.first()) {
        if a.is_ascii_digit() && b.is_ascii_digit() {
            let ai = left
                .iter()
                .take_while(|value| value.is_ascii_digit())
                .count();
            let bi = right
                .iter()
                .take_while(|value| value.is_ascii_digit())
                .count();
            let trim_zeros = |part: &[u8]| part.iter().take_while(|byte| **byte == b'0').count();
            let a = &left[trim_zeros(&left[..ai])..ai];
            let b = &right[trim_zeros(&right[..bi])..bi];
            let ordering = a.len().cmp(&b.len()).then_with(|| a.cmp(b));
            if ordering != Ordering::Equal {
                return ordering;
            }
            left = &left[ai..];
            right = &right[bi..];
        } else {
            let ordering = a.cmp(b);
            if ordering != Ordering::Equal {
                return ordering;
            }
            left = &left[1..];
            right = &right[1..];
        }
    }
    left.len().cmp(&right.len())
}

fn screenshot_info(path: &Path, key: &str) -> Result<Value> {
    let notes = path.join(format!("{key}.json"));
    let png = path.join(format!("{key}.png"));
    ensure!(
        local_stat(&notes)?.is_some_and(|value| value.is_file() && value.len() <= 16_384)
            && local_stat(&png)?.is_some_and(|value| value.is_file() && value.len() > 0),
        "Missing capture"
    );
    let meta: Value = serde_json::from_slice(&fs::read(notes)?)?;
    ensure!(
        ["action", "expected", "observed"].iter().all(|field| {
            meta[*field]
                .as_str()
                .is_some_and(|text| !text.trim_matches(whitespace).is_empty())
        }),
        "Missing annotation"
    );
    Ok(meta)
}

fn screens(dir: &Path, name: &Value, lines: &mut Vec<String>) -> Result<()> {
    if !truthy(name) {
        lines.push("No screenshots recorded.".into());
        return Ok(());
    }
    let name = name.as_str().unwrap_or_default();
    if !run_name(name) {
        lines.push("Screenshot folder unavailable.".into());
        return Ok(());
    }
    let path = dir.join(name);
    if !local_stat(&path)?.is_some_and(|meta| meta.is_dir()) {
        lines.push("Screenshot folder unavailable.".into());
        return Ok(());
    }
    let mut keys = fs::read_dir(&path)?
        .map(|entry| Ok(entry?.file_name()))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .filter_map(|file| {
            let file = file.to_str()?.strip_suffix(".json")?;
            (!file.is_empty()
                && file
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
            .then(|| file.to_owned())
        })
        .collect::<Vec<_>>();
    keys.sort_by(|left, right| numeric_sort(left, right));
    if keys.is_empty() {
        lines.push("No screenshots recorded.".into());
    }
    for key in keys {
        if let Ok(meta) = screenshot_info(&path, &key) {
            let action = plain(&meta["action"]);
            append(
                lines,
                [
                    &format!("### {action}"),
                    "",
                    &format!("**Expected** — {}", plain(&meta["expected"])),
                    "",
                    &format!("**Observed** — {}", plain(&meta["observed"])),
                    "",
                    &format!("![{action}]({name}/{key}.png)"),
                    "",
                ],
            );
        } else {
            append(lines, [&format!("Screenshot unavailable for {key}."), ""]);
        }
    }
    Ok(())
}

fn application(check: &Value, lines: &mut Vec<String>) {
    if !truthy(check) {
        append(
            lines,
            [
                "Application startup, recovery and real integrations have no recorded observations for this run.",
                "",
            ],
        );
        return;
    }
    append(
        lines,
        [
            &format!("### Application checks · {}", plain(&check["status"])),
            "",
        ],
    );
    if truthy(&check["reason"]) {
        append(
            lines,
            [&format!("**Blocker** — {}", plain(&check["reason"])), ""],
        );
    }
    if truthy(&check["startup"]) {
        lines.push(format!(
            "- Startup · HTTP {}",
            plain(&check["startup"]["status"])
        ));
    }
    if truthy(&check["smoke"]) {
        lines.push(format!(
            "- Smoke · {} → {}",
            plain(&check["smoke"]["action"]),
            plain(&check["smoke"]["observed"])
        ));
    }
    if truthy(&check["logs"]) {
        lines.push(format!(
            "- Logs · {} · errors {}",
            plain(&check["logs"]["source"]),
            plain(&check["logs"]["errors"])
        ));
    }
    if truthy(&check["recovery"]) {
        lines.push(format!(
            "- Failed recovery jobs · {}",
            plain(&check["recovery"]["failed"])
        ));
        for (key, count) in [("data", "restored"), ("background", "completed")] {
            let row = &check["recovery"][key];
            if truthy(row) {
                let result = if row == "not-applicable" {
                    "Not applicable".to_owned()
                } else {
                    format!(
                        "{} of {} {count}",
                        plain(&row[count]),
                        plain(&row["expected"])
                    )
                };
                lines.push(format!("- Recovery · {key} · {result}"));
            }
        }
    }
    for item in array(&check["integrations"]) {
        let outcome = if item["mode"] == "unverified" {
            "unverified"
        } else if truthy(&item["passed"]) {
            "passed"
        } else {
            "failed"
        };
        let mut line = format!(
            "- {} · {} · {outcome}",
            plain(&item["name"]),
            plain(&item["mode"])
        );
        for field in ["observed", "reason"] {
            if truthy(&item[field]) {
                line.push_str(" · ");
                line.push_str(&plain(&item[field]));
            }
        }
        lines.push(line);
    }
    if array(&check["integrations"]).is_empty() {
        lines.push("- No integration result recorded.".into());
    }
    lines.push(String::new());
}

fn join_values(values: &Value) -> String {
    array(values)
        .iter()
        .map(text)
        .collect::<Vec<_>>()
        .join(", ")
}

fn duration(value: &Value) -> Option<u64> {
    value
        .as_f64()
        .filter(|value| *value >= 0.0 && *value <= MAX_SAFE_INTEGER && value.fract() == 0.0)
        .map(|value| value as u64)
}

fn timing(timing: &Value, lines: &mut Vec<String>) {
    let level = match timing["level"].as_str() {
        Some("full") => "Full CI",
        Some("focused") => "Focused",
        _ => return,
    };
    let (Some(elapsed), Some(reason), Some(steps)) = (
        duration(&timing["durationMs"]),
        timing["reason"].as_str(),
        timing["steps"].as_array(),
    ) else {
        return;
    };
    append(
        lines,
        [
            &format!("**Checks** — {level} · {elapsed} ms"),
            "",
            &plain_text(reason),
            "",
        ],
    );
    if let Some(source) = duration(&timing["sourceDurationMs"]) {
        append(lines, [&format!("Original focused run · {source} ms"), ""]);
    }
    for step in steps {
        let (Some(name), Some(elapsed), Some(status @ ("passed" | "failed" | "reused"))) = (
            step["name"].as_str(),
            duration(&step["durationMs"]),
            step["status"].as_str(),
        ) else {
            continue;
        };
        let mut line = format!("- {} · {status} · {elapsed} ms", plain_text(name));
        if status != "reused" {
            if let Some(cpu) = duration(&step["cpuMs"]) {
                line.push_str(&format!(" · CPU {cpu} ms"));
            }
            for warning in crate::check_runner::overruns(step) {
                line.push_str(&format!(" · Performance warning: {warning}"));
            }
        }
        if status == "reused"
            && let Some(source) = step["sourceEvidence"]
                .as_str()
                .filter(|name| run_name(name))
        {
            line.push_str(" · ");
            line.push_str(&plain_text(source));
        }
        lines.push(line);
    }
    lines.push(String::new());
}

fn verification(
    lines: &mut Vec<String>,
    dir: &Path,
    id: &str,
    event: &Value,
    index: usize,
    historical: bool,
) -> Result<()> {
    let steps = array(&event["verification"]["steps"]);
    let scenarios = array(&event["scenarios"]);
    let failed = event["application"]["status"] == "blocked"
        || steps
            .iter()
            .any(|step| !matches!(step["status"].as_str(), Some("passed" | "reused")))
        || scenarios.iter().any(|row| row["status"] == "missing");
    let outcome = if event["status"] == "blocked" || failed {
        "Blocked"
    } else if event["status"] == "active" && !steps.is_empty() {
        "Passed"
    } else {
        "Unverified"
    };
    append(
        lines,
        [
            "",
            &format!("## Verification {} · {outcome}", index + 1),
            "",
            &plain(&event["at"]),
            "",
            &format!("**Revision** — {}", plain(&event["revision"])),
            "",
            &plain(&event["result"]),
            "",
        ],
    );
    let purpose = if event["action"] == "series" {
        "Series integration"
    } else if event["action"] == "integration" {
        "Integration"
    } else if index != 0 {
        "Verification retry"
    } else {
        "Verification"
    };
    let mut run = format!("**Run** — {purpose}");
    if truthy(&event["sharedFrom"]) {
        run.push_str(" · shared CI from ");
        run.push_str(&plain(&event["sharedFrom"]));
    }
    if historical {
        run.push_str(" · historical");
    }
    append(lines, [&run, ""]);
    let changes = &event["checkChanges"];
    if changes["selected"].is_array() {
        for (key, label) in [
            ("selected", "Selected groups"),
            ("added", "Added to selection"),
            ("removed", "No longer selected separately"),
        ] {
            if !array(&changes[key]).is_empty() {
                lines.push(format!(
                    "**{label}** — {}",
                    plain_text(&join_values(&changes[key]))
                ));
                lines.push(String::new());
            }
        }
        append(
            lines,
            [
                &format!("**Selection reason** — {}", plain(&changes["reason"])),
                "",
            ],
        );
    }
    let failed_checks = &event["failedExpectations"];
    if truthy(failed_checks) {
        append(
            lines,
            [
                &format!(
                    "**Failed checks** — {} · {}",
                    plain_text(&join_values(&failed_checks["failures"])),
                    plain(&failed_checks["detail"])
                ),
                "",
            ],
        );
    }
    let change = &event["expectationChange"];
    if truthy(change) {
        append(
            lines,
            [
                &format!("**Expectation change** — {}", plain(&change["reason"])),
                "",
                &format!(
                    "**Original failure** — {} · {}",
                    plain(&change["original"]["revision"]),
                    plain_text(&join_values(&change["original"]["failures"]))
                ),
                "",
                &format!(
                    "**Independent review** — {} · {}",
                    plain(&change["reviewer"]),
                    plain(&change["review"])
                ),
                "",
            ],
        );
    }
    application(&event["application"], lines);
    if let Some(isolated) = event.get("isolated") {
        let location = if truthy(isolated) {
            "Disposable worktree"
        } else {
            "In place"
        };
        append(lines, [&format!("**Checkout** — {location}"), ""]);
    }
    timing(&event["verification"], lines);
    if !scenarios.is_empty() {
        append(lines, ["### Scenario evidence", ""]);
        for row in scenarios {
            let name = if row["name"].is_null() {
                plain_text(id)
            } else {
                plain(&row["name"])
            };
            let result = match row["status"].as_str() {
                Some("manual") => format!("Manual exception — {}", plain(&row["observation"])),
                Some("missing") => "Missing passing test".to_owned(),
                _ => format!(
                    "{} · {} · {}",
                    plain(&row["status"]),
                    plain(&row["suite"]),
                    plain(&row["test"])
                ),
            };
            lines.push(format!("- **{name}** — {result}"));
            if truthy(&row["observation"]) && row["status"] != "manual" {
                lines.push(format!(
                    "  - Manual observation — {}",
                    plain(&row["observation"])
                ));
            }
        }
        lines.push(String::new());
    }
    if truthy(&event["ds"]) {
        append(
            lines,
            [
                &format!("**Interface checks** — {}", plain(&event["ds"])),
                "",
            ],
        );
    }
    for shot in array(&event["screenshots"]) {
        if let Some(hash) = shot["sha256"].as_str().filter(|hash| {
            hash.len() == 64 && hash.bytes().all(|byte| b"0123456789abcdef".contains(&byte))
        }) {
            let surface = if truthy(&shot["surface"]) {
                format!("{} · {} · ", plain(&shot["surface"]), plain(&shot["state"]))
            } else {
                String::new()
            };
            append(
                lines,
                [
                    &format!(
                        "![Reviewed {surface}{} px](review-{hash}.png)",
                        plain(&shot["width"])
                    ),
                    "",
                ],
            );
        }
    }
    if truthy(&event["screenshots"]) {
        append(lines, ["### Automated captures", ""]);
    }
    screens(dir, &event["evidence"], lines)?;
    Ok(())
}

fn render(state: &Value, dir: &Path, issue: Option<&str>) -> Result<String> {
    static GRAPH: OnceLock<Regex> = OnceLock::new();
    let id = state["change"].as_str().context("Invalid task ID")?;
    let history = state["history"].as_array().context("Invalid checkpoint")?;
    let done = state["status"] == "done";
    let last = history
        .iter()
        .rposition(|event| !matches!(event["action"].as_str(), Some("integration" | "series")));
    let status = if issue.is_some() {
        "blocked".to_owned()
    } else {
        plain(&state["status"])
    };
    let mut lines = Vec::new();
    append(
        &mut lines,
        [
            &format!("# {id}"),
            "",
            &plain(&state["goal"]),
            "",
            &format!(
                "**{status}** · {} · {}",
                plain(&state["route"]),
                plain(&state["stage"])
            ),
            "",
        ],
    );
    if let Some(issue) = issue {
        append(
            &mut lines,
            [
                &format!("**Acceptance invalid** — {}", plain_text(issue)),
                "",
            ],
        );
    } else if done {
        let last = last.context("Missing workflow result")?;
        append(&mut lines, [&plain(&history[last]["result"]), ""]);
    }
    let adaptive = &state["adaptive"];
    let recommended = &adaptive["recommendation"];
    let effective = &adaptive["effective"];
    if truthy(recommended) && truthy(effective) {
        let choices = |plan: &Value| {
            ["route", "mode", "size"]
                .map(|field| plain(&plan[field]))
                .join(" · ")
        };
        append(
            &mut lines,
            [
                "## Adaptive plan",
                "",
                &format!("Recommended — {}", choices(recommended)),
                "",
                &format!("Effective — {}", choices(effective)),
                "",
            ],
        );
        for reason in array(&recommended["reasons"])
            .iter()
            .chain(array(&adaptive["deviations"]))
        {
            lines.push(format!("- {}", plain(reason)));
        }
        lines.push(String::new());
    }
    let plan = &state["verificationPlan"];
    if plan["criteria"].is_array() {
        append(
            &mut lines,
            [
                "## Verification plan",
                "",
                &format!(
                    "**Planned groups** — {}",
                    plain_text(&join_values(&plan["groups"]))
                ),
                "",
                &format!("**Planning reason** — {}", plain(&plan["reason"])),
                "",
            ],
        );
        for row in array(&plan["criteria"]) {
            lines.push(format!("- **Criterion** — {}", plain(&row["criterion"])));
            lines.push(format!("  - Check — {}", plain(&row["check"])));
            lines.push(format!("  - Fixture — {}", plain(&row["fixture"])));
            lines.push(format!(
                "  - Expected evidence — {}",
                plain(&row["evidence"])
            ));
        }
        lines.push(String::new());
    }
    usage_lines(history, &mut lines)?;
    append(&mut lines, ["## Agent and stage results", ""]);
    for (index, event) in history.iter().enumerate() {
        if matches!(
            event["action"].as_str(),
            Some("start" | "work" | "verify" | "integration" | "series")
        ) || (last == Some(index) && done && !truthy(&event["ds"]))
        {
            continue;
        }
        let owner = if truthy(&event["agent"]) {
            format!(" · {} ({})", plain(&event["agent"]), plain(&event["role"]))
        } else {
            String::new()
        };
        lines.push(format!(
            "- **{}**{owner} · {} — {}",
            plain(&event["stage"]),
            plain(&event["action"]),
            plain(&event["result"])
        ));
        if truthy(&event["ds"]) {
            lines.push(format!("  - **Design** — {}", plain(&event["ds"])));
        }
    }
    let mut graphs = history
        .iter()
        .filter_map(|event| event.get("evidenceGraph"))
        .filter(|graph| truthy(graph))
        .peekable();
    if graphs.peek().is_some() {
        append(&mut lines, ["", "## Graphify evidence", ""]);
        let path_pattern = GRAPH
            .get_or_init(|| Regex::new(r"^graph-[a-f0-9]{16}\.json$").expect("valid graph regex"));
        for graph in graphs {
            let file = graph["path"]
                .as_str()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .filter(|name| path_pattern.is_match(name))
                .context("Invalid evidence graph")?;
            lines.push(format!(
                "- [Graphify {}]({file}) · {} nodes · {} links",
                plain(&graph["version"]),
                plain(&graph["nodes"]),
                plain(&graph["links"])
            ));
        }
    }
    let attempts = history
        .iter()
        .filter(|event| {
            matches!(
                event["action"].as_str(),
                Some("verify" | "integration" | "series")
            )
        })
        .collect::<Vec<_>>();
    if attempts.is_empty() {
        append(&mut lines, ["", "No verification recorded."]);
    } else {
        for (index, event) in attempts.iter().enumerate() {
            verification(
                &mut lines,
                dir,
                id,
                event,
                index,
                index + 1 < attempts.len(),
            )?;
        }
        append(
            &mut lines,
            [
                "## Limits",
                "",
                "Manual notes describe what a reviewer reported. A simulated response does not establish a real integration. Only the recorded checks and scenarios were exercised.",
                "",
            ],
        );
    }
    Ok(lines.join("\n") + "\n")
}

pub fn write(state: &Value) -> Result<()> {
    let id = state["change"].as_str().context("Invalid task ID")?;
    let dir = folder(Path::new("."), id)?;
    let issue = if state["status"] == "done" {
        crate::roadmap::completion_issue(state)?
    } else {
        None
    };
    let body = render(state, &dir, issue.as_deref())?;
    let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
    temp.write_all(body.as_bytes())?;
    temp.persist(dir.join("report.md"))?;
    println!("Workflow report .work/reports/{id}/report.md");
    Ok(())
}

pub(crate) fn start_evidence(id: &str) -> Result<PathBuf> {
    let dir = folder(&std::env::current_dir()?, id)?;
    Ok(tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(dir)?
        .keep())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn separates_planned_criteria_from_retry_selections() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let mut state = json!({"change":"demo","status":"active","history":[]});
        let legacy = render(&state, folder.path(), None)?;
        assert!(!legacy.contains("## Verification plan"));
        state["verificationPlan"] = json!({
            "groups":["web","browser"],"reason":"File hints",
            "criteria":[
                {"criterion":"Save","check":"[demo] Save","fixture":"<book>","evidence":"Saved"},
                {"criterion":"Retry","check":"[demo] Retry","fixture":"Offline","evidence":"One record"}
            ]
        });
        state["history"] = json!([
            {"action":"verify","checkChanges":{"selected":["web"],"removed":["browser"],"added":[],"reason":"Reduced diff"}},
            {"action":"verify","checkChanges":{"selected":["full"],"removed":["web","browser"],"added":["full"],"reason":"Forced\n<full>"}}
        ]);
        let report = render(&state, folder.path(), None)?;
        assert!(report.contains("**Planned groups** — web, browser"));
        assert!(report.contains(r"Check — \[demo\] Save"));
        assert!(report.contains("Fixture — &lt;book&gt;"));
        assert!(report.contains("Expected evidence — One record"));
        assert!(report.contains("**No longer selected separately** — browser"));
        assert!(report.contains("**Added to selection** — full"));
        assert!(report.contains("**Selection reason** — Forced &lt;full&gt;"));
        assert!(report.find("Reduced diff") < report.find("Forced &lt;full&gt;"));
        Ok(())
    }

    #[test]
    fn summarizes_client_usage_without_emitting_markup() -> Result<()> {
        let state = json!({"change":"demo", "status":"active", "route":"research", "stage":"compare",
            "goal":"<raw> [link](target) a\n  b",
            "history":[
                {"action":"pass","stage":"discovery","eventId":"a_1","usage":{"model":"model-a","inputTokens":10,"cachedInputTokens":3,"costUsd":0.1}},
                {"action":"pass","stage":"collect","eventId":"a_2","usage":{"model":"model-a","inputTokens":12,"costUsd":0.2}}
            ]
        });
        let folder = tempfile::tempdir()?;
        let body = render(&state, folder.path(), None)?;
        assert!(body.contains("&lt;raw&gt; \\[link\\](target) a b"));
        assert!(body.contains("| Observed total | model-a | 22 | 3 (partial) | unavailable | unavailable | unavailable | 0.30000000000000004 |"));
        assert!(!body.contains("<raw>"));
        Ok(())
    }

    #[test]
    fn validates_usage_before_publishing_and_rejects_unsafe_graph_names() -> Result<()> {
        let mut state =
            json!({"change":"demo","status":"active","history":[{"usage":{"model":"sk-masked"}}]});
        let folder = tempfile::tempdir()?;
        assert_eq!(
            render(&state, folder.path(), None).unwrap_err().to_string(),
            "Invalid usage value"
        );
        state["history"][0] = json!({"action":"pass","evidenceGraph":{"path":"../bad).json"}});
        assert_eq!(
            render(&state, folder.path(), None).unwrap_err().to_string(),
            "Invalid evidence graph"
        );
        assert!(fs::read_dir(folder.path())?.next().is_none());
        Ok(())
    }

    #[test]
    fn sorts_and_validates_automated_captures() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("run-test");
        fs::create_dir(&path)?;
        for key in ["shot-11", "shot-2", "shot-1"] {
            fs::write(
                path.join(format!("{key}.json")),
                serde_json::to_vec(
                    &json!({"action":key,"expected":"Expected","observed":"Observed"}),
                )?,
            )?;
            if key != "shot-1" {
                fs::write(path.join(format!("{key}.png")), b"capture")?;
            }
        }
        let mut lines = vec![];
        screens(folder.path(), &json!("run-test"), &mut lines)?;
        let text = lines.join("\n");
        assert!(text.starts_with("Screenshot unavailable for shot-1."));
        assert!(text.find("### shot-2") < text.find("### shot-11"));
        Ok(())
    }
}

#[cfg(test)]
mod quality_gate_performance {
    use super::*;
    #[test]
    fn preserve_historical_verification_evidence() {
        let mut lines = Vec::new();
        let mut row = serde_json::json!({"name":"Harness tests","status":"passed","durationMs":42});
        let mut source = serde_json::json!({"cpuMs":13,"cpuBudgetMs":10,"elapsedBudgetMs":44});
        crate::check_runner::copy_metrics(&source, &mut row);
        timing(
            &serde_json::json!({"level":"full","reason":"test","durationMs":50,"steps":[row,{"name":"Old","durationMs":12,"status":"passed"}]}),
            &mut lines,
        );
        assert!(
            lines
                .iter()
                .any(|line| line.contains("Harness tests")
                    && line.contains("CPU 13 ms exceeds 10 ms"))
        );
        assert!(lines.iter().any(|line| line == "- Old · passed · 12 ms"));
        for bad in [
            serde_json::json!(-1),
            serde_json::json!(0.5),
            serde_json::json!(1u64 << 53),
        ] {
            source["cpuMs"] = bad;
            let mut clean = serde_json::json!({});
            crate::check_runner::copy_metrics(&source, &mut clean);
            assert!(clean.get("cpuMs").is_none());
        }
    }
}
