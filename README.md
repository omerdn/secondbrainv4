# secondbrainv4

A "life operating system" that manages tasks, routines, goals, numeric trackers and notebooks **in one place, linked to each other**, and supports personal use, sharing with a friend and team use in a single workspace.

> Status: the server and the product features are ready. **The client is moving to Rust + Slint** (phase 8, [ADR-0032](docs/DECISIONS.md)). The Expo and Tauri client stays in the repository until the move is finished and gets no new development.

## Documents
| Document | Contents |
|---|---|
| [docs/PRD.md](docs/PRD.md) | Product requirements and numbered rules |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Stack, repository layout, data model, permission model, formulas |
| [docs/DECISIONS.md](docs/DECISIONS.md) | Architecture decision records (ADR) |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Phases, epics, tasks |
| [CLAUDE.md](CLAUDE.md) | Development workflow and rules |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Branch names, Conventional Commits, PR and issue rules |

## Stack (summary)
- **Client (being written):** Rust + Slint. macOS, Windows, Android and iOS come from one code base; iOS is not distributed for now.
- **Old client (until the move is finished):** Expo (React Native), react-native-web and Tauri 2
- **Server:** Rust (axum, sqlx), PostgreSQL
- **Real-time editing:** yrs (y-sync protocol)

## Development

### Requirements
- For the old client, the database scripts and `api-types`: Node.js ≥ 24 (the recommended version is in `.nvmrc`) and pnpm 12
- rustup: the Rust version is pinned by `rust-toolchain.toml`. On macOS `brew install rustup`, then add `/opt/homebrew/opt/rustup/bin` to `PATH`.
- Docker (Docker Desktop or OrbStack) and Docker Compose v2

### First setup
```bash
cp .env.example .env   # local settings; .env is not in git
pnpm install
pnpm db:up             # starts Postgres 17 and waits until it is ready
pnpm db:check          # checks the version and the pg_trgm/unaccent extensions
```

### Local database
Postgres 17 runs from `compose.yaml` and is reachable only at `127.0.0.1:5432`. The connection URL is `DATABASE_URL` in `.env`. On first start the script under `infra/postgres/init/` installs the `pg_trgm` and `unaccent` extensions in both the application database and `template1`.

```bash
pnpm db:up      # start
pnpm db:down    # stop (data is kept)
pnpm db:psql    # open a psql session
pnpm db:check   # health check
pnpm db:reset   # CAUTION: deletes the local database completely and sets it up again
```

### Commands
```bash
pnpm lint        # ESLint (all packages)
pnpm typecheck   # tsc --noEmit (all packages)
pnpm test        # Vitest (TS packages) and jest-expo (client)
pnpm dev         # development servers (client: Expo web, http://localhost:8081)
pnpm format      # Prettier
pnpm api-types:generate   # generate packages/api-types from the Rust DTOs (ts-rs)
```

Repository layout ([ARCHITECTURE §3](docs/ARCHITECTURE.md#3-repository-layout)):

| Folder | Contents |
|---|---|
| `client/` | New Rust + Slint client. Crates and build commands: [client/README.md](client/README.md) |
| `apps/client` | Old Expo client (iOS, Android, web). Routes under `app/` (Expo Router), code under `src/` |
| `apps/desktop` | Old Tauri desktop shell |
| `packages/ui` | Design system: tokens, light/dark theme, team color, Tailwind preset (`@secondbrain/ui`) |
| `packages/api-client` | Typed API client, error mapping, idempotency key, TanStack Query (`@secondbrain/api-client`) |
| `packages/config` | Shared ESLint, Prettier and tsconfig settings (`@secondbrain/config`) |
| `packages/api-types` | TS types **generated** from the Rust DTOs with ts-rs; never edited by hand, CI catches differences |
| `server/` | Rust Cargo workspace (not part of the pnpm workspace). Commands: [server/README.md](server/README.md) |

### Old client (`apps/client`)
Frozen; it can be run as a reference for behaviour.
```bash
pnpm --filter @secondbrain/client web   # web
pnpm --filter @secondbrain/client exec expo run:ios   # iOS simulator (needs Xcode + CocoaPods)
```
- `expo run:ios` generates a local `ios/` folder; this folder is not in git (CNG). CocoaPods needs UTF-8: `export LANG=en_US.UTF-8`.
- Component tests are written with `jest-expo` + React Native Testing Library (`apps/client/test`). Vitest is used only in pure TS packages, because it cannot process React Native's Flow sources.

### CI
[`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs on every PR and every push to `main`: **Rust** (fmt, clippy, test), **TypeScript** (format, lint, typecheck, test), **Dev environment** (Postgres with Compose + `db-check`), **Access performance** and **PR title**. The new client is built by [`.github/workflows/client.yml`](.github/workflows/client.yml) (the `Client` check). The pnpm store, Cargo builds and Turborepo outputs are cached. A PR is not merged until all required checks are green.

Tasks run across packages with Turborepo. A new TS package extends `eslint.config.js` and `tsconfig.json` (`extends: "@secondbrain/config/tsconfig/base.json"`) from `@secondbrain/config` and defines the `lint`, `typecheck` and `test` scripts.

## Task tracking
GitHub Project: https://github.com/users/omerdn/projects/4
