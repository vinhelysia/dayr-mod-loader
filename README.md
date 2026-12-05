# Day R Mod Loader

**English** · [Tiếng Việt](README.vi.md)

Install and run **Day R Survival** on Windows, or create a separate **Day R Offline** app on Android. Both use **ModLoader v3.2** (with versioned mod dependencies, built-in GitHub Mod Browser, and Sandbox Map mode) and can exchange local save ZIPs.

Use your own Day R installation or game package. The project targets game version `1.920.1.2`, which is the version to start with when using this guide.

> Use mods and imported saves with local offline profiles. Keep your online Day R and Google Play Games accounts in the official app.

> **100% Free & Open for the Community (Non-Commercial):** This product and all official VinhElysia mods are completely **free** at [github.com/vinhelysia/dayr-mod-loader](https://github.com/vinhelysia/dayr-mod-loader) and may **never** be sold. **If you paid money for it, you got scammed.**

## Install on Windows

1. Download [`DayR-Launcher.exe` from Releases](https://github.com/vinhelysia/dayr-mod-loader/releases). Put it in a folder you can write to.
2. Open the launcher. On **GAME**, click **Select .xapk / .apk** or drag your Day R game package into the launcher window.
3. Click **INSTALL & PLAY**. The launcher downloads Solar2D if needed, prepares `pc-runtime`, and starts the game. For later sessions, open the launcher and click **PLAY**.

Click **EN | VI** in the launcher to switch to Vietnamese. The one-click setup is for Windows. On macOS and Linux, the desktop launcher requires a Solar2D installation you set up separately.

## Install on Android

The mod manager requires Android 8.0 or later. Keep the Play Store version installed if you already have it. **Day R Offline** installs alongside it as a separate app.

1. Download and install [`DayRModManager.apk` from Releases](https://github.com/vinhelysia/dayr-mod-loader/releases), then open the mod manager.
2. Open **INSTALL BASE**. If Day R is already installed from Google Play, tap **1-TAP BUILD STANDALONE DAY R OFFLINE**. If you have the game package as a file, tap **BUILD FROM .XAPK / .APK...** and select it.
3. When the build finishes, tap **INSTALL / UPDATE DAY R OFFLINE APK**. If Android prompts for permission, enable **Allow from this source** for the mod manager, return to it, then tap the install button again.
4. In the mod manager, open **MODS** and tap **SYNC & LAUNCH DAY R**. Use this button again after changing which mods are enabled.

Tap **EN | vi** in the mod manager to switch to Vietnamese.

## Install or disable a mod

Use a compatible ModLoader v2/v3 `.zip` or `.json` mod from the built-in **Browse GitHub** tab or a source you trust. A folder mod ZIP can contain `mod.json` and `init.lua` at the archive root or inside one top-level folder.

| Platform | Steps |
| --- | --- |
| Windows | Close the game. In **MODS**, click **Import Mod (.zip / .json)** and select the file. Use the checkbox next to each mod to turn it on or off, then click **PLAY**. |
| Android | Close **Day R Offline** from Recents. In the mod manager's **MODS** tab, tap **IMPORT MOD (.ZIP/.JSON)** and select the file. Set the mod switches, tap **SYNC & LAUNCH DAY R**, and confirm if prompted. |

On Windows, **Open Mods Folder** opens the active directory, normally `pc-runtime/Resources/mods/`. If you copy files there manually, click **Refresh Index** before launching the game.

## Back up or transfer an offline save

Close the game before importing or restoring a save. A restore replaces matching local save files. Keep a separate copy of the exported ZIP, and enable the mods that the save depends on before loading it.

### Windows to Android

1. In the Windows launcher's **GAME** tab, click **Export Save (.zip)**.
2. Copy the ZIP to your phone. In the Android mod manager, open **OFFLINE SAVES**, tap **IMPORT SAVE (.ZIP)**, and select the file. Importing adds the ZIP to the vault.
3. On the imported entry, tap **LOAD INTO GAME**, then **Auto-Backup & Load Save**. The mod manager launches **Day R Offline** to apply the save.

### Android to Windows

1. In the mod manager, open **OFFLINE SAVES**, tap **EXTRACT FROM DAY R**, then **Extract & Launch**. This opens **Day R Offline** to capture its local save.
2. Return to the mod manager and tap **EXPORT .ZIP** on the new entry. Copy the ZIP to your PC.
3. In the Windows launcher's **GAME** tab, click **Import Save (.zip)**, select the archive, then click **PLAY** to check the imported save.

Windows saves are usually under `%APPDATA%\DayR\Documents`. Before importing, the launcher copies existing saves to `save-backups/` beside the configured runtime. On Android, the mod manager backs up the existing save in **OFFLINE SAVES** when you restore a snapshot.

## Update or troubleshoot

- **Update on Windows.** Both apps check GitHub Releases for app updates automatically (or use **SETTINGS -> Check Launcher Update** / the Android top-bar download button). For game updates, export a save ZIP, close the game, and click **Check Updates** in **GAME**. If the update prompt appears, choose **Select New .xapk/.apk & Update**. You can also change the source package in **SETTINGS** and run **Update / Verify** in **GAME**.
- **Update on Android.** Export a save ZIP, rebuild from the newer game package in **INSTALL BASE**, and use **INSTALL / UPDATE DAY R OFFLINE APK**. Keep the mod manager's app data so it can reuse its signing key for in-place updates.
- **Android can't read the installed game.** Use **BUILD FROM .XAPK / .APK...** with your local game package.
- **A mod doesn't appear in the game.** Check that the mod is enabled and supports your game version. Restart the game through the launcher or mod manager. On Android, use **VIEW LOG** in the mod manager after a sync. On Windows, check the diagnostics in **GAME**.

## Build from source

Build the Windows launcher and CLI from the repository root with Rust and Cargo:

```powershell
cargo build --locked --release --manifest-path dayr-launcher/Cargo.toml
```

Look for `DayR-Launcher.exe` and `dayr-cli.exe` in `dayr-launcher/target/release/`. Run `dayr-cli --help` to see the available commands.

For a local Android mod manager build, install JDK 17 and Android SDK Platform 34. Point `JAVA_HOME` to the JDK and `ANDROID_HOME` to the SDK, then run the Gradle wrapper from the repository root:

```powershell
cd android-mod-manager
.\gradlew.bat assembleDebug
```

The APK is written to `android-mod-manager/app/build/outputs/apk/debug/app-debug.apk`, relative to the repository root. Android requires the same signing key to update an existing installation.

## License

Licensed under the **[PolyForm Noncommercial License 1.0.0](LICENSE)** (`PolyForm-Noncommercial-1.0.0`) — see also [NOTICE](NOTICE).

```text
Required Notice: Copyright (c) 2026 VinhElysia (https://github.com/vinhelysia/dayr-mod-loader).
Licensed under the PolyForm Noncommercial License 1.0.0 — 100% FREE for personal and community noncommercial use;
commercial sale, paid VIP/Discord/Telegram/Zalo/Patreon access, paywalls, and monetized download links are strictly prohibited.
```

- **Allowed (Free Community Use):** Playing, studying the source code, modifying, making custom mods or translations, and sharing copies completely free of charge for noncommercial community use while keeping `LICENSE` and `Required Notice:` intact.
- **Strictly Prohibited (Commercial Monetization):** Selling the software or mods, charging installation/unlock fees, paywalling behind paid Patreon/Discord/Telegram/Zalo/VIP groups, bundling into paid packs, or monetizing download links with ad-shorteners.
