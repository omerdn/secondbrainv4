# Routune desktop (Tauri 2)

> **Old client (ADR-0032):** this app is frozen; no new `desktop-v*` tag is pushed. Moving installed apps to the new client is T8.8.4 and uses the update signing key described here. There is no Linux package any more.

Desktop app that packages the production build of the web client (`apps/client`). Decisions: ADR-0020 (bearer session, Rust WebSocket) and ADR-0023 (distribution and updates).

- The session token is kept in the operating system's secure store: macOS Keychain, Windows Credential Manager, Linux Secret Service (`session_token_*` commands, `src-tauri/src/lib.rs`).
- The `/ws` connection is opened on the Rust side with `tauri-plugin-websocket`.
- The app runs from the `tauri://localhost` (macOS/Linux) or `http://tauri.localhost` (Windows) origin. `CORS_EXTRA_ORIGINS` on the server must contain these two addresses.

## Building locally

```bash
EXPO_PUBLIC_API_URL=https://api.routune.dev pnpm --filter @secondbrain/desktop build
```

Outputs are written under `src-tauri/target/release/bundle/`. `pnpm --filter @secondbrain/desktop build:app` makes a quick debug `.app`.

For a debug package connected to the local server:

```bash
EXPO_PUBLIC_API_URL=http://127.0.0.1:8080 pnpm --filter @secondbrain/desktop build:app
```

- The address must be `127.0.0.1`, not `localhost`: WKWebView resolves `localhost` to IPv6 (`::1`), while the local server listens only on IPv4.
- Local builds have version `0.0.0`, and with that version the updater is off (T7.4.3); otherwise the package would replace itself with the production version on first start. To try the updater locally, give a version by hand: `--config '{"version":"0.0.1"}'`.
- If `TAURI_SIGNING_PRIVATE_KEY` is not set, the build fails at the update signing step after making the package; the `.app` is still created.

## Publishing a version

Push a tag of the form `desktop-v<version>` (e.g. `git tag desktop-v0.1.0 && git push origin desktop-v0.1.0`). `.github/workflows/desktop-release.yml` builds the following and attaches them to a normal release on GitHub (not a pre-release; the updater reads `releases/latest`):
- macOS: universal `.dmg` (Apple Silicon and Intel)
- Windows: `.exe` (NSIS installer)
- Linux: AppImage and `.deb` (the `.deb` does not update itself; updates come to the AppImage)

The version number is taken from the tag.

## Installation for beta users

Step-by-step installation and getting past the unsigned-app warnings: [docs/BETA-INSTALL.md](../../docs/BETA-INSTALL.md).

## Deep links (T4.1.5)

`routune://<path>?<query>` links open the app (or bring it to the front) and go to the matching screen. For example `routune://verify-email?token=…` opens the verification screen. Links only trigger navigation inside the app; other schemes and `..` path segments are ignored (`src/lib/desktop-links`). macOS registers the scheme from the app bundle; Windows and Linux register it at start. No second window is opened (single instance).

## Automatic updates (T4.1.4)

- On every start the app looks at `https://github.com/omerdn/secondbrainv4/releases/latest/download/latest.json`. If there is a newer version it downloads it, installs it and restarts, showing a "Routune is updating" screen meanwhile. If the check or the download fails, the current version keeps running.
- Updates are signed with Tauri's own key; the public key is in `tauri.conf.json` (`plugins.updater.pubkey`). A package whose signature does not match is not installed. This signature is not an Apple or Windows certificate; the operating system warning on first install still appears.
- The private key and its password are in GitHub secrets: `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Their backups are on the owner's Mac, in `~/.tauri/routune-updater.key` and `~/.tauri/routune-updater.password`. **If the key is lost**, existing installations do not accept new versions; users have to install the new version once by hand.
- Only versions built from a tag update themselves. In local builds with version `0.0.0` the updater plugin is not loaded; the check fails and the app keeps running.
- End-to-end trial (T7.4.3, with unsigned packages on macOS): install the old `.dmg`, push a new `desktop-v*` tag, open the app once the release is published. The update screen appears, the app restarts and **Routune → About Routune** shows the new version. Because the updater downloads the package itself, the Gatekeeper warning appears only on the first install.
- `releases/latest` points to the newest release on GitHub that is **not a pre-release**. That is why desktop releases are published as normal releases and mobile releases as pre-releases.
