-- Russian Civilian & Custom Arsenal v1.0.0
-- 14 Russian Civilian, IPSC Competition, Hunting & Boutique Custom AR/AK Firearms
-- 7 Tarkov-Referenced Calibers + Escape from Tarkov Audio + 1-Tap Dual-Ammo Switching
-- Compatible with Day R Survival 1.920.1.2+ on Windows PC & Android (ModLoader v2/v3/v4, Lua 5.1)
-- Coexists seamlessly with nato_us_arsenal via idempotent appendUniqueById on shared calibers.
local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local unpack = table.unpack or unpack

local MOD_ID = "ru_civilian_arsenal"

-- Calibers (7: 3 Russian Tarkov calibers + 4 shared idempotently with nato_us_arsenal)
local AMMO_545_7N40 = "ammo_545x39_7n40"
local AMMO_762_BP = "ammo_762x39_bp"
local AMMO_366_AP = "ammo_366_tkm_ap"
local AMMO_9X19 = "ammo_9x19_nato"
local AMMO_12G = "ammo_12g_nato"
local AMMO_556 = "ammo_556x45_nato"
local AMMO_762_51 = "ammo_762x51_nato"

-- Spent Casings & Hulls (7)
local SHELL_545_7N40 = "shell_545x39_7n40"
local SHELL_762_BP = "shell_762x39_bp"
local SHELL_366_AP = "shell_366_tkm_ap"
local SHELL_9X19 = "shell_9x19_nato"
local SHELL_12G = "shell_12g_nato"
local SHELL_556 = "shell_556x45_nato"
local SHELL_762_51 = "shell_762x51_nato"

-- Shell Reload Recipe IDs (7)
local RELOAD_545_7N40 = "ammo_545x39_7n40_reload"
local RELOAD_762_BP = "ammo_762x39_bp_reload"
local RELOAD_366_AP = "ammo_366_tkm_ap_reload"
local RELOAD_9X19 = "ammo_9x19_nato_reload"
local RELOAD_12G = "ammo_12g_nato_reload"
local RELOAD_556 = "ammo_556x45_nato_reload"
local RELOAD_762_51 = "ammo_762x51_nato_reload"

-- Vanilla Soviet Fallback Ammo & Shells (verified in dayr_patched.car)
local VAN_AK_AMMO = "ak74_ammo"
local VAN_AK_SHELL = "ak74_shell"
local VAN_TT_AMMO = "tt_ammo"
local VAN_TT_SHELL = "tt_shell"
local VAN_SHOT_AMMO = "shotgun_ammo"
local VAN_SHOT_SHELL = "shotgun_shell"
local VAN_MOSIN_AMMO = "mosin_ammo"
local VAN_MOSIN_SHELL = "mosin_shell"

-- Firearms (14)
local W_NL545_DI = "cgnl_nl545_di"
local W_NL545_GP = "cgnl_nl545_gp"
local W_MK47 = "cmmg_mk47_mutant"
local W_NL47 = "cgnl_nl47"
local W_SAG545 = "sag_ak545"
local W_RD704 = "rd_704_custom"
local W_ADAR = "adar_2_15"
local W_STM9 = "stm_9_gen2"
local W_SAIGA9 = "saiga_9_carbine"
local W_VPO209 = "molot_vpo_209"
local W_VPO215 = "molot_vpo_215"
local W_MP155 = "baikal_mp155"
local W_T5000M = "orsis_t5000m"
local W_DVL10 = "lobaev_dvl10"

local ALL_WEAPONS = {
    W_NL545_DI, W_NL545_GP, W_MK47, W_NL47,
    W_SAG545, W_RD704, W_ADAR,
    W_STM9, W_SAIGA9,
    W_VPO209, W_VPO215, W_MP155,
    W_T5000M, W_DVL10,
}

local ALL_AMMOS = {
    AMMO_545_7N40, AMMO_762_BP, AMMO_366_AP,
    AMMO_9X19, AMMO_12G, AMMO_556, AMMO_762_51,
}

local ALL_SHELLS = {
    SHELL_545_7N40, SHELL_762_BP, SHELL_366_AP,
    SHELL_9X19, SHELL_12G, SHELL_556, SHELL_762_51,
}

local SOUND_AMMO_SWITCH = "ru_ammo_switch"

local function appendUniqueById(list, entries)
    if type(list) ~= "table" then
        return list, 0
    end
    local exists = {}
    for _, item in ipairs(list) do
        if type(item) == "table" and item.id then
            exists[item.id] = true
        end
    end
    local added = 0
    for _, entry in ipairs(entries) do
        if not exists[entry.id] then
            list[#list + 1] = entry
            exists[entry.id] = true
            added = added + 1
        end
    end
    return list, added
end

-- Universal PC + Android Custom Asset Overlay (PNG sprites & OGG audio)
local ASSET_MAP = {}
for _, aId in ipairs(ALL_AMMOS) do
    ASSET_MAP["image/items/" .. aId .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. aId .. ".png"
end
for _, sId in ipairs(ALL_SHELLS) do
    ASSET_MAP["image/items/" .. sId .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. sId .. ".png"
end
for _, wId in ipairs(ALL_WEAPONS) do
    ASSET_MAP["image/items/" .. wId .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. wId .. ".png"
    ASSET_MAP["image/battle/weapon_icon/" .. wId .. "_battle.png"] = "mods/" .. MOD_ID .. "/assets/" .. wId .. "_battle.png"
    ASSET_MAP["sound/android/weapon/" .. wId .. "_shot.ogg"] = "mods/" .. MOD_ID .. "/sounds/" .. wId .. "_shot.ogg"
end
ASSET_MAP["sound/android/weapon/" .. SOUND_AMMO_SWITCH .. ".ogg"] = "mods/" .. MOD_ID .. "/sounds/" .. SOUND_AMMO_SWITCH .. ".ogg"

local function normalizeAssetPath(p)
    if type(p) ~= "string" then
        return nil
    end
    return (p:gsub("\\", "/"):gsub("^/+", ""))
end

local function installAssetOverlay()
    if _G["__" .. MOD_ID .. "_overlay_installed"] then
        return
    end
    if type(system) ~= "table" or type(system.pathForFile) ~= "function" then
        return
    end
    _G["__" .. MOD_ID .. "_overlay_installed"] = true

    local origPathForFile = system.pathForFile

    local function isReadableFile(absPath)
        if type(absPath) ~= "string" or absPath == "" then
            return false
        end
        local fh = io.open(absPath, "rb")
        if fh then
            fh:close()
            return true
        end
        return false
    end

    local function resolveAsset(virtualPath)
        local norm = normalizeAssetPath(virtualPath)
        local rel = norm and ASSET_MAP[norm]
        if not rel then
            return nil, nil, nil
        end
        local dirs = {}
        if system.DocumentsDirectory ~= nil then dirs[#dirs + 1] = system.DocumentsDirectory end
        if system.ResourceDirectory ~= nil then dirs[#dirs + 1] = system.ResourceDirectory end
        for _, dir in ipairs(dirs) do
            local full = origPathForFile(rel, dir)
            if isReadableFile(full) then
                return rel, dir, full
            end
        end
        return nil, nil, nil
    end

    local function isDirToken(val)
        return val ~= nil and (
            val == system.ResourceDirectory
            or val == system.DocumentsDirectory
            or val == system.TemporaryDirectory
            or val == system.CachesDirectory
            or type(val) == "userdata"
        )
    end

    local function rewriteDisplayArgs(origFn, ...)
        local n = select("#", ...)
        local args = { ... }
        local fnIdx = type(args[1]) == "string" and 1 or (n >= 2 and type(args[2]) == "string" and 2 or nil)
        if fnIdx then
            local rel, dir = resolveAsset(args[fnIdx])
            if rel then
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
        return origFn(unpack(args, 1, n))
    end

    system.pathForFile = function(filename, baseDir)
        if type(filename) == "string" then
            local _, _, full = resolveAsset(filename)
            if full then
                return full
            end
        end
        return origPathForFile(filename, baseDir)
    end

    if type(display) == "table" then
        if type(display.newImage) == "function" then
            local origNewImage = display.newImage
            display.newImage = function(...)
                return rewriteDisplayArgs(origNewImage, ...)
            end
        end
        if type(display.newImageRect) == "function" then
            local origNewImageRect = display.newImageRect
            display.newImageRect = function(...)
                return rewriteDisplayArgs(origNewImageRect, ...)
            end
        end
    end

    if type(graphics) == "table" and type(graphics.newTexture) == "function" then
        local origNewTexture = graphics.newTexture
        graphics.newTexture = function(options)
            if type(options) == "table" and type(options.filename) == "string" then
                local rel, dir = resolveAsset(options.filename)
                if rel then
                    local copy = {}
                    for k, v in pairs(options) do
                        copy[k] = v
                    end
                    copy.filename = rel
                    copy.baseDir = dir
                    return origNewTexture(copy)
                end
            end
            return origNewTexture(options)
        end
    end

    if type(audio) == "table" then
        if type(audio.loadSound) == "function" then
            local origLoadSound = audio.loadSound
            audio.loadSound = function(filename, baseDir)
                local rel, dir = resolveAsset(filename)
                if rel then
                    return origLoadSound(rel, dir)
                end
                return origLoadSound(filename, baseDir)
            end
        end
        if type(audio.loadStream) == "function" then
            local origLoadStream = audio.loadStream
            audio.loadStream = function(filename, baseDir)
                local rel, dir = resolveAsset(filename)
                if rel then
                    return origLoadStream(rel, dir)
                end
                return origLoadStream(filename, baseDir)
            end
        end
    end
end

if ModAPI and type(ModAPI.registerAssets) == "function" then
    ModAPI.registerAssets(MOD_ID, ASSET_MAP)
else
    installAssetOverlay()
end

-- 1. Ammunition (7 Calibers)
local AMMO_ENTRIES = {
    {
        id = AMMO_545_7N40, template = "ammo", imageFile = AMMO_545_7N40,
        rank = 4, weight = 11, costAfterDeath = 6, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_545_7N40, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 2 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_762_BP, template = "ammo", imageFile = AMMO_762_BP,
        rank = 4, weight = 16, costAfterDeath = 7, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_762_BP, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 2 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_366_AP, template = "ammo", imageFile = AMMO_366_AP,
        rank = 3, weight = 19, costAfterDeath = 5, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_366_AP, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 2 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_9X19, template = "ammo", imageFile = AMMO_9X19,
        rank = 3, weight = 12, costAfterDeath = 4, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_9X19, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 1 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_12G, template = "ammo", imageFile = AMMO_12G,
        rank = 4, weight = 42, costAfterDeath = 6, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_12G, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 3 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_556, template = "ammo", imageFile = AMMO_556,
        rank = 4, weight = 13, costAfterDeath = 6, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_556, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 2 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_762_51, template = "ammo", imageFile = AMMO_762_51,
        rank = 5, weight = 25, costAfterDeath = 7, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_762_51, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 3 }, { "capsule", 1 } } } },
    },
}

-- 1b. Spent Casings & Hulls (7)
local COMPONENT_ENTRIES = {
    { id = SHELL_545_7N40, template = "shell", imageFile = SHELL_545_7N40, weight = 5 },
    { id = SHELL_762_BP, template = "shell", imageFile = SHELL_762_BP, weight = 7 },
    { id = SHELL_366_AP, template = "shell", imageFile = SHELL_366_AP, weight = 8 },
    { id = SHELL_9X19, template = "shell", imageFile = SHELL_9X19, weight = 4 },
    { id = SHELL_12G, template = "shell", imageFile = SHELL_12G, weight = 9 },
    { id = SHELL_556, template = "shell", imageFile = SHELL_556, weight = 6 },
    { id = SHELL_762_51, template = "shell", imageFile = SHELL_762_51, weight = 11 },
}

-- 2. Inventory Firearms (14)
local WEAPON_ENTRIES = {
    {
        id = W_NL545_DI, template = "firearm_template", imageFile = W_NL545_DI,
        rank = 5, weight = 3100, durabilityMax = 90, level = { "weapon", 84 },
        addTags = { "heavy_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_545_7N40, 4 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_545_7N40, { 0, 4 } } } } },
    },
    {
        id = W_NL545_GP, template = "firearm_template", imageFile = W_NL545_GP,
        rank = 5, weight = 3250, durabilityMax = 110, level = { "weapon", 86 },
        addTags = { "heavy_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_545_7N40, 4 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_545_7N40, { 0, 4 } } } } },
    },
    {
        id = W_MK47, template = "firearm_template", imageFile = W_MK47,
        rank = 5, weight = 3300, durabilityMax = 95, level = { "weapon", 86 },
        addTags = { "heavy_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_762_BP, 4 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762_BP, { 0, 4 } } } } },
    },
    {
        id = W_NL47, template = "firearm_template", imageFile = W_NL47,
        rank = 5, weight = 3400, durabilityMax = 100, level = { "weapon", 88 },
        addTags = { "heavy_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_762_BP, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762_BP, { 0, 3 } } } } },
    },
    {
        id = W_SAG545, template = "firearm_template", imageFile = W_SAG545,
        rank = 4, weight = 3350, durabilityMax = 100, level = { "weapon", 82 },
        addTags = { "heavy_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_545_7N40, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_545_7N40, { 0, 3 } } } } },
    },
    {
        id = W_RD704, template = "firearm_template", imageFile = W_RD704,
        rank = 4, weight = 3050, durabilityMax = 95, level = { "weapon", 83 },
        addTags = { "heavy_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_762_BP, 4 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762_BP, { 0, 4 } } } } },
    },
    {
        id = W_ADAR, template = "firearm_template", imageFile = W_ADAR,
        rank = 4, weight = 3200, durabilityMax = 80, level = { "weapon", 72 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_556, 2 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_556, { 0, 2 } } } } },
    },
    {
        id = W_STM9, template = "firearm_template", imageFile = W_STM9,
        rank = 4, weight = 2750, durabilityMax = 85, level = { "weapon", 74 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_9X19, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_9X19, { 0, 3 } } } } },
    },
    {
        id = W_SAIGA9, template = "firearm_template", imageFile = W_SAIGA9,
        rank = 4, weight = 3000, durabilityMax = 90, level = { "weapon", 70 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_9X19, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_9X19, { 0, 3 } } } } },
    },
    {
        id = W_VPO209, template = "firearm_template", imageFile = W_VPO209,
        rank = 3, weight = 3550, durabilityMax = 85, level = { "weapon", 66 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_366_AP, 2 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_366_AP, { 0, 2 } } } } },
    },
    {
        id = W_VPO215, template = "firearm_template", imageFile = W_VPO215,
        rank = 3, weight = 2800, durabilityMax = 85, level = { "weapon", 62 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_366_AP, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_366_AP, { 0, 1 } } } } },
    },
    {
        id = W_MP155, template = "firearm_template", imageFile = W_MP155,
        rank = 4, weight = 3250, durabilityMax = 85, level = { "weapon", 76 },
        addTags = { "heavy_weapon", "not_package", "shotgun_tag" }, ammo = { AMMO_12G, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_12G, { 0, 3 } } } } },
    },
    {
        id = W_T5000M, template = "firearm_template", imageFile = W_T5000M,
        rank = 5, weight = 5800, durabilityMax = 95, level = { "weapon", 90 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_762_51, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762_51, { 0, 1 } } } } },
    },
    {
        id = W_DVL10, template = "firearm_template", imageFile = W_DVL10,
        rank = 5, weight = 4850, durabilityMax = 90, level = { "weapon", 92 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_762_51, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762_51, { 0, 1 } } } } },
    },
}

