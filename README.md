# Geiger Mod Loader (Community Edition)

**English** · [Tiếng Việt](README.vi.md)

**Geiger Mod Loader** (`Geiger Launcher` on Windows and `Geiger Mod Loader` / `Geiger Offline` on Android) is a community-built offline mod loader (**Forge Core v4.0**) with versioned mod dependencies, a built-in Online Catalog, one-click **Update All**, and portable offline save ZIPs. Use your own game package (`1.920.1.2+` supported).

> Use mods and imported saves strictly with local offline profiles (`Geiger Offline` on Android / `pc-runtime` on Windows). Keep your online account and Google Play Games strictly in the official Play Store app.

> **100% Free & Open for the Community (Geiger Modding · Non-Commercial):** This product and all official VinhElysia mods are completely **free** at [github.com/vinhelysia/geiger-mod-loader](https://github.com/vinhelysia/geiger-mod-loader) and may **never** be sold. **If you paid money for it, you got scammed.**

### Where to get the base free game package (`1.920.1.2+`)
- **Uptodown (Recommended — direct `.xapk`, no VPN, includes version archive):** [Download Free `.xapk` (Uptodown)](https://day-r.en.uptodown.com/android) ([version archive](https://day-r.en.uptodown.com/android/versions))
- **APKPure (Official free `.xapk` mirror):** [Download Free `.xapk` (APKPure)](https://apkpure.com/day-r-survival-last-survivor/com.gm_shaber.dayr)
- **Google Play Store (Global/US region):** [Official Free Release (Google Play)](https://play.google.com/store/apps/details?id=com.gm_shaber.dayr&gl=US)

## Install on Windows (Geiger Launcher)

1. Download [`Geiger-Launcher.exe` from Releases](https://github.com/vinhelysia/geiger-mod-loader/releases). Put it in a folder you can write to.
2. Open **Geiger Launcher**. On **PLAY**, click **Choose .xapk / .apk** or drag your game package into the launcher window.
3. Click **INSTALL & PLAY**. The launcher downloads Solar2D if needed, prepares `pc-runtime`, and starts the game. For later sessions, open **Geiger Launcher** and click **PLAY**.

Click **EN | VI** in the top bar to switch languages. The one-click setup is for Windows. On macOS and Linux, the desktop launcher requires a Solar2D installation you set up separately.

## Install on Android (Geiger Mod Loader)

The Android companion app requires Android 8.0 or later. Keep your official Play Store app installed if you already have it — **Geiger Offline** installs alongside it as a separate app.

1. Download and install [`GeigerModManager.apk` from Releases](https://github.com/vinhelysia/geiger-mod-loader/releases), then open **Geiger Mod Loader**.
2. Open **Setup** (or **PLAY -> Setup**). If the game is already installed from Google Play, tap **Create from Installed Game**. If you have the package file, tap **Or pick .xapk / .apk file...** and select it.
3. When the build finishes, tap **INSTALL / UPDATE GEIGER OFFLINE**. If Android prompts for permission, enable **Allow from this source** for Geiger Mod Loader, return to it, then tap the install button again.
4. Open **MY MODS** (or **PLAY**) and tap **PLAY GEIGER OFFLINE**. Repeat whenever you toggle mods.

Tap **EN | VI** in the top bar to switch to Vietnamese.

## Install or update mods

Browse the built-in **GET MODS / Browse Catalog** tab for signed `.zip` mod packages or import any compatible `.zip`/`.json` mod locally. Use **Update All** (`Cập nhật tất cả`) in either **MY MODS / Installed** or the catalog tab to update all installed mods and their dependencies at once.

| Platform | Steps |
| --- | --- |
| Windows | Close the game. In **MODS**, click **Add Mod (.zip / .json)** or **Browse Catalog**, toggle switches, click **Update All** when updates appear, then click **PLAY**. |
| Android | Close **Geiger Offline** from Recents. In **MY MODS**, tap **+ Add Mod (.zip)** or **GET MODS**, toggle switches, tap **Update All** when updates appear, then tap **PLAY**. |

On Windows, **Open Mods Folder** opens `pc-runtime/Resources/mods/`. If you copy files there manually, click **Refresh** before launching.

## Back up or transfer an offline save

Close the game before importing or restoring a save. A restore replaces matching local save files after creating an automatic backup.

### Windows to Android

1. In **Geiger Launcher -> SAVES**, click **Export Save (.zip)**.
2. Copy the ZIP to your phone. In **Geiger Mod Loader -> SAVES**, tap **Import .zip** and select the file.
3. On the imported entry, tap **Load into Game -> Auto-Backup & Load Save** to launch **Geiger Offline** with the save.

### Android to Windows

1. In **Geiger Mod Loader -> SAVES**, tap **Back Up Current Save -> Extract & Launch** to capture your local **Geiger Offline** save.
2. Return to **SAVES**, tap **Export .zip** on the snapshot, and copy the ZIP to your PC.
3. In **Geiger Launcher -> SAVES**, click **Import Save (.zip)**, select the archive, then click **PLAY**.

Windows saves live in the local Windows Documents save folder and are managed automatically via **Geiger Launcher -> SAVES**.

## Update or troubleshoot

- **Update on Windows.** Both apps check GitHub Releases automatically (or use **SETTINGS -> Check Launcher Update** / the Android top-bar **UPDATE** pill). For game package updates, export a save ZIP first, then click **Check Updates** on **PLAY**.
- **Update on Android.** Export a save ZIP, rebuild from the newer game package in Setup, and tap **INSTALL / UPDATE GEIGER OFFLINE**. Keep **Geiger Mod Loader** app data so it reuses its signing key cleanly.
- **Mod doesn't appear in game.** Verify the mod toggle is ON and restart the game cleanly from the launcher/mod loader. Inspect **Logs** (`VIEW LOG`) to confirm loaded hooks.

## Build from source

Build the Windows launcher and CLI from the repository root with Rust and Cargo:

```powershell
cargo build --locked --release --manifest-path geiger-launcher/Cargo.toml
```

Look for `Geiger-Launcher.exe` and `geiger-cli.exe` in `geiger-launcher/target/release/`. Run `geiger-cli --help` to see the available commands.

For a local Android mod manager build, install JDK 17 and Android SDK Platform 34. Point `JAVA_HOME` to the JDK and `ANDROID_HOME` to the SDK, then run the Gradle wrapper from the repository root:

```powershell
cd android-mod-manager
.\gradlew.bat assembleDebug
```

The APK is written to `android-mod-manager/app/build/outputs/apk/debug/app-debug.apk`, relative to the repository root. Android requires the same signing key to update an existing installation.

## License

Licensed under the **[PolyForm Noncommercial License 1.0.0](LICENSE)** (`PolyForm-Noncommercial-1.0.0`) — see also [NOTICE](NOTICE).

```text
Required Notice: Copyright (c) 2026 VinhElysia (https://github.com/vinhelysia/geiger-mod-loader).
Licensed under the PolyForm Noncommercial License 1.0.0 — 100% FREE for personal and community noncommercial use;
commercial sale, paid VIP/Discord/Telegram/Zalo/Patreon access, paywalls, and monetized download links are strictly prohibited.
```

- **Allowed (Free Community Use):** Playing, studying the source code, modifying, making custom mods or translations, and sharing copies completely free of charge for noncommercial community use while keeping `LICENSE` and `Required Notice:` intact.
- **Strictly Prohibited (Commercial Monetization):** Selling the software or mods, charging installation/unlock fees, paywalling behind paid Patreon/Discord/Telegram/Zalo/VIP groups, bundling into paid packs, or monetizing download links with ad-shorteners.
