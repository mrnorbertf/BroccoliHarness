import { createServer } from "node:http";
import { randomBytes } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { homedir } from "node:os";
import { openWorkspace } from "./service.mjs";
import { check, identity, project } from "./project.mjs";

const assets = new Map([
	["/", ["index.html", "text/html"]],
	["/workspace.js", ["workspace.js", "text/javascript"]],
	["/workspace.css", ["workspace.css", "text/css"]],
]);
export function server(workspace, token) {
	return createServer(async (req, res) => {
		const host = "127.0.0.1:" + req.socket.localPort;
		res.setHeader("Cache-Control", "no-store");
		res.setHeader("Referrer-Policy", "no-referrer");
		res.setHeader("X-Content-Type-Options", "nosniff");
		res.setHeader("Cross-Origin-Resource-Policy", "same-origin");
		res.setHeader(
			"Content-Security-Policy",
			"default-src 'self'; frame-ancestors 'none'; object-src 'none'; form-action 'none'; base-uri 'none'",
		);
		const send = (code, value) =>
			res
				.writeHead(code, { "Content-Type": "application/json; charset=utf-8" })
				.end(JSON.stringify(value));
		try {
			if (
				req.headers.host !== host ||
				(req.headers.origin && req.headers.origin !== "http://" + host) ||
				(req.url !== "/" && req.headers["sec-fetch-site"] === "cross-site")
			)
				return send(403, { error: "Invalid origin" });
			const asset = assets.get(req.url);
			if (asset && req.method === "GET") {
				const bytes = readFileSync(new URL("./dist/" + asset[0], import.meta.url));
				return res.writeHead(200, { "Content-Type": asset[1] + "; charset=utf-8" }).end(bytes);
			}
			if (req.url === "/favicon.ico") return res.writeHead(204).end();
			if (req.headers.authorization !== "Bearer " + token)
				return send(401, { error: "Private session required" });
			if (req.method === "GET" && req.url === "/api/state") return send(200, workspace.snapshot());
			if (req.method !== "POST" || req.url !== "/api/action")
				return send(404, { error: "Unknown operation" });
			if (
				req.headers.origin !== "http://" + host ||
				req.headers["content-type"]?.split(";")[0] !== "application/json"
			)
				return send(403, { error: "Same-origin JSON required" });
			const chunks = [];
			let bytes = 0;
			for await (const chunk of req) {
				bytes += chunk.length;
				if (bytes > 65536) return send(413, { error: "Action too large" });
				chunks.push(chunk);
			}
			const body = JSON.parse(Buffer.concat(chunks).toString("utf8"));
			check(body && typeof body === "object" && !Array.isArray(body), "Expected an action");
			const result = await workspace.dispatch(body);
			send(result.ok ? 200 : 409, result);
		} catch (e) {
			send(400, { error: e.message.slice(0, 500) });
		}
	});
}
if (import.meta.main) {
	const [path, port = "0", ...extra] = process.argv.slice(2);
	check(
		path && !extra.length && /^\d+$/.test(port) && Number(port) <= 65535,
		"Usage: pnpm workspace <trusted-project-root> [port]",
	);
	process.chdir(realpathSync(path));
	project();
	check(
		!process.cwd().startsWith(join(homedir(), ".broccoli", "workspaces") + "/"),
		"Use the original checkout to manage a workspace worker.",
	);
	const directory = join(homedir(), ".broccoli", "workspaces", identity(process.cwd()));
	const token = randomBytes(32).toString("hex");
	const workspace = openWorkspace({ directory });
	const http = server(workspace, token);
	http.listen(Number(port), "127.0.0.1", () => {
		console.log(
			"Private workspace · " +
				process.cwd() +
				"\nhttp://127.0.0.1:" +
				http.address().port +
				"/#" +
				token,
		);
	});
	let stopping = false;
	async function shutdown() {
		if (stopping) return;
		stopping = true;
		http.close();
		await workspace.close();
	}
	process.on("SIGINT", shutdown);
	process.on("SIGTERM", shutdown);
}
