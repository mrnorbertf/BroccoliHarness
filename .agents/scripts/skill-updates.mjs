import { checkSkills, skills } from "./skills.mjs";
import { printUpdates, updates } from "./upstream.mjs";

export { updates };

if (import.meta.main) {
	checkSkills();
	process.exitCode = printUpdates(await updates(skills));
}
