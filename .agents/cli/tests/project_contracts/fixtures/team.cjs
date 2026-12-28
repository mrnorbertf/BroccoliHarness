
if (prompt.includes("at implement: Edit")) fs.writeFileSync(candidate, "fixed");
const block = prompt.includes(" at verify: Assess") && !prompt.includes("Observed zero");
const note = block ? "BLOCKED coverage missing-evidence" : "APPROVED Reset tested";
