# Slint spikes (E8.1)

Temporary trial code (ADR-0032). Not product code; it is its own Cargo workspace and is not part of the required CI checks. It is deleted once the new client is set up in E8.2.

## Running

First you need the local server (`pnpm db:up`, `cargo run -p app`) and a local test account. The script creates the account and 500 tasks; write the e-mail and password, separated by a space, into the `.local` file (not in git):

```bash
python3 scripts/seed.py <e-mail> <password> 500
```

| Platform | Command |
|---|---|
| macOS | `cargo build --release --bin slint-spike`, then `./scripts/run-mac.sh` |
| iOS simulator | `./scripts/ios-sim.sh` → `target/SlintSpike.app` |
| Android (arm64) | `ANDROID_HOME=… ANDROID_NDK_HOME=… ./scripts/android.sh` → `target/slint-spike.apk` (needs NDK r30) |
| Windows | `cargo build --release --bin slint-spike` |

A push to `spike/**` branches builds the Windows and Android packages (`.github/workflows/slint-spike.yml`); the packages are in the run's "Artifacts" section.

Helper variables: `SPIKE_LOGIN="server|e-mail|password"` signs in directly, `SPIKE_SNAPSHOT=file.png` writes the screen and quits, `SPIKE_DARK=1` turns on the Evening theme, `SLINT_BACKEND=winit-skia|winit-femtovg|winit-software` picks the renderer.

## Trying it on Windows

1. Download and unpack the `slint-spike-windows` package of the latest run.
2. Run `slint-spike.exe`. It is unsigned, so if SmartScreen warns: "More info → Run anyway".
3. If it says `VCRUNTIME140.dll` is missing, install the Microsoft Visual C++ Redistributable (x64).
4. The server address is filled in (`https://api.routune.dev`); sign in with your own account. **Caution:** what you write on the "Page" tab and the cards you move on the "Board" are saved to your real account. First create an empty trial page on the web and write only there; put back any card you move on the board.
5. **Tasks:** does the window open, Turkish letters and text sharpness, scrolling, the "Evening" button.
6. **Page:** on the trial page: typing, Enter, selecting with the mouse, Ctrl+B, Ctrl+C / Ctrl+V, Ctrl+Z.
7. **Board:** drag a card to another column with the mouse; does the column scroll when you hold it at the bottom edge?
8. **Narrator** (Ctrl+Win+Enter turns it on and off): does it read button names and fields while moving with Tab?
9. CPU in Task Manager while idle.

## Editor trial (T8.1.3)

The code is under `src/editor/`: `doc.rs` (document), `layout.rs` (layout), `core.rs` (cursor and commands), `view.rs` (window and `/collab`). Tests: `cargo test --release --lib`.

- Filling an empty page: `TOKEN=… cargo run --release --example fill -- ws://127.0.0.1:8080 <page id> 10000`
- `SPIKE_PAGE=n` opens the n-th page after sign-in; `SPIKE_SERVER` changes the server.
- `SPIKE_TYPE=200` presses 200 keys and writes the latency. `SPIKE_COUNT=letters|enter` types only `Q` (loss count), `SPIKE_STORM=1` performs mixed operations, `SPIKE_DUMP=file` writes the document at the end.

When trying it together with the web editor, both clients must connect to **the same server process**; editing rooms are in the server's memory.

## Board trial (T8.1.5)

Rules in `src/board.rs`, view in `ui/board.slint`. `SPIKE_TAB=4` opens the board. `SPIKE_DEMO=board|board-mid|board-edge` moves cards, `SPIKE_BENCH=1` scrolls and writes frame times (with `SLINT_BACKEND=winit-femtovg`; Skia gives no notifications on macOS). On Android, when measuring frame rate the emulator must be started with `-gpu host`; with the default software rendering every app gets about 6 frames per second.
