# Routune client (Rust + Slint)

One code base for macOS, Windows, Android and iOS (ADR-0032). A Cargo workspace separate from the server. Architecture: [ARCHITECTURE](../docs/ARCHITECTURE.md) §3.2 and §4.

## Crates

| Folder | Package | Contents | Crates it may use |
|---|---|---|---|
| `crates/core` | `client-core` | Session, HTTP, `/ws`, state, language, preferences; does not depend on Slint | the server's `contracts` crate |
| `crates/ui` | `client-ui` | Design system and **all** `.slint` files; the theme is generated from `design/tokens` | none |
| `crates/platform` | `client-platform` | Operating system services | `core` |
| `crates/testing` | `client-testing` | Test tools; only in `dev-dependencies`, any crate may use it | `core` |
| `crates/editor` | `client-editor` | Rich text editor | `core`, `ui` |
| `crates/features/*` | `feature-*` | One crate per feature | `core`, `ui` |
| `crates/app` | `client-app` | Shell, navigation, entry points (`routune`) | all |

Packages take the `client-` prefix because a dependency named `core` shadows Rust's own `core` library.

Request, response and `/ws` types are shared with the server ([`server/crates/contracts`](../server/crates/contracts)); they are not rewritten in the client but used through `client_core::contracts`. No other server crate is used.

The rules are guarded by `crates/app/tests/workspace_layout.rs`: dependency direction, features not reaching each other, where `unsafe` and `target_os` are used, the same format and lint settings as the server.

## Requests to the server (`client_core::api`)

- Reading is `Api::get`, changing is `Api::submit`. `submit` needs a `Submission`; the idempotency key comes from it, so a change cannot be sent without a key. A `Submission` is kept as long as the form or button lives.
- Every error is an `ApiError`. The screen picks its text by `failure`; `message` is English and for developers.
- 401 is not handled: `Session` becomes `Ended` by itself and the shell returns to the sign-in screen through `Session::subscribe`.
- Only the method, the first segment of the path, the status and the duration go to the log. Do not log `contracts` types with `Debug`; they may contain passwords and tokens.
- The platform-dependent TLS setting is chosen with `Platform` (`client_platform::current()`).

## Connection and live events (`client_core::connection`)

- `Connection::state` decides the screen: `Blocked` is "No connection", `Reconnecting` is the lock layer (`BP1`, `BP2`).
- `Connection::notices`: `Event` refreshes the related data, `RefreshAll` everything; on `AccessLost` the screen of that object closes (`V10`).
- For an open object first `watch(Channel::Item(id))`, then request the data; drop the returned `Watch` when the screen closes. After sign-in the user's own channel (`Channel::User`) must be watched too.
- Tests shorten durations with `Timing`; examples with real sockets are in `crates/core/tests/connection.rs`.
- The most detailed level of the `log` crate is compiled out: the WebSocket library writes the token there.

## Server data (`client_core::state`, `client_ui::rows`)

```rust
// A query is written once, as a function; every screen uses the same one.
fn task(id: Uuid) -> Query<Task> {
    Query::new(format!("/tasks/{id}")).about(Topic::Item(id))
}

let mut observer = store.observe(&task(id));      // may be called on the UI thread
slint::spawn_local(async move {
    while observer.changed().await {              // `false`: the session changed, the screen closes
        let snapshot = observer.snapshot();       // data + loading, ready, refreshing, failed
        rows.set(/* (key, row) */);
    }
})?;
```

- A screen does not keep data; it holds the `Observer` while it is open and drops it when it closes. Everyone asking for the same query shares one request. Data nobody uses is deleted after 1 minute; everything is deleted at once when the session changes.
- `Topic` says what the data is about: a `/ws` event and our own changes refresh the queries on the same topic. For a new kind of data the live channel does not announce, a value is added to `Topic`. The content of a single object always carries `Topic::Item(id)`; it is deleted through it when access is lost (`V10`).
- A change is sent with `store.submit(&mut submission, Mutation::new(change).edit(&query, …).affects([topic]))`. `edit` shows the result at once and is undone on error. The edit is applied again to newly arriving responses, so it writes the result ("done = yes"), not the difference ("toggle", "add one").
- The shell calls `set_visible(false)` when the window is hidden and when the app goes to the background; data is not refreshed while hidden.
- Lists are shown with `Rows`: the whole new list is given, only the differences are passed to Slint. The key is the object's identity, not its position.
- The `session.timer` event, which carries its own state, does not refresh queries; the session feature takes it from `Connection::notices`.

## Operating system events (`client_platform::system`)

- After starting the connection the shell calls `system::follow(&connection)` once on the main thread. Other listeners are added with `system::listen` (such as the theme). Network changes, waking from sleep (desktop) and returning to the foreground (mobile) are passed to the connection; the connection is checked at once.
- The system reports the events; there is no polling and no timer (`BP5`). If registration fails the app keeps running and notices a drop through ping.
- Android needs the `ACCESS_NETWORK_STATE` permission for this; the user is not asked. The listener is `java/SystemEvents.java`: `build.rs` compiles it and it is loaded from inside the library. Building `client-platform` for Android therefore needs a JDK and the SDK (Slint does too).
- On Windows "network available" means there is an outgoing route; virtual machine networks do not count.

## Keeping the session (`client_platform::session`)

- At start the shell calls `keep(session, TokenStore::default())` once: it brings back the last session, then stores every sign-in and deletes it when the session ends. Once it returns, the first screen can be chosen.
- Store: Keychain on macOS and iOS, Credential Manager on Windows, a file encrypted with a Keystore key on Android. If the store does not work the token is written nowhere; the session lasts until the app closes.
- Windows can report a write or delete done while the same entry is being read as "successful" and lose it (T8.2.16). That is why the store is reached only through `SecureStore`: it queues calls and verifies every change by reading it back.
- No call opens a system window. Calls may be slow; they are not made on the UI thread.
- **macOS:** an entry is bound to the signature of the build that wrote it. Without a paid Apple identity every new version counts as "another app": it cannot read the entry of the previous version or of the old desktop app, and the user signs in again once. Decision in T8.8.4.
- **Windows:** the old desktop app's session is taken over.

