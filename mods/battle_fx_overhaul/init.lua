-- =============================================================================
-- Tactical Battle VFX Overhaul (battle_fx_overhaul) v1.0.0
-- Target: Day R Survival v1.920.1.2+ (Windows PC & Android / ModLoader v2-v4)
-- Author: VinhElysia
-- =============================================================================
-- Features:
--   1. Suppressed Firearms (Vanilla PB/PB Dual, VSS, FWL VSS, SVU + Modded AS VAL,
--      AS VAL MOD.4, VSS 9x39, VSK-94, HK416D):
--      * Eliminates orange-yellow muzzle fireball, additive shooter/ground flash
--        lighting (flashLight = nil), and glowing tracer flare (projectileLightId = nil).
--      * Replaces muzzle flash with a 6-frame directional grey-charcoal baffle gas
--        & curling gunsmoke plume (suppressor_smoke.png) + copper/vapour subsonic
--        projectile streak (subsonic_shot.png).
--   2. 40x46mm Grenade Launchers (NATO M79 Thumper, Milkor M32 MGL + Vanilla M406
--      launchers smug_launcher, smug_launcher_cmd, smug26_gl, ch26_launcher):
--      * Fixes 40mm launchers firing rocket-propelled missiles with rocket exhaust.
--      * Uses Day R's parabolic 2.5D launcherGrenade arc with a split Escape from
--        Tarkov 3D M406 golden-dome top-down 40mm HE warhead (tarkov_40mm_warhead.png)
--        and a 6-frame directional 40mm high-low propellant smoke cone (gl_thumper_smoke.png).
--   3. Flash-Hider Firearms (SVD, SVK, SR-3M Vikhr, M4A1, M16A4, AUG A3, Mk 14 EBR,
--      FN P90, MP5A3, UMP-45, KRISS Vector, SAG AK-545, ADAR 2-15):
--      * Replaces oversized unmitigated fireballs with a low-signature 3-prong
--        flash-eliminated pinpoint spark + directional grey propellant smoke
--        (flash_hider_ar.png) and 70% reduced muzzle illumination.
--   4. Load-Order Independent:
--      * Applies weapon VFX overrides during ModAPI.onModule, ModAPI.onGameBoot
--        (patching both retained module tables and live _G.main.battle.weapon:get(id)),
--        and next-frame Solar2D timer tick so mods loaded alphabetically after
--        battle_fx_overhaul (nato_us_arsenal, ru_civilian_arsenal, etc.) are patched
--        automatically while preserving each weapon's custom Tarkov soundId and shotNum.
-- =============================================================================

local ModAPI = rawget(_G, "ModAPI")
if not ModAPI then
    print("[battle_fx_overhaul] ModAPI not found; aborting.")
    return
end

local MOD_ID   = "battle_fx_overhaul"
local MOD_ROOT = "mods/" .. MOD_ID .. "/fx/"
local unpackFn = table.unpack or unpack

-- =============================================================================
-- 1. UNIVERSAL PC + ANDROID ASSET OVERLAY (WITH graphics.newImageSheet!)
-- =============================================================================
local ASSET_MAP = {
    ["image/battle/animation/suppressor_smoke.png"]    = MOD_ROOT .. "suppressor_smoke.png",
    ["image/battle/animation/gl_thumper_smoke.png"]    = MOD_ROOT .. "gl_thumper_smoke.png",
    ["image/battle/animation/flash_hider_ar.png"]      = MOD_ROOT .. "flash_hider_ar.png",
    ["image/battle/animation/subsonic_shot.png"]       = MOD_ROOT .. "subsonic_shot.png",
    ["image/battle/animation/tarkov_40mm_warhead.png"] = MOD_ROOT .. "tarkov_40mm_warhead.png",
    ["image/battle/animation/m406_grenade.png"]        = MOD_ROOT .. "tarkov_40mm_warhead.png",
}

