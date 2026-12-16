# Product Requirements Document (PRD)

> Project: **secondbrainv4** (working name) · Version: 1.1 · Date: 2026-12-12
> This document defines **what** the product does. **How** it is built is in [ARCHITECTURE.md](ARCHITECTURE.md), the reasons for decisions in [DECISIONS.md](DECISIONS.md), the order in [ROADMAP.md](ROADMAP.md).
> Rules are numbered (e.g. `G3`, `R5`). Issues and PRs must refer to these numbers.
> The product's interface language is Turkish. Where a rule quotes interface copy, the Turkish text is given in quotes with an English gloss.

---

## 1. Vision and problem

People run many processes in their lives at once: learning an instrument, following a course, housework, work tasks, a series watched with a friend. After a break, the answer to **"where was I, with whom, for which goal?"** is lost.

- Routine apps track only routines,
- Task apps track only tasks,
- Note apps track only notes.

None of them is linked to the others, so context breaks.

**The product's goal:** a "life operating system" (Life OS) that manages tasks, routines, goals, numeric trackers and notes **in one place, linked to each other**, and supports personal use, sharing with a friend and team use **within a single workspace**.

## 2. Product principles

1. **One workspace.** Personal, shared and team areas are not separate workspaces. They are separated with tags and filters.
2. **Continuity of context.** The latest state and process history of every object can be seen at a glance.
3. **Privacy comes first.** The user knows that an action will widen visibility **before** taking it.
4. **Numbers matter.** Progress calculations are correct, explainable and consistent.
5. **Modularity.** New tracker types (calories, series, budget…) are added without changing the core.
6. **Online only.** Without internet the app is not used (see §14). Therefore there is no data loss and no sync conflict.

