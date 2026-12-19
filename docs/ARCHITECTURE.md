# Architecture Document

> Version: 2.0 · Date: 2026-12-12 (the client is moving to Rust + Slint, ADR-0032)
> Requirements: [PRD.md](PRD.md) · Reasons for decisions: [DECISIONS.md](DECISIONS.md)
> This is a living document. When an architecture decision changes, a new ADR is first added to DECISIONS.md, then this document is updated.
>
> **Reading note:** client sections distinguish two states. The **new client** is the target Slint architecture; it was settled in T8.1.6 (ADR-0032–0036). The **old client (until the move is finished)** is the Expo/Tauri code that is in the repository and in production today; it gets no new development and is removed in T8.9.7. Server sections apply to both.

---

## 1. Overview

```
┌────────────────────── New client: one Rust code base (Slint) ────────────────────────┐
│  macOS · Windows · Android · iOS (not distributed, kept ready to build)               │
│  interface (Slint) → features → core (session, state, HTTP, WS)  ·  editor (yrs)      │
│  no WebView and no browser engine                                                     │
└───────────────┬───────────────────────────────┬──────────────────────────────────────┘
                │ HTTPS (JSON REST)             │ WebSocket
                ▼                               ▼
┌────────────────────────── Server: Rust modular monolith ─────────────────────────────┐
│  axum HTTP API  │  /ws real-time channel  │  /collab/:page Yjs (yrs) sync            │
│  Modules: identity · access · items · tracking · recurrence · tasks · routines ·     │
│           goals · notebooks · sessions · social · teams · notifications · search     │
│  Background jobs (Postgres-based queue)                                              │
└───────────────┬──────────────────────────────────────────────────────────────────────┘
                ▼
         PostgreSQL 17 (single database; LISTEN/NOTIFY, full-text search, job queue)
```

**Until the move is finished** the old client also connects to the same server: Expo (React Native) + react-native-web; in the browser on the web, in a Tauri 2 shell on the desktop, as a native build on mobile. The last production version of the web app stays open until T8.9.6 and gets no new version. So the server contract and page documents must stay compatible with both clients.

## 2. Technology stack

### 2.1 Server and shared infrastructure

| Layer | Choice | Note |
|---|---|---|
| Server | Rust (stable), tokio, axum, tower | |
| Database access | sqlx | SQL checked at compile time. Migrations with sqlx-cli. |
| Database | PostgreSQL 17 | `pg_trgm`, `unaccent`, Turkish full-text search. |
| Collaborative editing | yrs, y-sync protocol | The document format is Yjs compatible; the old client connects with Yjs. |
| Recurrence rules | RFC 5545 RRULE (`rrule` crate) | |
| Authentication | Our own implementation | argon2id; opaque session token (stored hashed in the database); the `oauth2` crate for OAuth (Google, Apple). |
| Background jobs | Postgres table + `FOR UPDATE SKIP LOCKED` | No Redis (ADR-0009). |
| Observability | `tracing` + OpenTelemetry | Sentry for error tracking. |
| Test | `cargo test`, `proptest`, testcontainers | |
| CI | GitHub Actions | |
| Production | Docker Compose: single VDS + Caddy (TLS) + Postgres | ADR-0021 |

### 2.2 New client (ADR-0032)

| Layer | Choice | Status |
|---|---|---|
| Language | Rust (stable) | Decided |
| Interface | Slint (royalty-free licence, `AboutSlint` on the "About" screen) | Decided |
| Renderer | Skia; the software renderer as a fallback on the desktop | Decided (ADR-0033) |
| Editor | Our own editor, on a `yrs` document | Decided; shown to be feasible (ADR-0034) |
| Text layout (editor) | `parley`; line pieces are drawn with Slint `Text` | Decided (ADR-0034) |
| Drag and drop | Our own layer; decisions in pure functions | Decided (ADR-0036) |
| HTTP and WebSocket | Asynchronous Rust clients, TLS with `rustls` | Libraries chosen in T8.2.3 and T8.2.4 |
| Session token | Keychain, Credential Manager, Android Keystore | `security-framework`; `keyring-core` stores on Windows and Android (T8.2.6) |
| Translation and formats | Our own catalogue (`locales/*.json`), embedded in the program at build time | `client_core::i18n`; dates and times with `chrono` (T8.2.7) |
| Contract types | A Rust crate shared with the server | Decided; T8.2.2 |
| Mobile bridges | Kotlin and Swift/Objective-C where Slint falls short | Gaps and bridges in ADR-0035 |
| Packaging | macOS `.dmg`, Windows installer, signed APK, Xcode project | Tools chosen in T8.8.3–T8.8.9 |

Not used: WebView, Electron, Chromium, Tauri, a JavaScript runtime.

### 2.3 Old client (until the move is finished)

| Layer | Used |
|---|---|
| Language and interface | TypeScript (strict), Expo + Expo Router + react-native-web |
| Styling | NativeWind + `packages/ui` |
| State | TanStack Query (server data), Zustand (local UI state), FlashList |
| Editor | TipTap + Yjs; inside a WebView on mobile (10tap-editor) |
| Desktop | Tauri 2 |
| Type sharing | `packages/api-types` from the Rust DTOs with `ts-rs` |
| Test | Vitest (pure TS), jest-expo + React Native Testing Library |
| Monorepo | pnpm workspaces + Turborepo |

## 3. Repository layout

### 3.1 Today's layout

`apps/` and `packages/` are the old client; they are removed in T8.9.7.

