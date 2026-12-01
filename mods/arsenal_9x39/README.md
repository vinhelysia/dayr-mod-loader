# 9x39mm Spec-Ops Arsenal (`arsenal_9x39` v1.2.0)

Cross-platform **ModLoader v2** expansion mod for **Day R Survival (`1.920.1.2+`)** adding the **9x39mm SP-6** caliber, custom item/battle sprites, authentic Escape from Tarkov gunfire audio, world/lootbox ammo drops, Caps Shop & Settlement Trader stock, and three Russian special-forces rifles (**AS Val**, **VSS Vintorez 9x39**, **SR-3M Vikhr**).

## Added Content

### Ammunition & Components
- **`ammo_9x39` — 9x39mm SP-6 Cartridge** (`assets/ammo_9x39.png`): Weight `23`, Rank `4`, disassembles into `2x gunpowder + 1x capsule`. Drops in military bases, bunkers, bandits, militias, hunter shops, and seasonal chance chests.
- **`shell_9x39` — 9x39mm Shell** (`assets/shell_9x39.png`): Weight `7`, ejected after battle shots (`{0, 3}` on AS Val, `{0, 2}` on VSS 9x39 / SR-3M) and reloadable at the Workbench.

### Weapons (All Armor-Piercing, `destroyDurability = 3`)
| ID | Name | Caliber / Shot | Damage | AP | Range | Tactical Traits & Audio | Workbench Lv.1 Recipe |
|---|---|---|---:|---:|---:|---|---|
| `as_val` | **AS Val** | 3x `ammo_9x39` | 580–740 | 2 | 5 | Ignores Counterattacks, 35% Bleeding, Custom Icons & `val_9x39_shot.ogg` | 3 Steel, 2 Titan, 4 Screw, 3 Coil, 3 Weapon Parts, 2 Electricity |
| `vss_9x39` | **VSS Vintorez (9x39)** | 2x `ammo_9x39` | 340–440 | 1 | 7 | Ignores Counterattacks, Ignores Walls, 25% Crit (`damageCrit` 750–970), `val_9x39_shot.ogg` | 3 Steel, 2 Titan, 2 Plank, 4 Screw, 3 Coil, 3 Weapon Parts |
| `sr3m_vikhr` | **SR-3M Vikhr** | 2x `ammo_9x39` | 290–380 | 1 | 4 | Counterattack Overwatch (`isCounterAttack`), 35% Bleeding, Custom Icons & `sr3m_9x39_shot.ogg` | 2 Steel, 3 Aluminium, 4 Screw, 3 Coil, 3 Weapon Parts |

### Crafting 9x39mm Ammo (Workbench Lv.1)
- **Craft 5x `ammo_9x39`**: 15 Lead + 8 Gunpowder + 5 Capsule + 5 Scrap Metal
- **Reload 1x `ammo_9x39`**: 1 `shell_9x39` + 3 Lead + 2 Gunpowder + 1 Capsule

### In-Game Caps Shop & Settlement Traders
- **Caps Shop (`Battle` tab)**:
  - **AS Val**: `750` Caps (`as_val`)
  - **VSS Vintorez (9x39)**: `850` Caps (`vss_9x39`)
  - **SR-3M Vikhr**: `600` Caps (`sr3m_vikhr`)
  - **9x39mm SP-6 Cartridge (`x40`)**: `50` Caps (`ammo_9x39`)
- **Settlement Traders**: Stocked at all traders carrying `ak74_ammo` (`ammo_9x39` x300, `sr3m_vikhr`, `as_val`, `vss_9x39`).

All three weapons can also be repaired at Settlement Specialists (`product_repair_list`). Vanilla `vss` stays untouched (`ak74_ammo`) so existing saves never break. Custom `.png` sprites and `.ogg` audio load on both PC and Android via the built-in Solar2D asset overlay hook.

## How to Install
- **Windows PC (`DayR-Launcher.exe`)**: Open **Mods** -> click **`Import Mod (.zip / .json)`** -> select [`arsenal_9x39.zip`](../arsenal_9x39.zip) -> click **Play**.
- **Android (`DayRModManager.apk`)**: Open **MODS** -> tap **`IMPORT MOD (.ZIP/.JSON)`** -> select **`arsenal_9x39.zip`** -> tap **`SYNC & LAUNCH DAY R`** (on standalone `Day R Offline`).
