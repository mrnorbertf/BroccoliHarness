import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { Button } from "@base-ui/react/button";
import { Input } from "@base-ui/react/input";
import { RadioGroup } from "@base-ui/react/radio-group";
import { Radio } from "@base-ui/react/radio";
import { useSession } from "./session";
import { Status, Theme, Confirmation, selectable } from "./controls";
import { attention } from "./pipeline.mjs";
import { Task } from "./task";
import "./workspace.css";

function Mark() {
	return (
		<div className="brand">
			<svg viewBox="0 0 28 30" fill="currentColor" aria-hidden="true">
				<path d="M14 1a7 7 0 0 0-6.8 5.5A6.6 6.6 0 1 0 9 19.4l2.4 3.4V29h5.2v-6.2l2.4-3.4a6.6 6.6 0 1 0 1.8-12.9A7 7 0 0 0 14 1Z" />
				<path
					d="M14 23v-9m0 8-6-8m6 8 6-8"
					fill="none"
					stroke="var(--color-rail)"
					strokeWidth="1.8"
					strokeLinecap="round"
				/>
			</svg>
			<div>
				Broccoli<span>Workspace</span>
			</div>
		</div>
	);
}

function Queue({ session }) {
	const { state, disabled, act } = session;
	const reserved = state.tasks.some(
		(t) => !["backlog", "waiting", "manual", "manualBlocked", "done"].includes(t.state),
	);
	return (
		<div className="queue-bar">
			<label>
				Parallel{" "}
				<select
					value={state.limit}
					aria-label="Parallel tasks"
					title={
						reserved ? "Finish or withdraw work before changing slots." : "Maximum simultaneous tasks"
					}
					disabled={disabled || reserved}
					onChange={(e) => act({ action: "limit", limit: Number(e.target.value) })}
				>
					{[1, 2, 3, 4, 5].map((n) => (
						<option key={n}>{n}</option>
					))}
				</select>
			</label>
			<Button onClick={() => act({ action: state.paused ? "resume" : "pause" })} disabled={disabled}>
				{state.paused ? "Resume queue" : "Pause queue"}
			</Button>
		</div>
	);
}

function Rail({ session, pick, task, search, query, changeQuery, preview, theme, setTheme }) {
	const { state, disabled } = session;
	const [filter, setFilter] = useState("All");
	const [selection, setSelection] = useState([]);
	useEffect(() => {
		setSelection((old) => {
			const kept = old.filter((id) => state.tasks.some((t) => t.id === id && selectable(t)));
			return kept.length === old.length ? old : kept;
		});
	}, [state.revision]);
	const tasks = state.tasks;
	const groups = {
		All: tasks,
		Pipeline: tasks.filter((t) => t.flow.tracked),
		Inbox: tasks.filter(attention),
	};
	const q = query.trim().toLowerCase();
	const rows = groups[filter].filter((t) => (t.id + " " + t.title).toLowerCase().includes(q));
	const grouped = ["Needs attention", "In progress", "Waiting", "Backlog", "Completed"]
		.map((name) => ({ name, list: rows.filter((t) => t.flow.group === name) }))
		.filter(({ list }) => list.length);
	const selected = tasks.filter((t) => selection.includes(t.id) && selectable(t));
	const available = rows.filter(selectable);
	const all = available.length > 0 && available.every((t) => selection.includes(t.id));
	function select(ids, add) {
		setSelection((list) =>
			add ? [...new Set([...list, ...ids])] : list.filter((i) => !ids.includes(i)),
		);
	}
	function reset() {
		changeQuery("");
		setFilter("All");
		search.current.focus();
	}
	return (
		<aside aria-label="Tasks">
			<div className="rail-header">
				<div className="flexline">
					<Mark />
					<div className="mobile">
						<Theme {...{ theme, setTheme }} />
					</div>
				</div>
				<div className="mobile">
					<p className="workspace-name">
						{state.project.split("/").pop()} · {state.agent}
					</p>
					<Queue session={session} />
				</div>
				<label className="find">
					<svg
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						strokeWidth="1.75"
						aria-hidden="true"
					>
						<circle cx="10.5" cy="10.5" r="7.5" />
						<path d="m16 16 5 5" />
					</svg>
					<Input
						type="search"
						aria-label="Search tasks"
						aria-keyshortcuts="/"
						placeholder="Search tasks"
						ref={search}
						value={query}
						onChange={(e) => changeQuery(e.target.value)}
					/>
					<kbd>/</kbd>
				</label>
				<RadioGroup
					aria-label="Task filter"
					className="segments"
					value={filter}
					onValueChange={setFilter}
				>
					{Object.entries(groups).map(([key, list]) => (
						<Radio.Root key={key} value={key} className="segment">
							{key} <span>{list.length}</span>
						</Radio.Root>
					))}
				</RadioGroup>
				{state.canWrite && available.length > 0 && (
					<label className="pick-all">
						<input
							type="checkbox"
							checked={all}
							disabled={!available.length || disabled}
							onChange={(e) =>
								select(
									available.map((t) => t.id),
									e.target.checked,
								)
							}
						/>
						Select available · {available.length}
					</label>
				)}
			</div>
			<div className="task-list">
				{grouped.map(({ name, list }) => (
					<section key={name} aria-label={name}>
						<h2>
							{name} <span>{list.length}</span>
						</h2>
						{list.map((t) => (
							<div className="task-row" key={t.id} data-current={task?.id === t.id}>
								{state.canWrite && selectable(t) && (
									<label>
										<input
											type="checkbox"
											aria-label={"Select " + t.id}
											disabled={disabled || !selectable(t)}
											checked={selectable(t) && selection.includes(t.id)}
											onChange={(e) => select([t.id], e.target.checked)}
										/>
									</label>
								)}
								<Button
									className="open-task"
									aria-current={task?.id === t.id ? "true" : undefined}
									onClick={() => pick(t.id)}
								>
									<span className="truncate">{t.title}</span>
									<span className="meta">
										<Status task={t} />
										<code>{t.id}</code>
									</span>
								</Button>
							</div>
						))}
					</section>
				))}
				{!rows.length && (
					<div className="no-match">
						{!tasks.length
							? "No tasks in this project."
							: q
								? "No matching tasks."
								: filter === "Pipeline"
									? "Start a task from All to track it here."
									: "Nothing needs your attention."}{" "}
						{tasks.length > 0 && <Button onClick={reset}>Show all</Button>}
					</div>
				)}
			</div>
			{selected.length > 0 && (
				<div className="selection flexline">
					<Button
						className="primary"
						disabled={disabled}
						onClick={() =>
							preview({ action: "start", ids: selected.map((t) => t.id) }, selected, () =>
								setSelection([]),
							)
						}
					>
						Preview selected · {selected.length}
					</Button>
					<Button onClick={() => setSelection([])}>Clear</Button>
				</div>
			)}
		</aside>
	);
}