```
/
├─ apps/
│  ├─ client/            # Expo app (iOS, Android, web)
│  │  ├─ app/            # Expo Router routes
│  │  └─ src/
│  │     ├─ features/    # feature folders: tasks/, routines/, goals/, notebooks/, sessions/...
│  │     ├─ connectivity/# connection layer (BP1–BP5)
│  │     └─ lib/
│  └─ desktop/           # Tauri 2 shell (src-tauri/)
├─ packages/
│  ├─ ui/                # design system (RN components, tokens, Tailwind preset)
│  ├─ api-types/         # types generated with ts-rs (never edited by hand)
│  ├─ api-client/        # typed HTTP + WS client, TanStack Query hooks
│  └─ config/            # shared eslint, prettier, tsconfig
├─ server/               # Cargo workspace
│  ├─ crates/
│  │  ├─ app/            # binary: config, router assembly, server start-up
│  │  ├─ contracts/      # request, response, error and /ws types shared by server and client (§3.3)
│  │  ├─ kernel/         # shared types: ids, errors, Clock, domain event bus, pagination
│  │  ├─ db/             # connection pool, migrations, test helpers
│  │  ├─ identity/       # users, authentication, sessions
│  │  ├─ access/         # relation tuples, access computation, PermissionService
│  │  ├─ items/          # object base, tags, links, saved views, activity, extra module registry
│  │  ├─ tracking/       # tracker engine: trackers, entries, ProgressProvider
│  │  ├─ recurrence/     # RRULE, occurrence generation, plan versions (pure library)
│  │  ├─ tasks/          # tasks, sub-items, personal kanban
│  │  ├─ routines/       # routines, completion modes, rotation, streak
│  │  ├─ goals/          # goals, progress calculation
│  │  ├─ finance/        # extra module package: budget and subscription tracking (M2, ADR-0025)
│  │  ├─ lifestyle/      # extra module package: series/films, books/courses, calories, belongings (M3, ADR-0025)
│  │  ├─ notebooks/      # notebooks, pages, collab server (yrs)
│  │  ├─ sessions/       # Work Session
│  │  ├─ today/          # the "Today" screen and calendar: assembled from the modules' services (H1–H6, C1)
│  │  ├─ social/         # friendship, blocking, sharing precondition (V1), nudges, emoji reactions
│  │  ├─ teams/          # teams, roles, permission matrix
│  │  ├─ templates/      # template gallery: reuse of object structures (T7.3.3, ADR-0026)
│  │  ├─ notifications/  # notification centre, push, e-mail, preferences
│  │  ├─ search/         # global search
│  │  ├─ realtime/       # WS hub, channel subscriptions, LISTEN/NOTIFY bridge
│  │  ├─ updates/        # mobile OTA updates (Expo Updates protocol, ADR-0023)
│  │  └─ jobs/           # job queue runner, scheduled jobs
│  └─ migrations/
├─ docs/                 # PRD, ARCHITECTURE, DECISIONS, ROADMAP
├─ .github/workflows/
├─ CLAUDE.md
└─ README.md
```

### 3.2 Layout of the new client

Crate list, package names and build commands: [client/README.md](../client/README.md).

```
/
├─ client/               # the client's own Cargo workspace
│  ├─ crates/
│  │  ├─ core/           # session, HTTP, /ws, connection state machine, state layer, language, preferences
│  │  ├─ editor/         # yrs document, editing commands, text layout, selection
│  │  ├─ ui/             # design system and all .slint files (feature screens included)
│  │  ├─ features/*      # one crate per feature: tasks, routines, goals, notebooks…
│  │  ├─ platform/       # secure store, notifications, tray, deep links, sharing, updates
│  │  ├─ testing/        # test tools; not shipped
│  │  └─ app/            # entry points: desktop, Android, iOS; shell and navigation
│  ├─ android/           # manifest; Kotlin bridges if needed
│  └─ ios/               # Info.plist; Xcode project in T8.8.9
└─ server/
```

- The client is a workspace separate from the server: its dependencies, build targets and lock file stay separate; the server image does not build interface dependencies.
- **`.slint` files are in one crate (`ui`).** In Slint 1.19.1 splitting the files across crates is experimental, and the shared `Theme` becomes a separate copy in each crate (tried in T8.2.1). The feature boundary is a folder (`ui/slint/features/<name>`) and a Rust module of the same name; the rules in §4 are guarded by the `workspace_layout` test.

### 3.3 The shared contract crate

- It lives in `server/crates/contracts`: a member of the server workspace, which the client depends on by path. No other server crate may enter the client (`workspace_layout` tests).
- It holds the request and response DTOs, error codes and `/ws` messages. It depends only on `serde` and value types (UUID, dates, decimals); `ts-rs` stays until the old client is gone; it cannot depend on `sqlx`, `axum` or Slint.
- Server modules use their DTOs from here; business rules, queries and permission checks do not go in.
- Every type is both written and read. The JSON on the wire is fixed by the examples in `contracts/tests/wire_format.rs`.
- The client ignores fields, messages and error codes it does not know (`Unknown` variant). Installed apps may lag behind the server, so fields change in **expand → migrate → contract** order; if compatibility cannot be kept, the lowest version is raised (§17).
- While the old client lives, `packages/api-types` keeps being generated from the same types.

## 4. Module boundaries (rules against spaghetti code)

1. **Every domain module is a crate.** It exposes only `pub` service interfaces, DTOs and event types.
2. **A module cannot reach another module's tables with SQL.** If data from another module is needed, that module's service interface is called or a domain event it publishes is subscribed to.
3. **Dependencies go one way:**
   ```
   kernel ← db ← access ← items ← tracking ← {tasks, routines, goals, notebooks, sessions}
                      ↑                           ↑
                   identity                     teams
   ```
   Cargo already prevents cyclic dependencies. Communication between higher layers is done with domain events.
4. **Pure logic and side effects are separate.** Access computation, occurrence generation, progress, streak and pace calculations are **pure functions**. They do not touch the database or the clock; `Clock` is injected from outside. So they are tested heavily with `proptest`.
5. **Domain events:** events such as `ItemCreated`, `LinkAdded`, `MemberAdded`, `EntryRecorded`, `SubtaskToggled`… are written to the `outbox` table in the same database transaction. A dispatcher passes them to subscribers and the WebSocket hub. So events are not lost.
6. **The same rule in the new client:**
   ```
   contracts ← core ← {editor, features/*} ← app
                 ui ← {editor, features/*} ← app
   ```
   - A feature crate cannot depend on another feature crate. A shared need moves down into `core` or `ui`; `app` sets up moving between features.
   - `core` does not depend on Slint and is tested without opening a window. `ui` does not reach the network or the session; it gets data ready-made.
   - Platform-specific code is behind interfaces in the `platform` crate; features do not use `cfg(target_os)`.
   - Business rules are not written in `.slint` files; `.slint` is only presentation and interaction state.
   - *Old client:* `features/x` cannot import the internal files of `features/y` (ESLint rule `secondbrain/feature-boundaries`).
7. Extra modules (§13) connect to the core only through the `ModuleManifest` and `ProgressProvider` interfaces.

