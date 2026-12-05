# dayr-launcher

Cross-platform Rust PC launcher (GUI + CLI), Corona CAR bytecode patcher, and JSON mod loader for **Day R Survival (`1.920.1.2`)** targeting **Windows, Linux, and macOS** on top of the open-source [Solar2D](https://github.com/coronalabs/corona/releases) desktop runtime.

## Build (Windows / Linux / macOS)

```bash
cargo build --release
```

This builds both:
- `DayR-Launcher` (`DayR-Launcher.exe` on Windows) — Tactical desktop GUI launcher (`OVERVIEW`, `PATCHES`, `MODS`, `SETTINGS`, one-click portable Solar2D installer, and `PLAY` button).
- `dayr-cli` (`dayr-cli.exe` on Windows) — CLI tool (`inspect`, `prepare`, `install-runtime`, `launch`, `doctor`).

## Quick Start (GUI)

1. Place `DayR-Launcher` next to your Day R `.xapk`/`.apk` (or select it under **SETTINGS**).
2. Double-click `DayR-Launcher` (`DayR-Launcher.exe` on Windows).
3. Click **PREPARE GAME RUNTIME** if `pc-runtime/` is not yet prepared, and **GET PORTABLE SOLAR2D** if the Solar2D runtime is missing.
4. Click **PLAY**.

## CLI Usage

```bash
dayr-cli inspect "../Day+R+Survival_+Last+Survivor_1.920.1.2_APKPure.xapk"
dayr-cli prepare --source "../Day+R+Survival_+Last+Survivor_1.920.1.2_APKPure.xapk" --out "../pc-runtime"
dayr-cli install-runtime --out "../solar2d-runtime"
dayr-cli doctor --dir "../pc-runtime"
dayr-cli launch --dir "../pc-runtime"
```

## Custom JSON Mods

Place `.json` mod files inside `<pc-runtime>/mods/` (or toggle them in the **MODS** tab of `DayR-Launcher`) to append custom inventory items (`items`), battle weapons (`battle_weapons`), recipes (`recipes`), and English localization strings (`strings_en`) on startup without editing Lua bytecode.

## License

Licensed under the **[PolyForm Noncommercial License 1.0.0](../LICENSE)** (`PolyForm-Noncommercial-1.0.0`) — see also [NOTICE](../NOTICE). Commercial sale, paywalling, and monetized redistribution are strictly prohibited.