## Design values and theme (`Theme`, `client_core::theme`)

- Colors, font sizes, spacing, corners, shadows and durations are in one place: [`design/tokens/tokens.css`](../design/tokens/tokens.css). The build (`crates/ui/build_theme.rs`) generates `Theme` from them; the names are the same. A new value is added there; no number or color is written into a screen. An unknown value stops the build.
- In `.slint`: `import { Theme } from "theme.slint";`, then `Theme.ink`, `Theme.space-4`, `Theme.shadow-card.blur`. Two-layer shadows and focus rings are split into `-1` and `-2`. The generated file is inside `target`; the editor's Slint plugin may not find it.
- **Fonts** are in `crates/ui/fonts` and embedded in the program: Bricolage Grotesque for headings, Figtree for text (default), Newsreader for the notebook, JetBrains Mono for code. Their names come from `Theme.font-*`. All are OFL licensed; the licence text is next to them. A new weight is added to `components/text.slint` together with its file. Emoji and ₺ (missing from Figtree) come from the system; Windows shows the country code instead of flag emoji.
- Slint cuts letters that go outside the line. Newsreader's own line is too low for "İ" and "Ğ"; notebook text gets `line-height-factor: 1.7` (the design's value). `crates/ui/tests/fonts.rs` checks that every letter fits in the design's lines.
- **Icons** are in `icons.slint`: `Icon { icon: Icons.delete; }`. A screen asks for a meaning, not a drawing; a meaning that does not exist does not compile. `Icon` is invisible to the screen reader; the button around it carries the label (`UX1`). A new icon is an SVG path on a 24 × 24 grid with a 1.8 stroke; `crates/ui/tests/icons.rs` checks that the drawing stays on the grid.
- **Components** are in `components/`: `AppText` and `LabelText`, `Button`, `IconButton`, `TextField`, `Card` and `CardButton`, `TagChip` and `TagButton`, `Avatar`, `Checkbox`, `Switch`, `Tabs`, `EmptyState`, `InlineWarning`. Slint's own `Text` is not used in screens; `AppText` gives the line height.
- Everything that can be pressed derives from `Pressable`: mouse, touch, Space and Enter, the screen reader action and the focus ring are there. On mobile the touch area of something drawn small grows to 44 pt; leave room between neighbouring buttons accordingly. `IconButton`'s `label` is mandatory; a test breaks if it is missing (`UX1`).
- `Checkbox`, `Switch` and `Tabs` do not change their value themselves: they report the request through `toggled` or `selected`, and the owner writes the value.
- **Layers** (`components/layers.slint`): `Dialog` (full screen or a bottom sheet on a narrow screen, `narrow`), `ConfirmDialog` (focus starts on "Cancel"), `DetailPanel` (on the right, full screen on a narrow screen), `Drawer` (on the left). The menu is `Menu` and `MenuButton` (`menu.slint`). The owner opens them with `show()`; Esc, the Android back key and tapping outside close them, and focus returns to the element that opened them. A new layer derives from `Layer` and does not rewrite these.
- **Pickers**: `DateField` (`date-field.slint`; puts separators between typed digits, has a calendar), `TimeField` (hour and minute separate), `Select` (a field or a `chip`; a list longer than 10 gets a search), `PeoplePicker` (searchable, multiple choice), `ColorPicker` and `ColorMenu`. The `unfinished` property of the date and time fields says that what is typed is not a valid value yet: a form is not saved in that state. `Select`, `PeoplePicker` and the color pickers do not change the value themselves; they report what is asked for. Lists produce only the visible rows with `ChoiceList` (the `ListView` of `std-widgets` does not know the theme); pop-up surfaces are inside `Popover`.
- **The pickers' calculations** (format, calendar, search, color names) are in `client-core`; `slint/values.slint` asks for them and `crates/app/src/values.rs` connects them. Tests with sample windows use the same calculations through `client_testing::core`.
- **Charts** (`charts.slint`): `HeatMap` (a period in columns of seven, Monday first; scrolls to today when narrow; with `interactive` a day is picked with the pointer or the arrow keys), `WeekStrip` (the last seven days), `ProgressRing`, `ProgressBar`, `Pips` and `BarChart`. They draw what they are given: levels, shares and the grid's days come from `client_core::charts`, all texts from the screen. States differ in shape and lightness, not only in hue (a full day has a mark, a day without an occurrence an outline or a dash, a missing value a dot); `crates/ui/tests/charts.rs` checks this in grey. Every square, bar and indicator carries its value as text for the screen reader (`label`, `value-text`).
- **Hint:** `IconButton` shows its own `label` and its `shortcut` if it has one (400 ms with the mouse, long press on touch, keyboard focus). Nothing separate is written.
- **Notification:** `client_ui::toasts::Toasts::show(Toast::done("…").action("Undo", …))`. It stays 5 seconds, at most three are visible, it waits while the pointer is over it.
- The last element of the window is `Foreground`: it draws notifications and the hint and writes the window's measurements to `Screen`. Layers read the notch margin and the keyboard from `Screen`; the space the keyboard takes is found from its position, not its size, because iOS does not reset the size of a keyboard it has hidden.
- **Text size** (`UX1`): every `Theme.text-*` and `Theme.leading-*` is multiplied by `Appearance.text-scale`, which `crates/app/src/text_size.rs` sets from the size Slint reads from the system (iOS Dynamic Type, Android font size, Windows text size; macOS has none) and keeps current. The scale stays between 0.85 and 2. Something with a fixed height that holds text grows with it (`max(design height, Theme.leading-* + padding)`); a size written in pixels in a `.slint` file is multiplied by the scale. `large-text-pickers.png` shows the pickers at 2; `components.rs` measures that controls grow.
- **Keyboard and focus** (`UX1`): every sample window's test calls `ui::tab_order`, `ui::out_of_keyboard_reach` and `ui::against_reading_order` from `client-testing`: everything usable is reached with Tab, in the order the page is read, and Shift+Tab goes the same way back. A list, a tab bar or a grid is one stop; the arrow keys move inside it. A new screen's test does the same.
- **Reduce motion** (`UX7`): `animate` blocks are skipped automatically while the setting is on. Slint reads the setting itself on Windows and Android; on macOS and iOS `client_platform::motion` reports it.
- **Gallery** (T8.3.8): `cargo run -p client-app -- --gallery` opens every component in every state; switches at the top change the look (system, day, evening), the text size (0.85 to 2), touch and the disabled and loading states. It replaces the old `dev/components` screen. Only debug builds have it: `build.rs` compiles `slint/dev.slint` (the application and `slint/gallery/gallery.slint`) instead of `slint/app.slint`, and `client_ui::gallery` and `client_app::gallery` are `#[cfg(debug_assertions)]`. The Windows CI job checks that the release build does not contain it. A new component is also added to the gallery; `crates/app/tests/gallery.rs` lists what each page must have.
- A new component is added to `crates/ui/tests/components.slint` and to the list in `components.rs`. The test puts it into every state with real events and draws it into the `states-*.png` table; the columns are: normal, hovered, pressed, keyboard focus, disabled, loading.
- Colors such as `Theme.bg` change by themselves when the theme changes. Slint's ready-made components (`std-widgets`) do not know these colors and follow the system rather than the chosen theme; they are not used in screens.
- **System bars** (`UX8`, T8.3.9): a chosen Gündüz or Akşam also reaches what the system draws: `crates/app/src/system_bars.rs` sets the title bar on macOS and Windows (winit `set_theme`) and the status bar on iOS (`set_preferred_status_bar_style`), through Slint's `unstable-winit-030` access to the winit window. With "Sistem" nothing is forced, so the system's current look is followed. Android needs nothing: Slint colors its bar icons by the window background (`Theme.bg`).
- **Navigation** (`UX3`, `UX6`, T8.4.1): every screen and object has an address, `routune://<screen>` and `routune://<screen>/<id>` (`client_core::route`, which also keeps the history: back, at most 50 steps). `client_app::Navigator` holds it and writes the `Navigation` global; the shell (`slint/shell/`) shows the sidebar and top bar from 768 px up, and below it a top row with back, bottom tabs and the drawer behind "Daha fazla". The page sits in one element in every width, so a resize keeps what is open. Back: Esc closes what is over the page; Android's back, Alt+← or ⌘[ and the mouse's back button step back and, at the start, are left unhandled so Android leaves the app. Links from outside go through `Navigator::follow` (T8.8.1, T8.8.6). The unread count comes from `navigation::follow_unread` once there is a store (sign-in, T8.4.2).
- **Account** (`HS1`, `HS5`, `AK6`, T8.4.2): `feature-account` runs the sign-in, sign-up, forgotten-password, reset, verification and consent pages (`slint/features/account`); the checks and what a refusal means are in `client_core::account`, so the texts never say whether an account exists. `client_app::account::start` keeps the session (`client_platform::session::keep`), shows the sign-in page until there is one, and after it follows the user's language, live channel and unread count. The API is `ROUTUNE_API_URL` at build time, otherwise `http://localhost:8080` in debug builds and `https://api.routune.dev` in release builds. E-mail links are `routune://verify-email?token=…` and `routune://reset-password?token=…`; until the systems hand links over (T8.8.1, T8.8.6) a desktop build takes one as its first argument.
- **Status screens** (`BP1`–`BP3`, ADR-0023, T8.4.4): `client_app::status::start` shows the connection's state in the `Status` global (`slint/shell/status.slint`). Until the first connection there is a screen instead of the app (connecting, or "no connection" with a retry button); a connection lost later puts a layer over the app that leaves what is typed in place. Whenever the connection comes up the app asks `GET /client/policy`; a version below the platform's `min_version` gets the "new version" screen, and its button opens `download_url` in the system browser (`client_platform::open_in_browser`). The new client's versions continue after the old apps' (0.3.0), so the old apps' minimums do not lock it out.
- **Settings** (`UX6`, `UX8`, `UX9`, `HS2`, `HS3`, `HS6`, T8.4.5): the user menu in the top bar opens `slint/features/settings`, a window on a wide screen and the whole screen on a narrow one; `feature-settings` runs it. The theme is this device's (`DevicePreferences`); language, date format and username are the account's (`PATCH /me`). The export's files are opened in the system browser, which saves or shares them on every platform. About lists the libraries and their licenses, written by `crates/app/build.rs` from `cargo metadata`, and shows `AboutSlint`.
- **Sharing** (`V1`–`V13`, `UX5`, `UX12`, `UX13`, T8.4.6): `slint/features/sharing` shows an object's members and invitations, its links, its activity and "Bunu neden görüyorum?"; `feature-sharing` runs it and the object detail opens it with `SharingPanel::open` (T8.4.7). What may be done comes from the server (`can_manage`, the explanation's permissions, the owner). Inviting and linking first ask `POST /access/preview`, one request per person, joined into one warning (`V7`); with nobody to warn about the action runs at once. Links the caller cannot see never arrive (`V9`).
- **Detail and steps** (`UX3`–`UX5`, `UX11`, `V10`, T8.4.7): the address opens `shell/detail.slint` over its module's screen; `crates/app/src/detail.rs` reads the object, follows `item:<id>` while it is open and, on `Notice::AccessLost`, closes the panel and empties `Detail`. A `DetailPanel` with `guarded` set asks before Esc, the back key, the close button or a press beside it lose changes. `components/wizard.slint` is the step frame: "Geri" and "İleri", and on the last step the owner shows every field. A layer opened beside another closes it (Slint closes sibling popups), so a layer opened from a layer is declared inside it, as the people window is inside the panel.
- **Tags** (`E1`–`E7`, ADR-0027, T8.4.8): `feature-tags` fills `features/tags/tags.slint` (the strip and the Tags screen) and starts with every user who signs in (`Signing::when_entered`). The selection is kept per user in the device preferences; tags no longer seen drop out of it. While something is selected, `GET /tags/item-ids` says which objects to keep, and `client_core::tags::TagFilter` hands that to the screens: a module screen subscribes to it and keeps a row only when `Filter::keeps(id)`. Tags have no live event, so the store refreshes them after the user's own changes (`Topic::Tags`) and on a reconnect.
- **Search and shortcuts** (`AR1`, `AR2`, T8.4.9): `feature-search` fills `features/search/search.slint`. A key the page does not use goes to `Search.pressed`, and `client_core::shortcuts` says what it means. Fields keep letters for themselves, so shortcuts never fire while typing. The window takes the keyboard back when the app shows and when the screen changes. Slint calls ⌘ `control` on Apple systems, so `event.modifiers.control` is ⌘ there and Ctrl elsewhere. `shortcuts::keys` writes each shortcut the way the system does (⌘K, Ctrl+K). In a `Dialog`, ⌘Return / Ctrl+Enter does what the action button does. Shortcuts for module screens (N, R, J, K, X) are matched already and get their actions with the modules. Search also suggests tags (`E6`, T8.4.10), only tags after `#`. Feature crates cannot see each other, so the app hands `feature-search` the tags of `TagsPanel` (`shown`, `toggle_tag`), and a chosen tag joins the same filter as the strip.
- **Task board** (`G3a`, `G6`, `G6a`, `G7`, ADR-0036, T8.5.1): `feature-tasks` fills `features/tasks/board.slint`; where a dropped card lands, the filters and the due texts are pure functions in `client_core::board`. A move or a column change shows at once through `Mutation::edit` and the board is asked for again, so a refusal puts the server's order back. Cards are fixed-height slots: a column draws only the ones in view. Changes come back live through `item.changed` (tasks) and `board.changed` (moves and columns on the user's other devices). The ring and X complete every open step; the toast's "Geri al" reopens only those. A card is reached with Tab; M (or a screen reader's expand action) opens "move to column". J and K wait for the module shortcuts.
- **Creating a task and its detail** (`G1`–`G4`, `D12`, `V7`, `UX2`, `UX11`, T8.5.2): `NewTaskPanel` fills `features/tasks/new-task.slint` (a `Wizard` with `checking`: "İleri" asks `check(step)`, which says what is missing next to its field); the draft's rules are in `client_core::task`. The task is created with its steps, then tagged, then linked to the goal; a goal with other members asks first through `POST /access/preview` (`V7`), and a link that fails or is turned down leaves the task and says so. `TaskDetailPanel` fills `task-detail.slint`, which `app.slint` puts under the detail's title when `DetailView::when_shown` says a task is open. Existing steps keep the server's order: there is no endpoint to reorder them.
- **Routines and a routine's detail** (`R3`–`R5`, `R7`–`R10`, `R15`, T8.5.3): `feature-routines` fills `features/routines/routines.slint` and `routine-detail.slint`; the plan's sentence, the strip, which days take a mark and who did what are pure functions in `client_core::routine`. A routine's today is the last day of `GET /routines/{id}/completions` without a range (the server knows its time zone), and the heat map's 15 weeks are asked for from there. Counts, the streak and the 3-day limit are the server's: a refusal is said under the buttons. Undo sends `DELETE …/completions?date=` through `Change::query`. One `Toasts` serves the whole window: a second `Toasts::new` would replace the first one's rows. A +1 asks for the linked trackers' amounts first (T8.5.4).
- **Creating and changing routines** (`R1`, `R2`, `R5a`, `R6`, `R11`–`R14`, `D12`, T8.5.4): one `RoutineForm` global serves the new routine wizard (on the Rutinler screen) and the window that changes a plan (inside the detail panel, since layers beside each other close each other). What is checked, the RRULE written and the next days are `client_core::routine::form`; what is unchanged is not sent, and a plan the form cannot write is kept unless the plan itself changes. Time zones are checked by the server (422 on `timezone`). A change of plan or mode counts from max(today, start) and the windows say so. Turns, swaps and the order are `client_core::routine::turns`; a 403 on a swap means someone else's turn. Only the routine's owner links trackers; a 422 on `tracker_ids` is said by its message (same owner, same members, at most 10). `RoutineAmounts` has one window on the screen and one in the detail, chosen with `in-detail`. The goal warning dialog is shared with the new task window (`components/goal-warning.slint`).
- **Goals and a goal's detail** (`D1`–`D7`, `D11`, T8.5.5): `feature-goals` fills `features/goals/goals.slint` and `goal-detail.slint`; the tabs, the time left, the pace tone and what a change of dates sends are pure functions in `client_core::goal`. `GET /goals/{id}/progress?today=` is asked for with the device's day and is about `Topic::Items` too, since a change to any linked object moves it; a change of dates refreshes it the same way (`D7`). Actual, pace and every object's part are the server's; pages are listed as linked but never counted (`D2`). A goal not read yet stays on "Süren" so it does not jump between tabs. Completing and reopening are `PUT`/`DELETE /goals/{id}/completion` (`D11`); a 403 says only the owner and assignees may. The dates window lives inside the detail.
- **Creating goals and linking to them** (`D1`, `D8`–`D10`, `V7`, `V9`, T8.5.6): the wizard is `goal-form.slint` with `client_core::goal::form` (name, dates and tags, then the user's own tasks, routines and trackers nobody else sees, then the review); each pick is linked after `POST /goals`, and a failure leaves the goal and is said. In the detail a picked object first goes to `POST /access/preview`: a `D8` refusal (422 on `item_id`) is read with `goal::link_refusal` and said under that object, and wider visibility opens the warning before anything is linked. Who waits for an object's owner (`pending_access`) is shown only on links the user sees, named from `GET /items/{id}/members`. Answering such a request belongs to the notification center (T8.7.2).
- **Calendar** (`C1`, T8.5.8): `feature-calendar` fills `features/calendar/calendar.slint`; ranges (whole weeks from Monday, at most the server's 62 days), the entries of each day, what runs through a range and the tag filter are pure functions in `client_core::calendar`. Days are calendar dates from `GET /calendar` (a routine's already in its own zone), so only today depends on the device's zone; the tests pin it in zones with summer time. The calendar lists what lives elsewhere: an entry opens its item over its own screen, as search does, and a month cell opens its day.
- **Bugün** (`H1`–`H7`, T8.5.11): `feature-today` fills `features/today/today.slint`; the narrowing, the progress, the summary, the forgotten threshold and when the date turns are pure functions in `client_core::today`. The day comes from `GET /today` for the device's date and is about every object and sessions, so any change refreshes it. Routines are marked here with the Rutinler screen's +1 and tracker amounts window; the routine mutations are shared in `client_core::routine`. Quick add opens "Yeni görev" with the typed title (`NewTaskPanel::start_with`); N puts the keyboard in it. One single-shot timer waits for the next midnight and the app checks the date again when the device wakes up. The task, goal and amounts windows sit in more than one screen; each copy has `active` so only the shown screen's answers while screens change.
- **Work Session** (`W1`–`W5`, `W7`–`W9`, T8.5.9): `feature-sessions` fills `features/sessions/sessions.slint` for one personal session; the timer's arithmetic, the slice log and the totals are pure functions in `client_core::work`. The server owns the timer: the panel keeps the offset of the server's clock from the last answer and works the face out again on every tick, so time asleep or in the background counts. The screen's `Timer` ticks once a second only while a slice runs and the screen is shown (under 1% CPU on an M-series Mac, 0 when idle). A countdown that ends in a session that stops there is read again once (the server stops it at zero) and told with a toast; the system notification and the chime are T8.8.2 and T8.8.8. `session.timer` events from the live channel make the session read again. The screen opens on the open sessions and invitations (`W10`); a shared session (`W6`, T8.5.10) has one timer for everyone and each participant's own item and log. Whoever opened it closes it for everyone and the others leave; when it closes under someone, the `session.timer` event makes it read again and they are told "Oturum kapandı".
- **Trackers** (`K1`–`K5`, `T1`–`T3`, T8.5.7): `feature-trackers` fills `features/trackers/trackers.slint`, `tracker-form.slint` and `tracker-detail.slint`; presets, the form's checks, the 14-day series, bar heights and who may delete what are pure functions in `client_core::tracker`. Every amount is a `rust_decimal::Decimal` from what is typed to what is sent and drawn (only a bar's final height becomes an `f32`); amounts are written with the language's decimal mark and never rounded. This period comes from `GET /trackers/{id}/summary`, whose `today` also ends the chart. The form window lives inside the screen, so it opens only once the screen is shown. The work-time card of the old screen belongs to Work Session (T8.5.9); people side by side (`AK5`) to the friends work.
- **Notebooks** (`Y1`–`Y3`, `Y5`–`Y9`, `V7`, T8.6.9): `feature-notes` fills `features/notes/notes.slint`; which notebook opens, where a page may move and who has it open are pure functions in `client_core::notes`. The address carries a notebook or a page (`routune://notebooks/<id>`); `Navigator::when_shown` hands it to the panel, and the last notebook and page per user are kept in the device preferences. The page itself is the editor (`app/src/notes.rs` opens a `LivePage` with the `Edit` permission of `/access/items/{id}/explanation`); its peers feed the green dots of the bar. The owner's move asks `POST /access/preview` (`move_page`) and shows who gains and loses access before `PUT /pages/{id}/notebook`; someone else's move only moves their placement and asks nothing. Versions are `GET /pages/{id}/versions` and restore is `POST …/restore`, which reaches the open editor through the page's channel. The sharing window changes members and links outside the store, so closing it asks for the page again. On this screen the detail panel does not open: the id in the address is the screen's own.
- **Process pages** (`S1`–`S3`, `T3`, T8.6.10): the detail reads `GET /items/{id}/process-page` with the object (404: none yet) and shows its last line and a button below the fields. The button opens the page on Defterler; with no page yet it is "Süreç notu yaz", which makes it with `POST` first (only with the edit right). The cards of tasks, routines, goals and trackers ask `GET /process-lines` for the ids on the screen, sorted, 100 at a time (`client_core::process::follow_lines`), and show the line under the title; the board makes every card taller once one has a line, since its cards have one height. Writing on a page goes over its own channel and the server announces nothing, so the client asks for the lines again (`process::written()`) when the editor leaves a page or the user leaves Defterler. An entry's note never makes a page (`T3`); the lines older entries wrote keep their `blockId` and `date` in the editor.
- `ThemeSwitch` (`crates/app`) picks `Appearance.look` from the preference and the time. The automatic theme sets a single timer for the next 07:00 or 19:00; it looks at the clock again when the device wakes from sleep and when the app comes to the front.