local function installAssetOverlay()
    if _G.__battle_fx_overhaul_overlay_installed then
        return
    end
    if type(_G.system) ~= "table" or type(_G.system.pathForFile) ~= "function" then
        return
    end
    _G.__battle_fx_overhaul_overlay_installed = true

    local origPathForFile = _G.system.pathForFile

    local function normalizeRelPath(filename)
        if type(filename) ~= "string" then return nil end
        local norm = filename:gsub("\\", "/"):gsub("^/+", ""):gsub("^%./", "")
        return ASSET_MAP[norm]
    end

    local function resolveAsset(filename)
        local rel = normalizeRelPath(filename)
        if not rel then return nil, nil, nil end

        local dirs = {}
        if _G.system.DocumentsDirectory ~= nil then dirs[#dirs + 1] = _G.system.DocumentsDirectory end
        if _G.system.ResourceDirectory  ~= nil then dirs[#dirs + 1] = _G.system.ResourceDirectory  end

        for i = 1, #dirs do
            local dir = dirs[i]
            local abs = origPathForFile(rel, dir)
            if type(abs) == "string" and abs ~= "" then
                local f = io.open(abs, "rb")
                if f then
                    f:close()
                    return rel, dir, abs
                end
            end
        end
        return nil, nil, nil
    end

    local function isDirToken(val)
        return val ~= nil and (
            val == _G.system.ResourceDirectory
            or val == _G.system.DocumentsDirectory
            or val == _G.system.TemporaryDirectory
            or val == _G.system.CachesDirectory
            or type(val) == "userdata"
        )
    end

    local function rewriteDisplayArgs(origFn, ...)
        local n = select("#", ...)
        local args = { ... }
        local fnIdx = type(args[1]) == "string" and 1 or (n >= 2 and type(args[2]) == "string" and 2 or nil)
        if fnIdx then
            local rel, dir = resolveAsset(args[fnIdx])
            if rel and dir then
                args[fnIdx] = rel
                local dirIdx = fnIdx + 1
                if isDirToken(args[dirIdx]) then
                    args[dirIdx] = dir
                else
                    for i = n, dirIdx, -1 do
                        args[i + 1] = args[i]
                    end
                    args[dirIdx] = dir
                    n = n + 1
                end
            end
        end
        return origFn(unpackFn(args, 1, n))
    end

    _G.system.pathForFile = function(filename, baseDirectory)
        local _, _, abs = resolveAsset(filename)
        if abs then return abs end
        return origPathForFile(filename, baseDirectory)
    end

    if type(_G.display) == "table" then
        if type(_G.display.newImage) == "function" then
            local origNewImage = _G.display.newImage
            _G.display.newImage = function(...)
                return rewriteDisplayArgs(origNewImage, ...)
            end
        end

        if type(_G.display.newImageRect) == "function" then
            local origNewImageRect = _G.display.newImageRect
            _G.display.newImageRect = function(...)
                return rewriteDisplayArgs(origNewImageRect, ...)
            end
        end
    end

    if type(_G.graphics) == "table" then
        if type(_G.graphics.newTexture) == "function" then
            local origNewTexture = _G.graphics.newTexture
            _G.graphics.newTexture = function(params)
                if type(params) == "table" and type(params.filename) == "string" then
                    local rel, dir = resolveAsset(params.filename)
                    if rel and dir then
                        local copy = {}
                        for k, v in pairs(params) do copy[k] = v end
                        copy.filename = rel
                        copy.baseDir  = dir
                        return origNewTexture(copy)
                    end
                end
                return origNewTexture(params)
            end
        end

        -- Day R loads battle muzzle-flash sprite sheets via graphics.newImageSheet(entry.pathFile, entry)!
        if type(_G.graphics.newImageSheet) == "function" then
            local origNewImageSheet = _G.graphics.newImageSheet
            _G.graphics.newImageSheet = function(filename, arg1, arg2)
                local rel, dir = resolveAsset(filename)
                if rel and dir then
                    if type(arg1) == "table" then
                        return origNewImageSheet(rel, dir, arg1)
                    else
                        return origNewImageSheet(rel, dir, arg2)
                    end
                end
                if arg2 ~= nil then
                    return origNewImageSheet(filename, arg1, arg2)
                end
                return origNewImageSheet(filename, arg1)
            end
        end
    end
end

if type(ModAPI.registerAssets) == "function" then
    ModAPI.registerAssets(MOD_ID, ASSET_MAP)
else
    installAssetOverlay()
end

-- =============================================================================
-- 2. CUSTOM SPRITE SHEETS (lib.interface.image_sheet_list)
-- =============================================================================
local CUSTOM_SHEETS = {
    {
        id = "suppressor_smoke",
        width = 256,
        height = 256,
        numFrames = 6,
        sheetContentWidth = 1536,
        sheetContentHeight = 256,
        sequences = {
            { name = "single", start = 1, count = 4, time = 360, loopCount = 1, loopDirection = "forward" },
            { name = "burst",  frames = { 1, 5, 6 }, time = 210, loopCount = 4, loopDirection = "forward" },
        },
    },
    {
        id = "gl_thumper_smoke",
        width = 256,
        height = 256,
        numFrames = 7,
        sheetContentWidth = 1792,
        sheetContentHeight = 256,
        sequences = {
            { name = "single", start = 1, count = 4, time = 420, loopCount = 1, loopDirection = "forward" },
            -- 30 RPM cadence (2000ms per shot) for multi-shot 40mm revolver launchers (Milkor M32A1):
            -- Slots 1..4 (421ms) play the crisp 40mm propellant puff; slots 5..19 (1579ms) hold transparent Frame 7
            -- while Round 1 arcs & detonates and the heavy 6-round cylinder indexes before Round 2 fires at t=2000ms!
            { name = "burst", frames = { 1, 2, 3, 4, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7 }, time = 2000, loopCount = 2, loopDirection = "forward" },
        },
    },
    {
        id = "flash_hider_ar",
        width = 256,
        height = 256,
        numFrames = 6,
        sheetContentWidth = 1536,
        sheetContentHeight = 256,
        sequences = {
            { name = "single", start = 1, count = 4, time = 360, loopCount = 1, loopDirection = "forward" },
            { name = "burst",  frames = { 1, 5, 6 }, time = 210, loopCount = 4, loopDirection = "forward" },
        },
    },
}

local function cloneTable(src)
    if type(src) ~= "table" then return src end
    local dst = {}
    for k, v in pairs(src) do
        dst[k] = cloneTable(v)
    end
    return dst
end

local function upsertById(list, entry)
    if type(list) ~= "table" then return end
    for i = 1, #list do
        if type(list[i]) == "table" and list[i].id == entry.id then
            for k, v in pairs(entry) do
                list[i][k] = cloneTable(v)
            end
            return
        end
    end
    list[#list + 1] = cloneTable(entry)
end

ModAPI.onModule("lib.interface.image_sheet_list", function(sheetList)
    if type(sheetList) ~= "table" then return end
    for i = 1, #CUSTOM_SHEETS do
        upsertById(sheetList, CUSTOM_SHEETS[i])
    end
end)

-- =============================================================================
-- 3. BATTLE ANIMATION PROFILES (lib.config.battle_animation_config)
-- =============================================================================
local SUBTLE_FLASH_LIGHT_SMG = {
    frontLigth = { 0.08, 0.01, 0, 0, 0.06, 0 },
    unitLight  = { 0.24, 0.04, 0, 0, 0.18, 0 },
    unitShadow = { 0.24, 0.04, 0, 0, 0.18, 0 },
}

local SUBTLE_FLASH_LIGHT_AR = {
    frontLigth = { 0.10, 0.02, 0, 0, 0.08, 0 },
    unitLight  = { 0.28, 0.05, 0, 0, 0.22, 0 },
    unitShadow = { 0.28, 0.05, 0, 0, 0.22, 0 },
}

local SUBTLE_FLASH_LIGHT_RIFLE = {
    frontLigth = { 0.12, 0.02, 0, 0, 0.10, 0 },
    unitLight  = { 0.32, 0.06, 0, 0, 0.25, 0 },
    unitShadow = { 0.32, 0.06, 0, 0, 0.25, 0 },
}

local function applyBattleAnimationConfig(cfg)
    if type(cfg) ~= "table" then return end

    -- 3a. Parabolic 40x46mm Grenade Warhead Trajectory (Tarkov split M406 3D warhead, zero rocket engine!)
    cfg.launcherGrenade = cfg.launcherGrenade or { defaultTypeId = "launcher_grenade" }
    local warheadArc = {
        imageId           = "tarkov_40mm_warhead",
        imageSize         = 0.36,
        speed             = 175,
        scaleMult         = 3.15,
        scaleDelayMult    = 0.28,
        upDelayMult       = 0.08,
        upScaleTimeMult   = 0.42,
        downScaleTimeMult = 0.22,
    }
    cfg.launcherGrenade.launcher_grenade_40mm = cloneTable(warheadArc)
    cfg.launcherGrenade.launcher_grenade      = cloneTable(warheadArc)

    -- 3b. Projectile Attack Profiles
    cfg.projectile_attack = cfg.projectile_attack or {}
    local pa = cfg.projectile_attack

    -- Upgrade vanilla m406 AND register dedicated grenadeLauncher40mm profile:
    -- Compact directional 40mm thumper propellant puff, zero orange flashLight, lobbed Tarkov M406 warhead!
    local glProfile = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "gl_thumper_smoke",
        flashSize         = 1.05,
        flashAlpha        = 0.72,
        flashLight        = nil,
        projectileLightId = nil,
        launcherGrenadeId = "launcher_grenade_40mm",
        recoil            = 0.20,
        soundId           = "m406",
    }
    pa.m406                = cloneTable(glProfile)
    pa.grenadeLauncher40mm = cloneTable(glProfile)

    -- Suppressed Firearms: ZERO muzzle flash, ZERO orange shooter glow, compact wispy baffle gas puff + subsonic non-tracer slug!
    pa.suppressedPistol = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "suppressor_smoke",
        flashSize         = 0.62,
        flashAlpha        = 0.52,
        flashLight        = nil,
        projectileImageId = "subsonic_shot",
        projectileLightId = nil,
        projectileAnchorY = 0.20,
        projectileSize    = 0.13,
        projectileSpeed   = 82,
        isAirflow         = true,
        recoil            = 0.07,
        soundId           = "pistol",
    }

    pa.suppressedSmg = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "suppressor_smoke",
        flashSize         = 0.68,
        flashAlpha        = 0.56,
        flashLight        = nil,
        projectileImageId = "subsonic_shot",
        projectileLightId = nil,
        projectileAnchorY = 0.20,
        projectileSize    = 0.13,
        projectileSpeed   = 82,
        isAirflow         = true,
        recoil            = 0.08,
        soundId           = "submachine_gun",
    }

    pa.suppressedAssaultRifle = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "suppressor_smoke",
        flashSize         = 0.76,
        flashAlpha        = 0.60,
        flashLight        = nil,
        projectileImageId = "subsonic_shot",
        projectileLightId = nil,
        projectileAnchorY = 0.22,
        projectileSize    = 0.12,
        projectileSpeed   = 76,
        isAirflow         = true,
        recoil            = 0.10,
        soundId           = "assault_rifle",
    }

    pa.suppressedRifle = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "suppressor_smoke",
        flashSize         = 0.82,
        flashAlpha        = 0.62,
        flashLight        = nil,
        projectileImageId = "subsonic_shot",
        projectileLightId = nil,
        projectileAnchorY = 0.25,
        projectileSize    = 0.125,
        projectileSpeed   = 76,
        isAirflow         = true,
        recoil            = 0.12,
        soundId           = "rifle",
    }

    -- Flash-Hider Firearms: Pinpoint 3-prong spark in frame 1/5 + compact directional propellant puff + 70% reduced illumination
    pa.flashHiddenSmg = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "flash_hider_ar",
        flashSize         = 0.80,
        flashAlpha        = 0.62,
        flashLight        = cloneTable(SUBTLE_FLASH_LIGHT_SMG),
        frontLigthSize    = 0.80,
        projectileImageId = "pistol_shot",
        projectileLightId = nil,
        projectileSize    = 0.18,
        isAirflow         = true,
        recoil            = 0.13,
        soundId           = "submachine_gun",
    }

    pa.flashHiddenAr = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "flash_hider_ar",
        flashSize         = 0.90,
        flashAlpha        = 0.65,
        flashLight        = cloneTable(SUBTLE_FLASH_LIGHT_AR),
        frontLigthSize    = 0.90,
        projectileAnchorY = 0.15,
        projectileImageId = "assault_rifle_shot",
        projectileLightId = nil,
        projectileSize    = 0.125,
        projectileSpeed   = 70,
        isAirflow         = true,
        recoil            = 0.16,
        soundId           = "assault_rifle",
    }

    pa.flashHiddenRifle = {
        flashAnchorY      = 0.925,
        flashSpriteId     = "flash_hider_ar",
        flashSize         = 0.96,
        flashAlpha        = 0.68,
        flashLight        = cloneTable(SUBTLE_FLASH_LIGHT_RIFLE),
        frontLigthSize    = 0.95,
        projectileAnchorY = 0.30,
        projectileImageId = "rifle_shot",
        projectileLightId = nil,
        projectileSize    = 0.125,
        projectileSpeed   = 70,
        isAirflow         = true,
        recoil            = 0.17,
        soundId           = "rifle",
    }