function App() {
	const session = useSession();
	const { state, disconnected, error, notice, busy } = session;
	const [theme, setTheme] = useState(() => {
		try {
			return localStorage.getItem("broccoli.workspace.theme") === "dark" ? "dark" : "light";
		} catch {
			return "light";
		}
	});
	const [id, setId] = useState(null);
	const [query, changeQuery] = useState("");
	const [drafts, setDrafts] = useState({});
	const [dialog, setDialog] = useState(null);
	const [detail, setDetail] = useState(false);
	const search = useRef(null),
		picker = useRef(null);
	const task =
		state?.tasks.find((t) => t.id === id) ||
		state?.tasks.find((t) => t.flow.group === "Needs attention") ||
		state?.tasks.find((t) => t.flow.tracked && t.state !== "done") ||
		state?.tasks[0];
	useEffect(() => {
		if (task && task.id !== id) setId(task.id);
	}, [task?.id, id]);
	function update(change) {
		setDrafts((old) => ({ ...old, [task.id]: { ...old[task.id], ...change } }));
	}
	// A quick second keyboard action can move focus before the next frame.
	function restoreFocus(fn) {
		const previous = document.activeElement;
		requestAnimationFrame(() => {
			if (document.activeElement === previous || document.activeElement === document.body) fn();
		});
	}
	function pick(next) {
		setId(next);
		setDetail(true);
		restoreFocus(() => {
			picker.current?.focus();
			window.scrollTo(0, 0);
		});
	}
	function preview(intent, items, done) {
		const opener = document.activeElement;
		const close = () => {
			setDialog(null);
			restoreFocus(() => {
				if (opener?.isConnected && !opener.disabled) opener.focus();
				else (detail ? picker : search).current?.focus();
			});
		};
		setDialog({
			intent,
			items,
			source: state,
			revision: state.revision,
			onClose: close,
			onSuccess: () => {
				done?.();
				close();
				if (intent.action === "start") pick(intent.ids[0]);
			},
		});
	}
	function showList() {
		setDetail(false);
		restoreFocus(() => search.current?.focus());
	}
	useEffect(() => {
		function key(e) {
			if (dialog || e.metaKey || e.ctrlKey || e.altKey) return;
			if (e.key === "/" && !["INPUT", "TEXTAREA", "SELECT"].includes(e.target.tagName)) {
				e.preventDefault();
				showList();
			}
			if (e.key === "Escape" && matchMedia("(max-width: 860px)").matches) {
				if (detail) showList();
				else if (task) pick(task.id);
			}
		}
		window.addEventListener("keydown", key);
		return () => window.removeEventListener("keydown", key);
	}, [dialog, detail, task?.id]);
	const warning =
		disconnected || error || state?.warning || (!state?.canWrite && state ? "View only" : "");
	return (
		<div className="monitor workspace" data-theme={theme} data-detail={detail}>
			{warning && (
				<div role="alert" className="banner">
					{warning}
					{disconnected && <Button onClick={session.refresh}>Reconnect</Button>}
				</div>
			)}
			<div role="status" className={!busy && notice?.visible ? "integration-toast" : "sr-only"}>
				{busy ? "Working…" : notice?.text}
			</div>
			{state ? (
				<div className="split">
					<Rail {...{ session, pick, task, search, query, changeQuery, preview, theme, setTheme }} />
					<main>
						<div className="toolbar">
							<Button className="mobile" aria-label="Show tasks" onClick={showList} ref={picker}>
								← Tasks
							</Button>
							<span title={state.project} className="project">
								{state.project.split("/").pop()} <span className="desktop">· {state.version}</span>
							</span>
							<span className="agent">
								{state.agent}
								{state.paused ? " · Paused" : ""}
							</span>
							<div className="desktop">
								<Queue session={session} />
							</div>
							<Theme {...{ theme, setTheme }} />
						</div>
						{task ? (
							<div className="reading">
								<Task
									key={task.id}
									{...{ task, session, preview, pick, update }}
									draft={drafts[task.id] || {}}
								/>
							</div>
						) : (
							<p className="reading">No tasks yet. Add a goal to the project roadmap.</p>
						)}
					</main>
					{dialog && (
						<Confirmation
							preview={dialog}
							pick={pick}
							onClose={dialog.onClose}
							onSuccess={dialog.onSuccess}
							session={session}
						/>
					)}
				</div>
			) : (
				!warning && <p className="reading">Connecting to the workspace…</p>
			)}
		</div>
	);
}
createRoot(document.getElementById("root")).render(<App />);
