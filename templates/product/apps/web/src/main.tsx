import { useState } from "react";
import { createRoot } from "react-dom/client";
import { Button } from "@/components/ui/button";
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
		<main className="grid min-h-dvh place-items-center bg-background px-6 text-foreground">
			<section className="w-full max-w-lg">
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
			</section>
		</main>
	);
}
const root = typeof document !== "undefined" && document.getElementById("root");
if (root) createRoot(root).render(<App />);
