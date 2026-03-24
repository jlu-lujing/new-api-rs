# Rust Rewrite Completion Plan

## Goal

Bring the Rust workspace to a verifiable "rewrite complete" state against the local Go reference by closing the highest-value behavior gaps first, not just route-shape gaps.

## Completion Definition

The rewrite is only considered complete when all of the following are true:

1. Core relay/provider paths are no longer primarily skeleton/stub implementations.
2. Replacement-critical admin and self-service flows are behaviorally implemented, not only compatibility-shaped.
3. Background integration flows that the Rust code claims to support have real execution semantics.
4. Workspace tests and build pass after each completion batch.
5. Each completed slice has direct manual QA evidence.

## Phases

- [in_progress] Phase 1: Build the exact parity map and choose the first completion batch.
- [pending] Phase 2: Finish the highest-value provider/relay behavior batch.
- [pending] Phase 3: Finish the highest-value integration/persistence behavior batch.
- [pending] Phase 4: Close remaining replacement-critical compatibility gaps.
- [pending] Phase 5: Run full verification and summarize any explicit blockers.

## Acceptance Criteria

- A prioritized backlog exists with exact file-path evidence from Rust and Go.
- The first implementation batch is selected based on replacement value and verification cost.
- Every implementation batch has: failing test first, passing tests after, manual QA output, and build/test evidence.
- No batch broadens scope beyond the current prioritized slice.

## QA Strategy

- Route/API changes: call the endpoint or route-level test and inspect the payload.
- Provider changes: execute the relevant crate tests and, when applicable, hit the route path that exercises the provider.
- Integration/background changes: run focused tests plus a manual scenario that produces observable output.
- Always run `cargo test` and `cargo build` before claiming completion of a batch.

## Notes

- Local Go reference root is `reference/new-api-go`.
- Current repo docs already indicate the project is beyond skeleton stage but still partial.
- Deep-search agents are collecting the exact parity map and batching strategy.
