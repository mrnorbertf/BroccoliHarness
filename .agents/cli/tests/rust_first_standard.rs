mod rust_first_standard {
    use serde_json::Value;
    use std::{
        fs,
        path::{Path, PathBuf},
        process::{Command, Output},
    };
    use tempfile::TempDir;

    const POLICY: &str = "apps/backend/tests/rust_first.rs";
    const EXCEPTIONS: &str = "docs/rust-exceptions.tsv";

    fn run(command: &mut Command, expected: i32) -> String {
        let Output {
            status,
            stdout,
            stderr,
        } = command
            .output()
            .unwrap_or_else(|error| panic!("could not run {command:?}: {error}"));
        let transcript = format!(
            "{}{}",
            String::from_utf8_lossy(&stdout),
            String::from_utf8_lossy(&stderr)
        );
        assert_eq!(status.code(), Some(expected), "{command:?}\n{transcript}");
        transcript
    }

    fn create(root: &Path, name: &str, options: &[&str]) -> PathBuf {
        run(
            Command::new(env!("CARGO_BIN_EXE_broccoli"))
                .current_dir(root)
                .args(["create", name, "--no-install"])
                .args(options),
            0,
        );
        root.join(name)
    }

    fn write(root: &Path, name: &str, contents: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    // Cargo discovers the file in the backend crate. Compiling the same test
    // directly avoids rebuilding backend dependencies for fixture mutations.
    fn compile_policy(project: &Path, output: &Path) {
        assert!(project.join(POLICY).is_file(), "starter omitted {POLICY}");
        run(
            Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
                .current_dir(project)
                .env("CARGO_MANIFEST_DIR", project.join("apps/backend"))
                .args(["--edition=2024", "--test", POLICY, "-o"])
                .arg(output),
            0,
        );
    }

    fn check_policy(project: &Path, binary: &Path, expected: i32) -> String {
        let output = run(Command::new(binary).current_dir(project), expected);
        assert!(output.contains("test rust_first_policy ..."), "{output}");
        output
    }

    #[test]
    fn generated_project_runs_rust_policy_in_ci() {
        let fixture = TempDir::new().unwrap();
        let starter = create(fixture.path(), "starter", &[]);
        let standalone = create(
            fixture.path(),
            "standalone",
            &["--no-engine", "--skills", "none"],
        );
        for project in [&starter, &standalone] {
            assert!(project.join("apps/web/src/main.tsx").is_file());
            assert!(project.join("e2e/health.spec.ts").is_file());
            assert!(
                fs::read_to_string(project.join("docs/project-profile.md"))
                    .unwrap()
                    .contains(EXCEPTIONS)
            );
            let binary = fixture.path().join("rust-policy");
            compile_policy(project, &binary);
            check_policy(project, &binary, 0);
        }

        let package: Value =
            serde_json::from_slice(&fs::read(standalone.join("package.json")).unwrap()).unwrap();
        assert!(
            package["scripts"]["check"]
                .as_str()
                .unwrap()
                .contains("cargo test --workspace --locked")
        );
        let empty = create(
            fixture.path(),
            "empty",
            &["--template", "none", "--skills", "none"],
        );
        assert!(!empty.join(POLICY).exists());
        assert!(!empty.join("Cargo.toml").exists());
    }

    #[test]
    fn non_rust_source_requires_a_documented_exception() {
        let fixture = TempDir::new().unwrap();
        let project = create(fixture.path(), "policy", &[]);
        let binary = fixture.path().join("rust-policy");
        compile_policy(&project, &binary);

        let paths = [
            "apps/backend/src/legacy.PY",
            "apps/cli/src/legacy.go",
            "tools/legacy.py",
            "quality/legacy.mjs",
        ];
        for path in paths {
            write(&project, path, "// fixture");
        }
        for excluded in [
            "tools/node_modules/dependency/index.js",
            "tools/target/cache.py",
            "apps/backend/migrations/001.sql",
        ] {
            write(&project, excluded, "// fixture");
        }
        let failure = check_policy(&project, &binary, 101);
        assert!(failure.contains(EXCEPTIONS), "{failure}");
        for path in paths {
            assert!(failure.contains(path), "{failure}");
        }

        write(
            &project,
            EXCEPTIONS,
            "tools/legacy.py\tRetain the vendor import until its replacement passes parity checks.\n",
        );
        let partial = check_policy(&project, &binary, 101);
        assert!(!partial.contains(paths[2]), "{partial}");
        for path in [paths[0], paths[1], paths[3]] {
            assert!(partial.contains(path), "{partial}");
            fs::remove_file(project.join(path)).unwrap();
        }
        check_policy(&project, &binary, 0);

        for (malformed, invalid_line) in [
            ("tools/*.py\tWildcard entry", 1),
            ("/tools/legacy.py\tAbsolute path", 1),
            ("tools/../tools/legacy.py\tTraversal", 1),
            ("tools/legacy.py\t  ", 1),
            ("tools/missing.py\tStale entry", 1),
            (
                concat!(
                    "tools/legacy.py\tFirst reason\n",
                    "tools/legacy.py\tDuplicate reason"
                ),
                2,
            ),
        ] {
            write(&project, EXCEPTIONS, malformed);
            let failure = check_policy(&project, &binary, 101);
            assert!(
                failure.contains(&format!("{EXCEPTIONS}:{invalid_line}:")),
                "{failure}"
            );
        }
        fs::remove_file(project.join(paths[2])).unwrap();
        fs::remove_file(project.join(EXCEPTIONS)).unwrap();
        check_policy(&project, &binary, 0);
    }

    #[test]
    fn existing_project_assessment_preserves_local_choices() {
        let fixture = TempDir::new().unwrap();
        let existing = fixture.path().join("existing");
        let components = [
            (
                "Backend",
                "apps/backend/src/main.rs",
                "Rust",
                "API",
                "Keep the Rust service",
                "Router tests",
            ),
            (
                "CLI",
                "apps/cli/main.go",
                "Go",
                "Tools",
                "Capture exit-code parity before a port",
                "CLI smoke tests",
            ),
            (
                "Adapter",
                "tools/device.py",
                "Python",
                "Devices",
                "Request an exception for the vendor SDK",
                "Fixture replay",
            ),
            (
                "Schema gate",
                "quality/schema.mjs",
                "JavaScript",
                "Build",
                "Benchmark an equivalent Rust gate",
                "Valid and invalid schema cases",
            ),
        ];
        for (_, path, _, _, _, _) in components {
            write(&existing, path, "// existing component");
        }
        write(
            &existing,
            "package.json",
            r#"{"scripts":{"check":"node quality/schema.mjs"},"devDependencies":{"ajv":"8.17.1"}}"#,
        );
        run(
            Command::new("git")
                .current_dir(&existing)
                .args(["init", "-q"]),
            0,
        );
        run(
            Command::new("git")
                .current_dir(&existing)
                .args(["add", "--all"]),
            0,
        );
        let status = || {
            run(
                Command::new("git").current_dir(&existing).args([
                    "status",
                    "--porcelain",
                    "--untracked-files=all",
                ]),
                0,
            )
        };
        let before = status();

        // Rehearse the published checklist. The assessment lives beside the
        // checkout and records missing timing data as unknown.
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let guide = fs::read_to_string(checkout.join("docs/audit.md")).unwrap();
        let section = guide
            .split_once("## Rust adoption assessment\n")
            .unwrap()
            .1
            .split("\n## ")
            .next()
            .unwrap();
        let header = section
            .lines()
            .find(|line| line.starts_with("| Component |"))
            .unwrap();
        let columns: Vec<_> = header
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        assert_eq!(
            columns,
            [
                "Component",
                "Language",
                "Owner",
                "Disposition and rationale",
                "Coverage",
                "CI elapsed time"
            ],
        );
        let reference = create(fixture.path(), "reference", &[]);
        let profile = fs::read_to_string(reference.join("docs/project-profile.md")).unwrap();
        let package: Value =
            serde_json::from_slice(&fs::read(existing.join("package.json")).unwrap()).unwrap();
        assert_eq!(package["scripts"]["check"], "node quality/schema.mjs");
        assert_eq!(package["devDependencies"]["ajv"], "8.17.1");
        let mut report = format!("{header}\n| --- | --- | --- | --- | --- | --- |\n");
        for (component, path, language, owner, disposition, coverage) in components {
            let (directory, _) = path.rsplit_once('/').unwrap();
            let root = directory.trim_end_matches("/src");
            assert!(profile.contains(&format!("`{root}`")), "{root}");
            assert!(existing.join(path).is_file(), "{path}");
            use std::fmt::Write;
            writeln!(
                report,
                "| {component} | {language} | {owner} | {disposition} | {coverage} | Unknown |"
            )
            .unwrap();
        }
        write(fixture.path(), "assessment.md", &report);

        assert_eq!(before, status());
    }
}
