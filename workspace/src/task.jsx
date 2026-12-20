import React, { useState } from "react";
import { Button } from "@base-ui/react/button";
import { Status, label, selectable } from "./controls.jsx";

const actions = {
	running: ["stop"],
	starting: ["stop"],
	queued: ["withdraw"],
	unknown: ["resolve"],
	stopped: ["verify", "retry", "withdraw"],
	failed: ["retry", "verify", "withdraw"],
	blocked: ["withdraw"],
	review: ["accept"],
	integrate: ["integrate", "withdraw"],
};
const names = {
	stop: "Stop",
	withdraw: "Withdraw",
	retry: "Retry",
	verify: "Verify",
	accept: "Accept result",
	integrate: "Integrate",
	resolve: "Check process",
};
const kinds = {
	note: "Private note",
	message: "You",
	reply: "Agent",
	question: "Agent question",
	answer: "Your answer",
	error: "Error",
	progress: "Activity",
	revision: "Revision",
};
const captions = {
	message: "Send message",
	note: "Save note",
	answer: "Send answer",
	revise: "Preview revision",
};
const hints = {
	message: "Sent to the active agent. A message does not change the approved brief.",
	note: "Only in this workspace. The agent will not receive this note.",
	answer: "Send your answer to resume the blocked task.",
	revise: "Replace the full brief. Review the change before applying.",
};
const eligibleKinds = (task) => [
	...(task.state === "running" ? ["message"] : []),
	...(task.state === "blocked" ? ["answer"] : []),
	"note",
	...(["running", "review", "stopped", "failed", "blocked", "integrate"].includes(task.state) &&
	task.stage &&
	!task.readOnly
		? ["revise"]
		: []),
];
function time(value) {
	if (!value) return null;
	const date = new Date(value);
	return (
		<time dateTime={String(value)} title={date.toLocaleString()}>
			{date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}
		</time>
	);
}

function Composer({ task, draft, update, session, preview }) {
	const { disabled, act, state } = session;
	const options = eligibleKinds(task);
	const kind = options.includes(draft.kind) ? draft.kind : options[0];
	const value = draft[kind] ?? "";
	const clear = () => update({ [kind]: "" });
	async function submit(e) {
		e.preventDefault();
		if (disabled || !value.trim()) return;
		const request = {
			action: kind,
			id: task.id,
			text: value.trim(),
			...(kind === "message" && task.runs.length ? { runId: task.runs.at(-1).id } : {}),
		};
		if (kind === "revise") preview(request, [task], clear);
		else if (await act(request)) clear();
	}
	return (
		<form className="compose" onSubmit={submit}>
			<div className="flexline">
				<select
					aria-label="Message type"
					value={kind}
					disabled={disabled}
					onChange={(e) => update({ kind: e.target.value })}
				>
					{options.map((k) => (
						<option value={k} key={k}>
							{
								{
									message: "Message agent",
									answer: "Answer question",
									note: "Private note",
									revise: "Revise brief",
								}[k]
							}
						</option>
					))}
				</select>
				{kind === "revise" && !value && (
					<Button
						type="button"
						className="text-action"
						onClick={() => update({ revise: task.brief || task.title })}
					>
						Copy current brief
					</Button>
				)}
			</div>
			<textarea
				maxLength={8000}
				aria-label="Message text"
				aria-describedby="composer-hint"
				disabled={session.busy}
				rows={kind === "revise" ? 5 : 3}
				placeholder={
					{
						message: "Ask a question or clarify the task…",
						note: "Write a private note…",
						answer: "Reply to the question…",
						revise: "Enter the complete new brief…",
					}[kind]
				}
				value={value}
				onChange={(e) => update({ [kind]: e.target.value })}
			/>
			<div className="send-line">
				<small id="composer-hint">
					{hints[kind]}
					{state.agent !== "Demo" && kind !== "note" ? " Your provider may process this text." : ""}
				</small>
				<Button type="submit" disabled={disabled || !value.trim()} className="primary">
					{captions[kind]}
				</Button>
			</div>
		</form>
	);
}

