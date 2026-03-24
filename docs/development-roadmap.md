# Development Roadmap

## Guiding Principle

The original roadmap started from a relay-first, dependency-minimizing sequence. That architectural
direction is still correct, but the execution priority has shifted now that the workspace is beyond
the pure skeleton phase.

That means:

- keep shared contracts stable
- preserve the relay-first architecture direction
- but prioritize the crates that most directly determine replacement readiness and behavior parity
- update the roadmap whenever a meaningful implementation slice lands so the document stays aligned
  with code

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

## Recommended Execution Strategy

If the team wants the fastest path to business value, follow this sequence:

1. finish the core contracts
2. finish the core relay domain
3. finish one real provider
4. finish the relay HTTP path
5. finish server composition
6. expand providers
7. harden admin and persistence
8. add async and platform integrations

This sequence avoids spending too much time on admin scaffolding or database plumbing before the main relay path is proven.

## Current Delivery Sequence

The actual implementation sequence currently being followed is:

1. make `http-admin` repository-backed instead of stub-only
2. make `topup` and `subscription` admin/self-service paths operational
3. turn `topup` and `subscription order` flows into real write paths with callback/state handling
4. expand `subscription plan` fields toward Go parity
5. turn richer plan fields into real rules
   purchase limits
   upgrade group
   duration
   reset strategy
6. add lifecycle maintenance
   expiration
   reset scheduling
   background workers
7. close the remaining low-coupling `http-admin` Go compatibility slices before deeper provider work
   channel admin helper routes
   model sync helpers
   deployment/task/mj compatibility routes
   passkey and OAuth helper routes
   public utility and status helper routes
8. only then continue pushing deeper relay/provider parity

## Progress Notes

The repository has now moved partway through the roadmap:

- the main relay JSON routes are no longer only stub DTO wrappers; they forward original request
  bodies into provider execution
- `http-admin` has repository-backed token, channel, model, and vendor endpoints
- `http-admin` user self, group, and subscription views now resolve from repository-backed state
- `http-admin` top-up flows now support create, admin complete, callback success/failure, and quota credit
- `http-admin` subscription flows now support plan CRUD, user/admin subscription views, order creation,
  payment callback completion/failure, admin bind, admin create, invalidate, and delete
- Go-style subscription admin aliases now exist under `/api/subscription/admin/*` while legacy admin
  compatibility routes continue to work
- `http-admin` option, log, setup, notice, and about views now resolve from admin state
- admin create/update flows now append audit log records that surface through `/api/log`
- transaction-backed admin write orchestration is starting to move into an internal service layer
- admin read-side view aggregation is also starting to move into internal services
- `topup` is now materially closer to Go admin parity:
  create/callback/complete semantics
  strict state transitions
  time fields
  detail/search/pagination
  option-driven pricing and payment info
- `subscription order` is now a real managed flow:
  user order creation
  callback completion/failure
  admin order list/detail/search/pagination
  provider payload exposure
- `subscription plan` is no longer a minimal DTO:
  price and currency
  duration
  subtitle
  sort order
  purchase limit
  upgrade group
  reset strategy
- richer plan fields now affect behavior instead of only shaping JSON:
  `max_purchase_per_user` limits order creation
  `upgrade_group` mutates user group state on bind/order completion
  `duration_*` generates subscription lifecycle time fields
  `quota_reset_*` drives reset scheduling
- subscription lifecycle maintenance is now partially operational:
  expired subscriptions are filtered out of active reads
  `expire_due_subscriptions` mutates stored state
  `reset_due_subscriptions` advances reset timing state
  background workers run subscription expiration and reset maintenance
- reset timing is now driven by plan reset strategy rather than only by billing cycle fallback
- newer subscription plan fields remain backward-compatible with older persisted admin query-store
  rows through serde defaults on the Rust side
- subscription instances now carry resettable quota state:
  `amount_total`
  `amount_used`
  `last_reset_time`
  `next_reset_time`
- reset maintenance now resets actual quota usage state instead of only advancing timestamps
- subscription repository now has a minimal request-level funding lifecycle:
  reserve
  settle delta
  refund
- request-level subscription funding now mutates `amount_used`, giving the reset worker a real
  quota state to restore
- relay request execution now has a subscription funding integration seam:
  server startup injects a subscription funding adapter into relay state
  relay request execution can reserve/settle/refund subscription-backed requests before falling
  back to wallet billing
- relay request context now captures billing preference, and request execution can honor
  `subscription_first`, `subscription_only`, `wallet_first`, and `wallet_only` source selection at
  the seam layer
- relay request events now expose the chosen funding source in success/failure messages, improving
  observability for wallet-vs-subscription billing behavior
- subscription-backed relay requests now write consume/refund billing events through the same relay
  billing log path as wallet-backed requests, so source differences stay observable without losing
  log consistency
- `subscription_only` failures now return an explicit billing-related HTTP mapping instead of a
  generic 500, reducing ambiguity at the relay boundary
- admin now exposes subscription reservation diagnostics, so request-level subscription funding is
  inspectable outside of tests and internal state
- subscription reservation diagnostics now include richer context:
  username
  plan identity
  current subscription quota snapshot
- stale subscription reservation cleanup is now implemented in repository logic and wired into a
  dedicated background worker
- relay success responses now expose billing source/reserved/settled values via response headers,
  making request-result-side billing state observable without relying only on logs
- reservation records now keep explicit terminal audit information:
  status
  settled amount
  finalized time
  instead of disappearing immediately after every terminal transition
- admin reservation diagnostics now support status-based operational filtering and expose both
  terminal audit state and current quota snapshot in one place
- relay failures that occur after billing starts now also return billing headers, so request-result
  snapshots are available on both success and failure paths
- reservation diagnostics now support multi-dimensional filtering
  keyword
  status
  user
  plan
  and sort terminal states by newest activity first
- reservation diagnostics now include status aggregation counts, making the list endpoint usable as
  a lightweight operational summary rather than only a raw table
- billing headers now expose not only source/reserved/settled, but also billing session state and
  terminality, making request-result-side billing snapshots more complete
- reservation diagnostics now also expose amount aggregation by status, giving operators a quick
  sense of reserved vs settled volume without manual summation
- reservation diagnostics now support time-range filtering and can act as a lightweight
  operational report instead of only an inspection endpoint
- reservation diagnostics now also expose grouped user/plan summaries, not only raw rows and
  status totals
- reservation diagnostics now also expose created-time bucket summaries for lightweight
  time-distribution reporting
- reservation diagnostics now expose both row-level detail and grouped operator summaries:
  status
  user
  plan
  created-time buckets
- reservation list summaries now also expose time-window bounds, making the result directly usable
  as a lightweight operational time-range report
- reservation diagnostics now also expose finalized-time bucket summaries, so operators can compare
  creation distribution with terminal completion distribution
- reservation diagnostics now expose status-by-finalized-day breakdowns, giving the admin surface a
  basic terminal-state trend view
- a dedicated reservation summary endpoint now exists, so consumers can fetch aggregated
  diagnostics without requesting row-level lists
- billing result headers now also expose billing preference and request key, making single-request
  billing snapshots more self-describing
- billing result headers now also include a single structured snapshot header, reducing the need to
  reconstruct billing context from multiple independent headers
- billing start failures now also emit structured billing snapshot metadata, so
  `subscription_only` and similar early failures remain observable through the same result channel
- relay request context billing state now carries a fuller structured snapshot
  preference
  source
  request key
  reserve/settle values
  state
  terminal flag
- user-level subscription self-service now exposes and persists billing preference, reducing
  dependence on ad hoc request headers as the only source-selection input
- relay request building can now prefer persisted user billing preference (when session identity is
  present) before falling back to explicit header override or default behavior
- relay billing snapshots now indicate not only the effective preference, but also where that
  preference came from: header, persisted user setting, or default
- relay source selection now honors persisted user billing preference when session identity is
  available, with request headers acting as explicit overrides rather than the only input
- a dedicated internal relay billing debug endpoint now exists, exposing billing events and optional
  user/token quota snapshots without relying on ad hoc logs
- the relay billing debug endpoint now supports `request_key`-scoped inspection with structured
  event parsing, per-request amount summaries, and recent request-key discovery for operator lookup
