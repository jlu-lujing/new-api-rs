# DB Query Inventory

## Purpose

This document tracks the current Rust-side query-store surface for the admin and subscription
runtime. It is not a future SQL schema spec. It is a practical execution inventory for:

- replacing the in-memory/file-backed query store with a real DB backend
- validating transaction boundaries against the Go reference behavior
- identifying which write paths currently require atomic multi-resource updates

## Current Storage Model

The default Rust admin runtime uses named query keys backed by `infra-db` query backends:

- `memory`
- `file`
- `sql-stub`

At the moment, the system is still working against typed row collections, not a real SQL driver.
That means the immediate compatibility surface is:

- query key names
- row shapes stored under those keys
- transactional read/write groupings in `AdminState`

## Query Key Inventory

Defined in [`db_queries.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/db_queries.rs):

- `admin.models.list`
- `admin.vendors.list`
- `admin.tokens.list`
- `admin.channels.list`
- `admin.users.list`
- `admin.subscription_plans.list`
- `admin.user_subscriptions.list`
- `admin.subscription_reservations.list`
- `admin.subscription_orders.list`
- `admin.topups.list`
- `admin.options.list`
- `admin.logs.list`
- `admin.prefill_groups.list`
- `admin.redemptions.list`

## Seeded Row Shapes

The default query store currently seeds:

- tokens
- channels
- models
- vendors
- users
- subscription plans
- user subscriptions
- subscription reservations
  currently empty by default
- subscription orders
- topups
- options
- logs
- prefill groups
- redemptions

Important seeded behavior details:

- `admin.users.list` already carries `billing_preference`
- `admin.user_subscriptions.list` is still partly backward-compatible with older rows through serde
  defaults
- `admin.subscription_reservations.list` stores request-level funding audit state
- `admin.subscription_orders.list` carries terminal timestamps and provider payload fields
- `admin.topups.list` carries terminal timestamps but does not currently store provider payload

## Read Paths By Repository

### Direct DB-backed repositories

These repositories read directly from one query key each:

- [`token_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/token_db.rs)
  reads and mutates `admin.tokens.list`
- [`channel_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/channel_db.rs)
  reads and mutates `admin.channels.list`
- [`model_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/model_db.rs)
  reads and replaces `admin.models.list`
- [`vendor_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/vendor_db.rs)
  reads and replaces `admin.vendors.list`
- [`option_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/option_db.rs)
  reads and replaces `admin.options.list`
- [`log_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/log_db.rs)
  reads and appends into `admin.logs.list`
- [`topup_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/topup_db.rs)
  reads and mutates `admin.topups.list`
- [`subscription_order_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/subscription_order_db.rs)
  reads and mutates `admin.subscription_orders.list`
- [`user_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/user_db.rs)
  reads `admin.users.list`
- [`subscription_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/subscription_db.rs)
  reads and mutates:
  `admin.subscription_plans.list`
  `admin.user_subscriptions.list`
  `admin.subscription_reservations.list`

### Read-side aggregation in `AdminReadService`

[`admin_service.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/admin_service.rs)
joins multiple query keys in-process for admin/operator views:

- subscription managed views:
  `admin.user_subscriptions.list` + `admin.users.list` + subscription plan repository
- reservation views:
  `admin.subscription_reservations.list`
  `admin.users.list`
  `admin.user_subscriptions.list`
  `admin.subscription_plans.list`
- billing preference view:
  `admin.users.list`
- known groups:
  `admin.users.list`

This is the current Rust equivalent of a join inventory, even though the backing store is not SQL
yet.

## Transactional Write Inventory

