import { resolveSkills } from "./components.mjs";
import { local, manifestPath } from "./upgrade.mjs";
import { lstatSync } from "node:fs";
import { join } from "node:path";
import { clearScreenDown, cursorTo, emitKeypressEvents, moveCursor } from "node:readline";
import { agents as supportedAgents, installed } from "./adopt.mjs";

const exists = path => Boolean(lstatSync(path, { throwIfNoEntry: false }));
const stop = Symbol("installation cancelled");
const cleanInput = value => value.replace(/[^\u0020-\u007e]/g, "");
const safePath = path => path.replace(/[\u0000-\u001f\u007f-\u009f]/g,
	char => "\\x" + char.charCodeAt(0).toString(16).padStart(2, "0"));

function terminal(input, output) {
	let rows = 0;
	const interactiveDisplay = process.env.TERM !== "dumb";
	const color = interactiveDisplay && process.env.NO_COLOR === undefined;
	let rejectPrompt;
	let cancelled = input.readableEnded;
	const previousRawMode = Boolean(input.isRaw);
	const cancel = () => {
		cancelled = true;
		rejectPrompt?.(stop);
	};
	emitKeypressEvents(input);
	input.setRawMode(true);
	input.on("end", cancel);
	input.on("close", cancel);
	process.on("SIGINT", cancel);
	input.resume();

	function erase() {
		if (!interactiveDisplay || !rows) return;
		moveCursor(output, 0, 1 - rows);
		cursorTo(output, 0);
		clearScreenDown(output);
		rows = 0;
	}

	function paint(text, emphasis) {
		return color && emphasis ? "\x1b[" + emphasis + "m" + text + "\x1b[0m" : text;
	}

	function write(lines, newline = false) {
		const width = Math.max(8, (output.columns || 80) - 1);
		const wrapped = [];
		for (const entry of lines) {
			const { text, emphasis } = typeof entry === "string" ? { text: entry } : entry;
			let remaining = text;
			while (remaining.length > width) {
				const space = remaining.lastIndexOf(" ", width);
				const split = space > width / 2 ? space : width;
				wrapped.push(paint(remaining.slice(0, split), emphasis));
				remaining = remaining.slice(split).trimStart();
			}
			wrapped.push(paint(remaining, emphasis));
		}
		output.write(wrapped.join("\n") + (newline || !interactiveDisplay ? "\n" : ""));
		return wrapped.length;
	}

	return {
		write,
		prompt(view, handle) {
			if (cancelled) return Promise.reject(stop);
			return new Promise((resolve, reject) => {
				const draw = () => {
					erase();
					rows = write(view());
				};
				const cleanup = () => {
					input.off("keypress", keypress);
					output.off("resize", draw);
					rejectPrompt = undefined;
					erase();
				};
				const keypress = (text, key) => {
					try {
						if (key.name === "escape" || (key.ctrl && ["c", "d"].includes(key.name))) throw stop;
						const value = handle(text, key);
						if (value === undefined) draw();
						else {
							cleanup();
							resolve(value);
						}
					} catch (error) {
						cleanup();
						reject(error);
					}
				};
				rejectPrompt = error => {
					cleanup();
					reject(error);
				};
				input.on("keypress", keypress);
				output.on("resize", draw);
				draw();
			});
		},
		close() {
			erase();
			input.off("end", cancel);
			input.off("close", cancel);
			process.off("SIGINT", cancel);
			input.setRawMode(previousRawMode);
			input.pause();
		},
	};
}

