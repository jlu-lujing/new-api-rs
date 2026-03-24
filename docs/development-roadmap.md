# Development Roadmap

## Guiding Principle

Develop in the order that minimizes interface churn, preserves the current crate architecture, and
turns the existing partial backend into a progressively working gateway.

That means:

- define stable shared contracts first
- harden the core relay path before chasing broad feature coverage
- wire one reliable provider path end to end before deepening all vendors equally
- strengthen persistence only after the route and service seams are stable enough
- expand admin and platform features after the gateway path is healthy

## Operating Rule

For this repository, roadmap progress is considered real only when each phase has:

- code changes merged into the runtime path
- passing verification (`cargo test` or relevant crate tests)
- manual QA against the actual feature or endpoint
- documentation updated where runtime behavior changed

## Recommended Crate Order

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

## Milestone 1: Foundation Contracts

Crates:

- `kernel`
- `relay-support`
- `provider-core`

Goal:

Establish the shared language and contracts used by all other crates.

Definition of done:

- shared error and result types are stable
- shared ID and request context types are stable
- provider kinds and operation kinds are stable
- normalized provider request and response contracts are stable

## Milestone 2: Runtime Basics

Crates:

- `infra-config`
- `infra-cache`
- `infra-observability`

Goal:

Make the application configurable and operable before deeper feature work.

Definition of done:

- startup config loads from environment
- runtime config snapshot and reload model exists
- cache-backed repository support is available
- request ID and logging components are usable by HTTP and workers

## Milestone 3: Core Relay Domain

Crates:

- `domain-user`
- `domain-channel`
- `domain-billing`
- `domain-relay`

Goal:

Implement the minimum business rules required for a real relay path.

Definition of done:

- token identity and token policy contracts exist
- channel selection and retry policy are defined
- billing reserve, settle, and refund semantics are defined
- relay plan, attempt, and outcome types are defined

## Milestone 4: First Real Provider

Crate:

- `provider-openai-compatible`

Goal:

Get the shortest useful end-to-end path working with one provider family first.

Why this provider first:

- it covers the most common relay shapes
- it is the easiest path to a practical first relay API
- it validates whether `provider-core` and `domain-relay` abstractions are sufficient

Definition of done:

- request normalization works for key operations
- response and usage normalization work for key operations
- the adapter is callable through the provider registry

## Milestone 5: Relay HTTP Surface

Crate:

- `http-relay`

Goal:

Expose the first usable external API.

Recommended endpoint order:

1. `/v1/healthz`
2. `/v1/models`
3. `/v1/chat/completions`
4. `/v1/responses`
5. `/v1/embeddings`
6. remaining media and specialized endpoints

Definition of done:

- request parsing works
- request context is built consistently
- relay path delegates into domain services and provider registry
- error mapping is coherent
- at least one major operation has integration-style tests

## Milestone 6: Server Composition

Crates:

- `apps/server`
- optionally early pieces of `integration-codex`

Goal:

Turn the crate graph into a running service.

Definition of done:

- application state is assembled in one place
- providers are registered
- relay and admin routers can be mounted
- background workers can be scheduled
- graceful shutdown works

## Milestone 7: Provider Expansion

Crates:

- `provider-anthropic`
- `provider-gemini`
- `provider-platform`
- `provider-domestic`
- `provider-task`

Goal:

Expand beyond the first provider once the core contracts have been validated.

Definition of done:

- each provider family implements the shared provider contract
- provider-specific patching and normalization stay local to the provider crate
- the relay path can choose among multiple registered providers

## Milestone 8: Admin and Persistence

Crates:

- `http-admin`
- `infra-db`
- `domain-model`
- `domain-subscription`

Goal:

Move from a relay skeleton to an operable platform.

Recommended admin order:

1. system status and setup
2. token management
3. channel management
4. model management
5. user self and subscription views
6. options and logs

Definition of done:

- admin endpoints stop returning only stub data
- key resources can be loaded from persistent storage
- model and subscription concepts are integrated into the service model

## Milestone 9: Async and Platform Integrations

Crates:

- `integration-codex`
- `domain-task`
- `infra-queue`

Goal:

Add platform-level background and asynchronous capabilities.