- reservation summary now supports dedicated ranking-style views for top users and top plans by
  volume, pushing the admin diagnostics closer to a lightweight operations report
- reservation diagnostics now expose anomaly flags and anomaly-only filtering, so stale, orphaned,
  mismatched, and overdrawn reservation states can be isolated without manual row inspection
- subscription order creation and callback flows now distinguish business validation/conflict
  failures from internal failures, keeping purchase-limit, inactive-plan, and post-terminal
  callback paths out of generic 500 handling
- subscription-backed relay billing now has mirrored terminal-state coverage for interrupted
  streams and post-billing provider failure paths, reducing the chance that wallet and subscription
  funding semantics drift apart during relay work
- relay billing snapshot projection now has a shared helper, and the internal billing debug endpoint
  can expose an inferred request snapshot through the same shape used by response headers
- relay billing debug now also keeps request-key scoped formal snapshots in the in-memory billing
  store, reducing dependence on post-hoc event inference for request-level inspection
- formal relay billing snapshots now also carry actor/token and quota context, so request-level
  debug views can show billing state together with lightweight quota reconciliation data
- formal relay billing snapshots now also include channel, attempt count, status code, and last
  error context, moving the internal billing debug view closer to a real request execution trace
- key admin responses now have fixture-backed contract snapshot tests, starting the API-shape
  freeze process for replacement-critical operator and self-service endpoints
- operator-facing subscription order and reservation summary endpoints now also have fixture-backed
  response snapshots, extending admin contract freeze beyond self-service reads
- admin list-style operator responses now also have fixture baselines, including top-up history and
  reservation list views with pagination and aggregation fields
- operator detail responses now also have fixture-backed baselines for top-up, subscription order,
  and reservation inspection endpoints
- a dedicated DB/query inventory document now exists, enumerating current query keys, transactional
  write groupings, and compatibility-sensitive row shapes for future real-DB replacement work
- a follow-on DB table mapping draft now exists, turning query keys into proposed tables, indexes,
  and atomic transaction groups for the eventual real-DB migration path
- a Go-to-Rust compatibility matrix now exists for the currently implemented admin/subscription
  objects, making field-level parity gaps explicit before deeper DB replacement work
- the admin user row and `/api/user/self` response now carry persisted profile fields and parsed
  setting data instead of relying only on fixed fallback settings
- admin now also exposes operator-facing user list/detail/update routes with keyword/group
  filtering, pagination, and role-aware permission checks closer to the Go admin user surface
- admin user rows plus self/detail/list views now also expose `used_quota` and `request_count`,
  shrinking another user-model gap that matters for operator visibility
- admin user rows plus self/detail/list views now also expose inviter/affiliate state and
  `stripe_customer`, while `remark` is now surfaced only on admin user views to match the Go
  self-view contract more closely
- admin user rows plus self/detail/list views now also expose third-party identity fields
  `github_id`
  `discord_id`
  `oidc_id`
  `wechat_id`
  `telegram_id`
  `linux_do_id`
  closing another visible user-model parity slice without yet expanding user write semantics
- admin user update semantics now also cover those richer account fields
  third-party IDs
  affiliate state
  `remark`
  `stripe_customer`
  instead of only the earlier minimal profile/group/quota subset
- admin user management now also supports Go-style targeted binding cleanup via
  `DELETE /api/user/:id/bindings/:binding_type`, with role-aware permission checks
- admin user search is now also exposed through the Go-style `/api/user/search` alias instead of
  only the Rust-side `/api/user?keyword=...` shape
- user self-service now also supports `PUT /api/user/self`, covering the highest-value Go-style
  self-update semantics first:
  `language`
  `sidebar_modules`
  basic profile fields such as `display_name`
- user self-service now also supports Go-style affiliate-code retrieval through `GET /api/user/aff`
  with lazy code generation/persistence when the user row does not yet have an `aff_code`
- user self-service now also exposes `GET /api/user/models`; at the current stage it returns the
  enabled-model baseline from Rust model state using an OpenAI-style model object shape, ahead of a
  fuller Go-style group-ability mapping
- user self-service setting updates are now also exposed through the Go-style
  `PUT /api/user/setting` alias rather than only `PUT /api/user/self`
- user deletion flows now also exist:
  `DELETE /api/user/self`
  `DELETE /api/user/:id`
  with root self-delete blocked and admin delete still respecting same-level restrictions
- admin user management now also supports the Go-style `POST /api/user/manage` action endpoint for
  enable/disable/delete/promote/demote workflows
- admin user creation now also exists through `POST /api/user`, including duplicate-username
  rejection and role-ceiling enforcement relative to the acting admin
- self/admin OAuth binding compatibility endpoints now also exist:
  `GET /api/user/oauth/bindings`
  `GET /api/user/:id/oauth/bindings`
  `DELETE /api/user/oauth/bindings/:provider_id`
  `DELETE /api/user/:id/oauth/bindings/:provider_id`
  using the current third-party ID fields as the backing state
- user self-service now also supports `POST /api/user/aff_transfer`, turning part of `aff_quota`
  into normal `quota` with request-time validation for insufficient balance
- Go-style admin topup aliases now also exist:
  `GET /api/user/topup`
  `POST /api/user/topup/complete`
  reusing the current Rust admin topup management logic behind `/api/topup*`
- those Go-style admin topup aliases now also have explicit regression coverage for keyword-search
  list behavior and manual completion behavior
- Go-style end-user payment compatibility aliases now also exist:
  `POST /api/user/pay`
  `POST /api/user/amount`
  `POST /api/user/stripe/pay`
  `POST /api/user/stripe/amount`
  `POST /api/user/creem/pay`
  currently backed by the existing Rust topup write path with compatibility-oriented preview and
  checkout payload shapes rather than real third-party payment sessions
- subscription payment and preference compatibility moved another step closer to the Go frontend
  contract:
  `PUT /api/subscription/self/preference`
  `POST /api/subscription/stripe/pay`
  `POST /api/subscription/creem/pay`
  `PATCH /api/subscription/admin/plans/:id`
  with the new payment aliases reusing the current Rust subscription-order write path and the plan
  patch route mapping Go's enabled/disabled toggle to the Rust plan-status model
- subscription read-side contract now also moves closer to the current Go frontend:
  `/api/subscription/plans` and `/api/subscription/admin/plans` now return Go-style
  `{ plan: ... }` wrappers, `/api/subscription/self` now exposes `subscriptions` plus
  `all_subscriptions`, and `/api/subscription/admin/users/:id/subscriptions` now returns
  `subscription` wrapper rows instead of the earlier Rust-native list shape
- admin user-subscription creation now also accepts the Go frontend's minimal request body
  (`plan_id` without an explicit `cycle`), defaulting that missing cycle to `monthly`
- subscription plan create/update now also accept the Go admin frontend's `{ plan: ... }` payload
  shape, including aliases such as `title`, `total_amount`, `enabled`, and `custom_seconds`,
  while continuing to support the earlier Rust-native flat payload
- admin global user-subscription list/detail routes now also use the same Go-style `subscription`
  wrapper shape as the per-user admin subscription list, reducing contract drift inside the same
  resource family
- subscription plan wrappers now also expose real `custom_seconds`, `stripe_price_id`, and
  `creem_product_id` values from Rust plan state rather than fixed placeholders, and subscription
  wrappers now carry the stored `source` field from user-subscription state
- flat subscription plan/detail responses now also expose those same real plan fields, including
  `custom_seconds`, payment-channel identifiers, and plan timestamps, so the Go-style wrappers and
  the older Rust-native detail shape no longer drift apart on those fields
- subscription plan create/update now also maintain real `created_at` / `updated_at` values
  instead of leaving those newly exposed fields as inert placeholders
- admin subscription invalidation now uses `cancelled` semantics instead of treating operator
  invalidation as an expiry path, matching the current Go admin/user-facing status model more
  closely
- Go-style log stat endpoints now also exist:
  `GET /api/log/stat`
  `GET /api/log/self/stat`
  using the current Rust log rows to aggregate quota, request count, and token totals
- Go-style user log listing now also exists at `GET /api/log/self`, reusing the current Rust log
  filtering/pagination path with the user scope fixed to the session actor
