# Vietnamese Translation (`vietnamese_translation`) — 100% Complete (`v2.0.0`)

100% clean-room Vietnamese translation mod for **Day R Survival `1.920.1.2+`** (Windows PC & Android, ModLoader v4.0), covering **all `19,830` vanilla strings** and **all `203` companion-mod strings** (`20,033` total entries).

## Features
- **Full Vietnamese Diacritic Font Patch**: Redirects `russo_one` / `otomanopee` (which lack 50+ Vietnamese glyphs) to Day R's built-in `freemono_bold.ttf` (74/74 Vietnamese glyphs covered) so `ă â đ ê ô ơ ư` and all tone marks render cleanly without missing-glyph boxes.
- **100% Vanilla Coverage** (`translations/`):
  - `01_menus_ui_core.json`: Menus, buttons, categories, dialogs, tutorials, loading tips, and core HUD/combat UI.
  - `02_survival_world.json` + `05_survival_perks_extra.json`: 100% of diseases, weather, biomes, perks, effects, enemies, world events, and companion commands.
  - `03_items_core.json` + `06_items_full.json`: 100% of weapons, ammo, armor, vests, backpacks, gas masks, camp buildings, tools, medicine, food, drinks, materials, collectibles, and vehicles.
  - `07_misc_ui_full.json`: 100% of remaining HUD, shop, clan, settlement, and system messages.
  - `08_cities_locations.json`: 100% of cities, towns, POIs, bases, and building names (`2,343` keys).
  - `09_quests_npcs.json`: 100% of quests, settlements, and NPC dialogue (`1,723` keys).
  - `10_story.json`: 100% of main story chapters (`1,156` keys).
  - `11_random_events_a.json`, `12_random_events_b.json`, `13_random_events_c.json`: 100% of random wasteland events (`6,476` keys).
- **100% Companion Mod Coverage** (`04_other_mods.json` — `203` unique keys across all 7 published content mods):
  - `ak50_m21`
  - `arsenal_9x39`
  - `ash12_127x55`
  - `combat_stims`
  - `nato_us_arsenal`
  - `relics_of_the_road`
  - `ru_civilian_arsenal`
- **Game Language Setting**: Keep Day R's in-game language set to **English** (`en`), because this mod overlays `lib.localization.en` and `lib.localization.en_v2`.

## Verification Tooling
Run from the workspace root:
```powershell
python tools/dayr-vi-translator/vi_loc_tool.py lint --mod dev_mods/vietnamese_translation
python tools/dayr-vi-translator/vi_loc_tool.py coverage --mod dev_mods/vietnamese_translation
```