end

local applyAllLivePatches -- forward declaration

ModAPI.onModule("lib.config.battle_animation_config", function(cfg)
    applyBattleAnimationConfig(cfg)
    if type(applyAllLivePatches) == "function" then
        applyAllLivePatches()
    end
end)

-- =============================================================================
-- 4. WEAPON VFX ASSIGNMENTS (VANILLA + ALL INSTALLED MODS, LOAD-ORDER SAFE)
-- =============================================================================
local WEAPON_FX_MAP = {
    -- 4a. 40x46mm Grenade Launchers (NATO US Arsenal + Vanilla Smuggler/Event GLs)
    ["m79_thumper"]       = { type = "grenadeLauncher40mm", clearRocket = true, noFlashLight = true },
    ["milkor_m32_mgl"]    = { type = "grenadeLauncher40mm", clearRocket = true, noFlashLight = true },
    ["smug_launcher"]     = { type = "grenadeLauncher40mm", clearRocket = true, noFlashLight = true },
    ["smug_launcher_cmd"] = { type = "grenadeLauncher40mm", clearRocket = true, noFlashLight = true },
    ["smug26_gl"]         = { type = "grenadeLauncher40mm", clearRocket = true, noFlashLight = true },
    ["ch26_launcher"]     = { type = "grenadeLauncher40mm", clearRocket = true, noFlashLight = true },

    -- 4b. Integrally / Muzzle-Suppressed Pistols
    ["pb"]                = { type = "suppressedPistol", noFlashLight = true },
    ["pb_dual"]           = { type = "suppressedPistol", noFlashLight = true },

    -- 4c. Suppressed Assault Rifles & Carbines (9x39 Arsenal + NATO HK416D)
    ["as_val"]            = { type = "suppressedAssaultRifle", noFlashLight = true },
    ["as_val_mod4"]       = { type = "suppressedAssaultRifle", noFlashLight = true },
    ["hk416d_rifle"]      = { type = "suppressedAssaultRifle", noFlashLight = true },

    -- 4d. Suppressed Marksman / Sniper Rifles (Vanilla VSS, FWL VSS, SVU + 9x39 VSS/VSK-94)
    ["vss"]               = { type = "suppressedRifle", noFlashLight = true },
    ["fwl26_vss"]         = { type = "suppressedRifle", noFlashLight = true },
    ["svu"]               = { type = "suppressedRifle", noFlashLight = true },
    ["vss_9x39"]          = { type = "suppressedRifle", noFlashLight = true },
    ["kbp_vsk94"]         = { type = "suppressedRifle", noFlashLight = true },

    -- 4e. Dedicated 3-Prong / Birdcage / Slotted Flash-Hider Firearms
    -- Vanilla Marksman Rifles with slotted flash suppressors:
    ["svd"]               = { type = "flashHiddenRifle" },
    ["svk"]               = { type = "flashHiddenRifle" },
    -- 9x39 Arsenal:
    ["sr3m_vikhr"]        = { type = "flashHiddenAr" },
    -- NATO US Arsenal (birdcage / 3-prong / tri-lug flash suppressors):
    ["hk_mp5a3"]          = { type = "flashHiddenSmg" },
    ["hk_ump45"]          = { type = "flashHiddenSmg" },
    ["fn_p90"]            = { type = "flashHiddenSmg" },
    ["kriss_vector"]      = { type = "flashHiddenSmg" },
    ["m4a1_carbine"]      = { type = "flashHiddenAr" },
    ["m16a4_rifle"]       = { type = "flashHiddenAr" },
    ["steyr_aug_a3"]      = { type = "flashHiddenAr" },
    ["mk14_ebr"]          = { type = "flashHiddenRifle" },
    -- Russian Civilian & Custom Tactical Arsenal (birdcage / 3-prong flash hiders):
    ["sag_ak545"]         = { type = "flashHiddenAr" },
    ["adar_2_15"]         = { type = "flashHiddenAr" },
}

