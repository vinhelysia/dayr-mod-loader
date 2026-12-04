# 9x39mm Spec-Ops Arsenal (`arsenal_9x39` v1.4.1)

Cross-platform **ModLoader v2+** expansion for **Day R Survival (`1.920.1.2+`)** with six rifles that share **9x39mm SP-6** ammo. Includes inventory and battle icons, custom weapon audio (including Escape from Tarkov AS VAL MOD.4 burst audio), ammo drops, and stock in the Caps Shop and at Settlement Traders.

## Added Content

### Ammunition & Components
- **`ammo_9x39` — 9x39mm SP-6 Cartridge** (`assets/ammo_9x39.png`): Weight `23`, Rank `4`, disassembles into `2x gunpowder + 1x capsule`. Drops in military bases, bunkers, bandits, militias, hunter shops, and seasonal chance chests.
- **`shell_9x39` — 9x39mm Shell** (`assets/shell_9x39.png`) weighs `7` and can be reloaded at the Workbench. Attacks can eject up to four casings from the AS VAL MOD.4, three from the AS Val, two from the VSS 9x39, SR-3M, and 9A-91, and one from the VSK-94.

### Weapons (All Armor-Piercing, `destroyDurability = 3`)
| ID | Name | Caliber / Shot | Damage | AP | Range | Tactical Traits & Audio | Workbench Lv.1 Recipe |
|---|---|---|---:|---:|---:|---|---|
| `as_val_mod4` | **AS VAL MOD.4** | 4x `ammo_9x39` | 760–940 | 2 | 6 | Ignores Counterattacks, 25% Crit (`damageCrit` 980–1220), 45% Bleeding, Custom Icons & Tarkov `val_mod4_9x39_shot.ogg` | 4 Steel, 3 Titan, 3 Aluminium, 6 Screw, 4 Coil, 4 Weapon Parts, 3 Electricity |
| `as_val` | **AS Val** | 3x `ammo_9x39` | 580–740 | 2 | 5 | Ignores Counterattacks, 35% Bleeding, Custom Icons & `val_9x39_shot.ogg` | 3 Steel, 2 Titan, 4 Screw, 3 Coil, 3 Weapon Parts, 2 Electricity |
| `vss_9x39` | **VSS Vintorez (9x39)** | 2x `ammo_9x39` | 340–440 | 1 | 7 | Ignores Counterattacks, Ignores Walls, 25% Crit (`damageCrit` 750–970), `val_9x39_shot.ogg` | 3 Steel, 2 Titan, 2 Plank, 4 Screw, 3 Coil, 3 Weapon Parts |
| `sr3m_vikhr` | **SR-3M Vikhr** | 2x `ammo_9x39` | 290–380 | 1 | 4 | Counterattack Overwatch (`isCounterAttack`), 35% Bleeding, Custom Icons & `sr3m_9x39_shot.ogg` | 2 Steel, 3 Aluminium, 4 Screw, 3 Coil, 3 Weapon Parts |
| `kbp_9a91` | **KBP 9A-91** | 2x `ammo_9x39` | 240–320 | 1 | 4 | Two-round burst, Custom Icons & `9a91_9x39_shot.ogg` | 2 Steel, 2 Aluminium, 3 Screw, 2 Coil, 2 Weapon Parts |
| `kbp_vsk94` | **KBP VSK-94** | 1x `ammo_9x39` | 500–640 | 2 | 6 | Fitted suppressor, ignores counterattacks, Custom Icons & `vsk94_9x39_shot.ogg` | 3 Steel, 1 Titan, 2 Aluminium, 4 Screw, 3 Coil, 3 Weapon Parts |

### Crafting 9x39mm Ammo (Workbench Lv.1)
- **Craft 5x `ammo_9x39`**: 15 Lead + 8 Gunpowder + 5 Capsule + 5 Scrap Metal
- **Reload 1x `ammo_9x39`**: 1 `shell_9x39` + 3 Lead + 2 Gunpowder + 1 Capsule

### In-Game Caps Shop & Settlement Traders
- **Caps Shop (`Battle` tab)**:
  - **AS VAL MOD.4**: `1050` Caps (`as_val_mod4`)
  - **AS Val**: `750` Caps (`as_val`)
  - **VSS Vintorez (9x39)**: `850` Caps (`vss_9x39`)
  - **SR-3M Vikhr**: `600` Caps (`sr3m_vikhr`)
  - **KBP 9A-91** costs `450` Caps (`kbp_9a91`).
  - **KBP VSK-94** costs `700` Caps (`kbp_vsk94`).
  - **9x39mm SP-6 Cartridge (`x40`)**: `50` Caps (`ammo_9x39`)
- **Settlement Traders** that carry `ak74_ammo` stock all six rifles and 300 rounds of `ammo_9x39`.

Settlement Specialists can repair all six rifles. Custom `.png` sprites and `.ogg` audio load on PC and Android through the Solar2D asset overlay hook.

## How to Install
- **Windows PC (`DayR-Launcher.exe`)**: Open **Mods** -> click **`Import Mod (.zip / .json)`** -> select [`arsenal_9x39.zip`](../arsenal_9x39.zip) -> click **Play**.
- **Android (`DayRModManager.apk`)**: Open **MODS** -> tap **`IMPORT MOD (.ZIP/.JSON)`** -> select **`arsenal_9x39.zip`** -> tap **`SYNC & LAUNCH DAY R`** (on standalone `Day R Offline`).
