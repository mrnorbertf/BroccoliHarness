import { createHash } from "node:crypto";
import { execFile, execFileSync } from "node:child_process";
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { arch, homedir, platform, tmpdir } from "node:os";
import { basename, delimiter, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { promisify } from "node:util";

const exec = promisify(execFile);
const repo = fileURLToPath(new URL("..", import.meta.url));
const digest = (data) => createHash("sha256").update(data).digest("hex");
const copy = (source, destination) => cpSync(source, destination, { recursive: true, preserveTimestamps: true });
const elapsed = (start) => Math.round(performance.now() - start);

export function storeKey(identity, lock) {
	return digest(JSON.stringify([identity, digest(lock)]));
}

export function restoreStore(snapshot, key, destination) {
	if (!snapshot || snapshot.key !== key) return false;
	copy(snapshot.path, destination);
	return true;
}

function files(root, relative = "") {
	return readdirSync(join(root, relative), { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))
		.flatMap((entry) => {
			const path = join(relative, entry.name);
			return entry.isDirectory() ? files(root, path) : [path];
		});
}

export function bundleEvidence(root) {
	return Object.fromEntries(files(root).map((file) => [file, digest(readFileSync(join(root, file)))]));
}

export function testEvidence(output) {
	return output.split("\n").flatMap((line) => {
		const match = /^(?:✔ (.+?)(?: \([\d.]+ms\))?|test (.+?) \.\.\. ok)$/.exec(line);
		return match ? [match[1] ?? match[2]] : [];
	}).sort();
}

export function outputParity(cold, restored) {
	return cold.status === "passed" && restored.status === "passed" && cold.tests.length > 0 &&
		JSON.stringify([cold.tests, cold.bundle]) === JSON.stringify([restored.tests, restored.bundle]);
}

function snapshotSize(path) {
	return files(path).reduce((total, file) => total + lstatSync(join(path, file)).size, 0);
}

async function command(file, args, options) {
	const start = performance.now();
	try {
		const { stdout, stderr } = await exec(file, args, { ...options, timeout: 180_000, maxBuffer: 8 * 1024 * 1024 });
		return { ms: elapsed(start), output: stdout + stderr };
	} catch (error) {
		throw new Error(`${file} ${args[0]} failed (${error.code ?? error.signal ?? "unknown"}): ${error.stdout?.slice(-1500) ?? ""}${error.stderr?.slice(0, 3500) ?? ""}`);
	}
}

async function worker({ root, template, lane, identity, lock, snapshot, registry, env, edit, workspaceTests }) {
	const directory = mkdtempSync(join(root, `${lane}-`));
	const cwd = join(directory, "project");
	const store = join(directory, "store");
	copy(template, cwd);
	const scratch = join(directory, "tmp");
	mkdirSync(scratch);
	const workerEnv = { ...env, TMPDIR: scratch, TEMP: scratch, TMP: scratch };
	const stages = {};
	try {
		if (lane === "cargo") {
			workerEnv.CARGO_HOME = join(directory, "cargo-home");
			workerEnv.CARGO_TARGET_DIR = store;
			workerEnv.CARGO_TERM_COLOR = "never";
			copy(registry, join(workerEnv.CARGO_HOME, "registry"));
			if (edit) {
				const file = join(cwd, "apps/backend/src/main.rs");
				writeFileSync(file, readFileSync(file, "utf8").replace("fn health_contract(", "fn edited_health_contract("));
			}
		}
		const start = performance.now();
		const hit = restoreStore(snapshot, storeKey(identity, lock), store);
		stages.restore = elapsed(start);
		let result;
		let bundle;
		let packages;
		if (lane === "pnpm") {
			const install = await command("pnpm", ["install", "--frozen-lockfile", "--store-dir", store,
				...(hit ? ["--offline"] : [])], { cwd, env: workerEnv });
			stages.install = install.ms;
			const progress = [...install.output.matchAll(/reused (\d+), downloaded (\d+), added (\d+)/g)].at(-1);
			if (progress) packages = { reused: Number(progress[1]), downloaded: Number(progress[2]), added: Number(progress[3]) };
			stages.build = (await command("pnpm", ["workspace:build"], {
				cwd, env: { ...workerEnv, npm_config_store_dir: store, npm_config_offline: "true" },
			})).ms;
			result = await command(workspaceTests,
				["workspace::codex::tests::", "workspace::service::rust_workspace::browser_pipeline_"],
				{ cwd, env: { ...workerEnv, BROCCOLI_PIPELINE_ROOT: cwd } });
			bundle = bundleEvidence(join(cwd, "workspace/dist"));
		} else {
			result = await command("cargo", ["test", "--workspace", "--offline", "--locked"], { cwd, env: workerEnv });
		}
		stages.test = result.ms;
		const totalMs = elapsed(start);
		const tests = testEvidence(result.output);
		if (!tests.length) throw new Error("No passing test identities found");
		return { directory, store, hit, status: "passed", stages, totalMs, tests, bundle, packages,
			...(lane === "cargo" ? { compiled: result.output.split("\n").filter((line) => /Compiling /.test(line)).length } : {}) };
	} catch (error) {
		return { directory, store, status: "unavailable", stages, error: error.message };
	}
}

function stageSources(root, revision, paths, name) {
	const destination = join(root, name);
	const archive = join(root, `${name}.tar`);
	mkdirSync(destination);
	try {
		execFileSync("git", ["archive", "--format=tar", "--output", archive, revision, ...paths], { cwd: repo });
		execFileSync("tar", ["-xf", archive, "-C", destination]);
	} finally {
		rmSync(archive, { force: true });
	}
	return destination;
}

async function measure(options) {
	const cold = await worker(options);
	let snapshot;
	if (cold.status === "passed") snapshot = { path: cold.store, key: storeKey(options.identity, options.lock), bytes: snapshotSize(cold.store) };
	const restored = snapshot && await worker({ ...options, snapshot });
	return { cold, restored, parity: restored ? restored.hit === true && outputParity(cold, restored) : null, snapshot };
}

function laneOptions({ root, revision, name, cargoHome, env, tool, workerId }) {
	if (name === "pnpm") {
		const template = stageSources(root, revision, ["package.json", "pnpm-lock.yaml", "pnpm-workspace.yaml",
			"workspace", ".agents/dashboard/src"], "harness");
		const identity = [...workerId, process.version, tool("pnpm", ["--version"], template)];
		// Build the pinned Rust test driver once outside both measured installs.
		const source = stageSources(root, revision, [".agents/cli", ".agents/modules.yaml",
			".agents/design.yaml", ".agents/strategies.json", ".agents/scripts/test-results.mjs"], "driver");
		const events = tool("cargo", ["test", "--locked", "--offline", "--no-run", "--bin", "broccoli",
			"--manifest-path", ".agents/cli/Cargo.toml", "--message-format=json"], source);
		const workspaceTests = events.trim().split("\n").map(line => JSON.parse(line))
			.find(event => event.profile?.test && event.target?.name === "broccoli" && event.executable)?.executable;
		if (!workspaceTests) throw new Error("Missing Workspace test driver");
		return { root, template, lane: name, identity, workspaceTests,
			lock: readFileSync(join(template, "pnpm-lock.yaml")), env };
	}
	const template = join(stageSources(root, revision, ["templates/product/Cargo.toml", "templates/product/Cargo.lock",
		"templates/product/apps/backend", "templates/product/openapi.json"], "generated"), "templates/product");
	const identity = [...workerId, tool("cargo", ["--version"], template), tool("rustc", ["-vV"], template),
		"test --workspace --offline --locked",
		...["CARGO_BUILD_TARGET", "CARGO_BUILD_TARGET_DIR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTUP_TOOLCHAIN"].map((key) => env[key])];
	const cargoEnv = { ...env };
	delete cargoEnv.CARGO_BUILD_TARGET_DIR;
	return { root, template, lane: name, identity, lock: readFileSync(join(template, "Cargo.lock")),
		registry: join(cargoHome, "registry"), env: cargoEnv };
}

async function benchmark(output) {
	const root = mkdtempSync(join(tmpdir(), "broccoli-verification-stores-"));
	try {
		const revision = execFileSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).trim();
		const cargoHome = process.env.CARGO_HOME || join(homedir(), ".cargo");
		const env = { ...process.env, CI: "true", NO_COLOR: "1", PATH: [join(cargoHome, "bin"), process.env.PATH].join(delimiter) };
		const tool = (name, args, cwd) => execFileSync(name, args, { cwd, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
		const workerId = [revision, platform(), arch()];
		const report = { revision, pnpm: { pairs: [] }, cargo: { pairs: [] } };
		const save = () => writeFileSync(output, JSON.stringify(report, null, 2) + "\n");
		save();
		for (const name of ["pnpm", "cargo"]) {
			const lane = report[name];
			try {
				const options = laneOptions({ root, revision, name, cargoHome, env, tool, workerId });
				lane.identity = options.identity;
				lane.lock = digest(options.lock);
				for (let index = 0; index < 3; index++) {
					const pair = await measure(options);
					lane.pairs.push(pair);
					save();
					console.error(`${options.lane} pair ${index + 1}: ${pair.cold.status} / ${pair.restored?.status ?? "unavailable"}`);
					if (pair.restored) rmSync(pair.restored.directory, { force: true, recursive: true });
					if (index > 0) rmSync(pair.cold.directory, { force: true, recursive: true });
				}
				const seed = lane.pairs[0].snapshot;
				if (seed) {
					const probe = () => join(root, `miss-${options.lane}`);
					lane.invalidation = {
						lock: !restoreStore(seed, storeKey(options.identity, Buffer.concat([options.lock, Buffer.from("\n")])), probe()),
						toolchain: !restoreStore(seed, storeKey([...options.identity, "different toolchain"], options.lock), probe()),
						noOutput: !existsSync(probe()),
					};
					if (options.lane === "cargo") lane.sourceEdit = await worker({ ...options, snapshot: seed, edit: true });
					lane.parallel = await Promise.all([worker({ ...options, snapshot: seed }), worker({ ...options, snapshot: seed })]);
					lane.parallelParity = lane.parallel[0].store !== lane.parallel[1].store &&
						lane.parallel.every((sample) => sample.hit === true && outputParity(lane.pairs[0].cold, sample));
				}
				const edit = lane.sourceEdit;
				const edited = name === "pnpm" || (edit?.hit === true && edit.status === "passed" && edit.compiled > 0 &&
					edit.tests.includes("tests::edited_health_contract") && !edit.tests.includes("tests::health_contract"));
				lane.status = lane.pairs.every((pair) => pair.parity) && lane.parallelParity &&
					Object.values(lane.invalidation ?? {}).every(Boolean) && edited ? "passed" : "incomplete";
			} catch (error) {
				lane.status = "unavailable";
				lane.error = error.message;
			}
			save();
		}
		if ([report.pnpm, report.cargo].some((lane) => lane.status !== "passed")) process.exitCode = 1;
	} finally {
		rmSync(root, { force: true, recursive: true });
	}
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
	if (process.argv.length !== 3) {
		console.error(`Usage: node scripts/${basename(process.argv[1])} REPORT.json`);
		process.exitCode = 2;
	} else {
		await benchmark(resolve(process.argv[2]));
	}
}