- Go-style log cache inspection now also exists at
  `GET /api/log/channel_affinity_usage_cache`
  with the current Rust implementation returning a compatibility-oriented cached-token stats shape
  derived from log rows and query parameters instead of the full Go runtime cache backend
- Go-style log cleanup now also exists at `DELETE /api/log`, removing rows with
  `created_at <= target_timestamp` and returning the delete count
- log list/detail rows now also surface `channel_name` and `ip`, shrinking another admin-visible
  parity gap in the Go log model
- Go-style pagination aliases are now also accepted on `/api/log` and `/api/log/self`:
  `p`
  `ps`
  `size`
  while preserving the earlier Rust-side `page` / `page_size` compatibility path
- deprecated Go log search routes now also exist at:
  `GET /api/log/search`
  `GET /api/log/self/search`
  returning explicit deprecated responses instead of 404s
- Go-style quota data endpoints now also exist:
  `GET /api/data`
  `GET /api/data/self`
  currently derived from Rust log rows as hour-bucket aggregates rather than a dedicated
  `quota_data` table
- a Go-style token-scoped log endpoint now also exists at `GET /api/log/token`; at the current
  stage it uses session-scoped reads plus an explicit `token_id` query param rather than the full
  token-auth middleware path from Go
- a Go-style admin group listing endpoint now also exists at `GET /api/group`, sourced from the
  currently known user groups in Rust admin state
- `/api/user/groups` now also returns a Go-style group metadata map with `ratio` and `desc`
  fields instead of only a plain list
- the updated `/api/user/groups` and `/api/channel/models` response shapes now also have
  fixture-backed contract coverage, and `/api/group`, `/api/user/passkey`, `/api/user/2fa/status`
  are now also frozen into that baseline
- `/api/channel/test/:id`, `/usage/token`, and `/api/data/self` are now also frozen into the
  fixture-backed contract baseline
- `/api/channel/models_enabled`, `/api/channel/tag/models`, and `/api/channel/fetch_models/:id`
  are now also frozen into that fixture-backed contract baseline
- `/api/channel/test` list shape is now also frozen into that fixture-backed contract baseline
- `/api/log/stat`, `/api/log/self/stat`, and `/api/data` are now also frozen into that
  fixture-backed contract baseline
- `/api/vendors` and `/api/vendors/search` are now also frozen into that fixture-backed baseline
- `/api/models` and `/api/models/search` are now also frozen into that fixture-backed baseline
- `/api/token/search` and the typed-filter `/api/channel/search` response shapes are now also
  frozen into that fixture-backed baseline
- `/api/user/token` now also moves closer to Go behavior by lazily generating and persisting a
  user `access_token` in admin state rather than only returning a derived session token
- Go-style `/api/models/search` and `/api/vendors/search` aliases now also exist, using the
  current Rust list surfaces with simple keyword filtering and pagination as the first parity step
- admin model list/search now also include disabled models instead of filtering down to enabled
  ones only
- model and vendor delete routes now also exist:
  `DELETE /api/models/:id`
  `DELETE /api/vendors/:id`
  closing another management-action gap on two already-parity-heavy admin resources
- token and channel delete routes now also exist:
  `DELETE /api/token/:id`
  `DELETE /api/channel/:id`
  closing the same management-action gap on two more core admin resources
- token and channel batch delete routes now also exist:
  `POST /api/token/batch`
  `POST /api/channel/batch`
  covering another common Go admin bulk-operation path
- Go-style `/api/token/search` and `/api/channel/search` aliases now also exist, using the
  current Rust list surfaces with simple keyword filtering and pagination as the first parity step;
  `channel/search` now also supports `type`, `status`, `id_sort`, `model`, and Go-style `p`
  pagination, and channel list/search responses now also return `type_counts`
- Go-style channel model listing endpoints now also exist:
  `GET /api/channel/models`
  `GET /api/channel/models_enabled`
  and the `/api/channel/models` response now follows an OpenAI-style model object shape rather than
  a plain string list
- `POST /api/channel/:id/key` now also exists with a root-only permission check, closing another
  high-sensitivity admin action gap on the channel surface
- `GET /api/channel/test` and `GET /api/channel/test/:id` now also exist as first-pass local
  configuration diagnostics, ahead of a fuller upstream test/execution path
- `GET /api/channel/update_balance` and `GET /api/channel/update_balance/:id` now also exist as
  first-pass local balance-refresh compatibility actions, currently updating refresh timestamps
  without upstream balance polling
- `DELETE /api/channel/disabled` now also exists, removing non-enabled channels in bulk and closing
  another common channel-management action gap
- `POST /api/channel/copy/:id` now also exists, covering another common channel-management action
  path by cloning a channel into a new row; it now also supports Go-style `suffix` and
  `reset_balance` query handling, resetting runtime timing fields on the clone
- a first `POST /api/channel/multi_key/manage` compatibility slice now also exists, covering the
  front-end-critical multi-key management actions:
  `get_key_status`
  `disable_key`
  `enable_key`
  `enable_all_keys`
  `disable_all_keys`
  `delete_key`
  `delete_disabled_keys`
  using the current Rust `channel_info` JSON state instead of the fuller Go runtime model
- a first `channel/upstream_updates/*` compatibility slice now also exists:
  `POST /api/channel/upstream_updates/detect`
  `POST /api/channel/upstream_updates/detect_all`
  `POST /api/channel/upstream_updates/apply`
  `POST /api/channel/upstream_updates/apply_all`
  using local enabled-model state and channel `settings` metadata to emulate the current Go admin
  workflow without yet performing real upstream provider introspection
- additional channel operator helpers now also exist as local compatibility slices:
  `GET /api/channel/:id/codex/usage`
  `POST /api/channel/codex/oauth/start`
  `POST /api/channel/codex/oauth/complete`
  `POST /api/channel/:id/codex/oauth/start`
  `POST /api/channel/:id/codex/oauth/complete`
  `GET /api/channel/ollama/version/:id`
  with the current Rust implementation returning local/mock-compatible payloads that unblock the
  admin UI without yet invoking real Codex/Ollama upstream services
- Ollama channel model discovery is now also more internally consistent:
  `GET /api/channel/fetch_models/:id`
  returns richer model objects for Ollama channels, matching the existing richer Ollama response
  already used on the POST helper path, while non-Ollama channels still keep the simple string-list
  compatibility contract
- a first `models sync` compatibility slice now also exists:
  `GET /api/models/missing`
  `GET /api/models/sync_upstream/preview`
  `POST /api/models/sync_upstream`
  using current channel/model/vendor state to expose missing-model diff and local sync results
  without yet pulling real upstream metadata feeds
- a first `custom-oauth-provider` compatibility slice now also exists:
  `POST /api/custom-oauth-provider/discovery`
  `GET /api/custom-oauth-provider/`
  `GET /api/custom-oauth-provider/:id`
  `POST /api/custom-oauth-provider/`
  `PUT /api/custom-oauth-provider/:id`
  `DELETE /api/custom-oauth-provider/:id`
  using query-store-backed provider state and local discovery synthesis to unblock the root-only
  admin UI before deeper binding-table integration work
- a first `checkin` compatibility slice now also exists:
  `GET /api/user/checkin`
  `POST /api/user/checkin`
  together with `checkin_enabled` exposure on `/api/status`, using option-backed settings plus a
  local checkin record store to support the user settings calendar flow
- a first `deployments` compatibility slice now also exists:
  `GET /api/deployments/settings`
  `POST /api/deployments/settings/test-connection`
  `GET /api/deployments/`
  `GET /api/deployments/search`
  `POST /api/deployments/`
  `GET /api/deployments/:id`
  `PUT /api/deployments/:id`
  `PUT /api/deployments/:id/name`
  `DELETE /api/deployments/:id`
  plus the local helper endpoints required by the creation form
- deployment detail subroutes now also exist as local compatibility slices:
  `GET /api/deployments/:id/logs`
  `GET /api/deployments/:id/containers`
  `GET /api/deployments/:id/containers/:container_id`
  returning local container/log payloads that unblock the detail and log modals without yet
  integrating a real io.net backend