function pick(screen, title, choices, { selected, searchable = false, required = false } = {}) {
	let cursor = 0;
	let filter = "";
	let error;
	const multiple = selected !== undefined;
	const matches = () => choices.filter(({ id, label }) =>
		!filter || (id + " " + label).toLowerCase().includes(filter.toLowerCase()));
	return screen.prompt(() => {
		const visible = matches();
		const limit = Math.min(8, Math.max(1, (process.stdout.rows || 24) - 8));
		const start = Math.min(Math.max(0, cursor - limit + 1), Math.max(0, visible.length - limit));
		const hint = multiple ? "Arrows move, Space toggles, Enter continues" : "Arrows move, Enter chooses";
		return [
			{ text: title, emphasis: "1" },
			hint,
			"Esc to cancel",
			...(searchable ? ["Filter > " + filter, "Type to filter. Backspace clears a letter."] : []),
			...visible.slice(start, start + limit).map(({ id, label }, index) => {
				const active = index + start === cursor;
				const checked = multiple && selected.has(id);
				return {
					text: (active ? "> " : "  ") + (multiple ? (checked ? "[x] " : "[ ] ") : "") + label,
					emphasis: active ? (checked ? "1;32" : "1;36") : (checked ? "32" : undefined),
				};
			}),
			...(visible.length ? [] : ["  No matches"]),
			...(visible.length > limit ? [`  ${start + 1}-${Math.min(start + limit, visible.length)} of ${visible.length}`] : []),
			...(multiple ? [`${selected.size} selected`] : []),
			...(error ? [error] : []),
		];
	}, (text, key) => {
		const visible = matches();
		const current = visible[cursor];
		if (key.name === "up") cursor = Math.max(0, cursor - 1);
		else if (key.name === "down") cursor = Math.min(Math.max(0, visible.length - 1), cursor + 1);
		else if (key.name === "home") cursor = 0;
		else if (key.name === "end") cursor = Math.max(0, visible.length - 1);
		else if (key.name === "space" && multiple) {
			if (current) {
				if (selected.has(current.id)) selected.delete(current.id);
				else selected.add(current.id);
			}
			error = undefined;
		} else if (key.name === "return" || key.name === "enter") {
			if (!multiple) return current?.id;
			if (!required || selected.size) return [...selected];
			error = "Select at least one option to continue.";
		} else if (searchable && key.name === "backspace") {
			filter = filter.slice(0, -1);
			cursor = 0;
		} else if (searchable && text && !key.ctrl && !key.meta) {
			filter = (filter + cleanInput(text)).slice(0, 50);
			cursor = 0;
		}
	});
}

const choice = (id, label) => ({ id, label });
const agentLabels = { codex: "Codex", claude: "Claude Code", cursor: "Cursor", other: "Other (AGENTS.md)" };
const components = [
	choice("starter", "React and Rust reference project"),
	choice("engine", "Workflow engine"),
	choice("skills", "Broccoli skills"),
];

function projectName(screen, root) {
	let name = "";
	let error;
	return screen.prompt(() => [
		{ text: "Name the new project", emphasis: "1" },
		"Use lowercase letters, digits and hyphens.",
		"Enter to continue, Esc to cancel",
		...(error ? [error] : []),
		"> " + name,
	], (text, key) => {
		if (key.name === "return" || key.name === "enter") {
			if (!/^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/.test(name)) error = "Enter a name such as garden-app.";
			else if (exists(join(root, name))) error = "That directory or file already exists. Choose another name.";
			else return name;
		} else {
			error = undefined;
			if (key.name === "backspace") name = name.slice(0, -1);
			else if (text && !key.ctrl && !key.meta) name = (name + cleanInput(text)).slice(0, 63);
		}
	});
}

