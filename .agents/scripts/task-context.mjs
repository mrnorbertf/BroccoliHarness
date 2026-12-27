import { resolveExtensions } from "./extensions.mjs";
import { createHash } from "node:crypto";
import { guidance, project } from "./guidance.mjs";

const digest = value => createHash("sha256").update(JSON.stringify(value)).digest("hex");

// The caller holds one prefix. Never persist working files or a verdict in a checkpoint.
export function taskContext(identity, content, known) {
	const key = digest([identity, content]);
	const bytes = Buffer.byteLength(JSON.stringify(content));
	if (bytes > 16384) return { reused: false, omitted: true, bytes };
	return key === known ? { key, bytes, reused: true } : { key, bytes, reused: false, content };
}

export function handoffContext(state, root, known) {
	const files = project(root);
	const { change, goal, scope = [], route, adaptive } = state;
	const paths = adaptive?.inputs?.files ?? [];
	const inputs = paths.map(path => digest(files.read(path)));
	const lessons = guidance(files, scope, 4);
	const ext = resolveExtensions(root);
	const references = [...ext.knowledge, "AGENTS.md", ".agents/CONTEXT.md", ...(adaptive?.skills ?? [])];
	const guides = references.map(path => ({ path, digest: digest(files.read(path)) }));
	return taskContext([root, change, route, state.workflow, ext.digest, adaptive?.gates, inputs], { goal, scope, paths, guides, lessons }, known);
}
