# Routune — design handoff package (Design language 1.0)

This folder holds Routune's new interface design. Goal: turn the app's current look into this design. **These files are not working code but a reference source.** Take the values (color, spacing, corners, font size) exactly from here; build the structure with the project's own component system.

Visual preview (design canvas): https://claude.ai/code/artifact/c4b33592-34a8-46d9-9a5b-154ca8241841

> **Single source:** the new client's theme is generated from `tokens/tokens.css` at build time; values change there. The file's "Component states" section was added to the package later, from the `EtkilesimDurumlari` screen (T8.3.1).
>
> **Implementation target (ADR-0032):** the design is built as Slint components (E8.3). From the CSS, Tailwind and HTML notes below only the values and the behaviour are taken; web equivalents such as `<button>`, `aria-label`, `lang="tr"` are provided by Slint's accessibility roles, labels and language setting.

The file and folder names are Turkish (`ekranlar` = screens, `temel` = basics, `bilesenler` = components, `sayfalar` = pages, `pencereler` = windows). The texts inside the screens are the product's Turkish copy.

---

## Folder layout

```
tokens/
  tokens.css            CSS variables (Day + Evening theme), base styles
  tailwind.preset.js    The same values as a Tailwind preset (bound to the CSS variables)
ekranlar/
  temel/
    TasarimDili-Temeller.dc.html     Principles, voice and tone, color palette, type colors
    TasarimDili-YapiTaslari.dc.html  Typography, spacing, corners, depth, base components, motion, accessibility
    Bugun-Masaustu.dc.html           Today screen (Day)
    Bugun-Mobil.dc.html              Today screen, mobile 390 px (Evening theme)
  bilesenler/
    Sidebar.dc.html                  Side menu (prop: active = bugun | gorevler | rutinler | …)
    Topbar.dc.html                   Top bar (search, calendar, notifications, profile)
  sayfalar/
    Gorevler.dc.html                 Board view, filters, card, add column
    Rutinler.dc.html                 Routine cards, +1, last 7 days, streak
    Hedefler.dc.html                 Goal card, progress ring, linking, description panel
    Takipler.dc.html                 Automatic tracker (study time) + tracker type choice
    CalismaOturumu.dc.html           Starting a session, statistics, history
    CalismaOturumu-OdakModu.dc.html  Active session, full-screen timer (Evening theme)
    Defter.dc.html                   Page list + editor + "/" block menu
  pencereler/
    YeniGorev.dc.html                New task window
    YeniRutin.dc.html                New routine window
    GorevDetay.dc.html               Task detail panel opening from the right
    KomutPaleti.dc.html              ⌘K command palette
    EtkilesimDurumlari.dc.html       All hover / pressed / focus / disabled / loading states,
                                     form errors, board card states, menu, notification, confirmation, empty states
```

## Reading .dc.html files

- Each file is the HTML of one screen. Styles are written **inline** (`style="…"`); values are read from there.
- `<x-dc>` is a wrapper; ignore it. `<helmet>` holds the font link and the hover classes (`.btn-p:hover` etc.).
- `<dc-import name="Sidebar" active="gorevler">`: means the `bilesenler/Sidebar.dc.html` component is placed at that point.
- `<sc-for>`, `<sc-if>` and `{{ … }}` in `Sidebar.dc.html`: loop, condition and value placeholder. The list of menu items and the active item style are in `renderVals()` at the bottom of the file.
- `<script src="./support.js">` and the `data-dc-script` block belong to the design tool; they are not carried into the app.
- In the window files the grey boxes behind are only there to show context; what is to be implemented is the window itself.

## Implementation order (recommended)

1. **Design variables:** `tokens/tokens.css` (or the Tailwind preset). Fonts: Bricolage Grotesque (headings), Figtree (text), Newsreader (notebook text only).
2. **Base components:** Button (primary, secondary, quiet, soft, danger × default, hover, pressed, focus, disabled, loading), Input, Textarea, Select, Checkbox, Switch, SegmentedControl, FilterPill, Badge, Card, TaskCircle, RoutinePips, Tooltip, Menu, Toast, Dialog, Drawer, EmptyState. Reference: `pencereler/EtkilesimDurumlari.dc.html` and `temel/TasarimDili-YapiTaslari.dc.html`.
3. **App skeleton:** side menu (Focus / Tracking / Organize groups, Archive and Trash at the bottom), top bar.
4. **Screens:** Today → Tasks → Routines → Goals → Trackers → Study session (+ focus mode) → Notebook.
5. **Windows:** New task, New routine, Task detail, ⌘K.
6. **Evening theme, transitions, keyboard shortcuts.**

## Rules

- **Do not round values.** Use the px, color and shadow values in the files exactly; if a matching variable exists, use it.
- **Sample data is not real data.** The content in the screens (deneme8, rutin12, project delivery, dates, numbers) is only an example. Everything must come from the existing API/data layer. Texts in square brackets such as `[alt adım adı]` are placeholders.
- **Do not break existing behaviour.** This work is a visual redesign; touch the data model and the API only if a screen really needs it, and say so separately.
- **States are mandatory.** Every interactive element has hover, pressed (`active`), keyboard focus (`focus-visible`) and disabled states. Transitions are 150 ms ease-out.
- **Accessibility:** use real `<button>`, `<a>`, `<label>`; `aria-label` on icon buttons; touch area at least 44 × 44 px; text contrast at least 4.5:1; state is never conveyed by color alone.
- **Responsive design:** the desktop screens are drawn at 1440 px; on a narrow screen the side menu moves to the bottom or into a drawer. For the mobile layout follow `temel/Bugun-Mobil.dc.html` (bottom tab bar + a "+" button in the middle).
- **Turkish upper case:** the page must have `lang="tr"` (i → İ with `text-transform: uppercase`).
- **Numbers** with `font-variant-numeric: tabular-nums`.

## Copy changes (voice and tone)

The copy is Turkish, as shown in the product.

| Place | Now | New |
|---|---|---|
| Today heading | Bugün | İyi akşamlar/İyi günler, {ad} + a one-sentence summary of the day |
| Overdue section | Gecikenler | Önce bunu hallet |
| Overdue info | 1 gün gecikti | Dün bitecekti |
| Routine action | İşaretle | +1 (aria-label: "… bir tekrar ekle") |
| Empty: upcoming | Önümüzdeki 7 günde bitecek görev yok. | Önümüzdeki 7 gün sakin. Küçük bir görev planlamak için iyi bir zaman. |
| Empty: goal | Bugün süren hedef yok. | Şu an süren bir hedefin yok. + "Hedef oluştur" |
| Board column | In progress | Sürüyor |
| Labels in the top bar | task · not · rutin · hedef · görev | Removed from the top bar; one language, one concept: Görev, Rutin, Hedef, Not |
| Sub-breakdown | 0/1 alt kırılım | 0/1 alt adım |

## In the design but not yet in the app

These are separate from the visual change; they must be handled separately and not added to the data model without approval:

- Natural-language parsing in the quick-add field (`#tag`, `@tomorrow`, `!important`)
- Board / list switch and quick filters for tasks
- "Specific days" and "X times a week" frequencies, daily repetition count and reminder time for routines
- Last 7 days and streak on the routine card
- Tracker types (number, yes/no, duration, scale)
- A note line in focus mode (the note is added to the Inbox when the session ends) and +5 min
- "/" block menu and a "Create task" block in the notebook
- ⌘K command palette and keyboard shortcuts (N new task, R new routine, O session, J/K move between rows, X complete)
- An "Undo" notification after completing