export function Task({ task, session, draft, update, preview, pick }) {
	const { state, disabled } = session;
	const [view, setView] = useState(task.state === "manualBlocked" ? "workflow" : "thread");
	const review =
		["review", "integrate"].includes(task.state) ||
		(task.state === "stopped" && task.stage === "verify");
	const longTitle = task.title.length > 105;
	const brief = task.brief || task.title;
	const messages = task.messages;
	const lastQuestion = messages.findLast((m) => m.kind === "question");
	const owner = task.state === "integrate" && state.tasks.find(
		(t) => t.id !== task.id && t.checkout === state.project && t.stage && !t.readOnly && t.state !== "done",
	);
	const controls = (actions[task.state] || []).filter(
		(a) =>
			a !== "verify" || (!task.readOnly && task.stage === "verify" && task.checkout === state.project),
	);
	return (
		<article className="task-detail">
			<div className="flexline metadata">
				<Status task={task} project={state.project} />
				<span>{task.section}</span>
				{task.route && <span>{label(task.route)}</span>}
				{task.mode && <span>{label(task.mode)}</span>}
				{task.stage && <span>{label(task.stage)}</span>}
				<span>v{task.version}</span>
				{task.readOnly && <span>Read only</span>}
			</div>
			<h1>{longTitle ? task.id : task.title}</h1>
			{longTitle && <p>{task.title}</p>}
			{brief !== task.title && (
				<div className="brief">
					<h3>Current brief</h3>
					<p className="preserve">{brief}</p>
				</div>
			)}
			{task.reason && <p className="reason">{task.reason}</p>}
			{task.after?.length > 0 && (
				<div className="flexline dependencies">
					Depends on
					{task.after.map((id) => (
						<Button
							className="text-action"
							key={id}
							onClick={() => pick(id)}
							disabled={!state.tasks.some((t) => t.id === id)}
						>
							{id} · {task.waiting.includes(id) ? "waiting" : "done"}
						</Button>
					))}
				</div>
			)}
			{task.state === "blocked" && lastQuestion && <p className="warn preserve">{lastQuestion.text}</p>}
			{owner && (
				<div className="brief">
					<p>Integration is waiting for another task in this checkout.</p>
					<div className="flexline">
						<Button onClick={() => pick(owner.id)}>Open {owner.id}</Button>
						<Status task={owner} project={state.project} />
					</div>
				</div>
			)}
			{review && (
				<div className="brief">
					<h3>
						{task.state === "review"
							? "Review candidate"
							: task.state === "stopped"
								? "Review before verification"
								: "Review before integration"}
					</h3>
					{task.checkout && <code>{task.checkout}</code>}
					<small>Snapshot · {state.revision.slice(0, 12)}</small>
					{task.diff ? <pre>{task.diff}</pre> : <p>No diff available.</p>}
					{task.diff?.length >= 48000 && (
						<p className="warn">Partial diff. Inspect the full checkout before proceeding.</p>
					)}
					{task.report && (
						<details>
							<summary>Verification report</summary>
							<pre>{task.report}</pre>
						</details>
					)}
				</div>
			)}
			<div className="flexline task-actions">
				{selectable(task) && (
					<Button
						className="primary"
						disabled={disabled}
						onClick={() => preview({ action: "start", ids: [task.id] }, [task])}
					>
						Preview start
					</Button>
				)}
				{controls.map((action, i) => (
					<Button
						key={action}
						disabled={disabled || (action === "integrate" && Boolean(owner))}
						className={i === 0 && action !== "withdraw" && action !== "stop" ? "primary" : ""}
						onClick={() => preview({ action, id: task.id }, [task])}
					>
						{names[action]}
					</Button>
				))}
			</div>
			<div className="views">
				<Button aria-pressed={view === "thread"} onClick={() => setView("thread")}>
					Discussion <span>{messages.length}</span>
				</Button>
				<Button aria-pressed={view === "runs"} onClick={() => setView("runs")}>
					Runs <span>{task.runs.length}</span>
				</Button>
				{task.events?.length > 0 && (
					<Button aria-pressed={view === "workflow"} onClick={() => setView("workflow")}>
						Workflow
					</Button>
				)}
			</div>
			{view === "workflow" ? (
				<ol className="messages" aria-label="Workflow history">
					{task.events
						?.slice()
						.reverse()
						.map((item, i) => (
							<li key={i}>
								<div className="flexline">
									<b>
										{label(item.stage)} · {label(item.action)}
									</b>
									{time(item.at)}
								</div>
								{item.agent && (
									<code>
										{item.agent} · {item.role}
									</code>
								)}
								<p className="preserve">{item.result}</p>
							</li>
						))}
				</ol>
			) : view === "thread" ? (
				<>
					{messages.length ? (
						<ol
							className="messages"
							aria-label="Discussion"
							aria-live="polite"
							aria-relevant="additions"
						>
							{messages.map((m) => (
								<li key={m.id} className={m.kind === "error" ? "warn" : ""}>
									<div className="flexline">
										<b>{kinds[m.kind] || label(m.kind)}</b>
										{m.status && <small>{label(m.status)}</small>}
										{time(m.at)}
									</div>
									<p className="preserve">{m.text}</p>
								</li>
							))}
						</ol>
					) : (
						<p className="empty-state">
							No messages yet.
							{task.state !== "running" && " Live messaging is available during a run."}
						</p>
					)}
					{state.canWrite && <Composer {...{ task, draft, update, session, preview }} />}
				</>
			) : (
				<>
					{task.checkout && (
						<p>
							<code>{task.checkout}</code>
						</p>
					)}
					{task.runs.length ? (
						<ol className="runs">
							{task.runs
								.slice()
								.reverse()
								.map((run) => (
									<li key={run.id}>
										<div className="flexline">
											<b>{label(run.state)}</b>
											<small>v{run.version}</small>
											{time(run.at)}
										</div>
										<code>{run.id}</code>
									</li>
								))}
						</ol>
					) : (
						<p className="empty-state">No runs recorded.</p>
					)}
					{task.report && !review && (
						<details>
							<summary>Workflow report</summary>
							<pre>{task.report}</pre>
						</details>
					)}
					{task.diff && !review && (
						<details>
							<summary>Changes</summary>
							<pre>{task.diff}</pre>
						</details>
					)}
				</>
			)}
		</article>
	);
}
