# Zone Overhaul Starter (`ModLoader v4.0` / Forge Core)

A clean-room total-conversion starter mod for Day R Survival (`1.920.1.2+`) demonstrating the **ModLoader v4.0** runtime framework and the **SPT-style clean-room distribution model**.

## Clean-Room Policy

- Ships **only original Lua source code and JSON manifests**.
- Contains **zero** vanilla `.car`, `.xapk`, `.apk`, `.dex`, `.so`, `.dll`, or compiled `.lu` game bytecode.
- Runs strictly at runtime inside the user's own local offline Day R installation via `ModAPI`.

## What This Template Demonstrates

1. **Virtual & Replaced Lua Modules (`ModAPI.registerModule`, `ModAPI.overrideModule`)** — Exposes `require("zone.balance")` and `require("zone.loot_pool")` cleanly.
2. **Registry Filtering (`ModAPI.filterRegistry`)** — Removes inactive entries from a module registry table.
3. **Isolated Save State (`ModAPI.registerSaveData`, `ModAPI.getSaveData`)** — Tracks per-save mod counters (`raidsSurvived`, `totalAttacks`) without touching vanilla save formats when running in Sandbox Mode.
4. **Custom Character Stats (`ModAPI.registerStat`)** — Registers `stamina_focus` with hourly regeneration and depletion callbacks.
5. **Dynamic Formula Overrides (`ModAPI.overrideFormula`)** — Modifies `hpMax` and `radiationResist` live through `lib.calculate`.
6. **Cancellable Priority Events (`ModAPI.events.on`)** — Hooks `character:changeStat:pre` and `battle:round:begin`.
7. **CAR Class Method Wrapping (`ModAPI.wrapClassMethod`)** — Wraps `battle_weapon.afterAttack` cleanly across `newObj` / `newObjForHero` instances.
8. **Solar2D HUD Widget & Custom Window (`ModAPI.registerHudWidget`, `ModAPI.registerWindow`, `ModAPI.addKeybind`)** — Renders a live focus bar and an `F7` toggle overlay.
9. **Sandbox Total-Conversion Map (`ModAPI.registerSandboxMap`)** — Defines `Sector Zero` as an isolated scenario with `hideVanillaWorld = true`.

## Validate Locally

```powershell
python ".agents/skills/dayr-modding/scripts/validate_mod.py" "dayr-launcher/examples/zone_overhaul_template" --simulate
```
