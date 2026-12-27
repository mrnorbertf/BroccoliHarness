import { readFileSync } from "node:fs";
import { parse } from "yaml";

const read = (path) => parse(readFileSync(path, "utf8"), { maxAliasCount: 0 });
const catalog = read(new URL("../modules.yaml", import.meta.url));
export const designCatalog = read(new URL("../design.yaml", import.meta.url));
const deps = { ...catalog.modules, ...catalog.ai };

function requireValue(valid, message) {
	if (!valid) throw new Error(message);
}

function fields(value, keys, path) {
	requireValue(
		value && typeof value === "object" && !Array.isArray(value),
		`${path} must be an object`,
	);
	for (const key of Object.keys(value)) {
		requireValue(keys.includes(key), `Unknown field ${path}.${key}`);
	}
}

function flags(value, keys, path) {
	fields(value, keys, path);
	for (const [key, enabled] of Object.entries(value)) {
		requireValue(
			typeof enabled === "boolean",
			`${path}.${key} requires true or false`,
		);
	}
}

export function checkDesign(design) {
	fields(design, [...Object.keys(designCatalog), "sites"], "design");
	for (const [key, value] of Object.entries(design)) {
		if (key === "sites") {
			const label = "[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?";
			const domain = new RegExp(`^(?:${label}\\.)+${label}$`, "i");
			requireValue(
				Array.isArray(value) &&
					value.length > 0 &&
					value.every(
						(site) =>
							typeof site === "string" &&
							site.length <= 253 &&
							domain.test(site),
					),
				"design.sites requires bare domains, e.g. [linear.app]",
			);
		} else {
			const options = ["own", ...Object.keys(designCatalog[key].options)];
			requireValue(
				options.includes(value),
				`design.${key} — choose ${options.join(", ")}`,
			);
		}
	}
}

export function plan(config) {
	fields(
		config,
		[
			"product",
			"platforms",
			"modules",
			"ai",
			"infrastructure",
			"harness",
			"design",
		],
		"profile",
	);
	const {
		product,
		platforms = { web: true },
		modules = {},
		ai = {},
		infrastructure = {},
		harness = {},
	} = config;
	requireValue(
		typeof product === "string" &&
			/^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/.test(product) &&
			product.length <= 63,
		"product must be a slug of lowercase ASCII letters, digits and hyphens (up to 63 characters)",
	);
	flags(platforms, ["web", "desktop", "android", "ios"], "platforms");
	requireValue(platforms.web === true, "Template requires platforms.web=true");
	if (config.design !== undefined) checkDesign(config.design);
	flags(modules, Object.keys(catalog.modules), "modules");
	flags(
		harness,
		["icm", "graphify", "architecture_tests"],
		"harness",
	);
	for (const key of ["icm", "architecture_tests", "graphify"]) {
		requireValue(
			harness[key] !== false,
			`Required template setting harness.${key}`,
		);
	}
	fields(infrastructure, ["profile", "deployment"], "infrastructure");
	const { profile = "standard", deployment = "docker-compose" } =
		infrastructure;
	requireValue(
		["minimal", "standard", "multi-product", "growth", "workers"].includes(
			profile,
		),
		"Unknown infrastructure.profile",
	);
	requireValue(
		deployment === "docker-compose",
		"Supported deployment plan docker-compose",
	);
	fields(
		ai,
		[
			"enabled",
			"bots",
			"mcp",
			"inference",
			"compute",
			...Object.keys(catalog.ai).filter(
				(k) => !["telegram", "mcp_client", "mcp_server"].includes(k),
			),
		],
		"ai",
	);
	const {
		enabled = false,
		bots = [],
		mcp = {},
		inference = "remote",
		compute = "local_first",
		...features
	} = ai;
	flags(
		{ enabled, ...features },
		["enabled", ...Object.keys(catalog.ai)],
		"ai",
	);
	flags(mcp, ["client", "server"], "ai.mcp");
	requireValue(
		Array.isArray(bots) &&
			(bots.length === 0 || (bots.length === 1 && bots[0] === "telegram")),
		"Supported ai.bots=[telegram] or []",
	);
	requireValue(
		["remote", "local", "hybrid"].includes(inference),
		"Unknown ai.inference",
	);
	requireValue(
		[
			"local_only",
			"local_first",
			"adaptive",
			"server_first",
			"server_only",
		].includes(compute),
		"Unknown ai.compute",
	);
	requireValue(
		enabled ||
			!(
				bots.length ||
				Object.values({ ...features, ...mcp }).includes(true) ||
				"compute" in ai ||
				"inference" in ai
			),
		"AI requires ai.enabled=true",
	);
	const requested = {
		...modules,
		...features,
		telegram: bots.length > 0,
		mcp_client: mcp.client,
		mcp_server: mcp.server,
	};
	const ordered = new Set();
	function visit(id, chain = []) {
		if (ordered.has(id)) return;
		requireValue(
			Object.hasOwn(deps, id) && !chain.includes(id),
			`Catalog error at ${id}`,
		);
		requireValue(
			requested[id] !== false,
			`${[...chain, id].join(" → ")} is explicitly disabled`,
		);
		for (const dep of deps[id]) visit(dep, [...chain, id]);
		ordered.add(id);
	}
	for (const key of Object.keys(deps)) if (requested[key]) visit(key);
	return {
		product,
		profile,
		deployment,
		clients: Object.keys(platforms).filter((key) => platforms[key]),
		modules: [...ordered],
		implied: [...ordered].filter((key) => !requested[key]),
		...(enabled && { inference, compute }),
		...(config.design && { design: config.design }),
		graphify: "required",
	};
}

export function loadProfile(path) {
	const config = read(path);
	// A 0.7 profile could explicitly require the former validator. Its graph
	// flag controlled optional source indexing. No source index is built here.
	if (config?.harness?.openspec === true) {
		delete config.harness.openspec;
		if (config.harness.graphify === false) delete config.harness.graphify;
	}
	return { config, result: plan(config) };
}

if (import.meta.main) {
	try {
		const { result } = loadProfile(process.argv[2]);
		const pkg = JSON.parse(readFileSync("package.json", "utf8"));
		requireValue(
			!pkg.product || pkg.product === result.product,
			"product does not match package.json",
		);
		console.log(JSON.stringify(result, null, 2));
	} catch (error) {
		console.error(error.message);
		process.exitCode = 1;
	}
}
