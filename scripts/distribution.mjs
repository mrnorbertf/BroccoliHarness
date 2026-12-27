import { createRequire } from "node:module";
import {
	cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
	realpathSync, rmSync, writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { gunzipSync } from "node:zlib";

const source = resolve(import.meta.dirname, "..");
const payload = join(source, "payload.json.gz");
const runtime = ".agents/runtime";
const packages = ["yaml", "smol-toml"];
const generator = [
	"broccoli.mjs", "components.mjs", "starter.mjs", "upgrade.mjs", "managed-0.6.0.json", "design.mjs",
	"design-suggestions.mjs", "download-design.mjs",
];

function safePath(path) {
	return typeof path === "string" && path.split("/").every(part =>
		/^[a-zA-Z0-9_.@-]+$/.test(part) && ![".", "..", ".git"].includes(part));
}

function sourceFile(path) {
	if (!safePath(path)) throw new Error("Invalid distribution path: " + path);
	const file = join(source, path);
	if (realpathSync(file) !== file || !lstatSync(file).isFile())
		throw new Error("Expected a regular distribution file: " + path);
	return readFileSync(file);
}

function put(files, path, bytes) {
	if (!safePath(path) || files.has(path)) throw new Error("Invalid or duplicate distribution file: " + path);
	files.set(path, Buffer.from(bytes));
}

function packageRoot(name, caller = import.meta.url) {
	const npm = createRequire(caller);
	for (const directory of npm.resolve.paths(name) ?? []) {
		const pkg = join(directory, name, "package.json");
		if (existsSync(pkg)) return dirname(realpathSync(pkg));
	}
	throw new Error("Could not locate " + name + ". Run pnpm install --frozen-lockfile in BroccoliHarness.");
}

function runtimeFiles(files) {
	function collect(directory, prefix) {
		for (const item of readdirSync(directory, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
			const path = join(directory, item.name);
			const name = prefix + "/" + item.name;
			if (item.isDirectory()) collect(path, name);
			else if (item.isFile() && /\.[cm]?js$/.test(item.name)) put(files, name, readFileSync(path));
		}
	}
	for (const name of packages) {
		const directory = packageRoot(name);
		const prefix = runtime + "/" + name;
		for (const file of ["package.json", "LICENSE"]) put(files, prefix + "/" + file, readFileSync(join(directory, file)));
		collect(join(directory, "dist"), prefix + "/dist");
	}
	put(files, runtime + "/yaml.mjs", 'export { parse, stringify } from "./yaml/dist/index.js";\n');
	put(files, runtime + "/smol-toml.mjs", 'export { parse, stringify } from "./smol-toml/dist/index.js";\n');
}

function dashboardNotices() {
	const included = new Set();
	const notices = [];
	function include(name, caller) {
		const directory = packageRoot(name, caller);
		if (included.has(directory)) return;
		included.add(directory);
		const manifest = join(directory, "package.json");
		const pkg = JSON.parse(readFileSync(manifest, "utf8"));
		const license = readdirSync(directory).find(file => /^licen[sc]e(?:\.\w+)?$/i.test(file));
		if (!license) throw new Error("Missing dashboard dependency license: " + name);
		notices.push(name + " " + pkg.version + "\n" + readFileSync(join(directory, license), "utf8").trim());
		for (const dependency of Object.keys(pkg.dependencies ?? {}).sort()) include(dependency, manifest);
	}
	for (const name of ["@base-ui/react", "react", "react-dom", "tailwindcss"]) include(name);
	return notices.join("\n\n");
}

export async function collectDistribution(buildDir) {
	const files = new Map();
	const manifest = sourceFile("templates/files.txt");
	put(files, "templates/files.txt", manifest);
	for (const path of manifest.toString().trim().split(/\r?\n/)) {
		const shared = path.startsWith(".agents/") || path.startsWith(".codex/") ||
			(path.startsWith("docs/") && path !== "docs/project-profile.md");
		const input = shared ? path : "templates/product/" + path;
		put(files, input, sourceFile(input));
	}
	for (const path of generator) put(files, "scripts/" + path, sourceFile("scripts/" + path));
	const pkg = JSON.parse(sourceFile("package.json"));
	put(files, "package.json", JSON.stringify({ type: "module", version: pkg.version }));
	runtimeFiles(files);
	const { build } = await import("vite");
	await build({
		root: join(source, ".agents/dashboard/src"),
		logLevel: "warn",
		build: { outDir: buildDir, emptyOutDir: true },
	});
	for (const path of ["index.html", "dashboard.js", "dashboard.css"])
		put(files, ".agents/dashboard/dist/" + path, readFileSync(join(buildDir, path)));
	put(files, ".agents/dashboard/dist/LICENSES.txt", dashboardNotices());
	return files;
}

function extract(root, files) {
	for (const [path, bytes] of files) {
		if (!safePath(path)) throw new Error("Invalid distribution path: " + path);
		const dest = join(root, path);
		mkdirSync(dirname(dest), { recursive: true });
		writeFileSync(dest, bytes, { flag: "wx" });
	}
	mkdirSync(join(root, "node_modules"));
	for (const name of packages)
		cpSync(join(root, runtime, name), join(root, "node_modules", name), { recursive: true });
}

export async function withDistribution(callback) {
	const dir = mkdtempSync(join(tmpdir(), "broccoli-distribution-"));
	const root = join(dir, "source");
	try {
		const files = existsSync(payload)
			? JSON.parse(gunzipSync(readFileSync(payload))).map(([path, data]) => [path, Buffer.from(data, "base64")])
			: await collectDistribution(join(dir, "dashboard"));
		extract(root, files);
		return await callback(root);
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
}
