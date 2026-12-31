# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# Rust checks

Start with an observable criterion. Reproduce the defect on the original revision or record missing evidence. Check that the test fails for the intended reason.

| Boundary | Test | Observe |
| --- | --- | --- |
| Domain invariant | Unit test near code | Value, error variant, and data before and after rejection |
| HTTP | Router without a socket or local HTTP client | Status, content type, serialized response, and rejected input |
| Async work | Tokio test with controlled ordering | Retry, cancellation, and clean shutdown |
| Schema | Compare generated Utoipa output to openapi.json | Required fields and consumer compatibility |

Use isolated databases and test data. Simulate failure in provider mocks. Distinguish HTTP tests from direct handler calls. Schema snapshots alone cannot prove route registration.

Run the targeted test, verify it executed, then run `cargo test --workspace --locked`. Report commands, outcomes, and remaining risk. Follow local policy for coverage tooling and thresholds.


License and attribution are retained in the [source notice](../../licenses/affaan-m.md).

[Original entry](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/rust-testing/SKILL.md)
