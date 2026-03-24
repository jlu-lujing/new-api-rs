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
- admin user self and operator user views now also expose quota usage and request-count style
  operational fields closer to the Go user model
- admin user views now also expose inviter/affiliate state plus `stripe_customer`, while admin-only
  `remark` stays hidden from `/api/user/self` to preserve Go-style self-view behavior
- admin user self/detail/list views now also expose third-party identity fields such as
  GitHub/Discord/OIDC/WeChat/Telegram/LinuxDO IDs
- admin `PUT /api/user` now also persists third-party identity, affiliate, remark, and
  `stripe_customer` style account fields instead of only updating the earlier minimal profile set
- admin now also supports clearing individual third-party bindings through
  `DELETE /api/user/:id/bindings/:binding_type`
- admin user search is now also available via the Go-style `/api/user/search` route in addition to
  `/api/user?keyword=...`
- user self-service now also supports `PUT /api/user/self` for language/sidebar-modules settings
  and basic profile updates such as `display_name`
- user self-service now also exposes `GET /api/user/aff`, lazily generating and persisting an
  affiliate code when one does not already exist
- user self-service now also exposes `GET /api/user/models`, currently returning the enabled-model
  baseline from Rust model state; that route now returns OpenAI-style model objects and is
  fixture-backed
- user self-service setting updates are now also available through the Go-style
  `PUT /api/user/setting` alias in addition to `PUT /api/user/self`
- user deletion flows now exist for both `DELETE /api/user/self` and admin
  `DELETE /api/user/:id`, with root/self and same-level permission guards
- admin user action management now also exists through `POST /api/user/manage`, covering
  enable/disable/delete/promote/demote style operations
- admin user creation now also exists through `POST /api/user`, with duplicate-username checks and
  same-level-or-higher role creation blocked
- self/admin OAuth binding compatibility endpoints now exist:
  `GET /api/user/oauth/bindings`
  `GET /api/user/:id/oauth/bindings`
  plus matching unbind aliases backed by the existing third-party ID fields
- user self-service now also supports `POST /api/user/aff_transfer`, moving affiliate quota into
  normal quota against the current user row
- Go-style admin topup aliases now also exist at `/api/user/topup` and
  `/api/user/topup/complete`
- those Go-style admin topup aliases now also have explicit regression coverage for keyword search
  and completion behavior
- Go-style log stat endpoints now also exist at `/api/log/stat` and `/api/log/self/stat`,
  backed by current Rust log aggregation
- Go-style user log listing now also exists at `/api/log/self`, backed by session-scoped filtering
  over the current Rust log rows
- Go-style log cleanup now also exists at `DELETE /api/log?target_timestamp=...`, deleting
  historical rows up to the requested timestamp
- deprecated Go log search placeholders now also exist at `/api/log/search` and
  `/api/log/self/search`, returning explicit deprecated responses instead of 404
- Go-style quota data endpoints now also exist at `/api/data` and `/api/data/self`, using current
  Rust log rows to build hour-bucket aggregates
- a Go-style token-scoped log endpoint now also exists at `/api/log/token`, currently using
  session-scoped + `token_id` filtered reads on top of Rust log rows
- a Go-style admin group listing endpoint now also exists at `/api/group`, backed by currently
  known user groups
- `/api/user/groups` now also returns a Go-style group metadata map instead of only a plain list
- the newer `/api/user/groups` map shape and `/api/channel/models` object shape now also have
  fixture-backed contract baselines, and `/api/group`, `/api/user/passkey`, `/api/user/2fa/status`
  are now covered too
- `/api/channel/test/:id`, `/usage/token`, and `/api/data/self` are now also covered by
  fixture-backed contract baselines
- `/api/channel/models_enabled`, `/api/channel/tag/models`, and `/api/channel/fetch_models/:id`
  are now also covered by fixture-backed contract baselines
- `/api/channel/test` list shape is now also fixture-backed
- `/api/log/stat`, `/api/log/self/stat`, and `/api/data` are now also covered by fixture-backed
  contract baselines