-- 3. Battle Weapons (14)
local BATTLE_WEAPON_ENTRIES = {
    {
        id = W_NL545_DI, ap = 2, damage = { 660, 820 },
        isArmorPiercing = true, damageArmorMult = 0.45,
        chanceCrit = 0.28, damageCrit = { 960, 1190 }, range = 6, destroyDurability = 2,
        iconFile = W_NL545_DI .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.25 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 4, type = "assaultRifle", soundId = W_NL545_DI .. "_shot" } },
    },
    {
        id = W_NL545_GP, ap = 2, damage = { 680, 840 },
        isArmorPiercing = true, damageArmorMult = 0.48, isCounterAttack = true,
        chanceCrit = 0.25, damageCrit = { 980, 1210 }, range = 5, destroyDurability = 2,
        iconFile = W_NL545_GP .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.30 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 4, type = "assaultRifle", soundId = W_NL545_GP .. "_shot" } },
    },
    {
        id = W_MK47, ap = 2, damage = { 730, 900 },
        isArmorPiercing = true, damageArmorMult = 0.55, isIgnoreCounterAttack = true,
        chanceCrit = 0.24, damageCrit = { 1040, 1290 }, range = 6, destroyDurability = 2,
        iconFile = W_MK47 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 4, type = "assaultRifle", soundId = W_MK47 .. "_shot" } },
    },
    {
        id = W_NL47, ap = 2, damage = { 700, 870 },
        isArmorPiercing = true, damageArmorMult = 0.58, isCounterAttack = true,
        chanceCrit = 0.32, damageCrit = { 1060, 1320 }, range = 6, destroyDurability = 2,
        iconFile = W_NL47 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "assaultRifle", soundId = W_NL47 .. "_shot" } },
    },
    {
        id = W_SAG545, ap = 2, damage = { 615, 765 },
        isArmorPiercing = true, damageArmorMult = 0.42,
        chanceCrit = 0.26, damageCrit = { 890, 1110 }, range = 6, destroyDurability = 2,
        iconFile = W_SAG545 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.25 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "assaultRifle", soundId = W_SAG545 .. "_shot" } },
    },
    {
        id = W_RD704, ap = 2, damage = { 690, 855 },
        isArmorPiercing = true, damageArmorMult = 0.50, isIgnoreCounterAttack = true,
        chanceCrit = 0.22, damageCrit = { 980, 1210 }, range = 5, destroyDurability = 2,
        iconFile = W_RD704 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 4, type = "assaultRifle", soundId = W_RD704 .. "_shot" } },
    },
    {
        id = W_ADAR, ap = 1, damage = { 340, 425 },
        isArmorPiercing = true, damageArmorMult = 0.38,
        chanceCrit = 0.25, damageCrit = { 510, 640 }, range = 6, destroyDurability = 2,
        iconFile = W_ADAR .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.22 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 2, type = "rifle", soundId = W_ADAR .. "_shot" } },
    },
    {
        id = W_STM9, ap = 1, damage = { 355, 445 },
        isArmorPiercing = true, damageArmorMult = 0.32, isIgnoreCounterAttack = true,
        chanceCrit = 0.30, damageCrit = { 540, 680 }, range = 4, destroyDurability = 2,
        iconFile = W_STM9 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.22 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "smg", soundId = W_STM9 .. "_shot" } },
    },
    {
        id = W_SAIGA9, ap = 1, damage = { 335, 420 },
        isArmorPiercing = true, damageArmorMult = 0.30, isIgnoreCounterAttack = true,
        chanceCrit = 0.24, damageCrit = { 500, 630 }, range = 4, destroyDurability = 2,
        iconFile = W_SAIGA9 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.25 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "smg", soundId = W_SAIGA9 .. "_shot" } },
    },
    {
        id = W_VPO209, ap = 1, damage = { 365, 455 },
        isArmorPiercing = true, damageArmorMult = 0.45,
        chanceCrit = 0.25, damageCrit = { 550, 690 }, range = 5, destroyDurability = 2,
        iconFile = W_VPO209 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.38 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 2, type = "rifle", soundId = W_VPO209 .. "_shot" } },
    },
    {
        id = W_VPO215, ap = 1, damage = { 330, 415 },
        isArmorPiercing = true, damageArmorMult = 0.50,
        chanceCrit = 0.42, damageCrit = { 590, 740 }, range = 7, destroyDurability = 2,
        iconFile = W_VPO215 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = W_VPO215 .. "_shot" } },
    },
    {
        id = W_MP155, ap = 2, damage = { 1080, 1350 },
        isArmorPiercing = true, damageArmorMult = 0.48, isIgnoreCounterAttack = true,
        chanceCrit = 0.30, damageCrit = { 1620, 2020 }, range = 4, destroyDurability = 2,
        iconFile = W_MP155 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "shotgun_tag" },
        effectList = { { id = "bleeding", chance = 0.45 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "shotgun", soundId = W_MP155 .. "_shot" } },
    },
    {
        id = W_T5000M, ap = 1, damage = { 430, 540 },
        isArmorPiercing = true, damageArmorMult = 0.72,
        chanceCrit = 0.50, damageCrit = { 790, 990 }, range = 8, destroyDurability = 2,
        iconFile = W_T5000M .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.45 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = W_T5000M .. "_shot" } },
    },
    {
        id = W_DVL10, ap = 1, damage = { 410, 515 },
        isArmorPiercing = true, damageArmorMult = 0.68, isIgnoreCounterAttack = true,
        chanceCrit = 0.55, damageCrit = { 780, 980 }, range = 8, destroyDurability = 2,
        iconFile = W_DVL10 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.50 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = W_DVL10 .. "_shot" } },
    },
}

-- 4. Custom Escape from Tarkov Firing & Bolt-Switch Sounds (15)
local SOUND_ENTRIES = {
    {
        id = SOUND_AMMO_SWITCH,
        pathFile = "sound/android/weapon/" .. SOUND_AMMO_SWITCH .. ".ogg",
    },
}
for _, wId in ipairs(ALL_WEAPONS) do
    SOUND_ENTRIES[#SOUND_ENTRIES + 1] = {
        id = wId .. "_shot",
        pathFile = "sound/android/weapon/" .. wId .. "_shot.ogg",
    }
end

-- 4b. 1-Tap Durability-Preserving Dual-Ammo Switcher (Tarkov AP <-> Vanilla Soviet Surplus)
local WEAPON_MODES = {}
for _, wId in ipairs(ALL_WEAPONS) do
    WEAPON_MODES[wId] = "ap"
