## Boundary

The harness planner owns selection. Its workflow and CLI consumers retain the same inputs, output and default discovery. Give an in-process trial caller an optional index handle passed through plan and select to knowledge. Keep it out of serialized requests and results. Use existing YAML and Node facilities. No product modules, public schema, dependency, migration or ADR change is needed.

## One reusable input

Index the skill registry because YAML parsing can be reused while access checks remain live. Directory snapshots would require listing again to detect same-revision additions and removals. Keep one entry per handle, replacing it on a miss. Key it by resolved checkout identity, current commit, effective scopes and SHA-256 of the freshly read registry. Obtain the commit from trusted local checkout context on each indexed request. Include acquisition cost in measurements. Unknown revision or unsafe identity bypasses reuse. Default planning needs no Git lookup.

Use project.read with its existing size and link checks before lookup. Parse misses with the existing alias limit. Retain only ordered eligible skill identifiers and their allowed stage metadata for this scope, bounded by the registry limit and restricted to recognized values. Bypass storage for unexpected shapes or unsafe values. Never retain raw YAML, unrelated metadata, notes, excerpts, evidence or decisions. Invalidate on missing input or failure and preserve discovery errors. A failed refresh cannot serve a previous entry. Keep the handle private to its caller and synchronously replace a complete entry.

## Every request

Apply the current stage filter, AI exception and local skill checks on every plan. Recompute terms, gates and source order even on hits. Keep guidance and its live evidence fingerprints, design guides, file hints and adjacent instructions, architecture and operations guides, ranked docs and skill references on their existing read paths. Preserve traversal limits, sensitive content and path exclusions, deduplication, four reviewed lessons, ten sources and 240-character excerpt limits. Same-scope requests can change route, goal and files. No hit authorizes a file read.

## Decision and recovery

Compare identical requests through plan using disposable fixtures and representative harness inputs. Measure at least three paired repetitions per condition with the same runtime and machine. Include handle creation in cold time, prime outside warm timing, and time the first plan after a registry edit against discovery on the same edited state. Record revision, workload, environment, elapsed samples, medians and parity without source payloads. Distinguish single CLI calls from repeated same-process use. Weigh setup, refresh frequency and maintenance against measured savings. Keep discovery as default unless parity and net value are demonstrated. Drop the handle to roll back immediately. No persisted state needs cleanup.