- deployment action routes now also exist as local compatibility slices:
  `POST /api/deployments/:id/start`
  `POST /api/deployments/:id/restart`
  `POST /api/deployments/:id/extend`
  `POST /api/deployments/batch_delete`
  updating local deployment state so the current admin UI can complete its main action flow
- deployment lifecycle projection is now also persisted back into local state on read:
  requested deployments that age into `running`
  expired deployments that age into `completed`
  terminating deployments that age into `destroyed`
  now write those transitions into the stored deployment row and event history, so later
  detail/log/capacity reads see the same lifecycle rather than re-deriving it independently
- first-pass read compatibility now also exists for task and Midjourney log surfaces:
  `GET /api/task/`
  `GET /api/task/self`
  `GET /api/mj/`
  `GET /api/mj/self`
  with Go-style pagination and basic filter passthrough on top of local query-store rows
- login-chain compatibility now also covers the currently used Go frontend 2FA / Passkey entry
  points:
  `POST /api/user/login/2fa`
  `POST /api/user/passkey/login/begin`
  `POST /api/user/passkey/login/finish`
  using local login-state compatibility responses ahead of deeper real WebAuthn/session semantics
- passkey self-service compatibility now also covers:
  `POST /api/user/passkey/register/begin`
  `POST /api/user/passkey/register/finish`
  `POST /api/user/passkey/verify/begin`
  `POST /api/user/passkey/verify/finish`
  so the personal settings and secure-verification flows are no longer blocked on missing routes
- the secure verification flow now also has a first local compatibility endpoint at
  `POST /api/verify`, covering the current `2fa` and `passkey` methods used by the frontend
- first-pass OAuth entry compatibility now also exists for the currently used frontend routes:
  `GET /api/oauth/state`
  `GET /api/oauth/:provider`
  `GET /api/oauth/wechat`
  `GET /api/oauth/telegram/login`
  `GET /api/oauth/email/bind`
  `GET /api/oauth/wechat/bind`
  `GET /api/oauth/telegram/bind`
  with local login/binding behavior ahead of deeper provider-specific OAuth/session semantics
- first-pass public/auth utility compatibility now also exists for:
  `GET /api/user-agreement`
  `GET /api/privacy-policy`
  `GET /api/home_page_content`
  `GET /api/pricing`
  `GET /api/verification`
  `GET /api/reset_password`
  `POST /api/user/reset`
  using option-backed content plus local verification-token storage for the visible frontend flows
- `GET /api/channel/tag/models` now also exists, returning the longest models string among
  channels that share a tag
- `POST /api/channel/tag/disabled` and `POST /api/channel/tag/enabled` now also exist, covering
  another common tag-scoped channel management action path
- `PUT /api/channel/tag` now also exists as a first-pass bulk tag edit endpoint, currently covering
  `new_tag`, `priority`, `weight`, `models`, `groups`, `model_mapping`, `param_override`, and
  `header_override`
- `POST /api/channel/batch/tag` now also exists for direct batch tag assignment across selected
  channels
- `POST /api/channel/fix` now also exists as a first-pass local ability repair action, currently
  fixing missing `test_model` membership in channel `models`
- a first `prefill_group` admin slice now also exists:
  `GET /api/prefill_group`
  `POST /api/prefill_group`
  `PUT /api/prefill_group`
  `DELETE /api/prefill_group/:id`
  and it now also has fixture-backed baseline coverage plus duplicate-name validation paths
- a first `redemption` admin slice now also exists:
  `GET /api/redemption`
  `GET /api/redemption/search`
  `GET /api/redemption/:id`
  `POST /api/redemption`
  `PUT /api/redemption`
  `DELETE /api/redemption/:id`
  `DELETE /api/redemption/invalid`
  and it now also has fixture-backed baseline plus duplicate-name / invalid-quota / count-limit /
  expiry validation, along with `status_only` update behavior
- redemption search and invalid-cleanup routes now also have explicit regression coverage, reducing
  drift risk before the future real-DB swap
- redemption detail/search and prefill-group filtered-empty responses are now also frozen into the
  fixture-backed admin contract baseline
- model/vendor create and update now also reject duplicate names with explicit business-facing
  `400` responses, reducing another admin behavior mismatch against Go
- `PUT /api/models?status_only=true` now also exists, matching the Go-side status-only update mode
  for admin model toggles
- `GET /api/channel/fetch_models/:id` and `POST /api/channel/fetch_models` now also exist as
  first-pass local model-discovery compatibility actions, currently using configured/local enabled
  model sets instead of upstream model fetches
- a Go-style token usage summary endpoint now also exists at `GET /usage/token`, returning a
  `credit_summary`-style response from Rust token state for Bearer-authenticated callers
- a minimal `GET /api/user/passkey` status endpoint now also exists as a first compatibility step,
  now backed by Rust user state, `DELETE /api/user/passkey` can clear self state, and
  `DELETE /api/user/:id/reset_passkey` can reset that state for admin workflows
- a minimal `GET /api/user/2fa/status` endpoint now also exists as a first compatibility step,
  now backed by Rust user 2FA fields
- a minimal `GET /api/user/2fa/stats` admin endpoint now also exists as a first compatibility
  step, now reporting basic counts from Rust user 2FA fields
- a minimal admin `DELETE /api/user/:id/2fa` route now also exists with the expected permission
  checks, pending future real 2FA-backed disable behavior
- basic self-service 2FA flow endpoints now also exist:
  `POST /api/user/2fa/setup`
  `POST /api/user/2fa/enable`
  `POST /api/user/2fa/disable`
  with state transitions backed by the current Rust user row fields
- `POST /api/user/2fa/backup_codes` now also exists, regenerating backup codes and refreshing the
  stored remaining-count field
- admin token rows and token APIs now carry a richer operational field set, including ownership,
  quota, expiry, model-limit, and cross-group-retry data closer to the Go token model
- token rows and token APIs now also persist a simple `allowed_ips` list, and `/usage/token`
  enforces that allowlist against forwarded client IP headers, reducing one of the remaining
  operator-visible token parity gaps
- relay token auth now also enforces that same `allowed_ips` allowlist against forwarded client IP
  headers before billing/provider execution begins, and relay request context now records the
  resolved client IP for downstream debug/audit use
- token list/detail responses are now also covered by fixture-backed contract snapshots, extending
  the admin contract freeze to the newly expanded token payload shape
- admin channel rows and channel APIs now carry richer operational fields such as type, weight,
  priority, base URL, and created time, and channel list/detail responses are now fixture-covered
- channel rows and channel APIs now also carry key/test-model/mapping/other-info style operational
  fields, narrowing another part of the Go admin channel gap
- channel rows and channel APIs now also carry setting/override/remark style config fields, pushing
  the Rust admin channel object closer to the Go operator-facing configuration surface
- channel rows and channel APIs now also carry organization/balance/tag-style runtime metadata,
  closing another visible slice of the Go channel model gap
- channel rows and channel APIs now also carry runtime-facing fields such as `used_quota`,
  `test_time`, `response_time`, `auto_ban`, and `settings`, moving list/detail payloads closer to
  the current Go admin frontend expectations
- channel list/search keyword matching now also covers `id`, `name`, `key`, and `base_url`
  instead of only the earlier name/group/model subset
- channel rows and channel APIs now also expose a first-pass `channel_info` payload; the current
  Rust implementation is intentionally minimal and only covers the front-end-critical multi-key
  shape used for icon/display branching
- `PUT /api/channel` now also preserves existing `channel_info` when the client does not send it,
  reducing accidental multi-key state loss during ordinary admin edits
- channel create/update routes now also accept a broader Go-style operational field set, including
  `type`, `key`, `base_url`, `openai_organization`, `test_model`, `priority`, `weight`,
  `tag`, `remark`, `model_mapping`, `status_code_mapping`, `setting`, `settings`,
  `param_override`, `header_override`, and `auto_ban`
- channel write-side validation now also moves closer to the Go admin form contract:
  `model_mapping`, `status_code_mapping`, `param_override`, and `header_override` are now checked
  for basic JSON validity before create/update and tag-bulk-edit writes are accepted
- admin log rows and `/api/log` now carry a richer Go-like field set and are included in the
  fixture-backed contract baseline instead of staying a minimal audit-only payload