end

local function makeRifleProfile(enBase, ruBase, shots, apSpec, surpSpec)
    return {
        shots = shots,
        en_base = enBase,
        ru_base = ruBase,
        ap = apSpec,
        surplus = surpSpec,
    }
end

local DUAL_AMMO_PROFILES = {
    [W_NL545_DI] = makeRifleProfile("CGNL NL545 (DI)", "CGNL NL545 (DI)", 4, {
        ammoId = AMMO_545_7N40, shellId = SHELL_545_7N40,
        en_suffix = " [7N40 AP]", ru_suffix = " [7Н40 БП]",
        en_btn = "Load 5.45 Surplus", ru_btn = "Зарядить 5,45 (об.)",
        battle = { ap = 2, damage = { 660, 820 }, isArmorPiercing = true, damageArmorMult = 0.45, chanceCrit = 0.28, damageCrit = { 960, 1190 }, range = 6, traumaGroupId = "firearm", effectChance = 0.25, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_AK_AMMO, shellId = VAN_AK_SHELL,
        en_suffix = " [5.45 Surplus]", ru_suffix = " [5,45 об.]",
        en_btn = "Load 5.45 7N40 AP", ru_btn = "Зарядить 5,45 7Н40 БП",
        battle = { ap = 2, damage = { 560, 700 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.20, damageCrit = { 780, 980 }, range = 5, traumaGroupId = "firearm", effectChance = 0.20, attackAnimId = "projectile_attack" },
    }),
    [W_NL545_GP] = makeRifleProfile("CGNL NL545 (GP)", "CGNL NL545 (GP)", 4, {
        ammoId = AMMO_545_7N40, shellId = SHELL_545_7N40,
        en_suffix = " [7N40 AP]", ru_suffix = " [7Н40 БП]",
        en_btn = "Load 5.45 Surplus", ru_btn = "Зарядить 5,45 (об.)",
        battle = { ap = 2, damage = { 680, 840 }, isArmorPiercing = true, damageArmorMult = 0.48, chanceCrit = 0.25, damageCrit = { 980, 1210 }, range = 5, traumaGroupId = "firearm", effectChance = 0.30, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_AK_AMMO, shellId = VAN_AK_SHELL,
        en_suffix = " [5.45 Surplus]", ru_suffix = " [5,45 об.]",
        en_btn = "Load 5.45 7N40 AP", ru_btn = "Зарядить 5,45 7Н40 БП",
        battle = { ap = 2, damage = { 575, 715 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.18, damageCrit = { 800, 995 }, range = 5, traumaGroupId = "firearm", effectChance = 0.25, attackAnimId = "projectile_attack" },
    }),
    [W_MK47] = makeRifleProfile("CMMG Mk47 Mutant", "CMMG Mk47 Mutant", 4, {
        ammoId = AMMO_762_BP, shellId = SHELL_762_BP,
        en_suffix = " [MAI AP]", ru_suffix = " [MAI БП]",
        en_btn = "Load 7.62 Surplus", ru_btn = "Зарядить 7,62 (об.)",
        battle = { ap = 2, damage = { 730, 900 }, isArmorPiercing = true, damageArmorMult = 0.55, chanceCrit = 0.24, damageCrit = { 1040, 1290 }, range = 6, traumaGroupId = "firearm", effectChance = 0.35, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_AK_AMMO, shellId = VAN_AK_SHELL,
        en_suffix = " [7.62 Surplus]", ru_suffix = " [7,62 об.]",
        en_btn = "Load 7.62 MAI AP", ru_btn = "Зарядить 7,62 MAI БП",
        battle = { ap = 2, damage = { 610, 760 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.18, damageCrit = { 850, 1060 }, range = 5, traumaGroupId = "firearm", effectChance = 0.30, attackAnimId = "projectile_attack" },
    }),
    [W_NL47] = makeRifleProfile("CGNL NL47", "CGNL NL47", 3, {
        ammoId = AMMO_762_BP, shellId = SHELL_762_BP,
        en_suffix = " [MAI AP]", ru_suffix = " [MAI БП]",
        en_btn = "Load 7.62 Surplus", ru_btn = "Зарядить 7,62 (об.)",
        battle = { ap = 2, damage = { 700, 870 }, isArmorPiercing = true, damageArmorMult = 0.58, chanceCrit = 0.32, damageCrit = { 1060, 1320 }, range = 6, traumaGroupId = "firearm", effectChance = 0.35, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_AK_AMMO, shellId = VAN_AK_SHELL,
        en_suffix = " [7.62 Surplus]", ru_suffix = " [7,62 об.]",
        en_btn = "Load 7.62 MAI AP", ru_btn = "Зарядить 7,62 MAI БП",
        battle = { ap = 2, damage = { 590, 735 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.24, damageCrit = { 860, 1070 }, range = 6, traumaGroupId = "firearm", effectChance = 0.28, attackAnimId = "projectile_attack" },
    }),
    [W_SAG545] = makeRifleProfile("SAG AK-545", "SAG AK-545", 3, {
        ammoId = AMMO_545_7N40, shellId = SHELL_545_7N40,
        en_suffix = " [7N40 AP]", ru_suffix = " [7Н40 БП]",
        en_btn = "Load 5.45 Surplus", ru_btn = "Зарядить 5,45 (об.)",
        battle = { ap = 2, damage = { 615, 765 }, isArmorPiercing = true, damageArmorMult = 0.42, chanceCrit = 0.26, damageCrit = { 890, 1110 }, range = 6, traumaGroupId = "firearm", effectChance = 0.25, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_AK_AMMO, shellId = VAN_AK_SHELL,
        en_suffix = " [5.45 Surplus]", ru_suffix = " [5,45 об.]",
        en_btn = "Load 5.45 7N40 AP", ru_btn = "Зарядить 5,45 7Н40 БП",
        battle = { ap = 2, damage = { 520, 650 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.18, damageCrit = { 730, 910 }, range = 5, traumaGroupId = "firearm", effectChance = 0.20, attackAnimId = "projectile_attack" },
    }),
    [W_RD704] = makeRifleProfile("RD-704 Custom", "RD-704 Custom", 4, {
        ammoId = AMMO_762_BP, shellId = SHELL_762_BP,
        en_suffix = " [MAI AP]", ru_suffix = " [MAI БП]",
        en_btn = "Load 7.62 Surplus", ru_btn = "Зарядить 7,62 (об.)",
        battle = { ap = 2, damage = { 690, 855 }, isArmorPiercing = true, damageArmorMult = 0.50, chanceCrit = 0.22, damageCrit = { 980, 1210 }, range = 5, traumaGroupId = "firearm", effectChance = 0.35, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_AK_AMMO, shellId = VAN_AK_SHELL,
        en_suffix = " [7.62 Surplus]", ru_suffix = " [7,62 об.]",
        en_btn = "Load 7.62 MAI AP", ru_btn = "Зарядить 7,62 MAI БП",
        battle = { ap = 2, damage = { 580, 720 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.16, damageCrit = { 810, 1005 }, range = 4, traumaGroupId = "firearm", effectChance = 0.28, attackAnimId = "projectile_attack" },
    }),
    [W_ADAR] = makeRifleProfile("ADAR 2-15", "ADAR 2-15", 2, {
        ammoId = AMMO_556, shellId = SHELL_556,
        en_suffix = " [M855A1]", ru_suffix = " [M855A1]",
        en_btn = "Load .223 Surplus", ru_btn = "Зарядить .223 (об.)",
        battle = { ap = 1, damage = { 340, 425 }, isArmorPiercing = true, damageArmorMult = 0.38, chanceCrit = 0.25, damageCrit = { 510, 640 }, range = 6, traumaGroupId = "firearm", effectChance = 0.22, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_AK_AMMO, shellId = VAN_AK_SHELL,
        en_suffix = " [.223 Surplus]", ru_suffix = " [.223 об.]",
        en_btn = "Load 5.56 M855A1", ru_btn = "Зарядить 5,56 M855A1",
        battle = { ap = 1, damage = { 285, 360 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.18, damageCrit = { 415, 525 }, range = 5, traumaGroupId = "firearm", effectChance = 0.18, attackAnimId = "projectile_attack" },
    }),
    [W_STM9] = makeRifleProfile("STM-9 Gen.2", "STM-9 Gen.2", 3, {
        ammoId = AMMO_9X19, shellId = SHELL_9X19,
        en_suffix = " [9x19 AP]", ru_suffix = " [9x19 БП]",
        en_btn = "Load 9mm Surplus", ru_btn = "Зарядить 9 мм (об.)",
        battle = { ap = 1, damage = { 355, 445 }, isArmorPiercing = true, damageArmorMult = 0.32, chanceCrit = 0.30, damageCrit = { 540, 680 }, range = 4, traumaGroupId = "firearm", effectChance = 0.22, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_TT_AMMO, shellId = VAN_TT_SHELL,
        en_suffix = " [9mm Surplus]", ru_suffix = " [9 мм об.]",
        en_btn = "Load 9x19 AP 6.3", ru_btn = "Зарядить 9x19 AP 6.3",
        battle = { ap = 1, damage = { 295, 370 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.22, damageCrit = { 440, 550 }, range = 4, traumaGroupId = "firearm", effectChance = 0.18, attackAnimId = "projectile_attack" },
    }),
    [W_SAIGA9] = makeRifleProfile("Saiga-9", "Сайга-9", 3, {
        ammoId = AMMO_9X19, shellId = SHELL_9X19,
        en_suffix = " [9x19 AP]", ru_suffix = " [9x19 БП]",
        en_btn = "Load 9mm Surplus", ru_btn = "Зарядить 9 мм (об.)",
        battle = { ap = 1, damage = { 335, 420 }, isArmorPiercing = true, damageArmorMult = 0.30, chanceCrit = 0.24, damageCrit = { 500, 630 }, range = 4, traumaGroupId = "firearm", effectChance = 0.25, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_TT_AMMO, shellId = VAN_TT_SHELL,
        en_suffix = " [9mm Surplus]", ru_suffix = " [9 мм об.]",
        en_btn = "Load 9x19 AP 6.3", ru_btn = "Зарядить 9x19 AP 6.3",
        battle = { ap = 1, damage = { 280, 355 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.18, damageCrit = { 410, 515 }, range = 4, traumaGroupId = "firearm", effectChance = 0.20, attackAnimId = "projectile_attack" },
    }),
    [W_VPO209] = makeRifleProfile("Molot VPO-209", "Молот ВПО-209", 2, {
        ammoId = AMMO_366_AP, shellId = SHELL_366_AP,
        en_suffix = " [.366 AP-M]", ru_suffix = " [.366 БП-М]",
        en_btn = "Load Hunting Slug", ru_btn = "Зарядить охот. пулю",
        battle = { ap = 1, damage = { 365, 455 }, isArmorPiercing = true, damageArmorMult = 0.45, chanceCrit = 0.25, damageCrit = { 550, 690 }, range = 5, traumaGroupId = "firearm", effectChance = 0.38, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_SHOT_AMMO, shellId = VAN_SHOT_SHELL,
        en_suffix = " [Lead Slug]", ru_suffix = " [Свинц. пуля]",
        en_btn = "Load .366 AP-M", ru_btn = "Зарядить .366 БП-М",
        battle = { ap = 1, damage = { 305, 380 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.18, damageCrit = { 445, 560 }, range = 4, traumaGroupId = "firearm", effectChance = 0.32, attackAnimId = "projectile_attack" },
    }),
    [W_VPO215] = makeRifleProfile("VPO-215 Gornostay", "ВПО-215 «Горностай»", 1, {
        ammoId = AMMO_366_AP, shellId = SHELL_366_AP,
        en_suffix = " [.366 AP-M]", ru_suffix = " [.366 БП-М]",
        en_btn = "Load Hunting Slug", ru_btn = "Зарядить охот. пулю",
        battle = { ap = 1, damage = { 330, 415 }, isArmorPiercing = true, damageArmorMult = 0.50, chanceCrit = 0.42, damageCrit = { 590, 740 }, range = 7, traumaGroupId = "firearm", effectChance = 0.35, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_SHOT_AMMO, shellId = VAN_SHOT_SHELL,
        en_suffix = " [Lead Slug]", ru_suffix = " [Свинц. пуля]",
        en_btn = "Load .366 AP-M", ru_btn = "Зарядить .366 БП-М",
        battle = { ap = 1, damage = { 275, 345 }, isArmorPiercing = false, damageArmorMult = nil, chanceCrit = 0.32, damageCrit = { 470, 590 }, range = 6, traumaGroupId = "firearm", effectChance = 0.30, attackAnimId = "projectile_attack" },
    }),
    [W_MP155] = makeRifleProfile("Baikal MP-155", "МР-155 «Байкал»", 3, {
        ammoId = AMMO_12G, shellId = SHELL_12G,
        en_suffix = " [12G Slug]", ru_suffix = " [Пуля 12к]",
        en_btn = "Load Buckshot", ru_btn = "Зарядить картечь",
        battle = { ap = 2, attackChance = nil, damage = { 1080, 1350 }, isArmorPiercing = true, damageArmorMult = 0.48, chanceCrit = 0.30, damageCrit = { 1620, 2020 }, isHalfDamage = false, isTargetShotgun = false, range = 4, traumaGroupId = "firearm", effectChance = 0.45, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_SHOT_AMMO, shellId = VAN_SHOT_SHELL,
        en_suffix = " [Buckshot]", ru_suffix = " [Картечь]",
        en_btn = "Load 12G Slug", ru_btn = "Зарядить пулю 12к",
        battle = { ap = 2, attackChance = 0.12, damage = { 1020, 1290 }, isArmorPiercing = true, damageArmorMult = 0.28, chanceCrit = nil, damageCrit = nil, isHalfDamage = true, isTargetShotgun = true, range = 2, traumaGroupId = nil, effectChance = 0.40, attackAnimId = "shotgun_attack" },
    }),
    [W_T5000M] = makeRifleProfile("ORSIS T-5000M", "ОРСИС Т-5000М", 1, {
        ammoId = AMMO_762_51, shellId = SHELL_762_51,
        en_suffix = " [M80A1 AP]", ru_suffix = " [M80A1 БП]",
        en_btn = "Load 7.62x54R", ru_btn = "Зарядить 7,62x54R",
        battle = { ap = 1, damage = { 430, 540 }, isArmorPiercing = true, damageArmorMult = 0.72, chanceCrit = 0.50, damageCrit = { 790, 990 }, range = 8, traumaGroupId = "firearm", effectChance = 0.45, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_MOSIN_AMMO, shellId = VAN_MOSIN_SHELL,
        en_suffix = " [7.62x54R]", ru_suffix = " [7,62x54R]",
        en_btn = "Load 7.62x51 M80A1", ru_btn = "Зарядить 7,62x51 M80A1",
        battle = { ap = 1, damage = { 365, 460 }, isArmorPiercing = true, damageArmorMult = 0.45, chanceCrit = 0.40, damageCrit = { 640, 805 }, range = 8, traumaGroupId = "firearm", effectChance = 0.38, attackAnimId = "projectile_attack" },
    }),
    [W_DVL10] = makeRifleProfile("Lobaev DVL-10 M2", "Лобаев ДВЛ-10 М2", 1, {
        ammoId = AMMO_762_51, shellId = SHELL_762_51,
        en_suffix = " [M80A1 AP]", ru_suffix = " [M80A1 БП]",
        en_btn = "Load 7.62x54R", ru_btn = "Зарядить 7,62x54R",
        battle = { ap = 1, damage = { 410, 515 }, isArmorPiercing = true, damageArmorMult = 0.68, chanceCrit = 0.55, damageCrit = { 780, 980 }, range = 8, traumaGroupId = "firearm", effectChance = 0.50, attackAnimId = "projectile_attack" },
    }, {
        ammoId = VAN_MOSIN_AMMO, shellId = VAN_MOSIN_SHELL,
        en_suffix = " [7.62x54R]", ru_suffix = " [7,62x54R]",
        en_btn = "Load 7.62x51 M80A1", ru_btn = "Зарядить 7,62x51 M80A1",
        battle = { ap = 1, damage = { 350, 440 }, isArmorPiercing = true, damageArmorMult = 0.42, chanceCrit = 0.45, damageCrit = { 630, 790 }, range = 7, traumaGroupId = "firearm", effectChance = 0.40, attackAnimId = "projectile_attack" },
    }),
}

local function findById(list, targetId)
    for _, entry in ipairs(list) do
        if type(entry) == "table" and entry.id == targetId then
            return entry
        end
    end
    return nil
end

local function isRussianActive()
    if type(_G.main) == "table" and type(_G.main.language) == "table" then
        local lang = _G.main.language.lang or _G.main.language.currentLang or _G.main.language.id
        if type(lang) == "string" and lang:lower():find("^ru") then
            return true
        end
    end
    return false
end

local function getModesSavePath()
    if type(system) == "table" and type(system.pathForFile) == "function" and system.DocumentsDirectory ~= nil then
        local ok, p = pcall(system.pathForFile, MOD_ID .. "_modes.cfg", system.DocumentsDirectory)
        if ok and type(p) == "string" and p ~= "" then
            return p
        end
    end
    return nil
end

local function loadSavedModes()
    local path = getModesSavePath()
    if not path then return end
    local fh = io.open(path, "r")
    if not fh then return end
    for line in fh:lines() do
        local k, v = line:match("^%s*([%w_]+)%s*=%s*([%w_]+)%s*$")
        if k and DUAL_AMMO_PROFILES[k] and (v == "ap" or v == "surplus") then
            WEAPON_MODES[k] = v
        end
    end
    fh:close()
end

local function saveWeaponModes()
    local path = getModesSavePath()
    if not path then return end
    local fh = io.open(path, "w")
    if not fh then return end
    for _, wId in ipairs(ALL_WEAPONS) do
        fh:write(wId .. "=" .. tostring(WEAPON_MODES[wId] or "ap") .. "\n")
    end
    fh:close()
end

local applyWeaponMode

local function makeToggleAction(wId)
    return function()
        local cur = WEAPON_MODES[wId] or "ap"
        local nextMode = (cur == "ap") and "surplus" or "ap"
        applyWeaponMode(wId, nextMode)
        saveWeaponModes()
        ModAPI.log(MOD_ID .. ": switched " .. wId .. " ammo mode -> " .. nextMode)
        if type(_G.main) == "table" and type(_G.main.interface) == "table" then
            pcall(function()
                local popup = _G.main.interface.item_obj_info
                if type(popup) == "table" and type(popup.closeAction) == "function" then
                    popup.closeAction()
                end
            end)
        end
    end
end

applyWeaponMode = function(wId, mode)
    local spec = DUAL_AMMO_PROFILES[wId]
    if not spec then return end
    if mode ~= "ap" and mode ~= "surplus" then
        mode = "ap"
    end
    WEAPON_MODES[wId] = mode
    local prof = spec[mode]
    local ru = isRussianActive()
    local displayName = (ru and spec.ru_base or spec.en_base) .. (ru and prof.ru_suffix or prof.en_suffix)
    local btnLabel = ru and prof.ru_btn or prof.en_btn

    local function patchItemTable(t)
        if type(t) ~= "table" then return end
        t.ammo = { prof.ammoId, spec.shots }
        t.name = displayName
        t.events = t.events or {}
        t.events.usedInBattle = {
            depreciation = 1,
            give = { { prof.shellId, { 0, spec.shots } } },
        }
        t.events.use = {
            name = btnLabel,
            spendTime = 0,
            sound = SOUND_AMMO_SWITCH,
            action = makeToggleAction(wId),
        }
    end

    local function patchBattleTable(b)
        if type(b) ~= "table" then return end
        local bp = prof.battle
        b.name = displayName
        b.ap = bp.ap
        b.attackChance = bp.attackChance
        b.damage = { bp.damage[1], bp.damage[2] }
        b.isArmorPiercing = bp.isArmorPiercing
        b.damageArmorMult = bp.damageArmorMult
        b.chanceCrit = bp.chanceCrit
        b.damageCrit = bp.damageCrit and { bp.damageCrit[1], bp.damageCrit[2] } or nil
        b.isHalfDamage = bp.isHalfDamage or false
        b.isTargetShotgun = bp.isTargetShotgun or false
        b.range = bp.range
        b.traumaGroupId = bp.traumaGroupId
        b.effectList = { { id = "bleeding", chance = bp.effectChance } }
        if type(b.animTable) == "table" and type(b.animTable.onAttack) == "table" then
            b.animTable.onAttack.id = bp.attackAnimId
            b.animTable.onAttack.shotNum = spec.shots
        end
    end

    patchItemTable(findById(WEAPON_ENTRIES, wId))
    patchBattleTable(findById(BATTLE_WEAPON_ENTRIES, wId))

    if type(_G.strings) == "table" and type(_G.strings[wId]) == "table" then
        _G.strings[wId].name = displayName
    end

    if type(_G.main) == "table" then
        pcall(function()
            if type(_G.main.itemlist) == "table" and type(_G.main.itemlist.get) == "function" then
                local liveItem = _G.main.itemlist:get(wId)
                patchItemTable(liveItem)
            end
            if type(_G.main.battle) == "table" and type(_G.main.battle.weapon) == "table" and type(_G.main.battle.weapon.get) == "function" then
                local liveBattle = _G.main.battle.weapon:get(wId)
                patchBattleTable(liveBattle)
            end
        end)
    end
end

loadSavedModes()
for _, wId in ipairs(ALL_WEAPONS) do
    applyWeaponMode(wId, WEAPON_MODES[wId])
end

-- 5. Workbench Recipes & Unlocks (28 recipes: 7 ammo + 7 shell reloads + 14 weapons)
local RECIPE_ENTRIES = {
    -- Ammo & Reloads (14)
    {
        id = AMMO_545_7N40, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 12, sound = "craft", spendTime = 12, give = { { AMMO_545_7N40, 10, 0 } }, need = { { "lead", 10, true }, { "steel", 1, true }, { "gunpowder", 16, true }, { "capsule", 10, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_545_7N40, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_545_7N40, 1, 0 } }, need = { { SHELL_545_7N40, 1, true }, { "lead", 1, true }, { "gunpowder", 2, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_762_BP, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 14, sound = "craft", spendTime = 12, give = { { AMMO_762_BP, 8, 0 } }, need = { { "lead", 10, true }, { "steel", 1, true }, { "gunpowder", 18, true }, { "capsule", 8, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_762_BP, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 3, sound = "craft", spendTime = 4, give = { { AMMO_762_BP, 1, 0 } }, need = { { SHELL_762_BP, 1, true }, { "lead", 2, true }, { "gunpowder", 2, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_366_AP, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 10, sound = "craft", spendTime = 10, give = { { AMMO_366_AP, 10, 0 } }, need = { { "lead", 12, true }, { "metal_plate", 1, true }, { "gunpowder", 14, true }, { "capsule", 10, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_366_AP, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_366_AP, 1, 0 } }, need = { { SHELL_366_AP, 1, true }, { "lead", 2, true }, { "gunpowder", 2, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_9X19, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 8, sound = "craft", spendTime = 10, give = { { AMMO_9X19, 10, 0 } }, need = { { "lead", 10, true }, { "metal_plate", 1, true }, { "gunpowder", 10, true }, { "capsule", 10, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_9X19, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_9X19, 1, 0 } }, need = { { SHELL_9X19, 1, true }, { "lead", 1, true }, { "gunpowder", 1, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_12G, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 12, sound = "craft", spendTime = 12, give = { { AMMO_12G, 6, 0 } }, need = { { "lead", 14, true }, { "metal_plate", 1, true }, { "gunpowder", 14, true }, { "capsule", 6, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_12G, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 3, sound = "craft", spendTime = 4, give = { { AMMO_12G, 1, 0 } }, need = { { SHELL_12G, 1, true }, { "lead", 2, true }, { "gunpowder", 2, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_556, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 12, sound = "craft", spendTime = 12, give = { { AMMO_556, 8, 0 } }, need = { { "lead", 10, true }, { "steel", 1, true }, { "gunpowder", 16, true }, { "capsule", 8, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_556, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_556, 1, 0 } }, need = { { SHELL_556, 1, true }, { "lead", 1, true }, { "gunpowder", 2, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_762_51, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 14, sound = "craft", spendTime = 14, give = { { AMMO_762_51, 6, 0 } }, need = { { "lead", 12, true }, { "steel", 1, true }, { "gunpowder", 18, true }, { "capsule", 6, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_762_51, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 3, sound = "craft", spendTime = 5, give = { { AMMO_762_51, 1, 0 } }, need = { { SHELL_762_51, 1, true }, { "lead", 2, true }, { "gunpowder", 3, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    -- Weapons (14)
    {
        id = W_VPO215, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 550, sound = "carbuild", spendTime = 50, give = { { W_VPO215, 1, 0 } }, need = { { "steel", 3, true }, { "plank", 2, true }, { "screw", 4, true }, { "weapons_parts", 2, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_VPO209, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 620, sound = "carbuild", spendTime = 55, give = { { W_VPO209, 1, 0 } }, need = { { "steel", 3, true }, { "plank", 2, true }, { "coil", 2, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_SAIGA9, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 680, sound = "carbuild", spendTime = 55, give = { { W_SAIGA9, 1, 0 } }, need = { { "steel", 3, true }, { "aluminium", 2, true }, { "coil", 3, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_STM9, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 780, sound = "carbuild", spendTime = 60, give = { { W_STM9, 1, 0 } }, need = { { "steel", 3, true }, { "aluminium", 3, true }, { "coil", 3, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_ADAR, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 760, sound = "carbuild", spendTime = 60, give = { { W_ADAR, 1, 0 } }, need = { { "steel", 3, true }, { "aluminium", 2, true }, { "plank", 2, true }, { "coil", 3, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_MP155, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 820, sound = "carbuild", spendTime = 60, give = { { W_MP155, 1, 0 } }, need = { { "steel", 4, true }, { "plank", 2, true }, { "coil", 3, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_SAG545, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 980, sound = "carbuild", spendTime = 70, give = { { W_SAG545, 1, 0 } }, need = { { "steel", 4, true }, { "aluminium", 3, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_RD704, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1020, sound = "carbuild", spendTime = 70, give = { { W_RD704, 1, 0 } }, need = { { "steel", 4, true }, { "aluminium", 3, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_NL545_DI, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1150, sound = "carbuild", spendTime = 75, give = { { W_NL545_DI, 1, 0 } }, need = { { "titan", 1, true }, { "steel", 4, true }, { "aluminium", 4, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 5, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_NL545_GP, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1220, sound = "carbuild", spendTime = 80, give = { { W_NL545_GP, 1, 0 } }, need = { { "titan", 2, true }, { "steel", 4, true }, { "aluminium", 4, true }, { "coil", 5, true }, { "screw", 6, true }, { "weapons_parts", 5, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_MK47, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1240, sound = "carbuild", spendTime = 80, give = { { W_MK47, 1, 0 } }, need = { { "titan", 2, true }, { "steel", 4, true }, { "aluminium", 4, true }, { "coil", 5, true }, { "screw", 6, true }, { "weapons_parts", 5, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_NL47, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1300, sound = "carbuild", spendTime = 85, give = { { W_NL47, 1, 0 } }, need = { { "titan", 2, true }, { "steel", 5, true }, { "aluminium", 4, true }, { "coil", 5, true }, { "screw", 7, true }, { "weapons_parts", 6, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_T5000M, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1480, sound = "carbuild", spendTime = 95, give = { { W_T5000M, 1, 0 } }, need = { { "titan", 3, true }, { "steel", 5, true }, { "aluminium", 4, true }, { "screw", 8, true }, { "weapons_parts", 6, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_DVL10, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1580, sound = "carbuild", spendTime = 100, give = { { W_DVL10, 1, 0 } }, need = { { "titan", 4, true }, { "steel", 5, true }, { "aluminium", 4, true }, { "coil", 4, true }, { "screw", 8, true }, { "weapons_parts", 7, true }, { "tools_tag", 1 } } },
    },
}

local WORKBENCH_UNLOCKS = {
    { id = AMMO_366_AP, benchLevel = 2 }, { id = RELOAD_366_AP, benchLevel = 2 },
    { id = AMMO_9X19, benchLevel = 2 }, { id = RELOAD_9X19, benchLevel = 2 },
    { id = W_VPO215, benchLevel = 2 }, { id = W_VPO209, benchLevel = 2 },
    { id = W_SAIGA9, benchLevel = 2 },
    { id = AMMO_545_7N40, benchLevel = 3 }, { id = RELOAD_545_7N40, benchLevel = 3 },
    { id = AMMO_12G, benchLevel = 3 }, { id = RELOAD_12G, benchLevel = 3 },
    { id = AMMO_556, benchLevel = 3 }, { id = RELOAD_556, benchLevel = 3 },
    { id = W_STM9, benchLevel = 3 }, { id = W_ADAR, benchLevel = 3 },
    { id = W_MP155, benchLevel = 3 }, { id = W_SAG545, benchLevel = 3 },
    { id = W_RD704, benchLevel = 3 },
    { id = AMMO_762_BP, benchLevel = 4 }, { id = RELOAD_762_BP, benchLevel = 4 },
    { id = AMMO_762_51, benchLevel = 4 }, { id = RELOAD_762_51, benchLevel = 4 },
    { id = W_NL545_DI, benchLevel = 4 }, { id = W_NL545_GP, benchLevel = 4 },
    { id = W_MK47, benchLevel = 4 }, { id = W_NL47, benchLevel = 4 },
    { id = W_T5000M, benchLevel = 5 }, { id = W_DVL10, benchLevel = 5 },
}

-- 6. Settlement Specialist Repair, Caps Shop & Settlement Traders
local REPAIR_ENTRIES = {
    { id = W_VPO215, itemWorth = 5600 }, { id = W_VPO209, itemWorth = 6200 },
    { id = W_SAIGA9, itemWorth = 6800 }, { id = W_STM9, itemWorth = 7600 },
    { id = W_ADAR, itemWorth = 7400 }, { id = W_MP155, itemWorth = 8200 },
    { id = W_SAG545, itemWorth = 9400 }, { id = W_RD704, itemWorth = 9600 },
    { id = W_NL545_DI, itemWorth = 10600 }, { id = W_NL545_GP, itemWorth = 11400 },
    { id = W_MK47, itemWorth = 11400 }, { id = W_NL47, itemWorth = 11800 },
    { id = W_T5000M, itemWorth = 13400 }, { id = W_DVL10, itemWorth = 14200 },
}

local SHOP_ENTRIES = {
    { id = W_VPO215, item = { W_VPO215, 1 }, textId = { W_VPO215, "description" }, needCaps = 480 },
    { id = W_VPO209, item = { W_VPO209, 1 }, textId = { W_VPO209, "description" }, needCaps = 540 },
    { id = W_SAIGA9, item = { W_SAIGA9, 1 }, textId = { W_SAIGA9, "description" }, needCaps = 590 },
    { id = W_STM9, item = { W_STM9, 1 }, textId = { W_STM9, "description" }, needCaps = 660 },
    { id = W_ADAR, item = { W_ADAR, 1 }, textId = { W_ADAR, "description" }, needCaps = 650 },
    { id = W_MP155, item = { W_MP155, 1 }, textId = { W_MP155, "description" }, needCaps = 720 },
    { id = W_SAG545, item = { W_SAG545, 1 }, textId = { W_SAG545, "description" }, needCaps = 820 },
    { id = W_RD704, item = { W_RD704, 1 }, textId = { W_RD704, "description" }, needCaps = 840 },
    { id = W_NL545_DI, item = { W_NL545_DI, 1 }, textId = { W_NL545_DI, "description" }, needCaps = 920 },
    { id = W_NL545_GP, item = { W_NL545_GP, 1 }, textId = { W_NL545_GP, "description" }, needCaps = 960 },
    { id = W_MK47, item = { W_MK47, 1 }, textId = { W_MK47, "description" }, needCaps = 960 },
    { id = W_NL47, item = { W_NL47, 1 }, textId = { W_NL47, "description" }, needCaps = 1000 },
    { id = W_T5000M, item = { W_T5000M, 1 }, textId = { W_T5000M, "description" }, needCaps = 1150 },
    { id = W_DVL10, item = { W_DVL10, 1 }, textId = { W_DVL10, "description" }, needCaps = 1220 },
    { id = AMMO_545_7N40, item = { AMMO_545_7N40, 35 }, textId = { AMMO_545_7N40, "description" }, needCaps = 40 },
    { id = AMMO_762_BP, item = { AMMO_762_BP, 30 }, textId = { AMMO_762_BP, "description" }, needCaps = 42 },
    { id = AMMO_366_AP, item = { AMMO_366_AP, 35 }, textId = { AMMO_366_AP, "description" }, needCaps = 34 },
    { id = AMMO_9X19, item = { AMMO_9X19, 40 }, textId = { AMMO_9X19, "description" }, needCaps = 30 },
    { id = AMMO_12G, item = { AMMO_12G, 25 }, textId = { AMMO_12G, "description" }, needCaps = 38 },
    { id = AMMO_556, item = { AMMO_556, 30 }, textId = { AMMO_556, "description" }, needCaps = 40 },
    { id = AMMO_762_51, item = { AMMO_762_51, 20 }, textId = { AMMO_762_51, "description" }, needCaps = 45 },
}

local SHOP_CARD_TEMPLATES = {}
for _, wId in ipairs(ALL_WEAPONS) do
    SHOP_CARD_TEMPLATES[wId] = { cardId = "ui_shop_medium_card" }
end
for _, aId in ipairs(ALL_AMMOS) do
    SHOP_CARD_TEMPLATES[aId] = { cardId = "ui_shop_small_card" }
end

local SHOP_WEIGHTS = {}
for idx, wId in ipairs(ALL_WEAPONS) do
    SHOP_WEIGHTS[wId] = 105 + idx
end
for idx, aId in ipairs(ALL_AMMOS) do
    SHOP_WEIGHTS[aId] = 30 + idx
end

local SHOP_BATTLE_IDS = {}
for _, wId in ipairs(ALL_WEAPONS) do SHOP_BATTLE_IDS[#SHOP_BATTLE_IDS + 1] = wId end
for _, aId in ipairs(ALL_AMMOS) do SHOP_BATTLE_IDS[#SHOP_BATTLE_IDS + 1] = aId end

local TRADER_BUY_ENTRIES = {
    { id = AMMO_545_7N40, quantity = 260, traderBuyMult = 3 },
    { id = AMMO_762_BP, quantity = 220, traderBuyMult = 3 },
    { id = AMMO_366_AP, quantity = 280, traderBuyMult = 3 },
    { id = AMMO_9X19, quantity = 300, traderBuyMult = 3 },
    { id = AMMO_12G, quantity = 180, traderBuyMult = 3 },
    { id = AMMO_556, quantity = 240, traderBuyMult = 3 },
    { id = AMMO_762_51, quantity = 150, traderBuyMult = 3 },
    { id = W_VPO215, quantity = 1, itemWorth = 3600, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_VPO209, quantity = 1, itemWorth = 4100, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_SAIGA9, quantity = 1, itemWorth = 4500, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_STM9, quantity = 1, itemWorth = 5100, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_ADAR, quantity = 1, itemWorth = 4900, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_MP155, quantity = 1, itemWorth = 5400, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_SAG545, quantity = 1, itemWorth = 6200, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_RD704, quantity = 1, itemWorth = 6400, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_NL545_DI, quantity = 1, itemWorth = 7200, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_NL545_GP, quantity = 1, itemWorth = 7600, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_MK47, quantity = 1, itemWorth = 7600, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_NL47, quantity = 1, itemWorth = 8000, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_T5000M, quantity = 1, itemWorth = 9200, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_DVL10, quantity = 1, itemWorth = 9800, reputationLevel = 1, traderBuyMult = 2 },
}

local TRADER_ALL_IDS = {}
for _, aId in ipairs(ALL_AMMOS) do TRADER_ALL_IDS[#TRADER_ALL_IDS + 1] = aId end
for _, wId in ipairs(ALL_WEAPONS) do TRADER_ALL_IDS[#TRADER_ALL_IDS + 1] = wId end

local TRADER_LIGHT_IDS = { AMMO_366_AP, AMMO_9X19, W_VPO215, W_VPO209, W_SAIGA9 }

-- 7. Localization (35 IDs: 7 ammos + 7 shells + 7 reloads + 14 weapons)
local ITEMS_LOC = {
    -- Ammos
    { id = AMMO_545_7N40, en_name = "5.45x39mm 7N40 AP", en_desc = "Modern Russian enhanced-accuracy armor-piercing 5.45x39mm cartridge with hardened steel penetrator. Feeds the CGNL NL545 (DI & GP) and SAG AK-545.", ru_name = "5,45x39 мм 7Н40 БП", ru_desc = "Современный российский бронебойный патрон 5,45x39 мм повышенной кучности для CGNL NL545 (DI и GP) и SAG AK-545." },
    { id = AMMO_762_BP, en_name = "7.62x39mm MAI AP", en_desc = "Experimental Russian tungsten-carbide armor-piercing 7.62x39mm cartridge. Punches effortlessly through heavy body armor in the CGNL NL47, CMMG Mk47 Mutant, and RD-704.", ru_name = "7,62x39 мм MAI AP", ru_desc = "Опытный бронебойный патрон 7,62x39 мм с вольфрамовым сердечником для CGNL NL47, CMMG Mk47 Mutant и RD-704." },
    { id = AMMO_366_AP, en_name = ".366 TKM AP-M", en_desc = "Custom Russian civilian Paradox-bore .366 TKM heavy armor-piercing cartridge. Feeds the Molot VPO-209 and VPO-215 Gornostay.", ru_name = ".366 ТКМ БП-М", ru_desc = "Тяжёлый кустарный бронебойный патрон калибра .366 ТКМ для карабинов ВПО-209 и ВПО-215 «Горностай»." },
    { id = AMMO_9X19, en_name = "9x19mm AP 6.3", en_desc = "Armor-piercing 9x19mm Parabellum cartridge with hardened penetrator tip. Feeds the STM-9 Gen.2 and Kalashnikov Saiga-9.", ru_name = "9x19 мм AP 6.3", ru_desc = "Бронебойный пистолетный патрон 9x19 мм со стальным сердечником для STM-9 Gen.2 и Сайги-9." },
    { id = AMMO_12G, en_name = "12G Rifled Slug", en_desc = "Tactical 12-gauge rifled slug in a matte-black high-brass hull. Doubles effective shotgun range to 4 and pierces armor in the Baikal MP-155.", ru_name = "12 калибр (пуля)", ru_desc = "Тактический пулевой патрон 12-го калибра в чёрной гильзе. Увеличивает дальность МР-155 «Байкал» до 4 клеток и пробивает броню." },
    { id = AMMO_556, en_name = "5.56x45mm M855A1", en_desc = "Enhanced performance 5.56x45mm (.223 Rem) armor-piercing cartridge. Feeds the St. Petersburg ADAR 2-15 civilian rifle.", ru_name = "5,56x45 мм M855A1", ru_desc = "Бронебойный патрон 5,56x45 мм (.223 Rem) со стальным сердечником для карабина ADAR 2-15." },
    { id = AMMO_762_51, en_name = "7.62x51mm M80A1", en_desc = "Full-power .308 Win / 7.62x51mm precision armor-piercing cartridge. Feeds the ORSIS T-5000M and Lobaev DVL-10 sniper rifles.", ru_name = "7,62x51 мм M80A1", ru_desc = "Высокоточный бронебойный винтовочный патрон .308 Win / 7,62x51 мм для ОРСИС Т-5000М и ДВЛ-10." },
    -- Shells
    { id = SHELL_545_7N40, en_name = "5.45x39mm Lacquered Shell", en_desc = "Spent Russian lacquered steel 5.45x39mm casing. Can be reloaded at a workbench.", ru_name = "Гильза 5,45x39 мм", ru_desc = "Стреляная лакированная гильза 5,45x39 мм для переснаряжения." },
    { id = SHELL_762_BP, en_name = "7.62x39mm Steel Shell", en_desc = "Spent dark-lacquered 7.62x39mm steel casing. Can be reloaded at a workbench.", ru_name = "Гильза 7,62x39 мм", ru_desc = "Стреляная гильза 7,62x39 мм для переснаряжения." },
    { id = SHELL_366_AP, en_name = ".366 TKM Brass Shell", en_desc = "Spent .366 TKM tapered hunting casing. Can be reloaded at a workbench.", ru_name = "Гильза .366 ТКМ", ru_desc = "Стреляная гильза калибра .366 ТКМ для переснаряжения." },
    { id = SHELL_9X19, en_name = "9x19mm Brass Shell", en_desc = "Spent 9x19mm brass casing. Can be reloaded at a workbench.", ru_name = "Гильза 9x19 мм", ru_desc = "Стреляная гильза 9x19 мм для переснаряжения." },
    { id = SHELL_12G, en_name = "12G Black Slug Hull", en_desc = "Spent tactical black 12-gauge high-brass slug hull. Can be reloaded at a workbench.", ru_name = "Гильза 12 калибра (пулевая)", ru_desc = "Стреляная чёрная пулевая гильза 12-го калибра для переснаряжения." },
    { id = SHELL_556, en_name = "5.56x45mm Brass Shell", en_desc = "Spent 5.56x45mm brass casing. Can be reloaded at a workbench.", ru_name = "Гильза 5,56x45 мм", ru_desc = "Стреляная гильза 5,56x45 мм для переснаряжения." },
    { id = SHELL_762_51, en_name = "7.62x51mm Brass Shell", en_desc = "Spent .308 / 7.62x51mm brass casing. Can be reloaded at a workbench.", ru_name = "Гильза 7,62x51 мм", ru_desc = "Стреляная гильза .308 / 7,62x51 мм для переснаряжения." },
    -- Reloads
    { id = RELOAD_545_7N40, en_name = "5.45x39mm 7N40 (Reload)", en_desc = "Reload a spent 5.45x39mm casing.", ru_name = "5,45x39 мм 7Н40 (переснаряжение)", ru_desc = "Переснаряжение гильзы 5,45x39 мм." },
    { id = RELOAD_762_BP, en_name = "7.62x39mm MAI AP (Reload)", en_desc = "Reload a spent 7.62x39mm casing.", ru_name = "7,62x39 мм MAI AP (переснаряжение)", ru_desc = "Переснаряжение гильзы 7,62x39 мм." },
    { id = RELOAD_366_AP, en_name = ".366 TKM AP-M (Reload)", en_desc = "Reload a spent .366 TKM casing.", ru_name = ".366 ТКМ БП-М (переснаряжение)", ru_desc = "Переснаряжение гильзы .366 ТКМ." },
    { id = RELOAD_9X19, en_name = "9x19mm AP 6.3 (Reload)", en_desc = "Reload a spent 9x19mm casing.", ru_name = "9x19 мм AP 6.3 (переснаряжение)", ru_desc = "Переснаряжение гильзы 9x19 мм." },
    { id = RELOAD_12G, en_name = "12G Rifled Slug (Reload)", en_desc = "Reload a spent 12-gauge slug hull.", ru_name = "12 калибр пуля (переснаряжение)", ru_desc = "Переснаряжение пулевой гильзы 12-го калибра." },
    { id = RELOAD_556, en_name = "5.56x45mm M855A1 (Reload)", en_desc = "Reload a spent 5.56x45mm casing.", ru_name = "5,56x45 мм M855A1 (переснаряжение)", ru_desc = "Переснаряжение гильзы 5,56x45 мм." },
    { id = RELOAD_762_51, en_name = "7.62x51mm M80A1 (Reload)", en_desc = "Reload a spent 7.62x51mm casing.", ru_name = "7,62x51 мм M80A1 (переснаряжение)", ru_desc = "Переснаряжение гильзы 7,62x51 мм." },
    -- Firearms (14)
    { id = W_NL545_DI, en_name = "CGNL NL545 (DI) [7N40 AP]", en_desc = "Custom Guns Next Level (St. Petersburg) matte-black CNC billet direct-impingement 5.45x39mm competition AR carbine with full-length M-LOK handguard and GL-Core stock. Dual-ammo capable: switch in inventory between 5.45 7N40 AP (range 6, 28% crit) and common Soviet 5.45 surplus.", ru_name = "CGNL NL545 (DI) [7Н40 БП]", ru_desc = "Чёрный фрезерованный газоотводный карабин DI от петербургской Custom Guns Next Level под 5,45x39 мм. Переключайтесь в инвентаре между бронебойными 7Н40 (дальность 6, крит 28%) и обычными автоматными патронами." },
    { id = W_NL545_GP, en_name = "CGNL NL545 (GP) [7N40 AP]", en_desc = "Custom Guns Next Level Coyote/FDE monolithic short-stroke gas-piston 5.45x39mm billet rifle with extreme wasteland durability (110) and overwatch counterattack. Dual-ammo capable: switch in inventory between 5.45 7N40 AP and Soviet 5.45 surplus.", ru_name = "CGNL NL545 (GP) [7Н40 БП]", ru_desc = "Койот-тан карабин CGNL NL545 с коротким ходом газового поршня (прочность 110) и ответным огнём. Переключайтесь в инвентаре между 7Н40 БП и обычными патронами АК." },
    { id = W_MK47, en_name = "CMMG Mk47 Mutant [MAI AP]", en_desc = "Full-length 16-inch all-black CMMG Mk47 Resolute AR-AK hybrid chambered in 7.62x39mm with minimalist RipStock, EML15 M-LOK free-float handguard, ZEROED SV muzzle brake, and curved waffle AK magazine. Ignores counterattacks; switch in inventory between 7.62 MAI AP (range 6) and Soviet surplus.", ru_name = "CMMG Mk47 Mutant [MAI БП]", ru_desc = "Полноразмерный чёрный карабин CMMG Mk47 Resolute (гибрид AR-15 и АК) калибра 7,62x39 мм с минималистичным прикладом RipStock, длинным цевьём EML15 M-LOK, ДТК SV и вафельным магазином. Игнорирует ответный огонь; переключение MAI БП / валовые патроны АК." },
    { id = W_NL47, en_name = "CGNL NL47 [MAI AP]", en_desc = "Custom Guns Next Level Coyote/FDE CNC billet 7.62x39mm rifle with Aimpoint + magnifier combo and classic orange Soviet bakelite AK magazine. Delivers lethal 3-round bursts out to range 6 with 32% crit and overwatch; switchable to Soviet surplus.", ru_name = "CGNL NL47 [MAI БП]", ru_desc = "Фрезерованный карабин CGNL NL47 в цвете FDE с коллиматором, магнифаером и рыжим бакелитовым магазином 7,62x39 мм. Очереди по 3 патрона на 6 клеток с критом 32%; переключение типа боеприпасов." },
    { id = W_SAG545, en_name = "SAG AK-545 [7N40 AP]", en_desc = "Sureshot Armament Group (Moscow) civilian AK-545 fitted with a monolithic free-floated MK3 CNC chassis and holographic optic. Fires accurate 3-round bursts out to range 6; switchable between 7N40 AP and Soviet 5.45 surplus.", ru_name = "SAG AK-545 [7Н40 БП]", ru_desc = "Московский карабин SAG AK-545 в вывешенном фрезерованном шасси Sureshot MK3. Точные очереди по 3 патрона до 6 клеток; переключение 7Н40 БП / обычные 5,45." },
    { id = W_RD704, en_name = "RD-704 Custom [MAI AP]", en_desc = "Compact 11.5-inch custom 7.62x39mm AK carbine with Venom combo gas block, SLR M-LOK rail, Micro T-1 optic, and Zhukov folding stock. Fires 4-round bursts that ignore counterattacks; switchable between 7.62 MAI AP and surplus.", ru_name = "RD-704 Custom [MAI БП]", ru_desc = "Укороченный кастомный карабин АК 7,62x39 мм с газблоком Venom, цевьём M-LOK и прикладом Zhukov. Очереди по 4 патрона без ответного огня; переключение MAI БП / валовые." },
    { id = W_ADAR, en_name = "ADAR 2-15 [M855A1]", en_desc = "St. Petersburg civilian semi-automatic 5.56x45mm AR-15 dressed in iconic Russian walnut SVD-style thumbhole furniture with a Pilad optic. Fires fast 2-round double-taps for only 1 AP out to range 6; switchable to surplus ammo.", ru_name = "ADAR 2-15 [M855A1]", ru_desc = "Петербургский гражданский самозарядный карабин 5,56x45 мм в ореховом ортопедическом обвесе с прицелом Пилад. Двойки за 1 ОД на 6 клеток; переключение боеприпасов." },
    { id = W_STM9, en_name = "STM-9 Gen.2 [9x19 AP]", en_desc = "Soyuz-TM (St. Petersburg) CNC billet 9x19mm IPSC competition pistol-caliber carbine taking 33-round Glock stick magazines with flared brass magwell. Fires 3-round bursts for 1 AP with 30% crit; switchable to 9mm surplus.", ru_name = "STM-9 Gen.2 [9x19 БП]", ru_desc = "Спортивный пистолет-карабин Союз-ТМ (СПб) калибра 9x19 мм под магазины Glock. Стремительные тройки за 1 ОД с критом 30% без ответного огня; переключение на патроны ТТ." },
    { id = W_SAIGA9, en_name = "Saiga-9 [9x19 AP]", en_desc = "Kalashnikov civilian semi-automatic 9x19mm carbine built on the PP-19-01 Vityaz with faux-suppressor barrel shroud, Zenitco rails, and triangle stock. Fires 1-AP 3-round bursts without counterattack; switchable to 9mm surplus.", ru_name = "Сайга-9 [9x19 БП]", ru_desc = "Гражданский карабин 9x19 мм на базе ПП-19-01 «Витязь» с фальшглушителем и рамочным прикладом. Очереди по 3 выстрела за 1 ОД; переключение 9x19 БП / патроны ТТ." },
    { id = W_VPO209, en_name = "Molot VPO-209 [.366 AP-M]", en_desc = "Vyatskiye Polyany civilian smoothbore-legal 'Paradox' AKM hunting carbine chambered in hard-hitting .366 TKM with birch furniture and PSO scope. Fires 1-AP 2-round taps with 38% bleeding; switchable to standard shotgun slugs.", ru_name = "Молот ВПО-209 [.366 БП-М]", ru_desc = "Охотничий карабин со сверловкой «Парадокс» на базе АКМ под мощный патрон .366 ТКМ. Двойки за 1 ОД с высоким шансом кровотечения; переключение на обычные ружейные патроны." },
    { id = W_VPO215, en_name = "VPO-215 Gornostay [.366 AP-M]", en_desc = "Lightweight Russian civilian .366 TKM bolt-action hunting rifle in a walnut Monte Carlo stock. Delivers economical 1-AP precision shots out to range 7 with a 42% critical hit chance; switchable to standard shotgun rounds.", ru_name = "ВПО-215 «Горностай» [.366 БП-М]", ru_desc = "Лёгкий болтовой охотничий карабин калибра .366 ТКМ в ореховой ложе. Точные выстрелы за 1 ОД на 7 клеток с критом 42%; переключение на ружейные патроны." },
    { id = W_MP155, en_name = "Baikal MP-155 [12G Slug]", en_desc = "Classic Izhevsk (Baikal) gas-operated 12-gauge semi-automatic hunting shotgun in walnut Monte Carlo furniture with a full-length magazine tube extension. Dual-ammo capable: switch in inventory between 3-slug armor-piercing volleys (range 4, 30% crit) and 3-shell Buckshot cone blasts.", ru_name = "МР-155 «Байкал» [Пуля 12к]", ru_desc = "Классическое ижевское газоотводное самозарядное охотничье ружьё 12-го калибра в ореховом обвесе с удлинителем магазина. Переключается в инвентаре между залпом из 3 бронебойных пуль (дальность 4, крит 30%) и конусом картечи." },
    { id = W_T5000M, en_name = "ORSIS T-5000M [M80A1 AP]", en_desc = "Moscow precision bolt-action sniper rifle in a matte-black CNC-machined folding aluminum chassis with enclosed NV-bridge forend and tactical scope. Strikes out to range 8 for 1 AP with a 50% critical hit chance and devastating armor penetration; switchable to 7.62x54R.", ru_name = "ОРСИС Т-5000М [M80A1 БП]", ru_desc = "Высокоточная московская снайперская винтовка в чёрном складном фрезерованном шасси Т-5000М с предобъективной насадкой-цевьём и оптикой. Бьёт на 8 клеток за 1 ОД с 50% шансом крита; переключение M80A1 / 7,62x54R." },
    { id = W_DVL10, en_name = "Lobaev DVL-10 M2 [M80A1 AP]", en_desc = "Tarusa boutique Lobaev Arms DVL-10 M2 'Urbana' bolt-action sniper rifle in Tarkov's iconic chartreuse yellow-green folding chassis with free-floated match barrel and muzzle brake. Strikes out to range 8 for 1 AP without counterattack and a 55% crit chance; switchable to 7.62x54R.", ru_name = "Лобаев ДВЛ-10 М2 [M80A1 БП]", ru_desc = "Высокоточная тактическая винтовка Lobaev Arms ДВЛ-10 М2 «Урбана» в фирменном жёлто-зелёном складном шасси с вывешенным стволом и ДТК. Бьёт на 8 клеток за 1 ОД без ответного огня с критом 55%; переключение на 7,62x54R." },
}

local STR_EN = {}
local STR_RU = {}
for _, item in ipairs(ITEMS_LOC) do
    STR_EN[#STR_EN + 1] = { item.id .. ".name", item.en_name }
    STR_EN[#STR_EN + 1] = { item.id .. ".description", item.en_desc }
    STR_RU[#STR_RU + 1] = { item.id .. ".name", item.ru_name }
    STR_RU[#STR_RU + 1] = { item.id .. ".description", item.ru_desc }
end

-- Module Hooks
ModAPI.onModule("lib.items.obj_list.ammo", function(list)
    local out, n = appendUniqueById(list, AMMO_ENTRIES)
    ModAPI.log(MOD_ID .. ": injected " .. n .. " ammo entry(s)")
    return out
end)

ModAPI.onModule("lib.items.obj_list.component", function(list)
    local out, n = appendUniqueById(list, COMPONENT_ENTRIES)
    ModAPI.log(MOD_ID .. ": injected " .. n .. " shell(s) into component")
    return out
end)

ModAPI.onModule("lib.items.obj_list.weapon", function(list)
    local out, n = appendUniqueById(list, WEAPON_ENTRIES)
    ModAPI.log(MOD_ID .. ": injected " .. n .. " weapon entry(s)")
    return out
end)

ModAPI.onModule("lib.battle.obj_list.weapon_human_list", function(list)
    local out, n = appendUniqueById(list, BATTLE_WEAPON_ENTRIES)
    ModAPI.log(MOD_ID .. ": injected " .. n .. " battle weapon entry(s)")
    return out
end)

ModAPI.onModule("lib.audio.obj_list.sound_list", function(list)
    local out, n = appendUniqueById(list, SOUND_ENTRIES)
    ModAPI.log(MOD_ID .. ": registered " .. n .. " weapon sound(s)")
    return out
end)

ModAPI.onModule("lib.recipe.obj_list.recipe_list", function(list)
    local out, n = appendUniqueById(list, RECIPE_ENTRIES)
    ModAPI.log(MOD_ID .. ": injected " .. n .. " recipe(s)")
    return out
end)

ModAPI.onModule("lib.camp.obj_list.camp_bench_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    for _, bench in ipairs(list) do
        if type(bench) == "table" and bench.id == "workbench" and type(bench.recipeList) == "table" then
            local _, n = appendUniqueById(bench.recipeList, WORKBENCH_UNLOCKS)
            ModAPI.log(MOD_ID .. ": unlocked " .. n .. " recipe(s) on workbench")
            break
        end
    end
    return list
end)

ModAPI.onModule("lib.base_npc.obj_list.product_repair_list", function(list)
    local out, n = appendUniqueById(list, REPAIR_ENTRIES)
    ModAPI.log(MOD_ID .. ": registered " .. n .. " repair entry(s)")
    return out
end)

ModAPI.onModule("lib.shop.obj_list.shop_list", function(list)
    local out, n = appendUniqueById(list, SHOP_ENTRIES)
    ModAPI.log(MOD_ID .. ": added " .. n .. " Caps Shop offer(s)")
    return out
end)

ModAPI.onModule("lib.config.shop_config", function(cfg)
    if type(cfg) ~= "table" then
        return cfg
    end
    if type(cfg.cardTemplatesForObject) == "table" then
        for id, tpl in pairs(SHOP_CARD_TEMPLATES) do
            if cfg.cardTemplatesForObject[id] == nil then
                cfg.cardTemplatesForObject[id] = { cardId = tpl.cardId }
            end
        end
    end
    if type(cfg.shopObjectWeight) == "table" then
        for id, weight in pairs(SHOP_WEIGHTS) do
            if cfg.shopObjectWeight[id] == nil then
                cfg.shopObjectWeight[id] = weight
            end
        end
    end
    if type(cfg.categoryTable) == "table" then
        for _, catName in ipairs({ "battle", "battle2" }) do
            local catTbl = cfg.categoryTable[catName]
            if type(catTbl) == "table" then
                local existing = {}
                local maxKey = 0
                for k, slot in pairs(catTbl) do
                    if type(k) == "number" and k > maxKey then
                        maxKey = k
                    end
                    if type(slot) == "table" then
                        for _, id in ipairs(slot) do
                            existing[id] = true
                        end
                    end
                end
                for _, id in ipairs(SHOP_BATTLE_IDS) do
                    if not existing[id] then
                        maxKey = maxKey + 1
                        catTbl[maxKey] = { id }
                        existing[id] = true
                    end
                end
            end
        end
    end
    return cfg
end)

ModAPI.onModule("lib.base_npc.obj_list.product_buy_list", function(list)
    local out, n = appendUniqueById(list, TRADER_BUY_ENTRIES)
    ModAPI.log(MOD_ID .. ": registered " .. n .. " trader buy entry(s)")
    return out
end)

ModAPI.onModule("lib.base_npc.obj_list.trader_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local updated = 0
    for _, trader in ipairs(list) do
        if type(trader) == "table" and type(trader.productList) == "table" then
            local hasAkAmmo = false
            local hasTtAmmo = false
            local hasId = {}
            for _, pid in ipairs(trader.productList) do
                hasId[pid] = true
                if pid == VAN_AK_AMMO then
                    hasAkAmmo = true
                elseif pid == VAN_TT_AMMO then
                    hasTtAmmo = true
                end
            end
            local addList = nil
            if hasAkAmmo then
                addList = TRADER_ALL_IDS
            elseif hasTtAmmo then
                addList = TRADER_LIGHT_IDS
            end
            if addList then
                local changed = false
                for _, addId in ipairs(addList) do
                    if not hasId[addId] then
                        trader.productList[#trader.productList + 1] = addId
                        hasId[addId] = true
                        changed = true
                    end
                end
                if changed then
                    updated = updated + 1
                end
            end
        end
    end
    ModAPI.log(MOD_ID .. ": stocked " .. updated .. " settlement trader(s)")
    return list
end)

ModAPI.onModule("lib.loot.obj_list.miniloc_loot_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local injected = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasTt, hasShot, hasAk, hasMosin = false, false, false, false
            local seen = {}
            for _, slot in ipairs(entry.itemList) do
                if type(slot) == "table" then
                    for _, drop in ipairs(slot) do
                        if type(drop) == "table" and drop.id then
                            seen[drop.id] = true
                            if drop.id == VAN_TT_AMMO then hasTt = true
                            elseif drop.id == VAN_SHOT_AMMO then hasShot = true
                            elseif drop.id == VAN_AK_AMMO then hasAk = true
                            elseif drop.id == VAN_MOSIN_AMMO then hasMosin = true
                            end
                        end
                    end
                end
            end
            local function addSlot(id, ch, qMin, qMax)
                if not seen[id] then
                    entry.itemList[#entry.itemList + 1] = { { id = id, chance = ch, quantity = { qMin, qMax } } }
                    seen[id] = true
                    injected = injected + 1
                end
            end
            if hasTt then
                addSlot(AMMO_9X19, 0.34, 5, 14)
            end
            if hasShot then
                addSlot(AMMO_366_AP, 0.32, 4, 12)
                addSlot(AMMO_12G, 0.28, 3, 8)
            end
            if hasAk then
                addSlot(AMMO_545_7N40, 0.32, 5, 14)
                addSlot(AMMO_762_BP, 0.28, 4, 12)
                addSlot(AMMO_556, 0.26, 4, 10)
            end
            if hasMosin then
                addSlot(AMMO_762_51, 0.25, 3, 8)
            end
        end
    end
    ModAPI.log(MOD_ID .. ": injected RU/Tarkov ammo drops into " .. injected .. " miniloc_loot_list slot(s)")
    return list
end)

ModAPI.onModule("lib.lootbox.obj_list.lootbox_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local injected = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasTt, hasShot, hasAk, hasMosin = false, false, false, false
            local seen = {}
            local usesMassSchema = false
            for _, drop in ipairs(entry.itemList) do
                if type(drop) == "table" then
                    if drop.mass ~= nil or type(drop.quantity) == "number" then
                        usesMassSchema = true
                    end
                    if drop.id then
                        seen[drop.id] = true
                        if drop.id == VAN_TT_AMMO then hasTt = true
                        elseif drop.id == VAN_SHOT_AMMO then hasShot = true
                        elseif drop.id == VAN_AK_AMMO then hasAk = true
                        elseif drop.id == VAN_MOSIN_AMMO then hasMosin = true
                        end
                    end
                end
            end
            local function addDrop(ammoId, qtyNum, chanceText, massVal, chanceVal, qtyRange)
                if seen[ammoId] then return end
                if usesMassSchema then
                    entry.itemList[#entry.itemList + 1] = { id = ammoId, quantity = qtyNum, chanceText = chanceText, mass = massVal }
                else
                    entry.itemList[#entry.itemList + 1] = { id = ammoId, chance = chanceVal, quantity = qtyRange }
                end
                seen[ammoId] = true
                injected = injected + 1
            end
            if hasTt then
                addDrop(AMMO_9X19, 20, 0.08, 70, 0.30, { 5, 14 })
            end
            if hasShot then
                addDrop(AMMO_366_AP, 16, 0.07, 65, 0.28, { 4, 12 })
                addDrop(AMMO_12G, 12, 0.06, 60, 0.25, { 3, 8 })
            end
            if hasAk then
                addDrop(AMMO_545_7N40, 18, 0.07, 68, 0.28, { 5, 14 })
                addDrop(AMMO_762_BP, 15, 0.07, 64, 0.25, { 4, 12 })
                addDrop(AMMO_556, 15, 0.06, 60, 0.24, { 4, 10 })
            end
            if hasMosin then
                addDrop(AMMO_762_51, 10, 0.05, 55, 0.20, { 3, 8 })
            end
        end
    end
    ModAPI.log(MOD_ID .. ": injected RU/Tarkov ammo drops into " .. injected .. " lootbox_list slot(s)")
    return list
end)

local function applyLocalizationPairs(tbl, pairsList)
    if type(tbl) ~= "table" then
        return tbl
    end
    local seen = {}
    for _, item in ipairs(tbl) do
        if type(item) == "table" and type(item[1]) == "string" then
            seen[item[1]] = true
        end
    end
    for _, pair in ipairs(pairsList) do
        if not seen[pair[1]] then
            tbl[#tbl + 1] = { pair[1], pair[2] }
            seen[pair[1]] = true
        end
    end
    return tbl
end

local LANG_MODULES = {
    "en", "en_v2",
    "br", "br_v2", "ch", "ch_v2", "ch_tr", "ch_tr_v2",
    "de", "de_v2", "es", "es_v2", "fr", "fr_v2",
    "id", "id_v2", "it", "it_v2", "ja", "ja_v2",
    "ko", "ko_v2",
}

for _, code in ipairs(LANG_MODULES) do
    ModAPI.onModule("lib.localization." .. code, function(tbl)
        return applyLocalizationPairs(tbl, STR_EN)
    end)
end

ModAPI.onModule("lib.localization.ru_v2", function(tbl)
    return applyLocalizationPairs(tbl, STR_RU)
end)

ModAPI.onGameBoot(function()
    if type(_G.strings) == "table" then
        local ru = isRussianActive()
        for _, item in ipairs(ITEMS_LOC) do
            local cur = _G.strings[item.id]
            local defName = ru and item.ru_name or item.en_name
            local defDesc = ru and item.ru_desc or item.en_desc
            if type(cur) == "table" then
                cur.name = cur.name or defName
                cur.description = cur.description or defDesc
            elseif cur == nil then
                _G.strings[item.id] = { name = defName, description = defDesc }
            end
        end
    end
    loadSavedModes()
    for _, wId in ipairs(ALL_WEAPONS) do
        applyWeaponMode(wId, WEAPON_MODES[wId])
    end
end)

ModAPI.log(MOD_ID .. ": initialized 14 Russian civilian & custom firearms across 7 calibers")
