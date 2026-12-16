<!--
The PR title follows Conventional Commits, in English (after the squash merge it is the commit message on main):
  feat(identity): add password login (T0.3.2)
See CONTRIBUTING.md
-->

Closes #

## Summary

<!-- What changed and why? Roadmap task (e.g. T0.3.2) and epic. -->

## Related items

- PRD: <!-- e.g. G3, V7 -->
- ARCHITECTURE: <!-- e.g. §6.3 -->
- ADR: <!-- e.g. ADR-0004 -->

## Test notes

<!-- Which tests were added and what do they guarantee? What was run locally? For a UI change: on which platforms and how was it verified, and which could not be tried? -->

## Checklist

- [ ] If Rust changed: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`
- [ ] If the `pnpm` workspace changed: `pnpm format:check`, `pnpm lint`, `pnpm typecheck`, `pnpm test`
- [ ] Every changed PRD rule is covered by at least one test
- [ ] Permission checks only through `PermissionService` (no hand-written checks)
- [ ] Module boundaries hold: no SQL on another crate's tables; client features do not depend on each other
- [ ] Mutations carry an idempotency key; no offline queue or cache was added (ADR-0003)
- [ ] If the UI changed, it was verified by running the app
- [ ] `packages/api-types` was not edited by hand
- [ ] No secrets (`.env`, keys, tokens) committed
- [ ] READMEs/docs updated where needed; a new ADR written if an architecture decision changed
