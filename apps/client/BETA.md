# Routune mobile beta: packages and installation (T4.2.5, ADR-0023)

> **Old client (ADR-0032):** this app is frozen; no new `mobile-v*` tag is pushed. The Android signing key and package name are also used by the new client (T8.8.5). The OTA setup below does not exist in the new client.

There is no store release; packages are distributed through GitHub Releases. A new version is published with a `mobile-v<version>` tag:

```bash
git tag mobile-v0.1.0 && git push origin mobile-v0.1.0
```

`.github/workflows/mobile-release.yml` builds the following against the production API and attaches them to a **pre-release**:

| File                                  | For                                                                                             |
| ------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `routune-<version>.apk`               | Android phones. Signed with the permanent Routune key; a new version installs over the old one. |
| `routune-<version>-unsigned.ipa`      | iPhone (with Sideloadly/AltStore).                                                              |
| `routune-<version>-ios-simulator.zip` | The Xcode simulator on a Mac.                                                                   |

Releases are published as pre-releases because `releases/latest` must always point to the newest desktop version: the desktop updater reads it (T4.1.4).

## Installation

Step-by-step installation for beta users (Android, iPhone, desktop, web): [docs/BETA-INSTALL.md](../../docs/BETA-INSTALL.md).

- The first APK, sent by hand on 22 November 2026, was signed with the debug key. Whoever installed that version must delete it once before the first version signed with the permanent key.
- **iOS simulator (Mac + Xcode):** unzip and install with:

  ```bash
  xcrun simctl install booted Routune.app
  ```

## Keys

- The Android signing key is in GitHub secrets: `ROUTUNE_KEYSTORE_BASE64`, `ROUTUNE_KEYSTORE_PASSWORD`, `ROUTUNE_KEY_ALIAS`, `ROUTUNE_KEY_PASSWORD`. Its backup is on the owner's Mac, in `~/.routune-android/`. **If the key is lost**, a new APK cannot be installed over the old one; everyone has to delete the old app and install again.
- Signing is done by `plugins/with-release-signing.js`. If `ROUTUNE_KEYSTORE_FILE` is not set (local builds), the template's debug signature is used.
- The version enters `app.config.ts` as `APP_VERSION` (from the tag) and the build number as `APP_BUILD_NUMBER` (the CI run number). Android installs a new APK over the old one only if its build number is larger.

## Over-the-air (OTA) updates (T4.2.6)

- Installed apps ask `https://api.routune.dev/updates/manifest` on every start (`expo-updates`). If there is a new JS bundle, they download it and apply it **on the next start**. So interface and business logic changes reach users without installing a new APK/IPA.
- On every merge to `main`, the deploy exports that commit's JS bundle for iOS and Android and uploads it to the server (`.github/workflows/deploy.yml`, `server/crates/updates`).
- Updates are bound to the **runtime version**, the fingerprint of the native layer (`runtimeVersion.policy: fingerprint`). A native change (a new native library, permission, icon, Expo SDK) changes the fingerprint; old apps never see that update. Then a new `mobile-v*` version (new APK/IPA) is needed.
- The server keeps the last 3 updates per runtime. If there is no update it returns 204 and the app goes on with what it has.
- No code signing is used; HTTPS provides the security (ADR-0023).

## Lowest supported version (T4.2.7)

If a native or protocol change leaves old installations incompatible, raise `MIN_VERSION_DESKTOP` / `MIN_VERSION_IOS` / `MIN_VERSION_ANDROID` in the server's `.env` (e.g. `0.2.0`) and restart the server. Older apps then stay on a "New version required" screen at start; its button opens the `DOWNLOAD_URL_*` address. If the check fails, the app is not blocked.
