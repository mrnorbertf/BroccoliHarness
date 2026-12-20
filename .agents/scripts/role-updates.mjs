import { checkRoles, roleSources } from "./roles.mjs";
import { printUpdates, updates } from "./upstream.mjs";

if (import.meta.main) {
	checkRoles();
	process.exitCode = printUpdates(await updates(roleSources));
}
