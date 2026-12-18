# Architecture Decision Records (ADR)

> Every decision is recorded here. If a decision is to change, the old record is not deleted: its status is marked **Superseded (by ADR-XXXX)** and a new record is added.
> Format: Context → Decision → Consequences → Alternatives considered.

---

## ADR-0001 · One workspace, separation by tags
**Status:** Accepted · 2026-11-21

- **Context:** The user has personal objects, objects shared with friends and team objects. Splitting them into separate workspaces contradicts the aim of keeping control in one place.
- **Decision:** There will be a single workspace. Separation is done with:
  - personal and team tags,
  - friend and team filters,
  - saved views.
  
  Team tags are distinguished by color and style, not in separate lists.
- **Consequences:** Visibility must rest on an object-based permission model, not on workspace boundaries (ADR-0004). Team settings will be a settings screen, not a workspace.
- **Alternatives:** Separate workspaces. Rejected because they split context.

## ADR-0002 · Hybrid stack: Expo + react-native-web interface, Tauri desktop, Rust server
**Status:** Accepted · 2026-11-21  
**Partly superseded (by ADR-0032)** · 2026-12-12: the items about the interface (Expo + react-native-web), the desktop (Tauri) and TypeScript type sharing (`ts-rs`) are superseded. The server being Rust (axum, sqlx, PostgreSQL) still stands.

- **Context:** The target platforms are web, desktop, iOS and Android. We do not want separate code per platform. Performance matters and Rust is preferred. But pure Rust UI libraries (Dioxus, Slint etc.) are not yet mature on mobile and for a rich text editor.
- **Decision:**
  - Interface: one code base with Expo (React Native) + react-native-web.
  - Desktop: the web output is packaged with Tauri 2.
  - Server: Rust (axum, sqlx, PostgreSQL).
  - Type sharing: TypeScript types are generated from Rust with `ts-rs`.
- **Consequences:**
  - Rust is used where it adds the most value: the server, permission and progress calculations, the CRDT server and the desktop shell.
  - The interface benefits from the breadth of the React ecosystem.
  - The price: some ready-made packages are missing in Rust (authentication, job queue); we will write them ourselves.
- **Alternatives:**
  - Pure Rust interface: rejected for lack of maturity.
  - Flutter: rejected because it is outside the TS/Rust ecosystem and its CRDT support is weak.
  - All TypeScript (Node backend): rejected because of the preference for Rust and type safety.
  - Electron: rejected because Tauri is lighter.

## ADR-0003 · Online only
**Status:** Accepted · 2026-11-21

- **Context:** Offline editing and merging later bring sync conflicts and a high development cost.
- **Decision:**
  - Without a connection the app does not open.
  - If the connection drops, the app locks.
  - Mutations are made idempotent.
  - There is no automatic offline queue.
  - The connection is not checked every second; operating system events, the WS ping and failed requests are used.
- **Consequences:** All problems of offline sync (conflicts, offline edits by someone whose access was removed etc.) disappear. Yjs is still used, but its purpose is to prevent data loss in **concurrent online editing**.
- **Alternatives:**
  - Full offline operation (local-first): rejected as costly.
  - Read-only cache: rejected because it would mislead users into thinking they are online.

## ADR-0004 · Permissions: Zanzibar-style relations in Postgres + derived access cache
**Status:** Accepted · 2026-11-21

- **Context:**
  - Visibility is decided by chained relations: owner, member, team role, notebook membership, inheritance through links.
  - Listing and search queries must be fast.
  - A separate permission service (SpiceDB/OpenFGA) would add unnecessary operational load now.
- **Decision:**
  - Relations that affect access are kept in the `access_relations` table in tuple format. This table is the single source of truth.
  - Effective permissions are kept precomputed in the `item_access` table.
  - Access computation is a pure function.
  - All permission checks go through the `PermissionService` interface.
- **Consequences:**
  - Listing queries are a simple JOIN.
  - "Why am I seeing this?" and previews come naturally.
  - If scale requires it, moving to SpiceDB is a few weeks of work: copy the tuples and replace the implementation behind the interface.
- **Alternatives:**
  - SpiceDB right away: rejected as premature complexity.
  - Postgres RLS: rejected because chained inheritance rules are hard to write with RLS.

## ADR-0005 · CRDT in notebooks: Yjs (client) + yrs (server)
**Status:** Accepted · 2026-11-21  
**Partly superseded (by ADR-0032)** · 2026-12-12: only the choice of editor on the client (TipTap + Yjs) is superseded; in the new client the document is kept with `yrs`. The CRDT decision, the server, storage and the versioned page schema still stand.

- **Context:** There must be no data loss while several people edit the same page at the same time.
- **Decision:**
  - Editor: TipTap + Yjs.
  - Server: the y-sync protocol with yrs.
  - Updates are stored append-only, with periodic snapshots.
  - The server can add lines to a process page.
- **Consequences:**
  - Merging happens at character level and no data is lost.
  - We get version history.
  - The editor schema must be versioned.
- **Alternatives:**
  - Operational Transformation (OT): rejected because of server-side complexity.
  - Locking or producing "conflicting copies": rejected because they spoil the user experience.
  - Managed services such as Liveblocks: rejected because of cost and dependency.

## ADR-0006 · The tracker engine is in the core
**Status:** Accepted · 2026-11-21

- **Context:** Routines, tasks, goals and extra modules all rest on the idea of "progress in numbers". Writing separate calculation logic for each leads to spaghetti code.
- **Decision:**
  - There will be a single tracker engine. A tracker is made of unit, target value, period, aggregation and direction. Values entered into a tracker are kept as entries.
  - Every object kind that contributes to progress implements the `ProgressProvider` interface.
  - Entry notes live on the process page (single source).
  - Marketing does not use the word "tracker"; modules are presented instead.
- **Consequences:** A new tracker module is just a tracker template and an interface. The goal calculation lives in one place.
- **Alternatives:** Each module with its own progress calculation: rejected because of duplicated code and inconsistency.

## ADR-0007 · Modular monolith and strict module boundaries
**Status:** Accepted · 2026-11-21

- **Context:** The product will grow modularly, like ERP and SaaS products. The team is small and the operational cost of microservices is high.
- **Decision:**
  - A single server process runs; every domain module is a separate crate.
  - A module cannot reach another module's tables.
  - Modules talk through service interfaces and outbox-based domain events.
  - On the client side, too, there is an import restriction between the `features/*` folders.
- **Consequences:** The code base stays understandable module by module. A module can later be split into a separate service if needed.
- **Alternatives:** Microservices (premature) and an unbounded monolith (risk of spaghetti) were rejected.

## ADR-0008 · Recurrence with RRULE; occurrences are not stored
**Status:** Accepted · 2026-11-21

- **Decision:**
  - Recurrence rules are kept in RFC 5545 RRULE format.
  - Rules are versioned for plan changes (`routine_schedules`).
  - Occurrence dates are computed when needed; only completions (entries) are stored in the database.
  - Every routine has its own time zone.
- **Consequences:**
  - The past is not broken when the plan changes.
  - Millions of empty occurrence rows do not pile up in the database.
  - Occurrence calculations are pure functions, so they are easy to test.

## ADR-0009 · No Redis: a Postgres-based job queue and LISTEN/NOTIFY
**Status:** Accepted · 2026-11-21

- **Context:** We want as few services as possible in the system, and the current scale is small.
- **Decision:**
  - Background jobs run from a Postgres-based job table worked with `FOR UPDATE SKIP LOCKED`.
  - Events are spread between server instances with Postgres `LISTEN/NOTIFY`.
- **Consequences:** Postgres is the only data service to operate. If the load grows, Redis or NATS can be added later.

## ADR-0010 · Goal progress: weighted average, "actual + pace" together
**Status:** Accepted · 2026-11-21

- **Decision:**
  - `R = Σw·r / Σw` and `Pace = R / E` (formulas in ARCHITECTURE §7).
  - Routines contribute to a goal only with occurrences inside the date intersection.
  - The daily contribution is capped by the target (going over the target does not cover another day). Partial days count.
  - The streak advances only with fully completed occurrences.
- **Consequences:** Goal progress is correct, explainable and motivating. The pace indicator keeps routines that have not started yet from making the goal look low and hurting the user's morale.

## ADR-0011 · Notebook → Page; two kinds of ownership
**Status:** Accepted · 2026-11-21

- **Context:** Scattered notes and privacy problems around sharing.
- **Decision:**
  - Notes are restructured as "Notebooks": Notebook → Page.
  - There are two kinds of ownership: **personal** (can be shared with friends) and **team**. There is no separate "shared notebook" kind.
  - Editing permission is not ownership. Only the owner can link, add members and delete.
  - The existence of hidden links is never shown.