- `/api/log` now also supports basic filtering and pagination, making the richer log payload usable
  as an operator-facing admin read surface rather than only a fixed dump
- log filtering and paginated log reads now also have fixture-backed regression coverage, extending
  the admin contract freeze to non-default `/api/log` query shapes
- `/api/log` now also supports created-time window filtering, and that time-window query shape is
  covered by fixture-backed regression tests
- `/api/log` now also supports type/channel/token/group filtering, and those multi-dimensional
  query shapes are starting to gain fixture-backed regression coverage too
- `/api/log` contract coverage now also asserts empty-result paging, `page_size` clamping,
  single-bound time filters, contains-vs-exact filter semantics, and invalid numeric query
  rejection, tightening replacement-critical admin read behavior beyond field parity alone
- `/api/log` now also accepts Go-style query aliases
  `username`
  `token_name`
  `model_name`
  `channel`
  `start_timestamp`
  `end_timestamp`
  so route-level compatibility is moving closer to the existing admin frontend/query contract

## Current Execution Priority

The roadmap above still explains how the workspace was staged, but the repository has now moved
beyond pure crate bootstrapping. The current execution priority should therefore be driven by
feature parity and operational replacement value, not only by dependency order.

### Priority Principle

Prioritize crates that most reduce the risk of replacing the Go backend in production:

1. admin resource parity
2. billing and subscription consistency
3. real persistence
4. relay and provider depth
5. async and platform jobs

### Current P0 Crates

- `http-admin`
- `domain-subscription`
- `domain-billing`
- `infra-db`

Reason:

- these crates define whether the Rust backend can support real operator workflows
- they also gate payment, quota, subscription, and persistence correctness
- current code progress confirms this priority rather than changing it

### Current P1 Crates

- `http-relay`
- `domain-relay`
- `domain-channel`
- `integration-codex`
- `domain-task`
- `apps/server`

Reason:

- relay is already functional, but still needs deeper parity work
- async jobs and server orchestration now have enough structure to support real business tasks
- once the current admin/subscription/billing line is stable enough, relay/provider depth becomes
  the next main pressure point

### Current P2 Crates

- `provider-openai-compatible`
- `provider-anthropic`
- `provider-gemini`
- `provider-platform`
- `provider-domestic`
- `provider-task`
- `infra-queue`
- `infra-cache`
- `infra-observability`
- `kernel`
- `relay-support`
- `provider-core`

Reason:

- these crates remain important, but they are no longer the highest-leverage place to invest next
  unless a parity milestone is blocked by them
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
- newer `http-admin` compatibility slices are now centered on closing direct frontend 404s rather
  than only expanding CRUD depth:
  public helper routes such as `/api/uptime/status`, `/api/ratio_config`, and `/api/status/test`
  now exist
  root option helper routes such as `/api/option/channel_affinity_cache`,
  `/api/option/rest_model_ratio`, and `/api/option/migrate_console_setting` now exist
  deployment create/list now also accepts `/api/deployments` without the trailing slash
- the next low-coupling user-entry compatibility slice is now also in place:
  `/api/user/register`
  `/api/user/epay/notify`
  `/api/user/waffo/pay`
  so the signup screen and the remaining legacy topup entry points no longer fail with route-level
  404s even though payment/provider semantics are still local compatibility implementations
- the next `channel` helper compatibility slice is now also in place:
  `POST /api/channel/:id/codex/refresh`
  `POST /api/channel/ollama/pull`
  `POST /api/channel/ollama/pull/stream`
  `DELETE /api/channel/ollama/delete`
  using local channel-state mutation and compatibility SSE payloads so the current admin modals can
  complete their primary flows without yet depending on real Codex/Ollama upstream integrations
- the `/api/models` contract collision is now partially resolved:
  normal authenticated users now receive the Go-style dashboard model map on `GET /api/models`,
  while admin/root callers still receive the admin model metadata list on the same path, reducing a
  replacement-critical route drift without moving the admin CRUD surface
- the legacy dashboard billing read surface is now also in place:
  `/dashboard/billing/subscription`
  `/v1/dashboard/billing/subscription`
  `/dashboard/billing/usage`
  `/v1/dashboard/billing/usage`
  with Go-style raw billing payloads backed by current Rust user/token quota state
- the public payment webhook surface is now also in place:
  `/api/stripe/webhook`
  `/api/creem/webhook`
  `/api/waffo/webhook`
  with local event normalization feeding the existing Rust topup/subscription completion paths
- `/api/status` is no longer only a thin liveness/config stub:
  the Rust response now carries a larger Go-style frontend config set for branding, navigation,
  OAuth, Turnstile, passkey, payment-display, and setup/legal flags
  and now also surfaces dashboard content blocks plus enabled custom OAuth providers from current
  admin/query-store state
- the deployment compatibility slice has also moved beyond static placeholder reads:
  local deployment records now keep event history, started/finished timestamps, derived
  GPU/container totals, and richer log/detail payloads so the detail/log modals behave more like a
  real backend even before io.net integration
  and deployment detail reads now project more Go-like derived fields such as `type`,
  `time_remaining`, `total_containers`, and `container_config`
  while deployment settings/resource helper routes now also expose provider/configured state and
  aggregated hardware/replica availability in shapes closer to the Go admin UI
  and price estimation now exposes a richer local cost breakdown instead of only a flat total
  while locations/test-connection now also expose richer wrapped metadata instead of only the
  thinnest placeholder payloads
  and create responses now also expose Go-style deployment summary fields such as `deployment_id`
  and `message`
  while rename / update / extend now also expose similar helper fields on top of the richer local
  summary payloads
  while the default local deployment settings now simulate an initialized io.net configuration
  instead of an always-disabled stub
  and test-connection now also works through the stored-key path instead of only explicit request
  payloads
  while deployment create/update now also preserves more of the frontend configuration payload
  instead of collapsing it into only a name/model/provider triple
  and the update-config flow now round-trips image/traffic/entrypoint/env/registry fields through
  the local deployment record
  while deployment detail now also projects stored hardware/location selection back into frontend
  detail flows
  and deployment name checks are now enforced consistently across check-name, create, and rename
  with a shared backend-side name format rule instead of relying only on frontend validation
  and the full update path now respects those same naming rules too
  while deployment list/create/update responses now also project richer summary fields instead of
  exposing only the raw local row shape
  and deployment list `status_counts` now returns a more stable fixed-bucket summary for frontend
  filters
  while local start/restart action responses now surface `deployment requested` semantics instead of
  collapsing immediately to `running`
  and local create now also starts in `deployment requested` so create/action/list semantics stay
  aligned
  and extend now accepts the frontend's `duration_hours` field instead of only the earlier local
  alias
  while extend now also rejects terminal states instead of mutating already ended deployments
  and deployment reads now apply a simple local lifecycle projection so requested deployments can
  age into running and expired deployments read as completed
  while hardware/location/replica availability is now derived from current local deployment usage
  instead of staying at fixed constants
  and create now also rejects local over-allocation instead of ignoring those computed capacity
  limits
  and create now also enforces location-scoped replica capacity instead of checking only global
  hardware totals
  and deployment containers/detail/log output now uses the same projected lifecycle status as the
  main list/detail surfaces
  with explicit regression coverage that requested deployments age into running on read
  while previously completed local deployments can now be restarted into a fresh requested window
  while delete and batch-delete now return richer local summaries instead of only the thinnest
  primitive results
  and full deployment update can no longer bypass local capacity checks or mutate terminal rows
  through the generic edit path
  and deleted deployments now flow through `termination requested` before reading back as
  `destroyed`, giving local ended-state views a more realistic lifecycle
  while repeated lifecycle reads now also persist the projected status change back into storage and
  event history, so scheduler-like transitions stop drifting across list/detail/log surfaces
  while `termination requested` deployments still hold local capacity and can no longer be
  extended during that interim state
  and container detail/list payloads now carry more of the operational fields the frontend already
  renders instead of forcing UI-side inference
  while deployment event history now also carries a minimal severity distinction instead of
  flattening every action into `info`
- the Codex channel helper slice now also writes back local channel state instead of only returning
  transient success payloads:
  channel-scoped OAuth completion persists generated OAuth key/account metadata
  and refresh/usage paths now read that persisted metadata