local RETAINED_WEAPON_LISTS = {}

local function patchWeaponEntry(entry, spec)
    if type(entry) ~= "table" or type(spec) ~= "table" then return false end
    if type(entry.animTable) ~= "table" then return false end
    local atk = entry.animTable.onAttack
    if type(atk) ~= "table" then return false end

    atk.id   = spec.id or "projectile_attack"
    atk.type = spec.type

    if spec.clearRocket then
        atk.rocketId = nil
    end
    if spec.noFlashLight then
        atk.flashLight        = nil
        atk.projectileLightId = nil
    end
    return true
end

local function patchWeaponListTable(list)
    if type(list) ~= "table" then return 0 end
    local count = 0
    for i = 1, #list do
        local entry = list[i]
        if type(entry) == "table" and type(entry.id) == "string" then
            local spec = WEAPON_FX_MAP[entry.id]
            if spec and patchWeaponEntry(entry, spec) then
                count = count + 1
            end
        end
    end
    return count
end

local BATTLE_WEAPON_MODULES = {
    "lib.battle.obj_list.weapon_human_list",
    "lib.battle.obj_list.weapon_ally_list",
    "lib.battle.obj_list.weapon_smug_list",
    "lib.battle.obj_list.weapon_china_list",
    "lib.battle.obj_list.weapon_fwl_list",
}

