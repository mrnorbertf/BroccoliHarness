import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Status, TextField } from "../controls";
import { Section, StudioLayout } from "../layout";
import { WorkspaceExample } from "./workspace-example";

const colors = [
	{ token: "background", label: "Canvas" },
	{ token: "card", label: "Surface" },
	{ token: "foreground", label: "Text" },
	{ token: "primary", label: "Action" },
] as const;

export function CatalogPage({ product }: { product: string }) {
	const [theme, setTheme] = useState<"paper" | "dusk">("paper");

	return (
		<div className="ds-catalog" data-theme={theme}>
			<StudioLayout
				header={
					<div className="ds-masthead-inner">
						<a href="/" className="ds-project-link">
							{product}
						</a>
						<fieldset className="ds-theme-switch" aria-label="Preview theme">
							{(["paper", "dusk"] as const).map((value) => (
								<Button
									key={value}
									type="button"
									variant={theme === value ? "default" : "ghost"}
									aria-pressed={theme === value}
									onClick={() => setTheme(value)}
								>
									{value === "paper" ? "Paper" : "Dusk"}
								</Button>
							))}
						</fieldset>
					</div>
				}
				navigation={
					<ul>
						<li>
							<a href="#workspace">Page template</a>
						</li>
						<li>
							<a href="#components">Components</a>
						</li>
						<li>
							<a href="#tokens">Tokens</a>
						</li>
					</ul>
				}
			>
				<header className="ds-intro">
					<p className="ds-meta">Project reference</p>
					<h1>Design system</h1>
					<p>Explore the parts of a page, then try them together.</p>
				</header>

				<Section id="workspace" title="Document workspace">
					<WorkspaceExample />
				</Section>

				<Section id="components" title="Components">
					<div className="ds-components">
						<div className="ds-specimen">
							<h3>Actions</h3>
							<div className="ds-specimen-items">
								<Button type="button" size="lg">
									Primary
								</Button>
								<Button type="button" size="lg" variant="outline">
									Secondary
								</Button>
								<Button
									type="button"
									size="lg"
									disabled
									focusableWhenDisabled
									aria-busy="true"
								>
									Saving…
								</Button>
							</div>
						</div>
						<div className="ds-specimen">
							<h3>Field with error</h3>
							<TextField
								id="specimen-field"
								label="Project name"
								error="Enter a project name."
								readOnly
							/>
						</div>
						<div className="ds-specimen">
							<h3>Status</h3>
							<div className="ds-specimen-items">
								<Status>Draft</Status>
								<Status tone="ready">Ready</Status>
								<Status tone="warning">Needs review</Status>
							</div>
						</div>
					</div>
				</Section>

				<Section id="tokens" title="Color roles">
					<ul className="ds-swatch-list">
						{colors.map(({ token, label }) => (
							<li key={token}>
								<div
									className="ds-swatch"
									data-swatch={token}
									aria-hidden="true"
								/>
								<strong>{label}</strong>
								<code>--{token}</code>
							</li>
						))}
					</ul>
				</Section>
			</StudioLayout>
		</div>
	);
}
