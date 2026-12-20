import React, { useRef, useState, useEffect } from "react";
import { Button } from "@base-ui/react/button";

export const label = (s) => (s ? s[0].toUpperCase() + s.slice(1) : "");
export const selectable = (t) => t.eligible;
export function Status({ task }) {
	const style = task.flow.blockedBy ? "waiting" : task.flow.ready ? "ready" : task.state;
	return (
		<span className={"status " + style}>
			<i aria-hidden="true" />
			{task.flow.title}
		</span>
	);
}
export function Theme({ theme, setTheme }) {
	const light = theme === "light";
	const name = "Switch to " + (light ? "dark" : "light") + " theme";
	return (
		<Button
			aria-label={name}
			title={name}
			className="icon-button"
			onClick={() => {
				const next = light ? "dark" : "light";
				setTheme(next);
				try {
					localStorage.setItem("broccoli.workspace.theme", next);
				} catch {}
			}}
		>
			<svg
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				strokeWidth="1.7"
				strokeLinecap="round"
				aria-hidden="true"
			>
				{light ? (
					<path d="M20.8 13a9 9 0 1 1-9.8-9.8 7.8 7.8 0 0 0 9.8 9.8Z" />
				) : (
					<>
						<circle cx="12" cy="12" r="4" />
						<path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5" />
					</>
				)}
			</svg>
		</Button>
	);
}

const confirms = {
	withdraw: [
		"Withdraw task?",
		"Confirm withdrawal",
		"Remove this reservation and keep existing edits. Use the project CLI to continue manually.",
	],
	start: ["Start selected work", "Confirm start"],
	revise: [
		"Change the brief",
		"Apply revision",
		"Stop the current attempt and replace the roadmap criterion with this text. It will be visible in Git. Previous checks expire.",
	],
	accept: [
		"Accept this result?",
		"Confirm acceptance",
		"Mark this version done and release eligible dependents. This does not commit or publish the changes.",
	],
	integrate: [
		"Integrate changes?",
		"Confirm integration",
		"Apply these changes locally. Next, review the changes and run Verify. Other tasks can integrate after this one is accepted.",
	],
	resolve: [
		"Confirm the previous process stopped?",
		"Confirm stopped",
		"Only confirm after checking that the previous process has stopped. A second writer could overwrite your work.",
	],
	retry: [
		"Resume the agent?",
		"Resume agent",
		"Start another agent run with the existing task and edits. Send the agent any instructions it needs while it works.",
	],
	stop: [
		"Stop this task?",
		"Confirm stop",
		"Keep edits and conversation history. Tasks depending on this one will wait.",
	],
	verify: [
		"Run project checks?",
		"Verify candidate",
		"Review the diff and checkout first. Verification runs project scripts outside the agent sandbox with your local permissions.",
	],
};

function Access({ state, readOnly }) {
	return (
		<div className="explain">
			<b>
				{state.agent} · Solo · {state.budgetMinutes} min per attempt
			</b>
			<p>
				{state.agent === "Demo"
					? "Simulation only. No project files will change."
					: (readOnly ? "Read-only inspection. " : "Workspace write access. ") +
						"Project content and messages may be sent to your configured provider."}
			</p>
		</div>
	);
}