- the Codex OAuth helper pair now also behaves as a real local flow:
  channel-scoped start stores state/verifier
  channel-scoped complete validates the returned state before saving credentials
  and the generic non-channel helper path now follows the same stateful pattern
  while expired or mismatched callback inputs no longer consume the stored flow record first
  while complete/refresh/usage now also share richer persisted credential metadata and local expiry
  semantics instead of returning only success-shaped placeholders
  and expired local Codex credentials with refresh tokens now self-refresh on the next usage read
  while aged-out local OAuth flow state is no longer indefinitely reusable
  and explicit refresh now also has a real local failure path when the stored credential lacks a
  refresh token
  while channel-scoped complete / refresh now use a cleaner top-level helper contract
- the Ollama helper slice now also keeps richer local model metadata instead of only mutating plain
  model-name arrays, and the version endpoint exposes that metadata back to the admin UI
  while channel-level Ollama sync metadata is now also persisted so version queries and detail
  reads can share the same local state
  and the upstream model-fetch helper now returns richer object metadata for Ollama callers without
  breaking the legacy string-array shape used by the generic channel editor
- the OAuth/passkey compatibility slice now also includes real local state transitions instead of
  only unconditional success paths:
  OAuth callbacks validate and consume generated `state` values and switch into bind mode for
  logged-in users
  passkey verify finish writes a short-lived ready marker that `/api/verify` consumes once
- the login chain now also has a local pending-2FA step instead of treating `/api/user/login/2fa`
  as a free-standing success path:
  password login can return `require_2fa`
  and the follow-up 2FA endpoint now consumes a short-lived pending login record
- the practical next pressure point after these low-coupling admin slices remains the unresolved
  contract collisions and deeper semantics:
  richer provider-backed helper behavior for Codex/Ollama/deployments
  deeper dashboard/admin model semantics beyond the first-path route split
- relay/provider fidelity is also no longer only “JSON skeletons” on the easy paths:
  Anthropic `/v1/messages` now honors `stream=true` with a local SSE-compatible response
  and Gemini `streamGenerateContent` now routes into SSE mode instead of collapsing back to JSON

## Documentation Rule

From this point forward, every completed feature slice should update this roadmap so priority,
progress, and current behavior stay synchronized with the repository state.

Remaining major gaps are:

- replacing the in-memory query store with a real execution backend
- deciding how far token/channel persistence should move toward true database implementations
- broadening provider fidelity beyond stub-normalized responses
- relay stream terminal handling is now one step closer to replacement safety:
  SSE responses always end with a stable relay comment that carries request id / attempt /
  completion state / finish reason / usage visibility
  completed streams keep an explicit `[DONE]` terminator
  interrupted streams now persist an error-bearing billing snapshot instead of looking identical to
  clean success
- relay provider failures now also expose a more stable OpenAI-compatible error body:
  `type`
  `code`
  `retry_class`
  `request_id`
  instead of only returning a bare message string
  and provider-side auth / permission / not-found / rate-limit / overload statuses now normalize
  into stable relay HTTP codes instead of leaking arbitrary upstream codes straight through
  while relay-side early failures now also use explicit error codes such as
  `invalid_request`
  `missing_api_token`
  `model_not_allowed`
  `token_lookup_failed`
  instead of mixing message-only and code-bearing error bodies
  and provider-backed relay failures now also surface upstream-facing details like
  `provider_type`
  `provider_param`
  `upstream_status`
  without giving up the stable relay-side `type/code/retry_class` shell
  while retry-exhausted failures now also expose
  `attempt_count`
  `candidate_count`
  `using_group`
  `provider_kind`
  `base_url`
  `channel_id`
  `channel_name`
  so the final failure surface no longer depends on request logs to tell which candidate actually
  failed last
- provider-family error mapping is no longer only an OpenAI-compatible path:
  Anthropic and Gemini relay routes now also project provider-specific auth/permission failures
  into the same stable relay error shell with family-aware `provider_kind` / provider detail fields
  and those family routes now also cover additional typed upstream failures such as not-found and
  rate-limit / upstream-5xx paths instead of only one happy-path or one auth-path example
  and route-level bad-request (`400`) coverage now also exists for Anthropic and Gemini, not only
  support-layer assertions
- even the terminal `no_channel_available` branch now carries explicit selection context
  (`attempt_count=0`, candidate count, using group, provider kind)
  instead of collapsing back to a nearly context-free gateway error
- relay-side early failures such as missing API token, model disallow, and token lookup failure now
  also project candidate-count / group / provider-family context instead of remaining message-only
  preflight rejects
- the stable relay error contract now also carries the failing relay route path itself, so early
  failures and provider-backed failures can be attributed to a concrete entrypoint without
  cross-referencing headers or logs
  and it now also records whether the request was trying to use SSE or not via `stream_mode`,
  shrinking another common debugging blind spot on pre-stream failures
  while representative failure paths now also mirror route/provider-kind context into response
  headers instead of only the JSON body
  and provider-backed failures now also mirror `provider_code` plus normalized `stream_mode` into
  headers
  while successful relay responses now also carry route/provider-kind/stream-mode context headers,
  making success/error observability more symmetric
  and Anthropic/Gemini route-level success paths now also verify those headers directly
  while `x-upstream-status` is now present on successful responses too, not only failures
  and successful responses now also mirror operation and requested/upstream model identifiers into
  headers
  with Anthropic/Gemini route-level success paths now also explicitly checking those model headers
  and selected channel identity / attempt / base-url are now also present on successful responses
  including SSE success paths, so stream and non-stream relay responses no longer diverge on
  channel base-url observability
  while successful provider responses now also mirror `provider_request_id` into headers, making
  success-side upstream correlation available without waiting for a failure path
  and provider-backed failures now mirror that same channel-attempt/channel/base-url context into
  headers too
- family-specific provider failures now also have explicit billing-header regression coverage:
  Anthropic on wallet funding and Gemini on `subscription_only`
  and that coverage now also exists on routes that requested streaming but failed before the stream
  opened
  with both funding directions now covered at route layer too:
  Anthropic `subscription_only`
  Gemini wallet
  so route-level pre-stream failure header coverage now spans both families and both funding
  directions
- family routes that were asked to stream but fail before opening the stream now also prove they
  return the stable JSON error contract rather than accidentally switching to SSE
  including provider-family detail fields such as `provider_kind` and `provider_request_id`
  and route-level `stream + upstream 5xx` billing-header coverage now also exists for Anthropic and
  Gemini
  with both wallet and `subscription_only` directions now covered there as well
  with both wallet and `subscription_only` directions now covered on those family routes too
- relay retry behavior now also honors provider retry class instead of always falling through every
  candidate:
  `Never` and `SameChannel` failures stop immediately
  while `NextChannel` / `NextGroup` can continue through the candidate set
  and that retry-class behavior is now exercised on Anthropic and Gemini families too, not only on
  the OpenAI-compatible path
  while Anthropic and Gemini now also have explicit primary-failure fallback coverage, so
  family-specific retry behavior is no longer only inferred from OpenAI-compatible tests
  and support-layer tests now also pin Anthropic `429` as retryable plus Gemini `403` as
  non-retryable, making family-specific retry terminality explicit
  while Anthropic/Gemini `400`-class bad-request failures are now also pinned as
  `SameChannel`-terminal on both wallet and subscription billing paths
- provider-backed relay failures now also preserve the provider's original error text as
  `provider_message`, so normalization no longer hides the family-specific upstream wording
  and selected family routes now also expose a provider-side request handle as
  `provider_request_id`
  so relay failures can be correlated back to simulated upstream traces without reading internal
  logs first
  and provider-backed failures now also carry the raw family-shaped upstream error envelope as
  `provider_error`
  while still mirroring the same object under `upstream_error` for compatibility with the earlier
  relay field name
  with OpenAI-compatible preserving an OpenAI-style `error` object
  Anthropic preserving its `type/error/request_id` wrapper
  and Gemini preserving Google-style `status/details` payloads
  and that provider-side request handle is now also mirrored into response headers for
  provider-backed failures
  while provider-backed failures now also mirror `provider_type` and `upstream_status` into
  response headers
  and selected provider-backed failures now also mirror `provider_param` into headers
  and provider-backed failures now also mirror `provider_message` into headers for lightweight
  upstream error inspection without parsing JSON bodies
  and that request-handle coverage is no longer limited to one status per family:
  OpenAI-compatible, Anthropic, and Gemini error routes now exercise multiple typed failures with
  provider-side request identifiers
  while support and route tests now also verify raw OpenAI-compatible / Anthropic / Gemini
  `provider_error` payload shapes directly on both non-stream and pre-stream failure paths
  and the same provider-side request-handle concept now also exists on successful JSON/SSE
  responses across OpenAI-compatible, Anthropic, and Gemini families
