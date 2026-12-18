# server/

Cargo workspace for the Rust modular monolith (ARCHITECTURE §3–§4, ADR-0007). This folder is not part of the pnpm workspace.

## Layout
- `crates/app` — binary (server start-up, router assembly)
- `crates/<module>` — each domain module is its own crate: `contracts`, `kernel`, `db`, `identity`, `access`, `items`, `tracking`, `recurrence`, `tasks`, `routines`, `goals`, `notebooks`, `sessions`, `social`, `teams`, `notifications`, `search`, `realtime`, `jobs`

The crate list is matched with ARCHITECTURE §3 by the `crates/app/tests/workspace_layout.rs` test. Adding or removing a module is an architecture change: update the document, the ADR and this test together.

## Rules
- The Rust version is pinned by `rust-toolchain.toml` in the root (rustup installs it automatically).
- Lint settings are in `Cargo.toml` → `[workspace.lints]`. Every crate inherits them with `[lints] workspace = true` (enforced by a test). `unsafe_code` is forbidden.
- Dependencies between crates are added, when the related task is implemented, in the one-way order of ARCHITECTURE §4.3.

- Dependency versions are kept in one place, `Cargo.toml` → `[workspace.dependencies]`; crates use them with `<name>.workspace = true`.
- Integration test files (`tests/*.rs`) start with `#![allow(clippy::unwrap_used, clippy::expect_used)]`. Clippy's exception for tests does not cover helper functions.

## Request and response types (`contracts`)

- Types shared with the client are in `crates/contracts` (T8.2.2); the new client compiles the same crate. So it uses only `serde` and value types: `sqlx`, `axum` and other server crates may not enter (`workspace_layout` test).
- A module re-exports its types under the same name with `pub use contracts::…`. Validation and business rules stay in the module; since methods cannot be added to a `contracts` type, they are written as a trait inside the module (example: `identity::Validate`).
- Every type derives `Serialize` and `Deserialize`. Optional fields in requests are not sent at all when empty; for a `null` meaning "clear", use `contracts::present`.
- The JSON must not change: an example of every type is in `crates/contracts/tests/wire_format.rs`. Enums the server may extend later have an `Unknown` variant for the client; the server never produces it.
- All endpoint types are here. A new type is written directly in `contracts`.