### 2.1 Interface principles *(2026-12-04, owner decision, E7.6, ADR-0028)*
- `UX1` Actions are conveyed first by an **icon** (add, delete, clear, edit, bold, italic, close…). A single icon family and a single vocabulary of meanings are used. Every icon has an accessibility label; its meaning does not depend on hover (ADR-0012). Primary and irreversible actions (save, delete confirmation, sign out) keep their text. *(2026-12-11, owner decision, E7.8)* The icon family is the design language's (`UX14`) own line icon set; it replaces Ionicons (ADR-0031).
- `UX2` **Non-critical** rule warnings appear only when the user tries to break the rule, next to the related field, and disappear when the violation is gone (e.g. `G2`: when trying to delete the last sub-item). **Critical** warnings always appear, and before the action: data loss, irreversible deletion and widening visibility (principle 3).
- `UX3` Object details (task, routine, goal, tracker, module objects) open not on a separate page but in a **modal** over the screen they were opened from. The detail's address (URL) changes and can be shared; when arriving through the address, the object's module screen opens behind and the modal on top. Back, Esc and tapping outside close the modal. Notebook pages are outside this rule (`Y6`). *(2026-12-11, owner decision, E7.8)* On a wide screen the detail opens in a **panel from the right** (drawer) instead of a centred window; the screen behind stays visible. On a narrow screen it opens full screen. Address, back and Esc behave the same. *(2026-12-12, ADR-0032)* The app has no browser address: the shareable address is a `routune://` link; the rule is the same.
- `UX4` Modals and form windows are compact and use the wide screen: fields are laid out side by side in groups instead of one long column. On a narrow screen they open as full-screen windows.
- `UX5` In a detail, members open from a **person** icon and object settings from a **gear** icon. *(2026-12-06, owner decision, E7.7)* Links and tags are on the detail's main screen (`UX12`); the gear keeps the settings not moved to the main screen, and is not shown if none are left.
- `UX6` On a wide screen there is a **top bar** at the top of the app: search, calendar, friends, notifications (with an unread badge) and the user menu (settings, notification preferences, account, sign out). *(2026-12-06, owner decision, E7.7)* Settings is not a separate page but a centred modal; full screen on a narrow screen. The sidebar is left only for moving between modules. On a narrow screen the bottom tabs and "More" stay; the top row holds the search, notifications and user menu icons. *(2026-12-11, owner decision, E7.8)* The top bar holds search (⌘K), calendar, notifications and the user menu; the tag strip stays in its place on the top bar and is coloured with the design language. Friends move to the sidebar. The sidebar has three groups: **Focus** (Today, Tasks, Routines, Goals), **Tracking** (Trackers, Work session, Notebooks, extra modules), **Organize** (Teams, Friends, Templates, Tags, Views and pinned views); Archive and Trash sit quietly at the very bottom. On a narrow screen the sidebar becomes a drawer; the bottom tabs have a "+" (add new) in the middle.
- `UX7` Transitions are short and meaningful (opening, closing, reordering, a warning coming in); they are off with the system's "reduce motion" setting.
- `UX8` *(2026-12-04, owner decision)* The theme is chosen in Settings: **System** (default, follows the operating system's theme), **Light**, **Dark**. *(2026-12-11, owner decision, E7.8)* The themes are named **Day** (light, "Gündüz") and **Evening** (dark, "Akşam"). A fourth option is **Automatic**: Evening at 19:00 and Day at 07:00 by the device clock; the switch also happens while the app is open. The choice is per device; it is not kept on the server and survives restarting the app. The whole interface, modals included, uses the chosen theme.
- `UX9` *(2026-12-06, owner decision, E7.7)* The **date format** is an account preference: `DD.MM.YYYY` (default), `YYYY.MM.DD`, `MM/DD/YYYY`, `YYYY-MM-DD`. Every place that shows or takes a date uses this format. Digits are typed into a date field and the separators come by themselves; next to it there is a button to pick from a calendar. In time fields the hour and the minute are separate fields.
- `UX10` *(2026-12-06, owner decision, E7.7)* Scroll bars are thin and match the theme.
- `UX11` *(2026-12-06, owner decision, E7.7)* Tasks, routines and goals are created **step by step**; in the last step all fields are visible and editable on one screen. For a goal, searching for and linking tasks, routines and trackers are optional steps. Creating a tracker is a single screen (`K5`).
- `UX12` *(2026-12-06, owner decision, E7.7)* In the task, routine, goal and tracker detail, **linked objects** appear below the tags box on the right as a clickable list with type icon and name.
- `UX13` *(2026-12-06, owner decision, E7.7)* Wherever people are added, the friend list is searchable and several people can be chosen at once with checkboxes.
- `UX14` *(2026-12-11, owner decision, E7.8)* The interface follows **Routune design language 1.0** (`design/`, ADR-0031): color, type, spacing, corner and shadow values are taken exactly; every interactive element has hovered, pressed, keyboard focus and disabled states; transitions are 150 ms. If the design contradicts this PRD, **the PRD wins**. Interaction still cannot depend on hover (ADR-0012): hovering only changes the look; actions are visible without hover or open from a menu.
- `UX15` *(2026-12-11, owner decision, E7.8)* Voice and tone: the interface speaks one language (Görev, Rutin, Hedef, Not — Task, Routine, Goal, Note), addresses the user informally ("sen"), does not blame ("Dün bitecekti", "was due yesterday", instead of "1 gün gecikti", "1 day overdue"), and buttons end with a verb. An empty area says why it is empty and what the next step is. When the connection drops it says "Bağlantı koptu. Yeniden bağlanınca devam edebilirsin." ("Connection lost. You can continue once reconnected."); no promise of offline saving is made (`BP1`, ADR-0003).

## 3. Target audience and order

1. **Individual users and friends** (first target): hobbies, learning, habits, series watched together.
2. **Family and home** (natural expansion): chore rotation, shared routines, shared spending.
3. **Teams** (later stage): work tasks, periodic work routines, effort tracking.

## 4. Glossary

| Term | Meaning |
|---|---|
| **Object** | The common base of everything trackable in the app: task, routine, goal, tracker, notebook, page and module objects. |
| **Task** | Work that may have start/end dates and has at least one sub-item. |
| **Sub-item** ("alt kırılım") | A to-do item of a task. The task's progress is calculated from its sub-items. Called **sub-step** ("alt adım") in the interface *(2026-12-11)*. |
| **Routine** | Work that repeats by a recurrence rule, each occurrence of which is checked off. |
| **Occurrence** | The instance of a routine that falls on a given day (e.g. "taking out the trash on 21 November"). |
| **Goal** | An aim with mandatory start and end dates, made up of the progress of linked objects. |
| **Tracker** | A numeric progress definition: unit, target value, period, aggregation, direction. |
| **Entry** | A single data point entered into a tracker (+1 glass, +25 min, −450 TL). |
| **Notebook** | A notebook grouping pages. Its owner is a person or a team. |
| **Page** | A single note in a notebook. Several people can edit it in real time. |
| **Process page** | The default page of an object. |
| **Link** | Connecting a page or object to another object. It has no further function, but it affects visibility (see §7). |
| **Work Session** | A work session made of pomodoro and stopwatch slices. |
| **Tag** | A marker attached to objects for filtering. Its owner is a person or a team. |
| **Saved view** | A saved filter. It takes the place of workspaces. |

## 5. Core concepts

### 5.1 Object, ownership and membership
- `N1` Every object has a single **owner**: a person or a team.
- `N2` People can be attached to an object with these roles:
  - **owner / manager:** can share and delete the object, add and remove members.
  - **assignee:** the person expected to do the work.
  - **watcher:** sees it but is not responsible for the work.
- `N3` The person who creates an object does not automatically have to be its assignee. This matters especially in teams: a manager can create a routine and make others the assignees.
- `N4` Deletion goes to the trash first (30 days). Archiving is a separate state.
- `N5` *(2026-12-06, owner decision, E7.7)* **Ownership transfer:** the owner can transfer a task, routine, goal, tracker or notebook directly to an existing member of that object. The receiver's approval is not asked; a notification is sent. The former owner stays as assignee. Privacy rests on ownership: only its owner can open an object to others (ADR-0029).

### 5.2 Tags
- `E1` A tag's owner can be a **person** (personal tag) or a **team** (team tag).
- `E2` Only the owner sees personal tags. Even if a personal tag is attached to a shared object, other members do not see it.
- `E3` Team members see team tags. Team tags are shown in the team's color with a distinctive style. The distinction is made in the UI, not with separate lists.
- `E4` The **Tags** screen in the sidebar is for managing tags: all tags the user can see are listed; personal tags are created, renamed, recoloured and deleted here. Only those with the permission manage team tags (TK3); other members see them read-only. *(2026-12-04: listing objects by tag moved to the top strip in E5–E6.)*
- `E5` At the top centre of the app there is a horizontally scrollable **tag strip** showing all tags the user can see. On a narrow screen (without a sidebar) it sits right below the search bar. *(2026-12-04, E7.6:)* On a wide screen the strip is in a box centred on the bottom edge of the top bar (`UX6`), half over the top bar and half over the content. Overflowing edges fade; left and right arrows scroll one page and are disabled at the ends; scrolling by touch also works.
- `E5a` The strip's order is **the user's own order**; there is no other sorting option (owner decision 2026-12-05). The user arranges the order on the Tags screen by drag and drop or with up/down buttons. New tags are added at the end. The order is kept on the server per user; the order of team tags also affects only that user.
- `E6` Selecting a tag on the strip turns on an app-wide filter: tasks (kanban and calendar), routines, goals, trackers, notebooks, Today and the calendar show only objects carrying **at least one** (OR) of the selected tags. With no tag selected there is no filter. While the filter is on it is visible and can be cleared with one tap. Search, notifications and saved views work with their own filters. *(2026-12-04, E7.6:)* A tag can also be chosen from the search box: while typing, matching tags are suggested in a separate group above the results (only tags when starting with `#`), the chosen tag is added to the same filter as the strip selection and shown as a removable chip in the search box. Only tags the user can see are suggested (`E2`, `E3`). Choosing a tag does not change the results of object search (`AR1`).
- `E7` The strip selection is remembered on the device. Deleted tags or tags no longer visible drop out of the selection silently.
- `E8` Tags can be added to every object type (task, routine, goal, tracker, notebook) when creating and editing it.

### 5.3 Filters and saved views
- `F1` Filtering is available app-wide: tag, object type, person ("shared with the friends I choose"), team, date, status.
- `F2` Filters can be stored as **saved views** and pinned to the sidebar.
- `F3` In the friend filter only people one is friends with can be chosen.

### 5.4 Links
- `B1` Pages can be linked to tasks, routines, goals and trackers. Tasks, routines and trackers can be linked to goals (`D8`). Routines can be linked to trackers (`R14`).
- `B2` The link itself carries no function. Its effect on visibility is defined in §7.
- `B3` Mentioning an object in a page's text (`@task`) is **not** a link and gives nobody access.

### 5.5 Tracker and entry (core engine)
- `T1` A **tracker** is a definition made of these fields (with a name and an optional description):
  - **unit:** pieces, minutes, pages, chapters, calories, TL…
  - **target value**
  - **period:** daily, weekly, monthly, total or the goal's range
  - **aggregation:** sum, count, last value, highest value
  - **direction:** should increase (book pages) or should stay below a limit (budget, calories)
- `T2` An **entry** is a value entered into a tracker. It can optionally carry a short note.
- `T3` ~~An entry note is added to the object's process page as a dated line.~~ *(2026-12-06, owner decision, E7.7)* An entry note is stored with the entry and appears only in the tracker's list of entries; it does not create a page.
- `T4` Routines, tasks and goals calculate progress through this engine. Extra modules (calories, series, budget…) are specialised forms of this engine too.
- `T5` The user can create a general-purpose "Tracker" object. In marketing the product is presented as modules such as "book tracking", "course tracking", "calorie tracking".

### 5.6 Process page
- `S1` Every object can have an optional process page. It is created automatically when the first note is written. *(2026-12-06: entry notes no longer create a process page, `T3`.)*
- `S2` The process page lives inside a notebook:
  - for personal objects, in the user's default notebook,
  - for team objects, in the team's default notebook.
- `S3` The **last entry / last state line** appears on the object card and in the detail ("Stopped at Barre · 3 days ago").

### 5.7 Activity history
- `A1` Every meaningful change on objects (creation, completion, assignment, sharing, linking) is recorded as activity: who, what, when.
- `A2` A user sees the activity only of objects they can see.

## 6. Modules (core product)

### 6.1 Home: "Today"
- `H1` Today's routines; they can be checked off directly from here.
- `H2` Upcoming and overdue tasks.
- `H3` Active goals: actual progress and pace.
- `H4` **Forgotten:** active objects not touched for X days (X adjustable, default 7).
- `H5` A "Continue where you left off" list with last state lines.
- `H6` A short view of the open Work Session, if there is one.
- `H7` *(2026-12-11, owner decision, E7.8)* Above Today there is a **quick add** field (the N key focuses it). It does not create a task from a single line (`G2`): Enter opens the "New task" window carrying the typed text as the title. No natural-language parsing (`#tag`, `@tomorrow`) is done (§17).

### 6.2 Tasks
- `G1` A task has: title, description, start and end dates (optional), tags, linked pages, members.
- `G2` Every task has **at least 1 sub-item**. *(2026-12-06, owner decision, E7.7)* A task cannot be created without adding a sub-item; if the user tries, a warning appears next to the field (`UX2`). No sub-item is created automatically from the title.
- `G3` A task's completion percentage = completed sub-items / all sub-items.
- `G3a` *(2026-12-11, owner decision, E7.8)* The circle on the task row and **X** on the keyboard complete **all sub-items** of the task. Then a 5-second "Undo" notification appears; undoing returns only the sub-items completed by this action to their previous state.
- `G4` One or more people can also be assigned to sub-items. A sub-item is completed when **one** of the assigned people checks it.
- `G5` When a partner is added to a task, the partner gets an invitation notification. If they accept they are added; if they decline nothing happens.
- `G6` **The kanban is personal.**
  - Every user has their own columns, which can be customised.
  - Which of the user's columns a task sits in concerns only that user. It does not affect the task's real progress (`G3`).
  - When a new shared task comes to a user, it lands in that user's first column.
- `G6a` *(2026-12-06, owner decision, E7.7)* In a kanban column's header: a color palette that colours the column, arrows that move the column left/right, a rename field that opens when the name is tapped, and a faint but always visible delete icon (ADR-0012). Deletion asks for confirmation; the column's tasks move to the **Inbox**. The Inbox is the first column; it cannot be deleted or moved. There is no separate "options" menu for a column.
- `G7` Views: kanban and calendar. *(2026-12-04, E7.6: the list view was removed.)* Cards have no visible "Move" button; a card is moved by drag and drop, and with a screen reader or keyboard a "move to column" menu can be opened (ADR-0012).

### 6.3 Routines
- `R1` Recurrence types:
  - daily,
  - weekly (selected days),
  - monthly (selected days, e.g. 15 and 20; "the last day of the month" can also be chosen),
  - yearly (selected dates),
  - "every N days/weeks".
- `R2` Start and end dates are optional. A routine has a **time zone**; when the day ends is decided by this time zone.
- `R3` **Daily target count:** a routine can be done more than once a day (e.g. drink water 8/day). Default 1.
- `R4` **Partial completion counts:** if 5 were done on a day with a target of 8, that day counts as 5 (like 13/25 in a week).
- `R5` For shared routines a completion mode is chosen:
  - **Shared counter** (`pool`): whoever does it, it is added to the shared counter.
  - **Everyone separately** (`individual`): every assignee must complete their own target.
  - *(2026-12-06, owner decision, E7.7)* In the interface the modes are described with a sentence depending on the daily target. Target 1: "Biri yapsa yeter" (one person is enough) / "Herkes yapmalı" (everyone must) / "Sırayla" (in turns). Target N>1: "Toplam N kez (kim yaparsa)" (N times in total, whoever does it) / "Herkes N'er kez" (N times each) / "Sırayla" (in turns).
- `R5a` *(2026-12-06, owner decision, E7.7)* The completion mode is **versioned** like the plan (`R11`). A mode change applies from today on; past days are calculated with the mode of their time, so the heat map and streak are not broken. Entries made today move to the new mode as belonging to their person.
- `R6` **Duty/rotation mode:** the assignee of each occurrence rotates through an ordered member list (every occurrence or every week). People can swap among themselves.
- `R7` **Checking off in the past** is possible at most **3 days** back. This rule is enforced on the server, in the routine's time zone.
- `R8` **Heat map:** a view similar to GitHub's contribution squares. A square gets darker with that day's completion ratio.
- `R9` **Streak:** the **full** completion of consecutive **planned** occurrences. Unplanned days do not break the streak; partial days do not continue it. Today's occurrence does not break the streak until the day ends.
- `R10` The streak of a shared routine is shared. There is no separate "shared streak" feature for this.
- `R11` When a routine's plan changes, past occurrences and the past heat map are kept.
- `R12` A page can be linked to a routine and people (assignee, watcher) can be added. Routines have no sub-items.
- `R13` Reminder times can be set for routines (a notification is sent).
- `R14` *(2026-12-06, owner decision, E7.7)* **Routine–tracker link:** when creating or editing a routine, "Record to a tracker" can be chosen and one or more trackers linked. The link is made only if the routine and the tracker have **the same owner** and **the same members**; there are no mixed links (such as a shared routine with a personal tracker). While linked, a person added to or removed from one is added to or removed from the other too; whoever does it is warned beforehand. On every completion the completing person is asked for an amount (the last value prefilled, "Don't record" can be chosen) and the entry is written to the linked trackers. Undoing the completion deletes the entry; deleting the entry keeps the completion. Entering a tracker entry does not complete the routine.
- `R15` *(2026-12-12, owner decision, E7.8)* The card on the Routines screen shows a **strip of the last 7 days** ending today. Fully completed, partly done (`R4`), not done and unplanned days differ not only by color but also by shape. The strip only shows; checking off in the past is done from the routine's detail (`R7`).

### 6.4 Goals
- `D1` Start and end dates are **mandatory**.
- `D2` Tasks, routines, trackers and (through modules) module objects can be linked to a goal. Pages can be linked too, but pages do not affect progress.
- `D3` Progress is the **average** of the ratios of the linked objects; every object has equal weight. *(2026-12-06, owner decision, E7.7)* No manual weights are given; a large task expresses its size through its sub-items. The formulas are in [ARCHITECTURE.md §7](ARCHITECTURE.md).
- `D4` Two indicators are shown together:
  - **Actual:** over the whole period, e.g. "30%".
  - **Pace:** relative to the progress expected by today, e.g. "You are at 95% of the plan".
- `D5` Routines contribute to a goal only with occurrences **within the intersection of the goal's and the routine's date ranges**.
- `D6` On the goal screen the contribution of every linked object is visible separately. The calculation must be explainable.
- `D7` *(2026-12-06, owner decision, E7.7)* A goal's start and end dates can be changed after creation too, from the pencil icon next to the date. Progress and pace are recalculated.
- `D8` *(2026-12-06, owner decision, E7.7)* **Linking objects to a goal:** only the goal's owner and assignees can link. One of these conditions must hold:
  - **K1:** the linker is the owner of the goal and also the owner of the object.
  - **K2:** the object's members are the same as the goal's members. The linker need not own the object.
  - **K3:** the linker is the goal's owner or an assignee; the object is theirs and shared with nobody.
  - An object that includes someone not in the goal cannot be linked. If the condition fails, the reason is told next to the field (`UX2`).
- `D9` *(2026-12-06, owner decision, E7.7)* **Membership through a goal:** to an object linked with K1 and K3, the goal's members are added as **watchers**, "through the goal"; the linker is warned beforehand (`V7`). When a new member is added to the goal, they are added to these objects too. A person added through the goal cannot be removed from the object while they stay in the goal. When they leave the goal or the link is removed, only memberships that came through the goal drop; direct memberships stay.
- `D10` *(2026-12-06, owner decision, E7.7)* **Pending access:** if a person added to a goal later cannot see an object owned by someone else (linked with K2), the object's owner gets an "Add this person too" request. Until it is accepted the person does not see that object in the goal (`V9`) but sees the goal's total percentage. On the goal screen a yellow warning triangle appears on the person's avatar; tapping or hovering shows "Can't see X, waiting for the owner's approval".
- `D11` *(2026-12-12, owner decision, E7.8)* **Completed state:** the goal's owner and assignees mark the goal "completed" by hand and can reopen it. A goal does not complete by itself; the progress and pace calculations (`D3`, `D4`) and the linked objects are not affected. A completed goal is in the "Completed" tab on the Goals screen and does not appear among Today's active goals (`H3`). Completion is recorded as activity (`A1`).
- `D12` *(2026-12-12, owner decision, E7.8)* **Choosing a goal while creating:** the new task and new routine windows have an optional "Goal" field. Only goals the user can link to (`D8`) and that are not completed are suggested. If the goal has other members, the user is warned before linking (`D9`, `V7`). If linking fails, the object is still created and the user is told.

### 6.5 Trackers
- `K1` The user can create a general tracker (`T1`). When entering, they write the value and an optional note.
- `K2` For trackers in the "should stay below a limit" direction (budget, calories) the usage within the period and the remaining amount are shown.
- `K3` A tracker's history is shown with a chart.
- `K4` *(2026-12-06, owner decision, E7.7)* An entry (by whoever entered it or the tracker's owner) and a tracker (by its owner) can be deleted. A deleted tracker goes to the trash (`N4`).
- `K5` *(2026-12-06, owner decision, E7.7)* A tracker is created on a single screen. First, ready-made patterns are offered: **Accumulate** ("Biriktir"), **Stay within a limit** ("Sınırda kal"), **How many times I did it** ("Kaç kez yaptım"), **Follow the last value** ("Son değeri izle"), **My best value** ("En iyi değerim"). The form is filled in like a sentence, e.g. "At least 3 times every week"; periods are described in everyday language. Technical options such as aggregation are in a collapsed "Advanced" section.

### 6.6 Notebooks and pages
- `Y1` The note module's structure is **Notebook → Page**. A user can have several notebooks.
- `Y2` There are two kinds of ownership:
  - **Personal notebook:** owned by a person. By default only the owner sees it. The owner can add friends to the notebook; then it shows a "shared" badge in the UI. *(2026-12-06, owner decision, E7.7)* The owner can also add people to **a single page** without adding them to the notebook (`Y7`).
  - **Team notebook:** owned by a team. Visibility is chosen per notebook: the whole team or selected people.
- `Y3` Pages can be edited in real time by several people. **Under no condition is data lost.** Live cursors are shown and an older version can be restored from the version history.
- `Y4` Rich text is supported: headings, lists, to-do lists, code, quotes, tables. *(2026-12-06, owner decision, E7.7)* Rows and columns can be added to and deleted from a table; a table cannot be created inside a table; text in a cell wraps and does not overflow the content area. The toolbar shows the format at the cursor as selected. External embeds are supported too: YouTube, Google Drive, Spotify, SoundCloud and link previews. *(2026-12-12, owner decision, T8.1.6)* In the new client players are not played inside the app: they become a card showing the cover, title and source, and tapping it opens the content in the browser or its own app. **There is no file upload** (see §17).
- `Y5` Page ownership: a page's owner is the owner of the notebook it belongs to. **Editing permission is not ownership** (see §7).
- `Y6` *(2026-12-04, E7.6)* Layout: on a wide screen **notebook → page list → open page**. Next to the main sidebar there is an inner left menu: at the top the open notebook's name and a drop-down switch between notebooks (including new notebook and notebook settings), below it that notebook's pages; the open page is on the right. The last opened notebook and page are remembered; the address (URL; in the app a `routune://` link, `UX3`) carries the notebook and page. On a narrow screen one goes notebook → pages → page.
- `Y7` *(2026-12-06, owner decision, E7.7)* **Default notebook and shared page:** every user has a default notebook that cannot be deleted (it can be renamed). A page shared with a person appears in that person's default notebook. For someone who is not the owner, the page's place in a notebook is only a **placement** of their own; it gives nobody access and does not change ownership (`Y5`).
- `Y8` *(2026-12-06, owner decision, E7.7)* **Moving a page:** the owner can move their page between their own notebooks. Moving it to a shared notebook gives that notebook's members access to the page (`V7` warning first); when taking it out of a shared notebook, the people who will lose access are shown beforehand. Someone who is not the owner can move their placement only between their own private notebooks.
- `Y9` *(2026-12-06, owner decision, E7.7)* A fixed bar sits at the top of the page: linked objects as small chips, added people with their avatars, and those who have the page open right now with a green dot, from left to right. In the link picker the type of every result (task, routine, goal, tracker) is visible.

### 6.7 Work Session
- `W1` A session stays open until the user says **"Close session"**. A session is made of consecutive **slices**.
- `W2` Slice modes:
  - **pomodoro** (countdown; work, short break and long break durations are adjustable and *(2026-12-06)* can also be changed later within the session),
  - **stopwatch** (counting up),
  - **break**.
- `W3` When a slice is created, an object can optionally be chosen (task, routine, tracker…). When paused or stopped, the linked object can be changed; this change starts **a new slice**.
- `W4` Below the session the log of slices is shown ("45 min · Guitar course → 5 min break → 25 min · Report"). *(2026-12-06, owner decision, E7.7)* Pause, resume and stop are logged with their times; the work and break time of every slice is visible.
- `W5` A Work Session **completes nothing by itself**. Durations are recorded as statistics: daily total, total per object, past sessions. *(2026-12-06)* Per object: total time, number of sessions and average session length; today, this week and all time.
- `W6` **Shared session:**
  - Friends or members of the same object see the same timer. Everyone can pause and stop.
  - Every participant chooses the linked object **themselves**; everyone's log is their own.
- `W7` *(2026-12-04, E7.6)* Layout: on a wide screen the session (timer, controls, slice log) is on the left; today's total, total per object and past sessions (`W5`) are in narrow, collapsible widgets on the right. There is no separate page for statistics. On a narrow screen the widgets are collapsible sections below the session.
- `W8` *(2026-12-06, owner decision, E7.7)* What happens when the pomodoro time is up is a setting of the **session**: "Stop and save" (default) or "Keep counting" (the overtime is shown separately).
- `W9` *(2026-12-06, owner decision, E7.7)* When a pomodoro ends a notification is sent; optionally a bell sound plays.
- `W10` *(2026-12-06, owner decision, E7.7)* On entering Work Session, the list of open sessions (personal and shared) appears first; starting and joining a session are done from here. A shared session invitation lands in the notification centre. When someone closes the session for everyone, the others are shown "Session closed" and "Back to sessions".

### 6.8 Calendar
- `C1` The app has its own calendar view: task start/end dates, routine occurrences and goal ranges (day, week and month views).
- `C2` External calendar integration comes in a later phase (see ROADMAP): an iCal feed, then Google and Apple Calendar.

### 6.9 Global search
- `AR1` All object titles, descriptions, page contents and tags are searchable. Turkish is supported.
- `AR2` Results come **only from objects the user can see**.

### 6.10 Templates *(2026-12-06, owner decision, E7.7)*
- `ŞB1` Templates are only **goal templates**. There are no separate templates for tasks, routines, trackers or notebooks.
- `ŞB2` A goal template carries the goal and its linked tasks (with sub-items), routines, trackers and page skeletons, with dates relative to the goal's start. It is created with "Save this goal as a template". Everything created from a template is owned by the user and linked together.
- `ŞB3` A template is shared with selected friends or all friends (`V1`). The template screen has "Shared by me" and "Shared with me" sections. A public gallery is release work.

## 7. Sharing and visibility rules

This is the most critical section of the product. Every rule must be guaranteed by automated tests on the server.

- `V1` **Precondition for sharing:** to share an object with a person, one must be **friends** with them or **in the same team**.
- `V2` **Who can see a page** = the notebook's members ∪ the page's members *(2026-12-06, `Y7`)* ∪ those who can see **every** object the page is linked to.
- `V3` Access that comes through a link (inherited) follows the person's role on the linked object: *(2026-12-06, owner decision, E7.7)* the object's owner and assignee **view and edit** the page, a watcher only **views** it. Inherited access does **not** give the right to share, link, manage members or delete. An object linked to a page is not opened to the other people who see the page; this is shown when linking.
- `V4` Only the page's owner has the right to **link a page to an object**. On team pages this right can also be given to authorised roles. The linker must also be able to see the target object.
- `V5` Only the object's owner has the right to **add members to a shared object**. In teams this right is set in the role matrix.
- `V6` Only the owner has the right to **delete** a page or an object.
- `V7` **Warning beforehand:**
  - Before every action that would widen visibility, who will gain new access is clearly shown and confirmation is asked. Example: *"If you link this page, Ayşe and Mehmet will be able to see it too."*
  - This also applies when adding a member to an object that has linked pages. Example: *"The 2 pages linked to this task will also be shared with this person."*
  - *(2026-12-06)* The warning lists the objects that will gain new access with their names and types; the object the member is added to is not counted. If nobody gains new access, no warning is shown.
- `V8` **Automatic recalculation:** access is recalculated on any of these: linking or unlinking, adding or removing a member, a notebook membership change, a team role change, a change of a team object's visibility mode. Access that came through a removed link **drops automatically**.
- `V9` **Hidden links are invisible:** a person who can see a page but not the object it is linked to does **not even know the link exists**. No title, count or wording such as "a link you have no access to" is shown.
- `V10` **Losing access:** the open sessions of a user whose access is removed are cut at once. For example, an open page editing connection is ended.
- `V11` **"Why am I seeing this?"** A user can see by which path they reach an object: owner, member, team role or link.
- `V12` **The visibility mode of team objects** is chosen at creation:
  - **Whole team**,
  - **Assignees only.** In this mode the creator, the assignees and managers and the roles above them see it.
- `V13` **A link whose owner lost access is removed:** if a page's owner can no longer see an object their page is linked to, that link is removed automatically and the access that came through it drops (V8). So a link the owner cannot see (V9) does not leave the page open to others.

## 8. Friendship and social features

- `AK1` Friend requests can be sent, accepted or declined. Unfriending and **blocking** are possible.
- `AK2` A rate limit applies against request spam. A new request cannot be sent to the same person before the cooldown of a declined request ends. A blocked person cannot send requests, nudge or share.
- `AK3` **Nudge:** a person can nudge the same person at most **once** a day.
- `AK4` **Emoji reaction:** friends' completed routines, tasks and entries can get emoji reactions.
- `AK5` For objects tracked together with a friend (e.g. a series) both sides' progress is shown side by side.
- `AK6` *(2026-12-06, owner decision, E7.7)* **Username:** registration asks for a username instead of a name; there is no separate display name. It contains no spaces; it may contain letters (Turkish included), digits, `.` and `_`. It is unique regardless of case and Turkish characters: `ı/i`, `ö/o`, `ü/u`, `ç/c`, `ş/s`, `ğ/g` count as the same letter (names like `Ali`, `ALİ`, `alı`, `Çağrı`, `cagri` collide). The username is shown as written. It can be changed in Settings; a released name is not given to anyone else for 30 days. Adding friends and searching for people is done only by username; e-mail is hidden and never shown to another user anywhere.

## 9. Teams

- `TK1` A team can be created. A team has a name, a color and an optional logo.
- `TK2` **Joining:** a person added to a team gets a notification. If they accept they join the team; if they decline they do not. Assignments within a team are made directly, without approval.
- `TK3` Roles: **admin, manager, member, guest.** The admin edits the **role × permission matrix**. Examples of permissions in the matrix: creating objects, making assignments, inviting members, managing team tags, creating team notebooks, seeing the activity log.
- `TK4` For objects a manager creates, assignees are chosen separately. The creator need not be an assignee (`N3`). Managers and the roles above always see the completion state.
- `TK5` **Team settings page:** admins and managers manage members, roles, the permission matrix, tags and notebooks here. It is a settings screen, not a workspace.
- `TK6` **Team dashboard:** a view opened with the team filter. The team's active goals, routine adherence, overdue tasks and activity log appear here.
- `TK7` When a person leaves a team, the team's objects stay in the team and the person's access to them drops.

## 10. Notifications

- `BL1` Channels:
  - in-app notification centre,
  - push (desktop and mobile),
  - e-mail (for critical notifications and summaries).
- `BL2` Notification types: invitations (sharing a task, routine, goal, notebook, page or session, joining a team), a decline notice to the inviter when an invitation is declined (except friend requests; *2026-12-06*), assignments, routine reminders, nudges, emoji reactions, sharing changes, the "forgotten" reminder, the weekly summary.
- `BL3` The user can set the channel preference for every notification type.
- `BL4` *(2026-12-06, owner decision, E7.7)* Read notifications leave the main list and appear in the "Read" tab. The notification of an answered invitation no longer has Accept/Decline buttons; it states the result.

## 11. Summaries

- `OZ1` **Weekly summary:** completed routines, streaks, progress on goals, Work Session time per object and forgotten items.
- `OZ2` **Wrapped:** a visual summary of the past week, month and year. Exported as a shareable image (ADR-0026).
- `OZ3` Wrapped uses the same calculations as the weekly summary (`OZ1`): completed tasks and routines, the longest streak, progress on goals, Work Session time.
- `OZ4` Wrapped contains only the person's own data and objects they can see (`V1`–`V12`). The shared image contains only totals and the titles of objects the person owns; other people's object titles do not go into the image.
- `OZ5` The Wrapped card of the past period is visible on the home screen throughout the next period.
- `OZ6` The Wrapped image is generated on the device; no image is kept on the server (`§17`, no file upload).

## 12. Extra modules

- `M1` Extra modules are built on the core engine. They can be turned on and off per user or team. They may later be included in paid packages.
- `M2` First module package:
  - **Subscription tracking:** renewal dates, monthly or yearly recurrence and reminders. A subscription's fee lands in the budget as an automatic entry.
  - **Monthly budget tracking:** a tracker in the "should stay below a limit" direction. Can be per category.
- `M3` Later modules: calorie tracking, series/film tracking (shared progress with a friend), book and course tracking, belongings tracking ("where did I put what at home").

## 13. Account, privacy and legal

- `HS1` Sign-up methods: e-mail + password, sign in with Google, sign in with Apple.
- `HS2` **Account deletion flow:**
  1. The user is guided to transfer ownership of the shared objects they own or to leave the shares.
  2. If the user does not do this, after **30 days** ownership is transferred automatically to the oldest partner and the account is deleted (KVKK/GDPR right to erasure).
- `HS3` The user can export their data (JSON and Markdown).
- `HS4` The product is not a medical record system and is not positioned as one.
- `HS5` The privacy policy and the KVKK information notice must be ready before the closed beta.
- `HS6` *(2026-12-06, owner decision, E7.7)* The username (`AK6`) and password can be changed in Settings. When the password changes, the other sessions are closed.

## 14. Connection policy (online only)

- `BP1` If there is no connection when the app opens, the content is not entered. A "No connection" screen and a "Try again" button are shown. Nothing is shown from a cache either.
- `BP2` If the connection drops while the app is open, a layer covering the screen appears ("Connection lost, reconnecting…") and no action can be taken. When the connection returns the layer goes away and the data is refreshed.
- `BP3` An action being sent at the moment of the drop is not silently lost: it is either confirmed or a "could not be saved" error is shown. What was typed in the form is kept.
- `BP4` Changes typed on a page just before the drop are sent automatically when the connection returns.
- `BP5` The connection is not checked every second. It is checked through operating system events, the WebSocket liveness signal and failed requests.

## 15. Platforms and distribution

- `PL1` *(2026-12-12, owner decision, ADR-0032)* Platforms: **macOS, Windows, Android and iOS**. All come from a single Rust + Slint code base; no WebView or browser engine is used. iOS is **not distributed**; it is kept ready to build and distribute. **Linux and the web are out of scope.**
  - The web app gets no new development and no new version is published. The last version in production stays open until the new app is ready and users have moved (T8.9.6).
- `PL2` *(2026-12-12, owner decision)* The interface is written for the four platforms from the start, and narrow screens, touch, keyboard and screen readers are handled together on every screen. The new app does not replace the old one before it meets every rule the old one meets (T8.9.2).
- `PL3` The **closed beta** is run with friends and family. *(2026-12-12)* For distribution `.dmg` (macOS), `.exe` (Windows) and `.apk` (Android) are built. Updates come as new packages: the desktop updates itself, Android finds the new package and starts the installation.
  - Desktop packages have no Apple or Windows code signature (ADR-0026). The operating system warnings are explained in the installation notes.
- `PL4` There is no store release: the App Store release is on hold, there is no Play Store release (ADR-0026).

## 16. Revenue model (draft)

- `GM1` Freemium + subscription. Candidates for paid packages: extra module packages, team features, advanced summaries and statistics, later a file upload quota.
- `GM2` **Constraint:** Apple and Google require their own payment systems for digital subscriptions sold inside the app. So in-app purchase (IAP) is needed on mobile; on the desktop a payment provider (Stripe etc.) can be used. Details will be settled in the monetization phase.
- `GM3` Package contents and prices are not decided yet.

## 17. Out of scope and backlog

**Out of scope (decided):**
- Offline use (`BP1`–`BP5`).
- AI features: not for now, because of cost.
- File, audio and photo upload: solved with embeds.
- Use as a medical record.

**Backlog (later phases):**
- One-way import from Notion (Notion → app).
- Two-way integration with Google and Apple Calendar.
- Creating objects with natural language.
- File upload with a quota (paid).
- Moving to a Zanzibar-based permission service (only if scale requires it).
- Import from Todoist, Habitica and similar apps.
