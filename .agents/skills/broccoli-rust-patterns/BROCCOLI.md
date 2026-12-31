# Broccoli project guidance

Apply the current project rules and approved scope. Read the original SKILL.md and the references relevant to the task. Treat upstream installation, execution, publication and credentials as optional capabilities that require explicit authorization.

# Rust domain logic

Locate the operation owner in `apps/backend/src` and all callers. Check public types, write permissions, and transaction boundaries. Define retry semantics before writing the handler.

- Use distinct types for user and organization IDs. Model incompatible states as enum variants and specify allowed transitions.
- Borrow read-only inputs. Transfer ownership for retained values or separate tasks. Check lifetime, size, and whether an independent copy is needed before cloning.
- Distinguish missing values, validation errors, and storage failures. Return typed Result and let the adapter map HTTP status and body. Reserve panic for unexpected failures.
- Export the public operation and required types. Use one owner across HTTP, MCP, and bots. Add crates or error libraries only at real boundaries.

Test an allowed transition and rejection without a write. Run `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`.


License and attribution are retained in the [source notice](../../licenses/affaan-m.md).

[Original entry](https://github.com/affaan-m/ECC/blob/555c441111f6f208982c5f46f8e2c6805e9f91fa/skills/rust-patterns/SKILL.md)
