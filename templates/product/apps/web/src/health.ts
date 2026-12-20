import { product } from "../../../package.json";
export function isReady(value: unknown): boolean {
	return (
		typeof value === "object" &&
		value !== null &&
		"ok" in value &&
		value.ok === true &&
		"product" in value &&
		value.product === product
	);
}