Definition of done:

- OAuth, credential refresh, and usage sync can run as managed background flows
- asynchronous task submission and retrieval have domain support
- queue-backed worker execution is available where needed

## Execution Phases From The Current Repository State

The repository is no longer at day-zero. The next work should therefore be executed as the phases
below rather than restarting from greenfield assumptions.

### Phase A — Documentation and execution scaffolding

Goal:

- make architecture and roadmap documents reflect the current codebase and the actual parity target

Definition of done:

- `docs/architecture.md` describes current runtime composition and major remaining gaps
- `docs/development-roadmap.md` defines executable milestones and verification expectations

### Phase B — Relay routing realism

Goal:

- remove the strongest remaining stub assumptions from the default relay path

Definition of done:

- default runtime relay channel data is not sourced only from hardcoded stub channels
- relay request execution uses repository-backed or refresh-backed channel state
- manual QA proves the main relay route still works after the routing change

### Phase C — Billing lifecycle integration

Goal:

- move the relay path closer to upstream semantics for reserve, settle, and refund behavior

Definition of done:

- relay execution records billing decisions through explicit reserve/settle/refund flow
- success and failure paths are tested
- manual QA shows observable billing-side behavior on an executed request path

### Phase D — Persistence hardening

Goal:

- strengthen the current `infra-db` seam toward more durable and less stub-shaped runtime behavior

Definition of done:

- admin/runtime storage behavior is no longer predominantly seeded-only
- file and/or stronger backend behavior is covered by tests
- status output still reflects active backend metadata correctly

### Phase E — Provider and control-plane expansion

Goal:

- deepen provider fidelity and close the highest-value admin/control-plane gaps

Definition of done:

- at least the primary provider families support realistic request/response normalization paths
- admin resources needed to operate the gateway are repository-backed and writable where required

### Phase F — Async and platform parity

Goal:

- centralize background flows and task-oriented capability where the upstream backend depends on them

Definition of done:

- worker-backed sync flows are managed from the runtime path
- async/task seams have domain support and verifiable behavior where implemented

## Recommended Execution Strategy

From the current repository state, the fastest path to business value is:

1. finish docs and phase definitions
2. harden relay routing inputs
3. integrate billing lifecycle into the relay runtime path
4. harden persistence and admin durability
5. deepen provider fidelity
6. expand task/async/platform support

This sequence uses the current working runtime as the base and avoids overinvesting in peripheral
areas before the gateway path is strong.

## Progress Notes

The repository has now moved partway through the roadmap:

- the main relay JSON routes are no longer only stub DTO wrappers; they forward original request
  bodies into provider execution
- `http-admin` has repository-backed token, channel, model, and vendor endpoints
- `http-admin` user self, group, and subscription views now resolve from repository-backed state
- `http-admin` option, log, setup, notice, and about views now resolve from admin state
- admin create/update flows now append audit log records that surface through `/api/log`
- transaction-backed admin write orchestration is starting to move into an internal service layer
- admin read-side view aggregation is also starting to move into internal services
- `infra-db` has a minimal typed query surface with named query keys
- the default admin runtime path uses file-backed DB seam repositories
- token and channel DB-backed seams support create and update against the in-memory query store
- model and vendor DB-backed seams support list/detail and save behavior against the in-memory query store
- the default server router now has integration coverage for admin token, channel, model, vendor, and relay chat paths
- `infra-db` now supports multiple query backend implementations behind a shared backend trait
- `infra-db` pools and executors now expose typed read/write helpers, and the in-memory
  transaction runner can execute against a pool-backed transactional seam
- startup config now controls admin backend selection through `ADMIN_QUERY_BACKEND`
- admin status responses now expose backend type, persistence flag, and backend path metadata
- server-level tests now verify backend selection behavior across `memory`, `file`, `sql-stub`,
  and file recovery scenarios

Remaining major gaps are:

- replacing the in-memory query store with a stronger execution backend
- removing the remaining hardcoded relay routing assumptions from app composition
- integrating fuller billing lifecycle behavior into relay execution
- broadening provider fidelity beyond stub-normalized responses
- deciding how far persistence should move toward true database implementations in this phase