## 5. Data model (core)

> All ids are UUIDv7, all timestamps `timestamptz` (UTC). Fields that need a "local day" are of type `date` and stored together with the related time zone.

### 5.1 Identity and social
- `users(id, email, display_name, avatar_url, timezone, locale, created_at, deletion_requested_at)`
- `auth_identities(user_id, provider[password|google|apple], provider_uid, password_hash)`
- `sessions(id, user_id, token_hash, device, created_at, last_seen_at, expires_at)`
- `friend_requests(id, from_user, to_email, to_user, silenced, status[pending|accepted|declined|cancelled], created_at, responded_at)`: a request is sent by e-mail; a request to an unknown address or from a sender who is blocked looks to the sender like a pending request and does not reach the other side (AK2).
- `friendships(user_a, user_b, created_at)`: one row in `user_a < user_b` order.
- `blocks(blocker, blocked, created_at)`

### 5.2 Teams
- `teams(id, name, color, logo_url, created_by, created_at)`
- `team_members(team_id, user_id, role[admin|manager|member|guest], status[invited|active], joined_at)`
- `team_role_permissions(team_id, role, permission, allowed)`: the permission matrix edited by the admin. Defaults are kept in code.

### 5.3 Objects
- `items(id, kind, owner_user_id NULL, owner_team_id NULL, title, description, status, team_visibility[all|assignees] NULL, created_by, created_at, updated_at, last_touched_at, archived_at, deleted_at)`
  - `kind` values: `task | routine | goal | tracker | notebook | page | module:<name>`
  - `CHECK`: exactly one of `owner_user_id` and `owner_team_id` must be set.
  - `last_touched_at`: "Forgotten" (H4) is calculated from this field. Editing, completing, joining by accepting an invitation, unarchiving and restoring from the trash count as touching. Reading does not count. A personal tag, a link and an unanswered invitation do not count either, because this field is on the shared row and must not reveal an action hidden from other members (E2, V9, G5).
- `item_tags(item_id, tag_id, tagged_by)` · `tags(id, owner_user_id NULL, owner_team_id NULL, name, color)`
  - App-wide tag filter (E5–E7, ADR-0027): `GET /tags/item-ids` returns the ids of objects the caller can see that carry one of the selected tags. The client applies this set to every screen's list; module endpoints do not know about tags.
- `item_links(id, source_item_id, target_item_id, created_by, created_at)`
  - Example directions: page → object, object → goal.
- `saved_views(id, user_id, name, filter jsonb, pinned, position)`
- `activity_events(id, actor_id, item_id NULL, team_id NULL, type, payload jsonb, created_at)`
- `invitations(id, kind[item_member|team_member], object_id, from_user, to_user, role, status, created_at)`
- `outbox(id, event_type, payload jsonb, created_at, dispatched_at)`

Every kind has its own detail table: `tasks`, `routines`, `goals`, `trackers`, `notebooks`, `pages`… These tables connect to `items` through `item_id`.

### 5.4 Tasks
- `tasks(item_id, start_date, due_date)`
- `subtasks(id, task_id, title, position, done_at, done_by)`
- `subtask_assignees(subtask_id, user_id)`
- `user_board_columns(id, user_id, name, position, is_inbox)`: every user has one inbox column (`is_inbox`) (G6).
- `user_task_placements(user_id, task_id, column_id, position)`: `position` is kept with fractional indexing. The key is base-62 text compared in byte order (`COLLATE "C"`) that does not end in `0`; unlike a float, its precision does not run out. If it exceeds 64 characters the column is renumbered. Placement is personal: moving does not change the task's `last_touched_at`.

### 5.5 Tracker engine
- `trackers(item_id, unit, target_value, period[day|week|month|total|range], range_start NULL, range_end NULL, aggregation[sum|count|last|max], direction[increase|limit], owner_kind[standalone|routine|module])`
  - `range_start` and `range_end` are set only when `period = range`.
  - `item_id` references `items` with `ON DELETE CASCADE`: the tracker and entries of a permanently deleted object are deleted too, without the `tracking` crate reaching the `items` table with SQL.
  - Values are stored as `numeric` and carried in Rust with `rust_decimal`; there are no rounding errors for money and calories.
- `tracker_entries(id, tracker_item_id, user_id, value numeric, occurred_at, local_date, note_block_id NULL, created_at, deleted_at)`
  - `note_block_id`: links the entry's note to the line on the process page (T3).

### 5.6 Routines
- `routines(item_id, timezone, completion_mode[pool|individual], rotation[every_occurrence|weekly, NULL = fixed assignees], start_date, end_date, reminder_times time[])`
  - `completion_mode` and `rotation` come with the shared routine tasks (R5, R6). Rotation cannot be used with the "everyone" mode: each occurrence falls to one person.
- `routine_schedules(id, routine_id, rrule text, daily_target int default 1, valid_from date, valid_to date NULL)`: plan versions (R11). The daily target is stored with the version; when the target changes, the ratio and heat map of past days do not change.
- `routine_rotation(routine_id, user_id, position)` · `routine_rotation_overrides(routine_id, occurrence_date, user_id, turn_order)`: swaps. The people in the rotation are the routine's current members (assignees, otherwise the owner); a member not in the order is added at the end. A swap stores the order it was made in and counts only while that order holds: when someone joins or leaves, all turns shift, so old swaps drop.
- Completions are kept in `tracker_entries`. A routine has a tracker (`owner_kind = routine`). An occurrence is matched by `local_date`.

### 5.7 Goals
- `goals(item_id, start_date, end_date, completed_at NULL)`: `completed_at` is the "completed" state set by hand (D11); it does not enter the progress calculation.
- `goal_links(goal_id, item_id, weight numeric default 1)`: retired. It used to hold the link's manual weight; since D3 moved to equal weights (T7.7.20) it is neither read nor written, and it is removed in T7.7.46. The link itself is in `item_links` (B1); `goals` reads it through `ItemsService`, so invisible links (V9) are invisible in the goal too.

### 5.8 Notebooks
- `notebooks(item_id, is_default)`: the owner comes from `items` (a person or a team).
- `pages(item_id, notebook_id, title, process_of_item_id NULL)`: if `process_of_item_id` is set, this page is that object's process page.
- `page_updates(id, page_id, update bytea, created_at)`: Yjs updates, append-only.
- `page_snapshots(page_id, version, state bytea, plain_text, created_at)`: compaction and version history. `plain_text` is used for search.

