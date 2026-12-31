import { useState } from "react";
import { createRoot } from "react-dom/client";
import { Button, CatalogPage, Workspace } from "@/design-system";
import { product } from "../../../package.json";
import { isReady } from "./health";
import "./style.css";

export function App() {
	const [state, setState] = useState("Ready to check");
	const pending = state === "Checking…";
	async function check() {
		setState("Checking…");
		try {
			const response = await fetch("/api/health", {
				signal: AbortSignal.timeout(5000),
			});
			if (!response.ok || !isReady(await response.json())) throw new Error();
			setState("API available");
		} catch {
			setState("No response from the project. Check pnpm api.");
		}
	}
	return (
		<Workspace>
			<p className="font-mono text-xs tracking-widest uppercase">
				Broccoli / local build
			</p>
			<h1 className="mt-4 text-5xl font-semibold tracking-tight wrap-anywhere">
				{product}
			</h1>
			<div className="mt-10 flex flex-wrap items-center gap-5 border-t border-border pt-6">
				<Button
					onClick={check}
					disabled={pending}
					focusableWhenDisabled
					size="lg"
				>
					Check API
				</Button>
				<p role="status">{state}</p>
			</div>
			<a
				className="mt-4 inline-flex min-h-11 items-center rounded-sm text-sm underline underline-offset-4 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ring"
				href="/?catalog"
			>
				Design system
			</a>
		</Workspace>
	);
}
const root = typeof document !== "undefined" && document.getElementById("root");
if (root) {
	const catalog = new URLSearchParams(window.location.search).has("catalog");
	createRoot(root).render(
		catalog ? <CatalogPage product={product} /> : <App />,
	);
}
