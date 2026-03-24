# Findings

## Current High-Signal Findings

- The actual local reference project is `reference/new-api-go`, not `reference/nei-api`.
- The workspace macro-architecture is already valid: `apps/server` composes `domain-*`, `provider-*`, `http-*`, and `infra-*` crates.
- `http-admin` has improved a lot, but the larger completion risk is no longer only admin route compatibility.
- Repository docs explicitly say implementation is still partial and many features remain scaffold-level.

## Evidence From Docs

- `README.md` says the implementation is still partial but beyond pure skeleton status.
- `docs/development-roadmap.md` says the next deeper work after low-coupling admin slices is relay/provider parity.
- `docs/architecture.md` says Go is now reference material, not the runtime root, so completion means behavior parity through Rust architecture rather than file-by-file porting.

## Highest-Risk Incomplete Areas Seen So Far

- `crates/provider-openai-compatible/src/provider.rs`
- `crates/provider-anthropic/src/provider.rs`
- `crates/provider-gemini/src/provider.rs`
- `crates/provider-platform/src/provider.rs`
- `crates/provider-domestic/src/provider.rs`
- `crates/provider-task/src/provider.rs`
- `crates/integration-codex/src/usage.rs`

These still expose clear `skeleton` / `stub` signals in code or tests.

## Important Constraint

- Completion must be defined by real behavior and verification, not by route count or JSON-shape parity alone.