### 5.9 Work Session
- `work_sessions(id, created_by, status[open|closed], is_shared, timer_state[running|paused|stopped], timer_mode, timer_started_at, timer_accumulated_ms, timer_planned_ms, pomodoro_config jsonb, created_at, closed_at)`
- `work_session_participants(session_id, user_id, joined_at, left_at)`
- `work_session_segments(id, session_id, user_id, mode[pomodoro|stopwatch|break], item_id NULL, started_at, ended_at, active_ms)`

### 5.10 Social and notifications
- `nudges(from_user, to_user, local_date)`: the `UNIQUE(from_user, to_user, local_date)` constraint enforces AK3.
- `reactions(id, user_id, target_kind, target_id, emoji, created_at)`
- `notifications(id, user_id, type, payload jsonb, read_at, created_at)` · `notification_prefs(user_id, type, channels)`
- `push_tokens(user_id, platform, token, created_at)`

### 5.11 Permissions
- `access_relations(...)`: described in §6.
- `item_access(...)`: described in §6.

## 6. Permission model

### 6.1 Relations (single source of truth)
All relations that affect access are kept in one table, Zanzibar style:

```
access_relations(object_type, object_id, relation, subject_type, subject_id, via_goal, created_at)

item:T1      owner      user:ali
item:T1      assignee   user:ayse
item:T1      watcher    user:can
item:T1      owned_by   team:X
team:X       manager    user:mehmet
item:P3      in_notebook item:N1        (page → notebook)
item:N1      editor     user:ayse       (notebook membership)
item:P3      linked_to  item:T1         (page → object link)
item:T1      goal_shared item:G1        (linked to a goal with K1/K3; a marker, grants nothing)
item:T1      watcher    user:ayse  via_goal=G1   (membership through a goal, D9)
```

- **Source of membership (ADR-0029, D9):** if `via_goal` is empty the membership is direct; if set, it came through that goal. Uniqueness includes `via_goal` (NULLS NOT DISTINCT), so the same person can hold the same role from both sources. `grant`/`revoke` touch only direct rows. On an object with the `goal_shared` marker, the watchers through the goal are synced to the goal's owner, assignees and watchers (except the object's owner) on every membership change.
- **Pending access (D10):** if a person who joins a goal later cannot see an object linked with K2 and owned by someone else, the `goals` module writes a request to `goal_access_requests` (from the invitation-accepted event, through the outbox) and the object's owner is notified. If the owner accepts, the person becomes a direct watcher of the object; if they decline, whoever added the person to the goal is notified. The `pending_access` field in the goal response lists only objects the caller can see (V9).
- **Condition for linking to a goal (D8):** the pure function `goal_link_rule` gives K1, K2, K3 and the reasons for refusal; `PermissionService::goal_link` loads the parties. Team goals and objects are linked with the earlier rules (V4).

- Domain modules write to this table **only through the `access` crate's API**: `grant`, `revoke`, `link`, `unlink`.
- Invitations (`invitations`) create no relation until accepted.

### 6.2 Derived access cache
```
item_access(item_id, user_id, perms bitmask, reasons jsonb)
perms: VIEW | EDIT | SHARE(add member) | LINK(link page) | MANAGE(settings, member management) | DELETE
```
- Listing, filtering and search queries use `JOIN item_access ON user_id = $me`. So they are fast and the same rule applies everywhere.
- The `reasons` field holds the answer to "Why am I seeing this?" (V11).

### 6.3 Rules (pure function: `compute_access(graph, item) -> Map<User, Perms>`)
| Source | Permission given |
|---|---|
| Personal owner | VIEW, EDIT, MANAGE, DELETE |
| Team object: the owning team | By the role matrix. If `team_visibility = assignees`, VIEW is given only to the creator, assignees, watchers and managers and above (V12). |
| Assignee / watcher | VIEW + EDIT / VIEW |
| Notebook member (editor / viewer) | VIEW + EDIT / VIEW on the notebook's pages |
| Page `linked_to` object | Everyone who can VIEW that object gets **VIEW + EDIT** on the page. MANAGE and DELETE are never given (V3). |

- **Precondition for linking** (V4): the linker must have MANAGE on the page and VIEW on the target object.
- **Adding members** (V5): requires MANAGE.
- **Hidden link** (V9): when an object's links are listed, the other end of every link is filtered through `item_access`. Ends the user cannot see are removed completely from the query result; not even their count is returned.

### 6.4 Recomputation
1. When a relation changes, the set of affected objects is computed:
   - the changed object itself,
   - pages linked to that object with `linked_to`,
   - if the object is a notebook, all pages in the notebook,
   - if the change is in a team role, all objects of the team.
2. Small sets (up to about 500 objects) are recomputed **in the same transaction**.
3. For large sets (e.g. a team role change) the restricting direction is updated at once first (removing access is always synchronous), then the expansion is completed as a job queue task.
4. For users whose access drops, an `AccessRevoked` event is published. The realtime and collab layers cut open connections with this event (V10).
5. `items` subscribes to the same event: if the person whose access dropped is the owner of a linked page and still cannot see the target, it removes the link (V13). Being event-based, it runs with a short delay and is safe on redelivery.

### 6.5 Preview (V7)
The `POST /access/preview` endpoint returns the list of users who **will gain access as a result** of an action (link, link to goal, add member). When linking to a goal, a link refused by D8 returns 422 with the reason as the code of the `item_id` field. This calculation is a "what if" call of the same pure function. The client shows the confirmation dialog with this list.

### 6.6 Future: moving to Zanzibar
All permission checks go through the `PermissionService` interface: `check`, `list_accessible`, `explain`, `preview`. Since the `access_relations` table is already in tuple format, moving to SpiceDB means copying the tuples and replacing the implementation behind this interface (see ADR-0004).

## 7. Tracker engine and progress calculations

### 7.1 ProgressProvider
Every object kind that contributes to progress implements this interface:
```rust
trait ProgressProvider {
    /// For the [range]: total expected, done, expected by today
    fn progress(&self, item: ItemId, range: DateRange, today: LocalDate) -> Progress;
}
struct Progress { done: f64, total: f64, expected_to_date: f64 }
```

