import { Button } from "@base-ui/react/button";
import { useState } from "react";
import { createRoot } from "react-dom/client";
import { product } from "../../../package.json";
import { isReady } from "./health";
import "./style.css";

function App() {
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
		<main className="grid min-h-dvh place-items-center bg-paper px-6 text-leaf">
			<section className="w-full max-w-lg">
				<p className="font-mono text-xs tracking-widest uppercase">
					Broccoli / local build
				</p>
				<h1 className="mt-4 text-5xl font-semibold tracking-tight wrap-anywhere">
					{product}
				</h1>
				<div className="mt-10 flex flex-wrap items-center gap-5 border-t border-leaf/20 pt-6">
					<Button
						onClick={check}
						disabled={pending}
						focusableWhenDisabled
						className="cursor-pointer rounded-lg bg-leaf px-5 py-3 font-medium text-white hover:not-data-disabled:bg-green-900 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-leaf data-disabled:cursor-wait data-disabled:bg-leaf/90"
					>
						Check API
					</Button>
					<p role="status">{state}</p>
				</div>
			</section>
		</main>
	);
}
const root = document.getElementById("root");
if (root) createRoot(root).render(<App />);
