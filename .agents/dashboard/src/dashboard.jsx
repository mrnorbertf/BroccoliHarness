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
	wait: "Pending",
	idle: "No updates",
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
	search: (
		<>
			<circle cx="10.5" cy="10.5" r="7.5" />
			<path d="m16 16 5 5" />
		</>
	),
	pane: (
		<>
			<rect x="2.5" y="4" width="19" height="16" rx="3" />
			<path d="M9 4v16" />
		</>
	),
	moon: <path d="M20.8 13a9 9 0 1 1-9.8-9.8 7.8 7.8 0 0 0 9.8 9.8Z" />,
	sun: (
		<>
			<circle cx="12" cy="12" r="4" />
			<path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5" />
		</>
	),
	done: (
		<>
			<circle cx="12" cy="12" r="9" />
			<path d="m8 12 2.7 2.7L16 9.5" />
		</>
	),
	active: (
		<>
			<circle cx="12" cy="12" r="9" />
			<path fill="currentColor" stroke="none" d="M12 6a6 6 0 0 1 0 12Z" />
		</>
	),
	wait: <circle cx="12" cy="12" r="8.7" strokeDasharray="2 3" opacity=".75" />,
	blocked: (
		<>
			<circle cx="12" cy="12" r="9" />
			<path d="M10 9v6m4-6v6" />
		</>
	),
	tick: <path d="m5 12 4.5 4.5L19 7" />,

	filter: (
		<path d="M3 6h10m4 0h4M3 17h4m4 0h10M13 4v4M11 15v4M7 15v4M17 4v4M13 4h4v4h-4zM7 15h4v4H7z" />
	),
	close: <path d="M6 6l12 12M6 18 18 6" />,
	idle: (
		<>
			<circle cx="12" cy="12" r="9" />
			<path d="M12 7v5l3 2" />
		</>
	),
};
function Icon({ name, className }) {
	return (
		<svg
			className={className}
			viewBox="0 0 24 24"
			fill="none"
			stroke="currentColor"
			strokeWidth="1.7"
			strokeLinecap="round"
			strokeLinejoin="round"
			aria-hidden="true"
		>
			{icons[name]}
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

function ThemeSwitch({ light, setLight }) {
	const next = light ? "dark" : "light";
	const title = "Switch to " + next + " theme";
	function toggle() {
		setLight(!light);
		try {
			localStorage.setItem("broccoli.monitor.theme", next);
		} catch {
			// Storage can be disabled. The current tab still supports both themes.
		}
	}
	return (
		<Button
			className="theme-switch"
			title={title}
			aria-label={title}
			onClick={toggle}
		>
			<Icon name={light ? "moon" : "sun"} />
		</Button>
	);
}

function Segments({ name, options, value, onChange }) {
	return (
		<RadioGroup
			aria-label={name}
			className="segments"
			value={value}
			onValueChange={onChange}
		>
			{Object.entries(options).map(([key, title]) => (
				<Radio.Root key={key} value={key} className="segment">
					{title}
				</Radio.Root>
			))}
		</RadioGroup>
	);
}

const closed = (job) =>
	["cancel", "stop", "finish", "interrupt"].includes(job.action);
const stale = (job, now) => now - Date.parse(job.at) > 300000;

function TaskRail({
	tasks,
	selected,
	pick,
	search,
	setSearch,
	filter,
	setFilter,
	input,
	close,
	errors,
	reset,
	noMatch,
	hasDebt,
}) {
	const [showFilters, setShowFilters] = useState(false);
	return (
		<aside id="rail" aria-label="Task list">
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
					Broccoli<span>Harness</span>
				</div>
				<Button id="dismiss" aria-label="Close tasks" onClick={close}>
					<Icon name="close" />
				</Button>
			</div>
			<div className="find">
				<label>
					<Icon name="search" />
					<Input
						type="search"
						aria-label="Search tasks"
						aria-keyshortcuts="/"
						ref={input}
						placeholder="Search tasks"
						value={search}
						onChange={(e) => setSearch(e.target.value)}
					/>
					<kbd aria-hidden="true">/</kbd>
				</label>
				<Button
					aria-label="Filter tasks"
					title="Filter tasks"
					aria-expanded={showFilters}
					className={filter === "all" ? "" : "filtered"}
					onClick={() => setShowFilters(!showFilters)}
				>
					<Icon name="filter" />
				</Button>
			</div>
			{showFilters && (
				<Segments
					name="Task status"
					options={{
						all: "All",
						active: "In progress",
						blocked: "Blocked",
						done: "Done",
						...((hasDebt || filter === "debt") && { debt: "Acceptance debt" }),
					}}
					value={filter}
					onChange={setFilter}
				/>
			)}
			<ReadErrors errors={errors} />
			{noMatch && <EmptySearch reset={reset} />}
			<nav aria-label="Tasks">
				{[
					["Open", task => !task.acceptanceDebt && task.status !== "done"],
					["Completed", task => task.status === "done" && !task.acceptanceDebt],
					["Acceptance debt", task => Boolean(task.acceptanceDebt)],
				].map(([group, includes]) => {
					const rows = tasks.filter(includes);
					if (!rows.length) return null;
					return (
						<div className="group" key={group}>
							<h2>{group}</h2>
							{rows.map(({ id, status, goal, acceptanceDebt }) => (
								<a
									key={id}
									className={"link " + status}
									href={"#" + id}
									title={statusNames[status] + " · " + id}
									aria-current={selected === id ? "page" : undefined}
									onClick={(event) => {
										if (
											!event.metaKey &&
											!event.ctrlKey &&
											!event.shiftKey &&
											!event.altKey
										)
											pick(id);
									}}
								>
									<Icon name={status} />
									<span>
										<span className="sr-only">{statusNames[status]} </span>
										{goal}
										{acceptanceDebt && <span className="debt-reason">{acceptanceDebt}</span>}
									</span>
								</a>
							))}
						</div>
					);
				})}
			</nav>
		</aside>
	);
}

function ReadErrors({ errors }) {
	return errors?.length ? (
		<p className="hold" role="alert">
			Read error · {errors.join(", ")}
		</p>
	) : null;
}

function EmptySearch({ reset }) {
	return (
		<div className="no-match">
			<p role="status">No matching tasks</p>
			<Button onClick={reset}>Reset filters</Button>
		</div>
	);
}

function Evidence({ job, past = false, showVisit = false }) {
	const main = job.agent === "lead";
	if (!job.roles) return <div className="evidence">{label(job.role)}</div>;
	const roles = job.roles.filter(role => role !== job.agent);
	const context = main
		? job.chat ? "Main chat " + job.chat : "Main chat · context unknown"
		: job.chat ? "Parent chat " + job.chat : "Context unknown";
	return (
		<div className="evidence">
			{showVisit && <span>Attempt {job.visit}</span>}
			{past && <code>{job.agent}</code>}
			{roles.length > 0 && <span>{roles.map(label).join(" / ")}</span>}
			<span>{context}</span>
			<span>{job.models.join(" / ") || "Model unknown"}</span>
			{main ? (
				<span>{job.observed ? "Codex observed" : "Workflow only"}</span>
			) : (
				<span className={job.confirmed ? "confirmed" : "unconfirmed"}>
					{job.confirmed ? "Subagent · Launch confirmed by Codex" : "Subagent · Launch unconfirmed"}
				</span>
			)}
			{past && job.action === "cancel" && <span>Canceled</span>}
		</div>
	);
}

const participantKey = (job) => JSON.stringify([job.visit, job.chat, job.agent]);

function PastWork({ participants, state }) {
	const past = participants.filter(job => !job.current);
	const latest = past.at(-1)?.visit;
	const visible = state === "active" || state === "wait" ? [] :
		past.filter(job => job.visit === latest);
	const previous = past.filter(job => !visible.includes(job));
	const hadSubagent = previous.some(job => job.agent !== "lead");
	return (
		<>
			{visible.map(job => <Evidence key={participantKey(job)} job={job} past showVisit={latest > 1} />)}
			{!past.length && state === "done" && <div className="evidence">No participant recorded</div>}
			{previous.length > 0 && (
				<details className="prior">
					<summary>
						Earlier work · {previous.length} {previous.length === 1 ? "record" : "records"}
						{hadSubagent && " · Includes subagent assignments"}
					</summary>
					{previous.map(job => <Evidence key={participantKey(job)} job={job} past showVisit />)}
				</details>
			)}
		</>
	);
}

function Crew({ crew, now }) {
	if (!crew.length)
		return <p className="hint">Waiting for the first stage event</p>;
	return (
		<div id="crew" aria-label="Agents" role="group">
			{crew
				.toSorted((a, b) => Number(closed(a)) - Number(closed(b)))
				.map((job) => {
					const state = closed(job)
						? job.action === "finish"
							? "done"
							: "idle"
						: stale(job, now)
							? "idle"
							: "active";
					const status = closed(job) ? actions[job.action] : statusNames[state];
					return (
						<article
							key={participantKey(job)}
							className={job.agent.length > 10 ? "job long-id" : "job"}
						>
							<div className="who" title={status + " · " + label(job.role)}>
								<Icon
									name={state === "done" ? "tick" : state}
									className={state}
								/>
								<span className="sr-only">{status} </span>
								<code>{job.agent}</code>
							</div>
							<p key={job.at}>
								{state === "idle" && <span className="muted">{status} · </span>}
								{job.result || job.tool}
								{job.result && job.tool && job.tool !== "Subagent started" && (
									<small className="block muted">Codex · {job.tool}</small>
								)}
							</p>
							<time dateTime={job.at}>{time(job.at)}</time>
							<Evidence job={job} />
						</article>
					);
				})}
		</div>
	);
}

function elapsed(milliseconds) {
	if (milliseconds < 1000) return milliseconds + " ms";
	const seconds = Math.round(milliseconds / 1000);
	const minutes = Math.floor(seconds / 60);
	return (minutes ? minutes + "m " : "") + seconds % 60 + "s";
}

function VerificationTiming({ run, timing }) {
	const reused = run.steps.filter(step => step.status === "reused").length;
	const level = run.level === "full" ? "Full CI" : "Focused checks";
	return (
		<details className="prior verification-timing">
			<summary>Verification timing · {elapsed(run.durationMs)}{reused > 0 && " · " + reused + " reused"}</summary>
			{timing?.implementationMs !== undefined && (
				<p>Development stage elapsed · {elapsed(timing.implementationMs)}</p>
			)}
			{timing?.attempts > 1 && (
				<p>Recorded verification time · {elapsed(timing.verificationMs)} across {timing.attempts} attempts</p>
			)}
			{run.sourceDurationMs !== undefined && <p>Original focused run · {elapsed(run.sourceDurationMs)}</p>}
			<p>{level}{run.reason && " · " + run.reason}</p>
			{run.steps.length > 0 && (
				<ul aria-label="Verification steps">
					{run.steps.map(({ name, status, durationMs }, index) => (
						<li key={index}>
							<span>{name}</span>
							<span className={status === "failed" ? "hold" : undefined}>
								{label(status)} · {elapsed(durationMs)}
							</span>
						</li>
					))}
				</ul>
			)}
		</details>
	);
}

function Workflow({ task, now }) {
	const stage = task.needsReverification && task.stages.some(stage => stage.name === "verify")
		? "verify"
		: task.stage;
	const active =
		task.status === "done"
			? task.stages.length
			: task.stages.findIndex((s) => s.name === stage);
	return (
		<ol aria-label="Stages">
			{task.stages.map(({ name, role, participants }, i) => {
				const state = i < active ? "done" : i > active ? "wait" : task.status;
				return (
					<li
						className={"step " + state}
						key={name}
						aria-current={i === active ? "step" : undefined}
					>
						<div className="pin" key={state}>
							<Icon name={state} />
						</div>
						<div className="row">
							<div>
								<span className="sr-only">{statusNames[state]} </span>
								{stages[name] ?? name}
							</div>
							<span>Planned · {label(role)}</span>
						</div>
						{state === "active" && (
							<Crew crew={task.crew} now={now} />
						)}
						{participants && <PastWork participants={participants} state={state} />}
						{name === "verify" && task.timing?.latest && (
							<VerificationTiming run={task.timing.latest} timing={task.timing} />
						)}
						{state === "blocked" && !task.needsReverification && (
							<p className="hint hold">
								{task.events.find((e) => !e.codex)?.result}
							</p>
						)}
					</li>
				);
			})}
		</ol>
	);
}

function Detail({ task, now }) {
	const [activity, setActivity] = useState(false);
	const [source, setSource] = useState("all");
	return (
		<section id="summary">
			<h1>{task.goal}</h1>
			<div className="byline">
				<span className={task.status}>
					<Icon name={task.status} />
					{statusNames[task.status]}
				</span>
				<i>·</i>
				{routes[task.route]}
				<i>·</i>
				{label(task.mode)}{task.size && " · " + label(task.size)}
				<i>·</i>
				{!task.execution ? "Restart the monitor for execution details" : (
					<span>
						{task.execution.chats > 0 && (task.execution.chats === 1
							? "1 chat · " : task.execution.chats + " chats · ")}
						{task.execution.reported
							? task.execution.confirmed + " of " + task.execution.reported + " subagent IDs confirmed"
							: "No subagents recorded"}
					</span>
				)}
			</div>
			{task.acceptanceDebt && (
				<section className="acceptance-debt" aria-labelledby="acceptance-debt-title">
					<h2 id="acceptance-debt-title">Acceptance debt</h2>
					<p>{task.acceptanceDebt}</p>
				</section>
			)}
			<div className="titlebar">
				<Button aria-pressed={!activity} onClick={() => setActivity(false)}>
					Workflow
				</Button>
				<Button aria-pressed={activity} onClick={() => setActivity(true)}>
					Activity
				</Button>
			</div>
			{activity ? (
				<Events task={task} source={source} setSource={setSource} />
			) : (
				<Workflow task={task} now={now} />
			)}
		</section>
	);
}

function Events({ task, source, setSource }) {
	const events = task.events.filter(
		(event) =>
			source === "all" || (event.codex ? "codex" : "workflow") === source,
	);
	return (
		<section aria-label="Activity">
			<Segments
				name="Event source"
				options={{ all: "All", workflow: "Workflow", codex: "Codex" }}
				value={source}
				onChange={setSource}
			/>
			{!events.length && <p className="hint">No events yet</p>}
			{!events.length && source === "codex" && (
				<p className="hint">
					No Codex events in the last 100 entries. Check project hooks and the
					active session. Workflow assignments alone cannot confirm a launch.
				</p>
			)}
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
								<b>
									{Object.hasOwn(actions, e.action)
										? actions[e.action]
										: e.action}
								</b>
								{[
									Object.hasOwn(stages, e.stage) ? stages[e.stage] : e.stage,
									e.role && label(e.role),
									e.agent,
									e.chat && "Chat " + e.chat,
									e.model,
									e.codex && "Codex",
								]
									.filter(Boolean)
									.map((text, i) => (
										<span key={i}>{text}</span>
									))}
							</div>
							<p>{e.result}</p>
							{e.verification && <VerificationTiming run={e.verification} />}
						</div>
					</li>
				))}
			</ol>
		</section>
	);
}

