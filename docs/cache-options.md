# Cache experiments for development and CI

Start with one cache per experiment. These candidates use local timings from individual runs, with different workloads and environments. Step timings can overlap. The first table records baselines. The pilot results below measure specific cache and scheduling changes.

| Where | Evidence | First experiment |
| --- | --- | --- |
| Rust, Vite and PostgreSQL product | Three verification records put Rust tests at 43–70 s, Clippy at 38–47 s and API build at 28–31 s. Two direct Vite build logs were about 3 s each. | Check whether focused verification already supplies a reusable Cargo target, then compare an isolated target with a warm task-scoped target across source edits. For fresh CI workers, separately measure restoring Cargo registry and git downloads and the pnpm store. Consider a compiler artifact cache only after measuring how much Rust time is compilation versus test execution. |
| TypeScript and Next.js product | A full verification record put Vitest unit at 972 s, coverage at 1,198 s, Playwright at 510 s and typecheck at 16 s. A separate Vitest benchmark took 113 s on a different run. | Profile fast and heavy suites with existing targeted-test tooling. Measure repeated fixture preparation, imports and test execution separately. Cache immutable expensive fixture inputs only if their preparation is material. Try a warm Next.js build cache separately and measure release and desktop build configurations independently. The existing TypeScript incremental file is already a local cache. |
| Harness and generated-project checks | A passing full CI run took 152 s. The synthetic verification study also recorded a 1.94 s warm API build. | Use the existing focused retry evidence rules and task-scoped Cargo output where applicable. On fresh workers, measure pnpm-store restore against frozen install and isolate generated-template setup timing. Try Cargo download caching for generated Rust smoke checks if downloads recur. Keep full CI running every gate. |

Dependency caches should hold downloads and package stores, with the lockfile installation still running. Key them by repository, OS, architecture, toolchain and lockfile. For build outputs also include compiler and build configuration, target, features and relevant build environment. Let the compiler validate inputs on reuse. Avoid sharing a writable build directory across parallel tasks. A compatibility miss should rebuild from source. Keep writes within trusted jobs and use disk quotas and age-based eviction.

Use fixture keys derived from source fixture content, generator version and configuration. Cache synthetic immutable inputs and copy them into a per-run directory. Give each parallel worker its own PostgreSQL database or disposable cluster, ports, temporary output and Playwright context. Provision using the current migrations. Keep live database directories, credentials, browser state, mutable media, coverage and acceptance evidence out of these caches.

For agent work, keep stable instruction and tool-definition text in a consistent prefix where supported. Load only current task context and relevant references after it. Key any local reference index by repository revision and scope, and refresh evidence when the candidate or permissions change. Never include secrets or reuse a previous agent answer as acceptance evidence. Compare observed cached input tokens, cost when reported and time per accepted result. Leave absent telemetry unmeasured.

A runtime experiment is warranted only if profiling finds repeated filesystem JSON parsing on the same project revision. The TypeScript product has a filesystem workspace repository that parses JSON on read. Try a bounded in-process cache for immutable parsed snapshots when an authoritative revision is available. Include workspace identity and revision in the key, check access on each request, and evict on write or deletion. Test an external writer and simultaneous reads before introducing reuse. No runtime bottleneck has been measured here.

## Isolated pilot results

| Pilot | Observed result | Scope |
| --- | --- | --- |
| Rust integration tests in a disposable product copy | An offline Cargo suite ran in 9.390 s cold and 1.320 s on unchanged input at a fresh path. Adding a probe test took 1.308 s and restoring the original source took 1.614 s. Warm runs rebuilt the affected crate and reused dependencies. The same four original tests passed in all runs, with one extra passing test on the edited input. | One suite and toolchain. Times include cache inventory and locking. |
| Synthetic media inputs in a disposable product copy | Three same-process rounds had median fixture preparation times of 529 ms disabled, 553 ms cold and 374 ms warm, a 29% reduction from disabled. Source digests matched at 25 fps and changed consistently at 24 fps. All 31 suite tests passed with caching disabled and enabled. | Fixed execution order. The timings cover fixture preparation, and suite timing varied with imports. |
| Independent lanes during local check retries | Two targeted runs went from 29.340 s to 23.002 s and from 15.470 s to 12.055 s. Workspace tests and build started alongside the retried Harness tests. All five configured gates passed in every run. | Narrowed test suites with existing dependencies on a shared machine. |

