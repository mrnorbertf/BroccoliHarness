## Context

The mode evaluator already records gate outcomes and collects trusted evidence. A decline needs enough structured context to identify a check and safely determine whether the missing evidence can be collected on the current candidate.

## Decisions

- Validate cause and check identifiers before retaining them in a private diagnostic. Validate any criterion index against the current criteria. Keep diagnostic data optional so historical records remain readable.
- Treat only a valid missing-evidence decline as eligible for one recovery attempt. Use the existing trusted probe and carry the attempt's revision and controls through evidence collection and the fresh gate decision. Keep the original failure in local history.
- Preserve report failure classifications and keep raw gate output and private diagnostics outside public reports. A decline with unavailable evidence or a failed rerun stays blocked.

## Risks and Trade-offs

Recovery adds a gate invocation only for eligible declines. Bounded fields make the record actionable while limiting disclosure.
