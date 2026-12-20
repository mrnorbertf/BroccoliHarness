import { isUtf8 } from "node:buffer";
import { parse } from "yaml";

const limit = 256 * 1024;

function tokens(text, domain) {
	const header = text.match(/^\uFEFF?---\r?\n([\s\S]+?)\r?\n---(?:\r?\n|$)/);
	if (!header) throw new Error("Missing YAML front matter in DESIGN.md");
	let data;
	try {
		data = parse(header[1], { maxAliasCount: 0, logLevel: "error" });
	} catch {
		throw new Error("Invalid YAML front matter in DESIGN.md");
	}
	const host =
		typeof data?.website === "string" &&
		data.website.match(/^https:\/\/(?:www\.)?([a-z0-9.-]+)\/?$/i)?.[1];
	if (!host || host.toLowerCase() !== domain)
		throw new Error("DESIGN.md domain mismatch");
	const c = data.colors ?? {};
	const palette = {
		primary:
			c.primary ??
			c["brand-green"] ??
			c["cta-fill"] ??
			c["accent-green"] ??
			c["primary-gradient-start"],
		canvas: c.canvas ?? c["canvas-light"] ?? c["bg-base"],
		ink: c.ink ?? c.body ?? c["text-base"],
	};
	for (const [key, value] of Object.entries(palette)) {
		if (typeof value !== "string" || !/^#[a-f0-9]{6}$/i.test(value))
			throw new Error(`Missing or invalid DESIGN.md color ${key}`);
		palette[key] = value.toLowerCase();
	}
	// Only carry bounded pixel values into the generated guide.
	const radius = data.rounded?.md ?? data.rounded?.none;
	const gap = data.spacing?.lg;
	if (typeof radius === "string" && /^(?:[0-9]|1[0-9]|2[0-4])px$/.test(radius))
		palette.radius = Number.parseInt(radius, 10);
	if (typeof gap === "string" && /^(?:1[6-9]|2[0-9]|3[0-2])px$/.test(gap))
		palette.gap = Number.parseInt(gap, 10);
	return palette;
}

// site comes only from the local catalog. Never request a URL from the guide.
export async function downloadDesign({ id, domain }, request = fetch) {
	if (typeof id !== "string" || !/^[a-z0-9-]+$/.test(id))
		throw new Error("Invalid site ID");
	const url = `https://www.shadcn.io/design/${id}/raw`;
	const bytes = Buffer.alloc(limit);
	let size = 0;
	try {
		const response = await request(url, {
			redirect: "error",
			signal: AbortSignal.timeout(15000),
		});
		if (
			response.status !== 200 ||
			!response.body ||
			!/^text\/markdown(?:;|$)/i.test(
				response.headers.get("content-type") ?? "",
			)
		) {
			await response.body?.cancel();
			throw new Error(`Expected Markdown, HTTP ${response.status}`);
		}
		for await (const chunk of response.body) {
			if (size + chunk.length > limit)
				throw new Error("Size of DESIGN.md exceeds 256 KiB");
			bytes.set(chunk, size);
			size += chunk.length;
		}
	} catch (error) {
		throw new Error(
			`Could not download DESIGN.md for ${domain}. ${error.message}`,
		);
	}
	const content = bytes.subarray(0, size);
	if (!isUtf8(content) || content.includes(0))
		throw new Error("DESIGN.md must contain text in UTF-8");
	const text = content.toString("utf8");
	return { text, ...tokens(text, domain) };
}
