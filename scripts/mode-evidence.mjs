import { execFileSync } from "node:child_process";
import { readFileSync, realpathSync, statSync } from "node:fs";
import { isAbsolute, relative, sep } from "node:path";
import { pathToFileURL } from "node:url";

const maxFileBytes = 128 * 1024;
const maxRows = 64;
const object = value => value !== null && typeof value === "object" && !Array.isArray(value);
const fields = (value, names) => object(value) && Object.keys(value).length === names.length &&
	names.every(name => Object.hasOwn(value, name));
const boundedText = (value, max) => typeof value === "string" && value.trim().length > 0 &&
	value.length <= max && !/[\u0000-\u001f\u007f]/.test(value);

function validate(condition) {
	if (!condition) throw Error("Invalid trusted criterion evidence");
}

function evidenceRows(rows) {
	validate(Array.isArray(rows) && rows.length <= maxRows);
	const criteria = new Set();
	return rows.map(row => {
		validate(fields(row, ["criterion", "check", "observation", "source"]) &&
			boundedText(row.criterion, 200) && !criteria.has(row.criterion) &&
			boundedText(row.check, 300) && boundedText(row.source, 300) &&
			(row.observation === null || boundedText(row.observation, 1000)));
		criteria.add(row.criterion);
		return Object.freeze(row);
	});
}

export function loadCriteria(path, row) {
	let mapping;
	try {
		const file = statSync(path);
		validate(file.isFile() && file.size <= maxFileBytes);
		const content = readFileSync(path);
		validate(content.length <= maxFileBytes);
		mapping = JSON.parse(content);
	} catch {
		throw Error("Invalid trusted criteria file");
	}
	validate(fields(mapping, ["grader", "tasks"]) && /^[a-f0-9]{64}$/.test(mapping.grader) &&
		mapping.grader === row.grader && object(mapping.tasks) &&
		Object.hasOwn(mapping.tasks, row.task));

	const task = mapping.tasks[row.task];
	validate(fields(task, ["passed", "rows"]) && Number.isSafeInteger(task.passed) &&
		task.passed > 0 && Array.isArray(task.rows) && task.rows.length > 0);
	return Object.freeze({ task: row.task, passed: task.passed, rows: Object.freeze(evidenceRows(task.rows)) });
}

function candidateState(root) {
	const git = (...args) => execFileSync("git", args, {
		cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"],
	});
	return JSON.stringify([
		git("rev-parse", "HEAD"),
		git("status", "--porcelain=v1", "-z", "--untracked-files=all"),
		git("diff", "--binary", "--no-ext-diff", "--no-textconv", "HEAD", "--"),
		git("diff", "--binary", "--no-ext-diff", "--no-textconv", "--cached", "HEAD", "--"),
	]);
}

export async function observations(mapping, result, { task, root, probe, precheck }) {
	validate(mapping.task === task && result?.ok === true && result.status === 0 &&
		result.failed === 0 && result.passed === mapping.passed);
	const gaps = new Set(mapping.rows.filter(row => row.observation === null).map(row => row.criterion));
	if (probe === undefined || gaps.size === 0) return mapping.rows;

	validate(isAbsolute(probe));
	const candidate = realpathSync(root);
	const modulePath = realpathSync(probe);
	const fromCandidate = relative(candidate, modulePath);
	validate(fromCandidate.startsWith(".." + sep) && statSync(modulePath).isFile());
	const before = candidateState(candidate);
	let supplemental;
	try {
		const module = await import(pathToFileURL(modulePath));
		validate(typeof module.probe === "function");
		try {
			supplemental = await module.probe(task, candidate);
		} catch {
			return mapping.rows;
		}
	} finally {
		validate(candidateState(candidate) === before);
	}
	try {
		return supplement(mapping, gaps, supplemental);
	} catch (error) {
		if (precheck) return mapping.rows;
		throw error;
	}
}

function supplement(mapping, gaps, supplemental) {
	const updates = new Map();
	for (const row of evidenceRows(supplemental)) {
		validate(gaps.has(row.criterion));
		if (row.observation !== null) {
			const source = "Supplemental probe · " + row.source;
			validate(boundedText(source, 300));
			updates.set(row.criterion, { ...row, source });
		}
	}
	return mapping.rows.map(row => updates.get(row.criterion) ?? row);
}