- `/api/vendors` and `/api/vendors/search` pagination/search shapes are now also fixture-backed
- `/api/models` and `/api/models/search` pagination/search shapes are now also fixture-backed
- `/api/token/search` and the typed-filter `/api/channel/search` shape are now also fixture-backed
- `/api/user/token` now lazily generates and persists a user access token instead of only deriving
  a transient session-style value
- Go-style `/api/models/search` and `/api/vendors/search` aliases now also exist, backed by Rust
  list results with lightweight keyword filtering and pagination
- admin `/api/models` surface now also includes disabled models instead of only enabled ones
- model and vendor delete operations now also exist at `DELETE /api/models/:id` and
  `DELETE /api/vendors/:id`
- token and channel delete operations now also exist at `DELETE /api/token/:id` and
  `DELETE /api/channel/:id`
- token and channel batch delete actions now also exist at `POST /api/token/batch` and
  `POST /api/channel/batch`
- Go-style `/api/token/search` and `/api/channel/search` aliases now also exist, backed by
  lightweight filtering over current Rust list results; `channel/search` now also supports
  `type`, `status`, and `id_sort`
- Go-style channel model listing endpoints now also exist at `/api/channel/models` and
  `/api/channel/models_enabled`; `/api/channel/models` now returns OpenAI-style model objects
- `POST /api/channel/:id/key` now also exists, with a root-only guard matching the high-risk nature
  of channel secret access
- `GET /api/channel/test` and `GET /api/channel/test/:id` now also exist as local configuration
  diagnostics, without upstream network probing yet
- `GET /api/channel/update_balance` and `GET /api/channel/update_balance/:id` now also exist as
  local balance-refresh compatibility actions that refresh `balance_updated_time`
- `DELETE /api/channel/disabled` now also exists, removing non-enabled channels in one action
- `POST /api/channel/copy/:id` now also exists, cloning an existing channel into a new channel row
- `GET /api/channel/tag/models` now also exists, returning the longest models string for channels
  sharing a tag
- `POST /api/channel/tag/disabled` and `POST /api/channel/tag/enabled` now also exist, allowing
  bulk status flips by tag
- `PUT /api/channel/tag` now also exists for batch tag edits such as renaming tags or adjusting
  priority/weight across matching channels; current Rust support also covers `models`, `groups`,
  `model_mapping`, `param_override`, and `header_override`
- `POST /api/channel/batch/tag` now also exists for directly assigning one tag to a selected set of
  channels
- `POST /api/channel/fix` now also exists as a local channel-ability repair action, currently
  ensuring `test_model` is present in `models`
- a first `prefill_group` admin slice now exists with CRUD at `/api/prefill_group` and
  `DELETE /api/prefill_group/:id`, plus fixture-backed baseline and duplicate-name validation
- a first `redemption` admin slice now exists with CRUD/search plus invalid-row cleanup at
  `/api/redemption*`, and it now also has fixture-backed baseline plus duplicate/invalid-quota
  validation coverage; create/update now also honor count limits, expiry validation, and
  `status_only` update mode
- model/vendor create and update routes now also reject duplicate names with business-facing `400`
  responses closer to the Go admin behavior
- `PUT /api/models?status_only=true` now also works, allowing status-only flips without requiring
  the full model payload
- `GET /api/channel/fetch_models/:id` and `POST /api/channel/fetch_models` now also exist as local
  model-discovery compatibility endpoints without upstream network fetching yet
- a Go-style token usage summary endpoint now also exists at `/usage/token`, returning a
  `credit_summary`-style payload from the current Rust token rows
- a minimal `GET /api/user/passkey` status endpoint now also exists, currently returning a disabled
  or enabled state from Rust user data; users can now self-delete it through `DELETE /api/user/passkey`
  and admin can reset it through `DELETE /api/user/:id/reset_passkey`
- a minimal `GET /api/user/2fa/status` endpoint now also exists, currently returning a disabled
  or enabled state from Rust user data
- a minimal `GET /api/user/2fa/stats` admin endpoint now also exists, backed by Rust user 2FA
  fields for basic counts
