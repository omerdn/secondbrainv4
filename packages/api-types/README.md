# @secondbrain/api-types

> **Old client (ADR-0032):** the types are generated only for the old client. They are kept current as the DTOs change and are removed in T8.9.7.

TypeScript types **generated** from the Rust DTOs with [ts-rs](https://github.com/Aleph-Alpha/ts-rs) (ADR-0002, T0.2.7).

**Never edited by hand.** `src/generated/` and `src/index.ts` are generated:

```bash
pnpm api-types:generate   # from the root: cargo test (ts-rs export) + index.ts
```

To export a Rust type: `#[derive(TS)]` and `#[ts(export)]`. CI fails if the generated files differ from the committed ones.
