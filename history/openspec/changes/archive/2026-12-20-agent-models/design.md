## Decision
Codex reads the pair from the role TOML, which takes precedence over the launch request. The user controls the main session. The method in docs/agent-models.md explains selection, access limits, and review based on measurements. A separate router, API calls, and prices in code are outside this design.

## Compatibility and rollback
Validate the fields when reading TOML. Require both settings in the harness and allow both to be absent in a product that inherits settings. Check availability in the client before switching model. To roll back in a product, remove both lines and keep the instructions and sandbox.
