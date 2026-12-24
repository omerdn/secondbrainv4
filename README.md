# Routune downloads

The packages of Routune for macOS, Windows and Android are under [Releases](https://github.com/omerdn/secondbrainv4/releases); take the newest `client-v…` version. Routune is in closed beta. Its source is not public; this repository holds only the packages.

There is no web version and no iPhone package. Routune works only online.

You sign in with the same account on every platform. On the first sign-in (and when the texts are updated) you are asked to accept the privacy policy, the KVKK information notice and the terms of use.

## macOS (Apple Silicon and Intel)

1. Download `Routune-<version>.dmg`.
2. Open the `.dmg` and drag Routune into the **Applications** folder.
3. Open Routune. The package is not signed with a paid Apple certificate, so macOS stops it the first time ("Routune" cannot be opened / Apple could not verify it). Choose **Done**, then open **System Settings → Privacy & Security**, scroll down and choose **Open Anyway** next to Routune, then confirm with your password. This is needed only once.

## Windows (10 and 11)

1. Download `Routune-<version>-setup.exe`.
2. Run it. At the "Windows protected your PC" (SmartScreen) warning choose **More info → Run anyway**: the package has no paid Windows certificate.
3. Follow the installer. Routune is added to the Start menu.

## Android (8.0 and later)

1. Download `routune-<version>.apk` on your phone.
2. Open the file. If the phone asks, allow the app you downloaded with (e.g. Chrome, Files) to **install unknown apps**.
3. Choose **Install**.

## Updates

- **macOS and Windows:** the app finds a new version itself, downloads it in the background and asks to restart. The package is checked with Routune's own signature before it is installed.
- **Android:** when a new version is out, the app shows a quiet "new version available" note. **Update** opens the release page; install the new APK the same way, over the old one. Your data is on the server, so nothing is lost.
- If your version is too old for the server, the app shows a blocking "update required" screen with the same download button.

## Troubleshooting

- **"No connection" screen:** Routune works only online. Check your internet connection and choose **Try again**.
- **"Legal texts" screen after sign-in:** appears once when the texts are updated; read and accept them.
- **No notifications:** allow notifications for Routune in the operating system's settings (macOS: System Settings → Notifications; Windows: Settings → System → Notifications; Android: Settings → Apps → Routune → Notifications).
- **Android says "App not installed":** an APK signed with another key cannot be installed over the old one. Uninstall the old Routune first, then install again; your data is on the server.

## Faults and ideas

Open an [issue](https://github.com/omerdn/secondbrainv4/issues/new/choose); you need a free GitHub account. Issues are public: do not write anything personal.

© 2026 Routune. All rights reserved. The libraries and fonts in the app belong to their authors; the app lists them under Settings → About.