- Anthropic and Gemini stream routes now also model interrupted-stream behavior instead of only
  happy-path SSE completion, pulling another high-risk relay replacement case into tested coverage
  and support-layer billing assertions now also cover those family-specific interrupted streams, so
  settle-vs-refund behavior is no longer only proven on the OpenAI-compatible path
  while those started-stream interruption paths now also preserve family-specific SSE error bodies
  instead of collapsing to one generic relay text event:
  Anthropic keeps an `api_error`-style event with provider request handle
  and Gemini keeps a Google-style `status/details` error payload with provider request handle
  with route and support tests now pinning those family-specific stream terminal payloads directly
  while provider-native stream usage detail now also starts surfacing in those SSE bodies instead
  of existing only in relay-internal settlement state:
  Anthropic streams now emit `message_delta.usage.output_tokens`
  and Gemini streams now emit `usageMetadata`
  including `subscription_only` funding on Anthropic and Gemini interrupted streams, so
  subscription-backed stream terminal behavior is now covered across multiple provider families
  while success-side JSON payload checks are now also more family-specific instead of only
  substring-based:
  Anthropic `/v1/messages` now pins `type/role/model/stop_reason/usage`
  and Gemini `generateContent` now pins `modelVersion/candidates.finishReason/usageMetadata`
  so payload and usage fidelity moves one step closer to provider-native success shapes
  while the remaining public-route happy-path assertions are no longer mostly text-presence checks:
  OpenAI-compatible `/v1/chat/completions` now also pins structured `choices/message/usage`
  and Anthropic/Gemini success-stream route tests now also pin provider-native usage/event fields
  while `/v1/models` and `/v1/models/:model` are now also covered as real compatibility contracts,
  not just “returns 200” smoke tests:
  list/detail payload shape plus relay/provider headers are now pinned on the public route
  and `/v1/audio/transcriptions`, `/v1/audio/speech`, and `/v1/embeddings` are now also verified
  as real public contracts with route/provider/model headers plus key payload fields, rather than
  remaining status-only or vector-only smoke coverage
  while `/v1/images/generations` and `/v1/rerank` now also have route-level payload/header
  contract checks, and shared support-layer chat/responses payload tests are no longer
  substring-only
  and `/v1/completions` plus `/v1/realtime` now also have public-route contract checks for
  relay/provider/model headers and key success payload fields, not only success smoke coverage
  while OpenAI-compatible `/v1/chat/completions` and `/v1/responses` now also have route-level
  stream-success contract coverage, not only non-stream success and pre-stream failure coverage
  and `/v1/completions` now also has route-level stream-success coverage instead of staying a
  non-stream-only public contract
  while OpenAI-compatible `/v1/responses` and `/v1/completions` non-stream success paths now also
  pin the fuller success-side header set instead of a narrower subset
  while the OpenAI-compatible adapter itself now also has explicit legacy-completions stream-success
  coverage, keeping route/provider expectations aligned on that path
  and the OpenAI-compatible adapter now also has a more coherent stream-success unit matrix across
  chat, responses, and legacy completions instead of mixing route-only and provider-only coverage
  and it now also has explicit realtime success-contract coverage, so the websocket session path is
  no longer only validated at the HTTP route layer
  with target/session/provider-request-id fields now also pinned directly on that realtime adapter
  path
  while started-stream interruption coverage at the OpenAI-compatible adapter layer now also spans
  chat, responses, and legacy completions instead of staying chat-only
  and support-layer started-stream interruption coverage now also includes OpenAI-compatible
  `responses` and `legacy completions`, not only chat completions
  and route-level started-stream interruption coverage now also includes those OpenAI-compatible
  `responses` and `legacy completions` paths, not only chat completions
  with those route-level interruption checks now also pinning the fuller success-side header set,
  not only the error event body
  while shared support-layer OpenAI-compatible stream assertions are now also more structured:
  success and interruption cases pin `event` / `delta` / terminal markers instead of only checking
  that some stream text exists
  and Anthropic/Gemini route-level SSE tests now also parse event JSON and assert provider-native
  fields directly, instead of only matching raw stream fragments
  while support-layer Anthropic/Gemini retry/stream tests now also parse SSE event JSON instead of
  relying on raw substring checks for happy-path event presence
  and provider/support unit tests for stream success/interruption now also pin more provider-native
  event fields directly, reducing the remaining raw substring dependence in the relay/provider test
  matrix
  while provider-family unit tests for successful JSON payloads now also assert structured fields
  more consistently, reducing the remaining payload substring checks in adapter-local coverage
  and OpenAI-compatible route/support stream terminal assertions now also pin structured event data
  and terminal markers more explicitly instead of relying on looser raw fragment matches
  while several remaining payload/url assertions are now exact-field checks rather than substring
  matches, including adapter-local success payloads and public image/audio route URLs
  and Anthropic/Gemini provider stream unit tests now also pin structured event fields more
  directly, not just the presence of raw SSE fragments
  while support-layer billing snapshot and stream termination checks now also lean on parsed helper
  assertions more often instead of raw string containment
  and several success-text assertions now also pin exact expected values instead of only checking
  that the upstream text contains a substring
  with more of those exact-value checks now extended across route/provider/support success paths,
  reducing one more band of fuzzy payload matching
  while Gemini `/v1beta/models` now also has a real route-level contract check instead of status
  smoke coverage, and provider stream unit tests now pin a few more exact success-side field values
  while Gemini model-surface coverage is now slightly deeper too, with stronger list/detail-style
  contract checks instead of only the main generate-content path
  and Anthropic provider-side model-surface unit coverage is now also explicit for list/detail,
  instead of relying only on the generic supported-operations smoke test
  while OpenAI-compatible provider-side model-surface unit coverage is now also explicit for
  list/detail, so all three primary provider families are aligned on that slice
  and the generic `/v1/models/:model` route now also has stronger provider-aware detail coverage
  for Anthropic and Gemini, instead of mostly OpenAI-centric verification
  while the generic `/v1/models` route now also chooses a provider-appropriate representative model
  instead of hard-coding the OpenAI default for every family
  and its provider-aware header contract is now more complete for Anthropic and Gemini too, not
  only the payload body
  while the generic model surface now also verifies more of the success-side header contract
  consistently across OpenAI-compatible, Anthropic, and Gemini paths
  including `channel-*` and `upstream-status` success headers on provider-aware list/detail paths,
  not only the earlier route/provider/model basics
  and provider-aware `/v1/models` list reads now also pin `provider_request_id` on Anthropic and
  Gemini, bringing the generic model list route in line with the rest of the success-side
  observability surface
  while the OpenAI-compatible public response surfaces now also have route-level stream-success
  coverage on both chat and responses, not only JSON success and pre-stream failures
  while relay terminal-comment assertions now also start moving onto parsed helper checks instead of
  relying only on raw `completed=/finish_reason=/total_tokens=` fragment matching
  and support-layer billing event assertions now also begin moving from colon-delimited string
  matching toward parsed event records, reducing another source of brittle test coupling
  with more subscription consume/refund cases now covered by those parsed billing-event checks
  and that parsed billing-record coverage now extends across more wallet and subscription retry /
  refund scenarios in support-layer verification
  while support-layer observability event assertions also begin moving from raw message fragments to
  parsed key/value checks for retry and stream terminal paths
  with that parsed observability coverage now spanning more retry-fallback and stream settle/refund
  scenarios instead of only a few representative cases
  and that helper-based observability verification now also covers more wallet/subscription terminal
  cases, continuing to reduce dependence on event message wording
  while success-path observability checks now also lean more on helpers instead of one-off field
  probes, making the support-layer compatibility checks more uniform
  while some remaining billing snapshot and realtime event checks are now also expressed through
  parsed helpers instead of raw header/message fragments
  and that helper-based coverage now reaches more success-side billing snapshot and realtime
  verification paths as well
  while `/v1/realtime` success coverage now also pins the fuller success-side header set,
  including `channel-*`, `upstream-status`, and provider request handle
  and support-layer `realtime` success verification now mirrors that fuller contract too, not only
  billing side-effects and event creation
  while some repeated provider-error expectation branches in support tests are now also centralized
  into helpers, reducing drift inside the compatibility matrix itself
  and helper coverage now also includes more common billing-event and stream-terminator assertions,
  further shrinking the remaining hand-written string checks
  while helper-based observability checks now also cover more retry-fallback paths, further
  shrinking the remaining raw message-fragment assertions in support-layer tests
  and stream-body completion/error patching now also leans on explicit SSE helper checks instead of
  ad-hoc raw string containment, tightening another small but central relay path
  while `realtime` success responses now also carry provider-side request handles, bringing that
  operation into the same success-side observability model as JSON and SSE relay paths
  and several success-text assertions now also pin exact expected values instead of only checking
  that the upstream text contains a substring
  and support-layer billing now also verifies provider-family retry terminality under
  `subscription_only` funding:
  Anthropic `429` retries then refunds
  Gemini `403` stops immediately and refunds
  while Anthropic/Gemini primary-channel failure can now also fall back successfully under
  `subscription_only`, covering subscription-backed retry success across multiple families
  and those subscription-backed retry-success checks now run directly at support layer for both
  Anthropic and Gemini
  including stream-mode fallback success on Anthropic and Gemini under `subscription_only`
  with support-layer assertions now also checking settled billing state and non-refund terminality
  on those family-specific stream fallback successes
  and the same family-specific stream fallback-success coverage now also exists on wallet funding,
  not only subscription-backed requests
  and the family-specific interrupted-stream matrix is now complete under `subscription_only` too:
  Anthropic and Gemini each have both settle-on-usage and refund-on-unknown-usage coverage
  while provider-error terminality under `subscription_only + stream` is now also covered:
  Anthropic `429` retries then refunds
  Gemini `403` stops immediately and refunds
  and Anthropic/Gemini `400`-class `SameChannel` terminality is now covered on
  `subscription_only + stream` as well
  and the same provider-error terminality coverage now also exists on wallet-backed stream requests
  including Anthropic/Gemini `400`-class `SameChannel` terminality on wallet-backed streams
  and OpenAI-compatible public relay routes are now covered at route level too, not only via
  support helpers:
  `/v1/chat/completions` and `/v1/responses` now directly verify success-side route/model/channel
  headers on real router entrypoints
  while typed upstream failures on those public routes now also pin preserved `provider_error`
  payloads
  and `stream=true` pre-stream failures on those OpenAI-compatible routes are now verified to stay
  on the stable JSON error contract instead of silently drifting into SSE behavior
  while `/v1/realtime` success parity is now tighter still:
  route and support-layer tests both pin `x-billing-source`, `x-billing-state`,
  `x-billing-settled`, and the structured `x-billing-snapshot` fields
  and support-layer observability checks now also pin the recorded realtime `session_id`,
  `attempt`, and zero-settle outcome through parsed event fields instead of only checking that an
  event exists
  while Anthropic and Gemini `unknown-usage` paths are now internally consistent with relay
  billing:
  when the provider response marks usage as unavailable, the JSON body and SSE payload now also
  omit `usage` / `usageMetadata` instead of leaking token counts that would contradict refund
  behavior
  and provider plus support-layer tests now pin that omission directly on interrupted-stream refund
  paths, reducing another billing-versus-payload parity risk
  while the generic model surface is now slightly less misleading and more failure-hardened:
  provider-side `/v1/models` payloads no longer duplicate the same model ID when `requested` and
  `upstream` are identical
  and route-level `/v1/models/:model` coverage now locks the structured 404 error contract across
  OpenAI-compatible, Anthropic, and Gemini providers, including `provider_type`,
  `provider_request_id`, `upstream_status`, and preserved raw provider error payloads
  while `provider-openai-compatible` now has stronger adapter-local guardrails too:
  family-native `status-404` errors are asserted directly at provider level instead of only through
  relay tests
  vendor patch hooks are now verified to mutate both outgoing request shape and returned provider
  errors
  and the billing-sensitive `unknown-usage` stream branches are now pinned directly across chat,
  responses, and legacy completions
  while support-layer observability parsing is now a little less wording-fragile:
  request-event helpers now parse a stable descriptor plus bare marker tokens from the event
  message instead of relying on broad raw substring checks
  and retry/json/stream/realtime assertions now share that parsed helper path, with a couple of
  remaining hand-written retry checks removed in favor of the common helpers
  while the support-layer stream/retry checks now also share a little more typed structure:
  repeated retry assertions are beginning to collapse into one helper
  and some OpenAI-compatible stream observability checks now assert parsed event fields like
  `settled` and `attempt` directly rather than only boolean helper results
  while a first batch of support-layer billing terminality checks now also shares one helper,
  reducing repeated `consume/refund` assertions across OpenAI-compatible stream interruption cases
  without changing the covered behavior surface
  and that same helper-based billing-terminality cleanup now also reaches the first
  Anthropic/Gemini interrupted-stream paths, reducing some family-specific assertion drift in the
  support-layer matrix
  while those same family-specific interruption paths now also begin sharing one stream-terminal
  helper for parsed event-field checks, reducing another small pocket of duplicated
  `stream interrupted + billing outcome` assertions
  while the first batch of family-specific refunded-error paths now also shares one helper for the
  `x-billing-source/x-billing-state + refund event` contract, reducing more repeated
  rate-limit/permission/bad-request refund assertions across wallet and subscription variants
  and that refunded-error helper coverage now also reaches a couple more subscription non-stream
  refund cases plus the realtime zero-amount billing assertion, continuing the slow compression of
  support-layer billing boilerplate
  while the retry-success support paths now also lean more on shared billing helpers:
  more wallet/subscription fallback-success cases now use common consume/refund assertions
  and the remaining subscription stream refunded-error cases now also use the shared refunded-error
  helper rather than bespoke header-plus-event checks
  while one more legacy subscription interruption path now also uses the shared
  stream-terminal/billing helpers, continuing the cleanup of the last few one-off support checks

