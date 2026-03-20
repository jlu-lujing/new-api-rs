# new-api-rust

Rust workspace for the backend rewrite of a unified AI relay and admin platform.

The repository is intentionally organized as a multi-crate workspace. Its goal is not only to
rewrite an existing backend in Rust, but to separate the system into stable layers:

- shared kernel types and contracts
- domain logic for relay, channel routing, billing, users, subscriptions, tasks, and models
- provider adapters for multiple upstream AI vendors
- HTTP surfaces for relay APIs and admin APIs
- infrastructure modules for config, cache, database, queue, and observability
- a final server application that wires everything together

Current status:

- workspace layout is in place
- core relay, billing, channel, and provider abstractions exist
- relay core routes now pass through original JSON request bodies for the main API families
- admin routes now use repository-backed state instead of hardcoded stub payloads
- admin exposes token, channel, model, and vendor management resources
- admin user self, groups, and subscription views now resolve from repository-backed state
- admin option, log, notice, about, and setup views now resolve from seeded state instead of
  local hardcoded payloads
- admin write routes now append audit log entries into admin state
- admin write routes are starting to converge on an internal service layer instead of embedding all
  write orchestration directly in route handlers
- admin read routes are also starting to share internal view-building services instead of
  duplicating repository aggregation logic in each handler
- the server composes relay and admin state explicitly at startup
- `infra-db` now exposes typed query backends and pool/executor helpers across `memory`, `file`,
  and `sql-stub` modes
- implementation is still partial, but the workspace is beyond pure skeleton status

## Project Goal

The target product is a unified AI gateway backend with an admin surface.

In practical terms, this service is meant to:

- expose a single relay API for multiple upstream model providers
- route requests across channels based on model, group, priority, weight, and retry policy
- enforce token identity and token policy boundaries
- support quota reservation, settlement, and refund flows
- provide admin APIs for channels, tokens, models, vendors, users, options, logs, and system status
- support background workers for runtime refresh, credential refresh, and usage synchronization

Today the admin surface already includes:

- token list/detail/key/create/update
- channel list/detail/create/update
- model list/detail/create/update
- vendor list/detail/create/update
- user self/group/subscription views backed by admin repository state
- option/log/system informational views backed by admin state

## Workspace Layout

The workspace is split into a few main families of crates:

- `apps/server`
  - process entrypoint and dependency wiring
- `crates/kernel`
  - shared IDs, errors, enums, and request types
- `crates/domain-*`
  - business logic and repository contracts
- `crates/provider-*`
  - upstream provider abstractions and vendor-specific adapters
- `crates/http-*`
  - relay and admin HTTP routes
- `crates/infra-*`
  - config, cache, queue, database, and observability
- `crates/integration-*`
  - external platform integrations
- `crates/relay-support`
  - relay/provider shared helpers

See [`docs/architecture.md`](docs/architecture.md) for a fuller breakdown.

## Recommended Development Order

The recommended order is driven by dependency stability and shortest path to a working relay:

1. `kernel`
2. `relay-support`
3. `provider-core`
4. `infra-config`
5. `infra-cache`
6. `infra-observability`
7. `domain-user`
8. `domain-channel`
9. `domain-billing`
10. `domain-relay`
11. `provider-openai-compatible`
12. `http-relay`
13. `apps/server`
14. `provider-anthropic`
15. `provider-gemini`
16. `http-admin`
17. `infra-db`
18. `domain-model`
19. `domain-subscription`
20. `integration-codex`
21. `provider-platform`
22. `provider-domestic`
23. `provider-task`
24. `domain-task`
25. `infra-queue`

See [`docs/development-roadmap.md`](docs/development-roadmap.md) for the detailed milestone plan.

## Running Tests

```bash
cargo test
```

At the time of writing, the workspace test suite passes, but some crates still emit non-blocking warnings and many features are scaffold-level implementations.

## Current Default Runtime Shape

The default server build now composes:

- relay routes with explicit provider registry and cache-backed state
- admin routes with explicit injected `AdminState`
- admin default state using DB-backed seams for token, channel, model, vendor, user, and
  subscription repositories
- admin state currently chooses a file-backed query backend derived from `sqlite_path`
- `infra-db` still does not use a real SQL driver yet; it currently swaps between `memory`,
  `file`, and `sql-stub` query backends
- in-memory transaction runners can now execute against a real pool-backed executor seam for tests
  and future write-path integration

This means the project already exercises a realistic composition path even though the persistence backend is still in-memory.

The admin status endpoint now exposes:

- `admin_backend`
- `admin_persistent`
- `admin_backend_path`

so operators can directly see which admin backend is active and where file-backed state lives.

## Environment and Runtime

The current server defaults to:

- host: `0.0.0.0`
- port: `3000`
- node role: `master`

Startup and runtime configuration are loaded from environment variables via `infra-config`.

Important startup variables:

- `SQL_DSN`
  - primary DSN used to build admin persistence seams
- `LOG_SQL_DSN`
  - optional split log DSN
- `SQLITE_PATH`
  - base local path used to derive the default file-backed admin query store file
- `ADMIN_QUERY_BACKEND`
  - selects the admin query backend at startup
  - supported values: `file`, `memory`, `sql-stub`
  - current default: `file`
- `ADMIN_QUERY_STORE_PATH`
  - optional explicit path for the file-backed admin query store
  - if unset, the server derives a default path from `SQLITE_PATH`

For day-to-day verification, `/api/status` is the easiest way to confirm which backend the running
server selected.

## Documentation

- [`docs/architecture.md`](docs/architecture.md)
- [`docs/development-roadmap.md`](docs/development-roadmap.md)
