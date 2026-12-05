# Geiger Loot UI Framework 1.3.0

Import and enable `geiger_loot_ui_framework.zip` in **Geiger Launcher** (PC) or **Geiger Mod Loader** (Android). The game must be built with **ModLoader 3.2+**; importing the ZIP alone does not upgrade an existing Android game APK. Restart the game after changing enabled mods.

Both the regular **You can find** grid and the **locked-building keyhole peek** (`area_peek_result`) keep their vanilla layouts for up to eight cards. With more cards, the grid stays clipped above Search/flashlight (or inside the peek paper bounds) with a subtle bottom scroll cue whenever more rows sit below the fold. On Android, swipe the cards. On PC, roll the mouse wheel over the grid. On either platform, drag the bronze thumb or tap/click its track to jump. A short tap/click on a card still opens item details. The framework does not change loot chances, rolls, or order on its own.

From `v1.2.0`, the framework also automatically reflows **Caps Shop** small and medium cards when consumables show 3 or more stat deltas (preventing horizontal overflow over the item icon or outside the card bounds), provides a shared **localization registration** API (`registerLocalization`) for items and buffs/diseases, and repairs unresolved `<strings.*>` UI string references at runtime.

## For mod authors

Add this property to your `mod.json`:

```json
"dependencies": [{ "id": "geiger_loot_ui_framework", "min_version": "1.2.0" }]
```

ModLoader 3.2 loads available dependencies first. It logs missing, out-of-date, or failed required providers and continues unless the consumer declares `"strict_dependencies": true`. ID-only arrays and maps such as `{"geiger_loot_ui_framework": ">=1.2.0"}` also work; an array entry can set `"optional": true`.

### Site-specific location loot

Mods with existing loot hooks do not have to rewrite them: scrolling is automatic. To register new location drops through the shared API:

```lua
local ModAPI = ...
local loot = ModAPI.getFramework and ModAPI.getFramework("geiger_loot_ui_framework", "1.2.0")
if loot then
    loot.addLocationLoot("my_mod", {
        { locationId = "post_office", id = "my_collectible", chance = 0.04, quantity = { 1, 1 } },
    })
end
```

Use an already registered item ID and a vanilla location loot-table ID. The helper accepts `location` as an alias, or a record with `id` and `locations = { { id = "post_office", chance = 0.04 } }`. Defaults are chance `1` and quantity `{ 1, 1 }`. It appends independent singleton slots in registration order, preserves existing entries, and keeps the first registration for each item/location pair. The return value counts accepted registrations, not confirmed matches against game loot tables.

### Shared item & buff localization

```lua
fw.registerLocalization("my_mod", {
    items = { en = { my_item = { name = "...", desc = "..." } }, ru = { ... } },
    diseases = { en = { buff_my_item = { name = "...", desc = "..." } }, ru = { ... } },
})
```

`items` entries populate `<id>.name` / `<id>.description`, and `diseases` entries populate `diseases.<id>.name` / `diseases.<id>.description` across all localization tables and `_G.strings`.

### Caps Shop stat reflow & helpers

- `FW.computeShopStatLayout(count, zoneLeft, zoneRight, zoneTop, zoneBottom, slotW, slotH)` — pure helper returning `{ mode = "vanilla" | "row" | "grid_compact", ... }` for 1–2, 3, or 4+ stat slots.
- `FW.resolveStringRef(value, stringsRoot)` — resolves `"<strings.foo.bar>"` references against `_G.strings` (falling back to `_G.strings.diseases` when needed).

Loader APIs: `compareVersions(a, b)` returns `-1`, `0`, `1`, or `nil` for invalid dotted versions; `hasMod(id, minimum)` checks loaded manifests; `getMissingDependencies(id)` returns records with `id`, `min_version`, and `reason`. Frameworks use `provide(id, version, api)` and consumers use `getFramework(id, minimum)` (returns the API table and version when found).