// The wizard only builds arguments. Existing CLI commands own installation and validation.
export async function wizard({ root, skills, agents, existing = false }) {
	const screen = terminal(process.stdin, process.stdout);
	screen.write([{ text: "Broccoli setup", emphasis: "1" }, ""], true);
	try {
		const project = existing ? "current" : await pick(screen, "Where would you like to install Broccoli?", [
			choice("current", "Use the current directory"),
			choice("new", "Create a new project"),
		]);
		const name = project === "new" ? await projectName(screen, root) : undefined;
		const destination = name ? join(root, name) : root;
		const generated = !name && local(root, manifestPath);
		const prior = name ? undefined : generated ? JSON.parse(generated) : installed(root)?.data;
		const current = prior?.skills ?? "recommended";
		const options = name ? components : components.slice(1);
		const selected = new Set(options.map(item => item.id));
		if (prior?.engine === false) selected.delete("engine");
		if (current === "none") selected.delete("skills");
		if (prior) screen.write(["Update this installation", "Current components are preselected.", ""], true);
		let selectedSkills;
		while (true) {
			if (generated) {
				const mode = await pick(screen, "Generated project · keep workflow and starter", [
					choice("keep", "Keep current skills"),
					choice("change", "Choose skills"),
					choice("none", "Disable bundled skills"),
				]);
				if (mode !== "change") {
					selectedSkills = mode === "none" ? "none" : current;
					break;
				}
				selected.add("skills");
			} else await pick(screen, "Choose components", options, { selected, required: true });
			selectedSkills = "none";
			if (selected.has("skills")) {
				const custom = !["none","recommended"].includes(current);
				const mode = await pick(screen, "Choose skills", [
					...(custom ? [choice("keep", "Keep current skills")] : []),
					choice("recommended", `All recommended skills (${skills.length})`),
					choice("individual", "Choose individual skills"),
				]);
				if (mode === "keep") selectedSkills = current;
				else if (mode === "recommended") selectedSkills = mode;
				else {
					const ids = await pick(screen, "Select skills", skills.map(id => choice(id, id.replace(/^broccoli-/, ""))),
						{ selected: new Set(custom ? resolveSkills(skills, current) : []), searchable: true });
					selectedSkills = ids.join(",") || "none";
				}
			}
			if (!selected.has("starter") && !selected.has("engine") && selectedSkills === "none")
				screen.write(["Choose at least one skill or another component.", ""], true);
			else break;
		}

		const engine = selected.has("engine");
		const starter = selected.has("starter");
		let integrations;
		if (!name && !prior && engine) {
			integrations = await pick(screen, "Choose coding agents",
				supportedAgents.map(id => choice(id, agentLabels[id])),
				{ selected: new Set(agents?.length ? agents : ["codex"]), required: true });
		}
		const setup = starter && await pick(screen, "Set up the new project?", [
			choice("install", "Install the project dependencies"),
			choice("skip", "Skip dependency installation for now"),
		]) === "install";
		screen.write([
			{ text: prior ? "Review update" : "Review installation", emphasis: "1" },
			"  Location  " + safePath(destination),
			"  Engine    " + (prior ? engine ? "Enabled" : "Disabled" : engine ? "Install" : "Skip"),
			"  Starter   " + (generated ? "Keep existing app" : starter ? "React and Rust" : "Skip"),
			"  Skills    " + (selectedSkills === "recommended" ? `All recommended (${skills.length})`
				: selectedSkills === "none" ? (prior ? "Disabled" : "Skip") : selectedSkills.split(",").map(id => id.replace(/^broccoli-/, "")).join(", ")),
			...(integrations ? ["  Agents    " + integrations.map(id => agentLabels[id]).join(", ")] : []),
			...(starter ? ["  Setup     " + (setup ? "Install dependencies" : "Skip dependency installation")] : []),
			"",
		], true);
		const confirmed = await pick(screen, "Apply these selections?", [
			choice("install", prior ? "Update" : "Install"),
			choice("cancel", "Cancel"),
		]);
		if (confirmed === "cancel") throw stop;
		if (prior) {
			const update = ["update"];
			if (current !== selectedSkills) update.push("--skills", selectedSkills);
			if (engine !== (prior.engine !== false)) update.push(engine ? "--engine" : "--no-engine");
			return update;
		}
		const args = name ? ["create", name] : ["init", "--yes"];
		args.push("--skills", selectedSkills);
		if (!engine) args.push("--no-engine");
		if (name && !starter) args.push("--template", "none");
		if (starter && !setup) args.push("--no-install");
		if (integrations) args.push("--agents", integrations.join(","));
		return args;
	} catch (error) {
		if (error !== stop) throw error;
		screen.write(["Installation cancelled."], true);
		return null;
	} finally {
		screen.close();
	}
}
