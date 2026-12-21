import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
	accessSync, constants, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmdirSync, unlinkSync, writeFileSync,
} from "node:fs";
import { basename, join } from "node:path";

function directory(path) {
	try { mkdirSync(path, { mode: 0o700 }); }
	catch (error) { if (error.code !== "EEXIST") throw error; }
	const stat = lstatSync(path);
	if (!stat.isDirectory() || stat.uid !== process.getuid() || (stat.mode & 0o022))
		throw new Error("Unsafe Cargo directory");
	accessSync(path, constants.R_OK | constants.W_OK | constants.X_OK);
	return path;
}

// Detect out-of-band changes without reading gigabytes of object code.
// Cargo itself checks input freshness when it reruns each command.
function inventory(root) {
	const hash = createHash("sha256");
	function visit(path) {
		const stat = lstatSync(path, { bigint: true });
		hash.update(JSON.stringify([path, stat.ino, stat.mode, stat.size, stat.ctimeNs, stat.mtimeNs].map(String)));
		if (stat.isDirectory()) {
			accessSync(path, constants.R_OK | constants.W_OK | constants.X_OK);
			for (const file of readdirSync(path).sort()) visit(join(path, file));
		} else if (stat.isFile()) {
			accessSync(path, constants.R_OK | constants.W_OK);
		} else throw new Error("Unexpected Cargo entry");
	}
	visit(root);
	return hash.digest("hex");
}

function cacheRoot({ source, candidate, env, state, versions }) {
	const ignored = spawnSync("git", ["check-ignore", "-q", "target/broccoli-verify/"], { cwd: source, env });
	if (ignored.status !== 0) throw new Error("Unignored Cargo output");
	const key = createHash("sha256").update(JSON.stringify([
		source, state.change, state.verificationBase, process.platform, process.arch, versions.Cargo, versions.rustc,
		env.RUSTFLAGS, env.CARGO_ENCODED_RUSTFLAGS, env.CARGO_BUILD_TARGET, env.RUSTUP_TOOLCHAIN,
	]));
	for (const name of ["Cargo.toml", "Cargo.lock", "rust-toolchain", "rust-toolchain.toml", ".cargo/config", ".cargo/config.toml"]) {
		const file = join(candidate, name);
		if (!name.startsWith("Cargo.") && !lstatSync(file, { throwIfNoEntry: false })) continue;
		if (!lstatSync(file).isFile()) throw new Error("Unsafe Cargo input");
		key.update(name).update(readFileSync(file));
	}
	const target = directory(join(source, "target"));
	return directory(join(directory(join(target, "broccoli-verify")), key.digest("hex")));
}

function previousOutput(root, seal) {
	const stat = lstatSync(seal, { throwIfNoEntry: false });
	if (!stat) return;
	if (!stat.isFile()) throw new Error("Unsafe Cargo inventory");
	// Consume the inventory before handing writable output to another run.
	const record = stat.size < 256 ? readFileSync(seal, "utf8") : "";
	unlinkSync(seal);
	const match = /^(build-[a-zA-Z0-9]{6}) ([a-f0-9]{64})$/.exec(record);
	if (!match) return;
	const output = join(root, match[1]);
	try {
		if (lstatSync(output).isDirectory() && directory(output) && inventory(output) === match[2])
			return output;
	} catch { /* Missing, damaged or unusable output gets a new generation. */ }
}

export function withCargoCache(options, run) {
	const { env, state, versions } = options;
	if (env.BROCCOLI_CARGO_CACHE !== "1" || env.CI || env.CARGO_TARGET_DIR || env.CARGO_BUILD_TARGET_DIR ||
		!state?.change || !versions?.Cargo || !versions.rustc || state.roles?.includes("release") ||
		/^release(?:-|$)/.test(state.change) || !process.getuid) return run(env);

	let lock, output, seal;
	try {
		try {
			const root = cacheRoot(options);
			const busy = join(root, "busy");
			mkdirSync(busy);
			lock = busy;
			seal = join(root, "inventory");
			output = previousOutput(root, seal);
			const warm = Boolean(output);
			output ??= mkdtempSync(join(root, "build-"));
			console.log("Cargo artifacts:", warm ? "warm" : "cold");
		} catch {
			console.log("Cargo artifacts: unavailable, using isolated build");
			return run(env);
		}
		const result = run({ ...env, CARGO_TARGET_DIR: output });
		// A failed assertion does not invalidate compiler output. Interrupted
		// checks and changed candidates leave no reusable inventory.
		if (result.kind === "passed" || (result.kind === "failed" && Number.isInteger(result.status))) {
			try {
				if (readdirSync(output).length)
					writeFileSync(seal, basename(output) + " " + inventory(output), { flag: "wx", mode: 0o600 });
			} catch { console.log("Cargo artifacts: could not save inventory"); }
		}
		return result;
	} finally {
		if (lock) {
			try { rmdirSync(lock); }
			catch { console.log("Cargo artifacts: could not release cache"); }
		}
	}
}
