# PC Quality-of-Life Pack (`pc_qol` v1.0.0)

Desktop-only Quality-of-Life mod for **Day R Survival (`1.920.1.2+`)** on Windows PC. Zero save impact (adds no custom items or save mutations) and automatically skips itself on Android/iOS.

## Features

### 1. PC Controls & Hotkeys
| Input | Action |
| :--- | :--- |
| `I` or `Tab` | Toggle Inventory |
| `E` | Toggle Equipment |
| `C` | Toggle Camp |
| `Q` or `J` | Toggle Quests / Journal |
| `G` | Toggle Ground / Drop List |
| `B` | Toggle Caps Shop |
| `P` | Toggle Character / Perks |
| `W / A / S / D` or `Arrow Keys` | Pan map |
| `Right-Click` | Close active modal / dialog (never opens Pause/Settings on bare map) |
| `F11` | Toggle Fullscreen / Windowed |
| `F9` | Toggle Keybind Help overlay |

### 2. Mouse Wheel UI Scrolling
| Input | Action |
| :--- | :--- |
| `Mouse Wheel` over UI list | Smoothly scrolls Inventory, Crafting, Quests, Traders, Shop, Drop List, Perks, etc. |
| `Shift + Mouse Wheel` | Fast UI scroll (`2.2x` step) |

### 3. Wider & Smoother Map Zoom + Camera Recenter
| Input | Action |
| :--- | :--- |
| `Mouse Wheel` on map | Smoother zoom (`0.88x` / `1.14x` per notch instead of vanilla `0.8x` / `1.2x`, zero double-zoom) |
| `Ctrl + Mouse Wheel` on map | Fast zoom (`0.72x` / `1.38x`) |
| `=` / `+` / `Numpad +` | Keyboard zoom in (`1.18x`) |
| `-` / `Numpad -` | Keyboard zoom out (`0.84x`) |
| `Home` | Smoothly recenter camera on player |
| `Space` (when idle on map) | Smoothly recenter camera on player (while still stopping movement when traveling or skipping cutscenes) |

Zoom range is widened from `{0.0025 .. 0.24}` to `{0.0014 .. 0.48}` on the local map (and `{0.06 .. 1.15}` on the global map), preserving Day R's 5-tier / 3-tier LOD structure.

## Install on Windows PC
1. Open **DayR-Launcher.exe** -> **MODS** -> **Import Mod (.zip / .json)** -> select `pc_qol.zip` (or enable `pc_qol` if already listed).
2. Click **PLAY**.
