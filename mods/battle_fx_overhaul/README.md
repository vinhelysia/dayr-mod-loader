# Tactical Battle VFX Overhaul (`battle_fx_overhaul` v1.0.0)

Cross-platform battle firing and projectile VFX overhaul for **Day R Survival `1.920.1.2+`** (Windows PC & Android `Day R Offline`, ModLoader v2–v4).

## What It Overhauls

1. **Suppressed Firearms (Zero Muzzle Flash, Directional Grey-Charcoal Baffle Smoke)**
   - **Covered Weapons**:
     - *Vanilla*: `PB`, `Dual PB`, `VSS Vintorez`, `FWL VSS`, `OTs-03 SVU`
     - *9x39mm Spetsnaz Arsenal*: `AS VAL`, `AS VAL MOD.4`, `VSS Vintorez (9x39)`, `VSK-94`
     - *NATO & US Military Arsenal*: `HK416D`
   - Removes the bright orange-yellow fireball, additive orange shooter/ground illumination (`flashLight = nil`), and yellow tracer flare (`projectileLightId = nil`).
   - Replaces them with a 6-frame directional grey-charcoal baffle gas & curling gunsmoke animation (`suppressor_smoke.png`) and a copper-jacketed subsonic bullet vapour streak (`subsonic_shot.png`).

2. **40x46mm Grenade Launchers (Split Escape from Tarkov 3D M406 Warhead + Thumper Smoke)**
   - **Covered Weapons**:
     - *NATO & US Military Arsenal*: `M79 "Thumper"` (single lob), `Milkor M32 MGL` (2-round rapid volley)
     - *Vanilla*: `M406` smuggler & event grenade launchers (`smug_launcher`, `smug_launcher_cmd`, `smug26_gl`, `ch26_launcher`)
   - Replaces the rocket-launcher missile and rocket exhaust flame with Day R's parabolic 2.5D grenade-lobbing arc (`launcherGrenade`), firing a top-down **Escape from Tarkov 3D M406 40x46mm HE warhead** (split cleanly from its M118 shell casing) paired with a 6-frame directional 40mm high-low propellant smoke cone (`gl_thumper_smoke.png`).

3. **3-Prong / Birdcage Flash-Hider Firearms**
   - **Covered Weapons**: `SVD`, `SVK`, `SR-3M Vikhr`, `HK MP5A3`, `HK UMP-45`, `FN P90`, `KRISS Vector`, `Colt M4A1`, `Colt M16A4`, `Steyr AUG A3`, `Mk 14 EBR`, `SAG AK-545`, `ADAR 2-15`.
   - Replaces giant unmitigated fireballs with a brief pinpoint 3-prong flash-suppressor spark on initial uncorking, directional grey propellant smoke (`flash_hider_ar.png`), and 70% reduced muzzle illumination.

## Save Safety & Mod Compatibility

- **100% Save-Safe**: Adds zero inventory item IDs, so enabling or disabling `battle_fx_overhaul` never triggers `MISSING MOD DETECTED` on existing saves.
- **Load-Order Independent**: Automatically patches weapons registered by mods loaded both before (`arsenal_9x39`) and after (`nato_us_arsenal`, `ru_civilian_arsenal`) `battle_fx_overhaul`, while strictly preserving each weapon's custom Tarkov firing audio (`soundId`) and burst count (`shotNum`).
