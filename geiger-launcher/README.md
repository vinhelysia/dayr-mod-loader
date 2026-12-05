# geiger-launcher

Cross-platform Rust PC launcher (GUI + CLI), Corona CAR bytecode patcher, and JSON mod loader (`1.920.1.2+`) targeting **Windows, Linux, and macOS** on top of the open-source [Solar2D](https://github.com/coronalabs/corona/releases) desktop runtime.

## Build (Windows / Linux / macOS)

```bash
cargo build --release
```

This builds both:
- `Geiger-Launcher` (`Geiger-Launcher.exe` on Windows) — Tactical desktop GUI launcher (`PLAY`, `PATCHES`, `MODS`, `SETTINGS`, one-click portable Solar2D installer, and `PLAY` button).
- `geiger-cli` (`geiger-cli.exe` on Windows) — CLI tool (`inspect`, `prepare`, `install-runtime`, `launch`, `doctor`).

## Quick Start (GUI)

1. Place `Geiger-Launcher` next to your base `.xapk`/`.apk` (or select it under **SETTINGS**).
2. Double-click `Geiger-Launcher` (`Geiger-Launcher.exe` on Windows).
3. Click **PREPARE GAME RUNTIME** if `pc-runtime/` is not yet prepared, and **GET PORTABLE SOLAR2D** if the Solar2D runtime is missing.
4. Click **PLAY**.

## CLI Usage

```bash
geiger-cli inspect "../game_1.920.1.2.xapk"
geiger-cli prepare --source "../game_1.920.1.2.xapk" --out "../pc-runtime"
geiger-cli install-runtime --out "../solar2d-runtime"
geiger-cli doctor --dir "../pc-runtime"
geiger-cli launch --dir "../pc-runtime"
```

## Custom JSON Mods

Place `.json` mod files inside `<pc-runtime>/Resources/mods/` (or toggle them in the **MODS** tab of `Geiger-Launcher`) to append custom inventory items (`items`), battle weapons (`battle_weapons`), recipes (`recipes`), and English localization strings (`strings_en`) on startup without editing Lua bytecode.

## License

Licensed under the **[PolyForm Noncommercial License 1.0.0](../LICENSE)** (`PolyForm-Noncommercial-1.0.0`) — see also [NOTICE](../NOTICE). Commercial sale, paywalling, and monetized redistribution are strictly prohibited.