The highest-value write paths currently live in
[`state.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/state.rs) under
`run_transaction`.

### Single-resource writes with audit

These mutate one main query key plus append to `admin.logs.list`:

- `create_token_with_audit`
  `admin.tokens.list` + `admin.logs.list`
- `update_token_with_audit`
  `admin.tokens.list` + `admin.logs.list`
- `create_channel_with_audit`
  `admin.channels.list` + `admin.logs.list`
- `update_channel_with_audit`
  `admin.channels.list` + `admin.logs.list`
- `upsert_model_with_audit`
  `admin.models.list` + `admin.logs.list`
- `upsert_vendor_with_audit`
  `admin.vendors.list` + `admin.logs.list`
- `upsert_subscription_plan_with_audit`
  `admin.subscription_plans.list` + `admin.logs.list`
- `replace_options_with_audit`
  `admin.options.list` + `admin.logs.list`
- `update_user_with_audit`
  `admin.users.list` + `admin.logs.list`

### Multi-resource subscription writes

These are the most important transaction groupings to preserve in a real DB migration:

- `bind_subscription_with_audit`
  reads `admin.subscription_plans.list`
  mutates `admin.user_subscriptions.list`
  may mutate `admin.users.list` for upgrade-group changes
  appends `admin.logs.list`

- `create_subscription_order_with_audit`
  mutates `admin.subscription_orders.list`
  reads `admin.subscription_plans.list`
  appends `admin.logs.list`

- `complete_subscription_order_with_audit`
  mutates `admin.subscription_orders.list`
  reads `admin.subscription_plans.list`
  mutates `admin.user_subscriptions.list`
  may mutate `admin.users.list` for upgrade-group changes
  appends `admin.logs.list`

- `fail_subscription_order_with_audit`
  mutates `admin.subscription_orders.list`
  appends `admin.logs.list`

- `invalidate_subscription_with_audit`
  mutates `admin.user_subscriptions.list`
  appends `admin.logs.list`

- `delete_subscription_with_audit`
  mutates `admin.user_subscriptions.list`
  appends `admin.logs.list`

### Multi-resource top-up writes

- `complete_topup_with_credit`
  mutates `admin.topups.list`
  mutates `admin.users.list` quota
  appends `admin.logs.list`

- `fail_topup_with_audit`
  mutates `admin.topups.list`
  appends `admin.logs.list`

### User preference writes

- `update_user_billing_preference`
  mutates `admin.users.list`
  no audit row yet

## Non-transactional Domain Repository Writes

Some request-level subscription funding paths currently live in
[`subscription_db.rs`](/Users/jlu/workspace/new-api-rs/crates/http-admin/src/subscription_db.rs)
outside `AdminState::run_transaction`, but still perform coordinated updates across keys:

- `reserve_for_request`
  mutates `admin.user_subscriptions.list`
  mutates `admin.subscription_reservations.list`

- `settle_request_delta`
  mutates `admin.user_subscriptions.list`
  mutates `admin.subscription_reservations.list`

- `refund_request`
  mutates `admin.user_subscriptions.list`
  mutates `admin.subscription_reservations.list`

- `cleanup_stale_reservations`
  mutates `admin.user_subscriptions.list`
  mutates `admin.subscription_reservations.list`

These are logically transactional, even if they currently rely on the query-store mutation model
rather than explicit SQL transactions.

## Compatibility-Sensitive Fields

The following fields are especially important for Go parity and future schema validation:

### Users

- `default_group`
- `groups`
- `quota`
- `billing_preference`

### User subscriptions

- `state`
- `cycle`
- `amount_total`
- `amount_used`
- `start_time`
- `end_time`
- `last_reset_time`
- `next_reset_time`

### Subscription reservations

- `request_id`
- `user_subscription_id`
- `amount`
- `created_time`
- `status`
- `settled_amount`
- `finalized_time`

### Subscription orders

- `payment_method`
- `status`
- `trade_no`
- `provider_payload`
- `create_time`
- `complete_time`

### Topups

- `amount`
- `money`
- `status`
- `payment_method`
- `trade_no`
- `create_time`
- `complete_time`

## Migration Notes

When replacing the query store with a real DB backend, the minimum bar is not just “can load the
same rows”. The replacement also needs to preserve:

- the same transaction grouping for multi-resource writes
- request-level subscription funding consistency
- audit append behavior on admin writes
- row-shape compatibility for currently seeded and persisted file-backed data

## Immediate Next DB Work

The next engineering steps after this inventory should be:

1. map each query key to an intended concrete table name and primary key
2. define which current multi-key mutations must become one SQL transaction
3. identify row fields that still rely on serde defaults instead of explicit migration guarantees
4. compare this inventory against the Go reference model and startup repair logic