These isolated measurements cover the commands above. Full CI, fresh worker performance and provider-reported cost were unmeasured. For adoption and gate behavior, see [synthetic fixture caching](fixture-cache.md), [verification levels](harness.md#verification-levels) and [task context reuse](adaptive-runtime.md#reuse-task-context).

## Adaptive planner repeats

On macOS arm64 with Node 24.18.0 at `20b78e4`, the same local research goal and two file hints (`.agents/scripts/plan.mjs` and `docs/cache-options.md`) produced identical plans across 20 fresh CLI launches and 20 uncached `plan()` calls in one process. Fresh launches had a median of 154.4 ms (149.9–176.8 ms). In-process calls had a median of 4.1 ms (3.5–20.3 ms). The CLI timing includes process startup, imports and JSON output. The in-process timing includes the first call after import. The filesystem cache was left in its normal state.

An in-process result cache could save at most the planning time per hit, about 4 ms at the observed median before lookup and invalidation. A cache that still starts the CLI would retain startup costs. These measurements cover one unchanged harness checkout and do not estimate savings for larger repositories, edited working trees or full workflow runs. The [adaptive pilot](adaptive-evals.md) recorded roughly 61–111 seconds per delivered task, so defer a planner cache unless profiling a caller that plans repeatedly shows a material cumulative cost. Reuse would need to account for working-tree edits and changes to active workflow state even when the goal and commit stay the same.

## Compare cold and warm runs

Run the same representative focused command three times per condition on the same machine, using separate temporary cache directories. Record cold setup, restoration, compilation, fixture preparation, test time, total wall time, size, hit rate and output parity when observable. Include a repeat after a normal source edit and after a lockfile or fixture-generator change to verify invalidation. For a parallel lane run two workers and verify outputs and databases stay isolated. Adopt a cache only if the net time and maintenance cost justify it, then execute full CI for the candidate before integration.

## Fresh-worker verification store pilot

From a harness checkout with Node, pnpm, Cargo and a populated Cargo registry, run:

```sh
node scripts/verification-stores.mjs /tmp/broccoli-store-results.json
```

The pilot stages the current Git revision in disposable directories. It runs three serial pairs for each store, then checks compatibility misses and runs two restored workers concurrently. The pnpm lane runs a cold frozen registry install and a restored frozen offline install, followed by the Workspace build and its Codex and pipeline test suites. The Cargo lane copies the existing registry into each worker before timing, then runs the generated backend's locked tests offline with either an empty or restored target. It also runs an edit of the health test to check Cargo freshness.

The report includes restore and command timings, total time, snapshot bytes, test identities, Workspace bundle hashes, and observed Cargo compilation counts. Total time starts at store restoration and ends after the workload. Source staging and Cargo registry copying are outside that interval. Snapshot byte counts describe file content before any archive compression. Each worker has a private store, checkout and temporary directory. Lock and toolchain probes vary those key inputs independently of the workload.

An unavailable command or a parity failure remains visible in the report and produces a nonzero exit status. The pilot uses local directory copies, so its timings do not estimate remote transfer or provider cost. A restore can cost more than the work it avoids.

### Measured results

Three serial pairs ran on macOS arm64 at revision `8b4fedf` with Node
24.18.0, pnpm 11.25.0, Cargo 1.98.0 and rustc 1.98.0. The table gives
medians in seconds. Restore estimates the cost of a local copy.

| Store | Condition | Restore | Install | Build | Test command | Total | Snapshot |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| pnpm | Empty | 0 | 4.526 | 5.075 | 4.334 | 13.588 | 85.89 MB |
| pnpm | Restored | 2.878 | 2.051 | 3.430 | 6.741 | 14.094 | 85.89 MB |
| Cargo target | Empty | 0 | — | — | 8.577 | 8.577 | 239.53 MB |
| Cargo target | Restored | 0.175 | — | — | 7.373 | 7.597 | 239.53 MB |

The Cargo test command includes compilation. Each median is computed
independently. In pair order, cold and restored totals were 13.588 and
15.102 s, 16.377 and 14.094 s, and 12.835 and 12.525 s for pnpm. Cargo
totals were 8.577 and 7.845 s, 8.648 and 7.597 s, and 7.375 and 7.529 s.

All six pairs passed. The pnpm lane matched 12 passing test identities
and three bundle hashes in each pair. Each cold install downloaded 103
packages and each restored install reused 103 packages offline.
The Cargo lane matched the health test identity and compiled 54 crates
in every run. The restored source-edit probe passed the renamed health
test and compiled 54 crates in 7.549 s including restoration. Both
lanes rejected changed lockfile and toolchain key inputs before copying
and passed output parity with two concurrent workers in private directories.
The compatibility probes simulate changed identities without installing
another toolchain.

Keep the pilot opt-in. The pnpm restore offset the observed install
savings at the median total. The Cargo runs restored about 240 MB and
still recompiled all observed crates, so a lower median total does not
establish compilation savings. The three pairs ran cold first on one
host. Filesystem caching, registry latency and host load may influence the
results. Archive compression, upload, network restore, Cargo registry
restore, end-to-end CI and provider cost remain unmeasured.
