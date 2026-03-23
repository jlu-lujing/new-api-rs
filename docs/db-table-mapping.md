# DB Table Mapping Draft

## Purpose

This document translates the current query-store inventory into a concrete relational DB planning
draft. It is not a final migration file. It exists to answer three practical questions:

- which current query key should become which table
- which fields should become keys, indexes, or uniqueness constraints
- which current multi-key mutations must remain one transaction after moving to a real DB backend

Read this together with
[`db-query-inventory.md`](/Users/jlu/workspace/new-api-rs/docs/db-query-inventory.md).

## Scope

This mapping covers the Rust-side admin/subscription surface currently stored through `infra-db`
query backends. It does not yet define:

- provider-side relay runtime state tables
- background queue tables
- observability/log shipping tables outside admin audit logs

## Query Key To Table Mapping

### `admin.tokens.list` -> `tokens`

Proposed primary key:

- `id`

Important columns:

- `id`
- `user_id`
- `name`
- `key`
- `group_name`
- `status`
- `created_time`
- `accessed_time`
- `expired_time`
- `remain_quota`
- `unlimited_quota`
- `model_limits_enabled`
- `model_limits`
- `used_quota`
- `cross_group_retry`

Important constraints and indexes:

- primary key on `id`
- unique index on `key`
- index on `user_id`
- index on `group_name`
- index on `status`
- index on `expired_time`

### `admin.channels.list` -> `channels`

Proposed primary key:

- `id`

Important columns:

- `id`
- `channel_type`
- `name`
- `key`
- `test_model`
- `group_name`
- `status`
- `weight`
- `priority`
- `created_time`
- `base_url`
- `openai_organization`
- `balance`
- `balance_updated_time`
- `model_mapping`
- `status_code_mapping`
- `other_info`
- `setting`
- `param_override`
- `header_override`
- `remark`
- `tag`

Supporting child table:

- `channel_models`
  - `channel_id`
  - `model_name`

Important constraints and indexes:

- primary key on `channels.id`
- index on `channels.channel_type`
- index on `channels.group_name`
- index on `channels.status`
- index on `channels.priority`
- index on `channels.created_time`
- unique composite index on `channel_models(channel_id, model_name)`
- index on `channel_models(model_name)`

### `admin.models.list` -> `models`

Proposed primary key:

- `id`

Important columns:

- `id`
- `name`
- `vendor_id`
- `status`

Important constraints and indexes:

- primary key on `id`
- unique index on `name`
- index on `vendor_id`
- index on `status`

### `admin.vendors.list` -> `vendors`

Proposed primary key:

- `id`

Important columns:

- `id`
- `name`
- `description`

Important constraints and indexes:

- primary key on `id`
- unique index on `name`

### `admin.users.list` -> `users`

Proposed primary key:

- `id`

Important columns:

- `id`
- `username`
- `display_name`
- `role_name`
- `status`
- `email`
- `github_id`
- `discord_id`
- `oidc_id`
- `wechat_id`
- `telegram_id`
- `default_group`
- `quota`
- `used_quota`
- `request_count`
- `aff_code`
- `aff_count`
- `aff_quota`
- `aff_history_quota`
- `inviter_id`
- `remark`
- `stripe_customer`
- `linux_do_id`
- `billing_preference`
- `setting`

Supporting child table:

- `user_groups`
  - `user_id`
  - `group_name`

Important constraints and indexes:

- primary key on `users.id`
- unique index on `users.username`
- index on `users.email`
- index on `users.github_id`
- index on `users.discord_id`
- index on `users.oidc_id`
- index on `users.wechat_id`
- index on `users.telegram_id`
- index on `users.default_group`
- index on `users.inviter_id`
- index on `users.aff_code`
- index on `users.stripe_customer`
- index on `users.linux_do_id`
- index on `users.role_name`
- index on `users.status`
- unique composite index on `user_groups(user_id, group_name)`
- index on `user_groups(group_name)`

### `admin.subscription_plans.list` -> `subscription_plans`

Proposed primary key:

- `id`

Important columns:

- `id`
- `name`
- `subtitle`
- `quota_amount`
- `price_amount`
- `currency`
- `duration_unit`
- `duration_value`
- `sort_order`
- `max_purchase_per_user`
- `upgrade_group`
- `quota_reset_period`
- `quota_reset_custom_seconds`
- `status`

Important constraints and indexes:

- primary key on `id`
- unique index on `name`
- index on `status`
- index on `sort_order`
- index on `upgrade_group`

### `admin.user_subscriptions.list` -> `user_subscriptions`

Proposed primary key:

- `id`

Important columns:

- `id`
- `user_id`
- `plan_id`
- `state`
- `cycle`
- `amount_total`
- `amount_used`
- `start_time`
- `end_time`
- `last_reset_time`
- `next_reset_time`

Important constraints and indexes:

- primary key on `id`
- index on `user_id`
- index on `plan_id`
- index on `(user_id, state)`
- index on `end_time`
- index on `next_reset_time`

Open design note:

- if the product guarantees at most one active subscription per user, a partial unique index on
  active subscriptions should eventually replace the current in-memory overwrite behavior

### `admin.subscription_reservations.list` -> `subscription_reservations`

Proposed primary key:

- `request_id`

Important columns:

- `request_id`
- `user_id`
- `user_subscription_id`
- `amount`
- `created_time`
- `status`
- `settled_amount`
- `finalized_time`

Important constraints and indexes:

- primary key on `request_id`
- index on `user_id`
- index on `user_subscription_id`
- index on `status`
- index on `created_time`
- index on `finalized_time`

### `admin.subscription_orders.list` -> `subscription_orders`

Proposed primary key:

- `id`

Business-identity key:

- `trade_no`

Important columns:

- `id`
- `user_id`
- `username_snapshot`
- `plan_id`
- `plan_name_snapshot`
- `money`
- `trade_no`
- `payment_method`
- `status`
- `create_time`
- `complete_time`
- `provider_payload`

Important constraints and indexes:

- primary key on `id`
- unique index on `trade_no`
- index on `user_id`
- index on `plan_id`
- index on `status`
- index on `create_time`

### `admin.topups.list` -> `topups`

Proposed primary key:

- `id`

Business-identity key:

- `trade_no`

Important columns:

- `id`
- `user_id`
- `username_snapshot`
- `amount`
- `money`
- `status`
- `payment_method`
- `trade_no`
- `create_time`
- `complete_time`

Important constraints and indexes:

- primary key on `id`
- unique index on `trade_no`
- index on `user_id`
- index on `status`
- index on `create_time`

### `admin.options.list` -> `options`

Proposed primary key:

- `key`

Important columns:

- `key`
- `value`

Important constraints and indexes:

- primary key on `key`

### `admin.logs.list` -> `admin_audit_logs`

Proposed primary key:

- `id`

Important columns:

- `id`
- `user_id`
- `created_at`
- `log_type`
- `content`
- `model`
- `user`
- `token_name`
- `model_name`
- `quota`
- `prompt_tokens`
- `completion_tokens`
- `use_time`
- `is_stream`
- `channel_id`
- `token_id`
- `group_name`
- `request_id`
- `other`
- `status`

Important constraints and indexes:

- primary key on `id`
- index on `user_id`
- index on `created_at`

### `admin.prefill_groups.list` -> `prefill_groups`

Proposed primary key:

- `id`

Important columns:

- `id`
- `name`
- `type`
- `items`
- `description`
- `created_time`
- `updated_time`

Important constraints and indexes:

- primary key on `id`
- unique index on `name`
- index on `type`
- index on `updated_time`

### `admin.redemptions.list` -> `redemptions`

Proposed primary key:

- `id`

Business-identity key:

- `key`

Important columns:

- `id`
- `user_id`
- `key`
- `status`
- `name`
- `quota`
- `created_time`
- `redeemed_time`
- `used_user_id`
- `expired_time`

Important constraints and indexes:

- primary key on `id`
- unique index on `key`
- index on `status`
- index on `name`
- index on `created_time`
- index on `log_type`
- index on `model`
- index on `user`
- index on `model_name`
- index on `token_name`
- index on `channel_id`
- index on `token_id`
- index on `group_name`
- index on `request_id`
- index on `status`

## Transaction Groups That Must Stay Atomic

### Group A: top-up completion

Current behavior:

- mutate `topups`
- mutate `users.quota`
- append `admin_audit_logs`

Required DB transaction:

- one transaction across topup terminal update, user quota increment, audit append

### Group B: top-up failure

Current behavior:

- mutate `topups`
- append `admin_audit_logs`

Required DB transaction:

- one transaction across topup terminal update and audit append

### Group C: subscription bind

Current behavior:

- read `subscription_plans`
- upsert `user_subscriptions`
- optionally mutate `users.default_group` and `user_groups`
- append `admin_audit_logs`

Required DB transaction:

- one transaction across subscription upsert, group mutation, audit append

### Group D: subscription order completion

Current behavior:

- mutate `subscription_orders`
- read `subscription_plans`
- upsert `user_subscriptions`
- optionally mutate `users.default_group` and `user_groups`
- append `admin_audit_logs`

Required DB transaction:

- one transaction across order terminal update, subscription upsert, group mutation, audit append

### Group E: subscription order failure

Current behavior:

- mutate `subscription_orders`
- append `admin_audit_logs`

Required DB transaction:

- one transaction across order terminal update and audit append

### Group F: subscription invalidation / deletion

Current behavior:

- mutate or delete `user_subscriptions`
- append `admin_audit_logs`

Required DB transaction:

- one transaction across subscription state mutation and audit append

### Group G: request-level subscription funding lifecycle

Current behavior:

- reserve:
  mutate `user_subscriptions.amount_used`
  upsert `subscription_reservations`
- settle:
  mutate `user_subscriptions.amount_used`
  mutate `subscription_reservations`
- refund:
  mutate `user_subscriptions.amount_used`
  mutate `subscription_reservations`
- cleanup stale:
  mutate `user_subscriptions.amount_used`
  mutate `subscription_reservations`

Required DB transaction:

- each reserve/settle/refund/cleanup operation should become a single SQL transaction

## Fields That Need Explicit Migration Rules

These currently rely on defaults or implicit assumptions and should get explicit migration handling:

- `user_subscriptions.amount_total`
- `user_subscriptions.amount_used`
- `user_subscriptions.start_time`
- `user_subscriptions.end_time`
- `user_subscriptions.last_reset_time`
- `user_subscriptions.next_reset_time`
- `subscription_reservations.status`
- `subscription_reservations.settled_amount`
- `subscription_reservations.finalized_time`
- `users.billing_preference`

## Recommended Implementation Order For Real DB Replacement

1. create concrete tables for read-mostly resources:
   `vendors`, `models`, `tokens`, `channels`, `options`
2. add `users` and `user_groups`
3. add `subscription_plans`
4. add `subscription_orders`, `topups`, `admin_audit_logs`
5. add `user_subscriptions`
6. add `subscription_reservations`
7. only then migrate the multi-resource transactional write paths

## Immediate Follow-up

After this mapping draft, the next useful deliverables should be:

1. a column-by-column Go-to-Rust compatibility matrix
2. a transaction test checklist for each atomic write group above
3. a migration strategy document for file-backed query-store data to real DB tables