### 7.2 Calculation by kind
- **Task:** `total = number of sub-items`, `done = completed sub-items`. `expected_to_date` is calculated linearly between the task's start and end dates. If the task has no dates, the goal's range is used.
- **Routine:** range = goal range ∩ routine range (D5).
  - `total = Σ (each planned occurrence in the range) × daily target × (number of assignees in individual mode)`
  - `done = Σ min(done in that occurrence, that occurrence's target)`. Going over the target on one day does not cover the shortfall of another. Partial days count (R4).
  - `expected_to_date` is the total target of the planned occurrences up to today.
- **Tracker (increase):** `done = min(aggregated value, target)`, `total = target`. `expected_to_date` is linear.
- **Tracker (stay below a limit):** adherence ratio = periods within the limit / periods passed. A period not yet finished counts as adherent if the limit was not exceeded.

- **Periods in trackers:** daily, weekly and monthly trackers are measured period by period within the range: `total = target × number of periods`, `done = Σ min(period value, target)`. As with routines, the surplus of one period does not cover the shortfall of another. A period cut by the range keeps its full target. For a limit tracker `done` is the number of adherent periods, `total` and `expected_to_date` the number of periods begun.
- **Success in trackers:** an increasing tracker succeeds when it reaches the target in all periods. A limit tracker succeeds only when the range has ended and no period exceeded the limit.

### 7.3 Goal
```
r_i = clamp(done_i / total_i, 0, 1)            # the object's actual ratio
e_i = clamp(expected_to_date_i / total_i, 0, 1) # the object's expected ratio
R   = Σ r_i / n                                # Actual (D4); equal weight (D3, 2026-12-06)
E   = Σ e_i / n
Pace = E > 0 ? R / E : 1                        # 1.0 = on plan
```
- `n` is the number of objects counted. There are no manual weights (D3).
- Objects with `total_i = 0` are not counted and are shown in the interface with a "not started yet" label.
- Next to the result, a breakdown of every object's contribution is returned (D6).

### 7.4 Streak (R9)
The routine's planned occurrences are scanned from the end backwards. Every **fully** completed occurrence increases the streak by 1; the scan stops at the first incomplete one. Today's occurrence is skipped if not completed yet; it does not break the streak. By mode:
- In `pool` mode: an occurrence counts as complete if the shared counter reached the target.
- In `individual` mode: an occurrence counts as complete if all assignees reached their own targets. The streak is shared (R10).

### 7.5 Checking off in the past (R7)
For an entry this condition is required: `local_date ≥ today(routine time zone) − 3 days` and `local_date ≤ today`. The check is done on the server.

## 8. Recurrence engine (`recurrence` crate)
- A pure library. Input: plan versions (`rrule`, `valid_from`, `valid_to`), time zone and date range. Output: a list of occurrence dates.
- Occurrences are **not stored** in the database; they are computed when needed. Only completions (entries) are stored.
- Days missing in some months, such as "the 31st", are skipped as the RFC says. `BYMONTHDAY=-1` is used for "the last day of the month".
- Rotation: the occurrence's assignee = `rotation[(occurrence index) mod n]`. Swap records (`overrides`) are applied before this calculation.

## 9. Notebooks: real-time editing
- The client opens a WebSocket to `/collab/:page_id`. While connecting, the session is authenticated and VIEW on the page is checked. Without EDIT the connection opens read-only.
- The server speaks the y-sync protocol with yrs. Every incoming update is first written to `page_updates`, then passed to the other connected clients.
- Compaction: every 200 updates or every 10 minutes, a job queue task merges the updates into a `page_snapshots` record. `plain_text` for search is extracted at the same time.
- The version history is made of snapshots. Returning to an old version means applying that version's content **as a new update**; history is not deleted.
- **Adding a line to the process page from the server (T3):** when an entry is made with a note, the `notebooks` module adds a dated paragraph to the page on the server with yrs. The paragraph's block id is written to the entry's `note_block_id` field.
- **If access drops:** when the `AccessRevoked` event arrives, the related collab connection is closed (V10).
- **The editor schema is versioned.** Conversion (migration) functions are written for schema changes.

### 9.1 The new client's editor
No ready-made rich text editor is used (ADR-0032). The layers are separate:
| Layer | Responsibility |
|---|---|
| Document | A typed view of the `yrs` document. It reads and writes today's page schema; **it keeps nodes and attributes it does not know** and never deletes them. |
| Commands | Typing, deleting, splitting, formats, lists, undo. Tested without an interface. Undo covers only the person's own changes. |
| Layout | Measuring blocks, cursor and selection coordinates. Measuring with `parley`, drawing with Slint `Text` (ADR-0034). |
| Input | Keyboard, IME, touch, clipboard. A hidden `TextInput` shows the keyboard the focused block; the selection handles and the menu are ours (ADR-0035). |
| Connection | y-sync over `/collab` and live cursors (awareness). The page can be changed only while it is in step with the server and the person has EDIT; while the socket is down it is read-only, and what was typed before the drop goes out with the next sync (`BP4`). A lost access closes the page (`V10`). |

