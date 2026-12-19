# Roadmap

> Version: 1.1 · Date: 2026-12-12
> Sources: [PRD.md](PRD.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [DECISIONS.md](DECISIONS.md)
> Tasks are tracked in the GitHub Project: https://github.com/users/omerdn/projects/4

---

## Rules for moving to GitHub

This document is moved to GitHub as follows:

| Roadmap item | GitHub counterpart |
|---|---|
| **Phase** (e.g. `F0`) | **Milestone** (e.g. `F0 · Foundations`) |
| **Epic** (e.g. `E0.1`) | Issue with the `epic` label. Its tasks become **sub-issues** of this issue. |
| **Task** (e.g. `T0.1.1`) | Issue, a sub-issue of its epic |

- **Issue title:** `[T0.1.1] pnpm workspace + Turborepo setup`. The ID in square brackets shows the issue's place in the roadmap.
- **Labels:**
  - `faz:0` … `faz:8`
  - `alan:backend`, `alan:client`, `alan:infra`, `alan:docs`, `alan:design`
  - `tür:feature`, `tür:chore`, `tür:spike`, `tür:test`
  - `boyut:S` (≤ half a day), `boyut:M` (1–2 days), `boyut:L` (3–5 days)
  - `epic`
- **The issue body** has these sections: Context (which PRD and ARCHITECTURE items), Scope, Acceptance criteria (a bullet list), Dependencies (issue IDs), Notes.
- **Project status columns:** tasks start in `Backlog`. A task whose turn has come moves to `Ready`, one being worked on to `In progress`, one with an open PR to `In review`, a merged one to `Done`.
- **Order:** phases go in order. The epics within a phase may run in parallel as far as the stated dependencies allow.

Task line format: `ID · title · area · size`. The indented lines below it are the issue's scope and acceptance criteria.

---

## F0 · Foundations

**Goal:** set up the development infrastructure, get authentication and the app shell working on staging, and try the risky technical topics up front.

**Exit criteria:**
- A user can register and sign in on the staging environment.
- The empty app shell runs on the web.
- The connection policy (BP1–BP5) works.
- CI is green.
- The results of the technical explorations (spikes) are written as ADRs.

### E0.1 · Monorepo and tooling
- **T0.1.1** · pnpm workspace + Turborepo setup · infra · S
  - `apps/`, `packages/`, `server/` skeleton
  - `packages/config` (eslint, tsconfig, prettier)
  - `pnpm dev`, `pnpm lint`, `pnpm typecheck`, `pnpm test` commands work
- **T0.1.2** · Cargo workspace skeleton · backend · S
  - The crates in ARCHITECTURE §3 created empty
  - With rustfmt/clippy settings, `cargo build` and `cargo clippy -D warnings` pass cleanly
- **T0.1.3** · Local development environment · infra · S
  - Postgres 17 with Docker Compose (with the `pg_trgm`, `unaccent` extensions)
  - `.env.example`
  - Setup steps in the README
- **T0.1.4** · GitHub Actions CI · infra · M
  - Rust: fmt, clippy, test (with testcontainers)
  - TS: lint, typecheck, test
  - Caching
  - Required checks on PRs
- **T0.1.5** · PR and issue templates, commit convention · docs · S
  - Conventional Commits
  - PR template: linked issue, test notes and checklist
- **T0.1.6** · Session-independent workflow details in CLAUDE.md · docs · S (#58)

### E0.2 · Server skeleton · depends on: T0.1.2, T0.1.3
- **T0.2.1** · `app` crate · backend · S
  - axum, configuration
  - graceful shutdown
  - `GET /health`
- **T0.2.2** · `kernel` crate · backend · M
  - UUIDv7 typed ids
  - error type and HTTP mapping
  - `Clock` trait
  - pagination
  - validation helpers
- **T0.2.3** · `db` crate · backend · M
  - sqlx connection pool
  - migration flow
  - testcontainers-based test helper (an isolated schema per test)
- **T0.2.4** · Observability · backend · S
  - `tracing`, request id
  - structured JSON logs
  - Sentry integration
  - No personal data in logs
- **T0.2.5** · Outbox and domain event dispatcher · backend · M
  - The event is written to the `outbox` table in the same transaction
  - The dispatcher delivers events to subscribers
  - Delivered at least once
  - Tested
- **T0.2.6** · `jobs` crate · backend · M
  - A worker running with `SKIP LOCKED`
  - Retries with increasing waits (backoff)
  - Scheduled (cron) job definitions
  - Tested
- **T0.2.7** · ts-rs type generation · backend · S
  - Generation into the `packages/api-types` package
  - CI fails if the generated types differ
- **T0.2.8** · Server-side idempotency key handling · backend · S
  - `Idempotency-Key` header; the first response is stored and returned again on repeats
  - Old keys are cleaned up periodically

### E0.3 · Authentication (`identity`) · depends on: E0.2
- **T0.3.1** · `users`, `auth_identities`, `sessions` migrations · backend · S
- **T0.3.2** · Register, sign in and sign out with e-mail + password · backend · M
  - argon2id
  - Opaque token, stored hashed in the database
  - Cookie on the web, Bearer on mobile and desktop
  - Session list and ending sessions
- **T0.3.3** · E-mail verification and password reset · backend · M
  - `EmailSender` interface
  - A driver that writes to the log for the local environment
- **T0.3.4** · Google OAuth · backend · M
- **T0.3.5** · Sign in with Apple · backend · M
- **T0.3.6** · Rate limiting and CSRF protection · backend · S
- **T0.3.7** · Profile API · backend · S
  - Display name, avatar URL, time zone, language
- **T0.3.8** · Cleaning up expired sessions · backend · S

### E0.4 · Client skeleton · depends on: T0.1.1
- **T0.4.1** · Expo + Expo Router + react-native-web · client · M
  - Runs on the web
  - Opens in the iOS simulator
- **T0.4.2** · NativeWind and `packages/ui` tokens · design · M
  - Color, typography and spacing tokens
  - Light and dark theme
  - Team color variable
- **T0.4.3** · Base components · client · L
  - Button, Input, Text, Card, Sheet/Modal, Toast, Avatar, TagChip, EmptyState
  - All work on the web and mobile
- **T0.4.4** · `packages/api-client` · client · M
  - Typed fetch, error mapping
  - Client-side idempotency key generation
  - TanStack Query setup
- **T0.4.5** · Authentication screens · client · M
  - Register, sign in, password reset
  - Sign in with Google and Apple buttons
- **T0.4.6** · App shell · client · M
  - Sidebar (web and desktop), bottom tab bar (mobile)
  - Responsive breakpoints
- **T0.4.7** · i18n infrastructure · client · S
  - TR default, EN second language
- **T0.4.8** · Import restriction between `features/*` · client · S
  - ESLint rule (ARCHITECTURE §4.6)
- **T0.4.9** · CORS on the server (for the web client) · backend · S (#74)
- **T0.4.10** · E-mail verification screen · client · S (#77)
- **T0.4.11** · Sign in with Google on Android · client · M (#78)
  - `zamanlama:en-son` (ADR-0024)

### E0.5 · Real-time channel and connection policy · depends on: E0.3, T0.4.4
- **T0.5.1** · `realtime` crate · backend · M
  - `/ws` endpoint, authentication on connect
  - Channel subscriptions
  - ping/pong
  - Sending the server time when the connection is set up
- **T0.5.2** · Postgres `LISTEN/NOTIFY` bridge · backend · S
  - Broadcasting events between several server instances
- **T0.5.3** · Client connection state machine · client · M
  - The states in ARCHITECTURE §10.2
  - Unit tests
- **T0.5.4** · Connection screens · client · S
  - Cold start "No connection" screen
  - Full-screen lock layer when the connection drops
  - Keeping form content (BP1–BP5)
- **T0.5.5** · Query invalidation infrastructure with WS events · client · S
- **T0.5.6** · Closing WebSocket connections when a session ends · backend · S (#85)
- **T0.5.7** · The client reacting to a 4003 (session ended) close · client · S (#90)
- **T0.5.8** · An empty `EXPO_PUBLIC_API_URL` not falling back to the default · client · S (#93)

### E0.6 · Technical explorations (spikes)
The result of each spike is written as an ADR.
- **T0.6.1** · Spike: drag and drop kanban on react-native-web · client · M
  - A prototype that runs on the web and iOS
  - The library decision is made
- **T0.6.2** · Spike: TipTap + Yjs ↔ yrs y-sync end to end · backend · L
  - Two browsers can edit the same page
  - Trying 10tap-editor on mobile
- **T0.6.3** · Spike: packaging the web build with Tauri 2 · infra · S
  - Opens on macOS
  - Cookie and WebSocket work
- **T0.6.4** · Allowing the Tauri desktop origins for CORS and `/ws` · backend · S (#97)

### E0.7 · Staging environment · depends on: T0.2.1
- **T0.7.1** · Server Dockerfile and Compose · infra · M
  - `server`, `postgres`, `caddy` services
- **T0.7.2** · VPS setup and automatic deploy · infra · M
  - TLS
  - Code merged into the `main` branch is deployed to staging
- **T0.7.3** · Backups · infra · S
  - `pg_dump` and a WAL archive to S3-compatible storage
  - A restore is tried once and documented
- **T0.7.4** · The app name users see is Routune · client · S (#102)
- **T0.7.5** · UX fixes to existing screens before the beta packages · client · S (#104)
- **T0.7.6** · Routune icon, splash screen and favicon · design · S (#106)
- **T0.7.7** · Resend e-mail driver · backend · S (#108)
- **T0.7.8** · Fixing the Android release JS bundle under pnpm · client · S (#110)

---

## F1 · Core domain

**Goal:** prepare, with tests, the permission, object, tracking and recurrence engines all features will be built on.

**Exit criteria:**
- Branch coverage ≥ 90% in the `access`, `tracking` and `recurrence` crates.
- The client can show object cards, tags and filters.

### E1.1 · Permission engine (`access`) · depends on: F0
- **T1.1.1** · `access_relations` and `item_access` schema · backend · S
- **T1.1.2** · `compute_access` pure function · backend · L
  - The rules in ARCHITECTURE §6.3
  - Property tests with proptest
  - It is tested that inherited access never grants MANAGE/DELETE
- **T1.1.3** · Affected set calculation and synchronous recomputation · backend · M
- **T1.1.4** · Asynchronous expansion for large sets · backend · M
  - Removing access synchronous, expansion in the job queue
- **T1.1.5** · `PermissionService` · backend · M
  - `check`, `list_accessible`, `explain`, `preview` (V7, V11)
- **T1.1.6** · `AccessRevoked` event · backend · S
  - The realtime connections of a user who loses access are cut (V10)
- **T1.1.7** · V1–V12 integration test suite skeleton · test · M
  - A test file for each rule
  - Tests not yet implemented are marked `#[ignore]`

### E1.2 · Object base (`items`) · depends on: E1.1
- **T1.2.1** · `items` schema and CRUD service · backend · M
  - Archive
  - 30-day trash (N4)
- **T1.2.2** · Personal tags · backend · M
  - Creating, editing, attaching to an object
  - Visibility rule: only the owner sees a personal tag (E1, E2, E4)
- **T1.2.3** · Links · backend · M
  - link / unlink
  - Hidden link filter (B1–B3, V4, V9)
- **T1.2.4** · Invitation system · backend · M
  - `invitations` table, accept and decline
  - Notification hook (G5)
- **T1.2.5** · Activity log · backend · S
  - A1, A2
- **T1.2.6** · `last_touched_at` update rules · backend · S
  - Needed for H4
- **T1.2.7** · Filter engine and saved views API · backend · M
  - F1, F2
- **T1.2.8** · Removing page links whose owner lost access · backend · S
  - V13
- **T1.2.9** · Rate limit on the invitation endpoint · backend · S
  - ARCHITECTURE rate limits; must be done before V1 opens in E3.1

### E1.3 · Tracker engine (`tracking`) · depends on: E1.2
- **T1.3.1** · `trackers` and `tracker_entries` schema · backend · S
- **T1.3.2** · Aggregation methods and period calculations · backend · M
  - Pure functions
  - Tested
- **T1.3.3** · `ProgressProvider` trait and the tracker implementation · backend · M
  - "Should increase" and "should stay below a limit" directions (ARCHITECTURE §7)
- **T1.3.4** · Entry API · backend · S
  - Add, delete, list
  - Idempotent
- **T1.3.5** · Tracker definition API · backend · S
  - Create, read, edit (T1, K1); needed for T2.4.1

### E1.4 · Recurrence engine (`recurrence`) · depends on: T0.2.2
- **T1.4.1** · Generating recurrences · backend · L
  - RRULE + plan versions + time zone
  - Pure function
  - With proptest: "the 31st of the month", "the last day of the month", daylight saving transitions
- **T1.4.2** · Rotation calculation and swaps · backend · S

### E1.5 · Client core · depends on: E1.2, E0.4
- **T1.5.1** · Shared object card and object detail skeleton · client · M
- **T1.5.2** · Tag picker and tags screen · client · M
- **T1.5.3** · Filter bar · client · M
  - Saved views can be pinned to the sidebar
- **T1.5.4** · Sharing preview confirmation dialog · client · S
  - V7
- **T1.5.5** · "Why am I seeing this?" panel · client · S
  - V11
- **T1.5.6** · Trash and archive screens · client · S
- **T1.5.7** · Date, status and person in the filter bar · client · S (#207)
  - The data sources came in later phases (task statuses F2, friends F3); done within F3. The team filter moved to T5.1.7.
- **T1.5.8** · Sheet content staying above the keyboard · client · S

---

## F2 · Personal MVP

**Goal:** a single user can use all core features on the web. At the end of this phase the team starts using the app itself (dogfooding).

**Exit criteria:**
- Tasks, routines, goals, trackers, notebooks, Work Session, the Today screen, the calendar, search and the notification center work end to end.
- Critical flows have Playwright tests.
- A short check on the web was done at the end of every epic (ADR-0024).

### E2.1 · Tasks · depends on: F1
- **T2.1.1** · Tasks, sub-items and assignees: schema and API · backend · M
  - G1–G4
  - If a task is created without sub-items, a sub-item is created automatically from its title (G2)
- **T2.1.2** · Task `ProgressProvider` · backend · S
  - G3
- **T2.1.3** · Personal kanban API · backend · M
  - Creating and editing columns, placing tasks
  - Inbox column
  - Ordering by fractional index (G6)
- **T2.1.4** · Client: creating and editing tasks · client · M
  - Sub-item list
  - Dates
  - Tags
- **T2.1.5** · Client: kanban view · client · L
  - Drag and drop (according to the result of T0.6.1)
  - Column customisation
- **T2.1.6** · Client: task list view · client · S
- **T2.1.7** · Client: kanban automatic scrolling and long column virtualization · client · M
  - Work left over from ADR-0018

### E2.2 · Routines · depends on: F1
- **T2.2.1** · Routines and plan versions: schema and API · backend · M
  - R1–R3, R11–R13
- **T2.2.2** · Completion · backend · M
  - Kept as entries, daily target count
  - Partial completion counts (R4)
  - At most 3 days back (R7)
- **T2.2.3** · Streak calculation · backend · M
  - R9
  - Tested
- **T2.2.4** · Routine `ProgressProvider` · backend · M
  - Intersection of goal and routine ranges (D5)
  - Daily contribution capped at the target
- **T2.2.5** · Client: creating routines · client · L
  - Recurrence picker (daily, weekly, monthly, yearly, every N, the last day of the month)
  - Daily target count
  - Reminder times
- **T2.2.6** · Client: checking off routines · client · M
  - +1 counter
  - Heat map (R8)
  - Streak display
- **T2.2.7** · Routine reminder job · backend · S
  - In-app notification for now. Push is added in F4.

### E2.3 · Goals · depends on: E2.1, E2.2
- **T2.3.1** · Goals and goal links API · backend · S
  - Weights (D1, D2)
- **T2.3.2** · Goal calculation · backend · M
  - Actual (R), expected (E), pace (D3–D6)
  - Contribution breakdown per object
  - proptest
- **T2.3.3** · Client: creating goals · client · M
  - Linking objects
  - Editing weights
- **T2.3.4** · Client: goal detail · client · M
  - Actual and pace indicators
  - Contribution breakdown

### E2.4 · Trackers · depends on: E1.3
- **T2.4.1** · Client: general tracker · client · M
  - Creating: unit, target value, period, direction
  - Entering entries (with an optional note)
  - History chart (K1–K3)
- **T2.4.2** · Tracker period summary API · backend · S
  - Use within the period, remaining and over-limit (K2)
  - T2.4.1 depends on this

### E2.5 · Notebooks and pages · depends on: F1, T0.6.2
- **T2.5.1** · Notebook and page schema · backend · S
  - Automatically creating the user's default notebook
- **T2.5.2** · Collab server · backend · L
  - `/collab/:page` endpoint
  - y-sync protocol
  - Permission check on connect (read-only without EDIT)
  - Storing updates permanently
- **T2.5.3** · Snapshot and compaction job · backend · M
  - Extracting `plain_text` for search
- **T2.5.4** · Version history API and restoring an old version · backend · M
- **T2.5.5** · Process page · backend · M
  - Automatic creation
  - The server adding dated lines to the page
  - The `note_block_id` link in the entry (S1–S3, T3)
- **T2.5.6** · Client: notebook list and page tree · client · M
- **T2.5.7** · Client: TipTap editor (web) · client · L
  - Yjs provider
  - Toolbar (Y3, Y4)
- **T2.5.8** · Embeds and link previews · client · M
  - oEmbed/meta proxy on the server side
  - SSRF protection
- **T2.5.9** · Client: page linking interface · client · S
  - Preview dialog before linking
- **T2.5.10** · Client: latest status line · client · S
  - On object cards and in the detail (S3)

### E2.6 · Work Session (personal) · depends on: E1.2
- **T2.6.1** · Schema and timer state machine API · backend · M
  - W1–W3
- **T2.6.2** · Slice log and statistics API · backend · M
  - W4, W5
- **T2.6.3** · Client: timer screen · client · L
  - Pomodoro, stopwatch and break modes
  - Changing the linked object when paused
  - Slice log
- **T2.6.4** · Client: history and statistics screen · client · M

### E2.7 · Home, calendar and search · depends on: E2.1, E2.2, E2.3
- **T2.7.1** · "Today" API and the forgotten items query · backend · M
  - H1–H6
- **T2.7.2** · Client: Today screen · client · M
- **T2.7.3** · Calendar API · backend · M
  - Task dates, routine recurrences, goal ranges
- **T2.7.4** · Client: calendar views · client · L
  - Day, week and month
- **T2.7.5** · Search · backend · M
  - `tsvector`, Turkish configuration, trigram
  - `item_access` filter (AR1, AR2)
- **T2.7.6** · Client: global search · client · M
  - Keyboard shortcut
  - Result list
- **T2.7.7** · E2E: Playwright tests for the remaining critical flows · client · M
  - Tasks and kanban, goal progress, tracker entries, work sessions, search, calendar
  - Added in the F2 exit check

### E2.8 · Notification center (in-app) · depends on: E1.2
- **T2.8.1** · Notification schema, API and preferences · backend · M
  - BL1, BL3
- **T2.8.2** · Client: notification center · client · S

### Changes within the phase (opened later)
- **T2.0.1** · Moving recurring session rules to CLAUDE.md · docs · S (#315)

---

## F3 · Social and shared use

**Goal:** shared tasks, routines, notebooks and work sessions can be used with friends. All visibility rules are guarded by tests.

**Exit criteria:**
- The V1–V12 scenarios not tied to teams are active and green. The team scenarios (`T5.1.x`) open in F5.
- Two friends can use all the shared flows.

### E3.1 · Friendship · depends on: F2
- **T3.1.1** · Friendship API · backend · M
  - Sending a request, accepting, declining, unfriending, blocking
  - Rate limits and the wait before a repeat request (AK1, AK2)
- **T3.1.2** · Client: friends screen · client · M
  - Request inbox
  - Profile card

### E3.2 · Shared objects · depends on: E3.1
- **T3.2.1** · Inviting members to an object and removing them · backend · M
  - Owner, assignee and watcher roles (N2, G5, V1, V5)
- **T3.2.2** · Inherited visibility working end to end · backend · M
  - V2–V4, V8
  - Preview warnings (V7)
- **T3.2.3** · Assigning sub-items · backend · S
  - G4
- **T3.2.4** · Friend filter · backend · S
  - F3
- **T3.2.5** · Client: member management · client · M
  - Invitation notifications
  - Accept and decline
- **T3.2.6** · Completing the non-team visibility tests · test · M
  - All `#[ignore]` tests labelled `T3.x` active; the team-related `T5.1.x` scenarios are left to F5

### E3.3 · Shared routines · depends on: E3.2
- **T3.3.1** · Completion modes · backend · M
  - Shared pool and everyone separately (R5)
  - Shared streak (R10)
- **T3.3.2** · Duty/rotation and swaps · backend · M
  - R6
- **T3.3.3** · Client: shared routine view · client · M
  - Who did it and when
  - Rotation interface
- **T3.3.4** · Shared routine reminders going to the responsible people · backend · S (#348)
  - In a rotation, the person responsible for that occurrence; with fixed responsible people, those who have not reached their target (R13, R6, R5)

### E3.4 · Shared notebooks · depends on: E3.2
- **T3.4.1** · Notebook membership API · backend · S
  - editor and viewer roles (Y2)
- **T3.4.2** · Live cursors and awareness · client · S
  - Y3
- **T3.4.3** · Client: notebook sharing interface · client · S
  - "Shared" badge

### E3.5 · Social interactions · depends on: E3.1
- **T3.5.1** · Nudges · backend · S
  - At most 1 a day to the same person (AK3)
  - A blocked person cannot nudge
- **T3.5.2** · Emoji reactions · backend · S
  - AK4
- **T3.5.3** · Client: nudges, reactions and side-by-side progress view · client · M
  - AK5
- **T3.5.4** · Emoji reactions to tracker entries · backend + client · S
  - AK4 (owner decision 2026-11-28: "entries" covers tracker entries)

### E3.6 · Shared Work Session · depends on: E2.6, E3.1
- **T3.6.1** · Shared session infrastructure · backend · M
  - Participants
  - Shared timer events
  - Personal slices (W6)
- **T3.6.2** · Client: shared session · client · M
  - Inviting and joining
  - Live timer

### E3.7 · E-mail · depends on: T0.3.3
- **T3.7.1** · E-mail provider integration · backend · M
  - Invitation, verification and password reset templates

### Changes within the phase (opened later)
- **T3.0.1** · Moving the team visibility tests to the F5 exit criteria · docs · S (#289)
- **T3.0.2** · Aligning the ROADMAP with the opened issues and splitting T1.5.7 · docs · S (#349)
- **T3.0.3** · Writing the task status to the item (open, completed) · backend · S (#351)
  - For the F1 status filter; a dependency of T1.5.7

---

## F4 · Desktop, mobile and closed beta

**Goal:** the app runs on all platforms and the closed beta for friends and family starts.

**Exit criteria:**
- `.dmg`, `.exe`, `.apk` and `.ipa` files are built.
- Push notifications work.
- Account deletion and data export are ready.
- Beta users are using the app.

> **Note (ADR-0023, 2026-11-22):** by the owner's decision, the distribution and update tasks of E4.1 and T4.2.5–T4.2.7 in E4.2 are done before F1.

> **Note (ADR-0024, 2026-11-22):** the remaining platform work (T4.1.2, T4.2.1–T4.2.3) and releasing the beta packages are done after all phases are finished. No work that needs a paid Apple Developer account is done; iOS push is out of scope. T4.2.3 is done only on Android, with FCM. T4.3.3 became the legal consent infrastructure; the texts moved to T4.3.6 and were left to the end. T4.3.4 (in-app feedback) was left to the end; beta feedback is collected through GitHub issues. T4.4.2 is not done, per ADR-0021.

> **Note (ADR-0026, 2026-12-04):** T4.1.2 was taken out of the end and is done now together with the F7 work. iOS-specific work was dropped.

> **Note (ADR-0032, 2026-12-12):** this phase's tasks were for the old client (Expo, Tauri). Packages, updates and platform work are done in the new client in E8.8; Linux is out of scope.

### E4.1 · Desktop · depends on: T0.6.3
- **T4.1.1** · Tauri 2 app · infra · M
  - Packaging the web build
  - Window management
  - Bearer session (secure store) and Rust WebSocket (ADR-0020)
- **T4.1.2** · Desktop notifications · client · S
- **T4.1.3** · Build matrix · infra · M
  - `.dmg`, `.exe` and AppImage with GitHub Actions, GitHub Releases
- **T4.1.4** · Desktop automatic updates · client · M
  - `tauri-plugin-updater`, signed updates (ADR-0023)
- **T4.1.5** · Desktop deep links · client · S
  - Split out of T4.1.1

### E4.2 · Mobile
- **T4.2.1** · Android compatibility round · client · L
  - The iOS part was dropped with ADR-0026
  - Navigation, keyboard behaviour, safe areas, gestures
- **T4.2.2** · Mobile editor · client · M
  - 10tap-editor integration
- **T4.2.3** · Android push notifications (FCM) · backend · M
  - Device token management
- **T4.2.4** · Web Push · backend · S
- **T4.2.5** · Mobile packages (CI) · infra · M
  - APK, iOS simulator package and unsigned `.ipa`; our own CI instead of EAS Build (ADR-0023)
- **T4.2.6** · Mobile OTA updates · client · M
  - `expo-updates`, from our own server (ADR-0023)
- **T4.2.7** · Minimum supported client version · backend · S

### E4.3 · Musts before the beta
- **T4.3.1** · Account deletion flow · backend · M
  - Ownership transfer guide
  - Automatic transfer and deletion job after 30 days (HS2)
- **T4.3.2** · Data export · backend · M
  - JSON and Markdown (HS3)
- **T4.3.3** · Legal consent infrastructure · backend · M
  - Pages with placeholder text, required consent at registration, recording the consent version (HS5)
- **T4.3.4** · In-app feedback and bug reporting · client · S
- **T4.3.5** · Weekly summary · backend · M
  - Calculation job
  - E-mail and in-app display (OZ1)
- **T4.3.6** · Legal texts · docs · S
  - Privacy policy, KVKK information notice, terms of use (HS5); at the end
- **T4.3.7** · Assignment notifications · backend · S (#407)
  - BL2; found missing at the end of F3
- **T4.3.8** · Sharing change notifications · backend · S (#408)
  - BL2, V9
- **T4.3.9** · Forgotten items reminder · backend · S (#409)
  - BL2, H4

### E4.4 · Beta
- **T4.4.1** · Beta installation document · docs · S
  - Installation instructions for each platform
  - How to get past the unsigned app warnings
- **T4.4.2** · Separating production from staging · infra · M
- **T4.4.3** · Beta start · docs · S
  - Process for classifying and prioritising feedback

### Changes within the phase (opened later)
- **T4.0.1** · Summarising the production environment and release arrangement in CLAUDE.md · docs · S (#128)
- **T4.0.2** · Writing down the web-first workflow and postponing platform releases · docs · S (#176)

---

## F5 · Teams

**Goal:** teams can use tasks, routines, goals and notebooks with roles and permissions.

**Exit criteria:** a team can use all core features with the role matrix. The large team performance test passes. The remaining `T5.1.x` visibility scenarios are opened; the whole V1–V12 suite is active and green.

### E5.1 · Team foundation · depends on: F3
- **T5.1.1** · Teams and membership · backend · M
  - `teams`, `team_members`
  - Join invitation, accept and decline (TK1, TK2)
- **T5.1.2** · Roles and the permission matrix · backend · L
  - `PermissionService` integration (TK3)
- **T5.1.3** · Team objects · backend · M
  - Owner team
  - Visibility mode: the whole team or only the assignees (V12)
  - Assignee and watcher roles (TK4)
- **T5.1.4** · Team tags · backend · M
  - E3
  - Team color and a distinctive style on the client
- **T5.1.5** · Team notebooks · backend · M
  - Y2
- **T5.1.6** · Leaving a team · backend · S
  - TK7
- **T5.1.7** · Team in the filter bar · client · S
  - Split out of T1.5.7; team list and keeping it in saved views (F1, F3)
- **T5.1.8** · Team ownership of tasks, routines, goals and trackers · backend · M
  - Came out of T5.1.3; creating on behalf of a team and direct assignment within the team (V12, TK2, TK4)

### E5.2 · Team interface · depends on: E5.1
- **T5.2.1** · Team settings page · client · L
  - TK5
- **T5.2.2** · Team board · client · L
  - TK6
- **T5.2.3** · Activity log view and filters · client · M
- **T5.2.4** · Access calculation performance test for large teams · test · M
  - 1,000 members and 50 thousand objects
- **T5.2.5** · Creating team objects and the visibility mode · client · M
  - Came out of T5.1.3; owner choice, mode, assignees and watchers; a warning before widening (V12, V7)
- **T5.2.6** · Inviting to a team by e-mail · backend · S
  - For T5.2.1; account existence does not leak (TK2, AK2)
- **T5.2.7** · Team board and activity filter endpoints · backend · M
  - For T5.2.2 and T5.2.3 (TK6, A2)
- **T5.2.8** · Enforcing the "see the activity log" permission · backend · S
  - TK3, A2
- **T5.2.9** · On a team role change, recomputing access only for the changed user · backend · M
  - Came out of the T5.2.4 measurement (V8, V10, §6.4)

---

## F6 · Module system and module packages

**Goal:** set up the module infrastructure and release the first module packages.

**Exit criteria:** the subscription and budget package can be used. Modules can be turned on and off per user or per team.

### E6.1 · Module infrastructure · depends on: F2
- **T6.1.1** · `ModuleManifest`, module registration, turning on and off · backend · M
  - M1
- **T6.1.2** · Client module registry · client · M
  - The module's route, home widget and object card

### E6.2 · Subscription and budget package · depends on: E6.1
- **T6.2.1** · Budget tracking · backend+client · M
  - Categories
  - Monthly limit
- **T6.2.2** · Subscription tracking · backend+client · M
  - Renewal dates and reminders
  - Automatic entry into the budget

### E6.3 · Later modules · depends on: E6.1
- **T6.3.1** · Series/film tracking · backend+client · L
  - Shared progress with a friend
- **T6.3.2** · Book and course tracking · backend+client · M
- **T6.3.3** · Calorie tracking · backend+client · M
- **T6.3.4** · Belongings tracking · backend+client · M

---

## F7 · Monetization, integrations and release

**Goal:** bring in the revenue model, add external integrations and publish the app in the stores.

> **Note (ADR-0026, 2026-12-04):** going to iOS is cancelled; the App Store release is on hold, there is no Play Store release; no code signing. These items were brought forward and are done in this order: T7.3.3, T7.2.3, T4.1.2, T7.3.1 (weekly/monthly/yearly Wrapped), T7.3.2 (without iOS), T7.4.3. New native code and packages are allowed for them; when they are done, new desktop and mobile packages are released.

> **Note (owner decision, 2026-11-27):** F7's monetization, calendar, Wrapped, widget and release work is not needed in the beta. It is done in v1, when opening to everyone; on the board it is in the "Going to be done in the release" column with the `zamanlama:sürüm` label. The contents of the paid packages are not decided yet. For now only T7.3.3 (template gallery and store infrastructure) is done in F7.

### E7.1 · Monetization
- **T7.1.1** · Package definitions and entitlement infrastructure · backend · M
- **T7.1.2** · Web and desktop payments (Stripe) · backend · L
- **T7.1.3** · Mobile in-app purchases · backend+client · L
  - Evaluating and integrating RevenueCat (GM2)

### E7.2 · Calendar integrations
- **T7.2.1** · iCal feed · backend · S
- **T7.2.2** · Google Calendar and Apple Calendar · backend · L
- **T7.2.3** · Review of the in-app calendar against C1 · backend+client · M (#454)
  - Gaps and bugs in the day, week and month views; no external integration (ADR-0026)

### E7.3 · Engagement
- **T7.3.1** · Wrapped: weekly, monthly, yearly · backend+client · L
  - OZ2–OZ6; calculations shared with the weekly summary (`app::weekly`); home cards (ADR-0026)
- **T7.3.2** · Widgets · client · L
  - Android home screen widget (native code with an Expo config plugin)
  - macOS menu bar (Tauri tray)
  - No iOS widget (ADR-0026)
- **T7.3.3** · Template gallery and store infrastructure · backend+client · L
  - Template model, gallery, creating from a template; no payments and no public publishing

### E7.4 · Release
- ~~**T7.4.1** · Code signing · infra · M~~ · will not be done (ADR-0026)
- ~~**T7.4.2** · App Store and Play Store release · infra · M~~ · App Store on hold, no Play Store (ADR-0026)
- **T7.4.3** · Desktop automatic updates · infra · M
  - Tauri updater; end-to-end trial with unsigned packages

### E7.5 · Tag strip and organising with tags · owner decision (2026-12-04)
- **T7.5.1** · PRD, ADR and ROADMAP update · docs · S (#464)
  - E4 updated, E5–E8 added; ADR-0027
- **T7.5.2** · Tag choice in creation forms and all details · client · M (#465)
  - G1, E8; including the task form tags skipped in T2.1.4
- **T7.5.3** · Tag management screen · client · M (#466)
  - E4, TK3
- **T7.5.4** · Endpoint for the visible object ids of the selected tags · backend · S (#467)
  - E2, E6, ADR-0027
- **T7.5.5** · Top tag strip and app-wide tag filter · client · L (#468)
  - E5, E6, E7

### E7.6 · Interface simplification and new layout · owner decision (2026-12-04) (#474)
- **T7.6.1** · PRD, ADR-0028 and ROADMAP update; installing the design skills · docs · S (#475)
  - `UX1`–`UX7`, `E5a` added; `E5`, `E6`, `G7` updated; `Y6`, `W7`; ADR-0028
- **T7.6.2** · Icon language: the icon button component and turning text buttons into icons · client · L (#476)
  - `UX1`
- **T7.6.3** · Contextual warnings: non-critical rule warnings only at the moment of violation · client · M (#477)
  - `UX2`, `G2`
- **T7.6.4** · Removing the task list view and the card "Move" button · client · S (#478)
  - `G7`
- **T7.6.5** · Opening object details in a pop-up window (modal) · client · L (#479)
  - `UX3`
- **T7.6.6** · Person and gear icons in detail modals · client · M (#480)
  - `UX5`
- **T7.6.7** · Compact layout of modals that uses the screen · client · L (#481)
  - `UX4`
- **T7.6.8** · Top bar: notifications, friends, search, calendar, user menu · client · L (#482)
  - `UX6`
- **T7.6.9** · Moving the tag strip under the top bar, fading and scroll arrows · client · M (#483)
  - `E5`
- **T7.6.10** · Tag filter from the search box · client · M (#484)
  - `E6`
- **T7.6.11** · Tag order preference and last use (server) · backend · S (#485)
  - `E5a`
- **T7.6.12** · Tag order preference (client) · client · M (#486)
  - `E5a`
- **T7.6.13** · Notebooks: pages in the inner left menu, notebook switcher · client · L (#487)
  - `Y6`
- **T7.6.14** · Work Session: session on the left, history and statistics as widgets on the right · client · M (#488)
  - `W7`
- **T7.6.15** · Animation polish and Impeccable design audit · client · M (#489)
  - `UX7`
- **T7.6.16** · Theme choice in Settings: system, light, dark (per device) · client · S (#505)
  - `UX8`
- **T7.6.17** · Only one's own order in the tag strip; "recently used first" removed · client, backend · S (#507)
  - `E5a`
- **T7.6.18** · Removing the unused "recently used" traces (contract) · backend · S (#508)
  - `E5a`

### E7.7 · Beta feedback · owner decision (2026-12-06) (#510)
> The feedback round from the owner's beta trial (ADR-0029, ADR-0030). This epic does not depend on the postponed F7 work; when told "do F7", this epic and the work that was not postponed are taken.
- **T7.7.1** · Recording the 2026-12-06 feedback decisions in the PRD, ADRs and ROADMAP · docs · M (#511)
  - PRD §2.1, §5–§13 · ADR-0029, ADR-0030
- **T7.7.2** · Clearing answered invitations and notifying the inviter on decline · backend, client · S (#512)
  - `BL2`, `BL4`, `G5`
- **T7.7.3** · Moving read notifications to the "Read" tab · client · S (#513)
  - `BL4`
- **T7.7.4** · Names of linked objects in the add-member warning · backend, client · S (#514)
  - `V7`
- **T7.7.5** · A person added to a note seeing the owner, and the deletion message · backend, client · S (#515)
  - `V6`, `Y5`
- **T7.7.6** · Session invitations landing in notifications and the "end for everyone" screen · backend, client · S (#516)
  - `W6`, `BL2`
- **T7.7.7** · Versioning the routine completion mode and the "everyone separately" counting bug · backend, client · L (#517)
  - `R5`, `R5a`, `R9`–`R11`, ARCHITECTURE §7.2, §7.4
- **T7.7.8** · Two-account test matrix for shared routines · backend · M (#518)
  - `R5`, `R5a`, `R6`, `R7`, `R9`, `R10`
- **T7.7.9** · Thin, theme-matching scroll bars · client · S (#519)
  - `UX10`
- **T7.7.10** · Date format as an account preference; masked date field with a calendar · backend, client · L (#520)
  - `UX9`
- **T7.7.11** · Separate hour and minute in the routine time picker · client · S (#521)
  - `R13`, `UX9`
- **T7.7.12** · Unique username: registration, rules and migration (expand) · backend, client · M (#522)
  - `AK6`, §13
- **T7.7.13** · Finding and adding a friend only by username · backend, client · M (#523)
  - `AK1`, `AK6`, `V1`
- **T7.7.14** · Settings as a modal; changing username and password · backend, client · M (#524)
  - `UX6`, §13
- **T7.7.15** · Preventing task creation without sub-items · backend, client · S (#525)
  - `G2`, `UX2`
- **T7.7.16** · Kanban column header: color, move arrows, in-place rename, delete · backend, client · M (#526)
  - `G6`, `G6a`
- **T7.7.17** · Linked objects box under the tags in details · client · M (#527)
  - `UX12`, `UX5`
- **T7.7.18** · People picker with search and multiple selection · client · S (#528)
  - `UX13`
- **T7.7.19** · Step-by-step creation of tasks and routines, editable summary · client · L (#529)
  - `UX11`, `G1`, `R1`
- **T7.7.20** · Equal weight in goal progress · backend, client · S (#530)
  - `D3`, `D6`, ARCHITECTURE §7.3
- **T7.7.21** · Editing goal dates afterwards · backend, client · S (#531)
  - `D1`, `D5`, `D7`
- **T7.7.22** · Ownership transfer for tasks, routines, goals, trackers and notebooks · backend, client · L (#532)
  - `N1`, `N5`, `V5`, `V6`, ADR-0029
- **T7.7.23** · Goal linking rules and membership through goals · backend, client · L (#533)
  - `D2`, `D8`, `D9`, `V5`, `V7`, `V8`, ADR-0029
- **T7.7.24** · Pending access requests and the yellow warning on the goal · backend, client · M (#534)
  - `D10`, ADR-0029
- **T7.7.25** · Step-by-step goal creation and optional linking steps · client · M (#535)
  - `UX11`, `D8`
- **T7.7.26** · Deleting tracker entries and trackers · backend, client · M (#536)
  - `K4`, `N4`, `V6`
- **T7.7.27** · Keeping the entry note only in the entries list · backend, client · S (#537)
  - `T2`, `T3`, `S1`
- **T7.7.28** · Renewing tracker creation with ready-made patterns and plain language · backend, client · L (#538)
  - `T1`, `K1`, `K5`
- **T7.7.29** · Routine–tracker link and member syncing · backend, client · L (#539)
  - `R14`, `T4`, ADR-0007
- **T7.7.30** · Sentence labels for shared routine modes · client · S (#540)
  - `R5`
- **T7.7.31** · Object kind in the linking picker; warning only on new access · client · S (#541)
  - `V7`, `UX2`
- **T7.7.32** · Editor top bar: linked objects, members, presence · client · M (#542)
  - `Y3`, `Y9`
- **T7.7.33** · Selected state and consistent tiles in the editor toolbar · client · S (#543)
  - `Y4`, `UX1`
- **T7.7.34** · Editor tables: add/remove rows and columns, no nesting, row scrolling · client · M (#544)
  - `Y4`
- **T7.7.35** · Page-level sharing, an undeletable default notebook, moving pages (server) · backend · L (#545)
  - `Y2`, `Y5`, `Y7`, `Y8`, `V2`, `V7`, ADR-0029
- **T7.7.36** · Page sharing and moving (client) · client · M (#546)
  - `Y2`, `Y7`, `Y8`
- **T7.7.37** · Inherited page permission following the role on the linked object · backend · M (#547)
  - `V3`, ADR-0029
- **T7.7.38** · Explaining the effect of linking a page; linking only by the owner · client · S (#548)
  - `V4`, `V7`, `B2`
- **T7.7.39** · List of open sessions on the Work Session entry screen · client · M (#549)
  - `W10`, `W1`, `W6`
- **T7.7.40** · Editable pomodoro durations and per-session end behaviour · backend, client · M (#550)
  - `W2`, `W8`
- **T7.7.41** · Logging pause/resume/stop times in slices · backend, client · M (#551)
  - `W4`
- **T7.7.42** · Notification and optional chime when a pomodoro ends · client · S (#552)
  - `W9`, `BL1`
- **T7.7.43** · Session statistics per object: total, count, average · backend, client · M (#553)
  - `W5`, `W7`
- **T7.7.44** · Goal templates that carry linked objects · backend, client · L (#554)
  - `ŞB1`, `ŞB2`
- **T7.7.45** · Sharing a template with selected or all friends · backend, client · M (#555)
  - `ŞB3`, `V1`
- **T7.7.46** · Removing unused columns: display name, goal weights (contract) · backend · S (#556)
  - `AK6`, `D3`
- **T7.7.47** · Showing a person's name as the username everywhere (migrate; before T7.7.46) · backend, client · M (#569)
- **T7.7.48** · Team invitation by username (e-mail invitation goes away, AK6) · backend, client · S (#572)
  - `AK6`
- **T7.7.49** · On wide screens, opening a page seen only through a link without redirecting to a notebook the person cannot see (V3) · client · S (#601)
  - `V3`
- **T7.7.50** · Sending `item.changed` to everyone who sees a shared object when it changes; screens refresh without reloading (ARCHITECTURE §10.1) · backend · L (#611)
  - The event carries only the id and kind; it does not go to a person who cannot see the object. Changes other members must not notice, such as tags, links and invitations, produce no event (V9, E2, G5).

### E7.8 · Design language 1.0 · owner decision (2026-12-11) (#617)
Source: `design/` (Routune design language 1.0). In a conflict the PRD wins (`UX14`). Design pieces that need the data model are not opened until the owner approves (ADR-0031).
- **T7.8.1** · PRD, ADR-0031 and ROADMAP update; bringing the design package into the repository · docs · S (#618)
- **T7.8.2** · Design variables and fonts (Day / Evening) · client · M (#619)
- **T7.8.3** · Base components and interaction states · client · L (#620)
- **T7.8.4** · Design icon set (react-native-svg) · client · M (#621)
- **T7.8.5** · Sidebar (Focus / Track / Organise), top bar and narrow-screen drawer · client · L (#622)
- **T7.8.6** · Today screen · client · L (#623)
- **T7.8.7** · Automatic theme: Evening from 19:00 to 07:00 · client · S (#624)
- **T7.8.8** · Task board · client · L (#625)
- **T7.8.9** · Routines screen · client · M (#626)
- **T7.8.10** · Goals screen · client · M (#627)
- **T7.8.11** · Trackers screen · client · M (#628)
- **T7.8.12** · Work session and focus mode · client · L (#629)
- **T7.8.13** · Notebook layout and the "/" block menu · client · L (#630)
- **T7.8.14** · New task and new routine windows · client · M (#631)
- **T7.8.15** · Object detail: a panel from the right on wide screens · client · M (#632)
- **T7.8.16** · ⌘K command palette and keyboard shortcuts · client · L (#633)
- **T7.8.17** · "Undo" toast after completing · client · M (#634)
- **T7.8.18** · Applying the design language to screens without a design · client · L (#635)
- **T7.8.19** · Removing the old color and type tokens (contract) · client · S (#636)
- **T7.8.20** · Recording the 2026-12-12 owner decisions (`R15`, `D11`, `D12`) · docs · S (#656)
- **T7.8.21** · Last-7-days strip on the routine card · client · S (#657)
- **T7.8.22** · A "completed" state for goals · backend, client · M (#658)
- **T7.8.23** · Choosing a goal while creating a task or routine · client · M (#659)

### Changes within the phase (opened later)
- **T7.0.1** · Moving F7's release work to the "release" column · docs · S (#405)
- **T7.0.2** · Recording the 2026-12-04 owner decisions (ADR-0026) · docs · S (#453)
- **T7.0.3** · Sharing card in a flat brand color instead of a purple gradient (unslop-anything scan) · client · S (#615)
---

## F8 · Slint client

**Goal:** move the client entirely to Rust + Slint and remove the old client that rests on a WebView (owner decision, 2026-12-12, ADR-0032). Platforms: macOS, Windows, Android and iOS (not distributed, kept ready to build).

**Exit criteria:**
- The new app is installed and used on macOS, Windows and Android; the iOS build is green.
- Every PRD rule the old client met is met in the new app (T8.9.2).
- Existing pages open without data loss and are edited together.
- Installed users moved to the new app; the web app and the TypeScript code were removed.

> **Gate:** the owner approved T8.1.6 (#678) on 2026-12-12; tasks and sizes were updated according to the spike results ([report](F8-SPIKE-RAPORU.md)).

> **Note:** there is no separate measurement effort and no numeric pass criterion for resource use. Linux and the web are out of scope. The status of open work tied to the old client (F0, F4, F7) is updated by owner decision.

### E8.1 · Slint decision and technical explorations (#664)
Trying the risky parts of the move to Slint up front and settling the decision with an ADR. **This epic is a gate:** E8.2–E8.9 do not start until T8.1.6 is closed with the owner's approval.
- **T8.1.1** · Moving to Slint and freezing the web: ADR, PRD, ROADMAP and CLAUDE.md · docs · M (#673)
- **T8.1.2** · Spike: a Slint app that opens on four platforms · client, infra · L (#674)
  - Depends on: T8.1.1
- **T8.1.3** · Spike: a yrs-based rich text editor in Slint · client · L (#675)
  - Depends on: T8.1.2
- **T8.1.4** · Spike: text input, selection and screen readers on Android and iOS · client · M (#676)
  - Depends on: T8.1.2, T8.1.3
- **T8.1.5** · Spike: kanban drag and drop, long lists and motion · client · M (#677)
  - Depends on: T8.1.2
- **T8.1.6** · Move gate: spike results and owner approval · docs · S (#678)
  - Depends on: T8.1.2, T8.1.3, T8.1.4, T8.1.5

### E8.2 · Rust client core (#665)
The client layer independent of the interface: API, real-time channel, state, session, language, tests and CI.
- **T8.2.1** · Client Cargo workspace and module boundaries · infra · M (#679)
  - Depends on: T8.1.6
- **T8.2.2** · Shared contract crate of server and client · backend, client · L (#680)
  - Depends on: T8.2.1
- **T8.2.3** · HTTP client: bearer session, idempotency and error model · client · M (#681)
  - Depends on: T8.2.2
- **T8.2.4** · Real-time channel and connection policy · client · L (#682)
  - Depends on: T8.2.3
- **T8.2.5** · State layer: queries, invalidation and Slint models · client · L (#683)
  - Depends on: T8.2.3, T8.2.4, T8.2.13, T8.2.14
- **T8.2.6** · Storing the session token securely on four platforms · client · M (#684)
  - Depends on: T8.2.1
- **T8.2.7** · Language, date, time and number formats · client · M (#685)
  - Depends on: T8.2.1
- **T8.2.8** · Client test infrastructure · client, infra · M (#686)
  - Depends on: T8.2.1, T8.2.3
- **T8.2.9** · CI: four-platform builds and client checks · infra · M (#687)
  - Depends on: T8.2.1
- **T8.2.10** · Device preferences and client logging · client · S (#688)
  - Depends on: T8.2.1
- **T8.2.11** · TalkBack support on Android · client · M (#761)
  - Depends on: T8.2.1
- **T8.2.12** · Frame rate and text input on a real Android phone · client · M (#762)
  - Depends on: T8.2.1
- **T8.2.13** · Shared contract: object, access, task, routine, goal and tracker types · backend · M (#764)
  - Depends on: T8.2.2
- **T8.2.14** · Shared contract: notebook, session, notification, social, team and extra module types · backend · M (#765)
  - Depends on: T8.2.2
- **T8.2.15** · Operating system events: network change, sleep and returning to the foreground · client · M (#768)
  - Depends on: T8.2.4
- **T8.2.16** · Reliably deleting the session token on Windows · client · S (#777)
  - Depends on: T8.2.6

### E8.3 · Slint design system (#666)
Building Routune design language 1.0 (`design/`, `UX14`) as Slint components.
- **T8.3.1** · Design tokens and themes · client, design · M (#689)
  - Depends on: T8.2.10
- **T8.3.2** · Embedded fonts and icon set · client, design · M (#690)
  - Depends on: T8.3.1
- **T8.3.3** · Base components · client, design · L (#691)
  - Depends on: T8.3.2, T8.2.8
- **T8.3.4** · Layers: dialog, panel, menu and toast · client, design · L (#692)
  - Depends on: T8.3.3
- **T8.3.5** · Pickers: date, time, choice list, people and color · client, design · L (#693)
  - Depends on: T8.3.4, T8.2.7
- **T8.3.6** · Charts: heat map, progress and tracker chart · client, design · M (#694)
  - Depends on: T8.3.1
- **T8.3.7** · Keyboard, focus, screen reader and motion rules · client, design · L (#695)
  - Depends on: T8.3.4
- **T8.3.8** · Component gallery · design · S (#696)
  - Depends on: T8.3.3, T8.3.4, T8.3.5, T8.3.6
- **T8.3.9** · Title and status bars follow the chosen theme · client · S (#782)
  - Depends on: T8.3.1

### E8.4 · Shell, account and shared flows (#667)
Navigation, sign-in, settings, search and the shared windows all modules use.
- **T8.4.1** · Navigation and app shell · client · L (#697)
  - Depends on: T8.3.4, T8.2.5
- **T8.4.2** · Registration, sign-in, password reset and legal consent · client · L (#698)
  - Depends on: T8.4.1, T8.2.6
- **T8.4.3** · Sign in with Google and Apple · backend, client · L (#699)
  - Depends on: T8.4.2
- **T8.4.4** · No connection, update required and error screens · client · M (#700)
  - Depends on: T8.4.1, T8.2.4, T8.2.15
- **T8.4.5** · Settings and account management · client · L (#701)
  - Depends on: T8.4.2, T8.3.5
- **T8.4.6** · Members, links and visibility warnings · client · L (#702)
  - Depends on: T8.4.1, T8.3.5
- **T8.4.7** · Object detail panel and step-by-step creation frame · client · L (#703)
  - Depends on: T8.4.6
- **T8.4.8** · Tags and the app-wide tag filter · client · M (#704)
  - Depends on: T8.4.1, T8.2.10
- **T8.4.9** · Search, command palette and keyboard shortcuts · client · L (#705)
  - Depends on: T8.4.7
- **T8.4.10** · Tag suggestions in the search box · client · S (#802)
  - Depends on: T8.4.8, T8.4.9

### E8.5 · Core screens (#668)
Task, routine, goal, tracker, Today, calendar and Work Session screens.
- **T8.5.1** · Task board · client · L (#706)
  - Depends on: T8.4.7, T8.4.8
- **T8.5.2** · Task creation and detail · client · L (#707)
  - Depends on: T8.5.1
- **T8.5.3** · Routines screen and detail · client · L (#708)
  - Depends on: T8.4.7, T8.4.8, T8.3.6
- **T8.5.4** · Creating and editing routines · client · L (#709)
  - Depends on: T8.5.3
- **T8.5.5** · Goals screen and detail · client · L (#710)
  - Depends on: T8.4.7, T8.4.8, T8.3.6
- **T8.5.6** · Goal creation, linking objects and pending access · client · L (#711)
  - Depends on: T8.5.5
- **T8.5.7** · Trackers · client · L (#712)
  - Depends on: T8.4.7, T8.4.8, T8.3.6
- **T8.5.8** · Calendar · client · L (#713)
  - Depends on: T8.5.2, T8.5.4, T8.5.6
- **T8.5.9** · Work Session · client · L (#714)
  - Depends on: T8.4.7
- **T8.5.10** · Shared Work Session · client · M (#715)
  - Depends on: T8.5.9
- **T8.5.11** · Today screen · client · L (#716)
  - Depends on: T8.5.2, T8.5.4, T8.5.6, T8.5.9

### E8.6 · Notebooks and the rich text editor (#669)
Our own editor: on the yrs document, without a WebView and compatible with the old client's documents.
- **T8.6.1** · Document model: yrs and the existing page schema · client · L (#717)
  - Depends on: T8.1.6
- **T8.6.2** · Text layout, cursor and selection · client · L (#718)
  - Depends on: T8.6.1, T8.3.3
- **T8.6.3** · Editing commands and undo · client · L (#719)
  - Depends on: T8.6.2
- **T8.6.4** · Collaborative editing, live cursors and disconnect behaviour · client · L (#720)
  - Depends on: T8.6.3, T8.2.4
- **T8.6.5** · Tables · client · L (#721)
  - Depends on: T8.6.3
- **T8.6.6** · Toolbar, "/" menu and clipboard · client · L (#722)
  - Depends on: T8.6.3
- **T8.6.7** · Embedded content and link cards · client · M (#723)
  - Depends on: T8.6.3
- **T8.6.8** · The editor on mobile · client · L (#724)
  - Depends on: T8.6.6
- **T8.6.9** · Notebook layout, sharing, moving and version history · client · L (#725)
  - Depends on: T8.6.4, T8.4.6
- **T8.6.10** · Process page · client · M (#726)
  - Depends on: T8.6.9, T8.5.7
- **T8.6.11** · Editor robustness and compatibility tests · client · M (#727)
  - Depends on: T8.6.4, T8.6.5, T8.6.7
- **T8.6.12** · Editor blocks for the screen reader · client · M (#790)
  - Depends on: T8.6.2

### E8.7 · Social, teams and extra modules (#670)
Moving the remaining screens.
- **T8.7.1** · Friends, nudges and reactions · client · M (#728)
  - Depends on: T8.4.6
- **T8.7.2** · Notification center and preferences · client · M (#729)
  - Depends on: T8.4.7
- **T8.7.3** · Teams, roles and the permission matrix · client · L (#730)
  - Depends on: T8.4.6, T8.4.8
- **T8.7.4** · Team board and activity · client · M (#731)
  - Depends on: T8.7.3, T8.5.5
- **T8.7.5** · Budget and subscription modules · client · M (#732)
  - Depends on: T8.5.7
- **T8.7.6** · Calorie, series, book/course and belongings modules · client · L (#733)
  - Depends on: T8.7.5
- **T8.7.7** · Goal templates · client · M (#734)
  - Depends on: T8.5.6
- **T8.7.8** · Archive, trash and saved views · client · M (#735)
  - Depends on: T8.4.8
- **T8.7.9** · Weekly summary and Wrapped · client · M (#736)
  - Depends on: T8.5.11
- **T8.7.10** · Team placement in the creation forms · client · M (#842)
  - Depends on: T8.7.3

### E8.8 · Platform integration and distribution (#671)
macOS, Windows and Android packages; keeping iOS ready to build and distribute without distributing it.
- **T8.8.1** · Desktop integration: window, tray, single instance and deep links · client · L (#737)
  - Depends on: T8.4.1
- **T8.8.2** · Desktop notifications and chime · client · M (#738)
  - Depends on: T8.8.1, T8.7.2
- **T8.8.3** · macOS and Windows packages · infra · M (#739)
  - Depends on: T8.8.1, T8.2.9
- **T8.8.4** · Desktop automatic updates and moving off Tauri · client, infra · L (#740)
  - Depends on: T8.8.3
- **T8.8.5** · Android package, signing and permissions · client, infra · M (#741)
  - Depends on: T8.4.2, T8.2.9
- **T8.8.6** · Mobile life cycle: safe area, back, background and sharing · client · M (#742)
  - Depends on: T8.4.1, T8.8.5
- **T8.8.7** · Android in-app updates · backend, client · M (#743)
  - Depends on: T8.8.5, T8.4.4
- **T8.8.8** · Android notification channels, session notification and home screen widget · client · L (#744)
  - Depends on: T8.8.6, T8.5.9
- **T8.8.9** · iOS: keeping it ready to build and distribute without distributing · client, infra · M (#745)
  - Depends on: T8.8.6, T8.6.8
- **T8.8.10** · Resource use check · client, infra · M (#746)
  - Depends on: T8.5.11, T8.6.9, T8.8.3, T8.8.5
- **T8.8.11** · iOS text fields: suggestions, autocorrect and the edit menu · client · S (#791)
  - Waits for rust-windowing/winit#4595 to be released

### E8.9 · The move and removing the old client (#672)
Feature parity, bringing users to the new app, removing the web and the TypeScript code.
- **T8.9.1** · Pages independent of the web for e-mail links and legal texts · backend · M (#747)
  - Depends on: T8.1.6
- **T8.9.2** · Feature parity round · client · L (#748)
  - Depends on: T8.5.8, T8.5.10, T8.5.11, T8.6.10, T8.6.11, T8.7.1, T8.7.4, T8.7.6, T8.7.7, T8.7.8, T8.7.9, T8.8.2, T8.8.8, T8.8.9, T8.4.3, T8.4.5, T8.4.9, T8.3.7, T8.3.8
- **T8.9.3** · First Slint beta packages · infra · S (#749)
  - Depends on: T8.9.2, T8.8.4, T8.8.7, T8.8.10, T8.9.1
- **T8.9.4** · Bringing installed old clients to the new app · backend, infra · M (#750)
  - Depends on: T8.9.3
- **T8.9.5** · Separating the deploy pipeline from the web and OTA · infra · M (#751)
  - Depends on: T8.9.1
- **T8.9.6** · Shutting down the web app · infra · S (#752)
  - Depends on: T8.9.4, T8.9.5
- **T8.9.7** · Removing the Expo, Tauri and TypeScript code · client, infra · L (#753)
  - Depends on: T8.9.6
- **T8.9.8** · Renewing the architecture and developer documents · docs · M (#754)
  - Depends on: T8.9.7

---

## Backlog (not assigned to a phase)
- One-way import from Notion (Notion → app)
- Creating objects from natural language
- File uploads with quotas (paid)
- Import from Todoist and Habitica
- Moving to SpiceDB (only if scale requires it; ADR-0004)
- AI features (a "Where was I?" summary etc.; when the cost is reasonable)
