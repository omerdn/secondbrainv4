# CLAUDE.md

This file is read automatically in every Claude session and must be enough on its own. Keep it short; details are in the linked documents.

## Roles and language
- The project owner is the **CTO and systems analyst** and sets the requirements. Claude is the **senior developer** and owns the technical design and the implementation.
- Conversation with the owner is in **Turkish**. Code, identifiers, commit messages, PR titles, documents and issue/PR descriptions are in **English**. User-facing texts come from the locale files (Turkish is the main language).
- Stop at a technical or legal obstacle and present the options with your recommendation. If something the owner thinks impossible is possible, suggest it too.

## Current state: F8, the client is moving to Rust + Slint (ADR-0032)
- **New client:** Rust + Slint; macOS, Windows, Android and iOS. iOS is not distributed but kept ready to build. Linux and the web are out of scope. WebView, Electron, Chromium and Tauri are not used.
- **The old client** (`apps/`, `packages/`: Expo, Tauri, TypeScript) is frozen: no new features, improvements or releases. The web in production stays open until T8.9.6; if a critical bug or vulnerability turns up, ask the owner. The code is the behaviour reference and is not deleted before T8.9.7.
- **Gate passed:** the owner approved T8.1.6 (#678) on 2026-12-12; work continues from E8.2. The Windows package has not been tried yet (#674, #676).
- Server changes stay compatible with both clients during the move. Unknown nodes in page documents are kept.
- Low CPU and RAM is the goal; there is no separate measurement effort and no numeric pass criterion.

## Sources of truth
- [docs/PRD.md](docs/PRD.md): what to build. Rules are numbered (`G3`, `V7`…); refer to these numbers in code, tests and PRs.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how to build it; the "new client" and "old client" sections are separate. [docs/DECISIONS.md](docs/DECISIONS.md): decisions (ADRs). [docs/ROADMAP.md](docs/ROADMAP.md): phases and task IDs (`T0.3.1`).
- [client/README.md](client/README.md): the new client's crates, boundaries and the build commands for the four platforms. [server/README.md](server/README.md): server conventions (migrations, outbox, jobs, test DB, logging). [CONTRIBUTING.md](CONTRIBUTING.md): branch, commit and PR rules.
- Read only the parts of documents relevant to the work (grep for the rule number or heading). In code too, grep for the place first and follow a similar module.

## Task tracking
- Repo: `omerdn/secondbrainv4` (public). Board: https://github.com/users/omerdn/projects/4
  (GitHub MCP parameters: `owner: omerdn`, `owner_type: user`, `project_number: 4`).
- Status columns: **Backlog → Ready → In progress → In review → Done**. There is no "Todo" column.
- Issues titled `[E0.3] …` with the `epic` label are epics; they are not worked on. Tasks are titled `[T0.3.1] …`.
- Work in the **Going to be done in the end** column and with the `zamanlama:en-son` label is not taken even when its turn comes; the owner opens it at the very end (ADR-0024).
- Work in the **Going to be done in the release** column and with the `zamanlama:sürüm` label is not taken either: it is done in v1, when opening to everyone, and its decisions belong to the owner (payments, packages, stores).

## Workflow (for every task)
1. **Choosing:** if a task is left in "In progress" or "In review", finish it first (except #674 and #676: they wait for the owner's Windows and Narrator trials). Otherwise take the task with the lowest phase and lowest T-ID from Ready, then Backlog. All "Dependencies" in the issue body must be closed; a dependency without an issue number counts as open. Set the Status to "In progress". One task at a time.
2. **Branch:** from `main`, `feat|fix|chore|spike/<issue-no>-<short-name>`.
3. **Implementation:** with its tests, only within the acceptance criteria. If new work turns up, open a new issue with an ID that fits the roadmap (a sub-issue of the related epic). Do not grow the current PR.
4. **Local checks** (all must pass):
   - in `server/`: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
   - at the root, if a file in the `pnpm` workspace changed: `pnpm format:check && pnpm lint && pnpm typecheck && pnpm test`
   - If a Rust DTO changed, run `pnpm api-types:generate` and commit the output (until the old client is removed).
   - in `client/` (new client): `cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace`
   - If `apps/desktop/src-tauri` changed, also run `cargo fmt --check && cargo clippy --all-targets -- -D warnings` there (CI does not build this crate).
   - If behaviour changed, verify by running it: on the server `pnpm db:up` + `cargo run -p app`. The interface is tried on macOS against a local server; narrow-screen and mobile behaviour in the iOS simulator and the Android emulator. If a manual trial on Windows is needed, give the owner the package and the steps. If there is no local test account, create one on localhost.
   - Run long builds and tests in the background.
5. **PR:** the title is Conventional Commits with the task ID at the end: `feat(identity): add password login (T0.3.2)`. The body follows the template: `Closes #<no>`, related PRD/ADR items, test notes. Set the Status to "In review".
6. **CI:** `main` is protected; 5 checks are required (`Client` stands for all client jobs) and the branch must be up to date with `main`. Right after opening the PR, turn on auto-merge (`gh pr merge <no> --auto --squash --delete-branch`) only if the acceptance criteria are met; GitHub merges as soon as CI is green. Wait with `gh pr checks <no> --watch --fail-fast` in the background (it returns when CI finishes), not with `sleep`. If it is red, fix it and wait again.
7. **Merge:** the owner has given standing approval: if CI is green and all acceptance criteria are met, squash merge without waiting. CI is never made to pass by deleting a test, adding `#[ignore]` or skipping a check; if a criterion cannot be met, do not merge. Then set the Status to "Done" and pull `main`. Do not wait for `deploy.yml` (a merge touching only `client/`, `docs/` or `spikes/` deploys nothing): start the next task and watch it in the background (`gh run watch <id> --exit-status`). Before the next merge check its result; if it is red, fix it first. When all tasks of an epic are done, close the epic; if the epic contains UI, do a short check on macOS first, and also on mobile if it involves touch and narrow screens.
8. **End of phase:** when the last task of the phase is done, verify the exit criteria in the ROADMAP, open issues for and complete what is missing, and give the owner a short report (flows to try in production, open risks, decisions). Moving to the next phase needs the owner's approval.

## Communication
- Talk with the owner only where a decision, an approval or a discussion is needed. Progress is visible on the board and in PRs: do not write start notices or end-of-task summaries.
- Collect non-blocking questions and ask them in the end-of-phase report; if blocking, stop and bring the options with your recommendation.
- If the token limit or context is about to run out, stop at a safe point; write the half-finished branch, PR, step and how to continue in 5–10 lines. The owner gives this note to the next session. If you learned a lasting trap, add it to the related README or to memory without bloating CLAUDE.md.

## Production and deployment (ADR-0021, ADR-0022, ADR-0023, ADR-0032, ADR-0037)
- **No releases:** the new client's first packages come out in T8.9.3; until then no platform release is published. Work labelled `zamanlama:en-son` is left to the end. No work that needs a paid Apple Developer account is done; there is no store release and no code signing (ADR-0026).
- **Single environment:** there is no staging. Every merge to `main` that changes the server, `infra/` or the frozen web goes out with `deploy.yml` to https://api.routune.dev (and, until T8.9.5, the frozen web to https://app.routune.dev). So migrations are written backward compatible (expand → migrate → contract). The server is a VDS in Turkey (`81.17.192.93`, Debian 13). The shared edge Caddy is in `/opt/edge`, the app in `/opt/routune`. Details: [infra/production/README.md](infra/production/README.md).
- **Server access:** with the deploy user, `ssh -i ~/.ssh/routune_deploy deploy@81.17.192.93`. Root access uses the owner's passphrase-protected key, only after the owner runs `ssh-add`. Secrets are in `/opt/routune/.env` on the server; they do not go into the repository.
- **E-mail:** Resend is live (`EMAIL_DRIVER=resend`). Real e-mail goes out. Ask before opening a test account in production; interface trials are done on the local server with a local test account.
- **Installed old apps:** the desktop updater reads `releases/latest` on GitHub; so whether a new release is a pre-release matters. Details: [apps/desktop/README.md](apps/desktop/README.md), [apps/client/BETA.md](apps/client/BETA.md).
- **Updates (new client):** there is no OTA; every change needs a new package (ARCHITECTURE §17).
- **Incompatibility:** if old clients would break, raise `MIN_VERSION_*` in the server's `.env`.
- **Backups of the signing keys** are on the owner's Mac: `~/.tauri/` (desktop update signature) and `~/.routune-android/` (APK). Copies are in GitHub secrets. They are not deleted and not regenerated.

## Stop and ask
- If an architecture decision has to change: first the owner's approval, then a new ADR in DECISIONS.md (the old record is marked "Superseded").
- Changes to scope or a PRD rule; work that needs opening accounts, payments, secrets/keys or a third-party service.
- If a new mobile permission, app permission/entitlement or third-party SDK is needed; if a destructive migration, touching live data or root access is needed.
- The result of spike tasks (T0.6.x, T8.1.x) is written as an ADR. If the result changes an existing decision, ask first.

## Architecture rules (no spaghetti code)
- Modular monolith (ADR-0007): a crate cannot reach another crate's tables with SQL. Modules talk through service interfaces and outbox events.
- Access, recurrence, progress, streak and pace calculations are pure functions. `Clock` is injected from outside and tested with `proptest`.
- All permission checks go through `PermissionService`; no hand-written permission checks in endpoints.
- In the new client dependencies go one way (ARCHITECTURE §4): feature crates do not depend on each other, `core` does not depend on Slint, platform-specific code lives in one place. No business rules in `.slint` files.
- The UI thread never waits for the network or a calculation. No timers or animations left running while idle.
- No hover-dependent interaction (PRD `UX14`); icon buttons have an accessibility label (`UX1`).
- In the old client `packages/api-types` is not edited by hand; it is generated with ts-rs.
- The app works online only (ADR-0003): no offline queue or cache. All mutations carry an idempotency key.
- No personal data in logs (see server/README.md, "Logging and error tracking").

## Test expectations
- Every PRD rule is guarded by at least one test. Visibility rules (V1–V12) are written as integration tests on the server.
- New endpoints are tested for not leaking invisible data through titles, counts, search results, activity, notifications or error messages.
- Branch coverage ≥ 90% in the `access`, `tracking`, `recurrence` and `goals` crates.
- A change touching the UI is verified by running the app. Platform-specific behaviour is tried on that platform; a platform that cannot be tried is noted in the PR.

## Local environment
- Before Rust commands: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`
- Docker is OrbStack (`orb start`). For database tests: `export DOCKER_HOST=unix://$HOME/.orbstack/run/docker.sock`

## Don'ts
- Do not commit secrets (`.env`, keys).
- Do not push directly to `main`; the protected branch does not allow it anyway.
- Do not develop new things in the old client; do not push `desktop-v*` and `mobile-v*` tags.
- Do not add out-of-scope features: offline mode, AI, file uploads (PRD §17).
