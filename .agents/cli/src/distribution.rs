use crate::generator;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, write::GzEncoder};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

fn put(root: &Path, path: &str, data: impl AsRef<[u8]>) -> Result<()> {
    ensure!(
        path.split('/')
            .all(|s| !matches!(s, "" | "." | ".." | ".git")
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.@-".contains(&b))),
        "Invalid distribution path: {path}"
    );
    let dest = root.join(path);
    fs::create_dir_all(dest.parent().context("Invalid path")?)?;
    fs::File::create_new(dest)?.write_all(data.as_ref())?;
    Ok(())
}
fn trusted(root: &Path, path: &str) -> Result<Vec<u8>> {
    let file = root.join(path);
    ensure!(
        file.canonicalize()? == file && file.symlink_metadata()?.is_file(),
        "Expected a regular distribution file: {path}"
    );
    Ok(fs::read(file)?)
}
fn package(root: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        !name.contains("..") && !Path::new(name).is_absolute(),
        "Invalid package name"
    );
    for parent in root.ancestors() {
        let path = parent.join("node_modules").join(name);
        if path.join("package.json").is_file() {
            return Ok(path.canonicalize()?);
        }
    }
    anyhow::bail!("Could not locate {name}. Run pnpm install --frozen-lockfile in BroccoliHarness.")
}
fn notices(
    caller: &Path,
    name: &str,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<String>,
) -> Result<()> {
    let dir = package(caller, name)?;
    if !seen.insert(dir.clone()) {
        return Ok(());
    }
    let pkg: Value = serde_json::from_slice(&fs::read(dir.join("package.json"))?)?;
    let mut entries = fs::read_dir(&dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    let license = entries
        .into_iter()
        .find(|e| {
            matches!(
                e.file_name()
                    .to_string_lossy()
                    .to_lowercase()
                    .split('.')
                    .next(),
                Some("license" | "licence")
            )
        })
        .with_context(|| format!("Missing dashboard dependency license: {name}"))?;
    out.push(format!(
        "{name} {}\n\n{}",
        pkg["version"].as_str().context("Invalid package version")?,
        fs::read_to_string(license.path())?.trim()
    ));
    if let Some(deps) = pkg["dependencies"].as_object() {
        let mut names = deps.keys().collect::<Vec<_>>();
        names.sort();
        for key in names {
            notices(&dir, key, seen, out)?
        }
    }
    Ok(())
}
fn visit(dir: &Path, prefix: &str, f: &mut impl FnMut(&str, &Path) -> Result<()>) -> Result<()> {
    let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            visit(&entry.path(), &(name + "/"), f)?
        } else if entry.file_type()?.is_file() {
            f(&name, &entry.path())?
        }
    }
    Ok(())
}
static BUNDLE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
pub fn bundled() -> Option<&'static Path> {
    BUNDLE.get().map(PathBuf::as_path)
}
pub fn installed() -> Result<Option<PathBuf>> {
    let exe = std::env::current_exe()?;
    if exe.file_name().and_then(|v| v.to_str()) != Some("broccoli-native") {
        return Ok(None);
    }
    let dir = exe
        .parent()
        .and_then(Path::parent)
        .context("Missing package directory")?;
    ensure!(
        dir.join("payload.json.gz").is_file(),
        "Missing native package payload"
    );
    Ok(Some(dir.to_owned()))
}
fn unpack(root: &Path) -> Result<TempDir> {
    let tmp = tempfile::tempdir()?;
    let input = flate2::read::GzDecoder::new(fs::File::open(root.join("payload.json.gz"))?);
    let entries: Vec<(String, String)> = serde_json::from_reader(input)?;
    for (name, bytes) in entries {
        put(tmp.path(), &name, STANDARD.decode(bytes)?)?
    }
    Ok(tmp)
}
pub fn prepare() -> Result<Option<TempDir>> {
    let Some(dir) = installed()? else {
        return Ok(None);
    };
    let temp = unpack(&dir)?;
    BUNDLE
        .set(temp.path().canonicalize()?)
        .map_err(|_| anyhow::anyhow!("Duplicate package initialization"))?;
    Ok(Some(temp))
}
pub enum Source {
    Bundle(&'static Path),
    Local(TempDir),
}
impl Source {
    pub fn path(&self) -> &Path {
        match self {
            Self::Bundle(path) => path,
            Self::Local(dir) => dir.path(),
        }
    }
}
pub fn source() -> Result<Source> {
    if let Some(path) = bundled() {
        return Ok(Source::Bundle(path));
    }
    let root = generator::root()?;
    let dir = tempfile::tempdir()?;
    let dest = dir.path();
    let paths = fs::read_to_string(root.join("templates/files.txt"))?;
    put(dest, "templates/files.txt", &paths)?;
    for name in paths.lines() {
        let shared = name.starts_with(".agents/")
            || name.starts_with(".codex/")
            || name.starts_with("docs/") && name != "docs/project-profile.md";
        let path = if shared {
            name.to_owned()
        } else {
            format!("templates/product/{name}")
        };
        put(dest, &path, trusted(root, &path)?)?;
    }
    for name in [
        "broccoli.mjs",
        "components.mjs",
        "starter.mjs",
        "upgrade.mjs",
        "managed-0.6.0.json",
        "design.mjs",
        "design-suggestions.mjs",
        "download-design.mjs",
    ] {
        let path = format!("scripts/{name}");
        put(dest, &path, trusted(root, &path)?)?;
    }
    put(
        dest,
        "package.json",
        json!({"type":"module","version":generator::version()?}).to_string(),
    )?;
    for name in ["yaml", "smol-toml"] {
        let dep = package(root, name)?;
        let prefix = format!(".agents/runtime/{name}");
        for file in ["package.json", "LICENSE"] {
            put(dest, &format!("{prefix}/{file}"), fs::read(dep.join(file))?)?
        }
        visit(&dep.join("dist"), "", &mut |file, path| {
            if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("js" | "mjs" | "cjs")
            ) {
                put(dest, &format!("{prefix}/dist/{file}"), fs::read(path)?)?
            }
            Ok(())
        })?;
        put(
            dest,
            &format!("{prefix}.mjs"),
            format!("export {{ parse, stringify }} from \"./{name}/dist/index.js\";\n"),
        )?;
    }
    let assets = dest.join(".agents/dashboard/dist");
    let status = Command::new(root.join("node_modules/.bin/vite"))
        .current_dir(root)
        .args([
            "build",
            ".agents/dashboard/src",
            "--logLevel",
            "warn",
            "--outDir",
        ])
        .arg(&assets)
        .status()?;
    ensure!(status.success(), "Dashboard build failed");
    let mut seen = HashSet::new();
    let mut texts = vec![];
    for name in ["@base-ui/react", "react", "react-dom", "tailwindcss"] {
        notices(root, name, &mut seen, &mut texts)?
    }
    put(
        dest,
        ".agents/dashboard/dist/LICENSES.txt",
        texts.join("\n\n"),
    )?;
    Ok(Source::Local(dir))
}
pub fn pack(args: &[String]) -> Result<()> {
    let root = generator::root()?;
    let out = match args {
        [] => root.join("dist"),
        [flag, path] if flag == "--out" && !path.is_empty() && !path.starts_with('-') => {
            std::path::absolute(path)?
        }
        _ => anyhow::bail!("Usage: node scripts/pack-cli.mjs [--out DIRECTORY]"),
    };
    let source = source()?;
    let staging = tempfile::tempdir()?;
    let stage = staging.path();
    let pkg: Value = serde_json::from_slice(&trusted(root, "package.json")?)?;
    let manifest = json!({"name":"@broccoli/harness","version":pkg["version"],"description":"BroccoliHarness project generator and workflow installer","license":"UNLICENSED","type":"module","bin":{"broccoli":"scripts/launch.mjs"},"engines":pkg["engines"],"files":["scripts","runtime","native","payload.json.gz"]});
    put(
        stage,
        "package.json",
        serde_json::to_string_pretty(&manifest)? + "\n",
    )?;
    put(
        stage,
        "README.md",
        "# BroccoliHarness CLI\n\nRun `broccoli` for guided installation, or `broccoli --help` for unattended commands.\n",
    )?;
    for name in [
        "cli.mjs",
        "adopt.mjs",
        "wizard.mjs",
        "distribution.mjs",
        "upgrade.mjs",
        "components.mjs",
        "managed-0.6.0.json",
    ] {
        let path = format!("scripts/{name}");
        let mut data = String::from_utf8(trusted(root, &path)?)?;
        if matches!(name, "upgrade.mjs" | "components.mjs") {
            data = data.replacen("from \"yaml\"", "from \"../runtime/yaml.mjs\"", 1)
        }
        put(stage, &path, data)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            stage.join("scripts/cli.mjs"),
            fs::Permissions::from_mode(0o755),
        )?
    }
    let platform = match std::env::consts::OS {
        "macos" => "darwin",
        os => os,
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        arch => arch,
    };
    let launcher = format!(
        r#"#!/usr/bin/env node
import {{ join }} from "node:path";
if (process.env.BROCCOLI_USE_JS !== "1" && process.platform === "{platform}" && process.arch === "{arch}" && process.execve) {{
  const binary = join(import.meta.dirname, "../native/broccoli-native");
  process.execve(binary, [binary, ...process.argv.slice(2)], process.env);
}} else {{
  if (process.env.BROCCOLI_NATIVE_ONLY) throw new Error("Native CLI unavailable on this host");
  await import("./cli.mjs");
}}
"#
    );
    put(stage, "scripts/launch.mjs", launcher)?;
    fs::create_dir(stage.join("native"))?;
    fs::copy(
        std::env::current_exe()?,
        stage.join("native/broccoli-native"),
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["scripts/launch.mjs", "native/broccoli-native"] {
            fs::set_permissions(stage.join(name), fs::Permissions::from_mode(0o755))?;
        }
    }
    let mut files = vec![];
    visit(source.path(), "", &mut |name, path| {
        let bytes = fs::read(path)?;
        if let Some(runtime) = name.strip_prefix(".agents/runtime/") {
            put(stage, &format!("runtime/{runtime}"), &bytes)?
        }
        files.push((name.to_owned(), STANDARD.encode(bytes)));
        Ok(())
    })?;
    let mut zip = GzEncoder::new(Vec::new(), Compression::default());
    serde_json::to_writer(&mut zip, &files)?;
    put(stage, "payload.json.gz", zip.finish()?)?;
    fs::create_dir_all(&out)?;
    let output = Command::new("npm")
        .current_dir(stage)
        .args([
            "pack",
            "--offline",
            "--ignore-scripts",
            "--json",
            "--pack-destination",
        ])
        .arg(&out)
        .output()?;
    ensure!(
        output.status.success(),
        "npm pack failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let info: Value = serde_json::from_slice(&output.stdout)?;
    println!(
        "{}",
        out.join(
            info[0]["filename"]
                .as_str()
                .context("Missing tarball name")?
        )
        .display()
    );
    Ok(())
}
