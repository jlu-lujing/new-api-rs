# Go To Rust Compatibility Matrix

## Purpose

This document tracks field-level compatibility between the Go reference models and the current Rust
admin/query-store implementation. It is intentionally scoped to the parts that already matter for
replacement work:

- admin-facing resources
- subscription and top-up billing state
- request-level funding audit state

This is not a promise of full one-to-one schema parity. It is a migration guide for fields that are:

- already implemented in Rust
- known to affect behavior or external API shape
- likely to matter when replacing the query store with a real DB backend

Read this together with:

- [`db-query-inventory.md`](/Users/jlu/workspace/new-api-rs/docs/db-query-inventory.md)
- [`db-table-mapping.md`](/Users/jlu/workspace/new-api-rs/docs/db-table-mapping.md)

## Status Meanings

- `matched`
  the Rust side has a direct field or close equivalent already in use
- `renamed`
  the Rust side carries the same meaning under a different name or shape
- `partial`
  some of the meaning exists, but not all Go-side semantics are preserved
- `missing`
  currently absent from the Rust-side query-store surface
- `intentional divergence`
  Rust currently uses a narrower or reshaped model on purpose

## Users

Go source:
[`model/user.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/user.go)

Rust source:
[`user_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/user_db.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct identity mapping |
| `Username` | `username` | `matched` | used in self/admin views |
| `Role` | `role` | `renamed` | Go uses int role code, Rust stores role name string and derives role code in HTTP output |
| `Group` | `default_group` + `groups` | `partial` | Rust models default and membership groups separately; Go stores one main group string plus other behavior elsewhere |
| `Quota` | `quota` | `matched` | used by top-up and relay preference/debug work |
| `Setting` | `setting` | `matched` | Rust persists raw setting JSON and parses it for `/api/user/self` |
| `Status` | `status` | `matched` | Rust admin user row now stores enabled-style status directly |
| `UsedQuota` | `used_quota` | `matched` | Rust now carries it in admin user rows and user-facing/admin-facing user views |
| `RequestCount` | `request_count` | `matched` | Rust now carries it in admin user rows and user-facing/admin-facing user views |
| `AccessToken` | `access_token` | `partial` | Rust now lazily generates and persists a user access token, but does not yet model the full Go token-generation/uniqueness flow |
| `Email` | `email` | `matched` | direct |
| `DisplayName` | `display_name` | `matched` | direct |
| `AffCode` | `aff_code` | `matched` | Rust now carries affiliate code in user rows and user-facing/admin-facing user views |
| `AffCount` | `aff_count` | `matched` | direct |
| `AffQuota` | `aff_quota` | `matched` | direct |
| `AffHistoryQuota` | `aff_history_quota` | `matched` | direct |
| `InviterId` | `inviter_id` | `matched` | direct |
| `GitHubId` | `github_id` | `matched` | Rust now carries it in self/admin user views |
| `DiscordId` | `discord_id` | `matched` | direct |
| `OidcId` | `oidc_id` | `matched` | direct |
| `WeChatId` | `wechat_id` | `matched` | direct |
| `TelegramId` | `telegram_id` | `matched` | direct |
| `LinuxDOId` | `linux_do_id` | `matched` | direct |
| `StripeCustomer` | `stripe_customer` | `matched` | Rust now carries it in self/admin user views |
| `Remark` | `remark` | `partial` | Rust exposes it on admin user views but intentionally keeps it out of `/api/user/self`, matching Go self-view behavior |
| `billing_preference` | `billing_preference` | `matched` | Rust-only field in current admin row, but required for relay billing source selection |

Current Rust admin user surface:

- self view: `/api/user/self`
- self write: `PUT /api/user/self`
- self setting alias: `PUT /api/user/setting`
- self delete: `DELETE /api/user/self`
- self affiliate code: `GET /api/user/aff`
- self affiliate transfer: `POST /api/user/aff_transfer`
- self models: `GET /api/user/models`
- self OAuth bindings: `GET /api/user/oauth/bindings`
- self OAuth unbind alias: `DELETE /api/user/oauth/bindings/:provider_id`
- operator views: `/api/user`, `/api/user/:id`
- operator create: `POST /api/user`
- operator write: `PUT /api/user`
- operator manage actions: `POST /api/user/manage`
- operator delete: `DELETE /api/user/:id`
- operator OAuth bindings: `GET /api/user/:id/oauth/bindings`
- operator OAuth unbind alias: `DELETE /api/user/:id/oauth/bindings/:provider_id`
- targeted binding clear: `DELETE /api/user/:id/bindings/:binding_type`
- Go-style search alias: `GET /api/user/search`
- list query support: `keyword`, `group`, `page`, `page_size`
- current admin write coverage: profile, group membership, quota, usage counters, affiliate state,
  third-party IDs, `remark`, `stripe_customer`, billing preference, setting

Current known user-surface divergence:

- `/api/user/models` currently returns all enabled Rust models rather than the full Go
  group-ability-derived model set

Current route-compatibility additions beyond direct model fields:

- Go-style admin topup aliases exist at `/api/user/topup` and `/api/user/topup/complete`
- Go-style end-user payment aliases exist at:
  `POST /api/user/pay`
  `POST /api/user/amount`
  `POST /api/user/stripe/pay`
  `POST /api/user/stripe/amount`
  `POST /api/user/creem/pay`
  using compatibility-oriented preview/checkout payloads on top of the current Rust topup flow
- Go-style log stat endpoints exist at `/api/log/stat` and `/api/log/self/stat`
- Go-style user log listing exists at `/api/log/self`
- Go-style token-scoped log endpoint exists at `/api/log/token`
- Go-style log cache inspection exists at `/api/log/channel_affinity_usage_cache`
- Go-style log cleanup exists at `DELETE /api/log`
- Deprecated Go log search placeholders exist at `/api/log/search` and `/api/log/self/search`
- Go-style quota data endpoints exist at `/api/data` and `/api/data/self`
- Go-style admin group listing exists at `/api/group`
- Go-style `/api/models/search` and `/api/vendors/search` aliases exist
- `DELETE /api/models/:id` and `DELETE /api/vendors/:id` now exist
- `DELETE /api/token/:id` and `DELETE /api/channel/:id` now exist
- Go-style `/api/token/search` and `/api/channel/search` aliases exist
- channel list/search now also support Go-style `p` pagination, `model` filtering, and return
  `type_counts` alongside paginated items
- channel keyword search now also covers `id`, `name`, `key`, and `base_url` in addition to the
  earlier group/model matching
- channel create/update and tag-bulk-edit routes now also perform first-pass JSON validation for
  `model_mapping`, `status_code_mapping`, `param_override`, and `header_override`
- channel update now also preserves stored `channel_info` when that field is omitted by the client,
  moving one more step toward Go's edit semantics for multi-key channels
- Go-style `/api/channel/models` and `/api/channel/models_enabled` endpoints exist
- `POST /api/token/batch` and `POST /api/channel/batch` now exist
- Go-style token usage summary exists at `/usage/token`
- token rows and token APIs now also persist a simple `allowed_ips` list, and `/usage/token` now
  rejects forwarded client IPs outside that allowlist instead of only validating bearer presence
- `POST /api/channel/:id/key` now exists
- a first Go-style `/api/channel/multi_key/manage` compatibility endpoint now exists for key-status
  reads and basic enable/disable/delete operations on multi-key channels
- a first Go-style `/api/channel/upstream_updates/*` compatibility surface now exists for
  detect/apply flows, currently driven by local model state plus persisted channel settings rather
  than real upstream introspection
- local compatibility endpoints now also exist for `Codex` / `Ollama` admin helpers:
  `/api/channel/:id/codex/usage`
  `/api/channel/codex/oauth/start`
  `/api/channel/codex/oauth/complete`
  `/api/channel/:id/codex/oauth/start`
  `/api/channel/:id/codex/oauth/complete`
  `/api/channel/ollama/version/:id`
- the remaining `Codex` / `Ollama` action helpers now also exist as local compatibility routes:
  `/api/channel/:id/codex/refresh`
  `/api/channel/ollama/pull`
  `/api/channel/ollama/pull/stream`
  `/api/channel/ollama/delete`
  with Codex refresh currently persisting local refresh metadata into `channel_info`, and Ollama
  pull/delete currently mutating the local channel model list plus returning compatibility response
  shapes or SSE text rather than performing real upstream model management
- Ollama local state now also keeps simple per-model metadata in `channel_info` and exposes that
  richer metadata through `/api/channel/ollama/version/:id`, instead of only returning a bare
  version string plus implicit model-name lists
- Ollama channel state now also carries simple channel-level sync metadata such as
  `ollama_base_url`
  `ollama_last_sync_at`
  `ollama_version`
  `ollama_server_status`
  so version queries and channel detail reads can share the same local state
- `POST /api/channel/fetch_models` now also returns richer Ollama model objects when
  `type=4`, while non-Ollama callers continue to receive the earlier string-array shape used by the
  generic channel editor
- `GET /api/channel/fetch_models/:id` now follows that same richer-object behavior for Ollama
  channels instead of always returning only string names, while non-Ollama channel reads still keep
  the existing simple list shape
- channel-specific Codex OAuth completion now also persists the generated local OAuth key plus
  refresh/account metadata back into the channel record, so subsequent refresh and usage reads no
  longer operate only on the old seeded key shape
- Codex OAuth start/complete now also form a matched local flow instead of two unrelated helpers:
  start generates and stores per-channel `state` / `verifier`
  complete parses the callback input and validates the stored `state` before persisting the key
  and the generic non-channel Codex OAuth helper path now follows the same local state machine
  while expired or mismatched callback inputs now leave the stored flow record intact instead of
  consuming it before validation
- Codex complete/refresh/usage responses now also expose richer local metadata closer to the Go
  helper surfaces:
  `account_id`
  `email`
  `expires_at`
  `last_refresh`
  and local expiry now causes `usage` to surface an `upstream_status` failure instead of always
  reporting success
  while expired local Codex credentials that still have a refresh token now self-refresh on the
  next usage read, reducing drift between the explicit refresh helper and the usage helper
  and expired local Codex OAuth start-state is no longer indefinitely reusable once its query-store
  flow record ages out
  while explicit refresh now also has a tested local failure path when no `refresh_token` is
  present, instead of always succeeding
  and channel-scoped complete / refresh now use a more Go-like top-level success/data contract
  instead of a doubly wrapped envelope
- the earlier `/api/models` contract collision is now narrowed:
  non-admin callers on `GET /api/models` receive the Go-style dashboard
  `channel_type -> models[]` mapping, while admin/root callers continue to receive the Rust admin
  model metadata list shape on the same path; admin CRUD continues to live on the same resource
  with `POST /api/models`, `PUT /api/models`, `GET /api/models/:id`, and `GET /api/models/search`
- a first local compatibility surface now also exists for model sync helpers:
  `/api/models/missing`
  `/api/models/sync_upstream/preview`
  `/api/models/sync_upstream`
- a first local compatibility surface now also exists for root-only custom OAuth provider
  management:
  `/api/custom-oauth-provider/discovery`
  `/api/custom-oauth-provider/`
  `/api/custom-oauth-provider/:id`
- a first local compatibility surface now also exists for user check-in:
  `/api/user/checkin`
  plus `checkin_enabled` status exposure on `/api/status`
- a first local compatibility surface now also exists for deployment management:
  `/api/deployments/settings`
  `/api/deployments/`
  `/api/deployments/search`
  `/api/deployments/:id`
  `/api/deployments/:id/name`
  plus the hardware/location/replica/price-estimation helper endpoints used by the admin UI
- deployment detail helper routes now also exist:
  `/api/deployments/:id/logs`
  `/api/deployments/:id/containers`
  `/api/deployments/:id/containers/:container_id`
- deployment action helpers now also exist:
  `/api/deployments/:id/start`
  `/api/deployments/:id/restart`
  `/api/deployments/:id/extend`
  `/api/deployments/batch_delete`
- deployment collection routes now also accept the no-trailing-slash alias at `/api/deployments`
  in addition to `/api/deployments/`, matching the current frontend create flow more closely
- the local deployment compatibility state now also carries richer runtime-like fields instead of
  only static placeholders:
  `started_at` / `finished_at`
  progress and compute-minute counters
  per-deployment event history
  derived GPU/container totals
  and log output synthesized from recorded deployment events
- deployment detail reads now also project more Go-like derived fields instead of returning only
  the stored row:
  `type`
  `time_remaining`
  `time_remaining_minutes`
  `total_containers`
  `container_config`
  `brand_name`
  `hardware_name`
- deployment configuration/resource helper routes now also move closer to the Go admin frontend
  contract:
  `GET /api/deployments/settings` now returns `provider/configured/can_connect`
  `GET /api/deployments/hardware-types` now returns `hardware_types` plus `total_available`
  `GET /api/deployments/available-replicas` now returns `replicas` entries keyed by location
  `POST /api/deployments/price-estimation` now returns richer cost breakdown fields instead of only
  a single `total_price`
  `GET /api/deployments/locations` now also returns a wrapped location list with aggregated
  availability, and test-connection now exposes provider/validated metadata in addition to counts
  while create responses now also expose Go-style `deployment_id` / `status` / `message` fields
  alongside the richer local summary object
  and rename / update / extend now also expose similar Go-style helper fields on top of the richer
  local summary payload
- default local deployment settings now also include a seeded `io.net` enabled/configured state, so
  the settings/test-connection slice behaves more like an initialized backend instead of an always
  disabled stub
  and test-connection now succeeds both with an explicit `api_key` payload and with the stored
  seeded key path
- deployment create/update now also preserves more of the current frontend payload instead of
  collapsing it into a tiny local record:
  `hardware_id`
  `location_ids`
  `gpus_per_container`
  `duration_hours`
  `container_config`
  `registry_config`
- deployment update now also preserves the current update-config modal fields inside
  `container_config`, including image URL, traffic port, entrypoint, env/secret env variables, and
  registry credentials
- deployment detail now also projects `hardware_id` and `locations` from stored deployment config,
  reducing another frontend-side inference gap in the detail and extend-duration modals
- deployment name availability is now backed by real local uniqueness checks instead of only a
  fixed sentinel value:
  `GET /api/deployments/check-name`
  create
  and rename now share the same duplicate-name rule
- deployment naming now also applies a basic format rule aligned with the current frontend form:
  only letters, numbers, dashes, underscores, and Chinese characters are accepted
- full deployment updates now also respect those same name rules instead of bypassing them
- deployment list/create/update responses now also use a richer summary projection with fields such
  as `type`, `time_remaining`, `completed_percent`, `hardware_name`, and `hardware_quantity`
  instead of returning only the raw local storage row
- deployment list `status_counts` now also uses a stable fixed-bucket shape closer to the Go
  frontend expectation, including zero-valued buckets for common statuses instead of omitting them
- deployment action helpers now also return a more Go-like requested-state summary:
  local `start` / `restart` transitions surface `deployment requested` instead of pretending the
  deployment is already fully running
- deployment creation now also starts in the same local `deployment requested` state instead of
  jumping straight to `running`, making create/action/list semantics more consistent
- deployment extend now also accepts the frontend's `duration_hours` request field in addition to
  the earlier local `hours` field
- deployment extend now also rejects terminal local states such as `completed` / `destroyed` /
  `failed`, instead of extending them silently
- deployment reads now also apply a simple local lifecycle projection:
  `deployment requested` can age into `running`
  expired deployments read back as `completed`
  and list/detail/status-count views all use the same projected status
- deployment subresources now also use that same projected status:
  container lists
  container detail
  log output
  so the admin detail/log views no longer drift from the list view
  and long-lived `deployment requested` records now visibly age into `running` across those same
  reads instead of staying indefinitely in the requested bucket
  while previously completed local deployments can now be restarted into a fresh requested
  lifecycle window instead of remaining stuck in terminal state forever
- those projected deployment lifecycle transitions are now also persisted back into the local
  deployment row and event history instead of only existing in one response:
  `requested -> running`
  `running -> completed`
  `termination requested -> destroyed`
  so repeated detail/log/list/capacity reads converge on the same local scheduler view
- deployment deletion helpers now also return richer local summaries instead of only primitive
  counts / empty payloads:
  single delete exposes deleted deployment identity, previous status, and the projected row data
  batch delete now distinguishes deleted IDs from skipped / not-found IDs
- generic deployment update can no longer bypass local capacity validation or mutate already
  terminal / terminating rows, keeping the local scheduler view internally consistent with create /
  extend / delete
- deployment delete no longer only behaves like hard row removal from the caller's perspective:
  deleted deployments now enter `termination requested` first and later read back as `destroyed`,
  giving both lifecycle buckets a real local source
- container detail/list payloads now also expose more Go-like operational fields, including a
  readable `hardware` label plus `compute_minutes_*`, `time_remaining`, `locations`, and
  `container_config`
- deployment event history now also distinguishes at least one higher-signal severity:
  destroy events are marked `warn` instead of everything being flattened into `info`
- hardware/location/replica availability is now also derived from current local deployment usage
  instead of staying at fixed static totals, so resource helper endpoints move one step closer to
  real scheduling semantics
- deployment creation now also refuses requests that exceed the current local hardware capacity,
  instead of allowing unlimited over-allocation on top of the computed availability numbers
- deployment creation now also rejects requests whose selected locations cannot satisfy the
  requested replica count, instead of checking only global hardware capacity
- `termination requested` deployments now continue to count against local capacity until they age
  into `destroyed`, and they can no longer be extended during that interim state
- first-pass local compatibility routes now also exist for:
  `/api/task/`
  `/api/task/self`
  `/api/mj/`
  `/api/mj/self`
- first-pass login-chain compatibility routes now also exist for:
  `/api/user/login/2fa`
  `/api/user/passkey/login/begin`
  `/api/user/passkey/login/finish`
- first-pass passkey self-service compatibility routes now also exist for:
  `/api/user/passkey/register/begin`
  `/api/user/passkey/register/finish`
  `/api/user/passkey/verify/begin`
  `/api/user/passkey/verify/finish`
- a first local compatibility endpoint now also exists for secure verification finalization:
  `/api/verify`
- the passkey verification flow now also keeps a short-lived local `ready` marker in user setting
  state, and `/api/verify` consumes that marker once instead of treating any enabled passkey user
  as automatically verified
- first-pass local compatibility routes now also exist for OAuth entry and binding helpers:
  `/api/oauth/state`
  `/api/oauth/:provider`
  `/api/oauth/wechat`
  `/api/oauth/telegram/login`
  `/api/oauth/email/bind`
  `/api/oauth/wechat/bind`
  `/api/oauth/telegram/bind`
- OAuth/session compatibility now also includes two key stateful behaviors from the Go side:
  `/api/oauth/:provider` now consumes and validates generated OAuth `state` values
  and logged-in OAuth callbacks now follow a bind path instead of always returning login payloads
- the password-login chain now also includes a first local pending-2FA stage:
  `/api/user/login` returns `require_2fa` for users with 2FA enabled
  and `/api/user/login/2fa` now consumes a short-lived pending-login record instead of succeeding
  unconditionally
- first-pass local compatibility routes now also exist for public/auth utility flows:
  `/api/user-agreement`
  `/api/privacy-policy`
  `/api/home_page_content`
  `/api/pricing`
  `/api/verification`
  `/api/reset_password`
  `/api/user/reset`
- first-pass user entry/payment compatibility now also exists for:
  `POST /api/user/register`
  `GET|POST /api/user/epay/notify`
  `POST /api/user/waffo/pay`
  with self-signup currently backed by the existing Rust user-create path and the payment aliases
  backed by local topup state rather than real third-party signature verification or hosted Waffo
  order creation
- dashboard billing compatibility routes now also exist:
  `GET /dashboard/billing/subscription`
  `GET /v1/dashboard/billing/subscription`
  `GET /dashboard/billing/usage`
  `GET /v1/dashboard/billing/usage`
  returning the Go-style raw OpenAI billing objects rather than admin envelopes, with Rust
  currently resolving quota from either Bearer-token state or session user state instead of the
  original Go middleware/session pipeline
- public payment webhook entrypoints now also exist:
  `POST /api/stripe/webhook`
  `POST /api/creem/webhook`
  `POST /api/waffo/webhook`
  currently normalized into the existing Rust topup/subscription callback flows via local
  trade-no/status extraction rather than third-party signature verification
- `/api/status` now also carries a broader Go-style frontend config surface instead of only the
  earlier minimal runtime metadata:
  branding and navigation fields
  payment/display fields
  OAuth/Turnstile/Passkey flags
  setup/legal/check-in flags
  dashboard content blocks (`api_info`, `announcements`, `faq`)
  enabled custom OAuth providers from the current query-store state
  while still remaining primarily option-backed rather than driven by the full Go setting system
- local compatibility routes now also exist for public/platform helper flows:
  `/api/uptime/status`
  `/api/ratio_config`
  `/api/status/test`
  currently backed by option-state or local diagnostic placeholders rather than real Uptime Kuma,
  middleware counter, or ratio-setting implementations
- root option helper compatibility now also covers:
  `GET|DELETE /api/option/channel_affinity_cache`
  `POST /api/option/rest_model_ratio`
  `POST /api/option/migrate_console_setting`
- `GET /api/channel/test` and `GET /api/channel/test/:id` now exist as local diagnostic endpoints
- `GET /api/channel/update_balance` and `GET /api/channel/update_balance/:id` now exist as local balance-refresh endpoints
- `GET /api/channel/fetch_models/:id` and `POST /api/channel/fetch_models` now exist as local model-discovery endpoints
- `DELETE /api/channel/disabled` now exists
- `POST /api/channel/copy/:id` now exists
- `GET /api/channel/tag/models` now exists
- `POST /api/channel/tag/disabled` and `POST /api/channel/tag/enabled` now exist
- `PUT /api/channel/tag` now exists
- `POST /api/channel/batch/tag` now exists
- `POST /api/channel/fix` now exists
- A Go-style `GET /api/user/passkey` status endpoint exists, plus `DELETE /api/user/passkey` and `DELETE /api/user/:id/reset_passkey`
- A minimal Go-style `GET /api/user/2fa/status` endpoint exists
- A minimal Go-style `GET /api/user/2fa/stats` admin endpoint exists
- A minimal Go-style `DELETE /api/user/:id/2fa` admin route exists
- Go-style subscription/frontend compatibility aliases now also exist at:
  `PUT /api/subscription/self/preference`
  `POST /api/subscription/stripe/pay`
  `POST /api/subscription/creem/pay`
  `PATCH /api/subscription/admin/plans/:id`
  with the plan patch route mapping Go's enabled toggle into Rust's status-backed plan model
- subscription list/self/admin-user-subscription reads now also expose Go-oriented wrapper shapes
  (`plan` and `subscription` objects) instead of only the earlier Rust-native list payloads
- subscription plan create/update now also accept Go-style `{ plan: ... }` payloads and map
  common aliases such as `title`, `total_amount`, `enabled`, and `custom_seconds`
- admin global user-subscription list/detail routes now also expose the same Go-style
  `subscription` wrapper shape as the per-user admin subscription route
- subscription plan wrappers now also expose real `custom_seconds`, `stripe_price_id`, and
  `creem_product_id` values, and user-subscription wrappers now expose the persisted `source`
  field instead of route-level placeholders
- the flat Rust-native subscription plan/detail shape now also exposes those same real fields,
  reducing drift between the Go-oriented wrappers and the older compatibility surface

Current user gaps that still matter after admin list/detail/update:

- broader password/access-token lifecycle fields and account mutation semantics

## Current Highest-Priority Remaining Gaps

These are the biggest remaining gaps for true Go replacement, ordered by practical risk rather than
by how many routes are left.

- real relay / provider behavior
  current status:
  many admin and helper routes now exist, but provider execution, stream lifecycle, and upstream
  error/usage fidelity still lag behind the Go backend
- real persistence backend
  current status:
  the query-store seam is broad and useful, but final replacement still needs stronger DB-backed
  execution and migration guarantees
- deployment backend realism
  current status:
  the local deployment state machine is now much richer, but still does not represent a true
  scheduler/backend integration
- Codex / Ollama helper realism
  current status:
  local state and lifecycle are much better than before, but they still emulate provider-side
  behavior rather than actually talking to upstream systems
- auth/session edge semantics
  current status:
  OAuth, passkey, and 2FA now have meaningful local state transitions, but still not full Go parity
  on session lifetime and multi-step edge cases

## Subscription Plans

Go source:
[`model/subscription.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/subscription.go)

Rust source:
[`plan.rs`](/Users/jlu/workspace/new-api-rs/crates/domain-subscription/src/plan.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct identity mapping |
| `Title` | `name` | `renamed` | same business meaning |
| `Subtitle` | `subtitle` | `matched` | direct |
| `PriceAmount` | `price_amount` | `matched` | direct |
| `Currency` | `currency` | `matched` | direct |
| `DurationUnit` | `duration_unit` | `matched` | direct |
| `DurationValue` | `duration_value` | `matched` | direct |
| `CustomSeconds` | `custom_seconds` | `matched` | direct |
| `Enabled` | `status` | `partial` | Go uses boolean; Rust has `Draft/Active/Disabled` enum |
| `SortOrder` | `sort_order` | `matched` | direct |
| `MaxPurchasePerUser` | `max_purchase_per_user` | `matched` | direct |
| `UpgradeGroup` | `upgrade_group` | `matched` | direct |
| `TotalAmount` | `quota_amount` | `renamed` | same quota meaning under a renamed field |
| `QuotaResetPeriod` | `quota_reset_period` | `matched` | direct |
| `QuotaResetCustomSeconds` | `quota_reset_custom_seconds` | `matched` | direct |
| `StripePriceId` | `stripe_price_id` | `matched` | direct |
| `CreemProductId` | `creem_product_id` | `matched` | direct |
| `CreatedAt` / `UpdatedAt` | `created_at` / `updated_at` | `matched` | direct |

## User Subscriptions

Go source:
[`model/subscription.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/subscription.go)

Rust source:
[`user_subscription.rs`](/Users/jlu/workspace/new-api-rs/crates/domain-subscription/src/user_subscription.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct |
| `UserId` | `user_id` | `matched` | direct |
| `PlanId` | `plan_id` | `matched` | direct |
| `AmountTotal` | `amount_total` | `matched` | direct |
| `AmountUsed` | `amount_used` | `matched` | direct |
| `StartTime` | `start_time` | `matched` | direct |
| `EndTime` | `end_time` | `matched` | Rust uses `Option<i64>` |
| `Status` | `state` | `renamed` | Go stores string, Rust stores enum, with admin invalidation now mapped to `cancelled` rather than `expired` |
| `Source` | `source` | `matched` | direct |
| `LastResetTime` | `last_reset_time` | `matched` | direct |
| `NextResetTime` | `next_reset_time` | `matched` | Rust uses `Option<i64>` |
| `UpgradeGroup` | none on subscription row | `partial` | Rust applies upgrade-group side effects but does not persist it on subscription instance |
| `PrevUserGroup` | none | `missing` | absent |
| `CreatedAt` / `UpdatedAt` | none | `missing` | absent |

## Subscription Orders

Go source:
[`model/subscription.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/subscription.go)

Rust source:
[`repository.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/repository.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct |
| `UserId` | `user_id` | `matched` | direct |
| `PlanId` | `plan_id` | `matched` | direct |
| `Money` | `money` | `matched` | direct |
| `TradeNo` | `trade_no` | `matched` | direct |
| `PaymentMethod` | `payment_method` | `matched` | direct |
| `Status` | `status` | `matched` | direct |
| `CreateTime` | `create_time` | `matched` | direct |
| `CompleteTime` | `complete_time` | `matched` | Rust uses `Option<i64>` |
| `ProviderPayload` | `provider_payload` | `matched` | Rust uses `Option<String>` |
| username snapshot | `username` | `intentional divergence` | Rust keeps an explicit username snapshot not shown as a Go model field here |
| plan name snapshot | `plan_name` | `intentional divergence` | Rust keeps an explicit plan-name snapshot for admin responses |

## Subscription Reservations

Go source:
no single direct model struct found in the checked Go files; reservation-like request funding state
is modeled implicitly around subscription billing logic

Rust source:
[`subscription_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/subscription_db.rs)
and
[`repository.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/repository.rs)

| Rust field | Go parity status | Notes |
| --- | --- | --- |
| `request_id` | `partial` | required for Rust request-level funding audit; Go parity exists conceptually around request-scoped billing but not as a clearly mirrored standalone model in the inspected files |
| `user_id` | `partial` | same |
| `user_subscription_id` | `partial` | same |
| `amount` | `partial` | same |
| `created_time` | `partial` | same |
| `status` | `partial` | same |
| `settled_amount` | `partial` | same |
| `finalized_time` | `partial` | same |

This object should be treated as a Rust-explicit representation of behavior that is more implicit
in the Go codebase.

## Topups

Go source:
[`model/topup.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/topup.go)

Rust source:
[`repository.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/repository.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct |
| `UserId` | `user_id` | `matched` | direct |
| `Amount` | `amount` | `matched` | direct |
| `Money` | `money` | `matched` | direct |
| `TradeNo` | `trade_no` | `matched` | direct |
| `PaymentMethod` | `payment_method` | `matched` | direct |
| `CreateTime` | `create_time` | `matched` | direct |
| `CompleteTime` | `complete_time` | `matched` | Rust uses `Option<i64>` |
| `Status` | `status` | `matched` | direct |
| username snapshot | `username` | `intentional divergence` | Rust keeps username snapshot in admin rows for view assembly |

## Tokens

Go source:
[`model/token.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/token.go)

Rust source:
[`repository.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/repository.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct |
| `Key` | `key` | `matched` | direct |
| `Status` | `status` | `partial` | Go uses int status; Rust stores a simplified string status |
| `Name` | `name` | `matched` | direct |
| `Group` | `group` | `matched` | direct |
| `UserId` | `user_id` | `matched` | direct |
| `CreatedTime` | `created_time` | `matched` | direct |
| `AccessedTime` | `accessed_time` | `matched` | direct |
| `ExpiredTime` | `expired_time` | `matched` | direct |
| `RemainQuota` | `remain_quota` | `matched` | direct |
| `UsedQuota` | `used_quota` | `matched` | direct |
| `UnlimitedQuota` | `unlimited_quota` | `matched` | direct |
| `ModelLimitsEnabled` | `model_limits_enabled` | `matched` | direct |
| `ModelLimits` | `model_limits` | `partial` | Rust stores a typed list instead of the Go text blob |
| `CrossGroupRetry` | `cross_group_retry` | `matched` | direct |

Current token notes:

- Rust now persists a simple `allowed_ips` list on token rows and returns it from token list/detail
  routes
- `/usage/token` now enforces that list using forwarded client IP headers
- relay token auth now also enforces that list before billing/provider execution begins, and relay
  request context now carries the resolved forwarded client IP for debug/audit use
- full token delete semantics still remain

## Channels

Go source:
[`model/channel.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/channel.go)

Rust source:
[`repository.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/repository.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct |
| `Type` | `channel_type` | `matched` | direct |
| `Name` | `name` | `matched` | direct |
| `Key` | `key` | `matched` | direct |
| `TestModel` | `test_model` | `matched` | direct |
| `Group` | `group` | `matched` | direct |
| `Status` | `status` | `partial` | Go uses int status, Rust uses simplified string |
| `Models` | `models` | `partial` | Go stores one comma-delimited string, Rust uses `Vec<String>` |
| `Weight` | `weight` | `matched` | direct |
| `CreatedTime` | `created_time` | `matched` | direct |
| `BaseURL` | `base_url` | `matched` | direct |
| `OpenAIOrganization` | `openai_organization` | `matched` | direct |
| `Balance` | `balance` | `matched` | direct |
| `BalanceUpdatedTime` | `balance_updated_time` | `matched` | direct |
| `UsedQuota` | `used_quota` | `matched` | direct |
| `TestTime` | `test_time` | `matched` | direct |
| `ResponseTime` | `response_time` | `matched` | direct |
| `AutoBan` | `auto_ban` | `partial` | Go uses int semantics across more code paths; Rust currently stores and returns the same flag for admin compatibility |
| `ModelMapping` | `model_mapping` | `matched` | Rust stores the serialized mapping payload |
| `StatusCodeMapping` | `status_code_mapping` | `matched` | direct serialized payload |
| `Priority` | `priority` | `matched` | direct |
| `OtherInfo` | `other_info` | `matched` | direct serialized payload |
| `Setting` | `setting` | `matched` | direct serialized payload |
| `OtherSettings` / `Settings` | `settings` | `partial` | Rust now persists and returns the extra settings payload used by the Go admin frontend, but deeper semantics remain limited |
| `ParamOverride` | `param_override` | `matched` | direct serialized payload |
| `HeaderOverride` | `header_override` | `matched` | direct serialized payload |
| `Remark` | `remark` | `matched` | direct |
| `Other` | none | `missing` | absent |
| `Tag` | `tag` | `matched` | direct |
| `ChannelInfo` | `channel_info` | `partial` | Rust now exposes a minimal JSON payload for multi-key display compatibility, not the full Go runtime structure |

## Logs

Go source:
[`model/log.go`](/Users/jlu/workspace/new-api-rs/reference/new-api-go/model/log.go)

Rust source:
[`repository.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/repository.rs)

| Go field | Rust field | Status | Notes |
| --- | --- | --- | --- |
| `Id` | `id` | `matched` | direct |
| `UserId` | `user_id` | `matched` | direct |
| `CreatedAt` | `created_at` | `matched` | direct |
| `Type` | `log_type` | `matched` | Rust stores the same concept under a renamed field |
| `Content` | `content` | `matched` | direct |
| `Quota` | `quota` | `matched` | direct |
| `Username` | `user` | `partial` | Rust still uses a generic `user` field name, but now stores the actor name directly |
| `TokenName` | `token_name` | `matched` | direct |
| none | `model` | `intentional divergence` | Rust keeps a separate `model` field for relay/audit lookups in addition to Go-style `ModelName` |
| `ModelName` | `model_name` | `matched` | direct |
| `PromptTokens` | `prompt_tokens` | `matched` | direct |
| `CompletionTokens` | `completion_tokens` | `matched` | direct |
| `UseTime` | `use_time` | `matched` | direct |
| `IsStream` | `is_stream` | `matched` | direct |
| `ChannelId` | `channel_id` | `matched` | direct |
| `TokenId` | `token_id` | `matched` | direct |
| `Group` | `group` | `matched` | direct |
| `RequestId` | `request_id` | `matched` | direct |
| `Other` | `other` | `matched` | direct serialized payload |
| `Status` | `status` | `partial` | current Rust value is still a generic audit/result status string rather than a typed log status enum |
| `ChannelName` | `channel_name` | `matched` | direct |
| `Ip` | `ip` | `matched` | direct |

Current Rust `/api/log` query support:

- filters: `type`, `status`, `user`, `model`, `request_id`, `channel_id`, `token_id`, `group`,
  `created_from`, `created_to`
- pagination: `page`, `page_size`
- Go-style pagination aliases: `p`, `ps`, `size`
- Go-compatible aliases: `username`, `token_name`, `model_name`, `channel`, `start_timestamp`,
  `end_timestamp`
- matching note: `model` matches either Rust `model` or Go-style `model_name`; `user`,
  `request_id`, and `group` are substring filters, while `type`, `status`, `channel_id`, and
  `token_id` are exact filters

## Immediate Gaps That Matter Most

The most important remaining compatibility gaps are:

1. channel-side `channel_info`, multi-key state, and deeper runtime-operational metadata beyond the newly exposed basic fields
2. token deletion semantics
3. subscription custom duration seconds and subscription source/upgrade-group history fields
4. broader user account fields beyond the core profile set

Recent relay-side hardening:

- SSE relay responses now append a stable terminal relay comment carrying `request_id`, `attempt`,
  `completed`, `finish_reason`, and usage visibility, so stream end-state diagnostics are visible
  in-band instead of only through logs
- interrupted streams now persist a billing snapshot with an explicit error marker rather than
  looking identical to a clean success path
- relay/provider failure responses now include a more stable error object with
  `type`
  `code`
  `retry_class`
  `request_id`
  so provider-family routes stop collapsing all upstream failures into message-only JSON
- provider-side `401/403/404/429/529` style failures now normalize into stable relay-visible HTTP
  statuses and error types, avoiding invalid-status leakage and shrinking one more replacement risk
- relay-side early failures now also carry stable `code` values like `invalid_request`,
  `missing_api_token`, `model_not_allowed`, and `token_lookup_failed`, shrinking another contract
  gap between route-local validation and provider-backed failures
- provider-backed relay failures now also carry `provider_type`, `provider_param`, and
  `upstream_status`, so the Rust relay keeps a stable outer error contract while still surfacing
  upstream-specific error detail
- retry-exhausted relay failures now also carry `attempt_count`, `candidate_count`, `using_group`,
  `provider_kind`, `base_url`, `channel_id`, and `channel_name`, reducing the remaining
  observability gap between final error responses and internal retry logs
- Anthropic `/v1/messages` and Gemini `v1beta/models/*` routes now also exercise the same stable
  relay error contract instead of only the OpenAI-compatible path carrying the richer provider
  detail fields
- those family routes now also cover more than one typed upstream failure class, including
  auth/permission plus not-found, rate-limit, or upstream-5xx style errors, reducing another provider-family
  fidelity gap
- route-level `400` bad-request contract coverage now also exists on Anthropic and Gemini paths
- the `no_channel_available` terminal branch now also uses the richer relay error contract instead
  of falling back to a mostly context-free 502 response
- relay-side early failures now also carry selection context such as candidate count, group, and
  provider family instead of only the final provider-backed failures exposing that richer metadata
- the stable relay error body now also carries `route`, so error attribution no longer depends on
  external request metadata
- the stable relay error body now also carries `stream_mode`, so “declared stream but failed before
  opening the stream” is explicit in the response contract
- representative failure paths now also mirror route/provider-kind context into response headers,
  instead of requiring body parsing for all attribution
- provider-backed failures now also mirror `provider_code` and normalized `stream_mode` into
  headers
- selected provider-backed failures now also mirror `provider_param` into headers
- successful relay responses now also carry route/provider-kind/stream-mode context headers, not
  only failures
- Anthropic/Gemini route-level success paths now also verify those success headers directly
- `x-upstream-status` is now also present on successful responses, not only provider failures
- successful responses now also mirror operation plus requested/upstream model identifiers into
  headers
- Anthropic/Gemini route-level success paths now also verify those model headers directly
- successful responses now also mirror selected channel identity, attempt, and base-url into
  headers
- that channel/base-url mirroring now also holds for SSE success responses, not only JSON success
  paths
- successful provider responses now also mirror `provider_request_id` into headers across
  OpenAI-compatible, Anthropic, and Gemini paths
- provider-backed failures now also mirror selected channel identity, attempt, and base-url into
  headers
- provider-backed failures now also mirror `provider_message` into headers
- family-specific provider failures now also have direct billing-header regression coverage on
  Anthropic wallet and Gemini `subscription_only` paths
- that billing-header coverage now also includes family routes that requested streaming but failed
  before opening the stream
- route-level pre-stream failure billing-header coverage now spans both Anthropic
  `subscription_only` and Gemini wallet directions
- that route-level billing-header coverage now spans both families and both funding directions
- family routes that were asked to stream but failed before opening the stream now also verify that
  they return the stable JSON error contract rather than incorrectly switching to SSE
  with provider-family detail fields preserved on those pre-stream failures too
- route-level `stream + upstream 5xx` billing-header coverage now also exists for Anthropic and
  Gemini
- that route-level `stream + upstream 5xx` billing-header coverage now spans both wallet and
  `subscription_only`
- relay retry now also respects provider retry class instead of always traversing every candidate;
  `Never` / `SameChannel` failures terminate immediately while `NextChannel` / `NextGroup` remain
  retryable
- Anthropic and Gemini routes now also verify those retry-class semantics directly, instead of
  leaving retry behavior validated only on the OpenAI-compatible path
- Anthropic and Gemini now also cover primary-channel failure followed by fallback success, further
  shrinking the provider-family retry fidelity gap
- Anthropic `429` retryability and Gemini `403` non-retryability are now also pinned at support
  layer, so provider-family retry terminality is no longer implicit
- Anthropic and Gemini `400`-class bad-request failures are now also pinned as `SameChannel`
  terminal on both wallet and subscription paths
- Anthropic and Gemini primary-channel failure now also fall back successfully under
  `subscription_only`, extending provider-family retry coverage beyond wallet-backed success paths
- that `subscription_only` fallback-success coverage is now exercised directly at support layer for
  both Anthropic and Gemini
- that coverage now also includes stream-mode fallback success on Anthropic and Gemini under
  `subscription_only`
- those family-specific stream fallback-success checks now also assert settled billing state and the
  absence of refund terminality
- the same Anthropic/Gemini stream fallback-success coverage now also exists on wallet funding, not
  only `subscription_only`
- the family-specific interrupted-stream matrix under `subscription_only` now covers both
  settle-on-usage and refund-on-unknown-usage for Anthropic and Gemini
- provider-error terminality under `subscription_only + stream` is now also covered for
  Anthropic `429` and Gemini `403`
- Anthropic and Gemini `400`-class `SameChannel` terminality is now also covered on
  `subscription_only + stream`
- that provider-error terminality coverage now also exists on wallet-backed stream requests for the
  same Anthropic/Gemini cases
- Anthropic/Gemini `400`-class `SameChannel` terminality is now also covered on wallet-backed
  streams
- provider-backed failures now also keep a `provider_message` field, so the relay exposes stable
  normalized error metadata without dropping the provider family's original error wording
- selected provider-family routes now also surface `provider_request_id`, giving the final relay
  error body a lightweight correlation hook back to upstream request context
- provider-backed failures now also expose the structured upstream-family error envelope as
  `provider_error`
  while still mirroring the same object under `upstream_error` for compatibility with the earlier
  relay naming
- that structured `provider_error` object now carries family-native envelopes instead of a generic
  placeholder:
  OpenAI-compatible keeps an OpenAI-style `error` object plus request handle
  Anthropic keeps its `type/error/request_id` wrapper
  and Gemini keeps Google-style `status/details` payloads
- provider-backed failures now also mirror `provider_request_id` into response headers, reducing
  the need for clients or gateways to parse JSON bodies just to correlate upstream failures
- provider-backed failures now also mirror `provider_type` and `upstream_status` into response
  headers
- that `provider_request_id` coverage now spans multiple typed errors across OpenAI-compatible,
  Anthropic, and Gemini paths instead of only a single example route
- Anthropic and Gemini route-level error coverage now also verifies those raw provider-family
  payloads directly on both non-stream failures and stream-preflight JSON failures, not only the
  normalized shell fields
- provider-backed failures now also preserve the structured upstream/provider error object in the
  stable relay JSON body, so family-specific error payload shape is still available without giving
  up the normalized outer relay contract
- OpenAI-compatible public routes now also verify that preserved provider-error object directly on
  `/v1/chat/completions` and `/v1/responses`, instead of leaving that coverage only at the shared
  support layer
- those OpenAI-compatible public routes now also verify success-side route/model/channel headers and
  pre-stream `stream=true` failures staying on JSON error responses
- Anthropic `/v1/messages` now respects `stream=true` and emits a local SSE-compatible response
  instead of always collapsing message requests to JSON
- Gemini `streamGenerateContent` now enters relay SSE mode instead of reusing the non-stream JSON
  path, so stream-vs-non-stream route behavior is no longer identical on that provider family
- started-stream interruption on Anthropic and Gemini now also preserves provider-family SSE error
  payload shape instead of only a generic `event: error` message
- Anthropic interrupted SSE now carries an `api_error`-style event body plus provider request
  handle, while Gemini interrupted SSE now carries a Google-style `status/details` error body plus
  provider request handle
- route/support coverage now asserts those family-specific started-stream terminal payloads
  directly, not only billing outcome and outer relay terminal comments
- Anthropic SSE now also carries provider-native `message_delta.usage.output_tokens`, so stream-side
  usage is not only an internal relay settlement detail
- Gemini SSE now also carries provider-native `usageMetadata`, tightening stream success/interruption
  parity with Google-style payloads
- Anthropic `/v1/messages` success payload verification now also pins provider-native fields such as
  `type`, `role`, `model`, `stop_reason`, and token usage shape instead of only checking reply text
- Gemini `generateContent` success payload verification now also pins
  `modelVersion`, `candidates[].finishReason`, and `usageMetadata`, tightening success-side usage
  fidelity beyond mere body-text presence
- OpenAI-compatible `/v1/chat/completions` success verification now also pins structured
  `choices[].message.content` and `usage`, rather than only checking that the body contains the
  echoed text
- Anthropic/Gemini success-stream route verification now also pins provider-native usage/event
  fields (`message_delta.usage` and `usageMetadata`) instead of only checking for SSE presence
- `/v1/models` and `/v1/models/:model` now also have route-level contract checks for payload shape
  and relay/provider headers, instead of remaining status-only smoke coverage
- `/v1/audio/transcriptions`, `/v1/audio/speech`, and `/v1/embeddings` now also have route-level
  contract checks for relay/provider/model headers and key payload fields, instead of only status
  or minimal vector assertions
- `/v1/images/generations` and `/v1/rerank` now also have route-level contract checks for
  relay/provider headers and key success payload fields
- shared support-layer OpenAI-compatible chat/responses body-pass-through tests now also verify
  structured payload fields instead of only checking echoed text presence
- `/v1/completions` and `/v1/realtime` now also have route-level contract checks for
  relay/provider/model headers and key success payload fields, instead of remaining success-only
  smoke coverage
- OpenAI-compatible `/v1/chat/completions` and `/v1/responses` now also have route-level
  stream-success contract coverage, not only non-stream success and pre-stream failure coverage
- `/v1/completions` now also has route-level stream-success contract coverage instead of remaining
  a non-stream-only public contract
- OpenAI-compatible `/v1/responses` and `/v1/completions` non-stream success paths now also pin a
  fuller success-side header set rather than only a narrower subset
- the OpenAI-compatible adapter now also has explicit legacy-completions stream-success coverage,
  aligning provider-level and route-level expectations on that path
- the OpenAI-compatible adapter now also has a more coherent stream-success unit matrix across
  chat, responses, and legacy completions
- it now also has explicit realtime success-contract coverage, so the websocket session path is no
  longer only validated at the HTTP route layer
- target/session/provider-request-id fields are now also pinned directly on that realtime adapter
  path
- started-stream interruption coverage at the OpenAI-compatible adapter layer now also spans chat,
  responses, and legacy completions instead of staying chat-only
- support-layer started-stream interruption coverage now also includes OpenAI-compatible
  `responses` and `legacy completions`, not only chat completions
- route-level started-stream interruption coverage now also includes those OpenAI-compatible
  `responses` and `legacy completions` paths, not only chat completions
- those route-level interruption checks now also pin the fuller success-side header set, not only
  the error event body
- shared support-layer OpenAI-compatible stream checks now also pin structured `event` / `delta` /
  terminal markers on success and interruption paths, rather than only checking for generic stream
  text presence
- Anthropic/Gemini route-level SSE checks now also parse event JSON and verify provider-native
  fields directly (`message_start/message_delta/error` and `usageMetadata/details`), rather than
  only matching raw stream fragments
- shared support-layer Anthropic/Gemini retry/stream checks now also parse SSE event JSON for
  happy-path event assertions, reducing the remaining dependence on raw substring matching
- provider/support stream unit tests now also pin more provider-native event fields directly on
  success and interruption paths, further shrinking the remaining raw substring-style assertions in
  the relay/provider test matrix
- provider-family unit tests for successful JSON payloads now also pin more structured fields
  directly, reducing the remaining adapter-local dependence on payload substring checks
- OpenAI-compatible route/support stream terminal checks now also pin structured event data and
  explicit terminal markers more directly, reducing another slice of raw fragment matching
- several remaining success payload/url checks are now exact-field assertions rather than
  substring-based checks, including adapter-local payload structure and public image/audio route
  URLs
- Anthropic/Gemini provider stream unit tests now also pin structured event fields more directly,
  reducing the remaining adapter-local dependence on raw SSE fragment checks
- support-layer billing snapshot and stream termination checks now also use parsed helpers more
  often, reducing another slice of raw string containment assertions
- several success-text assertions now also pin exact expected values instead of relying on
  substring containment, tightening one more slice of payload fidelity coverage
- more of those exact-value checks now span route/provider/support success paths, further reducing
  fuzzy payload matching in the relay/provider verification matrix
- Gemini `/v1beta/models` now also has a route-level payload/header contract check instead of
  status-only smoke coverage, and provider stream unit tests pin more exact success-side values
- Gemini model-surface coverage is now also slightly deeper, with stronger list/detail-style
  contract checks beyond only the main generate-content path
- Anthropic provider-side model-surface unit coverage is now also explicit for list/detail instead
  of relying only on the generic supported-operations smoke test
- OpenAI-compatible provider-side model-surface unit coverage is now also explicit for list/detail,
  aligning all three primary provider families on that contract slice
- the generic `/v1/models/:model` route now also has stronger provider-aware detail coverage for
  Anthropic and Gemini, reducing another OpenAI-only testing bias
- the generic `/v1/models` route now also uses a provider-appropriate representative model instead
  of hard-coding the OpenAI default for every family
- `/v1/models` now also has more complete provider-aware header coverage for Anthropic and Gemini,
  not only payload-body verification
- the generic model surface now also verifies more of the success-side header contract consistently
  across OpenAI-compatible, Anthropic, and Gemini paths
- that model-surface coverage now also includes `channel-*` and `upstream-status` success headers
  on provider-aware list/detail paths
- provider-aware `/v1/models` list reads now also pin `provider_request_id` on Anthropic and
  Gemini, aligning the generic model list route with the broader success-side observability model
- OpenAI-compatible public response surfaces now also have route-level stream-success coverage on
  both chat and responses, not only JSON success and pre-stream failures
- relay terminal-comment checks now also begin to use parsed helpers rather than only raw fragment
  matching for `completed`, `finish_reason`, and `total_tokens`
- support-layer billing event checks now also begin moving from colon-delimited string matching
  toward parsed billing records, reducing another brittle testing seam
- more subscription consume/refund paths now use those parsed billing-record assertions instead of
  raw string matching
- parsed billing-record assertions now also cover more wallet and subscription retry/refund
  scenarios in the shared support-layer matrix
- support-layer observability event checks now also begin moving from raw message fragments toward
  parsed key/value assertions for retry and stream terminal paths
- that parsed observability coverage now spans more retry-fallback and stream settle/refund
  scenarios, reducing another band of message-fragment matching
- helper-based observability verification now also covers more wallet/subscription terminal cases,
  further reducing dependence on event-message wording
- helper-based observability checks now also cover more retry-fallback paths, shrinking another
  slice of raw message-fragment assertions in the shared support-layer matrix
- success-path observability checks now also lean more on helpers instead of one-off field probes,
  making the support-layer verification style more uniform
- stream-body completion/error patching now also uses explicit SSE helper checks instead of
  ad-hoc raw string containment, reducing another central relay-side brittle point
- `realtime` success responses now also carry provider-side request handles, aligning that
  operation with the rest of the success-side relay observability surface
- some remaining billing snapshot and realtime event checks now also use parsed helpers instead of
  raw header/message fragments
- helper-based coverage now also reaches more success-side billing snapshot and realtime
  verification paths
- `/v1/realtime` success coverage now also pins the fuller success-side header set, including
  `channel-*`, `upstream-status`, and provider request handle
- support-layer `realtime` success verification now also mirrors that fuller contract instead of
  only checking billing side-effects and event creation
- `/v1/realtime` success coverage now also pins billing-surface parity directly:
  `x-billing-source`, `x-billing-state`, `x-billing-settled`, and structured
  `x-billing-snapshot` fields are asserted at both route and support layers
- support-layer `realtime` observability checks now also pin parsed `session_id`, `attempt`, and
  zero-settle fields instead of only checking that a realtime event was emitted
- Anthropic and Gemini `unknown-usage` paths now also keep provider payloads aligned with relay
  billing semantics:
  when usage is unavailable and billing refunds, the provider JSON/SSE payload no longer emits
  `usage` / `usageMetadata` fields that would falsely imply a settle-able token count
- provider-level and support-layer interrupted-stream tests now also pin that omission directly on
  the refund paths, reducing another billing-versus-payload drift risk
- provider-side `/v1/models` list payloads no longer emit duplicate entries when `requested` and
  `upstream` resolve to the same model ID, reducing one synthetic artifact in the compatibility
  surface
- generic `/v1/models/:model` route coverage now also locks the structured 404 contract across
  OpenAI-compatible, Anthropic, and Gemini reads, including success-side provider selection plus
  failure-side `provider_type`, `provider_request_id`, `upstream_status`, and preserved raw
  provider error envelopes
- `provider-openai-compatible` now also has adapter-local coverage for its own family-native
  `status-404` envelope, reducing reliance on relay-only verification for that contract
- OpenAI-compatible vendor patch hooks are now tested as real behavior:
  request rewriting changes the produced model payload and error rewriting changes the emitted
  provider error surface
- OpenAI-compatible `unknown-usage` stream branches are now also pinned directly at provider level
  across chat, responses, and legacy completions, reducing another relay-only billing-sensitive
  test dependency
- support-layer request-event verification now also parses event descriptors and bare marker tokens
  instead of leaning as heavily on raw `RequestEvent.message` substring checks
- retry/json/stream/realtime observability assertions now share that parsed helper path more
  consistently, reducing another cluster of wording-sensitive support tests
- support-layer retry verification now also begins collapsing onto a shared retry-path helper
  instead of repeating the same two-event assertion shape across many family/funding variants
- some OpenAI-compatible stream observability checks now also assert parsed `settled` / `attempt`
  fields directly, reducing another small band of boolean-only support coverage
- a first batch of support-layer billing terminality checks now also shares one helper for
  `consume/refund` expectations, reducing another pocket of repeated interruption-path assertions
- that helper-based billing-terminality cleanup now also reaches the first Anthropic/Gemini
  interrupted-stream support cases, reducing some provider-family-specific assertion drift
- those same family-specific interruption paths now also begin sharing a parsed stream-terminal
  helper for `attempt` / `settled-or-refunded` checks, reducing another band of duplicated support
  assertions
- the first batch of family-specific refunded-error support paths now also shares one helper for
  the `billing-source + refunded-state + refund-event` contract, reducing repeated assertions
  across wallet/subscription rate-limit, permission, and bad-request cases
- that refunded-error helper cleanup now also reaches more subscription non-stream refund cases,
  and realtime zero-amount billing now also has its own small helper instead of another one-off
  event scan
- retry-success support paths now also lean more on shared billing helpers for wallet/subscription
  fallback-success terminality
- the remaining subscription stream refunded-error cases now also use the shared refunded-error
  helper instead of bespoke header-plus-event assertions
- one more legacy subscription interruption support path now also uses the shared
  stream-terminal/billing helpers, continuing the cleanup of the last few one-off assertions in
  that matrix
- some repeated provider-error expectation branches in support tests are now also centralized into
  helpers, reducing drift inside the compatibility verification matrix itself
- helper coverage now also includes more common billing-event and stream-terminator assertions,
  shrinking the remaining hand-written string checks in support-layer verification
- several success-text assertions now also pin exact expected values instead of relying on
  substring containment, tightening one more slice of payload fidelity coverage
- Anthropic and Gemini stream routes now also cover interrupted-stream cases instead of only
  successful SSE completion, reducing another relay/provider fidelity gap around stream terminal
  behavior
- support-layer relay tests now also verify family-specific interrupted streams settle or refund
  billing consistently, reducing another stream/billing parity gap outside the OpenAI-compatible
  path
- that family-specific interrupted-stream billing coverage now also includes `subscription_only`
  funding on Anthropic and Gemini paths
- support-layer billing now also verifies provider-family retry terminality under
  `subscription_only` funding, including Anthropic `429` retry-then-refund and Gemini `403`
  stop-and-refund paths

## Recommended Follow-up

After this matrix, the next useful work items are:

1. choose which `missing` fields are truly required for replacement parity versus intentionally out
   of scope in the first Rust cutover
2. add the selected fields to the DB table mapping draft
3. convert the highest-priority gaps into implementation tickets by resource family