- **Consequences:** Most sharing happens at notebook level, openly and visibly. Access inherited at page level stays an exception and is preceded by a warning.
- **Alternatives:** A separate shared notebook kind. Rejected because it would require moving pages when sharing.

## ADR-0012 · Web first, but ready for mobile from the start
**Status:** Accepted · 2026-11-21  
**Partly superseded (by ADR-0032)** · 2026-12-12: the items about web first and React Native components are superseded. **Not using hover-dependent interaction still stands** (PRD `UX1`, `UX14`).

- **Decision:**
  - Development and testing happen mostly on the web, but the interface is written with React Native components from the start.
  - DOM-only libraries and hover-dependent interactions are not used.
  - At the end of every epic there is a short check in the iOS simulator.
- **Consequences:** No interface rewrite is needed when moving to mobile.

## ADR-0013 · No file upload; embeds
**Status:** Accepted · 2026-11-21

- **Decision:**
  - Pages support YouTube, Google Drive, Spotify and SoundCloud embeds and link previews.
  - Users are not allowed to upload files.
- **Consequences:** No storage cost and no burden of security scanning uploads. A file upload with a quota may later be a paid feature.

## ADR-0014 · Personal kanban; task progress is calculated from sub-items
**Status:** Accepted · 2026-11-21

- **Decision:**
  - Kanban columns and the place of tasks in them are separate for every user.
  - A task's real progress is calculated only from its sub-items.
  - Every task must have at least one sub-item; if none is added, one is created automatically from the task's title.
  - A sub-item assigned to several people is completed when one of the assignees checks it.
- **Consequences:** Tasks always contribute numerically to goals. One user arranging their board does not affect other users.

## ADR-0015 · Work Session completes nothing; shared timer, personal log
**Status:** Accepted · 2026-11-21

- **Decision:**
  - Work Session is an independent module.
  - Slices are optionally linked to an object.
  - Durations are stored only as statistics and never complete an object by themselves.
  - In a shared session the server keeps the timer state; every participant chooses the linked object themselves.

## ADR-0016 · Authentication: our own implementation
**Status:** Accepted · 2026-11-21

- **Decision:**
  - Passwords are hashed with argon2id.
  - Session tokens are opaque and stored hashed in the database.
  - Google and Apple sign-in are supported with OAuth.
  - Cookies on the web, Bearer tokens on mobile and desktop.
- **Consequences:** No dependency on an external service and no per-user fee. Since this area is security critical, it must be tested heavily.
- **Alternatives:**
  - Clerk/Auth0: rejected because of cost and dependency.
  - Keycloak/Zitadel: rejected because of the burden of operating a separate service. Can be reconsidered if needed.

## ADR-0017 · Styling: NativeWind + our own component library
**Status:** Accepted · 2026-11-21  
**Superseded (by ADR-0032)** · 2026-12-12: styling and components are built in Slint. The principle of giving the team color through the theme moves to the new design system. It stays valid for the old client's code until it is removed (T8.9.7).

- **Decision:**
  - Tailwind-based NativeWind is used for styling.
  - Design tokens and components are kept under `packages/ui`.
  - Team colors are given through theme variables.
- **Alternatives:** Tamagui (rejected because its setup is more complex), StyleSheet (rejected because theme management is cumbersome).

## ADR-0018 · Kanban drag and drop: a thin layer over Gesture Handler + Reanimated
**Status:** Accepted · 2026-11-22 (spike T0.6.1)  
**Partly superseded (by ADR-0032)** · 2026-12-12: the Gesture Handler and Reanimated layer is superseded. Move decisions in pure functions, a 250 ms long press, automatic scrolling at the edge and the "move to column" alternative are required in the new client too (T8.1.5, T8.5.1).

- **Context:** The personal kanban (PRD `G6`) needs both ordering within a column and moving between columns. The same code must run on the web (react-native-web) and on iOS; DOM-only libraries are forbidden (ADR-0012). ARCHITECTURE §18 had marked this as a known risk.
- **Decision:**
  - No ready-made kanban/drag-and-drop library is used. A thin layer of our own is written over `react-native-gesture-handler` (3.x, hook API: `usePanGesture`) and `react-native-reanimated` (4.x).
  - **The decision logic is in pure functions** (`apps/client/src/lib/dnd/board.ts`): the drop target (`dropTarget`), moving (`moveCard`), a drop with no effect (`isNoOp`), the indicator position (`indicatorPosition`). Unit tests guard them; the tests verify that over 500 random moves no card is lost and the order is kept.
  - **Interaction:**
    - On touch a card lifts after being held for 250 ms; so columns still scroll normally.
    - On the web a card lifts after dragging a few pixels with the mouse.
    - The lifted card is drawn in a layer at the root of the board so the column scroll areas do not clip it, and it follows the finger on the UI thread.
    - The card's position and the column rectangles are measured with `measureInWindow` when the drag starts. The drop target is calculated both during the move and from the final release point; for fast drags that end before measuring finishes, the drop waits for the measurement.
- **Consequences:**
  - The prototype (`app/dev/kanban.tsx`, development mode only) worked on the web and in the iOS simulator: ordering within a column and moving between columns land at the right place.
  - Dependency: `react-native-gesture-handler` was added and the root layout wrapped in `GestureHandlerRootView`. It is a native module, so the dev client is rebuilt.
  - T2.1.5 (kanban view) uses this layer. Not in the prototype and to be done in T2.1.5:
    - automatic scrolling of the column and the board when dragging to an edge,
    - virtualization for long columns and measuring to match,
    - an accessibility alternative: a "move to column" menu for screen readers and keyboards,
    - haptic feedback on mobile.
  - The fractional ordering key for card order on the server is decided in T2.1.5.
- **Alternatives:**
  - `react-native-reanimated-dnd`: offers Draggable/Droppable and single-list sorting but no ordered drop between columns (insertion position); for a kanban we would still have to write per-column drop zones and the position calculation.
  - `react-native-sortables`: strong within a single container, but moving between columns was not first-class in that version.
  - `react-native-draggable-flatlist`: only a single vertical list.
  - `@dnd-kit` and similar: DOM only (rejected per ADR-0012).

## ADR-0019 · Collaborative editing: y-sync server in yrs, TipTap on the web, 10tap + socket relay on mobile
**Status:** Accepted · 2026-11-22 (spike T0.6.2; implements ADR-0005)  
**Partly superseded (by ADR-0032)** · 2026-12-12: the client items (TipTap on the web, 10tap on mobile, WebView and socket relay) and the item "native editor rejected" are superseded. `/collab`, y-sync, permissions and storage still stand; the new editor uses the same document and protocol.

- **Context:** Notebook pages are to be edited together in real time without loss (PRD `Y3`, ADR-0005). Running the editor inside a WebView on mobile was a known risk (ARCHITECTURE §18). The spike tried three things: y-sync with yrs on the server, two browsers on the web, 10tap-editor on iOS.
- **Decision:**
  - **Server** (`notebooks::collab`, `GET /collab/{page_id}`):
    - The y-sync protocol is spoken with yrs 0.28 (`sync` feature): sync step 1/2, update and awareness (live cursors). An `Awareness` (Yjs document) is kept in memory per page.
    - Document and awareness changes are broadcast with observers to all connections of that page.
    - When a connection closes, its cursors are deleted.
    - The handshake is authenticated like `/ws`: bearer token, or on the web a cookie and an allowed Origin.
    - On the client side the standard `y-websocket` provider works unchanged.
  - **Web:** TipTap (DOM) + `@tiptap/extension-collaboration` + `collaboration-caret`, with `y-websocket`. The code is in the `CollabEditor.web.tsx` platform file. This is the deliberate exception to ADR-0012's "no DOM-only library" rule: the editor is in the DOM on the web and in the DOM inside a WebView on mobile; the rest of the app stays with React Native components.
  - **Mobile:** 10tap-editor's "advanced setup". `apps/client/editor-web/` compiles TipTap Collaboration with the TenTap bridges into a single HTML file (Vite + singlefile; `pnpm editor:build`). This file is given to the WebView as `customSource`.
    - **Authentication problem:** the WebView cannot authenticate the socket itself: it has no cookie, cannot send an Authorization header and its Origin is `null`. The session token must not enter the WebView either.
    - **Solution: socket relay.** The y-websocket in the WebView uses a fake socket that relays frames over the 10tap bridge (base64, JSON messages). React Native opens the real `/collab` connection with the bearer token. Every relayed connection has an id chosen by the WebView; messages for an old id are ignored. This keeps the closing of an old socket from dropping the new connection when the page changes at start.
  - **10tap's web bundle is built from source:** `@10play/tentap-editor/web` carries its own copy of TipTap; the Collaboration extension crashes when it sees a different `@tiptap/core` (`editor.utils` undefined). In Vite, `@10play/tentap-editor/src/webEditorUtils` is aliased and `@tiptap/core`, `@tiptap/pm`, `yjs` and React are deduplicated. TenTap's history (undo/redo) bridge is not used; Yjs keeps the history.
