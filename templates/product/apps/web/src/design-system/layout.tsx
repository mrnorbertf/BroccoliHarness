import type { ReactNode } from "react";

export function Workspace({ children }: { children: ReactNode }) {
	return (
		<main className="grid min-h-dvh place-items-center bg-background px-6 text-foreground">
			<section className="w-full max-w-lg">{children}</section>
		</main>
	);
}

export function StudioLayout({
	header,
	navigation,
	children,
}: {
	header: ReactNode;
	navigation: ReactNode;
	children: ReactNode;
}) {
	return (
		<>
			<div className="ds-masthead">{header}</div>
			<div className="ds-shell">
				<nav className="ds-navigation" aria-label="Catalog">
					{navigation}
				</nav>
				<main className="ds-content" id="main-content">
					{children}
				</main>
			</div>
		</>
	);
}

export function Section({
	id,
	title,
	description,
	children,
}: {
	id: string;
	title: string;
	description?: string;
	children: ReactNode;
}) {
	return (
		<section className="ds-section" id={id} aria-labelledby={`${id}-heading`}>
			<header className="ds-section-heading">
				<h2 id={`${id}-heading`}>{title}</h2>
				{description && <p>{description}</p>}
			</header>
			{children}
		</section>
	);
}
