# Findings

## Upstream product shape

`reference/new-api` is a multi-provider AI gateway plus admin/control plane.

Core upstream backend responsibilities:

- relay OpenAI / Claude / Gemini style APIs
- authenticate users and API tokens
- select channels by model, group, priority, weight, and retry behavior
- apply provider-specific request shaping and response normalization
- reserve, settle, and refund quota/billing
- expose admin APIs for channels, tokens, models, vendors, users, options, logs, and status
- run background refresh/sync jobs

## Local Rust codebase shape

Current Rust backend already has:

- unified `apps/server` startup and composition
- `http-relay` and `http-admin` route surfaces
- `provider-*` registries and adapters wired into the app
- `infra-config` runtime/startup config handling
- `infra-db` typed query backend abstraction with `memory`, `file`, and `sql-stub`
- background worker scheduling in `apps/server/src/bootstrap.rs`

## Current strengths

- architecture is cleanly modularized by crate family
- admin routes are no longer simple hardcoded stubs
- relay routes already accept original JSON bodies for major API families
- runtime and backend selection are observable via status paths

## Current major gaps

Most likely highest-value gaps to close next:

1. relay still depends on a stub channel path in app wiring
2. persistence is still transitional and not yet a full database-backed runtime
3. provider fidelity varies; some adapters are present but shallow
4. billing/routing parity likely remains incomplete versus upstream behavior
5. broader admin/control-plane parity still trails the upstream backend

## Current default implementation target

Primary implementation order:

1. docs + executable roadmap
2. repository-backed relay channel/routing path
3. billing lifecycle integration on relay execution
4. persistence hardening
5. provider/control-plane expansion

## Evidence files

- `/Users/jlu/workspace/new-api-rs/README.md`
- `/Users/jlu/workspace/new-api-rs/docs/architecture.md`
- `/Users/jlu/workspace/new-api-rs/docs/development-roadmap.md`
- `/Users/jlu/workspace/new-api-rs/apps/server/src/main.rs`
- `/Users/jlu/workspace/new-api-rs/apps/server/src/bootstrap.rs`
- `/Users/jlu/workspace/new-api-rs/apps/server/src/app.rs`
