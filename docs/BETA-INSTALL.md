# Routune closed beta: installation guide (T4.4.1, ADR-0023, ADR-0024)

This document is for beta users. It explains how to install Routune on the web, on the desktop (macOS, Windows, Linux), on Android and on iPhone. The packages are not in a store but on GitHub Releases: <https://github.com/omerdn/secondbrainv4/releases>.

> This guide is for **today's** app. Routune is moving to a new app (ADR-0032); until it is ready, the web version and the installed apps keep working but get no new features. The new app will come out for macOS, Windows and Android; there will be no Linux or iPhone package. The guide will be renewed with the first new packages (T8.9.3).

You sign in with the same account on every platform. On the first sign-in (and when the texts are updated) you are asked to accept the privacy policy, the KVKK information notice and the terms of use.

## Web

1. Open <https://app.routune.dev> in a browser.
2. Create an account or sign in with Google/Apple.
3. For push notifications: **Notifications → Preferences → "Push notifications in this browser" → On**, and answer "Allow" to the browser's question. Works in Chrome, Edge, Firefox and Safari.
   - **iPhone/iPad:** open the page in Safari, choose Share → **Add to Home Screen** and open Routune from the icon on the home screen. iOS gives push notifications only to a web app added this way.

## Desktop

On the release page open the `desktop-v…` version and download the file for your platform. The packages are unsigned (no paid Apple/Windows certificate); the operating system warns on first start, which is expected.

| Platform | File | Installation |
|---|---|---|
| macOS (Apple Silicon and Intel) | `.dmg` | Open the `.dmg` and drag Routune into the **Applications** folder. If a "developer cannot be verified" warning appears on first start, **right-click the app → Open → Open**. If there is no "Open" option: **System Settings → Privacy & Security → Open Anyway**. This is needed only once. |
| Windows | `.exe` | Run the file. At the "Windows protected your PC" (SmartScreen) warning choose **More info → Run anyway**. |
| Linux | `.AppImage` (recommended) or `.deb` | Make it executable with `chmod +x Routune_*.AppImage` and open the file. On Debian/Ubuntu `sudo apt install ./Routune_*.deb` also works, but the `.deb` does not update itself; you have to install new versions by hand. |

The desktop app finds and installs new versions itself; you do not need to do anything for later versions.

## Android

1. On the release page open the `mobile-v…` version and download `routune-<version>.apk` to your phone.
2. Open the file. If the phone asks, give the app you downloaded with (e.g. Chrome, Files) permission to **install unknown apps**.
3. Choose **Install**.

New versions install over the old one; your data is on the server, so nothing is lost.

## iPhone

There is no paid Apple Developer account, so the app is installed signed with your own Apple ID.

1. Install [Sideloadly](https://sideloadly.io) or [AltStore](https://altstore.io) on your computer (Mac or Windows).
2. Download `routune-<version>-unsigned.ipa` from the `mobile-v…` version on the release page.
3. Connect the iPhone to the computer with a cable. In Sideloadly/AltStore choose the `.ipa` file and install it with your own Apple ID.
4. On the iPhone, under **Settings → General → VPN & Device Management**, **trust** your own developer profile.
5. On iOS 16 and later you may be asked to turn on **Settings → Privacy & Security → Developer Mode**; turn it on and restart the phone.
6. **Renew every 7 days:** with a free Apple ID the signature is valid for 7 days. When it expires the app does not open; install again with the same steps in Sideloadly, or keep AltStore's automatic renewal on (computer and phone must be on the same Wi-Fi). Your data is on the server, so nothing is lost when renewing.

## Updates

- **Web:** always the latest version.
- **Desktop:** updates itself.
- **Mobile:** small updates download automatically when the app starts. For large updates the app shows a "download the new version" screen; install the new package with the steps above.

## Troubleshooting

- **"No connection" screen:** Routune works only online. Check your internet connection and choose **Try again**.
- **"Legal texts" screen after sign-in:** appears once when the texts are updated; read and accept them.
- **No push notifications in the browser:** in the browser's site settings the notification permission for Routune must be "Allow"; make sure the operating system's notification settings allow the browser.
- **The app does not open on iPhone:** the 7-day signature has expired; install again.

## For developers

Building the packages and the keys: [apps/client/BETA.md](../apps/client/BETA.md) (mobile), [apps/desktop/README.md](../apps/desktop/README.md) (desktop).
