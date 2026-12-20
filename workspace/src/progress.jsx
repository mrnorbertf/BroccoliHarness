import React from "react";
import { Button } from "@base-ui/react/button";
import { Status } from "./controls.jsx";
import { failureSummary } from "./pipeline.mjs";

export function Steps({ task, state }) {
	const { phase, blockedBy, checkFailed } = task.flow;
	if (!phase) return null;
	const separate =
		task.state === "integrate" ||
		(task.checkout && task.checkout !== state.project) ||
		(state.limit > 1 && task.state !== "done") ||
		task.messages.some(
			(m) => m.kind === "progress" && m.text.startsWith("Applied. Inspect the combined checkout"),
		);
	const steps = ["Agent", ...(separate ? ["Integrate"] : []), "Verify", "Review", "Done"];
	const current = steps.indexOf(phase);
	const problem =
		checkFailed ||
		blockedBy ||
		(["failed", "blocked", "stopped"].includes(task.state) && !task.flow.ready);
	return (
		<ol className="stage-track" aria-label="Task progress">
			{steps.map((name, i) => {
				const done = i < current || task.state === "done";
				return (
					<li
						key={name}
						aria-current={i === current ? "step" : undefined}
						className={done ? "complete" : i === current && problem ? "issue" : ""}
					>
						<span className="step-mark" aria-hidden="true">
							{done ? (
								<svg width="12" height="12" viewBox="0 0 12 12" fill="none">
									<path
										d="m2.5 6 2.25 2.25 4.75-5"
										stroke="currentColor"
										strokeWidth="1.6"
										strokeLinecap="round"
										strokeLinejoin="round"
									/>
								</svg>
							) : i === current && problem ? (
								"!"
							) : (
								i + 1
							)}
						</span>
						{done && <span className="sr-only">Completed </span>}
						{name}
					</li>
				);
			})}
		</ol>
	);
}

function guidance(task, state, owner) {
	const { ready, checkFailed } = task.flow;
	if (owner)
		return "Finish the task below to free this checkout. Your changes stay in their own folder.";
	if (checkFailed)
		return "Resume the agent to fix the issue. Retry checks to test the same files again.";
	if (ready) return "Review the changes below, then run the project checks.";
	switch (task.state) {
		case "running":
			return task.readOnly
				? "The agent can inspect files and answer questions."
				: "Message the agent during work. Use Revise brief to change the requirements.";
		case "integrate":
			return "Review the changes and apply them locally. Verification and acceptance come next.";
		case "verifying":
			return "Project checks are running. The result will appear here.";
		case "review":
			return "Checks passed. Review the changes and the report before accepting.";
		case "done":
			return "This task is complete.";
		case "starting":
			return "Preparing the agent and its working folder.";
		case "canceling":
			return "Waiting for the agent to stop. Existing changes will be kept.";
		case "queued":
			return task.waiting.length
				? "Waiting for prerequisites."
				: state.paused
					? "Resume the queue to start waiting tasks."
					: "Waiting for a free slot and checkout.";
		case "failed":
			return "Inspect the error before starting another agent run.";
		case "unknown":
			return "Check the process and files before confirming the previous run has stopped.";
		case "blocked":
			return (
				task.messages.findLast((m) => m.kind === "question")?.text || "Reply in Discussion to resume."
			);
		default:
			return task.reason;
	}
}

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
	retry: "Resume agent",
	verify: "Verify",
	accept: "Accept result",
	integrate: "Integrate",
	resolve: "Check process",
};

export function Decision({ task, session, preview, pick }) {
	const { state, disabled } = session;
	const { blockedBy, checkFailed, tracked } = task.flow;
	const owner = blockedBy && state.tasks.find((t) => t.id === blockedBy);
	const controls = (actions[task.state] || []).filter(
		(a) =>
			a !== "verify" || (!task.readOnly && task.stage === "verify" && task.checkout === state.project),
	);
	const failure = ["failed", "unknown"].includes(task.state);
	const hint = guidance(task, state, owner);
	return (
		<section className={tracked ? "decision" : "before-launch"} aria-label="Next action">
			{tracked && (
				<div className="decision-title" role="status">
					<Status task={task} />
					{task.state === "running" && task.stage && <small>{task.stage}</small>}
				</div>
			)}
			{failure && task.reason && <p className="diagnostic">{failureSummary(task.reason)}</p>}
			{hint && <p className="next-hint">{hint}</p>}
			{owner && (
				<div className="owner-line">
					<Button className="primary" onClick={() => pick(owner.id)}>
						Open {owner.id}
					</Button>
					<Status task={owner} />
				</div>
			)}
			{(task.eligible || controls.length > 0) && (
				<div className="flexline task-actions">
					{task.eligible && (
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
							className={
								i === 0 && !owner && action !== "withdraw" && action !== "stop" ? "primary" : ""
							}
							onClick={() => preview({ action, id: task.id }, [task])}
						>
							{checkFailed && action === "verify" ? "Retry checks" : names[action]}
						</Button>
					))}
				</div>
			)}
			{failure && task.reason && (
				<details>
					<summary>{checkFailed ? "Check output" : "Error details"}</summary>
					<pre>{task.reason}</pre>
				</details>
			)}
		</section>
	);
}

export function Evidence({ task, revision }) {
	const files = task.diff?.match(/^diff --git /gm)?.length;
	const partial = task.diff?.length >= 48000;
	return (
		<div className="evidence">
			{task.diff !== undefined && (
				<details key={task.version}>
					<summary>
						Changes
						{files
							? " · " + files + (partial ? "+" : "") + (files === 1 && !partial ? " file" : " files")
							: ""}
					</summary>
					<code>{task.checkout}</code>
					<small>Snapshot · {revision.slice(0, 12)}</small>
					{partial && <p className="warn">Partial diff. Inspect the full checkout before proceeding.</p>}
					{task.diff ? <pre>{task.diff}</pre> : <p>No diff available.</p>}
				</details>
			)}
			{task.report && (
				<details>
					<summary>Verification report</summary>
					<pre>{task.report}</pre>
				</details>
			)}
		</div>
	);
}
