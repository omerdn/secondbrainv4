# F8 migration gate: spike report

T8.1.6 (#678) · 2026-12-12 · Status: **approved** (owner, 2026-12-12)

## Result and recommendation

Moving to Slint is technically feasible; the biggest risk, our own editor, worked and edited the same page together with today's web editor. **Recommendation: proceed to E8.2.** Before approval the Windows package should be opened on a real computer; no Windows trial was done.

There are two risks that do not stop the move but must be accepted knowingly:

1. **The screen reader does not work on Android today.** Slint 1.19.1 gives TalkBack an empty screen. The fix is under review upstream ([slint-ui/slint#14976](https://github.com/slint-ui/slint/pull/14976)). If it does not arrive in time we use a patched copy of Slint.
2. **Frames are dropped while scrolling with a finger on Android** (32–38 frames/s on the emulator; 61 after letting go). Must be measured on a real phone.

## Criteria

| Task | Criterion | Status |
|---|---|---|
| T8.1.2 Platforms | Start, sign-in, list, theme on macOS, the iOS simulator and Android | Met (Android: emulator) |
| | The Windows package opens on the owner's computer | **Waiting**: the package is built in CI |
| | Renderers compared, ADR written | Met (ADR-0033) |
| T8.1.3 Editor | The same page is edited at the same time as the web editor; unknown content is kept; latency is measured | Met (ADR-0034) |
| T8.1.4 Mobile text | Turkish, correction, suggestions, clipboard, handles tried | Tried. Works on Android (not tried with a Turkish keyboard); no suggestions or correction on iOS |
| | The field stays visible when the keyboard opens | Met |
| | Navigation with TalkBack, VoiceOver, Narrator | **Partly**: TalkBack does not work; on VoiceOver only the element tree was verified; Narrator waiting |
| | Gaps and bridges, ADR | Met (ADR-0035) |
| T8.1.5 Board and motion | Moving, edge scrolling, long press, 1,000 cards, idle CPU | Met (ADR-0036); Android frame rate is an open risk |

No trial was done on a real phone.

## Compared with the old client

| | Old (Expo, Tauri) | New (Slint spike) |
|---|---|---|
| Memory on desktop | About 470 MB (0.2.0, all processes, one measurement) | 108–145 MB (spike, 500 rows, one measurement). Not the full app; it will grow |
| Idle CPU | Not measured | Close to zero |
| Package | — | macOS 22 MB, Windows 29 MB, Android 20 MB (uncompressed program file and APK) |
| Editor | Ready-made component (TipTap), WebView on mobile | Our own code: so is its maintenance |
| Mobile updates | Over the air (OTA) | Every change needs a new package |

## Decision: embedded players (`Y4`)

Without a WebView, YouTube, Spotify, SoundCloud and Drive players cannot run inside the app. **Recommendation:** a card showing the cover image, title and source; tapping it opens the content in the browser (or its own app, if there is one). The record in the document does not change. This narrows `Y4`'s "embeds are supported", so it is a PRD change and needs approval.

The alternative is to put the platform WebView over the window just for this; it breaks ADR-0032's WebView ban and brings scrolling and layering problems.

## Proposed changes to the F8 plan

Applied to the ROADMAP and the issues (T8.2.11 #761, T8.2.12 #762).

| Task | Change |
|---|---|
| New: T8.2.11 | TalkBack on Android: follow the upstream change, use a patched Slint if it does not arrive in time · M |
| New: T8.2.12 | Frame rate, keyboard and editor trial on a real Android phone; fix if frames are still dropped · M |
| T8.3.2 | Icons as SVG, the code font embedded too (missing glyphs seen on Android) · M, unchanged |
| T8.3.7 | Pass the system's "reduce motion" setting to our animations; give every editor block to the screen reader · M → L |
| T8.5.1 | Board rules and interaction exist in the spike · L, unchanged |
| T8.6.7 | Card display only (if the decision above is approved) · M, unchanged |
| T8.6.8 | Handles, menu and keyboard mapping exist in the spike; iOS suggestions depend on upstream · L, unchanged |

The other tasks and sizes look realistic. The two most uncertain pieces of work are tables (T8.6.5) and the mobile editor (T8.6.8).

## Open issues tied to the old client

The owner approved the recommendations; those marked "Close" were closed on 2026-12-12.

| Issue | Recommendation |
|---|---|
| #78 Sign in with Google on Android | Close; T8.4.3 (#699) covers it |
| #164 Android compatibility round | Close; T8.8.6 (#742) and T8.9.2 (#748) cover it |
| #166 Push notifications with FCM | Keep open; the server side stands, the client side is rewritten for Slint |
| #167 Web Push | Close; the web is out of scope |
| #171 In-app feedback | Keep open; its interface is built in Slint |
| #173 Beta installation guide | Close; it describes the old packages, the new one is written with T8.9.3 (#749) |
| #395 Payments with Stripe | Keep open, in the v1 release; its "web" part is narrowed to a payment page opened in the browser |

## Worth knowing

- **Concurrent type change:** while someone turns a paragraph into a heading or a list, letters another person types into the same paragraph at that very moment can be lost (a limit of Yjs). In a mixed trial 13 of the web's 417 letters were missing; the exact cause was not isolated. Trials with only typing and Enter lost nothing. Handled in T8.6.11.
- **Windows:** the package needs the Microsoft Visual C++ Redistributable; the installer (T8.8.3) must include it.
- **Addresses:** the shareable address in `UX3` and `Y6` is interpreted in the new client as a `routune://` link.
- **Web:** stays open, frozen, until T8.9.6; if a critical bug or vulnerability turns up, you are asked.
- **Merge:** #756–#759 are stacked on each other. The owner approved merging without waiting for the Windows trial; #674 and #676 stayed open.

## Owner's decisions (2026-12-12)

1. Moving to E8.2 approved; ADR-0032 and 0033–0036 became "Accepted".
2. `Y4`: players are a card that opens in the browser.
3. The Windows package will be tried later ([steps](../spikes/slint/README.md)); if there is a problem it is fixed as separate work.
4. #78, #164, #167 and #173 closed.
