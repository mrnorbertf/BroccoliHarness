use super::*;

const DESIGN_PACKAGE: &str = ".agents/skills/broccoli-ui-ux-pro-max";
const DESIGN_ENTRY: &str = ".agents/skills/broccoli-ui-ux-pro-max/SKILL.md";
const DESIGN_DATA: &str = ".agents/skills/broccoli-ui-ux-pro-max/data/products.csv";

#[test]
fn skill_package_integrity() {
    let (_fixture, root) = project();
    run(&root, &["skills:check"], 0);
    std::os::unix::fs::symlink(repo().join("node_modules"), root.join("node_modules")).unwrap();
    let verify_javascript = |expected| {
        checked(
            Command::new("node")
                .current_dir(&root)
                .arg(".agents/scripts/skills.mjs"),
            expected,
        )
    };
    assert!(verify_javascript(0).contains("23"));
    fs::remove_file(root.join(DESIGN_DATA)).unwrap();
    assert!(run(&root, &["skills:check"], 1).contains("data/products.csv"));
    assert!(verify_javascript(1).contains("data/products.csv"));
}

#[test]
fn restore_skill_packages() {
    let catalog: V = serde_saphyr::from_str(&read(repo(), ".agents/skill-sources.yaml")).unwrap();
    let registry = catalog["skills"].as_object().unwrap();
    assert_eq!(registry.len(), 23);
    // Exercise each package's distinctive reference or method from the same
    // installed file tree the workflow routes to. These checks cover content
    // availability independent of an agent's choices during an actual task.
    let (_fixture, root) = project();
    let cases = [
        ("rust-patterns", "SKILL.md", "Ownership and Borrowing"),
        (
            "rust-async-patterns",
            "references/details.md",
            "tokio::select!",
        ),
        (
            "axum-development",
            "references/handler-and-middleware.md",
            "middleware",
        ),
        ("rust-testing", "SKILL.md", "The RED-GREEN-REFACTOR Cycle"),
        (
            "typescript-patterns",
            "references/type-level-testing.md",
            "expectTypeOf",
        ),
        ("vite-patterns", "SKILL.md", "defineConfig"),
        (
            "vercel-react-best-practices",
            "rules/async-defer-await.md",
            "Defer Await Until Needed",
        ),
        (
            "tailwind-design-system",
            "SKILL.md",
            "Design Token Hierarchy",
        ),
        (
            "vercel-composition-patterns",
            "rules/architecture-avoid-boolean-props.md",
            "Avoid Boolean Prop Proliferation",
        ),
        (
            "better-accessibility",
            "focus-and-keyboard.md",
            "focus-visible",
        ),
        (
            "react-testing",
            "references/react-testing-rules.md",
            "Playwright Component Testing",
        ),
        (
            "playwright-expert",
            "references/api-mocking.md",
            "route.fulfill",
        ),
        ("antialgorithm", "SKILL.md", "scripts/seed.py visual"),
        ("scrolltide", "SKILL.md", "patterns/film.md"),
        ("visualize", "references/evidence.md", "nearby wrong"),
        ("agent-reach", "SKILL.md", "--backend public-web"),
        (
            "rea",
            "references/native-and-artifacts.md",
            "audit_release_exposure",
        ),
        ("frontend-design", "SKILL.md", "Restraint and self-critique"),
        ("web-design-guidelines", "SKILL.md", "Guidelines Source"),
        ("ui-ux-pro-max", "data/products.csv", "SaaS (General)"),
        (
            "bencium-ux-designer",
            "references/CONCEPT-ROUNDS.md",
            "Round 1",
        ),
        ("accesslint", "references/methodology.md", "WCAG"),
        ("react-native-skills", "SKILL.md", "List Performance"),
    ];
    assert_eq!(cases.len(), registry.len());
    for (id, file, evidence) in cases {
        let id = format!("broccoli-{id}");
        let path = format!(".agents/skills/{id}/{file}");
        assert!(registry.contains_key(&id), "{id}");
        assert!(read(&root, &path).contains(evidence), "{path}");
    }
    for id in registry.keys() {
        let package = format!(".agents/skills/{id}");
        assert_eq!(
            read(repo(), &format!("{package}/SKILL.md")),
            read(repo(), &format!("vendor/skills/{id}.md.orig"))
        );
        assert!(repo().join(format!("{package}/BROCCOLI.md")).is_file());
    }
    assert_eq!(
        registry["broccoli-bencium-ux-designer"]["parent"],
        "bencium-innovative-ux-designer"
    );
    let stdout = run(repo(), &["workflow", "skills", "design", "web,ui"], 0);
    assert!(stdout.contains(DESIGN_ENTRY));
}

#[test]
fn skill_delivery_tests() {
    let fixture = tempdir().unwrap();
    run(
        fixture.path(),
        &[
            "generator",
            "create",
            "project",
            "--skills",
            "ui-ux-pro-max,vercel-composition-patterns",
        ],
        0,
    );
    let root = fixture.path().join("project");
    let manifest = json_file(&root, &format!("{DESIGN_PACKAGE}/manifest.json"));
    for path in manifest["files"].as_object().unwrap().keys() {
        let path = format!("{DESIGN_PACKAGE}/{path}");
        assert_eq!(
            fs::read(root.join(&path)).unwrap(),
            fs::read(repo().join(&path)).unwrap()
        );
    }
    let results = checked(
        Command::new("python3").current_dir(&root).args([
            "-B",
            ".agents/skills/broccoli-ui-ux-pro-max/scripts/search.py",
            "SaaS B2B dashboard",
            "--domain",
            "product",
            "-n",
            "1",
            "--json",
        ]),
        0,
    );
    let results: V = serde_json::from_str(&results).unwrap();
    assert_eq!(results["file"], "products.csv");
    assert_eq!(results["results"][0]["Product Type"], "SaaS (General)");
    assert!(
        root.join(".agents/skills/broccoli-vercel-composition-patterns/rules")
            .is_dir()
    );
    assert!(!root.join(".agents/skills/broccoli-agent-reach").exists());
    run(&root, &["skills:check"], 0);
}
