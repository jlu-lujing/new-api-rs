# Architecture

## Summary

`new-api-rust` is the Rust backend rewrite of a unified AI gateway and admin platform.

The system is intentionally organized as a multi-crate workspace so the core gateway rules remain
independent from HTTP delivery, storage details, and vendor-specific protocol code. The main design
goal is to preserve the upstream product shape while making the runtime more explicit, testable, and
 maintainable in Rust.

The target backend must support four coupled responsibilities:

1. relay multiple AI protocol families through a single backend
2. route requests across channels using model, group, priority, weight, affinity, and retry policy
3. enforce token and policy boundaries while tracking billing/quota lifecycle
4. expose an administrative control plane for operating channels, tokens, models, vendors, users, options, logs, and system state

## Request Flow

The intended relay request path is:

1. an external client calls a relay endpoint
2. the HTTP layer authenticates the request and builds request context
3. runtime-backed repositories load token, channel, and model state
4. domain services resolve policy, channel selection, retry strategy, and billing decisions
5. the relay layer builds a normalized provider request
6. a provider adapter invokes the selected upstream vendor
7. the system converts the provider result into relay outcome, usage, audit, and billing state
8. the HTTP layer returns a protocol-compatible response shape

The intended admin request path is:

1. an operator or authenticated user calls an admin endpoint
2. the HTTP layer resolves admin state and request identity
3. repository-backed services load or mutate managed resources
4. write paths emit audit-style log entries into admin state
5. the route returns a control-plane response and runtime metadata where relevant

## Current Runtime Composition

The running server composes through `apps/server`:

- `main.rs` builds the application, initializes runtime state, spawns workers, and serves axum
- `bootstrap.rs` owns worker planning, router composition, and startup orchestration
- `app.rs` wires the provider registry, relay route state, admin state, config store, and background services

At startup, the server currently builds:

- a `ConfigStore` containing startup and runtime configuration
- relay routes with explicit provider registry and cache-backed state
- admin routes with an injected `AdminState`
- a worker runtime for snapshot refresh, runtime reload, Codex credential refresh, and Codex usage sync

This already gives the repository a realistic runtime shape even though parts of persistence and
provider depth are still transitional.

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
that uses DB-backed seams for token, channel, model, vendor, user, and subscription repositories.
Those DB-backed repositories currently sit on top of `infra-db` query backends, with the default
server runtime using a file-backed query store derived from startup configuration.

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

Current reality: `infra-db` is still a persistence seam rather than a true production SQL driver.
It is already strong enough to support repository-backed state and backend selection, but it is not
yet the final persistence layer for full parity with the upstream backend.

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

## Parity Boundaries

The upstream Go backend is not just a thin OpenAI proxy. It is a coupled system made of:

- protocol-compatible relay APIs across multiple provider families
- channel routing and health management
- token identity and policy enforcement
- billing/quota reservation, settlement, and refund
- admin/control-plane APIs
- background synchronization workers

Rust parity therefore means more than matching route names. It requires preserving the request
state machine around auth, selection, retry, provider shaping, billing, and admin operability.

## Current State

The architecture is already visible in the repository, and several areas have progressed beyond pure
scaffolding:

- the main relay routes use pass-through JSON request execution for major API families
- admin token, channel, model, vendor, user, and informational views are repository-backed
- admin token and channel resources already support create/update behavior on the DB-backed seam
- admin model and vendor resources expose list/detail and save behavior against the current seam
- admin's default runtime path now goes through file-backed DB seam repositories
- `infra-db` supports multiple query backend implementations including `memory`, `file`, and `sql-stub`
- background workers are modeled and scheduled through explicit worker descriptors
- provider adapters are registered in the runtime and callable through the provider registry

The largest remaining architectural gaps are:

- relay routing still relies on a stub channel source in the default app wiring path
- billing lifecycle parity is not yet fully integrated through real relay execution decisions
- persistence is still transitional and not yet backed by a production-grade SQL implementation
- provider depth still varies by vendor family
- asynchronous task and queue-backed runtime paths are not yet central to the running service

That is the expected focus of the next implementation phases.

## Immediate Development Priorities

The next implementation steps should follow this order:

1. strengthen documentation and milestone definitions
2. replace stub-only relay routing inputs with repository-backed runtime state
3. integrate stronger billing lifecycle behavior into relay execution
4. harden persistence seams and admin durability
5. expand provider fidelity and deeper control-plane coverage
