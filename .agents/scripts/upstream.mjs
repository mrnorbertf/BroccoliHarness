async function github(path) {
	const headers = { Accept: "application/vnd.github+json" };
	if (process.env.GH_TOKEN)
		headers.Authorization = `Bearer ${process.env.GH_TOKEN}`;
	const response = await fetch(`https://api.github.com/repos/${path}`, {
		headers,
		signal: AbortSignal.timeout(20000),
		redirect: "error",
	});
	if (!response.ok) throw new Error(`GitHub HTTP ${response.status} — ${path}`);
	return response.json();
}

// Walk the path one level at a time. Recursive GitHub trees can be truncated.
export async function updates(entries, request = github) {
	const cache = new Map();
	const get = (path) => {
		if (!cache.has(path)) cache.set(path, request(path));
		return cache.get(path);
	};
	async function tree(repo, sha) {
		if (!/^[0-9a-f]{40}$/.test(sha)) throw new Error("GitHub did not return a SHA");
		const result = await get(`${repo}/git/trees/${sha}`);
		if (result.truncated || !Array.isArray(result.tree))
			throw new Error("Incomplete tree from GitHub");
		return result.tree;
	}
	const licenses = (items) =>
		items
			.filter((x) => /^(LICENSE|NOTICE|COPYING)([.-]|$)/i.test(x.path))
			.map((x) => `${x.path}=${x.sha}`)
			.sort()
			.join(",");
	const report = [];
	for (const [id, s] of Object.entries(entries)) {
		const row = { id, repo: s.repo, path: s.path, pin: s.commit };
		const kind = Object.hasOwn(s, "blob") ? "blob" : "tree";
		if (kind === "blob") row.roles = s.roles;
		try {
			const { sha, commit } = await get(`${s.repo}/commits/HEAD`);
			row.head = sha;
			const root = await tree(s.repo, sha);
			row.licenseChanged =
				licenses(root) !== licenses(await tree(s.repo, s.commit));
			let current = sha;
			const parts = s.path === "." ? [] : s.path.split("/");
			if (!parts.length) {
				// The root tree and the commit pointing to it have different SHAs.
				current = commit?.tree?.sha;
				if (!/^[0-9a-f]{40}$/.test(current))
					throw new Error("GitHub did not return a SHA of the root tree");
				if (!root.some((x) => x.path === "SKILL.md" && x.type === "blob"))
					current = null;
			}
			for (const [index, part] of parts.entries()) {
				const type = index === parts.length - 1 ? kind : "tree";
				const entry = (await tree(s.repo, current)).find(
					(x) => x.path === part && x.type === type,
				);
				if (!entry) {
					current = null;
					break;
				}
				current = entry.sha;
				if (!/^[0-9a-f]{40}$/.test(current))
					throw new Error("Invalid SHA in tree from GitHub");
			}
			row[kind] = current;
			row.status = !current
				? "missing"
				: current !== s[kind] || row.licenseChanged
					? "changed"
					: "current";
		} catch (error) {
			row.status = "error";
			row.message = error.message;
		}
		report.push(row);
	}
	return report;
}

export function printUpdates(
	report,
	json = process.argv.includes("--json"),
	log = console.log,
) {
	if (json) log(JSON.stringify(report, null, 2));
	else
		for (const row of report) {
			log(
				row.status,
				row.roles ? `${row.roles.join(", ")} (${row.id})` : row.id,
				"←",
				row.repo,
				row.path,
				row.message ?? row.head,
			);
			if (row.licenseChanged)
				log("  License terms or files changed. Review the diff.");
			if (["changed", "missing"].includes(row.status)) {
				log(
					`  https://github.com/${row.repo}/compare/${row.pin}...${row.head}`,
				);
				if (row.roles) log("  SHA of file:", row.blob ?? "path not found");
				else log("  SHA of directory:", row.tree ?? "path not found");
			}
		}
	if (report.some((r) => r.status === "error")) return 1;
	return report.some((r) => r.status !== "current") ? 2 : 0;
}
