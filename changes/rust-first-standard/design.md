# Rust-first enforcement

[Proposal](proposal.md)

## Ownership and rollout

1. Record ADR 005 and the standard in docs/architecture.md. Update product AGENTS.md and include self-contained instructions in templates/product/docs/project-profile.md because standalone generation strips Harness docs. Cover creation and read-only adoption in the corresponding skills and docs/audit.md. Inventory language, owner, disposition, rationale, coverage and CI time or unknown for each component. Leave local migrations to the owner.
2. Include apps/backend/tests/rust_first.rs in templates/files.txt. Both full starters run this dependency-free integration test through cargo test --workspace --locked. Empty projects have no generated backend. No module toggle, new service, profile schema, API or dependency changes.

## Policy

Derive the repository root from CARGO_MANIFEST_DIR. Walk apps/backend, apps/cli, cli, crates, tools, scripts, xtask, quality and gates recursively. Ignore absent optional roots and nested .git, target and node_modules. Reject symbolic links within scope without following them, including root components. Report unreadable inputs. Match source extensions case-insensitively (js, jsx, mjs, cjs, ts, tsx, mts, cts, py, rb, php, pl, sh, bash, zsh, ps1, go, java, kt, swift, c, cc, cpp, cs, scala, lua, ex, exs). Web, native clients, browser tests, managed Harness code, data and migrations remain outside the check. Review unlisted paths and languages manually. This check cannot infer semantics or inspect inline commands.

Read optional docs/rust-exceptions.tsv as one repository-relative forward-slash path, a tab and a nonempty owner-reviewed reason per line. Reject malformed, duplicate, absolute, wildcard, traversal or stale entries. Only exact covered files match. Report sorted violations with remediation and invalid line numbers. Fix sources or narrow the exception and rerun. Each run reads local files once and persists no state.

## Verification and rollback

3. Use .agents/cli/tests/rust_first_standard.rs with proposal-matching names. Exercise real generated default and standalone trees, empty exclusion, each category, single-file recovery, invalid exceptions, and unchanged mixed-stack fixture after assessment. Run full CI for generated Clippy, Cargo and browser behavior. Roll back template test, manifest entry and guidance together. Existing projects retain their local choices and lockfiles.