## Database and migrations
- Migrations live under `server/migrations/` (any change in the folder rebuilds the `db` crate, see `crates/db/build.rs`), in sqlx format: `<YYYYMMDDHHMMSS>_<description>.sql`. They are embedded into the binary at build time (`db::MIGRATOR`).
- The server applies pending migrations at start (can be turned off with `DB_MIGRATE_ON_START=false`). If several instances start at once, they queue on an sqlx advisory lock.
- **A merged migration is never edited.** A new migration is added for a change.
- Each domain crate writes migrations only for its own tables (ADR-0007). Table names should be recognisable by the module prefix.
- A new file can be created by hand or with [sqlx-cli](https://github.com/launchbadge/sqlx/tree/main/sqlx-cli): `sqlx migrate add <description>` (optional install).

## Domain events (outbox)
Modules publish domain events to talk to each other without touching each other's tables (ADR-0007, ARCHITECTURE §4.5):

```rust
// 1) Define the event (kernel::DomainEvent). EVENT_TYPE is permanent and never renamed.
#[derive(Serialize, Deserialize)]
struct ItemCreated { item_id: ItemId }
impl DomainEvent for ItemCreated { const EVENT_TYPE: &'static str = "item.created"; }

// 2) Publish in the SAME transaction as the change
let mut tx = pool.begin().await?;
/* INSERT ... */
db::outbox::publish(&mut tx, &ItemCreated { item_id }).await?;
tx.commit().await?;

// 3) Subscribe in another module (registered in app::run)
dispatcher.subscribe("search-index", |event: ItemCreated, stored| async move { /* ... */ Ok(()) });
```

- The dispatcher runs in the background inside `app::run` and takes events with `FOR UPDATE SKIP LOCKED`. Several server instances work together safely.
- **At-least-once delivery:** if a subscriber fails or the process stops halfway, the event is delivered again. **Subscribers must be idempotent** (`stored.id` is the event identity and can be used to drop repeats).
- Failed deliveries are retried with exponential backoff; the redacted error is kept in `outbox.last_error`.
- There is no strict ordering: a retried event may arrive after newer ones.

## Permission relations (`access`)
Every change that affects access (ownership, assignee/watcher, notebook membership, team role, link) is written through `access`, **in the same transaction** as the domain change (ARCHITECTURE §6.1, §6.4):

```rust
let mut tx = pool.begin().await?;
/* INSERT INTO items ... */
engine.grant(&mut tx, RelationTuple::new(item_id, Relation::Owner, user_id)).await?;
tx.commit().await?;
```

- `engine: access::AccessEngine<C>`; `C: AccessContext` provides information owned by other modules (object attributes, the team role matrix) through a service interface. `DefaultAccessContext` is used until `items` and `teams` provide their own contexts.
- `grant` / `revoke` write the relation and recompute the `item_access` rows of the affected objects. For changes that are not relations (visibility mode, role matrix) call `engine.recompute(&mut tx, Change::Item(id) | Change::Team(id))`.
- If the affected set exceeds `ACCESS_SYNC_LIMIT` (default 500), **expansion** is left to the `access.expand` job; **removal** is always applied synchronously (in mixed changes removals are written first). The job computes fully from the state at the time it runs; it is idempotent.
- Recomputations queue on one advisory lock per schema, so do not keep the transaction open longer than needed.

## Access performance (`access`, T5.2.4)
`server/crates/access/tests/perf.rs` measures access computation and recomputation in a team with 1000 members and 50 thousand objects (ARCHITECTURE §6.4, §18). The team has 1 admin, 2% managers, 8% guests; a fifth of the objects are in "assignees only" mode.

- Plain `cargo test` runs the same steps with a small team and only checks the results.
- Measurement uses `ACCESS_PERF=1` and a release build. The **Access performance** job in CI runs it on every PR and on `main`; the results appear as a table in the job summary. A measurement above its threshold gives a `::warning::` and does not break the build. The job is not a required check.
- Database steps are measured with 2,000 objects (`ACCESS_PERF_DB_ITEMS`), because the cache of a 50-thousand-object team is ~40 million rows. The cost grows linearly with the row count.

```sh
ACCESS_PERF=1 cargo test --release -p access --test perf -- --nocapture --test-threads=1
```

Thresholds and a local measurement (Apple Silicon, OrbStack Postgres 17; 2026-12-03, `ACCESS_PERF_DB_ITEMS=5000`, ~4 million rows):

| Measurement | What | Threshold | Measured |
|---|---|---|---|
| `graph_build` | Building the graph of 50 thousand objects | 2 s | 5 ms |
| `compute_one_item` | Access of one object (check, V11) | 50 ms | <1 ms |
| `affected_by_member_change` | Affected set when a member changes | 500 ms | 3 ms |
| `compute_all_items` | All 50 thousand objects (~40 million rows, in memory) | 10 s | 2.2 s |
| `db_full_team_recompute` | The whole team on a role matrix change (2,000 objects) | 15 s | 13.8 s (5,000 objects) |
| `db_member_join_request` | Join request (only the job is queued) | 1 s | 7 ms |
| `db_member_join_expansion` | The join's `access.expand` job | 2 s | 0.24 s (5,000 objects; 23.8 s before T5.2.9) |
| `db_member_leave_request` | Leave request (removal is synchronous) | 1 s | 0.66 s (5,000 objects; 26 s before T5.2.9) |
| `db_check_x100` | 100 permission checks | 500 ms | 20 ms |

Result:
- The pure computation is fine at 50 thousand objects. The bottleneck is writing the cache (~3.5 s per million rows).
- When a relation whose subject is a user changes (team role, assignee, watcher, notebook membership, ownership), only that user's rows are written (T5.2.9). `compute_access` grants each user permissions only from their own relations, so the access of others cannot change; `a_users_relation_moves_only_their_access` (proptest) and `a_users_relation_change_matches_a_full_recompute` guarantee this.
- So joining and leaving grow with the number of objects rather than the size of the team: at 50 thousand objects ~2 s of computation and a 50-thousand-row write.
- Role matrix and visibility mode changes still write all rows (~2.5 min at 50 thousand objects, in the `access.expand` job). These are rare admin actions.

## Background jobs (`jobs`)
```rust
#[derive(Serialize, Deserialize, Clone)]
struct SendWeeklySummary { user_id: UserId }
impl jobs::Job for SendWeeklySummary {
    const KIND: &'static str = "summary.weekly"; // permanent, never renamed
    const MAX_ATTEMPTS: u32 = 5;                 // default 10
}

// Enqueue (inside the caller's transaction)
jobs::enqueue(&mut tx, &job, EnqueueOptions { run_at: Some(at), dedupe_key: None }).await?;

// Handler (registered in app::run)
worker.register(|job: SendWeeklySummary, claimed| async move { /* ... */ Ok(()) });

// Recurring job (6-field cron, UTC): every Monday 08:00
scheduler.add("weekly-summary", "0 0 8 * * Mon", SendWeeklySummary { .. })?;
```

- The worker takes due jobs under a **lease** with `FOR UPDATE SKIP LOCKED` and runs the handler outside the transaction. A handler that exceeds the lease is cancelled and the job retried. The job of a crashed worker moves to another worker when the lease ends.
- **Runs at least once:** handlers must be idempotent (`claimed.id` is the job identity).
- Errors are retried with exponential backoff. When `MAX_ATTEMPTS` is reached the job is marked with `failed_at` and never runs again. The redacted last error is in `last_error`.
- On every firing the scheduler queues the **next** run of each schedule (with the unique key `cron:<name>:<instant>`). Several server instances add the same instant only once. Firings missed while the server was down are not run in bulk.
- Jobs that depend on the user's time zone (e.g. routine reminders) are queued one by one with `run_at`, not with cron.

## Database tests
`db::testing::TestDb` (feature `testing`) gives each test a database of its own with all migrations applied, and a pool bound to it (T8.2.22):

```rust
// Cargo.toml → [dev-dependencies] db = { path = "../db", features = ["testing"] }
let db = db::testing::TestDb::new().await;
sqlx::query("...").execute(db.pool()).await?;
```

- The migrations run once, into a template database `test_tpl_<hash of the migrations>`; every `TestDb::new()` copies it (`CREATE DATABASE … TEMPLATE`, ~0.1 s instead of running 68 migrations). The template is built under an advisory lock, so parallel test processes build it once; a new or changed migration gives a new template. The tables are in `public`, so `db.schema()` is `public` and LISTEN/NOTIFY channels named after it are per database.
- A test's database is dropped when its `TestDb` is dropped (also after a panic). A query on cluster-wide views such as `pg_stat_activity` must filter on `datname = current_database()`: other tests have the same schema and channel names.
- An empty schema in the server's own database for testing the migration flow itself: `TestDb::new_unmigrated()`.

- On first use testcontainers starts **a single Postgres 17 container** (`secondbrainv4-test-postgres`) and reuses it in later runs. Test databases and schemas older than an hour (left by a killed run) are deleted automatically; old templates stay (about 10 MB each). To remove the container completely: `docker rm -f secondbrainv4-test-postgres`.
- Docker is required. **If you use OrbStack**, testcontainers cannot find the Docker socket by itself; set this in your shell: `export DOCKER_HOST=unix://$HOME/.orbstack/run/docker.sock`.
- To use an existing server instead of a container: `TEST_DATABASE_URL=postgres://...` (e.g. the compose database). Its user needs `CREATEDB`.

- **Visibility rules (V1–V12)** are under `crates/app/tests/visibility/`, one file per rule. Scenarios not implemented yet name the task that opens them with `#[ignore = "T<x.y.z>: …"]` (a meta test checks this and that the task is in the ROADMAP). When the task is done, remove `#[ignore]` from the scenario and write the real scenario instead of `pending()`. To see the pending ones: `cargo test -p app --test visibility -- --ignored`.

## Idempotency keys (`app::idempotency`)
Every mutation carries an `Idempotency-Key` header generated on the client (ARCHITECTURE §10, ADR-0003).
- The routers of domain modules are added inside `idempotency::protect(..)` in `app::run`. On these routers, signed-in users' `POST/PUT/PATCH/DELETE` requests without the header get 422.
- The first response (2xx/4xx) for the same user + key is kept for 24 hours; on a repeat the handler does not run and the stored response returns with `Idempotent-Replayed: true`. The same key with a different request gets 422, and 409 while the first request is still running. 5xx is not stored (the client may retry with the same key). The lock of an attempt that stopped halfway drops after 2 minutes.
- `/auth/*` is exempt: these are pre-session requests and their responses carry tokens (tokens are never stored).
- Limit: the record and the handler's own transaction are separate. If the process crashes right after the handler's commit, a repeat after the lock expires runs again.
- Old keys are deleted every day at 03:30 UTC by the `idempotency.cleanup` job.

## Authentication (`identity`)
- Endpoints: `POST /auth/register`, `POST /auth/login`, `POST /auth/logout`, `GET /auth/sessions`, `DELETE /auth/sessions/{id}` (details: `crates/identity/src/http.rs`).
- The client sends `client` in the body: `"web"` → the token is written to the `sb_session` cookie (`HttpOnly; Secure; SameSite=Lax`) and not returned in the body. `"native"` → the token is returned once in the body and then sent with `Authorization: Bearer <token>`.
- When writing a protected endpoint, add the `identity::http::Authenticated` extractor to the handler. A missing, broken, unknown or expired token gets 401. The router state must provide `IdentityService` through `FromRef`.
- Sessions expire after 30 days without use; each use extends them (written at most once every 5 minutes).
- E-mail verification and password reset: `POST /auth/email/verify`, `POST /auth/email/verification` (resend), `POST /auth/password/forgot` (always 202), `POST /auth/password/reset` (ends all sessions). Links have the form `PUBLIC_WEB_URL/verify-email?token=…` and `…/reset-password?token=…`; verification is valid for 24 hours, reset for 1 hour.

- Sign in with Google (T0.3.4): on the web `GET /auth/google/start` → Google → `GET /auth/google/callback` (the server exchanges the code, writes the cookie and redirects to the web app). On mobile the app gets the code itself with PKCE and sends it to `POST /auth/google/native`. If `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` are empty, the Google endpoints return 404. The account linking rules are at the top of `crates/identity/src/oauth/mod.rs` (when linking to an unverified account, the old password and sessions are deleted).

- Sign in with Apple (T0.3.5): on the web `GET /auth/apple/start` → Apple → `POST /auth/apple/callback` (Apple returns with `form_post`, so the state cookie is `SameSite=None`). On iOS the app sends the `authorizationCode` and, on the first sign-in, the name to `POST /auth/apple/native`. Apple sends the name only on the first authorization; private relay addresses are stored like normal verified addresses. The `client_secret` for the token endpoint is a 5-minute ES256 JWT signed with the `.p8` key on each request. If `APPLE_*` are empty, the Apple endpoints return 404.

- **CSRF (T0.3.6):** `POST/PUT/PATCH/DELETE` requests authenticated with a cookie must carry an `X-CSRF-Token` header (otherwise 403). The token is derived from the session token; on web sign-in it comes with `AuthResponse.csrf_token`, after a page reload with `GET /auth/csrf`. Not needed for bearer requests. Wherever authentication is needed, use `identity::http::authenticate_request` (or the `Authenticated` extractor); the CSRF check is there.
- **Rate limits (T0.3.6):** endpoints that check credentials (register, login, reset, verification, Google/Apple native) allow 10 requests per IP, then one every 6 seconds; those that send e-mail (forgot, resend) 3 requests, then one per minute. Over the limit: 429 + `Retry-After`. Limits are in memory per server instance; the IP is not logged. The app uses `identity::http::rate_limited_router` (`router` has no limits, for tests). Behind a reverse proxy set `TRUST_PROXY_HEADERS=true` (otherwise all clients share the proxy's IP); do not turn it on without a proxy (the client could pick its own IP).
- **CORS (T0.4.9, T0.6.4):** the origins that may call the API from a browser (with a cookie) are the origin of `PUBLIC_WEB_URL` and the `CORS_EXTRA_ORIGINS` list. Entries with wildcards, paths or credentials are refused. The same list is used for the `Origin` check of the `/ws` cookie handshake. Apart from http/https, `CORS_EXTRA_ORIGINS` accepts only the `tauri://` scheme of the Tauri desktop shell (`apps/desktop`, ADR-0020). For the desktop add: macOS/Linux `tauri://localhost`, Windows `http://tauri.localhost` (may be `https://tauri.localhost` in the release package).

## E-mail (`kernel::email`)
- Modules send e-mail through the `EmailSender` interface; they do not know the provider. The provider is Resend (ADR-0022).
- `EMAIL_DRIVER=resend`: `ResendEmailSender` sends plain-text e-mail to the Resend HTTP API (`POST /emails`). `RESEND_API_KEY` (secret) and `EMAIL_FROM` (an address on a domain verified in Resend) are required; without them the server does not start. Error messages contain only the HTTP status code; the key, the recipient and the body are not logged. On a successful send only the type is logged under the `email` target.
- `EMAIL_DRIVER=log` (default): no e-mail is sent; the subject and body (including the link) are written to the log under the `email` target. The recipient address is not written. Locally you can copy the verification link from the log. **With `APP_ENV=production` the server does not start with this driver.**
- In tests `kernel::email::RecordingEmailSender` collects the sent messages.
- Do not put personal data such as names into e-mail texts; the `Debug` output of `EmailMessage` hides the recipient and the body.

## Web Push (`notifications::push`, T4.2.4)
- If `VAPID_PRIVATE_KEY` (secret, base64url P-256) is empty, push is off: `GET /notifications/push/key` returns `null` and no job is queued. Generate the key with `cargo run -p notifications --example generate_vapid_key`. If the key changes, all browser subscriptions become invalid.
- `VAPID_SUBJECT`: a `mailto:` or `https://` address push services can reach; if empty, `PUBLIC_WEB_URL`.
- If a notification type's channels include `push`, `Notifications::deliver` queues one `notifications.send_push` job per subscription in the same transaction (once per event and subscription). A subscription that returns 404/410 is deleted.
- The server makes requests to the address the client gave, so only `https` addresses of known push services are accepted (`PUSH_SERVICE_HOSTS`, SSRF). The endpoint is a capability URL: endpoints, keys and texts are not logged.
- Tests use `push::RecordingPushSender`.

## Logging and error tracking
- Logs are written to stdout as one JSON object per line (`LOG_FORMAT=json`, default). Locally `LOG_FORMAT=pretty` is easier to read. The level is set with `RUST_LOG` (default `info,sqlx=warn`).
- Every request has an id (`x-request-id`). If the client sends a valid id (`[A-Za-z0-9._-]`, at most 64 characters) it is used, otherwise a UUIDv7 is generated. It is returned in the response and added to all log lines of that request.
- **Personal data is not logged** (ARCHITECTURE §15, KVKK):
  - The request log contains only the method, the **route template** (`/items/{id}`, not the raw path), the status, the duration and the request id. The query string, headers (cookie, `Authorization`), the client IP and the body are **never** logged.
  - In internal errors (500) the error text is redacted with `kernel::redact` (e-mail, IPv4, Postgres detail values, Bearer tokens).
  - When adding a new log line: do not write fields such as user name, e-mail, note content or title as log fields. Use ids if needed.
- **Sentry** is optional (off if `SENTRY_DSN` is empty). Only `error`-level events are sent, and only allow-listed data goes: the event message, the `error` field and the `method`/`route`/`request_id` tags. `send_default_pii` is off.

## Real-time channel (`/ws`, T0.5.1–T0.5.2, T0.5.6)
- The `realtime` crate: the `GET /ws` handshake is authenticated like other requests (`Authorization: Bearer` or, on the web, the session cookie). In a handshake with a cookie, `Origin` must be one of the allowed web origins (the CORS list); otherwise 403 (cross-site WebSocket hijacking).
- Messages are JSON, tagged with a `type` field; the types are in `crates/contracts` (`ClientMessage`, `ServerMessage`). The server first sends its own clock with `hello`. The client subscribes to channels with `subscribe`/`unsubscribe` (`user:<own id>` and `item:<id>` for objects it has VIEW on) and sends a `ping` every 25 s; a connection silent for 60 s is closed with code 4000.
- WS carries no data; it only says "changed" (`event {channel, event: {name, data}}`). A slow consumer (when its 64-message buffer is full) is dropped and closed with code 4001; the client reconnects and refreshes.
- **Publishing events (T0.5.2, ADR-0009):** modules do not call `Hub::publish` directly; they use `realtime::Notifier`. The notifier sends a Postgres `NOTIFY`; every server instance (including the sender) `LISTEN`s through the `realtime::Bridge` started in `app::run` and hands the event to its own hub. So the event reaches the connection on whichever instance it is.

```rust
let mut tx = pool.begin().await?;
/* UPDATE ... */
notifier.publish(&mut *tx, &Channel::User(owner), &Event { name: "item.changed".into(), data: json!({"id": id, "kind": "task"}) }).await?;
tx.commit().await?; // NOTIFY goes on commit; on rollback it never goes
```

- The payload is at most 7900 bytes (the Postgres limit is 8000); events carry only ids. Delivery is "best effort": events sent while the listener connection is down are lost (the bridge reconnects by itself and logs a warning). The client refreshes everything when it reconnects anyway.
- **When a session ends (T0.5.6):** sign-out, `DELETE /auth/sessions/{id}` and password reset publish the `identity.sessions_ended` outbox event in the same transaction. Realtime's subscription (`realtime::sessions::register`) takes it; since the dispatcher handles an event on a single instance, the subscription passes it to all instances with NOTIFY. Each instance closes that session's connections with code **4003**. Sessions that expired or whose notice was missed are checked on every `ping` (every 25 s) and closed with the same code.
- Close codes: 4000 silence timeout, 4001 slow consumer (reconnect on these two), 4003 session ended (sign-in needed again).
- In tests, notification channels are database-wide, so each test uses its own schema name as the channel name (`Bridge::start(pool, db.schema(), hub)`).
- **Losing access (T1.1.6, V10):** an `item:<id>` subscription is granted through `PermissionService` (VIEW). If a recomputation drops VIEW, `access` writes the `access.revoked` outbox event in the same transaction; the `realtime::access::register` subscription passes it to all instances with NOTIFY, and the hub drops those users' subscriptions and sends `unsubscribed {channel, reason: "access_revoked"}`. The connection itself stays open. When team channels are added, permission will again be given through `PermissionService`.

## Running the server
```bash
cargo run -p app        # reads .env; default http://127.0.0.1:8080
curl localhost:8080/health
```
Lowest supported client version (T4.2.7): `GET /client/policy` (public) returns `MIN_VERSION_*` and `DOWNLOAD_URL_*` per platform. Older desktop/iOS/Android apps stay on a "new version required" screen.

Mobile OTA updates for the old client (`updates` crate, T4.2.6): if `UPDATES_DIR` is set, `GET /updates/manifest` and `GET /updates/assets/...` are opened (Expo Updates protocol v1, files only; see `apps/client/BETA.md`).

Configuration is through environment variables: `DATABASE_URL` (required), `DB_MAX_CONNECTIONS`, `DB_MIGRATE_ON_START`, `APP_HOST`, `APP_PORT`, `SHUTDOWN_TIMEOUT_SECS` (see `.env.example`). Start the local database with `pnpm db:up` first. On SIGTERM or Ctrl-C the server stops accepting new connections, waits at most `SHUTDOWN_TIMEOUT_SECS` seconds for running requests and exits.

The server image for production is built with `server/Dockerfile`. For the server layout and deploy see [infra/production/README.md](../infra/production/README.md) (ADR-0021).

## Commands
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI runs the tests with `cargo nextest run --workspace` (every test in its own process, binaries in parallel) plus `cargo test --doc`, against one Postgres container started by the job (`TEST_DATABASE_URL`); it skips the server jobs when a PR does not touch `server/` (T8.2.21). Locally, `cargo nextest run --workspace` is faster too: with `brew install cargo-nextest`, start the test database once with plain `cargo test` or set `TEST_DATABASE_URL`, since parallel processes would race to create the shared container.

Coverage (≥ 90% expected for `access`, `tracking`, `recurrence`, `goals`): once `cargo install cargo-llvm-cov --locked` and `rustup component add llvm-tools-preview`, then `cargo llvm-cov -p <crate> --summary-only`. The stable toolchain gives region and line coverage; a real branch counter (`--branch`) needs nightly. Region coverage counts each branch arm separately, so region coverage is used as the measure.

## Collaborative editing (`/collab/{page_id}`, T2.5.2)
- `notebooks::collab`: y-sync with yrs (ADR-0019). Connecting needs VIEW on the page (otherwise 404); without EDIT the connection is read-only and the document updates it sends are dropped.
- **No data loss (Y3):** every incoming update is first written to `page_updates`, then applied and passed to the others; if it cannot be written the connection closes and the client sends it again after reconnecting. A room is built from the stored updates on the page's first connection and dropped from memory when the last connection closes.
- **Losing access (V10):** the `AccessRevoked` event closes that user's connections on the page. Rooms live in a single process (single VDS, ADR-0021); if we move to several server instances, this event must be spread through the realtime bridge.
- Old client (frozen by ADR-0032; the new editor speaks the same protocol with `yrs`): on the web `y-websocket` directly; on mobile React Native opens the socket and passes the frames to the editor in the WebView (`apps/client/src/lib/editor`). Mobile editor bundle: `pnpm --filter @secondbrain/client editor:build`.
