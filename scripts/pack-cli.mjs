import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { gzipSync } from "node:zlib";
import { collectDistribution } from "./distribution.mjs";

const source = resolve(import.meta.dirname, "..");
const usage = "Usage: node scripts/pack-cli.mjs [--out DIRECTORY]";
const read = path => readFileSync(join(source, path), "utf8");

async function pack(args) {
	if (args.length && (args.length !== 2 || args[0] !== "--out" || !args[1] || args[1].startsWith("-")))
		throw new Error(usage);
	const out = resolve(args[1] ?? join(source, "dist"));
	const dir = mkdtempSync(join(tmpdir(), "broccoli-pack-"));
	const staging = join(dir, "package");
	const write = (path, bytes) => {
		const file = join(staging, path);
		mkdirSync(dirname(file), { recursive: true });
		writeFileSync(file, bytes, { flag: "wx" });
	};
	try {
		const entry = read("scripts/cli.mjs");
		const adopt = read("scripts/adopt.mjs");
		const pkg = JSON.parse(read("package.json"));
		const files = await collectDistribution(join(dir, "dashboard"));
		write("package.json", JSON.stringify({
			name: "@broccoli/harness",
			version: pkg.version,
			description: "BroccoliHarness project generator and workflow installer",
			license: "UNLICENSED",
			type: "module",
			bin: { broccoli: "scripts/cli.mjs" },
			engines: pkg.engines,
			files: ["scripts", "runtime", "payload.json.gz"],
		}, null, 2) + "\n");
		write("README.md", "# BroccoliHarness CLI\n\nRun `broccoli` for guided installation, or `broccoli --help` for unattended commands.\n");
		write("scripts/cli.mjs", entry.startsWith("#!") ? entry : "#!/usr/bin/env node\n" + entry);
		chmodSync(join(staging, "scripts/cli.mjs"), 0o755);
		write("scripts/adopt.mjs", adopt);
		write("scripts/wizard.mjs", read("scripts/wizard.mjs"));
		write("scripts/distribution.mjs", read("scripts/distribution.mjs"));
		for (const path of ["scripts/upgrade.mjs", "scripts/components.mjs"])
			write(path, read(path).replace('from "yaml"', 'from "../runtime/yaml.mjs"'));
		write("scripts/managed-0.6.0.json", read("scripts/managed-0.6.0.json"));
		for (const [path, body] of files)
			if (path.startsWith(".agents/runtime/")) write(path.slice(".agents/".length), body);
		write("payload.json.gz", gzipSync(JSON.stringify(
			[...files].map(([path, data]) => [path, data.toString("base64")])
		)));
		mkdirSync(out, { recursive: true });
		const result = spawnSync("npm", ["pack", "--offline", "--ignore-scripts", "--json", "--pack-destination", out], {
			cwd: staging,
			encoding: "utf8",
			stdio: ["ignore", "pipe", "inherit"],
		});
		if (result.status !== 0) throw result.error ?? new Error("npm pack failed");
		console.log(join(out, JSON.parse(result.stdout)[0].filename));
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
}

try {
	await pack(process.argv.slice(2));
} catch (error) {
	console.error(error.message);
	process.exitCode = 1;
}
