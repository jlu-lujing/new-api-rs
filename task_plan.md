# Task Plan

## Goal

Turn `new-api-rs` from a partial Rust rewrite into a progressively shippable backend with:

1. architecture documentation aligned with the current codebase and upstream target behavior
2. a development roadmap with executable milestones and binary acceptance criteria
3. implementation work executed in the highest-value order until the Rust backend reaches practical parity across the core gateway path

## Default Interpretation

Interpret “完全实现这个 rust 版本开发” as:

- fully implement the **core backend parity path first**
- preserve the existing multi-crate architecture
- expand from the running relay + admin skeleton into a production-shaped backend
- prefer incremental, verified milestones over speculative broad rewrites

This avoids fake completeness while still executing the full requested development effort.

## Acceptance Criteria

### Documentation
- [ ] `docs/architecture.md` describes current architecture, target architecture, request flow, persistence strategy, worker model, and parity boundaries.
- [ ] `docs/development-roadmap.md` defines milestone order, scope, and binary definition-of-done items.

### Core implementation track
- [ ] Relay path supports concrete end-to-end execution for the primary OpenAI-compatible path.
- [ ] Relay routing state is no longer limited to a hardcoded stub channel snapshot path.
- [ ] Channel selection behavior is driven by repository-backed state and runtime config.
- [ ] Billing reserve/settle/refund flow is integrated into relay execution.
- [ ] Admin state is backed by a stronger persistence seam than ad hoc seeded-only behavior.
- [ ] Runtime status and configuration observability remain working.

### Verification
- [ ] Modified files pass `lsp_diagnostics`.
- [ ] Relevant tests/build commands pass.
- [ ] Each implemented feature receives manual QA with observed output.

## Execution Phases

### Phase 1 — Plan and documentation
- [in_progress] Record findings and execution log
- [pending] Strengthen architecture document
- [pending] Strengthen development roadmap

### Phase 2 — Parity gap confirmation
- [pending] Collect prioritized parity gaps from local Rust code
- [pending] Convert upstream reference behavior into a Rust implementation checklist

### Phase 3 — Core relay hardening
- [pending] Replace stub-only relay channel path with repository-backed selection path
- [pending] Make relay execution use stronger billing lifecycle integration
- [pending] Verify primary relay endpoints manually

### Phase 4 — Persistence hardening
- [pending] Improve admin/query persistence seams toward practical durability
- [pending] Verify status/config/backend reporting manually

### Phase 5 — Provider and control-plane expansion
- [pending] Expand provider fidelity where current adapters are shallow
- [pending] Close the highest-value admin/control-plane gaps

## Risk Log

| Risk | Status | Mitigation |
|---|---|---|
| Request scope is broader than one edit cycle | active | Execute in milestones with binary acceptance criteria |
| Upstream parity is large and uneven | active | Prioritize gateway core before peripheral task/media features |
| Persistence backend is still transitional | active | Harden seams first, then deepen backend implementation |
| Metis analysis unavailable due to external API key error | logged | Continue using direct repo evidence and existing upstream analysis |

## Verification Commands

- `cargo test`
- targeted `cargo test -p <crate>` where appropriate
- `lsp_diagnostics` on edited files
- manual endpoint/status testing using the running server
