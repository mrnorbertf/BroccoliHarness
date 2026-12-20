import { pipeline } from "./pipeline.mjs";
import { useEffect, useRef, useState } from "react";

function sessionToken() {
	const token = location.hash.slice(1);
	if (token) history.replaceState(null, "", location.pathname);
	try {
		if (token) sessionStorage.setItem("broccoli.workspace", token);
		return sessionStorage.getItem("broccoli.workspace");
	} catch {
		return token;
	}
}

const token = sessionToken();
const headers = { Authorization: "Bearer " + token };

function snapshot(data) {
	if (
		data &&
		typeof data.project === "string" &&
		typeof data.revision === "string" &&
		typeof data.canWrite === "boolean" &&
		Array.isArray(data.tasks) &&
		data.tasks.every(
			(t) =>
				t &&
				typeof t.id === "string" &&
				typeof t.title === "string" &&
				(t.brief == null || typeof t.brief === "string") &&
				(t.reason == null || typeof t.reason === "string") &&
				(t.events == null || Array.isArray(t.events)) &&
				Array.isArray(t.messages) &&
				Array.isArray(t.runs) &&
				Array.isArray(t.waiting) &&
				t.messages.every((m) => m && typeof m.text === "string") &&
				t.runs.every((r) => r && typeof r.state === "string"),
		)
	)
		return { ...data, tasks: pipeline(data) };
	throw new Error("Invalid workspace response");
}

export function useSession() {
	const [state, setState] = useState(null);
	const [disconnected, setDisconnected] = useState("");
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState("");
	const [notice, setNotice] = useState(null);
	useEffect(() => {
		if (!notice || busy) return;
		const timer = setTimeout(() => setNotice(null), notice.visible ? 6000 : 2800);
		return () => clearTimeout(timer);
	}, [notice, busy]);
	const pending = useRef(false);
	const generation = useRef(0);
	const retry = useRef(null);

	async function refresh() {
		const ticket = ++generation.current;
		try {
			if (!token) throw new Error("Open the private URL printed by the workspace command.");
			const res = await fetch("/api/state", {
				headers,
				cache: "no-store",
				signal: AbortSignal.timeout(10000),
			});
			if (res.status === 401 || res.status === 403)
				throw new Error("This session has expired. Open the latest workspace URL.");
			if (!res.ok) throw new Error("Disconnected");
			const data = snapshot(await res.json());
			if (ticket === generation.current) {
				setState(data);
				setDisconnected("");
			}
		} catch (e) {
			if (ticket === generation.current)
				setDisconnected(
					e instanceof TypeError || e instanceof DOMException ? "Disconnected" : e.message,
				);
		}
	}
	useEffect(() => {
		let timer,
			disposed = false;
		async function poll() {
			if (!pending.current) await refresh();
			if (!disposed) timer = setTimeout(poll, 1500);
		}
		poll();
		return () => {
			disposed = true;
			clearTimeout(timer);
			generation.current++;
		};
	}, []);

	async function act(intent) {
		if (!state?.canWrite || pending.current || disconnected) return false;
		pending.current = true;
		generation.current++;
		setBusy(true);
		setError("");
		setNotice(null);
		// After a lost response replay the same envelope, including the original revision.
		const key = JSON.stringify(intent);
		const payload =
			retry.current?.key === key
				? retry.current.payload
				: { revision: state.revision, ...intent, requestId: crypto.randomUUID() };
		try {
			const res = await fetch("/api/action", {
				method: "POST",
				headers: { ...headers, "Content-Type": "application/json" },
				body: JSON.stringify(payload),
				signal: AbortSignal.timeout(30000),
			});
			const result = await res.json();
			if (!res.ok || result?.ok !== true) {
				retry.current = null;
				setError(
					typeof result?.error === "string"
						? result.error
						: "Action unavailable. Check the latest status.",
				);
				return false;
			}
			retry.current = null;
			setNotice(
				intent.action === "integrate"
					? { visible: true, text: `Integrated ${intent.id}. Review the changes, then select Verify.` }
					: { text: "Updated" + (intent.id ? " · " + intent.id : "") },
			);
			return true;
		} catch {
			retry.current = { key, payload };
			setError("No confirmation received. Check the refreshed status before trying again.");
			return false;
		} finally {
			await refresh();
			pending.current = false;
			setBusy(false);
		}
	}
	const disabled = busy || !!disconnected || !state?.canWrite;
	return { state, disconnected, error, busy, disabled, act, refresh, notice };
}