- a minimal admin `DELETE /api/user/:id/2fa` route now also exists with permission checks, as a
  first compatibility step ahead of real 2FA storage/actions
- basic self-service 2FA flow endpoints now also exist:
  `POST /api/user/2fa/setup`
  `POST /api/user/2fa/enable`
  `POST /api/user/2fa/disable`
- `POST /api/user/2fa/backup_codes` now also exists, regenerating backup codes against the current
  Rust 2FA state
- admin option, log, notice, about, and setup views now resolve from seeded state instead of
  local hardcoded payloads
- admin write routes now append audit log entries into admin state
- admin write routes are starting to converge on an internal service layer instead of embedding all
  write orchestration directly in route handlers
- admin read routes are also starting to share internal view-building services instead of
  duplicating repository aggregation logic in each handler
- `topup` is no longer only a demo flow; it now has create/callback/complete semantics, strict
  state transitions, detail/search/pagination, and option-driven pricing/info
- `subscription` is no longer only plan/view scaffolding; it now has order creation/callback,
  admin order management, admin user subscription management, richer plan fields, lifecycle time
  fields, and worker-backed maintenance hooks
- subscription reset scheduling is now driven by plan reset strategy, and both subscription
  expiration and reset maintenance are wired into background workers
- subscription instances now carry resettable quota state, and reset maintenance clears usage
  instead of only moving reset timestamps
- subscription funding is no longer only a trait boundary: the admin-backed subscription repository
  now supports minimal reserve/settle/refund behavior against `amount_used`
- relay composition now injects a subscription funding adapter, so subscription-backed billing is
  no longer confined to repository tests and maintenance paths
- relay request handling now records billing preference in request context and can choose
  subscription funding before wallet billing when configured to do so
- relay request observability now includes the chosen funding source in request event messages
- subscription-backed relay requests now also emit relay billing consume/refund events, keeping
  wallet and subscription source logging aligned
- `subscription_only` requests without available subscription funding now return a specific billing
  failure status instead of collapsing into a generic internal error
- admin now exposes subscription reservation list/detail diagnostics for request-level funding state
- those reservation diagnostics now include user, plan, and current subscription quota snapshot
- stale subscription reservations are now actively cleaned by repository logic and a dedicated
  maintenance worker
- relay success responses now include billing source and reserve/settle snapshot headers
- subscription reservation diagnostics now keep terminal audit state instead of only transient
  active reservation rows
- reservation diagnostics now support terminal-state filtering and richer operational context
- reservation diagnostics now also expose aggregated status counts for quick operator triage
- reservation diagnostics now also expose grouped user/plan summaries
- reservation diagnostics now also expose time-bucket style summary information
- reservation diagnostics now also expose summary time-window bounds
- reservation diagnostics now also expose finalized-time bucket summaries
- reservation diagnostics now also expose finalized-day terminal-state trend summaries
- reservation diagnostics now also support a summary-only endpoint for aggregated views
- reservation diagnostics now expose both row-level detail and grouped operator summaries
- reservation diagnostics now also expose anomaly flags, anomaly aggregation, and `anomalies_only`
  filtering for stale/orphaned/mismatched reservation states
- subscription order writes now return business-facing 400/409 responses for inactive plans,
  purchase-limit conflicts, and invalid post-terminal callbacks instead of collapsing into 500s
- subscription-backed relay paths now have explicit interrupted-stream and provider-failure billing
  terminal-state coverage alongside the wallet path
- relay billing snapshot headers and internal billing debug snapshots now share a common projection
  helper, reducing drift between response-time and debug-time views
- relay billing debug now stores request-key scoped formal billing snapshots and returns them ahead
  of event-derived inference when available
- those formal relay billing snapshots now also include actor/token and current quota context for
  lightweight request-level reconciliation
- formal relay billing snapshots now also include channel, attempt, status, and last-error
  execution context for request-level debugging
- key admin endpoints now have fixture-backed JSON contract snapshots for baseline response-shape
  regression coverage
- operator-facing subscription orders and reservation summary responses are now included in that
  fixture-backed admin contract baseline