- **Consequences:**
  - It worked end to end: two browsers edited the same page; a late joiner got the current content; live cursors appeared. Two-way live editing and cursors worked between the iOS simulator and a browser.
  - The mobile editor bundle is about 1 MB (gzip ~310 KB). The generated `editorHtml.js` does not go into the repository; the build script must run in EAS/production builds (E2.5 / distribution work).
  - Web ↔ iOS latency was observed under 1–2 seconds in the simulator; the bridge has a base64 and JSON cost. Measuring on a real device is in E2.5.
  - **Not in the spike, to be done in E2.5:**
    - page permissions (VIEW/EDIT, read-only mode) and `PermissionService`,
    - persistence (`page_updates`, snapshots, version history; ADR-0005),
    - dropping rooms from memory,
    - closing connections on `AccessRevoked` (V10),
    - showing the toolbar together with the keyboard on mobile (in the spike the keyboard covers the toolbar),
    - BP4: sending local changes after a drop; y-websocket and Yjs do this naturally, to be verified together with the lock layer.
  - In the spike the endpoint was mounted only with `COLLAB_SPIKE_ENABLED=true`; when T2.5.2 added permissions and persistence the flag was removed and the endpoint is always mounted.
- **Alternatives:**
  - Giving the token to the WebView in the URL or the `Sec-WebSocket-Protocol` header: the token leaks into the WebView and the logs; rejected.
  - Running Yjs on the React Native side and sending only ProseMirror steps to the WebView: would require rewriting the two-way ProseMirror ↔ Yjs mapping; rejected.
  - A native rich text editor on mobile: no compatibility with the TipTap schema and no Yjs binding; rejected.
  - A ready-made y-sync server (Hocuspocus, Node): means a second language and process, while permissions and persistence must be on the Rust side (ADR-0005, ADR-0007); rejected.

## ADR-0020 · Desktop: Tauri 2 packaging the web output, bearer session, WebSocket from a Rust plugin
**Status:** Accepted · 2026-11-22 (spike T0.6.3; implements ADR-0002)  
**Partly superseded (by ADR-0032)** · 2026-12-12: the Tauri and WebView items are superseded. The bearer session, keeping the token in the operating system's secure store and opening the WebSocket from Rust with an `Authorization` header still stand.

- **Context:** The desktop app will package the web output with Tauri 2 (ADR-0002). The web client authenticates the session with an `HttpOnly; Secure; SameSite=Lax` cookie, and the `/ws` handshake with the cookie and an allowed Origin. Since the packaged app runs from its own origin, it was unclear whether this approach works on the desktop.
- **Measurement** (`apps/desktop`, macOS, Tauri 2.12, WKWebView; the `app/dev/desktop.tsx` diagnostic screen reports results to stdout):
  - The app opens on macOS; the page loads from the `tauri://localhost/...` origin.
  - The server's CORS list did not accept `tauri://localhost`, so all requests were blocked and the app stayed on the "No connection" screen. That is why #97 was opened.
  - With the API and the app on the same site (`http://localhost:8080`) both cookie and bearer worked: WebKit counts `tauri://localhost` and `http://localhost` as the same site.
  - **On different sites, as in production** (API `http://127.0.0.1:8080`):
    - cookie mode: register 201, `/me` **401**, `/ws` **refused** (the cookie is not sent on cross-site requests),
    - bearer mode: `/me` **200**,
    - the WebView's own WebSocket was refused because it cannot send an Authorization header,
    - Tauri's WebSocket plugin (Rust, `tauri-plugin-websocket`) connected with the header and received `hello`.
