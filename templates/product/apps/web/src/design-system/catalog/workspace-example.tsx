import { type FormEvent, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Status, TextField } from "../controls";
import { sceneTitle, titleLimit } from "./scene";

type Scene = {
	id: number;
	title: string;
	details: string;
	ready: boolean;
};

const examples: Scene[] = [
	{
		id: 1,
		title: "The train arrives",
		details: "Exterior · Morning",
		ready: true,
	},
	{
		id: 2,
		title: "A letter on the platform",
		details: "Exterior · Continuous",
		ready: false,
	},
];

export function WorkspaceExample() {
	const [title, setTitle] = useState("");
	const [added, setAdded] = useState<string[]>([]);
	const [error, setError] = useState("");
	const [status, setStatus] = useState("");
	const [revision, setRevision] = useState(0);
	const input = useRef<HTMLInputElement>(null);
	const scenes: Scene[] = [
		...examples,
		...added.map((scene, index) => ({
			id: examples.length + index + 1,
			title: scene,
			details: "Location and time to be set",
			ready: false,
		})),
	];
	function addScene(event: FormEvent<HTMLFormElement>) {
		event.preventDefault();
		const value = sceneTitle(title);
		if (!value) {
			setStatus("");
			setError("Enter a scene title.");
			input.current?.focus();
			return;
		}
		setError("");
		setAdded((current) => [...current, value]);
		setTitle("");
		setStatus(`${value} added.`);
		setRevision((current) => current + 1);
	}

	return (
		<article className="ds-example" aria-labelledby="example-title">
			<header className="ds-project-heading">
				<div>
					<p className="ds-meta">Short film</p>
					<h3 id="example-title">The last train</h3>
				</div>
				<Status tone="ready">Sample project</Status>
			</header>
			<div className="ds-project-body">
				<div className="ds-scene-board">
					<h4>Scene outline</h4>
					<ol className="ds-scene-list">
						{scenes.map((scene) => {
							const isNew = added.length > 0 && scene.id === scenes.length;
							return (
								<li className="ds-scene" key={scene.id}>
									<span aria-hidden="true" className="ds-scene-number">
										{String(scene.id).padStart(2, "0")}
									</span>
									<span
										className="ds-scene-label"
										data-arrival={isNew || undefined}
										key={isNew ? revision : 0}
									>
										<strong>{scene.title}</strong>
										<small>{scene.details}</small>
									</span>
									<Status tone={scene.ready ? "ready" : "neutral"}>
										{scene.ready ? "Ready" : "Draft"}
									</Status>
								</li>
							);
						})}
					</ol>
				</div>
				<div className="ds-submission">
					<form onSubmit={addScene} noValidate>
						<TextField
							id="scene-title"
							label="Scene title"
							hint="Name the next scene in the outline."
							error={error}
							ref={input}
							value={title}
							required
							maxLength={titleLimit}
							placeholder="Rooftop at dusk"
							onChange={(event) => {
								setTitle(event.target.value);
								if (error) setError("");
							}}
						/>
						<Button type="submit" size="lg">
							Add scene
						</Button>
					</form>
					<p id="scene-status" className="ds-save-status" role="status">
						{status}
					</p>
					<Button
						type="button"
						variant="outline"
						size="lg"
						disabled={!added.length}
						onClick={() => setRevision((current) => current + 1)}
					>
						Replay transition
					</Button>
					<p className="ds-demo-note">Preview changes reset when you reload.</p>
				</div>
			</div>
		</article>
	);
}
