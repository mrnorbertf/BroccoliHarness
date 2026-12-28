// Resolve once before fixtures change cwd or replace PATH. The standard check
// already builds this CLI. Direct Node runs also need the current binary.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = new URL("../", import.meta.url);
export const native = fileURLToPath(new URL("target/broccoli-cli/release/broccoli", root));
const env = { ...process.env };
delete env.BROCCOLI_USE_JS;
execFileSync("sh", [".agents/cli/run.sh", "--version"], { cwd: root, env });