- top-up history and reservation list operator responses are now also covered by fixture-backed
  contract snapshots
- top-up detail, subscription order detail, and reservation detail responses are now also covered
  by fixture-backed admin contract snapshots
- admin user rows and `/api/user/self` now carry persisted profile/status/email/setting data
  instead of returning only fixed self-setting defaults
- admin now also exposes operator-facing user list/detail/update routes with keyword/group
  filtering, paging, and role-aware permission checks
- admin token rows and token APIs now include user/quota/expiry/model-limit/retry fields beyond
  the earlier minimal name/group/status shape
- token list/detail responses are now included in the fixture-backed admin contract baseline
- admin channel rows and channel APIs now include type/weight/priority/base_url/created_time
  fields, and channel list/detail responses are part of the contract baseline
- channel rows and channel APIs now also include key/test_model/model_mapping/
  status_code_mapping/other_info fields closer to the Go channel model
- channel rows and channel APIs now also include setting/param_override/header_override/remark
  fields closer to the Go channel configuration surface
- channel rows and channel APIs now also include openai_organization/balance/balance_updated_time/
  tag fields closer to the Go channel runtime metadata surface
- admin log rows and `/api/log` now include richer log fields such as type/content/model_name/
  token_name/request_id/channel_id and are part of the contract baseline
- `/api/log` now also supports basic status/user/model/request_id filtering plus pagination
- filtered `/api/log` responses are now also covered by fixture-backed contract tests
- `/api/log` now also supports created_from/created_to time-window filtering
- `/api/log` now also supports type/channel_id/token_id/group filtering
- `/api/log` contract coverage now also locks down empty-result paging, page-size clamping,
  single-bound time filters, exact-vs-contains semantics, and invalid query rejection
- `/api/log` now also accepts Go-style query aliases such as `username`, `token_name`,
  `model_name`, `channel`, `start_timestamp`, and `end_timestamp`
- relay failures after billing start now also include billing headers, not only successful requests
- relay billing headers now include session state and terminality in addition to source and
  reserve/settle values
- relay billing metadata is now also available as a structured snapshot header
- the internal relay billing debug endpoint now supports request-key filtering, structured event
  parsing, per-request amount summaries, and recent request-key lookup
- reservation diagnostics now also expose amount totals grouped by status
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
See [`docs/db-query-inventory.md`](docs/db-query-inventory.md) for the current admin/query-store
read-write inventory and transaction grouping baseline.
See [`docs/db-table-mapping.md`](docs/db-table-mapping.md) for the current query-key to proposed
table/index/transaction mapping draft.
See [`docs/go-rust-compatibility-matrix.md`](docs/go-rust-compatibility-matrix.md) for the current
field-level compatibility matrix between Go reference models and Rust-side implemented objects.

## Recommended Development Order

The original crate order below reflects the early foundation phase, where interface stability and
dependency minimization were the primary concerns:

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

## Current Priority Shift

Now that the workspace is no longer in pure skeleton stage, the practical development priority has
shifted away from "lowest dependency first" and toward "highest parity and replacement value
first".

Current crate priority is:

### P0

- `http-admin`
- `domain-subscription`
- `domain-billing`
- `infra-db`

These crates now carry the highest replacement risk because they determine whether the Rust project
can support real admin operations, user self-service flows, quota consistency, and persistent state.

### P1

- `http-relay`
- `domain-relay`
- `domain-channel`
- `integration-codex`
- `domain-task`
- `apps/server`

These crates should continue to evolve in parallel with business-facing feature work, especially
for relay parity, async jobs, background orchestration, and platform integrations.

### P2

- `provider-*` depth improvements
- `infra-queue`
- `infra-cache`
- `infra-observability`
- `kernel`
- `relay-support`
- `provider-core`

These remain important, but they are no longer the highest-value place to spend the next unit of
implementation time unless a concrete business feature is blocked on them.

## Progress Discipline

The roadmap is now treated as a live delivery document. When a feature slice is finished, the
matching progress status in [`docs/development-roadmap.md`](docs/development-roadmap.md) should be
updated together with the code.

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
