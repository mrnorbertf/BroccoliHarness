import { parse, stringify } from "yaml";

export function standalone(output) {
	const engineFiles = new Set(["AGENTS.md", "CLAUDE.md", "ROADMAP.md", "broccoli.yaml"]);
	const projectDocs = new Set(["docs/project-profile.md", "docs/design-reference.md"]);
	for (const file of output.keys()) {
		if (engineFiles.has(file) || /^(?:\.agents|\.broccoli|\.codex|changes)\//.test(file) ||
			(file.startsWith("docs/") && !projectDocs.has(file))) output.delete(file);
	}

	const pkg = JSON.parse(output.get("package.json"));
	pkg.scripts = {
		setup: pkg.scripts["setup:project"],
		dev: pkg.scripts.dev,
		api: pkg.scripts.api,
		check: [
			"cargo fmt --all -- --check",
			"cargo clippy --workspace --all-targets --locked -- -D warnings",
			"cargo test --workspace --locked",
			"pnpm --filter web check",
		].join(" && "),
		"check:ci": [
			"pnpm check",
			"pnpm --filter web build",
			"cargo build --locked",
			"pnpm exec playwright test",
		].join(" && "),
	};
	// The app workspace declares its own dependencies. Root Vite and Playwright
	// are used by the browser test configuration.
	delete pkg.dependencies;
	pkg.devDependencies = Object.fromEntries(["@playwright/test", "vite"]
		.map(name => [name, pkg.devDependencies[name]]));
	output.set("package.json", JSON.stringify(pkg, null, 2) + "\n");
	const lock = parse(output.get("pnpm-lock.yaml"));
	const root = lock.importers["."];
	const engineOnly = `smol-toml@${root.dependencies["smol-toml"].version}`;
	delete root.dependencies;
	for (const name of Object.keys(root.devDependencies)) {
		if (!Object.hasOwn(pkg.devDependencies, name)) delete root.devDependencies[name];
	}
	delete lock.packages[engineOnly];
	delete lock.snapshots[engineOnly];
	output.set("pnpm-lock.yaml", stringify(lock));

	const ci = ".github/workflows/check.yml";
	output.set(ci, output.get(ci).replace(/      - run: \|\n(?:          [^\n]*\n)+(?=      - run:)/g,
		step => step.includes("graphifyy") ? "" : step));
	output.set(".gitignore", output.get(".gitignore").replace(/^(?:graphify-out|\.work|\.broccoli\.local)\/\n/gm, ""));
	output.set("DESIGN.md", output.get("DESIGN.md").replace("The selection lives in [broccoli.yaml](broccoli.yaml). ", ""));
	const profile = "docs/project-profile.md";
	output.set(profile, output.get(profile)
		.replace("[broccoli.yaml](../broccoli.yaml) stores the target configuration. ", "")
		.replace(/^\| Search \|.*\n/m, "")
		.replace(" When planning one, follow the [product agent standard](product-agents.md) and [interaction guide](product-agent-experience.md).", ""));
	output.set("README.md", `# ${pkg.product}

This reference project connects React to Axum through \`GET /api/health\`.
Select **Check API** to see **API available**. If the service is unavailable,
the button keeps focus so you can retry with Enter.

## Run locally

Use Node 24.18+, pnpm 11.25.0, and Rust 1.98.0 with Cargo, rustfmt and Clippy
on PATH. Run \`pnpm setup\` from the project root. Then start \`pnpm api\` and
\`pnpm dev\` in separate terminals. Open the [web client](http://127.0.0.1:5173)
or [API schema](http://127.0.0.1:3100/api/openapi.json).

## Verify a change

Run \`pnpm check\` for formatting, Clippy, Rust tests, Biome, TypeScript and Vitest.
Run \`pnpm exec playwright install --only-shell chromium\` once to install the
headless browser. Add \`--with-deps\` on a clean Linux system. Stop your local dev
servers and run \`pnpm check:ci\` to add builds and browser tests. The browser suite
starts its own services on ports 3100 and 5173.

After a Utoipa schema change, run \`cargo run --locked -- --openapi > openapi.json\`
from the project root and update the client. The Rust test compares the snapshot
with the generated schema.

Use the [project profile](docs/project-profile.md) and [visual guide](DESIGN.md)
to plan your first change.
`);
}