const mobile = window.matchMedia("(max-width: 860px)");

function App() {
	const [light, setLight] = useState(() => {
		try {
			return localStorage.getItem("broccoli.monitor.theme") !== "dark";
		} catch {
			return true;
		}
	});
	const { snapshot, online, now } = useMonitor();
	const [selection, choose] = useState(location.hash.slice(1));
	const [search, setSearch] = useState("");
	const [filter, setFilter] = useState("all");
	const input = useRef(null);
	const picker = useRef(null);
	const [open, setOpen] = useState(() => !mobile.matches);
	const focusAfterToggle = useRef(false);
	function showSearch() {
		if (open) input.current?.focus();
		else {
			focusAfterToggle.current = true;
			setOpen(true);
		}
	}
	function dismiss() {
		focusAfterToggle.current = true;
		setOpen(false);
	}
	useEffect(() => {
		if (focusAfterToggle.current) (open ? input : picker).current?.focus();
		focusAfterToggle.current = false;
	}, [open]);
	useEffect(() => {
		function resize() {
			setOpen(!mobile.matches);
		}
		function sync() {
			choose(location.hash.slice(1));
		}
		mobile.addEventListener("change", resize);
		window.addEventListener("hashchange", sync);
		return () => {
			mobile.removeEventListener("change", resize);
			window.removeEventListener("hashchange", sync);
		};
	}, []);
	useEffect(() => {
		function key(event) {
			if (event.key === "Escape" && open && mobile.matches) {
				dismiss();
			}
			if (
				event.key === "/" &&
				event.target !== input.current &&
				!event.ctrlKey &&
				!event.metaKey &&
				!event.altKey
			) {
				event.preventDefault();
				showSearch();
			}
		}
		window.addEventListener("keydown", key);
		return () => window.removeEventListener("keydown", key);
	}, [open]);
	function selectTask(id) {
		choose(id);
		if (mobile.matches) dismiss();
	}
	const query = search.toLowerCase().trim();
	const tasks = (snapshot?.tasks ?? []).filter(
		(task) =>
			(filter === "all" || (filter === "debt" ? task.acceptanceDebt : task.status === filter)) &&
			(task.id + " " + task.goal).toLowerCase().includes(query),
	);
	const current = tasks.find((task) => task.id === selection) ?? tasks[0];
	useEffect(() => {
		if (!selection && current) choose(current.id);
	}, [selection, current]);
	const noMatch = !current && !!snapshot?.tasks.length;
	function reset() {
		setFilter("all");
		setSearch("");
		showSearch();
	}
	return (
		<div
			className="monitor"
			data-theme={light ? "light" : "dark"}
			data-open={open}
		>
			<TaskRail
				tasks={tasks}
				hasDebt={snapshot?.tasks.some(task => task.acceptanceDebt)}
				selected={current?.id}
				pick={selectTask}
				search={search}
				setSearch={setSearch}
				filter={filter}
				setFilter={setFilter}
				input={input}
				close={dismiss}
				errors={snapshot?.errors}
				reset={reset}
				noMatch={noMatch && open}
			/>
			<main>
				<header>
					<div className="left">
						<Button
							ref={picker}
							aria-label="Toggle tasks"
							title="Toggle tasks"
							aria-controls="rail"
							aria-expanded={open}
							onClick={() => (open ? dismiss() : showSearch())}
						>
							<Icon name="pane" />
						</Button>
						Tasks
						{current && (
							<>
								<span className="divider">/</span>
								<code title={current.id}>{current.id}</code>
							</>
						)}
					</div>
					<div className="right">
						<span
							id="connection"
							role="status"
							className={
								online === null ? "pending" : online ? "online" : "offline"
							}
						>
							{online === null
								? "Connecting…"
								: online
									? "Connected"
									: "Disconnected · retrying…"}
						</span>
						<ThemeSwitch light={light} setLight={setLight} />
					</div>
				</header>
				{!open && <ReadErrors errors={snapshot?.errors} />}
				{current ? (
					<Detail key={current.id} task={current} now={now} />
				) : (
					<section id="empty">
						{noMatch ? (
							!open && <EmptySearch reset={reset} />
						) : (
							<>
								<h1>
									{!snapshot
										? online === false
											? "Waiting for connection"
											: "Loading tasks…"
										: "No tasks yet"}
								</h1>
								{snapshot && (
									<code>node .agents/scripts/workflow.mjs start demo feature "My task"</code>
								)}
							</>
						)}
					</section>
				)}
			</main>
		</div>
	);
}
createRoot(document.getElementById("root")).render(<App />);
