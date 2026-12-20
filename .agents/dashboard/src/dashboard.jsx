import React, { useState, useEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { RadioGroup } from "@base-ui/react/radio-group";
import { Radio } from "@base-ui/react/radio";
import { Input } from "@base-ui/react/input";
import { Button } from "@base-ui/react/button";
import "./dashboard.css";

const statusNames = {
	active: "In progress",
	blocked: "Blocked",
	done: "Completed",
};
const stages = {
	discovery: "Discovery",
	requirements: "Requirements",
	design: "Design",
	implement: "Implementation",
	verify: "Verification",
	deliver: "Delivery",
	baseline: "Baseline",
	collect: "Data collection",
	compare: "Comparison",
	findings: "Findings",
	diagnose: "Diagnosis",
};
const actions = {
	start: "Start",
	pass: "Stage passed",
	back: "Back",
	reclassify: "Route changed",
	verify: "Verification",
	block: "Blocked",
	resume: "Resumed",
	work: "In progress",
	finish: "Completed",
	cancel: "Canceled",
	spawn: "Started",
	stop: "Turn ended",
	interrupt: "Interrupted",
	tool: "Call",
	return: "Response",
};
const routes = {
	feature: "Feature",
	bugfix: "Bug fix",
	research: "Research",
	improvement: "Improvement",
};
const time = (at) => new Date(at).toLocaleTimeString("en-GB");
const label = (role) =>
	role === "qa" ? "QA" : role ? role[0].toUpperCase() + role.slice(1) : "Agent";

const icons = {
	search: "M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0Zm-2 6 6 6",
	check: "M5 12l4 4L19 6",
	pause: "M9 6v12m6-12v12",
	progress: "M12 3a9 9 0 1 0 9 9M12 3v9h9",
	team: "M15 20v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M12 7a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0Zm4-3a3.5 3.5 0 0 1 0 7m1 3q5 .5 5 6",
	activity: "M2 12h5l3-8 4 16 3-8h5",
	layers: "M2 7l10-5 10 5-10 5L2 7Zm0 5 10 5 10-5M2 17l10 5 10-5",
	clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7v5l4 2",
	chevron: "M5 9l7 7 7-7",
};
function Icon({ name, size = 18 }) {
	return (
		<svg
			width={size}
			height={size}
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			strokeWidth="1.8"
			strokeLinecap="round"
			strokeLinejoin="round"
			aria-hidden="true"
		>
			<path d={icons[name]} />
		</svg>
	);
}

function useMonitor() {
	const [snapshot, setSnapshot] = useState(null);
	const [online, setOnline] = useState(null);
	const [now, setNow] = useState(Date.now);
	useEffect(() => {
		let timer,
			previous,
			stopped = false;
		async function poll() {
			try {
				const response = await fetch("/api/tasks", {
					signal: AbortSignal.timeout(4000),
				});
				if (!response.ok) throw new Error();
				const body = await response.text();
				if (stopped) return;
				if (body !== previous) {
					const data = JSON.parse(body);
					if (!Array.isArray(data.tasks) || !Array.isArray(data.errors))
						throw new Error();
					setSnapshot(data);
					previous = body;
				}
				setOnline(true);
			} catch {
				if (!stopped) setOnline(false);
			} finally {
				if (!stopped) timer = setTimeout(poll, 1000);
			}
		}
		poll();
		const clock = setInterval(() => setNow(Date.now()), 15000);
		return () => {
			stopped = true;
			clearTimeout(timer);
			clearInterval(clock);
		};
	}, []);
	return { snapshot, online, now };
}

function Header({ online }) {
	return (
		<header>
			<div className="shell flex items-center gap-3">
				<div className="brand flex items-center gap-2">
					<svg width="34" height="34" viewBox="0 0 36 36" aria-hidden="true">
						<rect width="36" height="36" rx="11" fill="currentColor" />
						<path
							d="M10 17l8 8 8-8M18 15v13"
							fill="none"
							stroke="var(--color-sprout)"
							strokeWidth="3.5"
							strokeLinecap="round"
						/>
						<g fill="var(--color-sprout)">
							<circle cx="11" cy="15" r="5.4" />
							<circle cx="18" cy="11" r="6" />
							<circle cx="25" cy="15" r="5.4" />
						</g>
					</svg>
					<strong>
						Broccoli<span>Harness</span>
					</strong>
				</div>
				<h1>Task monitor</h1>
				<span
					role="status"
					id="connection"
					className={online ? "online" : "offline"}
				>
					{online === null
						? "Connecting…"
						: online
							? "Connected"
							: "Disconnected · retrying…"}
				</span>
			</div>
		</header>
	);
}
function Segments({ name, options, value, onChange, disabled }) {
	return (
		<RadioGroup
			aria-label={name}
			className="segments"
			value={value}
			onValueChange={onChange}
			disabled={disabled}
		>
			{Object.entries(options).map(([key, title]) => (
				<Radio.Root key={key} value={key} className="segment">
					{title}
				</Radio.Root>
			))}
		</RadioGroup>
	);
}

function Badge({ state, children }) {
	return (
		<span className={"badge " + state}>
			<Icon
				size={14}
				name={
					state === "done"
						? "check"
						: state === "blocked"
							? "pause"
							: state === "idle"
								? "clock"
								: "progress"
				}
			/>
			{children ?? statusNames[state]}
		</span>
	);
}

const closed = (job) =>
	["cancel", "stop", "finish", "interrupt"].includes(job.action);
const stale = (job, now) => now - Date.parse(job.at) > 300000;
function TaskLink({ task, selected, choose, now }) {
	const { id, goal, stage, mode, crew, status } = task;
	const current = crew.filter((job) => !closed(job) && !stale(job, now));
	return (
		<a
			className="task"
			href={"#" + id}
			onClick={(event) => {
				if (
					!event.metaKey &&
					!event.ctrlKey &&
					!event.shiftKey &&
					!event.altKey
				)
					choose(id);
			}}
			aria-current={selected ? "true" : undefined}
		>
			<div className="flex items-center justify-between gap-2">
				<Badge state={status} />
				<span className="minor">{label(mode)}</span>
			</div>
			<strong className="line-clamp-3" title={goal}>
				{goal}
			</strong>
			<div className="flex items-center gap-2 text-muted text-xs">
				<span className="truncate font-mono">{id}</span>
				<span className="shrink-0">· {stages[stage]}</span>
			</div>
			{current.map((job) => (
				<p key={job.agent} className="truncate text-leaf text-xs mt-2">
					{label(job.role)} · {job.result || job.tool}
				</p>
			))}
		</a>
	);
}

function Summary({ task }) {
	const { stage, status, mode, route, id, goal, events } = task;
	const index = task.stages.findIndex((item) => item.name === stage);
	const passed = status === "done" ? task.stages.length : index;
	return (
		<section id="summary" className="panel">
			<div className="meta flex flex-wrap items-center gap-x-3 gap-y-2 text-muted text-sm">
				<Badge state={status} />
				<span>{routes[route]}</span>
				<span className="mode">{label(mode)}</span>
				<code className="text-xs">{id}</code>
			</div>
			<h2>{goal}</h2>
			<div className="route-title">
				Stages{" "}
				<span>
					Passed · {passed} of {task.stages.length}
				</span>
			</div>
			<ol className="track">
				{task.stages.map(({ name, role }, i) => {
					const current = i === index && status !== "done";
					const state = i < passed ? "passed" : current ? status : "waiting";
					return (
						<li
							key={name}
							className={state}
							aria-current={current ? "step" : undefined}
						>
							<span key={state} className="step">
								{i < passed ? (
									<Icon name="check" />
								) : state === "blocked" ? (
									<Icon name="pause" />
								) : (
									i + 1
								)}
							</span>
							<b>{stages[name]}</b>
							<small>{label(role)}</small>
						</li>
					);
				})}
			</ol>
			{status === "blocked" && (
				<div className="reason">
					<Icon name="pause" />
					{events.find((e) => !e.codex)?.result}
				</div>
			)}
		</section>
	);
}

function Crew({ task, now }) {
	return (
		<section className="panel">
			<h2 className="section-title">
				<Icon name="team" size={21} />
				Agents <span>{task.crew.length}</span>
			</h2>
			<div id="crew">
				{!task.crew.length && (
					<p className="hint">
						{task.status === "blocked"
							? "Work paused"
							: task.status === "done"
								? "All stages complete"
								: "Waiting for the first stage event"}
					</p>
				)}
				{task.crew.map((job) => {
					const name = label(job.role);
					const state = closed(job)
						? job.action === "finish"
							? "done"
							: "idle"
						: stale(job, now)
							? "idle"
							: "active";
					return (
						<article key={job.agent}>
							<div className="identity flex items-center gap-3">
								<span className="avatar" aria-hidden="true">
									{name.slice(0, 2)}
								</span>
								<div>
									<b>{name}</b>
									<code>{job.agent}</code>
								</div>
							</div>
							<div className="assignment" key={job.at}>
								{job.result || job.tool}
								{job.result && job.tool && <small>Codex · {job.tool}</small>}
							</div>
							<div className="job">
								<Badge state={state}>
									{closed(job)
										? actions[job.action]
										: state === "idle"
											? "No updates"
											: "In progress"}
								</Badge>
								<small>{time(job.at)}</small>
							</div>
						</article>
					);
				})}
			</div>
		</section>
	);
}

function Events({ task, source, setSource }) {
	const events = task.events.filter(
		(event) =>
			source === "all" || (event.codex ? "codex" : "workflow") === source,
	);
	return (
		<section className="panel">
			<div className="flex flex-wrap items-center justify-between gap-3">
				<h2 className="section-title">
					<Icon name="activity" size={21} />
					Event log
				</h2>
				<Segments
					name="Event source"
					options={{ all: "All", workflow: "Workflow", codex: "Codex" }}
					value={source}
					onChange={setSource}
				/>
			</div>
			{!events.length && <p className="hint">No events yet</p>}
			<ol id="events">
				{events.map((e) => (
					<li key={[e.at, e.agent, e.action, e.stage, e.codex].join("-")}>
						<time
							dateTime={e.at}
							title={new Date(e.at).toLocaleString("en-GB")}
						>
							{time(e.at)}
						</time>
						<div>
							<div className="event-title">
								<b>{Object.hasOwn(actions, e.action) ? actions[e.action] : e.action}</b>
								{[
									Object.hasOwn(stages, e.stage) ? stages[e.stage] : e.stage,
									e.role && label(e.role),
									e.agent,
									e.codex && "Codex",
								]
									.filter(Boolean)
									.map((text, i) => (
										<span key={i}>{text}</span>
									))}
							</div>
							<p>{e.result}</p>
						</div>
					</li>
				))}
			</ol>
		</section>
	);
}

function App() {
	const { snapshot, online, now } = useMonitor();
	const [selection, choose] = useState(location.hash.slice(1));
	const [search, setSearch] = useState("");
	const [filter, setFilter] = useState("all");
	const [source, setSource] = useState("all");
	const input = useRef(null);
	const picker = useRef(null);
	const [expanded, setExpanded] = useState(false);
	function selectTask(id) {
		choose(id);
		if (expanded) {
			setExpanded(false);
			picker.current?.focus();
		}
	}
	useEffect(() => {
		const sync = () => choose(location.hash.slice(1));
		window.addEventListener("hashchange", sync);
		return () => window.removeEventListener("hashchange", sync);
	}, []);
	const tasks = (snapshot?.tasks ?? []).filter(
		(task) =>
			(filter === "all" || task.status === filter) &&
			(task.id + " " + task.goal)
				.toLowerCase()
				.includes(search.toLowerCase().trim()),
	);
	const current = tasks.find((task) => task.id === selection) ?? tasks[0];
	useEffect(() => {
		if (!selection && current) choose(current.id);
	}, [selection, current]);
	const noMatch = !current && !!snapshot?.tasks.length;
	function reset() {
		setFilter("all");
		setSearch("");
		input.current.focus();
	}
	return (
		<>
			<Header online={online} />
			<div className="shell layout">
				<aside>
					<h2 className="section-title">
						<Icon name="layers" size={21} />
						Tasks <span>{tasks.length}</span>
					</h2>
					<label className="search">
						<Icon name="search" />
						<Input
							type="search"
							ref={input}
							aria-label="Search tasks"
							placeholder="Task title or ID"
							value={search}
							onChange={(event) => setSearch(event.target.value)}
						/>
					</label>
					<Segments
						name="Task status"
						options={{
							all: "All",
							active: "In progress",
							blocked: "Blocked",
							done: "Done",
						}}
						value={filter}
						onChange={setFilter}
						disabled={!snapshot}
					/>
					{snapshot?.errors.length > 0 && (
						<p className="reason" role="alert">
							Read error · {snapshot.errors.join(", ")}
						</p>
					)}
					{tasks.length > 1 && (
						<Button
							ref={picker}
							className="picker"
							aria-controls="tasks"
							aria-expanded={expanded}
							onClick={() => setExpanded(!expanded)}
						>
							{expanded ? "Hide list" : "Select task"}
							<Icon name="chevron" />
						</Button>
					)}
					<nav aria-label="Tasks" id="tasks" data-expanded={expanded}>
						{tasks.map((task) => (
							<TaskLink
								key={task.id}
								task={task}
								selected={current === task}
								choose={selectTask}
								now={now}
							/>
						))}
					</nav>
				</aside>
				<main>
					{current ? (
						<div id="detail" key={current.id}>
							<Summary task={current} />
							<Crew task={current} now={now} />
							<Events task={current} source={source} setSource={setSource} />
						</div>
					) : (
						<section className="panel" id="empty">
							<Icon name="layers" size={32} />
							<h2>
								{!snapshot
									? online === false
										? "Waiting for connection"
										: "Loading tasks…"
									: noMatch
										? "No matching tasks"
										: "No tasks yet"}
							</h2>
							{noMatch ? (
								<Button onClick={reset}>Reset filters</Button>
							) : (
								snapshot && (
									<code>pnpm workflow start demo feature "My task"</code>
								)
							)}
						</section>
					)}
				</main>
			</div>
		</>
	);
}
createRoot(document.getElementById("root")).render(<App />);