## Page document (`client_editor::document`)
- The page body is the web editor's ProseMirror tree in the Yjs XML fragment `default` (ADR-0005, ADR-0034). `Page` opens and saves it as a Yjs update and reads it as typed `Node`s: `Kind` and `MarkKind` are the web schema's node and mark types (`schema.ts`), with typed reads such as `level`, `start`, `checked`, `block_id` and `date`.
- Nothing is dropped: attributes are kept as Yjs values, and unknown nodes and marks are kept by name. `blockId` and `date` tie process page lines to their entries (T3).
- Offsets count UTF-16 units, as Yjs does in JavaScript.
- Mark and embedded values are JSON in Yjs, so they hold no bytes.
- yrs writes the keys of a map in no fixed order, so compare pages by content and state vector, not by bytes.
- `tests/fixtures/web-page.bin` is a page made with the web editor's own libraries; `make-page.cjs` beside it makes it again.

## Editor layout, caret and selection (`client_editor::{blocks, layout, sheet, caret, view}`)
- `blocks` reads the page tree as the flat list of blocks the screen shows. Paragraphs, headings and code blocks are text blocks wherever they sit (lists, to-do lists, quotes); anything else is one `Shape::Other` block the caret steps over. A line break is `\n`, any other inline node U+FFFC, so offsets stay in step; `Block::utf16` and `Block::byte` convert to the UTF-16 offsets Yjs counts in.
- `layout` measures a block with `parley` and the font collection Slint draws with (ADR-0034). Every piece of a line is one Slint `Text` that gets the whole parley line and the `line-height-factor` that makes Slint lay out the same line. A box only as high as the font cuts off the accents of capitals (`İ`, `Ğ`).
- `sheet` keeps a measurement by what the block looks like, not by its place: typing re-measures one block, a block added above re-measures none, a new width re-measures all. `examples/typing.rs` times a key on a 10,000-word page (release: median about 0.2 ms).
- `caret` steps by grapheme cluster, so emoji, combining accents and Turkish letters are one step. Shortcuts follow `Keys`: on Apple systems ⌥ jumps words and ⌘ goes to line and page ends; elsewhere Ctrl jumps words, Home/End go to line ends, Ctrl+Home/End to page ends. Slint reports ⌘ as `control` on macOS; `view` swaps it back.
- `view` fills `PageEditor` (`ui/slint/editor/page.slint`) with the blocks in sight and a screen's height around them; scrolling inside that range sends nothing new.
- `cargo run -p client-app -- --editor` (debug builds) opens the page body alone on a made-up 10,000-word page.

