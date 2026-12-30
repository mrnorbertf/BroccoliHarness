# Review at the effect boundary

[Proposal](proposal.md)

## Delivery

Use the existing reviewer role and verification stage contract. Both already ship through templates/files.txt. Require the reviewer to record the wait, intervening changes, authority and freshness guard, observed effects and control for relevant paths. The lead checks for these observations before accepting the review. Keep unrelated reviews unchanged. Document the method in the adaptive runtime guide.

## Evidence

Start with a generated-project contract test. Exercise deterministic promise gates in the existing Rust and JavaScript test harness. Compare exact effects with and without the guard, including an authorized current operation. Keep fixtures local and avoid timing assumptions. Ask an independent reviewer to classify unlabeled traces. The tests verify distribution and behavior of the examples. They cannot predict future model decisions.

## Compatibility

No new API, checkpoint fields, dependencies or product code. Existing review notes carry the evidence. Revert the guidance and test examples together if needed.
