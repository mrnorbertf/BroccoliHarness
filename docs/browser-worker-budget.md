# Browser worker measurements

Instrumented candidate `8dae5b3` · 30 December 2026 · macOS arm64, Node 24.18.0, Playwright 1.66.1, Chromium headless shell 1260.

One worker is one active viewport journey inside a shared browser. Each pair uses fresh contexts for 390 and 1280 by 844 CSS pixels. The two modes in each comparison use the same production starter build. No FilmSpec services are involved.

| Build | Browser | Workers | Batch ms | CPU s | Peak RSS MiB | Journeys/min |
|---|---|---:|---:|---:|---:|---:|
| Baseline dc4aea9 | Fresh | 1 | 1597 | 2.36 | 460 | 225.4 |
| Baseline dc4aea9 | Fresh | 2 | 1231 | 2.45 | 581 | 292.4 |
| Baseline dc4aea9 | Warm | 1 | 1481 | 1.47 | 470 | 243.1 |
| Baseline dc4aea9 | Warm | 2 | 974 | 1.76 | 585 | 369.6 |
| Candidate | Fresh | 1 | 1923 | 2.74 | 473 | 187.2 |
| Candidate | Fresh | 2 | 1057 | 2.64 | 591 | 340.6 |
| Candidate | Warm | 1 | 1802 | 2.00 | 477 | 199.8 |
| Candidate | Warm | 2 | 939 | 1.76 | 603 | 383.4 |

## Repeat the comparison

1. Build the starter on loopback. Use the same local health fixture for every run. Return JSON with ok true and the configured product. Abort the first health request in each context. Disable service workers and request reduced motion.
2. Use worker counts 1, 2, 2, 1, 1, 2 in order. Launch a new Chromium per count. Time three narrow/wide pairs including launch and three more pairs without restarting. The baseline uses a serial loop or parallel promises. The candidate uses captureWidths with BROCCOLI_UI_WORKERS. Exclude build, imports, server setup and shutdown.
3. In each context assert initial status, empty cookies and local storage, then write and verify unique markers. Tab to the button and check focus styling. Press Enter for failure and again for recovery. Require two requests. Check status and overflow and take a screenshot at each of the three states. Close the context after each journey. Reject leaks or increased failures and retain failed attempts. Never count the scripted recovery as a test retry.
4. Sample process IDs, parent IDs, RSS and cumulative CPU time with ps every 25 ms plus scan time. Sum resident sizes of Node and descendants per sample. Sum last observed CPU times per PID and subtract the previous batch total. Take medians over three batches per cell. Report 360000 divided by batch milliseconds for six completed journeys.

Each build completed 72 journeys with zero test retries, failures or observed marker leaks. The candidate's warm parallel batch took 48% less time than serial. Serial saved 126 MiB. Retain the existing parallel default and offer serial under memory pressure. This compares concurrency within each build. Background load varied between builds. Shared pages can be counted twice, short-lived processes can escape sampling and three rounds cannot establish a flake rate. Recheck on a representative workload before changing project-wide limits.
