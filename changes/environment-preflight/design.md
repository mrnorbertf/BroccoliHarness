# Isolated verification inputs

[Proposal](proposal.md)

Use the existing toolchain gate and verify the copied inputs before frozen install in both runners. Require a small configurable reserve on the temporary volume. Compare literal root-relative fixture reads in test sources with the original checkout without reading ignored file contents. Dynamic paths remain a test responsibility.

When Rust sources embed the Cargo manifest directory, route inherited or cached targets to the disposable candidate. Preserve unrelated targets, normal cache reuse for other crates and the parent environment. No checkpoint or generated file list changes.