## Editing commands and undo (`client_editor::{commands, rules, keymap, editor}`)
- `commands` are pure functions on the page tree, with TipTap's behaviour as the reference (Enter, Backspace, Delete, Tab in lists, quotes and code blocks; marks; block kinds). Each must leave a tree the web schema accepts: the web editor deletes nodes it cannot fit (y-prosemirror's `createChecked`). `fixtures::Session` checks this after every command in tests.
- `rules` are the web editor's Markdown input rules (`# `, `- `, `1. `, `[ ] `, `> `, ```` ``` ````, `---`, `**bold**`…). Backspace right after a rule takes it back.
- `editor` writes only the difference to the Yjs document (`sync`), in transactions with its own origin, so the yrs `UndoManager` undoes only this user's changes; typing within 500 ms is one step. In tests it also checks that the document reads back as the command's tree.
- Splitting a process page line keeps `blockId` and `date` on the original line only (TipTap would copy them), so a line is never tied to the same entry twice.
- `vendor/yrs` is yrs 0.28.2 with an undo fix; see `vendor/README.md`.

## Editing with others (`client_core::collab`, `client_editor::{collab, live}`)
- `client_core::collab::CollabLink` is the page's `/collab/{id}` socket: bearer token, pings, reconnects with a growing wait (or at once on `retry`). 404/403 ends it as `AccessLost`, 401 as `SessionEnded`; frames are bytes, it knows nothing of Yjs.
- `client_editor::collab::Collab` is y-sync and awareness without I/O, in the web editor's form: the awareness state is `{"user":{id,name,color},"cursor":{anchor,head}}` with y-prosemirror relative positions, the colour from `cursorColor`. Updates from the socket carry the `REMOTE` origin, so they are neither sent back nor undone here. A cursor is renewed every 15 s while the socket is open (Yjs forgets it after 30 s).
- Notifications (`BL1`–`BL4`, T8.7.2): `client_core::notifications` says what each notification says and opens, and how an invitation in it is answered; `feature-notifications` fills the Bildirimler screen. The unread list is the query the badge follows, so reading one drops the badge at once. The read list and the channel preferences are read only when first looked at. An object whose kind is not in the notification is read first; if the server does not give it, the screen says it can no longer be opened and nothing else.
- Teams (`TK1`–`TK5`, `TK7`, `V12`, T8.7.3): `client_core::teams` holds the roles, the matrix order and who may remove whom; `feature-teams` fills the Takımlar screen. A team's settings are its page on that screen (`routune://teams/<id>`, not the detail panel), shown only to admins and managers; the matrix is not even read for anyone else. The matrix is a draft until saved, and the admin row is not edited. A team object's visibility is chosen in the sharing window: narrowing is sent at once, widening goes through `POST /access/preview` first (`V7`). Choosing a team when an object is created is not here yet (T8.7.10). The team's page has three tabs (T8.7.4, `TK6`, `A1`, `A2`): the board (`GET /teams/{id}/dashboard` and the latest 20 events) and the log for every member, the settings only for admins and managers. The log is read a page at a time, each page its own query with the same filter; narrowing by person, kind or the last days reads it anew from the first page.
- Extra modules (`M1`, `M2`, T8.7.5): a module's screen names its module (`Screen::module`); the navigator and the command palette offer it only while `GET /modules` says it is available, so a module that is off is in neither the menu nor search. `feature-budget` follows that list from sign-in and tells the navigator; the settings switch refreshes it (`Topic::Modules`). Bütçe reads nothing while the module is off. A budget category is a tracker (ADR-0025): spending goes to `/trackers/{id}/entries` and its history opens on Takipler. Amounts are `Decimal`s from what is typed to the wire, written with the language's marks by `client_core::budget::amount_text`, never floats; only the bar's fill is a float.
- Lifestyle modules (`M3`, `AK5`, T8.7.6): `feature-lifestyle` fills Kalori, Dizi ve film, Kitap ve kurs and Eşyalar from one `LifestylePage`; each reads its list only once its screen is opened and while its module is on. Series and books share a screen and its texts are told apart by namespace (`series.*`, `books.*`, keys put together with `Key::find` and checked by a test). Series, books and calories are trackers (ADR-0025): progress is the furthest part reached, a meal is an entry with its name as the note, and their details open on Takipler. A belonging's place is its item's description. Progress shared with friends lists everyone side by side with names from `/items/{id}/members`, read only for items with more than one person's progress.
- Friends (`AK1`–`AK6`, T8.7.1): `client_core::social` holds the rules the client can tell ahead (one's own name, a friend, a request waiting, someone blocked; names compared as the server does, `AK6`) and turns the server's refusals into their reasons; `feature-friends` fills the Arkadaşlar screen. The lists follow `Topic::Notifications`, so an incoming request shows up while the screen is open, and they are read again each time the screen comes into sight. Blocking edits the lists before the server answers.
- The screen reader gets every block, drawn or not (`UX1`, T8.6.12): `PageView` keeps `PageEditor.lines` (one row per block, changed row by row) and `page.slint` gives each an element with its role (text, list item, checkbox, button for a card) and its kind as the description. They stand outside the scrolled area, because Slint marks anything a `Flickable` clips away as hidden; a block out of sight is a 2 px strip at the edge it is beyond (1 px strips did not reach the macOS tree). Moving to one or pressing it puts the caret there (`reach`), which scrolls to it.
- `client_editor::live::LivePage` joins the link, the protocol and `PageView`. The page can be changed only while it is in step with the server and the person has EDIT; a drop makes it read-only until the next sync, which sends what was typed before. `AccessLost` (from the socket or the live events, `access_lost`) closes the page (`V10`). The local selection keeps its letters through others' changes (`Anchored`).
- What edits made at once can leave behind, and how it is handled: two people typing into an empty block each make a text of their own, and `sync::write_children` writes into such neighbouring texts as one, never taking one out; a list left with no items is taken out on receipt (`Editor::receive`), and that change goes out like an edit, as y-prosemirror does.
- `collab/tests/resilience.rs` (`Y3`) runs three people on made-up pages (`fixtures::pages`, never live data) with random edits, late frames, dropped links and closed apps, and checks that everyone ends with the server's page, the schema holds and no confirmed word is lost; it also edits the web editor's own page (`tests/fixtures/web-page.bin`) beside a raw Yjs peer. Run it longer with `PROPTEST_CASES=5000`.
- Trying it: `cargo run -p client-app -- --editor <page-id>` against a local server, signed in on the device or with `ROUTUNE_TRIAL_TOKEN`; open the same page in the old web client.

## Device preferences (`client_core::preferences`)

- The theme (`UX8`) and the selected tags per user (`E7`) are kept on the device in a plain JSON file; the server does not know them. A new preference is a new field in `Preferences`.
- Only choices and identities (UUIDs) are stored; text the user wrote is not, because the file is not encrypted. `crates/core/tests/preferences.rs` does not compile with a new field and reminds you of this.
- `DevicePreferences::update` writes the file at once, `subscribe` reports the change. A broken file or an unknown value falls back to the default and does not block the start.

## Log and crash record (`client_platform::logs`)

| Platform | Preferences | Log |
|---|---|---|
| macOS | `~/Library/Application Support/Routune` | `~/Library/Logs/Routune` |
| Windows | `%LOCALAPPDATA%\Routune` | `%LOCALAPPDATA%\Routune\logs` |
| iOS, Android | the app's private folder | `logs` in the same place |

- `routune.log` and two older files are kept, each at most 1 MB. They are sent nowhere.
- Only lines from our own crates are written; libraries may write addresses or headers.
- Values are written as fields, not inside the message: `tracing::warn!(%error, "…")`. The allowed fields are in `crates/app/tests/log_lines.rs`; there is no field for titles, e-mail addresses or tokens.
- On a crash the time, the version and the code line are written. The panic message built at run time is not written, because it may contain the user's text. The record is added to the log on the next start with the line "there was a panic in the last run".
- In development builds the same lines are also written to the terminal.

## Language and formats (`client_core::i18n`)

- Texts are in `crates/core/locales/tr.json` and `en.json` and are compiled into the program. A key missing in one language, an empty text or a different `{{placeholder}}` stops the build. Plurals are written as `<key>_one` and `<key>_other` and used without the suffix.
- In `.slint`: `Texts.t("nav.today")`, `Texts.fill(…)`, `Texts.count(…)`. The key is written out; `crates/app/tests/texts.rs` checks that it exists. These texts refresh by themselves when the language changes.
- In Rust: `language.text(key!("nav.today"))`, `fill`, `count`; a missing key does not compile. `Key::find` for names made at run time. Texts and dates prepared in Rust are rebuilt when `Localization::subscribe` reports a change.
- `Localization::follow` is called when the account loads, when it changes and when the session ends. Without a session the device's language and the default date format apply.
- A day is written with `Locale::day`, a typed day with `mask_day` and `parse_day`, a time with `Language::time`, a number with `Language::number` and `amount` (`UX9`).
- For upper/lower case use `Language::lowercase` and `uppercase`, not `str::to_lowercase`; `i18n::contains` for searching in a list.

## Adding a new feature

1. Create `crates/features/<name>` (package `feature-<name>`); `features/tasks` is the example.
2. Write the screen under `crates/ui/slint/features/<name>/`. Do not import another feature's file; a shared part moves inside `ui`, outside the feature folders.
3. In `crates/ui/src/lib.rs` open a module with the same name as the feature and expose the generated types from it. The feature uses only its own module.
4. Add the screen to `app.slint` and the wiring to `crates/app`.

`.slint` files are not split across crates: in Slint 1.19.1 that build mode is experimental, and the shared `Theme` becomes a separate copy in each crate, so feature screens do not change when the theme changes (tried in T8.2.1).

## Tests

Tests do not wait for a screen, the network or the real clock. The tools are in the `client-testing` crate (T8.2.8).

| What | How | Example |
|---|---|---|
| Talking to the server | `server::serve(&[answer(200, "{}"), refusal(409, "conflict")])`: a local server with written answers that keeps the incoming requests | `crates/core/tests/api.rs` |
| A server with data | `backend::Backend`: answers by path, held answers, `/ws` events, drops, request counts | `crates/core/tests/state.rs` |
| Clock | Code that looks at the clock takes a `client_core::clock::Clock`; in tests `TestClock::at("2026-12-13T09:30:00+03:00")`, moved with `advance` | `crates/testing/src/clock.rs` |
| Interface | `ui::start()`, then `ui::element(&window, "Label")`, `click`, `type_text`, `press`; animations and timers move with `ui::advance` | `crates/testing/tests/ui.rs` |
| Screenshot | `ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "name")`: Day and Evening, wide and narrow | `crates/app/tests/screens.rs` |
| Real server | `./scripts/end-to-end.sh` (needs Docker): starts the server with an empty database, runs the sign-in test, deletes everything | `crates/core/tests/end_to_end.rs` |

```rust
#[test]
fn saving_shows_the_new_title() {
    ui::start(); // once in each test, before the first window
    let window = client_app::window(Locale::default()).unwrap();
    ui::click(&ui::element(&window, "Yeni görev"));
    ui::type_text(&window, "Rapor");
    ui::press(&window, slint::platform::Key::Return);
    ui::element(&window, "Rapor");
}
```

- Elements are found by their accessibility label; a button that cannot be found is missing for the screen reader too (`UX1`).
- If a screen changed on purpose, renew the references with `UPDATE_SCREENSHOTS=1 cargo test -p client-app --test app screens::`, look at the pictures and commit them. When there is a difference, the new picture and a map of the difference are written to `target/screenshots`; in CI they can be downloaded as "screenshots".
- References are made on macOS. Letter edges are smoothed slightly differently in every macOS version; the comparison accepts a small difference in at most 1% of edge pixels and no other difference. Changing things such as the version or the date are fixed in tests.
- `client-app`'s tests are one program (`crates/app/tests/main.rs`, T8.2.17): each file is a module, and Slint and the app are linked once instead of once per file. A new file is added there as `mod name;`. Run one with `cargo test -p client-app --test app session::`.
- For code that needs an event loop (`slint::spawn_local`), `crates/app/tests/texts.rs` is the example. Slint's event loop starts once per process, so such a test begins with `if !support::own_process() { return; }`: it runs again alone in a process of its own, and its output is shown when it fails. Keep its cases in one test.
- Data the screen reads separately (titles, names, plans) and requests that leave after the screen has changed come a moment later. Wait for them with `trial.until` instead of asserting at once; a slow CI machine finds every such gap.

## Local checks

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace
```

## Building

Commands run inside `client/`. The Rust version comes from `rust-toolchain.toml` in the root.

| Platform | Needs | Command | Output |
|---|---|---|---|
| macOS | Xcode command line tools | `cargo run` (release: `cargo build --release`) | `target/release/routune` |
| Windows (x64) | Visual Studio Build Tools (C++) | `cargo build --release` | `target/release/routune.exe` |
| iOS simulator | Xcode, `rustup target add aarch64-apple-ios-sim` | `./scripts/ios-sim.sh` | `target/Routune.app` |
| Android (arm64) | SDK, NDK r30, JDK, `rustup target add aarch64-linux-android` | `ANDROID_HOME=… ANDROID_NDK_HOME=… ./scripts/android.sh` | `target/routune-debug.apk` |

- On Windows `+crt-static` is not used: there is no prebuilt Skia binary for that setting (ADR-0033).
- On Android the Skia build breaks with an NDK older than r30 (ADR-0033).
- The Android and iOS identity here (`dev.routune.client`) is for development only; the real identity, icon and signature come in T8.8.5 and T8.8.9.
- CI (`.github/workflows/client.yml`) starts on every PR and skips the jobs the PR does not affect: checks and tests on macOS, the Windows and Android packages, the iOS simulator build, the sign-in test against a real server. Server changes also run the sign-in test. The result of all of them is in one line, the `Client` check.
- The macOS jobs (`checks`, `ios`) run on the owner's Mac, on two self-hosted runners (T8.2.18, T8.2.21): `omer-mac` (label `routune-mac-checks`) runs `checks` and `omer-mac-2` (label `routune-mac-ios`) runs `ios`, so both run at the same time. The Keychain tests in `checks` fail on `omer-mac-2` (`Keychain error -25293`), so the jobs are not interchangeable. They are registered to this repository only and run as login services from `~/actions-runner/secondbrainv4` and `~/actions-runner/secondbrainv4-2` (`./svc.sh status|stop|start` in each). Each keeps its own build folder between runs, so there is no cache step there. If the Mac is asleep, those jobs wait for it. They do not run after a merge to `main`: the PR already ran them on the same code.
- The Windows job builds with the `ci` profile (`release` without LTO, `target/ci/routune.exe`); the packages in T8.9.3 use `release`.
  - A pull request from someone else's fork never runs on the Mac: it uses GitHub's `macos-latest`. Every outside contributor's run also waits for the owner's approval (repository setting "Require approval for all external contributors").
  - `config.sh` writes the current shell's `PATH` into the runner's `.path`; a new runner needs the first one's `.path` (rustup and `~/.cargo/bin` first), then `./svc.sh stop && ./svc.sh start`.
  - To go back to GitHub's machines, put `runs-on: macos-latest` back in both jobs. To remove a runner, run `./svc.sh stop && ./svc.sh uninstall` in its folder, then `./config.sh remove --token <token from the repository's runner settings>`.
- Only `main` writes the cache; PRs read it. A PR that changes `Cargo.lock` therefore takes longer.
- The Windows and Android packages are in the run's "Artifacts" section; they stay for 7 days.
