# Architecture

## Summary

`new-api-rust` is designed as a layered Rust workspace for a unified AI gateway backend. The core architectural idea is to keep business rules independent from HTTP, infrastructure, and vendor implementations.

The project is now intended to stand on its own as the primary Rust codebase. The original Go
backend is treated as a reference implementation for behavior parity and migration guidance, not as
the runtime root of this repository.

The intended request path is:

1. an external client calls a relay endpoint
2. the HTTP layer authenticates the request and builds request context
3. domain services resolve policy, channel, retry, and billing decisions
4. the relay layer builds a normalized provider request
5. a provider adapter invokes the selected upstream vendor
6. the system converts the result into relay outcome, usage, and billing state

## Crate Families

### `kernel`

Lowest-level shared primitives:

- IDs such as actor, token, request, and channel IDs
- shared enums
- request and error types
- cross-crate result contracts

This crate should remain small and stable.

### `relay-support`

Shared helper code used by relay and providers:

- payload shaping
- compatibility helpers
- token estimation
- media-related helpers

This crate should not own business policy.

### `provider-core`

The provider abstraction layer:

- `ProviderKind`
- `OperationKind`
- `Provider` and `TaskProvider`
- normalized provider request and response types
- provider registries

This is the contract that all provider implementations plug into.

### `domain-*`

Business logic and repository contracts live here.

#### `domain-user`

- token identity
- token policy
- auth and authz primitives

#### `domain-channel`

- channel snapshots
- selection policy
- retry state
- affinity and health decisions

#### `domain-billing`

- reserve, settle, refund lifecycle
- billing source selection
- quota and billing repository contracts

#### `domain-relay`

- relay execution plan
- provider request preparation
- relay outcome modeling
- response and error normalization at the domain level

#### `domain-subscription`

- user subscription state
- reservation and plan logic

#### `domain-task`

- asynchronous task domain contracts and commands

#### `domain-model`

- model metadata and vendor relationships

### `provider-*`

Concrete vendor implementations of `provider-core`.

Current provider families:

- `provider-openai-compatible`
- `provider-anthropic`
- `provider-gemini`
- `provider-platform`
- `provider-domestic`
- `provider-task`

These crates should focus on vendor-specific request shaping, header handling, patching, and response normalization.

### `http-*`

HTTP surface layer.

#### `http-relay`

Relay endpoints such as:

- `/v1/chat/completions`
- `/v1/responses`
- `/v1/embeddings`
- `/v1/completions`
- `/v1/messages`
- `/v1/images/generations`
- `/v1/audio/*`
- `/v1/rerank`
- `/v1/realtime`

#### `http-admin`

Administrative endpoints such as:

- system status
- setup and notices
- user self endpoints
- token management
- channel management
- model management
- vendor management
- options and logs

The current admin path is repository-backed. The default server composition injects an `AdminState`
that uses DB-backed seams for token, channel, model, and vendor repositories. Those DB-backed
repositories currently sit on top of `infra-db` query backends, with the default server runtime
using a file-backed query store derived from startup configuration.

The admin status route also surfaces backend metadata, including backend label, persistence flag,
and the resolved file-backed storage path when applicable.

This makes runtime backend selection observable without needing to inspect process environment or
startup logs.

At the route level, the current admin resource shape is:

- tokens: list, detail, key, create, update
- channels: list, detail, create, update
- models: list, detail, create, update
- vendors: list, detail, create, update

### `infra-*`

Infrastructure concerns.

#### `infra-config`

- startup config
- runtime config
- runtime reload and snapshot handling
- startup-time admin query backend selection

#### `infra-cache`

- cache primitives
- current in-memory cache-backed repository support

#### `infra-observability`

- request ID generation
- request logging
- service-level observability components

#### `infra-db`

- database executor, pools, transaction support
- in-memory typed query store
- file-backed query store
- sql-stub query store mode for bridging toward a real SQL-backed executor
- named query keys and typed query helpers for DB-backed seam repositories
- query backend abstraction for swapping storage implementations without changing higher-level repos
- pool-backed in-memory transaction runner support for transaction-scoped read/write tests

#### `infra-queue`

- worker registry and runner support

### `integration-*`

External platform integrations that do not fit cleanly into a single provider.

#### `integration-codex`

- OAuth-related flows
- credential refresh
- usage sync

### `apps/server`

Final composition layer:

- loads config
- builds application state
- registers providers
- wires routers
- spawns background workers
- starts the HTTP server

The current startup flow explicitly selects the admin query backend from startup config and builds
admin state from either a `memory`, `file`, or `sql-stub` DB seam.

## Reference Boundary

This repository should now be understood as:

- Rust workspace root: `new-api-rs`
- Go reference source: `reference/new-api-go`

That means the Go codebase is no longer the project root and should not define the structure of the
Rust workspace. Instead:

- Rust crates define the production architecture
- Go packages act as reference material for feature parity and migration validation
- module correspondence is a capability mapping, not a one-to-one file translation

In practice, a single Go package often maps onto multiple Rust layers:

- HTTP route surface
- domain contract
- repository seam
- infrastructure implementation
- final application wiring

This separation is intentional and should be preserved.

## Dependency Direction

The intended dependency direction is:

1. `kernel`
2. `relay-support`
3. `provider-core`
4. `domain-*`
5. `provider-*`
6. `infra-*`
7. `http-*`
8. `apps/server`

In practice some infra crates can be developed earlier, but domain code should remain independent from HTTP and app wiring.

## Current Execution Priority

Although the dependency direction above remains correct, the repository is now past the earliest
bootstrap phase. As a result, execution priority should be based on replacement risk and feature
parity, not only on dependency depth.

Current priority order is:

1. `http-admin`
2. `domain-subscription`
3. `domain-billing`
4. `infra-db`
5. `http-relay`
6. `domain-relay`
7. `domain-channel`
8. `integration-codex`
9. `domain-task`
10. `apps/server`

These areas now drive the highest-value work because they determine whether the Rust backend can
replace the Go backend for real operator workflows, quota consistency, subscription lifecycle, and
background orchestration.

## Current State

The architecture is already visible in the repository, but many implementations are still placeholders:

- the main relay routes use pass-through JSON request execution
- admin token, channel, model, and vendor flows are repository-backed
- admin token and channel resources already support create/update behavior on the DB-backed seam
- admin model and vendor resources expose list/detail routes backed by repository state
- admin's default runtime path now goes through file-backed DB seam repositories
- `infra-db` still does not use a real SQL driver, but it now supports multiple query backend
  implementations including `memory`, `file`, and `sql-stub`
- queue integration is still not central to the running path
- provider adapters are present, but platform depth still varies by vendor

That is expected for the current phase of the rewrite.