for i = 1, #BATTLE_WEAPON_MODULES do
    local modName = BATTLE_WEAPON_MODULES[i]
    ModAPI.onModule(modName, function(list)
        if type(list) == "table" then
            RETAINED_WEAPON_LISTS[#RETAINED_WEAPON_LISTS + 1] = list
            patchWeaponListTable(list)
            -- Schedule post-require pass so mods whose onModule callbacks run after battle_fx_overhaul are patched too!
            if type(_G.timer) == "table" and type(_G.timer.performWithDelay) == "function" then
                pcall(function()
                    _G.timer.performWithDelay(1, function()
                        if type(applyAllLivePatches) == "function" then applyAllLivePatches() end
                    end)
                    _G.timer.performWithDelay(300, function()
                        if type(applyAllLivePatches) == "function" then applyAllLivePatches() end
                    end)
                end)
            end
        end
    end)
end

-- Also hook battle_master:meetEnemy so live weapon VFX overrides are guaranteed before every combat encounter
ModAPI.onModule("lib.battle.battle_master", function()
    if type(_G.main) == "table" and type(_G.main.battle) == "table" and type(_G.main.battle.meetEnemy) == "function" then
        local battle = _G.main.battle
        if not battle.__bfxMeetWrapped then
            battle.__bfxMeetWrapped = true
            local origMeetEnemy = battle.meetEnemy
            function battle:meetEnemy(...)
                if type(applyAllLivePatches) == "function" then
                    applyAllLivePatches()
                end
                return origMeetEnemy(self, ...)
            end
        end
    end
end)

-- Public cross-mod API so future weapon packs can register suppressed/40mm/flash-hidden IDs directly
local fxApi = rawget(_G, "__dayrBattleFxOverhaul")
if type(fxApi) ~= "table" then
    fxApi = { version = 1 }
    _G.__dayrBattleFxOverhaul = fxApi
end

fxApi.weaponFxMap = WEAPON_FX_MAP
function fxApi.registerWeapon(weaponId, fxType, opts)
    if type(weaponId) ~= "string" or type(fxType) ~= "string" then return end
    local spec = { type = fxType }
    if type(opts) == "table" then
        for k, v in pairs(opts) do spec[k] = v end
    elseif fxType == "grenadeLauncher40mm" then
        spec.clearRocket  = true
        spec.noFlashLight = true
    elseif fxType:find("^suppressed") then
        spec.noFlashLight = true
    end
    WEAPON_FX_MAP[weaponId] = spec
end

applyAllLivePatches = function()
    -- 1. Re-scan all retained raw module tables (catches mods loaded alphabetically after battle_fx_overhaul!)
    for i = 1, #RETAINED_WEAPON_LISTS do
        patchWeaponListTable(RETAINED_WEAPON_LISTS[i])
    end

    if type(_G.main) ~= "table" then return end

    -- 2. Ensure custom sprite sheets are registered in live main.imageSheet
    pcall(function()
        if type(_G.main.imageSheet) == "table" and type(_G.main.imageSheet.init) == "function" then
            for i = 1, #CUSTOM_SHEETS do
                local def = CUSTOM_SHEETS[i]
                local existing = type(_G.main.imageSheet.get) == "function" and _G.main.imageSheet:get(def.id) or nil
                if not existing then
                    _G.main.imageSheet:init(cloneTable(def))
                end
            end
        end
    end)

    -- 3. Ensure live main.battle.animation.config also carries all custom profiles
    pcall(function()
        if type(_G.main.battle) == "table"
            and type(_G.main.battle.animation) == "table"
            and type(_G.main.battle.animation.config) == "table"
        then
            applyBattleAnimationConfig(_G.main.battle.animation.config)
        end
    end)

    -- 4. Patch live registered weapons in _G.main.battle.weapon:get(id)
    local patchedLive = 0
    pcall(function()
        if type(_G.main.battle) == "table"
            and type(_G.main.battle.weapon) == "table"
            and type(_G.main.battle.weapon.get) == "function"
        then
            for wId, spec in pairs(WEAPON_FX_MAP) do
                local liveW = _G.main.battle.weapon:get(wId)
                if liveW and patchWeaponEntry(liveW, spec) then
                    patchedLive = patchedLive + 1
                end
            end
        end
    end)
    return patchedLive
end

fxApi.applyAll = applyAllLivePatches

ModAPI.onGameBoot(function()
    if type(ModAPI.registerAssets) ~= "function" then
        installAssetOverlay()
    end
    local patched = applyAllLivePatches() or 0
    print(string.format("[battle_fx_overhaul] v1.0.0 active (live weapons patched: %d)", patched))

    -- Run once more on next Solar2D frame after all alphabetically later mods finish their onGameBoot callbacks
    if type(_G.timer) == "table" and type(_G.timer.performWithDelay) == "function" then
        pcall(function()
            _G.timer.performWithDelay(1, function()
                applyAllLivePatches()
            end)
        end)
    end
end)