- **Decision:**
  - The desktop **packages** the web output (it does not load the remote web address) and carries the session with a **bearer token**. The rule "mobile and desktop: Authorization: Bearer" in ARCHITECTURE §15 was verified by measurement. The cookie approach is not used on the desktop.
  - `/ws` and `/collab` connections on the desktop are opened from Rust with `tauri-plugin-websocket`. A Tauri adapter is written for the `SocketFactory` abstraction in the connection layer.
  - The token is kept in the operating system's secure store (macOS Keychain, Windows Credential Manager, Linux Secret Service); done with a Tauri command in E4.1.
  - The server accepts the Tauri origins (`tauri://localhost`, `http(s)://tauri.localhost`) in CORS (#97). Since bearer requests carry no cookie, these origins gaining cookie request rights is not a risk.
- **Consequences:**
  - The client's choice of session carrying spreads over three platforms: a cookie for the web, bearer for iOS/Android (secure-store), bearer for the desktop (Keychain) plus a Rust WebSocket. The Tauri environment is detected with `__TAURI_INTERNALS__`.
  - The debug `.app` is about 38 MB; the release size and signing/notarization are in E4.1.
  - The spike skeleton `apps/desktop` (Tauri 2 shell, icons, WebSocket permission) is E4.1's starting point. The `spike_report` command and the `/dev/desktop` diagnostic screen are for development only and are removed in E4.1.
- **Alternatives:**
  - Loading the remote web app in the Tauri window: cookies become first-party and the client does not change. But Tauri's IPC is opened to remote content and the version is decoupled from the desktop release; rejected for security reasons.
  - Making the cookie `SameSite=None`: WebKit's third-party cookie blocking (ITP) still blocks it, and it weakens the web's CSRF protection. Rejected.
  - Sending the token in the WebSocket URL or the `Sec-WebSocket-Protocol` header: the token may leak into logs; not needed since the Rust plugin can send headers. Rejected.
  - Electron: rejected in ADR-0002; the spike showed no problem that would change that decision.

## ADR-0021 · Hosting: a single VDS in Turkey, a single environment, a shared edge proxy, automatic deploy on merge
**Status:** Accepted · 2026-11-22 (with the owner's approval; replaces the separate "staging/beta" environment in ARCHITECTURE §17)

- **Context:**
  - E0.7 needed a server and a domain.
  - The owner bought a VDS in Turkey (4 cores, 6 GB, 50 GB SSD, Debian 13) and registered the `routune.dev` domain at Cloudflare. The app's name is **routune**.
  - The owner also wants to run other Docker services (e.g. n8n) on the same server.
  - Until real users come, they see no need for a separate staging environment: production serves as staging for now.
- **Decision:**
  - **Single environment:** every change that lands on `main` is deployed to production (`.github/workflows/deploy.yml`). Nothing reaches production before a branch lands on `main`.
  - **Modular server:**
    - `/opt/edge` (`infra/edge`): a shared Caddy, the only container listening on 80/443. It provides TLS (Let's Encrypt) and reads `sites/*.caddy` files.
    - Every application runs in its own Compose folder (`/opt/routune` = `infra/production`, later `/opt/n8n`…). It joins the external `edge` Docker network with a unique name and keeps its own database on its own internal network.
  - **Deploy:**
    - Images are built in GitHub Actions and copied over SSH to the `deploy` user. No registry is used. *(Superseded by ADR-0037: the images are built on the server.)*
    - On the server `deploy.sh` loads the images, tags them `current`, starts the services with `--wait`, checks `/health` and keeps the last 3 versions for rollback.
    - Secrets are in `/opt/routune/.env` on the server. The deploy key and host information are in GitHub secrets.
  - **Server security** (`infra/server/bootstrap.sh`): SSH with keys only, ufw (22/80/443), fail2ban, automatic security updates.
  - DNS is at Cloudflare, records **DNS only**. Cloudflare's proxy is not used; TLS and WebSocket terminate directly at Caddy.
- **Consequences:**
  - The data stays in Turkey. No KVKK cross-border transfer issue arises on the server side. Where backups go (T0.7.3) is evaluated separately from this angle.
  - Since development happens in production, migrations are written backward compatible (expand → migrate → contract). Rollback uses image tags; migrations are not rolled back.
  - Until a real e-mail provider (candidate: Resend) is connected, the server runs with `APP_ENV=staging` and `EMAIL_DRIVER=log`.
  - When real users come, a separate staging environment can be added as a second application folder with the same structure (`/opt/routune-staging`, other subdomains).
  - Resources on the shared server are shared. Other services must not affect routune; memory limits can be set in Compose if needed.
- **Alternatives:**
  - Separate staging and production: unnecessary cost and maintenance for now. To be reconsidered with real users.
  - A panel such as Dokploy or Coolify: makes installing n8n easier, but the panel uses 0.5–1 GB of memory and the deploy logic moves from the repository to the panel. Rejected; a light tool for visual monitoring (Portainer) can be added later.
  - Pulling from a container registry (GHCR): needs package visibility and an extra token on the server. Transferring images over SSH is simpler for a single server.
  - Cloudflare's proxy (orange cloud): provides DDoS protection but needs extra settings for TLS mode, WebSocket and the real client IP. Can be turned on later if needed.
  - EU-based providers such as Hetzner: cheaper, but bring the burden of KVKK cross-border transfer.

## ADR-0022 · Transactional e-mail: Resend
**Status:** Accepted · 2026-11-22 (the owner's choice; closes the open decision in ARCHITECTURE §14)

- **Context:** Verification and password reset e-mails had so far only been written to the log (`EMAIL_DRIVER=log`). Production (ADR-0021) needs real sending. The owner chose Resend; running our own mail server may be considered later.
- **Decision:**
  - `kernel::email::ResendEmailSender` sends plain-text e-mail to the Resend HTTP API (`POST https://api.resend.com/emails`, Bearer key). Modules do not know the provider; the `EmailSender` interface does not change.
  - Configuration: `EMAIL_DRIVER=resend`, `RESEND_API_KEY` (secret, in the server's `.env`), `EMAIL_FROM` (e.g. `Routune <noreply@routune.dev>`). Without them the server does not start. The `resend` driver is allowed in `production`.
  - The sender domain `routune.dev` is verified in Resend (SPF/DKIM records at Cloudflare).
  - Personal data: the key, the recipient and the body do not go into logs or error messages. An error carries only the HTTP status code or the kind of connection error.
  - The HTTP client is `reqwest` 0.13 (rustls); sentry already uses the same version, so no extra TLS stack comes in.
- **Consequences:**
  - Under KVKK, Resend counts as a cross-border transfer (the recipient address and e-mail content go to a provider in the USA). It must be stated in the information notice before real users come; if needed an EU region or a provider in Turkey can be chosen. Thanks to the driver interface, changing provider stays within one file.
  - Sending is done synchronously within the request for now (current behaviour). If the provider slows down or fails, sending can later move to the `jobs` queue and be retried.
- **Alternatives:**
  - Our own server or another provider over SMTP (`lettre`): needs domain reputation, IP warm-up and spam management. Unnecessary burden at an early stage.
  - Postmark, SES, Mailgun: similar capabilities; the owner preferred Resend.

## ADR-0023 · Distribution and updates: beta without stores, automatic updates on the desktop, OTA on mobile
**Status:** Accepted · 2026-11-22 (with the owner's approval; brings forward part of E4.1 and E4.2 in ROADMAP F4 and replaces EAS Build in T4.2.5). ADR-0026 (2026-12-04): iOS packages are for trials only; the store release and the TestFlight evaluation were dropped.  
**Partly superseded (by ADR-0032)** · 2026-12-12: the items about mobile OTA, Linux packages, the Tauri updater and distributed iOS packages are superseded. Distribution without stores, our own CI, desktop updates with a verified signature, the existing signing keys and the lowest version check still stand.

- **Context:**
  - The owner wants to distribute the app to friends with installation packages, without uploading it to stores.
  - There is no paid Apple Developer account and none will be bought for now.
  - Updates should be managed from one place as far as possible: the web already updates on every merge (ADR-0021); the desktop should update itself like Discord.
- **Decision:**
  - **Desktop:**
    - Tauri packages (`.dmg`, `.exe`, AppImage) are built in GitHub Actions and uploaded to GitHub Releases (T4.1.3).
    - The app checks for updates at start with `tauri-plugin-updater`, downloads the signed package, installs it and restarts (T4.1.4). The update signing key is Tauri's own key (a GitHub secret); no Apple or Windows certificate is needed.
    - The packages are unsigned; the operating system warning on first install is explained in the beta notes.
  - **Mobile packages:** our own CI instead of EAS Build (T4.2.5).
    - Android: an APK signed with a permanent key. New versions can be installed over the old one.
    - iOS: a zip of the simulator `.app` and an unsigned `.ipa`. The user signs the unsigned IPA with Sideloadly/AltStore with their own free Apple ID; this signature is renewed every 7 days.
  - **Mobile OTA:** JS and interface updates reach the installed app remotely with `expo-updates`. Updates are published from our own server (Expo Updates protocol) and the deploy pipeline (T4.2.6). Native changes raise the runtime version and need a new package.
  - **Minimum version:** the server reports the lowest supported client version per platform; old apps show a screen to download the new version (T4.2.7).
  - **Session on the desktop:** the bearer token and Rust WebSocket decision of ADR-0020 is implemented in T4.1.1. The token is kept in the operating system's secure store (the `keyring` crate).
- **Consequences:**
  - Users get most updates without reinstalling. A new APK/IPA is needed only for native changes.
  - Our own OTA server means one more endpoint and deploy step; in return no third-party account is needed and the data stays with us.
  - Unsigned iOS distribution is not suitable for a wide audience; at a wide beta or store stage the Apple Developer Program (TestFlight) is reconsidered.
  - Before the first store upload the bundle ids (`app.secondbrain.*`) must be reviewed; they cannot be changed after going to the store.
- **Alternatives:**
  - EAS Build and EAS Update: quick to set up, but need an Expo account and a third-party service. Our own CI and server were preferred; switching is easy if needed.
  - TestFlight and notarization: need a paid Apple account; rejected for now.
  - Loading the remote web address on the desktop (always current): rejected in ADR-0020 for security reasons.

## ADR-0024 · Web-first development; platform packages and native features last
**Status:** Partly superseded · 2026-11-22 (with the owner's approval; keeps ADR-0023's infrastructure, changes the timing of releases). ADR-0026 (2026-12-04): desktop notifications (T4.1.2) are no longer last; new native code and packages are allowed for the work in ADR-0026; the iOS items are superseded. Web-first development and the other `zamanlama:en-son` work still stand.  
**Partly superseded (by ADR-0032)** · 2026-12-12: the web-first development and verification items are superseded too. Doing no work that needs a paid Apple account, push only on Android with FCM, not offering sign in with Apple on Android, collecting beta feedback on GitHub and the `zamanlama:en-son` label still stand.

- **Context:**
  - The app will be sent to friends as a beta when all phases are done. Until then what is needed is an app whose features work.
  - Separate checks and interim releases on every platform raise the workload and the cost.
  - There is no paid Apple Developer account and none will be bought (ADR-0023).
- **Decision:**
  - Development and verification happen on the web. Merges to `main` are regular; the owner does small checks through https://app.routune.dev.
  - Desktop (`desktop-v*`) and mobile (`mobile-v*`) packages are not released until all phases are done. The first beta packages are built at the very end. The CI, automatic update, OTA and minimum version infrastructure of ADR-0023 stays as it is.
  - Platform checks (iOS simulator, Android, desktop) are done only for critical and platform-specific behaviour; the check at the end of an epic is on the web.
  - Native features and platform work are left to the end and marked on the board with the `zamanlama:en-son` label: desktop notifications (T4.1.2), the mobile compatibility round (T4.2.1), the mobile editor (T4.2.2), Android push (T4.2.3), sign in with Google on Android (T0.4.11), in-app feedback (T4.3.4).
  - No work that needs a paid Apple Developer account is done (e.g. iOS push, TestFlight). iOS keeps being supported with an unsigned IPA.
  - Mobile push is done only on Android, with Firebase Cloud Messaging; the detailed decision is written as a separate ADR in T4.2.3.
  - Sign in with Apple is not offered on Android; the options on Android are e-mail + password and Google.
  - Beta feedback is collected through GitHub issues for now.
- **Consequences:**
  - The workload and CI cost go down; the feedback loop speeds up through the web.
  - Platform-specific bugs may be noticed late. To reduce this, critical native behaviour is still checked and a compatibility round (T4.2.1) is placed before the beta.
  - Since the React Native component rule (ADR-0012) continues, the interface code stays portable across platforms.
- **Alternatives:**
  - Checking in the iOS simulator at the end of every epic and regular interim releases: rejected for now because of time and cost.

## ADR-0025 · Extra modules on the server in one crate per package, on top of the tracker engine
**Status:** Accepted · 2026-12-03 (T6.2.1; implements ARCHITECTURE §13, changes no existing decision)

- **Context:**
  - ARCHITECTURE §13 says modules connect to the core with a manifest and routes, but not where they live on the server.
  - According to PRD T4, extra modules are specialised forms of the tracker engine. The first package in PRD M2 is budget and subscription tracking.
- **Decision:**
  - Every module package lives in its own crate. The first is `finance`: budget (T6.2.1) and subscriptions (T6.2.2).
  - The module crate exports its manifest and routes. `app` adds the manifest to `items::ModuleRegistry` and mounts the routes behind `items::modules::gate`.
  - Module objects are objects of kind `module:<key>`. `tracking` carries the numeric part (entries, period, remaining amount). A module crate opens no table of its own unless needed; it works through service interfaces (ADR-0007).
  - A budget category is a tracker in TL, monthly, summing, in the "stay below a limit" direction. Expense entries are entered through the tracker endpoints.
- **Consequences:**
  - A new package means a new crate: the ARCHITECTURE §3 list and the `workspace_layout` test are updated.
  - Entries, periods and the "over the limit" calculation stay in one place. The budget uses the same engine as the general trackers on the "Trackers" screen.
- **Alternatives:**
  - Putting modules inside the `tracking` crate: work such as reminders and subscriptions would bring new dependencies into `tracking`; rejected.
  - Separate tables and calculations for each module: would duplicate the tracker engine; rejected.

## ADR-0026 · No iOS release, unsigned packages; some last and release work brought forward
**Status:** Accepted · 2026-12-04 (owner decision; partly supersedes ADR-0024, narrows ADR-0023)  
**Partly superseded (by ADR-0032)** · 2026-12-12: the item "no iOS-specific work is done" and the items resting on the web (iOS users using the web, web-first development) are superseded: iOS is not distributed, but kept ready to build and distribute. Distribution without stores and without signatures still stands.

- **Context:**
  - The owner decided not to publish on iOS and not to go to the stores.
  - Some work was found valuable enough for the beta and brought forward from the "last" and "release" columns.
- **Decision:**
  - **iOS:** going to the iOS platform is cancelled. The App Store release is on hold, there is no Play Store release. For iOS only an unsigned `.ipa` and a simulator zip keep being built, for trials; no iOS-specific work is done.
  - **Signing:** no code signing (Apple notarization, Windows signing, T7.4.1). Desktop packages are released unsigned. The Tauri update signature (ADR-0023) and the Android APK key continue unchanged.
  - **Work brought forward** (in this order):
    1. T7.3.3 · Template gallery infrastructure (no payments and no public publishing).
    2. T7.2.3 · Review of the in-app calendar against C1 (no external integration).
    3. T4.1.2 · Desktop notifications.
    4. T7.3.1 · Wrapped: weekly, monthly and yearly (OZ2–OZ6).
    5. T7.3.2 · Widgets: an Android home screen widget and the macOS menu bar (no iOS).
    6. T7.4.3 · End-to-end trial of desktop automatic updates with unsigned packages.
  - New native code, packages, permissions and SDKs may be added for this work. When it is done, new `desktop-v*` and `mobile-v*` packages are released.
  - The other `zamanlama:en-son` and `zamanlama:sürüm` work stays in place. Web-first development (ADR-0024) continues.
- **Consequences:**
  - iOS users use the web app; the unsigned IPA is only for trials.
  - Gatekeeper and SmartScreen warnings are permanent for unsigned desktop packages; they are explained in the installation notes.
  - Native changes (notification plugin, tray, Android widget) do not reach installed apps by OTA; a new package is needed.
- **Alternatives:**
  - TestFlight and notarization with the Apple Developer Program: rejected because of the cost and dropping iOS.

## ADR-0027 · App-wide tag filter on the client, with visible object ids
**Status:** Accepted · 2026-12-04 (owner decision: PRD E5–E8)

- **Context:**
  - The owner wanted the tags to sit in a strip at the top of the app and, when selected, to filter tasks, routines, goals, trackers, notebooks, Today and the calendar together (E5, E6).
  - Tags are in the `items` crate. Other modules cannot reach the `item_tags` table with SQL (ADR-0007). Adding a tag filter to every module's list endpoint would mean a separate query through `ItemsService` and separate tests for each.
  - All module responses carry the object (`item.id`) or its id (`task_id`).
- **Decision:**
  - The `items` crate offers a single endpoint: `GET /tags/item-ids?tag_ids=…`. It returns the ids of active objects the caller can see that carry at least one of the selected tags. The tags are limited to those the caller can see too (E2, E3). The existing filter query is reused.
  - On the client the selection is kept in app-wide state and stored on the device (E7). Every screen filters its own list with this set of ids. This is only an interface preference, not a data cache (no conflict with ADR-0003).
  - The id set is refreshed on `item.changed` events and when tags are attached or removed.
- **Consequences:**
  - A new module screen joins the tag filter with a single hook; the module endpoints on the server do not change.
  - The id list can grow; the endpoint applies an upper limit. If the limit is exceeded, the client applies the filter but warns the user.
- **Alternatives:**
  - A `tag_ids` parameter on every module endpoint: filtering on the server carries less data, but needs seven endpoints and seven sets of tests, repeated for every new module; rejected.
  - Entirely on the client, fetching each object's tags separately: the number of requests grows with the number of objects; rejected.


## ADR-0028 · Interface simplification: detail modal in the shell, a single icon family, wide/narrow breakpoints, design skills
**Status:** Accepted · 2026-12-04 (owner decision: PRD `UX1`–`UX7`, `E5`, `E5a`, `E6`, `G7`, `Y6`, `W7`; epic E7.6)  
**Partly superseded (by ADR-0031)** · 2026-12-11: the item "a single icon family: Ionicons" and the detail modal being a centred panel on wide screens are superseded; the vocabulary of meanings, the shell modal opened by address and the other items still stand.  
**Partly superseded (by ADR-0032)** · 2026-12-12: implementation details tied to React Native, route addresses and Reanimated are superseded. The detail staying over the screen it was opened from, the vocabulary of meanings, the breakpoints and reduced motion still stand.

- **Context:**
  - The owner found the interface too text heavy: buttons with text, rule warnings always visible, object details opening on a separate page and a layout that does not use wide screens efficiently.
  - The client shell (`app/(app)/_layout.tsx`) is a `Slot`; details are sibling routes such as `/tasks/[id]`, `/routines/[id]`, `/goals/[id]`, `/trackers/[id]`, `/items/[id]`. Going to a detail makes the screen behind disappear.
  - Details are also opened from different screens such as notifications, search, Today and the calendar. The modal must stay over the screen it was opened from (`UX3`).
  - The client already uses Ionicons from `@expo/vector-icons` in a few places; `react-native-reanimated` is installed.
  - The owner gave two skills for design: Impeccable (general design principles and audits) and transitions.dev (transition animations).
- **Decision:**
  - **Detail modal in the shell:** there is a single detail modal in the shell. The open object is carried in the address as a search parameter (e.g. `?detail=task:<id>`); when the parameter changes the modal opens, when it is removed the modal closes. So the modal stays over whichever screen it was opened from, the address can be shared and the browser's back button closes the modal. Old addresses such as `/tasks/[id]` redirect to the module's screen with this parameter; existing links (notifications, e-mails, desktop links) do not break. Detail components are written as modal content, not screens. A wide centred panel on wide screens, a full-screen window on narrow screens (`UX4`).
  - **A single icon family:** Ionicons. The vocabulary of meanings (`add → add`, `delete → trash-outline`, `settings → settings-outline`, `members → people-outline`…) is in one place, `src/lib/icons.ts`; screens use the meaning, not the icon name. `IconButton` in `packages/ui` requires an accessibility label (`UX1`, ADR-0012). No new icon package is added.
  - **Breakpoints:** the existing `useBreakpoint` is used. The top bar and the wide detail panel are at `md` (768 px) and above, where the sidebar is visible. The notebooks' inner left menu (`Y6`) and the session widgets (`W7`) need three columns to fit; they are at `lg` (1024 px) and above. Below that, today's narrow-screen navigation is kept.
  - **Motion:** transitions.dev recipes are web CSS; since the interface is written in React Native (ADR-0012), the recipes' durations and curves are turned into motion tokens in `packages/ui` and implemented with Reanimated. With the system's "reduce motion" setting, transitions are off (`UX7`).
  - **Design skills:** installed in the project under `.claude/skills/`: `impeccable` (full install with the owner's approval: the closed-source engine, verified by sha256, downloads to `~/.impeccable/bin`; its hooks are in `.claude/settings.local.json`, not in git) and, from transitions.dev, only `transitions-dev` and `transitions-polish`, which make no network calls. `transitions-agent`, `refine-live` and `transitions-ui-generation` were not installed because they go to the network. Versions are pinned in `skills-lock.json`. Every UI task is reviewed against Impeccable's principles; a full audit is done in the last task of E7.6.
- **Consequences:**
  - Detail screens become modal content; a detail's own route stays only as a redirect.
  - A new module object detail joins the modal by adding a kind to the vocabulary.
  - The Impeccable engine is closed source and cannot be read. Updating it is a deliberate act (`npx impeccable install --force`), and the new engine is again verified against the digest in the manifest.
- **Alternatives:**
  - An expo-router stack per module and a `transparentModal` detail route: when arriving by address the list opens behind, but a detail opened from notifications, search or Today takes the user to the module's screen; the modal does not stay over the screen it was opened from. It also changes the file structure of five modules; rejected.
  - A modal kept only in state that does not change the address: the shareable link and the back button are lost (`UX3`); rejected.
  - A second icon package such as Lucide: means a new package and a new native release on mobile; Ionicons covers the needed metaphors; rejected.

## ADR-0029 · Ownership-centred sharing: membership through goals, page membership, ownership transfer, inherited access by role
**Status:** Accepted · 2026-12-06 (owner decision: PRD `N5`, `D8`–`D10`, `R14`, `Y7`, `Y8`, `V2`, `V3`; epic E7.7)

- **Context:**
  - In beta trials, linking a shared task to one's own goal ended with "could not be saved"; a person added to a goal could not see the linked objects; a person added to a note could see the page only together with the whole notebook.
  - Spreading goal members to linked objects combined with linking someone else's object to a goal could open a third person's object to others without its owner's consent.
- **Decision:**
  - **Principle:** only its owner can open an object to others. Linking and moving never open new access for someone who is not the owner.
  - **Linking to a goal (`D8`):** K1 (goal and object have the same owner), K2 (the object's members = the goal's members, no new access), K3 (the owner's or an assignee's own unshared object). The check is in `PermissionService`.
  - **Source of membership:** a membership row carries its source: direct or `via_goal(goal_id)`. The same person can be a member from both sources; access lasts while one of the sources exists. Leaving the goal or removing the link deletes only that goal's source (`D9`). A membership that came through a goal cannot be deleted by hand while the person stays in the goal.
  - **Pending access (`D10`):** if a new member of a goal cannot be added to an object linked with K2 and owned by someone else, a request goes to the object's owner; while the request is pending, the person is not shown the object, as V9 requires, only the goal's total percentage.
  - **Page membership and placement (`Y7`, `Y8`):** a page gets its own members (added to V2). Its place in a non-owner's notebook is a personal placement (user, page, notebook); it does not enter the access calculation. A move by the owner changes access and goes through the V7/V8 flow.
  - **Inheritance by role (`V3`):** page permissions that come through a link follow the role on the object: owner and assignee edit, watcher views. The real-time channel also connects read-only.
  - **Routine–tracker link (`R14`):** made only with the same owner and the same members; member changes are mirrored on both sides. The entry is written idempotently in the tracker module through the routine module's outbox event (ADR-0007).
  - **Ownership transfer (`N5`):** direct, without approval; only to an existing member. The former owner becomes an assignee. Access is recomputed (V8).
- **Consequences:**
  - In the `access` crate the membership source and the new conditions are guarded with proptest; the V1–V13 tests grow.
  - Migrations are backward compatible: existing memberships count as "direct".
- **Alternatives:**
  - Automatically adding the object's owner as a watcher to the goal of whoever links someone else's object: in the opposite direction (goal members spreading to the object) it opened access without the owner's consent; rejected.
  - Showing shared pages in a separate "Shared with me" section: the owner wanted the note to sit in the user's own notebook structure; rejected.

## ADR-0030 · The client stays on Expo/React Native; moving to GPUI is shelved
**Status:** Accepted · 2026-12-06 (owner decision)  
**Superseded (by ADR-0032)** · 2026-12-12: the client does not stay on Expo/React Native. The reason that GPUI has no mobile support still holds; the chosen tool is Slint, not GPUI.

- **Context:** the owner asked about moving the client entirely to Rust (GPUI) and reaching the web, mobile and desktop with one language. Research (2026-12): GPUI is mature only on the desktop (crates.io 0.2.x); web support is experimental, there is no mobile support and no screen reader support in the published version. Discord is rewriting its desktop app with GPUI and uses a native interface on mobile. A shared rich text editor is not ready in Rust.
- **Decision:** the client stays on a single Expo/React Native code base (web, mobile; Tauri on the desktop). After the product is finished, a short GPUI trial for the desktop may be considered; the web and mobile decision is reopened in mid-2027 at the earliest.
- **Consequences:** the feedback work (E7.7) is done on one code base, verified on the web and delivered to installed apps by OTA.

## ADR-0031 · Design language 1.0: tokens, embedded fonts, react-native-svg icons, right-hand detail panel
**Status:** Accepted · 2026-12-11 (owner decision: PRD `UX1`, `UX3`, `UX6`, `UX8`, `UX14`, `UX15`, `G3a`, `H7`; epic E7.8). Replaces the icon and detail panel items of ADR-0028.  
**Partly superseded (by ADR-0032)** · 2026-12-12: the implementation items (`tokens.ts`, `@expo-google-fonts`, `react-native-svg`, `data-theme`) are superseded. Design language 1.0, embedded fonts, our own icon set, the right-hand detail panel and "the PRD wins in a conflict" still stand.

- **Context:**
  - The owner is turning the app's look into the "Routune design language 1.0" package (`design/`: tokens, screens, component states). The package is a reference, not working code; values are taken exactly.
  - The styling system is NativeWind and the `packages/ui` tokens (ADR-0017). Colors are bound to the theme through `--color-*` variables; mobile does not read CSS files.
  - The design uses its own line icons; ADR-0028 had chosen Ionicons as the single icon family.
  - In some places the design contradicts the PRD (a task from a single line, a list view, actions visible on hover, a promise of offline saving).
- **Decision:**
  - **Tokens** are moved exactly from the `design/tokens` values to `packages/ui/src/tokens.ts`; that stays the single source. Day is the light theme, Evening the dark one. On the web the active theme is also marked with `<html data-theme="aksam">`. Old color names point to the new roles during the transition and are removed at the end of E7.8 (expand → migrate → contract).
  - **Fonts** (Bricolage Grotesque, Figtree, Newsreader) come embedded in the app with the `@expo-google-fonts` packages; they are not loaded from Google's servers (the user's IP address does not go to a third party). These packages contain no native code.
  - **Icons** are the design language's set and are drawn with `react-native-svg`. The vocabulary of meanings stays in `src/lib/icons.ts`; screens use the meaning, not the icon name, and icon buttons require an accessibility label.
  - **Detail panel:** opens from the right on wide screens, full screen on narrow screens (`UX3`). Opening by address parameter (ADR-0028) stays the same.
  - **In a conflict the PRD wins** (`UX14`): no task from a single line (`G2`, `H7`), kanban only (`G7`), hover only changes the look (ADR-0012), no promise of offline saving (ADR-0003).
- **Consequences:**
  - `react-native-svg` is a new native package. The mobile fingerprint (`runtimeVersion.policy: fingerprint`) changes; installed mobile apps do not get OTA updates from this point on, keep working with the old version, and the new look reaches them with the next `mobile-v*` release (ADR-0024, at the end). Web and desktop are current with every deploy.
  - Design pieces that need the data model (priority, "X times a week", best streak, paused routines, new tracker types, focus note, a task block in the notebook) are not in the scope of this ADR; each becomes separate work with the owner's approval.
  - *(2026-12-12, owner decision)* Three pieces later added to this list were opened: the last-7-days strip on the routine card (`R15`), a "completed" state for goals (`D11`), choosing a goal while creating (`D12`). The others stay closed.
- **Alternatives:**
  - Turning the design icons into an icon font: would need no native package, but the owner chose to have the icons drawn exactly; rejected.
  - Importing `tokens.css` directly: does not work on mobile and breaks the single-source principle; rejected.
  - Loading fonts from the Google Fonts CDN: requests to a third party and a privacy risk; rejected.

## ADR-0032 · The client entirely in Rust + Slint; the web is frozen
**Status:** Accepted · 2026-12-12 (owner decision; epics E8.1–E8.9). Settled after the spike results in T8.1.6 (#678) ([report](F8-SPIKE-RAPORU.md)). The Windows package and Narrator trials had not been done at the time of approval; #674 and #676 stayed open for them.

- **Context:**
  - Today's client is Expo/React Native: it runs in the browser on the web and in Tauri's WebView on the desktop; on mobile only the page editor is in a WebView. On the desktop about 470 MB of memory was measured while idle (0.2.0, macOS, all processes, one measurement).
  - The owner wants to leave the client that rests on a WebView and a browser engine and to have an app that runs in one language with low CPU and memory. As a long-term investment, they accept writing the missing pieces (e.g. the editor) ourselves.
  - ADR-0002 and ADR-0030 had ruled out a pure Rust interface because of mobile maturity. Slint 1.19 (2026-11) runs on Android and iOS; the remaining risks are tried with spikes.
- **Decision:**
  - **Tool:** the client is rewritten with Rust and Slint. WebView, Electron and Chromium are not used.
  - **Platforms:** macOS, Windows, Android and iOS. **Linux is out of scope**; no new Linux package is released. iOS is not distributed but kept ready to build and distribute; no work that needs a paid Apple account is done.
  - **Web:** no new development, no new release. The last version in production stays open for installed users and e-mail links until T8.9.6 (#752). If a critical bug or vulnerability turns up, an exception is put to the owner.
  - **Move:** the old client stays in the repository until the new one reaches feature parity (T8.9.2) and is then removed (T8.9.7). During this time the server endpoints and page documents stay compatible with both clients.
  - **Editor:** no ready-made rich text editor is used. Our own editor is written on the `yrs` document; existing pages and `/collab` are used as they are. The text layout library is chosen in T8.1.3.
  - **Resource use:** low CPU and memory is the goal. There is no numeric pass criterion and no separate measurement effort (owner decision). For Windows the criterion is that the release builds and runs; where needed the owner tries it on a real Windows computer.
  - **Updates:** the interface is now compiled code; it cannot be sent by OTA. Every change needs a new package.
  - **Structure:** a `client/` Cargo workspace separate from the server and a shared contract crate used by both sides (ARCHITECTURE §3.2).
- **Slint licence:**
  - Slint is offered under three licences: GPLv3, royalty-free (Royalty-free 2.0) and commercial. The royalty-free licence is used.
  - **Attribution is required:** either the `AboutSlint` component on an "About" screen reached from the app's top menu, or a Slint badge on a public page. Since the web will close, `AboutSlint` is chosen (T8.4.5). This component must be in the first distributed package too.
  - It cannot be used in embedded systems, Slint cannot be distributed on its own and the app cannot expose the Slint API. If user plugins are considered later, this limit must be taken into account.
- **Consequences:**
  - One language: server and client share the same DTOs; TypeScript generation goes away.
  - The price: all screens are rewritten. The ready-made pieces of the React ecosystem (editor, drag and drop, OTA) are lost.
  - The e-mail verification, password reset and legal text addresses rest on the web app; before the web closes they move to small pages served by the server (T8.9.1).
  - Embedded players (`Y4`) need a WebView; they are not played inside the app but become a card that opens in the browser or its own app when tapped (owner decision, 2026-12-12).
- **Records affected:**

  | ADR | Status |
  |---|---|
  | 0017, 0030 | Superseded |
  | 0002, 0005, 0012, 0018, 0019, 0020, 0023, 0024, 0026, 0028, 0031 | Partly superseded; the part that still stands is written in each record |
  | 0016, 0021 | Still stand. The web cookie and the `web` container go away in T8.9.5–T8.9.6 |
  | 0003, 0007, 0027 | Still stand; the new client follows them too |

- **Alternatives:**
  - **egui:** works in immediate mode; drawing the design language exactly, rich text and accessibility would take a lot of work. Ruled out because its mobile support was found weak.
  - **iced:** strong on the desktop, but has no official, mature support for Android and iOS; ruled out.
  - **Flutter:** mature on mobile, but its language is Dart and it carries its own engine. It would make us rewrite the whole client without meeting the one-language goal; the gain was found insufficient.
  - **GPUI:** no mobile support (ADR-0030).
  - **Staying with today's client:** the cheapest path; the owner rejected it because the WebView's memory load would be permanent.

## ADR-0033 · The new client's platform base: Slint 1.19, winit and Skia
**Status:** Accepted · 2026-12-12 (result of spike T8.1.2; owner approval T8.1.6)

- **Context:** ADR-0032 moves the client to Slint. We had to try that one code base builds and runs on four platforms, and which renderer to use. The trial app (`spikes/slint`): sign-in, a 500-row task list from the server, Day/Evening theme.
- **Result:**

  | Platform | Build | Run | Idle CPU |
  |---|---|---|---|
  | macOS (arm64) | Passed | Passed | 0.01 s of CPU time in 30 seconds |
  | iOS (simulator, iOS 27) | Passed, no Xcode project needed | Passed; the on-screen keyboard does not cover fields | 0% |
  | Android (arm64 emulator) | Passed, no Gradle needed | Passed; the on-screen keyboard does not cover fields | 0% |
  | Windows (x64) | Passed (CI) | To be tried on the owner's computer | To be looked at in the same trial |

- **Renderers:**

  | | Skia | FemtoVG | Software |
  |---|---|---|---|
  | Platforms | All four; the only option on Android | macOS, Windows, iOS | macOS, Windows, iOS |
  | Build | Downloads a prebuilt binary. With the static CRT on Windows and with an old NDK on Android there is no prebuilt binary and the build breaks or takes very long | No extra dependency | No extra dependency |
  | Look (macOS, 500 rows) | Correct | No visible difference | No visible difference |
  | Memory footprint (macOS, one measurement) | 123 MB | 145 MB | 108 MB |

- **Decision:**
  - **Skia** is the default renderer on every platform: Android gives no other option anyway, and a single renderer reduces the risk of differences between platforms.
  - **The software renderer** is shipped as a fallback on the desktop (for computers with problematic graphics drivers).
  - The window layer is winit on the desktop and iOS, `android-activity` on Android (NativeActivity).
  - TLS uses `rustls` + `ring` with embedded root certificates; the operating system verifier needs extra JNI setup on Android.
  - The Android build uses **NDK r30**; the Windows build uses the dynamic CRT.
- **Known gaps:**
  - The Windows package needs the Visual C++ runtime library; the installer in T8.9.3 must include it.
  - Slint 1.19's Android back end has no screen reader support; handled in T8.1.4.
  - App size: the macOS binary is 22 MB (all three renderers), Windows 29 MB, the Android APK 18 MB.
- **Alternatives:**
  - **FemtoVG as default:** easy to build, but missing on Android; we would have to live with two different renderers.
  - **Software renderer only:** uses the least memory, but in a large window and in animations the load falls on the CPU; not chosen as default.

## ADR-0034 · Editor: `yrs` document, `parley` layout, Slint `Text` drawing
**Status:** Accepted · 2026-12-12 (result of spike T8.1.3; owner approval T8.1.6)

- **Context:** Slint has no ready-made rich text editing component (`StyledText` in 1.19 only displays). ADR-0032 chose to write our own editor; whether that is possible was the biggest risk of the move.
- **Tried:** an editor in `spikes/slint` with paragraphs, headings, bold/italic, bullet and to-do lists, selection, undo and a `/collab` connection.
- **Result: feasible.**
  - **Concurrent editing:** Slint and today's web editor typed into the same heading on the same page at the same time. With typing only, 700 of 700 letters were kept; with typing and Enter together, 696 of 696. In trials mixing deletion, formats, lists and undo, both sides' documents came out exactly the same.
  - **Unknown content:** tables and link cards, unrecognised blocks, inline nodes, attributes and formats are kept (200 random scenarios + 79 two-editor scenarios, automated tests).
  - **Typing latency:** on a 10,000-word page, document + layout + screen model per key: median 2.3–3.1 ms, worst 4.2 ms (macOS, release). Until drawn on screen: median 7.3 ms, worst 12.3 ms (FemtoVG; Skia gives no frame notifications on macOS, so it could not be measured).
- **Decision:**
  - **Layout is done with `parley`.** Slint 1.19 uses the same library and font collection internally. Every line piece is an ordinary Slint `Text` element placed at the position `parley` gives; we have no drawing code of our own.
  - **Fonts must be embedded.** With the system font the two sides chose different optical sizes and pieces overlapped; with embedded Figtree they fitted exactly. The design language already wants embedded fonts (ADR-0031).
  - **Input comes through a hidden `TextInput`:** it carries the plain text of the focused block; keyboard, IME and autocorrect come through it, and the difference is applied to the document.
  - Only visible blocks are on screen; only changed blocks are measured again.
- **To watch out for in the implementation:**
  - A `yrs` node reference is not carried beyond an update; the node id is stored. Looking at a remotely deleted node through an old reference caused a crash in the spike.
  - In Yjs an element's type does not change. Turning a paragraph into a heading or a list copies the element and replaces it with a new one; letters someone else types into the same paragraph **at that very moment** can be lost. It is a limit of the method; not tried separately in today's editor.
  - `parley` and Slint's font interface (`unstable-fontique-012`) are not considered stable; they are updated together when Slint is upgraded.
- **Remaining work:** the tasks in E8.6 and their sizes are realistic. Not in the spike: table editing, the "/" menu, rich clipboard (plain text works), embedded content, drawing live cursors, block structure for the screen reader, right-to-left languages. The two most uncertain are tables (T8.6.5) and the mobile editor (T8.6.8).
- **Alternatives:**

  | Option | Assessment |
  |---|---|
  | One `TextInput` per block | Keyboard and accessibility come ready; but bold/italic cannot mix in one field and there is no selection across blocks. Ruled out. |
  | `parley` + our own drawing (to an image) | Gives full control; glyph drawing, memory and sharpness become our job. Not needed. |
  | `cosmic-text` | Mature and has its own editor piece; but needs a separate font system and our own drawing, and its measurements do not match Slint's. Not tried; ruled out from its documentation. |

## ADR-0035 · Mobile text input and accessibility: gaps and bridges
**Status:** Accepted · 2026-12-12 (result of spike T8.1.4; owner approval T8.1.6)

- **Context:** Slint manages text fields and the keyboard itself. We had to try whether the standard fields and our own editor (ADR-0034) are good enough on a phone.
- **Trial setup:** Android 17 emulator (Gboard, English), iOS 27 simulator (Turkish Q keyboard), macOS. No real phone was tried.
- **Result:**

  | | Android, Slint field | Android, editor | iOS, Slint field | iOS, editor |
  |---|---|---|---|---|
  | Turkish characters | Displayed correctly; "ç" typed by long-pressing a key, a Turkish keyboard not tried | Same | Works | Works |
  | Suggestion bar | Works | Works | None | None |
  | Autocorrect | Not tried separately (same path) | Works | None | None |
  | Selection, handles, menu on long press | Works (the platform's own) | Works (drawn by us) | None | Works (drawn by us) |
  | Copy / paste | The menu appears; pasting not tried separately | Works | No menu | Works, across blocks too |
  | The focused field stays above the keyboard | Yes | Yes | Yes | Yes |

- **Screen reader:**

  | Platform | Status |
  |---|---|
  | Android, TalkBack | **Unusable.** Slint 1.19.1 gives no accessibility tree on Android; the system sees only an empty view. |
  | macOS, VoiceOver | The element tree is correct: button names, selected states, list rows, the text field. Spoken navigation with VoiceOver itself was not tried. |
  | iOS, VoiceOver | The adapter is in the build; not tried because the simulator has no VoiceOver. |
  | Windows, Narrator | To be tried on the owner's computer. |

- **Decision:**
  - **We draw the editor's selection handles and the Cut/Copy/Paste menu ourselves.** The platform's menu opens only over the focused `TextInput`; in the editor that field is hidden. The same code runs on Android and iOS.
  - **A single mapping state is kept between the keyboard and the document:** the text the keyboard sees, the composed (not yet committed) part and the cursor are considered together. In the first version text and cursor were sent separately and on Android the cursor slipped to the wrong place after Enter. The new version is guarded by an automated test.
  - **Without TalkBack support the Android release does not meet the accessibility condition (`UX1`).** Upstream is awaited first: [slint-ui/slint#14976](https://github.com/slint-ui/slint/pull/14976) contains a working implementation and is under review. If it does not arrive before T8.9, that change is taken into our own copy of Slint.
  - **On iOS, suggestions and correction** need `UITextInput`: [rust-windowing/winit#4595](https://github.com/rust-windowing/winit/pull/4595). Since iOS is not distributed, it is not a blocker; we wait.
- **Bridges we will write:** the editor's handles and menu (in the spike, brought to product quality in T8.6.8); giving every editor block to the screen reader as a separate element (today only the focused block is visible); a Slint patch for TalkBack if needed.
- **To watch out for in the implementation:**
  - If the hidden field is clipped completely, Slint takes focus back; a visible part of the field must remain, and only the cursor may be outside the clip.
  - Icons are drawn with SVG, not font characters: "☑" came out as an empty box on Android. The code font is embedded too.
  - Known open upstream bugs: Enter sometimes being lost ([slint-ui/slint#15368](https://github.com/slint-ui/slint/issues/15368)), SwiftKey problems ([slint-ui/slint#9240](https://github.com/slint-ui/slint/issues/9240)), the keyboard closing and reopening when the field changes ([slint-ui/slint#14968](https://github.com/slint-ui/slint/issues/14968)).
- **Alternative:** placing native platform components (Android `EditText`, iOS `UITextView`) over the Slint window for text fields. It closes all these gaps but brings code specific to two platforms and mismatches in layering and scrolling; not needed while upstream progresses.

## ADR-0036 · Kanban, long lists and motion in Slint
**Status:** Accepted · 2026-12-12 (result of spike T8.1.5; owner approval T8.1.6)

- **Context:** kanban drag and drop (`G6`), lists of thousands of rows and short transitions (`UX7`) were done in the old client with Gesture Handler and Reanimated (ADR-0018). Slint has no ready-made board.
- **Tried:** 1,000 tasks from the server, four columns; `spikes/slint`, the "Board" tab.
- **Result: feasible.**
  - **Moving:** worked between columns with the mouse (macOS) and by holding (iOS simulator, Android emulator); on Android it was also tried within a column. Holding at the edge makes the column and the board scroll by themselves. The new order is written to the server; on error the server's order is restored (the error path was not tried).
  - **No conflict with scrolling:** a quick swipe scrolls, holding for about 250 ms lifts the card.
  - **Idle:** after moving, 0.03 s of CPU time in 20 seconds on macOS, 0–0.01 s on Android, 0 s in 15 seconds in the iOS simulator.

  | Scrolling 1,000 cards | Result |
  |---|---|
  | macOS, FemtoVG | Drawing commands per frame median 0.57 ms, 99th percentile 1.38 ms, worst 2.16 ms (GPU time not included) |
  | macOS, Skia | Frame time could not be measured (no notification); 1.65 s of CPU in 5 seconds (FemtoVG 0.73 s) |
  | Android emulator, flinging | 61 frames/s |
  | Android emulator, finger held down | **32–38 frames/s**; more than half of the frames 33 ms. Android's Settings app gets 61 frames/s on the same emulator |
  | iOS simulator | Smooth to the eye, not measured |

- **Decision:**
  - Target and order calculations are pure Rust functions independent of Slint; it is tested that over 500 random moves no card is lost and the right neighbour goes to the server.
  - Every column has a fixed number of card elements; scrolling only changes which card they show. The column's area, not the card, follows the press; otherwise dragging breaks when the card leaves the screen.
  - **Two nested `Flickable`s are not used.** Slint 1.19.1 delays the press by 100 ms in each; on the board a quick vertical swipe counted as a tap and opened the card. We handle the horizontal swipe ourselves and the board snaps to a column.
  - There is always a way to move without dragging: "Move to column" in the card detail (`UX1`).
  - Transitions are 170–240 ms and turned off with a single "reduce motion" flag. Slint respects the system setting in its own scrolling; passing it to our animations is T8.3's job.
- **Open risk:** frames are dropped on Android while a finger is down. Since the same happens in a plain list and CPU per frame stays around 2.5 ms, the cause is frame timing, not drawing load. The first remedy I found (keeping an animation running while pressed) did not help. Whether it is specific to the emulator cannot be known without measuring on **a real phone**; if it happens there, it is reported upstream and the Android loop needs a patch.
- **Constraint:** cards have a fixed height. Variable heights need a height table as in the editor.

## ADR-0037 · Deploy: the images are built on the server
**Status:** Accepted · 2026-12-18 (the owner's choice; changes the "Deploy" item of ADR-0021, T8.2.20)

- **Context:**
  - The server and web images were built in GitHub Actions and copied over SSH to the VDS. Copying them from GitHub's machines to Turkey took 25–40 minutes per deploy; building took a few minutes.
  - Measured on 2026-12-18, the VDS downloads at 35–180 KB/s from most hosts abroad (GitHub, Fastly: crates.io and Debian, Hetzner, Google); only Cloudflare (npm included) is fast. The link, not GitHub, is the bottleneck, so what crosses it on every deploy has to be small.
  - Since T8.2.19, a merge that touches only the new client deploys nothing, but server changes still waited that long.
- **Decision:**
  - `deploy.yml` copies only the small files (Compose, Caddy, scripts, the old client's OTA bundles) and runs `/opt/routune/build.sh <commit>` over SSH.
  - `build.sh` fetches that commit of the public repository into `/opt/routune/src` (no credentials on the server), builds the images with Docker there and calls `deploy.sh`. Rollout, the health check, the `current` tag and keeping the last 3 versions are unchanged.
  - Each image carries the commit it was built from (label `routune.commit`). If none of an image's inputs changed since that commit, `current` is tagged again instead of being rebuilt; in practice the frozen web is never rebuilt.
  - The build cache (Cargo dependencies and target, layers) stays on the server and is capped at 15 GB.
- **Consequences:**
  - A deploy takes minutes instead of half an hour. The first build on the server, and the first after a Rust or Node base image change, is slow (it downloads over the slow link); the cache is filled once by hand before the switch.
  - The old mobile app's OTA bundles are exported and copied only when the old client changed.
  - The server spends CPU and memory on the Rust build for a few minutes per deploy (4 cores, 6 GB). The running containers keep serving during the build. The host has no swap, so the Rust build runs 2 compiler jobs (`BUILD_JOBS`) to leave memory to the services.
  - If the repository becomes private, the server needs a read-only deploy key.
- **Alternatives:**
  - Building on the owner's Mac runner and uploading from there: the upload is fast, but the server is amd64 and the Mac arm64, so the images would be cross-built under emulation, and deploys would stop whenever the Mac is off.
  - Pushing to a registry (GHCR) and pulling on the server: the download from GitHub's registry to Turkey has the same distance problem, and the server needs a token.
