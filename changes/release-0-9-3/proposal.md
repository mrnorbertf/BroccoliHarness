## Goal

Restore scheduled comparisons of upstream skill and role sources and ship the 0.9.3 patch.

## Why

Both jobs reject the dotted format of GitHub installation tokens before contacting the API. They also build implicitly on the runner default Rust toolchain.

## Approach

Allow dots in the existing restricted bearer token alphabet. Pin the Rust version and prebuild before comparisons. Keep the release archive and migration contracts.

### Scenario: Accept dotted tokens

A synthetic installation token reaches the request configuration. Embedded newlines, quotes and backslashes are rejected without disclosing the value.
