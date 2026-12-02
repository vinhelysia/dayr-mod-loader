# Relics of the Road (`relics_of_the_road` v0.2.1)

Seven collectible keepsakes for **Day R Survival `1.920.1.2+`** using **ModLoader v3** (`DayR-Launcher` / `DayRModManager` v1.3.0+). The three v0.1.0 item IDs, icons, and drop assignments are unchanged.

The mod adds 24 singleton collectible slots across 19 loot tables without editing vanilla loot entries or global `searchBonus`. Each item has a Camp Collection entry; the relics do not grant stat buffs.

## Collectibles & Configured Base Odds

| Item ID | Name | Target Location ID(s) | Configured base `chance` | Weight | Icon |
| --- | --- | --- | --- | --- | --- |
| `ror_last_postcard` | Last Dispatch Postcard | `post_office` | `0.03` | 5 g | Vanilla `base_ticket` |
| `ror_readers_ledger` | EMBA Readers' Ledger | `emba_library`, `emba_library_lock` | `0.04` | 180 g | Vanilla `book` |
| `ror_muster_badge` | Ufa Muster Badge | `ufa_militarybase-3` | `0.05` | 25 g | Vanilla `hf26_badge` |
| `ror_batya_badge` | Bogatyr Squad Patch | `militarybase_1`, `militarybase_2`, `militarybase_3`, `ufa_militarybase-3` | `0.04` at standard bases; `0.05` at Ufa | 20 g | Custom |
| `ror_black_ops_dogtag` | Unknown Black Operative Dogtag | `bunker`, `bunker1`, `emba_bunker`, `emba_bunker1`, `ufa_militarybase-3` | `0.03` in bunkers; `0.04` at Ufa | 35 g | Custom |
| `ror_black_dossier` | Redacted State Dossier | `administration`, `emba_institute`, `emba_institute_lock`, `emba_library`, `emba_library_lock` | `0.04` | 220 g | Custom |
| `ror_cipher_cassette` | Voevoda Field Tape | `radio_shop`, `emba_radio`, `emba_radio_lock`, `emba_radio2`, `emba_radio2_lock`, `post_office` | `0.04` | 45 g | Custom |

> **Probability note:** The `chance` values above are the **configured base slot weights** written into `lib.loot.obj_list.miniloc_loot_list`. Effective per-search odds in live gameplay depend on Day R's internal roll order and active `searchBonus` modifiers and are not claimed as final post-bonus rates here.

## Installation (PC & Android)

Use the same two ZIPs on both platforms: `dayr_loot_ui_framework.zip` and `relics_of_the_road.zip`.

1. **Back up your saves first** (`Export Save (.zip)` on PC, or **OFFLINE SAVES -> EXTRACT / BACKUP** on Android).
2. **Use ModLoader 3.2 or newer** for the scrollable preview. An existing Android APK must be rebuilt with the updated loader; importing the ZIPs does not update its loader.
3. **Import and enable both ZIPs** from **MODS** in the PC Launcher or Android Mod Manager. On Android, choose **SYNC & LAUNCH DAY R**. Without the framework, Relics still adds its items and drops, but the preview uses the vanilla layout.
4. **Keep the mod enabled** when loading any save that holds these custom item IDs so you avoid missing-mod warnings on load.
5. **Testing tip:** With a loader that includes native Sandbox Map support, open **Relics Test City**, enable **Relics 100%**, then search the Post Office, EMBA Library, and Ufa Military Base #3. Use **Respawn Loot** to reset a searched location. This toggle targets the seven relics only in Sandbox. In campaign, search fresh locations and expect rare drops.

## Hướng dẫn nhanh tiếng Việt

**Relics of the Road v0.2.1** giữ nguyên ba món cũ và thêm bốn món có icon riêng: Huy hiệu Bogatyr, Thẻ bài đặc vụ đen, Hồ sơ mật và Băng Voevoda. Các địa điểm và `chance` gốc nằm trong bảng trên.

Dùng cùng một gói ZIP cho Windows và Android. Sao lưu save trước khi thử và giữ mod bật khi mở save có chứa các vật phẩm này.