## Remaining Work Priority

The remaining work should now be driven by replacement risk, not by adding more route count.

### P0: Real Replacement Blockers

- `provider` / `relay` fidelity
  priority reason:
  current admin/query compatibility is already broad, but true replacement still depends on real
  provider semantics, especially stream handling, retries, upstream errors, and usage/billing
  reconciliation
- `infra-db` execution backend
  priority reason:
  the current query-store seam is useful for compatibility work, but final replacement needs a real
  execution backend and clearer transactional guarantees
- billing and subscription correctness under real relay load
  priority reason:
  this is the highest-risk behavior area after route parity because it can cause silent financial or
  quota drift

### P1: High-Value Admin Semantics

- `deployments` deeper lifecycle and scheduling semantics
  remaining focus:
  local state is now much richer, but it still lacks true scheduler/backend interaction and more
  realistic terminal transitions
- `channel` provider-helper semantics
  remaining focus:
  Codex and Ollama helpers now persist local state, but they still need more realistic upstream-like
  behavior and validation
- login / OAuth / secure-verification session semantics
  remaining focus:
  stateful behavior is much better than before, but still not at full Go parity for session
  lifetime, pending auth chains, and multi-step verification edge cases

### P2: Persistence Hardening

- token/channel persistence depth decisions
  remaining focus:
  decide how far these resources should move from compatibility-oriented storage to true DB-backed
  implementations
- schema and migration hardening
  remaining focus:
  turn the current DB inventory/mapping work into executable migration and validation strategy

### P3: Lower-Risk Compatibility Cleanup

- residual admin/frontend contract cleanup
  examples:
  small response-shape gaps
  minor naming differences
  optional helper metadata
- fixture coverage expansion for newly stabilized endpoints
  reason:
  these are useful polish tasks, but they are no longer the main blockers