export function Confirmation({ preview, session, onClose, onSuccess, pick }) {
	const { state, disabled, busy, act, error, disconnected } = session;
	const { intent, items, revision, source } = preview;
	const { action } = intent;
	const [title, confirm, description] = confirms[action];
	const [task] = items;
	const [route, setRoute] = useState("feature");
	const [readOnly, setReadOnly] = useState(Boolean(source.manual));
	const [ui, setUi] = useState(false);
	const dialog = useRef(null);
	const [attempted, setAttempted] = useState(false);
	useEffect(() => {
		const el = dialog.current;
		el.showModal();
		return () => el.close();
	}, []);
	const stale = revision !== state.revision;
	const blocker = action === "integrate" && state.tasks.find((t) => t.id === task.id)?.flow.blockedBy;
	const waiting = items.filter((t) => t.waiting.length).length;
	const active = source.tasks.filter((t) =>
		["running", "starting", "verifying", "canceling", "unknown"].includes(t.state),
	).length;
	const held = source.tasks.some(
		(t) =>
			!t.readOnly &&
			["review", "unknown", "failed", "blocked", "stopped"].includes(t.state) &&
			(t.checkout === source.project || t.state === "unknown"),
	);
	const available = source.paused || (held && !readOnly) ? 0 : Math.max(0, source.limit - active);
	const queued = source.tasks.filter((t) => t.state === "queued" && !t.waiting.length).length;
	const now = Math.min(items.length - waiting, Math.max(0, available - queued));
	const earlier =
		task.route === "bugfix"
			? "Diagnosis"
			: task.route === "feature" && task.stage !== "discovery"
				? "Requirements"
				: "Discovery";
	const dependents = source.tasks.filter((t) => t.after?.includes(task.id));
	async function submit() {
		setAttempted(true);
		const request =
			action === "start" ? { ...intent, route, mode: "solo", readOnly, ui: ui && !readOnly } : intent;
		if (await act({ ...request, revision })) onSuccess();
	}
	return (
		<dialog
			ref={dialog}
			aria-labelledby="confirm-title"
			onCancel={(e) => {
				e.preventDefault();
				if (!busy) onClose();
			}}
		>
			<div className="dialog-body">
				<h2 id="confirm-title">{title}</h2>
				{action !== "integrate" && <code>{task.checkout || source.project}</code>}
				{action === "start" ? (
					<>
						<p>
							{items.length} selected · {now} ready to start · {items.length - waiting - now} in queue ·{" "}
							{waiting} waiting on dependencies
						</p>
						{source.limit > 1 && !readOnly && (
							<p>Each writer uses a separate Git worktree. The current checkout must be clean.</p>
						)}
						{source.paused && <p className="warn">The queue is paused. New work will wait.</p>}
						<ol className="preview-list">
							{items.map((t) => (
								<li key={t.id}>
									<code>{t.id}</code>
									<p>{t.brief || t.title}</p>
									{t.waiting.length > 0 && <p className="warn">After {t.waiting.join(", ")}</p>}
								</li>
							))}
						</ol>
						<div className="flexline">
							<label>
								Route{" "}
								<select value={route} onChange={(e) => setRoute(e.target.value)} disabled={busy}>
									<option value="feature">Feature</option>
									<option value="bugfix">Bug fix</option>
									<option value="improvement">Improvement</option>
								</select>
							</label>
							<label>
								<input
									type="checkbox"
									checked={readOnly}
									onChange={(e) => setReadOnly(e.target.checked)}
									disabled={busy || Boolean(source.manual)}
								/>{" "}
								Read-only inspection
							</label>
						</div>
						{source.manual ? (
							<p className="warn">The CLI owns {source.manual}. Use a free checkout for changes.</p>
						) : (
							!readOnly && (
								<label>
									<input
										type="checkbox"
										checked={ui}
										onChange={(e) => setUi(e.target.checked)}
										disabled={busy}
									/>{" "}
									Includes web UI (design and browser checks)
								</label>
							)
						)}
						<Access state={source} readOnly={readOnly} />
					</>
				) : (
					<>
						<p>
							<b>
								{task.id} · v{task.version}
							</b>
						</p>
						{action === "integrate" ? (
							<details>
								<summary>Task brief and source folder</summary>
								<p className="preserve">{task.brief || task.title}</p>
								<code>{task.checkout}</code>
							</details>
						) : (
							<p className="preserve">{task.brief || task.title}</p>
						)}
						{action === "accept" && <small>Workspace snapshot · {revision.slice(0, 12)}</small>}
						{action === "integrate" && (
							<p>
								Destination · <code>{source.project}</code>
							</p>
						)}
						{action === "revise" && (
							<>
								<h3>Proposed · v{task.version + 1}</h3>
								<p className="preserve">{intent.text}</p>
								{task.stage && (
									<p>
										{label(task.stage)} → {earlier}
									</p>
								)}
								{dependents.length > 0 && (
									<p>Dependent tasks · {dependents.map((t) => t.id).join(", ")}</p>
								)}
							</>
						)}
						<p>{description}</p>
						{(action === "retry" || action === "revise") && (
							<Access state={source} readOnly={task.readOnly} />
						)}
					</>
				)}
				{blocker ? (
					<p className="warn" role="alert">
						Finish {blocker} before integrating this task.
					</p>
				) : (
					stale && (
						<p className="warn" role="alert">
							The project changed. Close and preview again.
						</p>
					)
				)}
				{disconnected && <p role="alert">{disconnected}</p>}
				{attempted && error && (
					<p className="warn" role="alert">
						{error}
					</p>
				)}
			</div>
			<div className="dialog-actions flexline">
				<Button disabled={busy} onClick={onClose}>
					Cancel
				</Button>
				{blocker ? (
					<Button
						className="primary"
						disabled={busy}
						onClick={() => {
							onClose();
							pick(blocker);
						}}
					>
						Open {blocker}
					</Button>
				) : (
					<Button className="primary" disabled={disabled || stale} onClick={submit}>
						{busy ? "Working…" : confirm}
					</Button>
				)}
			</div>
		</dialog>
	);
}
