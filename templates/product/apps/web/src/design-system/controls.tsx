import type { ComponentProps, ReactNode } from "react";

export function Status({
	children,
	tone = "neutral",
}: {
	children: ReactNode;
	tone?: "neutral" | "ready" | "warning";
}) {
	return (
		<span className="ds-status" data-tone={tone}>
			<span className="ds-status-mark" aria-hidden="true" />
			{children}
		</span>
	);
}

export function TextField({
	id,
	label,
	hint,
	error,
	...props
}: ComponentProps<"input"> & {
	id: string;
	label: string;
	hint?: string;
	error?: string;
}) {
	const errorId = `${id}-error`;
	const hintId = `${id}-hint`;
	return (
		<div className="ds-field">
			<label htmlFor={id}>{label}</label>
			{hint && <p id={hintId}>{hint}</p>}
			<input
				{...props}
				id={id}
				aria-invalid={error ? true : undefined}
				aria-describedby={
					[hint ? hintId : "", error ? errorId : ""]
						.filter(Boolean)
						.join(" ") || undefined
				}
			/>
			{error && (
				<p id={errorId} role="alert" className="ds-error">
					{error}
				</p>
			)}
		</div>
	);
}
