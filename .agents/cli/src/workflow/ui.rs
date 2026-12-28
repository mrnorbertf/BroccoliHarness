use super::{V, has, json, list, stages::ui_baseline};
use anyhow::{Context, Result, anyhow, ensure};
use chrono::DateTime;
use flate2::{Crc, read::ZlibDecoder};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{self, Read},
    path::Path,
    time::UNIX_EPOCH,
};

const DECISIONS: &[&str] = &["direction", "rationale", "journey", "mechanism"];
const AUDITS: &[&str] = &["webAudit", "accessibilityAudit", "mechanismResult"];
const CHOICES: &[&str] = &["guide", "tokens", "component", "accessibility"];
const OBSERVATIONS: &[&str] = &[
    "narrow",
    "wide",
    "readability",
    "contrast",
    "grid",
    "focus",
    "action",
    "expected",
    "actual",
    "keyboard",
    "recovery",
    "motion",
];

pub(super) fn instructions(stage: &str) -> String {
    let fields = if stage == "verify" {
        format!(
            "{}, reviewed. Include reviewer and verdict=pass at root.",
            OBSERVATIONS
                .iter()
                .chain(AUDITS)
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        )
    } else {
        format!(
            "{}, states, persistence. For native scope include nativePlan and platform (native or web) per surface.",
            CHOICES
                .iter()
                .chain(DECISIONS)
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!("Use --ds JSON with surfaces[]. Each surface needs id, {fields} See docs/ui-review.md.")
}

fn slug(s: &str) -> bool {
    let mut bytes = s.bytes();
    s.len() <= 63
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn text(value: &V) -> &str {
    value.as_str().unwrap_or_default()
}

fn trim(s: &str) -> &str {
    s.trim_matches(|ch: char| (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}')
}

fn valid_text(value: &V) -> bool {
    let value = trim(text(value));
    value.encode_utf16().count() >= 3
        && !matches!(
            value.to_ascii_lowercase().as_str(),
            "pass"
                | "passed"
                | "done"
                | "n/a"
                | "none"
                | "todo"
                | "skipped"
                | "not tested"
                | "unknown"
        )
}

fn valid_digest(value: &V) -> bool {
    let value = text(value);
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn truthy(value: &V) -> bool {
    match value {
        V::Null => false,
        V::Bool(value) => *value,
        V::String(value) => !value.is_empty(),
        V::Number(value) => value.as_f64().is_some_and(|value| value != 0.0),
        _ => true,
    }
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn value_digest(value: &V) -> Result<String> {
    Ok(sha(&serde_json::to_vec(value)?))
}

fn validate_record(stage: &str, raw: &str, scope: &[V]) -> Result<Vec<V>> {
    let verify = stage == "verify";
    let invalid = instructions(stage);
    let mut data: V = serde_json::from_str(raw).map_err(|_| anyhow!("{invalid}"))?;
    let surfaces = data["surfaces"].as_array();
    let native = scope.iter().any(|scope| scope == "native");
    if !verify && native {
        ensure!(
            surfaces
                .is_some_and(|items| items.iter().any(|surface| surface["platform"] == "native")),
            "Missing native surface and nativePlan"
        );
    }
    let surfaces = surfaces
        .filter(|items| {
            !items.is_empty()
                && items
                    .iter()
                    .map(|surface| surface["id"].as_str())
                    .collect::<HashSet<_>>()
                    .len()
                    == items.len()
        })
        .context(invalid.clone())?;
    if verify {
        ensure!(
            data["verdict"] == "pass" && valid_text(&data["reviewer"]),
            "Visual and functional review must pass with a named reviewer"
        );
    }
    let fields = if verify { OBSERVATIONS } else { CHOICES };
    for surface in surfaces {
        let id = text(&surface["id"]);
        ensure!(slug(id), "Invalid surface id");
        for field in fields {
            ensure!(
                valid_text(&surface[*field]),
                "Missing {id} observation {field}. {invalid}"
            );
        }
        if !verify {
            ensure!(
                surface.get("platform").is_none()
                    || matches!(surface["platform"].as_str(), Some("web" | "native")),
                "Unknown UI platform"
            );
            if surface["platform"] == "native" {
                ensure!(
                    native
                        && valid_text(&surface["nativePlan"])
                        && trim(text(&surface["nativePlan"])).encode_utf16().count() >= 12,
                    "Use native scope and provide a device-specific nativePlan"
                );
            }
        }
        let mut seen: HashSet<_> = fields
            .iter()
            .map(|field| trim(text(&surface[*field])).to_lowercase())
            .collect();
        let distinct = seen.len();
        for method in if verify { AUDITS } else { DECISIONS } {
            let value = &surface[*method];
            let content = trim(text(value));
            ensure!(
                valid_text(value)
                    && content.encode_utf16().count() >= 12
                    && seen.insert(content.to_lowercase()),
                "Missing or repeated {id} skill evidence: {method}. {invalid}"
            );
        }
        ensure!(
            distinct >= fields.len() - 1,
            "Record specific observations for each UI field"
        );
        if verify {
            ensure!(
                trim(text(&surface["narrow"])) != trim(text(&surface["wide"]))
                    && trim(text(&surface["action"])) != trim(text(&surface["actual"]))
                    && valid_digest(&surface["reviewed"]),
                "Record distinct findings and the reviewed capture digest"
            );
        } else {
            let states = list(&surface["states"]);
            let mut seen = HashSet::new();
            ensure!(
                states.first().is_some_and(|state| state == "initial")
                    && states.iter().any(|state| state == "failure")
                    && states.last().is_some_and(|state| state == "success")
                    && states
                        .iter()
                        .map(text)
                        .all(|state| slug(state) && state != "reopened" && seen.insert(state))
                    && (surface["persistence"] == true || valid_text(&surface["persistence"])),
                "List initial, failure, success and indicate persistence=true or explain why reopening is inapplicable"
            );
        }
    }
    Ok(std::mem::take(data["surfaces"].as_array_mut().unwrap()))
}

fn design_for(state: &V) -> Result<Vec<V>> {
    let design = list(&state["history"])
        .iter()
        .rfind(|event| event["action"] == "pass" && event["stage"] == "design");
    validate_record(
        "design",
        design.map_or_else(|| "", |event| text(&event["ds"])),
        list(&state["scope"]),
    )
}

fn metadata(cwd: &Path, relative: &str, limit: u64) -> Result<Option<fs::Metadata>> {
    let file = cwd.join(relative);
    match fs::symlink_metadata(&file) {
        Ok(metadata)
            if metadata.is_file() && metadata.len() <= limit && file.canonicalize()? == file =>
        {
            Ok(Some(metadata))
        }
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn fresh(stat: &fs::Metadata, since: i64) -> bool {
    stat.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .is_some_and(|elapsed| elapsed.as_nanos().div_ceil(1_000_000) as i128 >= i128::from(since))
}

fn uint(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
}

fn screenshot(cwd: &Path, file: &str, narrow: bool, since: i64) -> Result<V> {
    let stat = metadata(cwd, file, 16 * 1024 * 1024)?
        .with_context(|| format!("Missing or unsafe UI screenshot {file}"))?;
    ensure!(fresh(&stat, since), "Recapture stale UI screenshot {file}");
    let bytes = fs::read(cwd.join(file))?;
    let invalid = format!("Invalid browser PNG {file}");
    let magic = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR";
    ensure!(
        (57..=16 * 1024 * 1024).contains(&bytes.len()) && bytes.starts_with(magic),
        "{invalid}"
    );
    let width = uint(&bytes, 16);
    let height = uint(&bytes, 20);
    ensure!(
        (if narrow {
            (280..=768).contains(&width)
        } else {
            width >= 1024
        }) && height >= 240,
        "Wrong viewport for {file}"
    );
    ensure!(
        bytes[24] == 8 && matches!(bytes[25], 2 | 6) && bytes[28] == 0,
        "{invalid}"
    );
    let channels = if bytes[25] == 2 { 3 } else { 4 };
    let stride = u64::from(width) * channels as u64 + 1;
    let size = stride
        .checked_mul(u64::from(height))
        .filter(|size| *size <= 64 * 1024 * 1024)
        .context(invalid.clone())?;
    let mut idat = Vec::new();
    let mut index = 8;
    let mut end = false;
    while index + 12 <= bytes.len() {
        let len = uint(&bytes, index) as usize;
        let next = index
            .checked_add(12)
            .and_then(|index| index.checked_add(len))
            .filter(|next| *next <= bytes.len())
            .context(invalid.clone())?;
        let mut crc = Crc::new();
        crc.update(&bytes[index + 4..next - 4]);
        ensure!(crc.sum() == uint(&bytes, next - 4), "{invalid}");
        match &bytes[index + 4..index + 8] {
            b"IDAT" => idat.extend(&bytes[index + 8..next - 4]),
            b"IEND" => {
                end = next == bytes.len();
                break;
            }
            _ => {}
        }
        index = next;
    }
    ensure!(end && !idat.is_empty(), "{invalid}");
    let mut rows = Vec::new();
    ZlibDecoder::new(idat.as_slice())
        .take(size + 1)
        .read_to_end(&mut rows)
        .with_context(|| invalid.clone())?;
    ensure!(rows.len() as u64 == size, "{invalid}");

    let stride = stride as usize;
    let mut varied = false;
    for row in (0..rows.len()).step_by(stride) {
        let filter = rows[row];
        ensure!(filter <= 4, "{invalid}");
        for x in 1..stride {
            let index = row + x;
            let a = if x > channels {
                rows[index - channels]
            } else {
                0
            };
            let b = if row > 0 { rows[index - stride] } else { 0 };
            let c = if row > 0 && x > channels {
                rows[index - stride - channels]
            } else {
                0
            };
            let prediction = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => {
                    let (a_i, b_i, c_i) = (i16::from(a), i16::from(b), i16::from(c));
                    let pa = (b_i - c_i).abs();
                    let pb = (a_i - c_i).abs();
                    let pc = (a_i + b_i - 2 * c_i).abs();
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => unreachable!(),
            };
            rows[index] = rows[index].wrapping_add(prediction);
            if x > channels && rows[index] != a {
                varied = true;
            }
        }
    }
    ensure!(varied, "Blank UI screenshot {file}");
    Ok(json!({"file":file,"width":width,"height":height,"sha256":sha(&bytes)}))
}

fn screenshots(cwd: &Path, state: &V, raw: &str) -> Result<Vec<V>> {
    let cwd = cwd.canonicalize()?;
    let history = list(&state["history"]);
    let since = history
        .iter()
        .rfind(|event| {
            matches!(
                event["action"].as_str(),
                Some("pass" | "resume" | "back" | "replan")
            )
        })
        .or_else(|| history.first())
        .and_then(|event| event["at"].as_str())
        .and_then(|at| DateTime::parse_from_rfc3339(at).ok())
        .map(|time| time.timestamp_millis());
    let designs = design_for(state)?;
    ensure!(
        !designs
            .iter()
            .any(|surface| surface["platform"] == "native"),
        "Native acceptance requires a device or simulator. Browser evidence cannot approve native UI"
    );
    let reviews = validate_record("verify", raw, &[])?;
    ensure!(
        reviews.len() == designs.len(),
        "Review every approved surface"
    );
    let change = text(&state["change"]);
    ensure!(slug(change), "Invalid task ID");
    let directory = format!(".work/ui-review/{change}/");
    let mut shots = Vec::new();
    for design in designs {
        let id = text(&design["id"]);
        let review = reviews
            .iter()
            .find(|review| review["id"] == id)
            .with_context(|| format!("Missing review for {id}"))?;
        let capture = format!("{directory}{id}.json");
        let stat = metadata(&cwd, &capture, 1024 * 1024)?;
        let since = since
            .filter(|since| stat.is_some_and(|stat| fresh(&stat, *since)))
            .with_context(|| format!("Missing or stale UI browser capture {capture}"))?;
        let record: V = serde_json::from_slice(&fs::read(cwd.join(&capture))?)?;
        ensure!(
            record["revision"] == state["revision"]
                && record["change"] == change
                && record["design"] == value_digest(&design)?,
            "UI browser capture has a different revision or design"
        );
        ensure!(
            valid_text(&record["browser"])
                && valid_text(&record["url"])
                && record["path"].is_string(),
            "Missing browser or application context for {id}"
        );
        ensure!(
            review["reviewed"] == value_digest(&record)?,
            "Confirm reviewed digest for {id}"
        );

        let mut expected: Vec<_> = list(&design["states"]).iter().map(text).collect();
        if design["persistence"] == true {
            expected.push("reopened");
        }
        for width in ["narrow", "wide"] {
            let journey = list(&record[width]);
            ensure!(
                journey.len() == expected.len(),
                "Incomplete UI journey on {id}"
            );
            let mut keyboard = false;
            let mut images = HashSet::new();
            for (index, (step, name)) in journey.iter().zip(expected.iter().copied()).enumerate() {
                ensure!(
                    step["state"] == name
                        && step["actual"] == step["expected"]
                        && !trim(text(&step["actual"])).is_empty()
                        && step["steps"].is_array()
                        && !trim(text(&step["selector"])).is_empty()
                        && step["overflow"] == false,
                    "Unobserved or failed UI outcome {id}/{name}"
                );
                let actions = list(&step["steps"]);
                if name == "reopened" {
                    ensure!(
                        actions
                            .first()
                            .is_some_and(|action| truthy(&action["reload"]))
                            && step["actual"] == journey[index - 1]["actual"],
                        "Reopening lost the outcome"
                    );
                }
                if matches!(name, "failure" | "success") {
                    ensure!(
                        actions.iter().any(|action| truthy(&action["press"])
                            || truthy(&action["click"])
                            || action.get("fill").is_some()),
                        "Missing action or retry {id}"
                    );
                }
                if actions.iter().any(|action| truthy(&action["press"]))
                    && truthy(&step["focused"])
                    && valid_text(&step["focusSnapshot"])
                {
                    keyboard = true;
                }
                let file = format!("{directory}{id}-{name}-{width}.png");
                let mut shot = screenshot(&cwd, &file, width == "narrow", since)?;
                ensure!(
                    shot["sha256"] == step["sha256"],
                    "Browser image changed {file}"
                );
                images.insert(text(&shot["sha256"]).to_owned());
                shot["surface"] = json!(id);
                shot["state"] = json!(name);
                shots.push(shot);
            }
            let failure = journey.iter().find(|step| step["state"] == "failure");
            let last = journey.last();
            ensure!(
                keyboard
                    && images.len() >= 3
                    && failure
                        .zip(last)
                        .is_some_and(|(failure, last)| failure["actual"] != last["actual"]),
                "Missing keyboard interaction or visible state changes on {id}"
            );
        }
    }
    Ok(shots)
}

pub(super) fn archive(root: &Path, id: &str, cwd: &Path, actor: &V) -> Result<()> {
    use std::io::Write;
    let dir = crate::report::folder(root, id)?;
    let cwd = cwd.canonicalize()?;
    for shot in list(&actor["screenshots"]) {
        let source = text(&shot["file"]);
        ensure!(
            metadata(&cwd, source, 16 * 1024 * 1024)?.is_some(),
            "Unsafe UI screenshot"
        );
        let bytes = fs::read(cwd.join(source))?;
        let digest = sha(&bytes);
        ensure!(
            shot["sha256"] == digest,
            "UI screenshot changed during review"
        );
        let file = dir.join(format!("review-{digest}.png"));
        match fs::symlink_metadata(&file) {
            Ok(stat) => ensure!(
                stat.is_file() && stat.len() == bytes.len() as u64 && fs::read(&file)? == bytes,
                "Invalid reviewed screenshot archive"
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
                temp.write_all(&bytes)?;
                temp.persist_noclobber(file)?;
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub(super) fn apply(
    state: &mut V,
    args: &mut Vec<String>,
    actor: &mut V,
    sha: &str,
    cwd: &Path,
) -> Result<()> {
    let stage = text(&state["stage"]).to_owned();
    let decision = matches!(stage.as_str(), "design" | "verify" | "findings");
    let supplied = decision && args.get(1).is_some_and(|flag| flag == "--ds");
    let changed = truthy(&state["uiBaseline"])
        && !has(&state["scope"], "ui")
        && state["uiBaseline"] != ui_baseline(cwd)?;
    if supplied || changed {
        let mut scope = list(&state["scope"]).to_vec();
        if !scope.iter().any(|scope| scope == "ui") {
            scope.push(json!("ui"));
        }
        state["scope"] = json!(scope);
    }
    if !has(&state["scope"], "ui") {
        return Ok(());
    }

    if matches!(stage.as_str(), "implement" | "verify") {
        let id = text(&state["change"]);
        let design = list(&state["history"])
            .iter()
            .rfind(|event| event["action"] == "pass" && event["stage"] == "design");
        ensure!(
            design.is_some_and(|event| truthy(&event["ds"])),
            "UI changed. Revisit design using pnpm workflow back {id} design \"review interface\" and run pass with --ds"
        );
        design_for(state).map_err(|_| {
            anyhow!(
                "Revisit design with workflow back {id} design. {}",
                instructions("design")
            )
        })?;
    }
    if decision {
        ensure!(supplied && args.len() == 3, "{}", instructions(&stage));
        let raw = trim(&args[2]);
        validate_record(&stage, raw, list(&state["scope"]))?;
        if stage == "verify" {
            ensure!(
                state["revision"] == sha,
                "Candidate changed. Return to implement, then capture fresh UI evidence"
            );
            actor["screenshots"] = json!(screenshots(cwd, state, raw)?);
        }
        actor["ds"] = json!(raw);
        args.truncate(1);
    } else if stage == "deliver" {
        let verified = list(&state["history"])
            .iter()
            .rfind(|event| event["action"] == "verify")
            .filter(|event| truthy(&event["screenshots"]))
            .context("UI review missing or changed. Return to verify using back")?;
        ensure!(
            serde_json::to_vec(&verified["screenshots"])?
                == serde_json::to_vec(&screenshots(cwd, state, text(&verified["ds"]))?)?,
            "UI review missing or changed. Return to verify using back"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;
    use tempfile::tempdir;

    fn chunk(bytes: &mut Vec<u8>, key: &[u8; 4], contents: &[u8]) {
        bytes.extend((contents.len() as u32).to_be_bytes());
        bytes.extend(key);
        bytes.extend(contents);
        let mut crc = Crc::new();
        crc.update(key);
        crc.update(contents);
        bytes.extend(crc.sum().to_be_bytes());
    }

    fn png(width: u32, height: u32, accent: u8) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        let header = [
            width.to_be_bytes().as_slice(),
            height.to_be_bytes().as_slice(),
            &[8, 2, 0, 0, 0],
        ]
        .concat();
        chunk(&mut bytes, b"IHDR", &header);
        let mut raw = vec![0; (width as usize * 3 + 1) * height as usize];
        if accent > 0 {
            raw[4] = accent;
        }
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&raw).unwrap();
        chunk(&mut bytes, b"IDAT", &encoder.finish().unwrap());
        chunk(&mut bytes, b"IEND", &[]);
        bytes
    }

    fn design() -> V {
        let mut surface = json!({"id":"sample","states":["initial", "failure", "success"],
            "persistence":"No saved state is shown after reopening"});
        for field in CHOICES.iter().chain(DECISIONS) {
            surface[*field] = json!(format!("The chosen behavior for {field}"));
        }
        surface
    }

    #[test]
    fn rejects_repeated_design_decisions_and_missing_native_plan() {
        let sample = design();
        let raw = json!({"surfaces":[sample]}).to_string();
        assert!(validate_record("design", &raw, &[]).is_ok());
        assert_eq!(
            validate_record("design", &raw, &[json!("native")])
                .unwrap_err()
                .to_string(),
            "Missing native surface and nativePlan"
        );
        let mut bad = sample;
        bad["rationale"] = bad["direction"].clone();
        let raw = json!({"surfaces":[bad]}).to_string();
        assert!(
            validate_record("design", &raw, &[])
                .unwrap_err()
                .to_string()
                .contains("Missing or repeated sample skill evidence: rationale")
        );
    }

    #[test]
    fn validates_browser_outcomes_and_rejects_changed_pixels() {
        let directory = tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let proof = root.join(".work/ui-review/task");
        fs::create_dir_all(&proof).unwrap();
        let approved = design();
        let mut record = json!({"change":"task","revision":"rev","design":value_digest(&approved).unwrap(),
            "browser":"Chromium","url":"http://localhost/","path":"/"});
        let states = [
            ("initial", "The empty form is visible"),
            ("failure", "The error appears"),
            ("success", "The item was saved"),
        ];
        for (width, pixels) in [("narrow", 320), ("wide", 1024)] {
            let mut journey = Vec::new();
            for (index, (state, outcome)) in states.iter().enumerate() {
                let image = png(pixels, 240, index as u8 + 1);
                fs::write(proof.join(format!("sample-{state}-{width}.png")), &image).unwrap();
                journey.push(
                    json!({"state":state,"actual":outcome,"expected":outcome,"selector":"#result",
                    "focused":true,"focusSnapshot":"The focus ring is visible","overflow":false,
                    "steps":[{"press":"Enter"}],"sha256":sha(&image)}),
                );
            }
            record[width] = json!(journey);
        }
        fs::write(proof.join("sample.json"), record.to_string()).unwrap();
        let mut review = json!({"id":"sample","reviewed":value_digest(&record).unwrap()});
        for field in OBSERVATIONS.iter().chain(AUDITS) {
            review[*field] = json!(format!("An explicit observation about {field}"));
        }
        let ds =
            json!({"surfaces":[review],"reviewer":"Named Reviewer","verdict":"pass"}).to_string();
        let mut state = json!({"change":"task","revision":"rev","stage":"verify","scope":["ui"],"history":[{
            "action":"pass","stage":"design","at":"2000-01-01T00:00:00.000Z","ds":json!({"surfaces":[approved]}).to_string()
        }]});
        let mut args = vec!["Evidence".into(), "--ds".into(), ds.clone()];
        let mut actor = json!({"action":"verify"});
        apply(&mut state, &mut args, &mut actor, "rev", &root).unwrap();
        assert_eq!(args, ["Evidence"]);
        assert_eq!(list(&actor["screenshots"]).len(), 6);
        archive(&root, "task", &root, &actor).unwrap();
        archive(&root, "task", &root, &actor).unwrap();
        let name = format!("review-{}.png", text(&actor["screenshots"][0]["sha256"]));
        fs::write(root.join(".work/reports/task").join(name), "changed").unwrap();
        assert!(archive(&root, "task", &root, &actor).is_err());
        state["history"].as_array_mut().unwrap().push(actor);
        state["stage"] = json!("deliver");
        apply(&mut state, &mut args, &mut json!({}), "rev", &root).unwrap();
        fs::write(proof.join("sample-success-wide.png"), png(1024, 240, 17)).unwrap();
        assert!(
            apply(&mut state, &mut args, &mut json!({}), "rev", &root)
                .unwrap_err()
                .to_string()
                .contains("Browser image changed")
        );
    }

    #[test]
    fn rejects_blank_or_corrupt_png_and_wrong_viewport() {
        let directory = tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let file = root.join("image.png");
        fs::write(&file, png(320, 240, 0)).unwrap();
        assert_eq!(
            screenshot(&root, "image.png", true, 0)
                .unwrap_err()
                .to_string(),
            "Blank UI screenshot image.png"
        );
        fs::write(&file, png(320, 240, 1)).unwrap();
        assert_eq!(
            screenshot(&root, "image.png", false, 0)
                .unwrap_err()
                .to_string(),
            "Wrong viewport for image.png"
        );
        let mut invalid = png(320, 240, 1);
        invalid[45] ^= 1;
        fs::write(file, invalid).unwrap();
        assert_eq!(
            screenshot(&root, "image.png", true, 0)
                .unwrap_err()
                .to_string(),
            "Invalid browser PNG image.png"
        );
    }
}