- Throughout the move the same page must be editable at the same time with the old web editor; the compatibility tests are in T8.6.11.
- Tables (T8.6.5): the blocks in a table's cells are ordinary text blocks that carry their cell (`client_editor::blocks::Cell`); the sheet places a table row as one band whose cells share the page width equally, so a table never runs past the page, and text in a cell wraps, a long word anywhere. Tab selects the next cell's text (a row is added after the last cell), up and down keep the column, and no command joins blocks of different cells. A table is not made inside a table; one written by another editor is shown as a block that is not text. Embedded content (T8.6.7) gets separate blocks. Players are not played inside the app; a card showing the cover, title and source opens in the browser or its own app when tapped (`Y4`).
- Players and link cards (T8.6.7): an `embed` or `linkPreview` node is a card block (`client_editor::cards`): picture on the left, title, a link's description and the source; a press opens the link (http/https only) in the browser or the provider's app, and nothing plays inside the app. Nodes are only read, so every attribute the web editor wrote stays. A player node holds only its addresses: its title and cover are asked of `GET /embeds/preview`, which reads the provider's oEmbed address with the same SSRF-guarded fetch and leaves them out when the provider does not answer; they are kept in memory while the app runs, not written into the page. Pictures (`client_core::pictures`) are fetched only from https, redirects only to https, at most 2 MiB, at most 4096 px a side, and made at most 480 px wide before they are shown. The link field with nothing selected inserts the link's card where the web editor would.
- Phones (T8.6.8, ADR-0035): the keyboard, its suggestions and autocorrect write into a hidden `TextInput` that holds the focused block's plain text. Its text, the part still being composed and the cursor are read together (`client_editor::field::Mirror`) and the difference becomes one change of the page, with offsets relative to the cursor so others' changes in the block do not shift them; keys go to the page first (Enter, Backspace at a block's edge, a selection across blocks) and letters to the field. A tap places the caret, a long press selects the word and opens Cut/Copy/Paste/Select all, two drawn handles move the selection's ends while a loupe shows the line 1.4 times larger, and the toolbar sits on the keyboard (`PageBody`) with a button that hides it. The clipboard is Slint's own, through a second hidden field: plain text only, so a copy from the page loses its formats on phones. `PageEditor.touch` is set by the platform and can be switched on in tests.
- Toolbar, "/" menu and clipboard (T8.6.6): the toolbar (`editor/toolbar.slint`) shows `client_editor::format` (the formats and block types at the caret) as selected and sends its actions by name; its buttons never take the keyboard from the page. The "/" menu opens only on the person's own typing at a line's start or after a space, never in code, narrows by either language's title without minding Turkish letters, and offers no table in a table. Copying writes plain text and the web editor's HTML; pasting reads HTML first, then Markdown (`pulldown-cmark`, when the text looks like Markdown), then plain lines (Shift takes only the text). Pasted HTML goes through a hand-written reader that keeps only the schema's blocks and formats and drops scripts, styles, pictures, frames and every attribute but a link's address. Only `http` and `https` links are written into a page or opened (`clip::safe_link`, `client_platform::open_link`); Mod and a press opens one. The system clipboard is `arboard` on macOS and Windows behind `client_platform::clipboard`; the mobile clipboard comes with touch editing (T8.6.8).

### 9.2 The old client's editor (until the move is finished)
On the web TipTap and `y-websocket`; on mobile 10tap inside a WebView, with the socket relayed (ADR-0019).

## 10. Real-time channel and connection policy

### 10.1 The `/ws` channel
- Every client has one WS connection. When it connects, the server sends its clock and the client calculates the difference to its own (for Work Session).
- The server pushes events such as `item.changed {id, kind}`, `board.changed` (only to the board's owner: a column or a card moved on another device), `notification.new`, `session.timer` to the client. The client invalidates the related queries with these events and refreshes the data. **Data is not carried over WS; WS only says "this changed"** (the Work Session timer state is the exception).
- When several server instances run, events spread between them through Postgres `LISTEN/NOTIFY`.

### 10.2 Connection layer (client)
The rules are the same in both clients; `src/connectivity` in the old client, `core` in the new one (T8.2.4). A dropped connection is detected from three sources: operating system events, the WS liveness signal (25-second ping, 10-second timeout) and failed HTTP requests. State machine:

```
BOOTING ──(no connection)──▶ OFFLINE_BLOCKED (cold start screen, "Try again")
BOOTING ──(ok)──▶ ONLINE ──(drop)──▶ RECONNECTING (full-screen lock layer; retries at growing intervals)
RECONNECTING ──(ok)──▶ ONLINE (+ all queries are invalidated and refreshed)
```

- **Writes (mutations):** every mutation carries an `idempotency_key` generated on the client, so the same operation is not saved twice. If it fails, an error is shown and the form content is kept. **There is no automatic offline queue.**
- **In the new client** (`client_core::connection`) a pure state machine makes the decisions and a single background task carries them out. While signed in, there is no traffic and no timer except a ping every 25 seconds; while signed out, nothing runs.
  - Operating system notices come from `client_platform::system` (T8.2.15): network changes on all four platforms, waking from sleep on the desktop, returning to the foreground on mobile. Android needs the `ACCESS_NETWORK_STATE` permission.
  - On returning to the foreground or from sleep, when the network changes and when a request goes unanswered, the connection is checked at once; if the answer does not come within 10 seconds it counts as dropped.
  - If HTTP works but the socket cannot be opened (an intercepting proxy), the app runs without live updates; the socket is retried at growing intervals and the data is refreshed once it opens.
  - The open object's channel is watched. If access is removed while connected or disconnected, `AccessLost` is reported and the screen closes (`V10`).
- **Page document:** updates left in the local document at the moment of the drop are sent automatically with y-sync after reconnecting (BP4). The editor is read-only while the lock layer is open.

### 10.3 State layer (new client, T8.2.5)
- Server data is kept in `core`, by query key. The state of every record is known: loading, ready, refreshing, failed. Screens do not keep data separately.
- A `/ws` event invalidates the related keys; only queries used on screen are requested again at once. After reconnecting, all count as invalid.
- Data is **in memory only**; it is not written to disk (ADR-0003). The only things kept on the device are the session token (secure store) and device preferences (theme, tag filter, window position).
- Network and calculation work runs on background threads. The UI thread does not wait; results reach it through Slint's event loop.
- Lists reach the interface **as differences** (add, remove, change a row). So the scroll position and focus are kept and the screen is not redrawn from scratch.
- Only one request goes out for the same query at a time; events arriving while it runs, however many, cause one more request. After reconnecting, old requests on the way are dropped without waiting.
- An optimistic edit sits in a layer separate from the server's response and is applied again to every new response. On error only that edit goes away; on success it stays until the response containing the change arrives.
- Read requests are retried automatically at most twice on a temporary error. A 403 or 404 response and `AccessLost` delete the content at hand (`V10`).
- Data nobody uses is deleted after 1 minute; everything is deleted at once when the session changes.
- No work is done while idle: there are no constantly running timers or animations; a window that is not visible does not refresh data.
- Mutations are not repeated automatically. If the user repeats a failed send with the same content, the same idempotency key is used. If the content changes or the server definitively refused the operation (e.g. 403, 422), the next send is a new operation and gets a new key; otherwise the server would give the same response for 24 hours even after the reason for refusal is gone.
- A response is awaited for at most 30 s; when the time is up the operation ends with an error (`BP3`). If the server refuses the token, `core` closes the session in one place; the shell listens for this and opens the sign-in screen.
- The connection uses TLS (`rustls`). Desktop and iOS trust the certificates the operating system trusts; on Android that would need a Java bridge, so the root certificates are inside the app.

## 11. Work Session sync
- The timer state is kept on the server, which is the single authority on it: `state`, `started_at`, `accumulated_ms`, `planned_ms`.
- The client calculates the remaining time itself: `planned − (accumulated + (now_server − started_at))`. No message is sent every second.
- Pause, resume, stop and change-slice commands are sent over HTTP. The server updates the state and publishes the `session.timer` event to all participants.
- The end of a pomodoro is handled both on the client (local notification) and on the server (scheduled job + push notification).

## 12. Search
- A `tsvector` is built from the title and description fields in `items` and from `page_snapshots.plain_text`. The Turkish configuration and the `unaccent` extension are used. `pg_trgm` is added for typo tolerance.
- Every search query is filtered with `item_access` (AR2).
- Every module searches its own table and implements the `kernel::search::SearchSource` interface: `items` titles, descriptions and the caller's own tags (E2); `notebooks` page content. The `search` crate merges the results per object, ranks them and loads the objects through `ItemsService` (ADR-0007). Documents and queries combine two readings: Turkish stem + unaccenting, and the stem of the unaccented text (T2.7.5).
- If scale requires it, moving to Meilisearch is possible: the sources are behind this interface.

## 13. Extra module system
```rust
struct ModuleManifest {
    key: &'static str,            // "subscriptions", "budget", "calories"...
    item_kinds: &'static [&'static str],
    migrations: &'static [Migration],
    routes: fn() -> Router,
    progress: Option<Box<dyn ProgressProvider>>,
    default_tracker_templates: &'static [TrackerTemplate],
}
```
- Modules are turned on and off per user or team: `enabled_modules(owner, module_key)` (T6.1.1).
  - The registry (`ModuleRegistry`) and the table are in the `items` crate, because module objects are objects: their kinds are `module:<key>` or `module:<key>-<name>`.
  - A module is off unless it is registered and its owner turns it on.
  - Nobody can reach an object of a module that is off for its owner (the team, for a team object): `ItemAttrs::switched_off` closes the object to everyone in the access calculation. So lists, search, activity and single reads are hidden in one place. Turning it on or off recomputes the owner's objects of that module in the same transaction; turning it on again restores everything.
  - No new object can be created in a module that is off (422).
  - The module's own routes are mounted behind `items::modules::gate`: if the module is not on for the caller or one of their teams, 404 is returned.
  - In a team only the admin turns modules on and off (like the role matrix).
- On the server, extra modules live in one crate per package (ADR-0025): `finance` = budget + subscriptions. The module crate provides its manifest (`finance::BUDGET`) and routes; `app` adds the manifest to `ModuleRegistry` and mounts the routes behind `items::modules::gate`. Modules are specialised forms of the tracker engine (T4): a budget category is a tracker of kind `module:budget`, in TL, monthly, summing, in the "stay below a limit" direction.
- A subscription (T6.2.2) is an object of kind `module:budget-subscription`, and for its renewal plan, the only part that does not fit the tracker engine, `finance` opens its own tables: `subscriptions` (fee, monthly/yearly, first renewal, reminder day, category) and `subscription_renewals` (a record of the reminder and the fee entry for each renewal day, each at most once). Renewal days are calculated with pure functions (`finance::subscriptions::renewal`, including the end-of-month shift). The scheduled `finance.sweep_subscriptions` job (every 15 minutes) writes the fee that is due, in the creator's time zone, to the category as an entry through the `tracking` service; the lock on the renewal row and the entry are in the same transaction. If the server was down, it writes back at most 2 days. The reminder goes to `notifications` at local 09:00, `remind_days` days before the renewal, with the `finance.subscription_renewal_due` event (`subscription_reminder` type). If the module is off, the object is archived or in the trash, or the category is deleted, neither a fee is written nor a reminder sent.
- `lifestyle` (M3) gathers the later modules; each has its own key, is turned on and off separately and has no table of its own. Series/films (T6.3.1, key `series`): a series is a tracker of kind `module:series`, a film of kind `module:series-film`; unit episode (`episode`) or `film`, period "all", aggregation "highest", target the number of episodes (1 for a film). Every entry is the last episode the person watched; going back does not lower progress. In a series shared with a friend everyone's progress is shown side by side through `TrackerSummary::people` (AK5). Books/courses (T6.3.2, key `books`): a book is a tracker of kind `module:books` (unit page), a course of kind `module:books-course` (unit lesson), with the same structure. Series and books use the shared part through `lifestyle::progress::ProgressItems`; the unit is written in the creator's language. In the old client both screens are drawn with the shared `ProgressScreen` under `src/lib/modules/progress`. Calories (T6.3.3, key `calories`): a tracker of kind `module:calories`, in kcal, daily, summing, in the "stay below a limit" direction; the daily form of a budget category. Meals are entered as tracker entries; the meal's name is the entry's note. Belongings (T6.3.4, key `belongings`): not a tracker but a plain `module:belongings` object; its title is the item itself and its description is where it is. So search and object screens show the place too; moving it means changing the description with `PATCH /items/{id}`. No photos (PRD §17).
- On the client, modules register their screen, home widget and object card with the shell through a registry. In the old client they are in `features/modules/<name>`; in the new one every module is a feature crate (T8.7.5).
- Subscription tracking = recurrence rule (`recurrence`) + reminder + automatic entry in budget tracking. Budget tracking = a tracker in the "stay below a limit" direction.

## 14. Notifications and background jobs
- The `jobs(id, kind, payload, run_at, attempts, locked_until, last_error)` table is consumed by workers using `FOR UPDATE SKIP LOCKED`.
- Scheduled jobs:
  - routine reminders (in the user's time zone),
  - the forgotten-items scan (daily),
  - the weekly summary,
  - page compaction,
  - account deletion (after 30 days),
  - end of a pomodoro.
- Notification channels (new client): on the desktop, a system notification produced from a `/ws` event while the app is open (T8.8.2). Local notifications on Android (T8.8.8); push to a closed app is with FCM, is in #166 and is left to the end. No iOS push (needs a paid Apple account).
- *Old client:* the Tauri notification plugin on the desktop, Web Push on the web.
- For e-mail the transactional e-mail provider **Resend** is used (ADR-0022, `kernel::email::ResendEmailSender`).

## 15. Authentication and security
- Passwords are hashed with argon2id. There is e-mail verification and password reset.
- The session token is a 256-bit random value; its SHA-256 hash is stored in the database.
  - Apps (the whole new client, the old mobile and desktop apps): `Authorization: Bearer`. HTTP, `/ws` and `/collab` are authenticated with the same header. The token is kept in the operating system's secure store: macOS and iOS Keychain, Windows Credential Manager, Android Keystore (T8.2.6). It is never written in plain text to a file, logs or a URL; if the secure store does not work it is not kept. On Windows the old desktop app's session is taken over. On macOS the entry is bound to the signature, so it cannot be taken over, and without a fixed Apple identity a new sign-in is needed after every update.
  - Old web client (until T8.9.6): an `HttpOnly`, `Secure`, `SameSite=Lax` cookie. Because a cookie is used, a CSRF token is needed.
- **Sign in with Google and Apple (new client, T8.4.3):** opens in the system browser (OAuth + PKCE) and comes back to the app through a secure return address; no WebView is opened in the app. The return method per platform is chosen in T8.4.3. Sign in with Apple is not offered on Android.
- On sign-out or when the session becomes invalid, the data in memory and the token are deleted.
- Rate limits: on the sign-in, friend request, nudge and invitation endpoints (`tower-governor`).
- All permission checks go through `PermissionService`. For every endpoint both an authorised and an unauthorised scenario are tested.
- Personal data is not written to logs. The new client's log stays on the device only; its fields are limited by an allow list (T8.2.10).

## 16. Test strategy
| Level | What is tested | Tool |
|---|---|---|
| Pure logic | access computation, occurrence generation, progress, pace, streak, the limit on checking off in the past | `cargo test` + `proptest` |
| Integration | API endpoints + real Postgres; especially rules V1–V12 | testcontainers |
| Client core (new) | state layer, session, connection state machine, formats; with a fake server and clock | `cargo test` + `proptest` |
| Editor (new) | random commands, concurrent editing, keeping unknown nodes, the old client's documents | `cargo test` + `proptest` |
| Interface (new) | component interaction, accessibility labels, screenshot comparison | `i-slint-backend-testing` and Skia, headless (`client-testing`) |
| End to end (new) | sign-in and the live channel with a real server and an empty database | `client/scripts/end-to-end.sh` |
| Platform (new) | building and starting; platform behaviour such as keyboard, notifications, updates | CI builds + simulator/emulator, a real device when needed |
| Old client | existing tests; no new investment in tests | Vitest, jest-expo + React Native Testing Library |

Coverage expectation: branch coverage ≥ 90% in the `access`, `tracking`, `recurrence` and `goals` crates.

## 17. Environments and distribution
- **local:** Postgres with `docker compose up`, the server with `cargo run`. The new client is a desktop app run directly on the machine; its commands are in `client/README.md`. The old web client can be opened with `pnpm dev` if needed.
- **production (ADR-0021):** a single environment, a single VDS in Turkey (`routune.dev`). A shared edge Caddy (`infra/edge`) provides TLS and routes the sites. The application is the Compose under `infra/production`: `server`, `web` (the old static client, until T8.9.6), `postgres`. Every merge to `main` that changes the server, `infra/` or the old web is deployed automatically: GitHub Actions copies the small files and the server builds the images itself (ADR-0037). A daily `pg_dump` and the WAL archive go to S3-compatible storage (T0.7.3).
- **CI (GitHub Actions):**
  - Server: `fmt`, `clippy -D warnings`, `test`.
  - Until the old client is removed: `lint`, `typecheck`, `test` and a check that `api-types` is current.
  - New client: the same Rust checks and builds for the four platforms (T8.2.9).
- **Releases of the new client:**
  - macOS: universal `.dmg`; Windows: installer (T8.8.3). No Apple or Windows code signature (ADR-0026).
  - Android: APK signed with the existing package name and key (T8.8.5).
  - iOS: built in CI, not published (T8.8.9).
  - There is no Linux package.
- **Updates:**
  - The interface is compiled code, so there is no OTA; every change needs a new package.
  - The desktop updates itself. The package's signature is verified with the existing key; a package that fails verification is not installed. Installed Tauri apps are moved to the new app through the same channel (T8.8.4); the method is tried in that task.
  - Android finds the new APK, downloads it and opens the system's installation screen (T8.8.7).
  - If compatibility breaks, `MIN_VERSION_*` on the server is raised; the old app stays on a "New version required" screen.
- **Distribution of the old client (until the move is finished):** the web is rebuilt from the same code on every deploy; the Tauri and Expo pipelines (`desktop-v*`, `mobile-v*`, OTA) remain but no new version is released.

## 18. Known risks
| Risk | Impact | Mitigation |
|---|---|---|
| Our own rich text editor (cursor, selection, IME, tables) | Schedule, data | The riskiest piece. Spike T8.1.3; if it fails, the move stops and the options go to the owner. |
| Slint's mobile text input and screen reader support | User experience | Spike T8.1.4; platform bridges for the gaps. |
| Drag and drop and long lists in Slint | User experience | Spike T8.1.5. |
| Two clients editing the same page | Data | Unknown nodes are kept; mixed-use tests (T8.6.11). |
| Automatic move from Tauri to the new app | Distribution | Tried on a separate update address that does not affect live users (T8.8.4). |
| Losing OTA | Speed of fixes | Automatic on the desktop, in-app updates on Android; the lowest version check. |
| Evolution of the Yjs document schema | Data | Schema versioning and conversion tests. |
| Collaborative editing rooms live in a single process (T2.5.2) | Scale | Fine with a single server. If we move to several servers, room state and access-cut events (V10) must spread between servers (e.g. Postgres LISTEN/NOTIFY). |
| Recomputing access at large scale in teams | Performance | Asynchronous expansion (§6.4); moving to Zanzibar if scale requires it. |
| Missing ready-made packages in Rust (authentication, job queue) | Development speed | Our own narrowly scoped implementations. An external authentication service if needed. |
| Mandatory in-app purchase on mobile | Revenue | RevenueCat will be considered in the monetization phase. |
