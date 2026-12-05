-- NATO & US Firearms Arsenal v3.2.1 (22 Firearms & Launchers + 9 Tarkov-Referenced Calibers + Dual-Ammo Shotguns + .50 BMG Tactical Bipod)
-- Compatible with Day R Survival 1.920.1.2+ on Windows PC & Android (ModLoader v2/v3/v4)
-- Shares ammo_50_bmg_m21, shell_50_bmg_m21, and _G.__dayr50CalBipod seamlessly with ak50_m21 via idempotent appendUniqueById.
local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local unpack = table.unpack or unpack

local MOD_ID = "nato_us_arsenal"

-- Calibers (9)
local AMMO_9X19 = "ammo_9x19_nato"
local AMMO_45ACP = "ammo_45_acp"
local AMMO_357 = "ammo_357_magnum"
local AMMO_57X28 = "ammo_57x28_nato"
local AMMO_12G = "ammo_12g_nato"
local AMMO_556 = "ammo_556x45_nato"
local AMMO_762 = "ammo_762x51_nato"
local AMMO_50BMG = "ammo_50_bmg_m21"
local AMMO_40MM = "ammo_40x46_he"

-- Spent Shells / Hulls / Casings (9)
local SHELL_9X19 = "shell_9x19_nato"
local SHELL_45ACP = "shell_45_acp"
local SHELL_357 = "shell_357_magnum"
local SHELL_57X28 = "shell_57x28_nato"
local SHELL_12G = "shell_12g_nato"
local SHELL_556 = "shell_556x45_nato"
local SHELL_762 = "shell_762x51_nato"
local SHELL_50BMG = "shell_50_bmg_m21"
local SHELL_40MM = "shell_40x46_he"

-- Shell Reload Recipe IDs (9)
local RELOAD_9X19 = "ammo_9x19_nato_reload"
local RELOAD_45ACP = "ammo_45_acp_reload"
local RELOAD_357 = "ammo_357_magnum_reload"
local RELOAD_57X28 = "ammo_57x28_nato_reload"
local RELOAD_12G = "ammo_12g_nato_reload"
local RELOAD_556 = "ammo_556x45_nato_reload"
local RELOAD_762 = "ammo_762x51_nato_reload"
local RELOAD_50BMG = "ammo_50_bmg_m21_reload"
local RELOAD_40MM = "ammo_40x46_he_reload"

-- Firearms & Launchers (22)
local W_M9 = "m9_beretta"
local W_M1911 = "m1911a1_pistol"
local W_FN57 = "fn_five_seven"
local W_PYTHON = "colt_python"
local W_MP5 = "hk_mp5a3"
local W_UMP45 = "hk_ump45"
local W_VECTOR = "kriss_vector"
local W_P90 = "fn_p90"
local W_M590 = "mossberg_590a1"
local W_BENELLI = "benelli_m4"
local W_M4A1 = "m4a1_carbine"
local W_M16A4 = "m16a4_rifle"
local W_HK416 = "hk416d_rifle"
local W_AUG = "steyr_aug_a3"
local W_SCARH = "scar_h_rifle"
local W_MK14 = "mk14_ebr"
local W_M24 = "m24_sws"
local W_M249 = "m249_saw"
local W_M240B = "fn_m240b"
local W_M82A1 = "barrett_m82a1"
local W_M79 = "m79_thumper"
local W_M32 = "milkor_m32_mgl"

local ALL_WEAPONS = {
    W_M9, W_M1911, W_FN57, W_PYTHON,
    W_MP5, W_UMP45, W_VECTOR, W_P90,
    W_M590, W_BENELLI,
    W_M4A1, W_M16A4, W_HK416, W_AUG,
    W_SCARH, W_MK14, W_M24,
    W_M249, W_M240B, W_M82A1,
    W_M79, W_M32,
}

local ALL_AMMOS = {
    AMMO_9X19, AMMO_45ACP, AMMO_357, AMMO_57X28, AMMO_12G,
    AMMO_556, AMMO_762, AMMO_50BMG, AMMO_40MM,
}

local ALL_SHELLS = {
    SHELL_9X19, SHELL_45ACP, SHELL_357, SHELL_57X28, SHELL_12G,
    SHELL_556, SHELL_762, SHELL_50BMG, SHELL_40MM,
}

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
local SOUND_SHOTGUN_LOAD = "shotgun_12g_load"
ASSET_MAP["sound/android/weapon/" .. SOUND_SHOTGUN_LOAD .. ".ogg"] = "mods/" .. MOD_ID .. "/sounds/" .. SOUND_SHOTGUN_LOAD .. ".ogg"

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

-- 1. Ammunition (9 Calibers)
local AMMO_ENTRIES = {
    {
        id = AMMO_9X19, template = "ammo", imageFile = AMMO_9X19,
        rank = 3, weight = 12, costAfterDeath = 4, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_9X19, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 1 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_45ACP, template = "ammo", imageFile = AMMO_45ACP,
        rank = 3, weight = 21, costAfterDeath = 5, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_45ACP, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 2 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_357, template = "ammo", imageFile = AMMO_357,
        rank = 4, weight = 16, costAfterDeath = 5, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_357, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 2 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_57X28, template = "ammo", imageFile = AMMO_57X28,
        rank = 4, weight = 7, costAfterDeath = 5, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_57X28, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 1 }, { "capsule", 1 } } } },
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
        id = AMMO_762, template = "ammo", imageFile = AMMO_762,
        rank = 5, weight = 25, costAfterDeath = 7, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_762, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 3 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_50BMG, template = "ammo", imageFile = AMMO_50BMG,
        rank = 5, weight = 110, costAfterDeath = 10, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_50BMG, 1, true }, { "tools_tag", 1 } }, give = { { "gunpowder", 4 }, { "capsule", 1 } } } },
    },
    {
        id = AMMO_40MM, template = "ammo", imageFile = AMMO_40MM,
        rank = 5, weight = 230, costAfterDeath = 18, addTags = { "ammo_tag", "ammo_loot_tag" },
        events = { craft = { need = { { AMMO_40MM, 1, true }, { "tools_tag", 1 } }, give = { { "plastic_explosives", 1 }, { "aluminium", 1 } } } },
    },
}

-- 1b. Spent Casings & Hulls (9)
local COMPONENT_ENTRIES = {
    { id = SHELL_9X19, template = "shell", imageFile = SHELL_9X19, weight = 4 },
    { id = SHELL_45ACP, template = "shell", imageFile = SHELL_45ACP, weight = 6 },
    { id = SHELL_357, template = "shell", imageFile = SHELL_357, weight = 5 },
    { id = SHELL_57X28, template = "shell", imageFile = SHELL_57X28, weight = 3 },
    { id = SHELL_12G, template = "shell", imageFile = SHELL_12G, weight = 9 },
    { id = SHELL_556, template = "shell", imageFile = SHELL_556, weight = 6 },
    { id = SHELL_762, template = "shell", imageFile = SHELL_762, weight = 11 },
    { id = SHELL_50BMG, template = "shell", imageFile = SHELL_50BMG, weight = 55 },
    { id = SHELL_40MM, template = "shell", imageFile = SHELL_40MM, weight = 48 },
}

-- 2. Inventory Firearms & Launchers (22)
local WEAPON_ENTRIES = {
    {
        id = W_M9, template = "firearm_template", imageFile = W_M9,
        rank = 4, weight = 970, durabilityMax = 75, level = { "weapon", 68 },
        addTags = { "light_weapon", "not_package", "pistol_tag" }, ammo = { AMMO_9X19, 2 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_9X19, { 0, 2 } } } } },
    },
    {
        id = W_M1911, template = "firearm_template", imageFile = W_M1911,
        rank = 4, weight = 1100, durabilityMax = 80, level = { "weapon", 70 },
        addTags = { "light_weapon", "not_package", "pistol_tag" }, ammo = { AMMO_45ACP, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_45ACP, { 0, 1 } } } } },
    },
    {
        id = W_FN57, template = "firearm_template", imageFile = W_FN57,
        rank = 5, weight = 740, durabilityMax = 85, level = { "weapon", 82 },
        addTags = { "light_weapon", "not_package", "pistol_tag" }, ammo = { AMMO_57X28, 2 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_57X28, { 0, 2 } } } } },
    },
    {
        id = W_PYTHON, template = "firearm_template", imageFile = W_PYTHON,
        rank = 5, weight = 1230, durabilityMax = 95, level = { "weapon", 84 },
        addTags = { "light_weapon", "not_package", "pistol_tag" }, ammo = { AMMO_357, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_357, { 0, 1 } } } } },
    },
    {
        id = W_MP5, template = "firearm_template", imageFile = W_MP5,
        rank = 4, weight = 2850, durabilityMax = 80, level = { "weapon", 76 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_9X19, 4 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_9X19, { 0, 4 } } } } },
    },
    {
        id = W_UMP45, template = "firearm_template", imageFile = W_UMP45,
        rank = 4, weight = 2500, durabilityMax = 85, level = { "weapon", 80 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_45ACP, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_45ACP, { 0, 3 } } } } },
    },
    {
        id = W_VECTOR, template = "firearm_template", imageFile = W_VECTOR,
        rank = 5, weight = 2700, durabilityMax = 80, level = { "weapon", 88 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_45ACP, 5 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_45ACP, { 0, 5 } } } } },
    },
    {
        id = W_P90, template = "firearm_template", imageFile = W_P90,
        rank = 5, weight = 2600, durabilityMax = 90, level = { "weapon", 89 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_57X28, 5 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_57X28, { 0, 5 } } } } },
    },
    {
        id = W_M590, template = "firearm_template", imageFile = W_M590,
        rank = 4, weight = 3300, durabilityMax = 90, level = { "weapon", 78 },
        addTags = { "heavy_weapon", "not_package", "shotgun_tag" }, ammo = { AMMO_12G, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_12G, { 0, 1 } } } } },
    },
    {
        id = W_BENELLI, template = "firearm_template", imageFile = W_BENELLI,
        rank = 5, weight = 3820, durabilityMax = 80, level = { "weapon", 86 },
        addTags = { "heavy_weapon", "not_package", "shotgun_tag" }, ammo = { AMMO_12G, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_12G, { 0, 3 } } } } },
    },
    {
        id = W_M4A1, template = "firearm_template", imageFile = W_M4A1,
        rank = 5, weight = 3100, durabilityMax = 85, level = { "weapon", 86 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_556, 4 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_556, { 0, 4 } } } } },
    },
    {
        id = W_M16A4, template = "firearm_template", imageFile = W_M16A4,
        rank = 5, weight = 3550, durabilityMax = 90, level = { "weapon", 90 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_556, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_556, { 0, 3 } } } } },
    },
    {
        id = W_HK416, template = "firearm_template", imageFile = W_HK416,
        rank = 5, weight = 3500, durabilityMax = 100, level = { "weapon", 92 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_556, 4 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_556, { 0, 4 } } } } },
    },
    {
        id = W_AUG, template = "firearm_template", imageFile = W_AUG,
        rank = 5, weight = 3600, durabilityMax = 95, level = { "weapon", 91 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" }, ammo = { AMMO_556, 3 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_556, { 0, 3 } } } } },
    },
    {
        id = W_SCARH, template = "firearm_template", imageFile = W_SCARH,
        rank = 5, weight = 3800, durabilityMax = 90, level = { "weapon", 94 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_762, 2 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762, { 0, 2 } } } } },
    },
    {
        id = W_MK14, template = "firearm_template", imageFile = W_MK14,
        rank = 5, weight = 5100, durabilityMax = 90, level = { "weapon", 93 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_762, 2 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762, { 0, 2 } } } } },
    },
    {
        id = W_M24, template = "firearm_template", imageFile = W_M24,
        rank = 5, weight = 5400, durabilityMax = 95, level = { "weapon", 92 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_762, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762, { 0, 1 } } } } },
    },
    {
        id = W_M249, template = "firearm_template", imageFile = W_M249,
        rank = 5, weight = 7500, durabilityMax = 75, level = { "weapon", 95 },
        addTags = { "heavy_weapon", "not_package", "machine_gun_tag" }, ammo = { AMMO_556, 8 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_556, { 0, 8 } } } } },
    },
    {
        id = W_M240B, template = "firearm_template", imageFile = W_M240B,
        rank = 5, weight = 12500, durabilityMax = 80, level = { "weapon", 97 },
        addTags = { "heavy_weapon", "not_package", "machine_gun_tag" }, ammo = { AMMO_762, 6 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_762, { 0, 6 } } } } },
    },
    {
        id = W_M82A1, template = "firearm_template", imageFile = W_M82A1,
        rank = 5, weight = 14000, durabilityMax = 75, level = { "weapon", 98 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" }, ammo = { AMMO_50BMG, 1 },
        events = { usedInBattle = { depreciation = 2, give = { { SHELL_50BMG, { 0, 1 } } } } },
    },
    {
        id = W_M79, template = "launcher", imageFile = W_M79,
        rank = 5, weight = 2700, durabilityMax = 70, level = { "weapon", 88 },
        addTags = { "heavy_weapon", "not_package", "repairable_weapon", "durability", "slot_durability" },
        ammo = { AMMO_40MM, 1 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_40MM, { 0, 1 } } } } },
    },
    {
        id = W_M32, template = "launcher", imageFile = W_M32,
        rank = 5, weight = 5300, durabilityMax = 65, level = { "weapon", 96 },
        addTags = { "heavy_weapon", "not_package", "repairable_weapon", "durability", "slot_durability" },
        ammo = { AMMO_40MM, 2 },
        events = { usedInBattle = { depreciation = 1, give = { { SHELL_40MM, { 0, 2 } } } } },
    },
}

-- 3. Battle Weapons (22)
local BATTLE_WEAPON_ENTRIES = {
    {
        id = W_M9, ap = 1, damage = { 240, 310 },
        chanceCrit = 0.15, damageCrit = { 360, 465 }, range = 3, destroyDurability = 2,
        iconFile = W_M9 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "pistol_tag" },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 2, type = "pistol", soundId = W_M9 .. "_shot" } },
    },
    {
        id = W_M1911, ap = 1, damage = { 210, 275 },
        chanceCrit = 0.25, damageCrit = { 340, 440 }, range = 3, destroyDurability = 2,
        iconFile = W_M1911 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "pistol_tag" },
        effectList = { { id = "bleeding", chance = 0.25 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "pistol", soundId = W_M1911 .. "_shot" } },
    },
    {
        id = W_FN57, ap = 1, damage = { 255, 330 },
        isArmorPiercing = true, damageArmorMult = 0.35,
        chanceCrit = 0.20, damageCrit = { 390, 500 }, range = 3, destroyDurability = 2,
        iconFile = W_FN57 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "pistol_tag" },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 2, type = "pistol", soundId = W_FN57 .. "_shot" } },
    },
    {
        id = W_PYTHON, ap = 1, damage = { 295, 375 },
        chanceCrit = 0.40, damageCrit = { 520, 660 }, range = 4, destroyDurability = 2,
        iconFile = W_PYTHON .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "pistol_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "revolver", soundId = W_PYTHON .. "_shot" } },
    },
    {
        id = W_MP5, ap = 2, damage = { 420, 530 },
        isIgnoreCounterAttack = true, chanceCrit = 0.20, damageCrit = { 600, 760 }, range = 4, destroyDurability = 2,
        iconFile = W_MP5 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.20 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 4, type = "smg", soundId = W_MP5 .. "_shot" } },
    },
    {
        id = W_UMP45, ap = 2, damage = { 490, 620 },
        isIgnoreCounterAttack = true, chanceCrit = 0.20, damageCrit = { 700, 880 }, range = 4, destroyDurability = 2,
        iconFile = W_UMP45 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.30 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "smg", soundId = W_UMP45 .. "_shot" } },
    },
    {
        id = W_VECTOR, ap = 2, damage = { 640, 800 },
        isIgnoreCounterAttack = true, chanceCrit = 0.25, damageCrit = { 900, 1120 }, range = 3, destroyDurability = 2,
        iconFile = W_VECTOR .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 5, type = "smg", soundId = W_VECTOR .. "_shot" } },
    },
    {
        id = W_P90, ap = 2, damage = { 560, 710 },
        isArmorPiercing = true, damageArmorMult = 0.40, isIgnoreCounterAttack = true,
        chanceCrit = 0.25, damageCrit = { 800, 1010 }, range = 4, destroyDurability = 2,
        iconFile = W_P90 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.25 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 5, type = "smg", soundId = W_P90 .. "_shot" } },
    },
    {
        id = W_M590, ap = 1, damage = { 580, 730 },
        isArmorPiercing = true, damageArmorMult = 0.55,
        chanceCrit = 0.30, damageCrit = { 890, 1120 },
        isIgnoreCounterAttack = true,
        range = 4, destroyDurability = 2,
        iconFile = W_M590 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "shotgun_tag" },
        effectList = { { id = "bleeding", chance = 0.40 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "shotgun", soundId = W_M590 .. "_shot" } },
    },
    {
        id = W_BENELLI, ap = 2, damage = { 1140, 1420 },
        isArmorPiercing = true, damageArmorMult = 0.50,
        chanceCrit = 0.30, damageCrit = { 1680, 2100 },
        isIgnoreCounterAttack = true,
        range = 4, destroyDurability = 2,
        iconFile = W_BENELLI .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "shotgun_tag" },
        effectList = { { id = "bleeding", chance = 0.45 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "shotgun", soundId = W_BENELLI .. "_shot" } },
    },
    {
        id = W_M4A1, ap = 2, damage = { 590, 740 },
        isArmorPiercing = true, damageArmorMult = 0.35, chanceCrit = 0.15, damageCrit = { 820, 1020 },
        range = 5, destroyDurability = 2, iconFile = W_M4A1 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.25 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 4, type = "assaultRifle", soundId = W_M4A1 .. "_shot" } },
    },
    {
        id = W_M16A4, ap = 2, damage = { 620, 780 },
        isArmorPiercing = true, damageArmorMult = 0.40, chanceCrit = 0.25, damageCrit = { 880, 1100 },
        range = 6, destroyDurability = 2, iconFile = W_M16A4 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "assaultRifle", soundId = W_M16A4 .. "_shot" } },
    },
    {
        id = W_HK416, ap = 2, damage = { 650, 810 },
        isArmorPiercing = true, damageArmorMult = 0.45, chanceCrit = 0.25, damageCrit = { 920, 1150 },
        range = 5, destroyDurability = 2, iconFile = W_HK416 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.30 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 4, type = "assaultRifle", soundId = W_HK416 .. "_shot" } },
    },
    {
        id = W_AUG, ap = 2, damage = { 630, 790 },
        isArmorPiercing = true, damageArmorMult = 0.40, isCounterAttack = true,
        chanceCrit = 0.20, damageCrit = { 870, 1090 }, range = 6, destroyDurability = 2,
        iconFile = W_AUG .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 3, type = "assaultRifle", soundId = W_AUG .. "_shot" } },
    },
    {
        id = W_SCARH, ap = 1, damage = { 340, 430 },
        isArmorPiercing = true, damageArmorMult = 0.50, chanceCrit = 0.25, damageCrit = { 510, 650 },
        range = 7, destroyDurability = 3, iconFile = W_SCARH .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 2, type = "rifle", soundId = W_SCARH .. "_shot" } },
    },
    {
        id = W_MK14, ap = 2, damage = { 680, 850 },
        isArmorPiercing = true, damageArmorMult = 0.55, isCounterAttack = true,
        chanceCrit = 0.35, damageCrit = { 1020, 1280 }, range = 7, destroyDurability = 2,
        iconFile = W_MK14 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.35 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 2, type = "rifle", soundId = W_MK14 .. "_shot" } },
    },
    {
        id = W_M24, ap = 1, damage = { 380, 480 },
        isArmorPiercing = true, damageArmorMult = 0.65, chanceCrit = 0.45, damageCrit = { 680, 860 },
        range = 8, destroyDurability = 2, iconFile = W_M24 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.40 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = W_M24 .. "_shot" } },
    },
    {
        id = W_M249, ap = 3, damage = { 960, 1210 },
        isArmorPiercing = true, damageArmorMult = 0.35, range = 5, destroyDurability = 3,
        iconFile = W_M249 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "machine_gun_tag" },
        effectList = { { id = "bleeding", chance = 0.30 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 8, type = "machineGun", soundId = W_M249 .. "_shot" } },
    },
    {
        id = W_M240B, ap = 3, damage = { 1180, 1480 },
        isArmorPiercing = true, damageArmorMult = 0.50, range = 6, destroyDurability = 3,
        iconFile = W_M240B .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "machine_gun_tag" },
        effectList = { { id = "bleeding", chance = 0.40 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 6, type = "machineGun", soundId = W_M240B .. "_shot" } },
    },
    {
        id = W_M82A1, ap = 3, damage = { 460, 580 },
        isIgnoreWall = true, isArmorPiercing = true, damageArmorMult = 0.60,
        chanceCrit = 0.25, damageCrit = { 700, 880 }, range = 7, destroyDurability = 3,
        iconFile = W_M82A1 .. "_battle", traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.45 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = W_M82A1 .. "_shot" } },
    },
    {
        id = W_M79, ap = 2, damage = { 560, 700 },
        isArmorPiercing = true, damageArmorMult = 0.40,
        isHalfDamage = true, isTargetExplosion = true,
        destroyDurability = 3, destroyDurabilityAOE = 2, range = 4,
        iconFile = W_M79 .. "_battle",
        tagList = { "range_tag", "explosive_tag", "launcher_tag" },
        effectList = { { id = "stuned", chance = 1 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 1, type = "rocketLauncher", soundId = W_M79 .. "_shot" } },
    },
    {
        id = W_M32, ap = 3, damage = { 920, 1150 },
        isArmorPiercing = true, damageArmorMult = 0.50,
        isHalfDamage = true, isTargetExplosion = true,
        destroyDurability = 4, destroyDurabilityAOE = 3, range = 5,
        iconFile = W_M32 .. "_battle",
        tagList = { "range_tag", "explosive_tag", "launcher_tag" },
        effectList = { { id = "stuned", chance = 1 } },
        animTable = { onAttack = { id = "projectile_attack", shotNum = 2, type = "rocketLauncher", soundId = W_M32 .. "_shot" } },
    },
}

-- 4. Custom Firing, Shell-Load & Explosion Sounds (23)
local SOUND_ENTRIES = {
    {
        id = SOUND_SHOTGUN_LOAD,
        pathFile = "sound/android/weapon/" .. SOUND_SHOTGUN_LOAD .. ".ogg",
    },
}
for _, wId in ipairs(ALL_WEAPONS) do
    SOUND_ENTRIES[#SOUND_ENTRIES + 1] = {
        id = wId .. "_shot",
        pathFile = "sound/android/weapon/" .. wId .. "_shot.ogg",
    }
end

-- 4b. Dual-Ammo Shotgun Mode Switcher (12G Rifled Slug <-> Vanilla 12G Buckshot)
local VANILLA_BUCKSHOT = "shotgun_ammo"
local VANILLA_BUCKSHOT_SHELL = "shotgun_shell"

local SHOTGUN_MODES = {
    [W_M590] = "slug",
    [W_BENELLI] = "slug",
}

local SHOTGUN_PROFILES = {
    [W_M590] = {
        shots = 1,
        en_base = "Mossberg 590A1",
        ru_base = "Mossberg 590A1",
        slug = {
            ammoId = AMMO_12G,
            shellId = SHELL_12G,
            en_suffix = " [12G Slug]",
            ru_suffix = " [Пуля 12к]",
            en_btn = "Load Buckshot",
            ru_btn = "Зарядить картечь",
            battle = {
                ap = 1,
                attackChance = nil,
                damage = { 580, 730 },
                isArmorPiercing = true,
                damageArmorMult = 0.55,
                chanceCrit = 0.30,
                damageCrit = { 890, 1120 },
                isHalfDamage = false,
                isTargetShotgun = false,
                range = 4,
                traumaGroupId = "firearm",
                effectChance = 0.40,
                attackAnimId = "projectile_attack",
            },
        },
        buckshot = {
            ammoId = VANILLA_BUCKSHOT,
            shellId = VANILLA_BUCKSHOT_SHELL,
            en_suffix = " [Buckshot]",
            ru_suffix = " [Картечь]",
            en_btn = "Load 12G Slug",
            ru_btn = "Зарядить пулю 12к",
            battle = {
                ap = 1,
                attackChance = 0.1,
                damage = { 540, 680 },
                isArmorPiercing = false,
                damageArmorMult = nil,
                chanceCrit = nil,
                damageCrit = nil,
                isHalfDamage = true,
                isTargetShotgun = true,
                range = 2,
                traumaGroupId = nil,
                effectChance = 0.35,
                attackAnimId = "shotgun_attack",
            },
        },
    },
    [W_BENELLI] = {
        shots = 3,
        en_base = "Benelli M4 (M1014)",
        ru_base = "Benelli M4 (M1014)",
        slug = {
            ammoId = AMMO_12G,
            shellId = SHELL_12G,
            en_suffix = " [12G Slug]",
            ru_suffix = " [Пуля 12к]",
            en_btn = "Load Buckshot",
            ru_btn = "Зарядить картечь",
            battle = {
                ap = 2,
                attackChance = nil,
                damage = { 1140, 1420 },
                isArmorPiercing = true,
                damageArmorMult = 0.50,
                chanceCrit = 0.30,
                damageCrit = { 1680, 2100 },
                isHalfDamage = false,
                isTargetShotgun = false,
                range = 4,
                traumaGroupId = "firearm",
                effectChance = 0.45,
                attackAnimId = "projectile_attack",
            },
        },
        buckshot = {
            ammoId = VANILLA_BUCKSHOT,
            shellId = VANILLA_BUCKSHOT_SHELL,
            en_suffix = " [Buckshot]",
            ru_suffix = " [Картечь]",
            en_btn = "Load 12G Slug",
            ru_btn = "Зарядить пулю 12к",
            battle = {
                ap = 2,
                attackChance = 0.1,
                damage = { 1080, 1360 },
                isArmorPiercing = true,
                damageArmorMult = 0.30,
                chanceCrit = nil,
                damageCrit = nil,
                isHalfDamage = true,
                isTargetShotgun = true,
                range = 2,
                traumaGroupId = nil,
                effectChance = 0.40,
                attackAnimId = "shotgun_attack",
            },
        },
    },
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
        local ok, p = pcall(system.pathForFile, MOD_ID .. "_shotgun_modes.cfg", system.DocumentsDirectory)
        if ok and type(p) == "string" and p ~= "" then
            return p
        end
    end
    return nil
end

local function loadSavedShotgunModes()
    local path = getModesSavePath()
    if not path then return end
    local fh = io.open(path, "r")
    if not fh then return end
    for line in fh:lines() do
        local k, v = line:match("^%s*([%w_]+)%s*=%s*([%w_]+)%s*$")
        if k and SHOTGUN_PROFILES[k] and (v == "slug" or v == "buckshot") then
            SHOTGUN_MODES[k] = v
        end
    end
    fh:close()
end

local function saveShotgunModes()
    local path = getModesSavePath()
    if not path then return end
    local fh = io.open(path, "w")
    if not fh then return end
    for _, wId in ipairs({ W_M590, W_BENELLI }) do
        fh:write(wId .. "=" .. tostring(SHOTGUN_MODES[wId] or "slug") .. "\n")
    end
    fh:close()
end

local applyShotgunMode

local function makeToggleAction(wId)
    return function()
        local cur = SHOTGUN_MODES[wId] or "slug"
        local nextMode = (cur == "slug") and "buckshot" or "slug"
        applyShotgunMode(wId, nextMode)
        saveShotgunModes()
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

applyShotgunMode = function(wId, mode)
    local spec = SHOTGUN_PROFILES[wId]
    if not spec then return end
    if mode ~= "slug" and mode ~= "buckshot" then
        mode = "slug"
    end
    SHOTGUN_MODES[wId] = mode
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
            sound = SOUND_SHOTGUN_LOAD,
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
        b.isHalfDamage = bp.isHalfDamage
        b.isTargetShotgun = bp.isTargetShotgun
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

loadSavedShotgunModes()
applyShotgunMode(W_M590, SHOTGUN_MODES[W_M590])
applyShotgunMode(W_BENELLI, SHOTGUN_MODES[W_BENELLI])

-- 4c. Shared Idempotent .50 BMG Tactical Bipod System (_G.__dayr50CalBipod)
-- Shared seamlessly with ak50_m21:
--   * Offhand (bipod folded): -35% hit chance (+0.35 missChance), normal movement.
--   * Bipod deployed: normal hit chance (0 penalty), movement locked (speed = 0).
--   * Firing on bipod locks folding until the unit's next round to prevent exploit.
local function installShared50CalBipodSystem(api, weaponIds)
    local sys = _G.__dayr50CalBipod
    if type(sys) ~= "table" then
        sys = {
            version = 2,
            weapons = {},
            offhandMissPenalty = 0.35,
            hooksInstalled = false,
            keyListenerInstalled = false,
        }
        _G.__dayr50CalBipod = sys
    end
    for _, wId in ipairs(weaponIds) do
        sys.weapons[wId] = true
    end
    if sys.hooksInstalled and (tonumber(sys.version) or 0) >= 2 then
        return sys
    end
    sys.hooksInstalled = true
    sys.version = 2

    local function isRuLang()
        if type(_G.main) == "table" and type(_G.main.language) == "table" then
            local lang = _G.main.language.lang or _G.main.language.currentLang or _G.main.language.id
            if type(lang) == "string" and lang:lower():find("^ru") then
                return true
            end
        end
        return false
    end

    local function resolveBipodWeaponId(wpn)
        if type(wpn) ~= "table" then
            return nil
        end
        if type(wpn.itemId) == "string" and sys.weapons[wpn.itemId] then
            return wpn.itemId
        end
        if type(wpn.objId) == "string" and sys.weapons[wpn.objId] then
            return wpn.objId
        end
        if type(wpn.id) == "string" and sys.weapons[wpn.id] then
            return wpn.id
        end
        return nil
    end

    local function findUnitBipodWeapon(unit)
        if type(unit) ~= "table" then
            return nil, false
        end
        local currentWpn = type(unit.getWeapon) == "function" and unit:getWeapon() or unit.weaponCurrent
        if resolveBipodWeaponId(currentWpn) then
            return currentWpn, true
        end
        if type(unit.weaponList) == "table" then
            for i = 1, #unit.weaponList do
                local w = unit.weaponList[i]
                if resolveBipodWeaponId(w) then
                    return w, false
                end
            end
        end
        return nil, false
    end

    local function getActiveHeroUnit()
        local b = type(_G.main) == "table" and _G.main.battle or nil
        if type(b) ~= "table" then
            return nil
        end
        local ctrl = type(b.getControlUnitObj) == "function" and b:getControlUnitObj() or nil
        local cur = type(b.getCurrentUnitObj) == "function" and b:getCurrentUnitObj() or nil
        return ctrl or cur, cur
    end

    local function loadHudFont(fontPath, fallbackBold)
        if type(native) ~= "table" then
            return nil
        end
        if type(native.newFont) == "function" then
            local ok, f = pcall(native.newFont, fontPath)
            if ok and f then
                return f
            end
        end
        return fallbackBold and native.systemFontBold or native.systemFont
    end

    local function newVanillaSprite(parent, relPath, cx, cy, iw, ih)
        if type(display) ~= "table" or type(display.newImageRect) ~= "function" then
            return nil
        end
        local im = nil
        if type(system) == "table" and system.ResourceDirectory ~= nil then
            local ok, obj = pcall(display.newImageRect, parent, relPath, system.ResourceDirectory, iw, ih)
            if ok and obj then im = obj end
        end
        if not im then
            local ok2, obj2 = pcall(display.newImageRect, parent, relPath, iw, ih)
            if ok2 and obj2 then im = obj2 end
        end
        if im then
            im.x, im.y = cx, cy
        end
        return im
    end

    local refreshBipodHud
    local toggleBipodForActiveUnit

    local function buildBipodHud(uiObj)
        if type(display) ~= "table" or type(display.newGroup) ~= "function" then
            return nil
        end
        local okG, grp = pcall(display.newGroup)
        if not okG or not grp then
            return nil
        end
        pcall(function() uiObj:insert(grp) end)

        local sw = tonumber(_G.SW) or tonumber(display.contentWidth) or 1280
        local sh = tonumber(_G.SH) or tonumber(display.contentHeight) or 720
        local shk = tonumber(_G.SHK) or math.min(sw, sh)
        local safeBottom = 0
        if type(display.getSafeAreaInsets) == "function" then
            local okS, _, _, bInset = pcall(display.getSafeAreaInsets)
            if okS and type(bInset) == "number" and bInset > 0 then
                safeBottom = bInset
            end
        end

        -- Match vanilla Day R battle_ui bt_skip ("End Turn") button1 / button1_green (4:1 weathered brass-iron plate)
        local btnH = math.max(48, math.floor(shk * 0.084))
        local btnW = math.max(196, math.min(math.floor(btnH * 4.05), math.floor(sw * 0.32)))
        grp.x = 0
        grp.y = sh * 0.5 - btnH * 0.60 - safeBottom

        local shadowPlate = newVanillaSprite(grp, "image/battle/bg_chance.png", 0, 2, btnW + 14, btnH + 12)
        if shadowPlate then shadowPlate.alpha = 0.62 end
        local plateGrey  = newVanillaSprite(grp, "image/interface/buttons/button1_grey.png", 0, 0, btnW, btnH)
        local plateTan   = newVanillaSprite(grp, "image/interface/buttons/button1.png", 0, 0, btnW, btnH)
        local plateGreen = newVanillaSprite(grp, "image/interface/buttons/button1_green.png", 0, 0, btnW, btnH)
        local plateOver  = newVanillaSprite(grp, "image/interface/buttons/button1_green_over.png", 0, 0, btnW, btnH)
        local fallbackBg = nil
        if not (plateTan or plateGreen) then
            fallbackBg = display.newRect(grp, 0, 0, btnW, btnH)
            fallbackBg:setFillColor(0.72, 0.60, 0.42, 0.96)
        end
        if plateOver then plateOver.isVisible = false end

        -- Left nested vanilla brass-framed square badge (button2.png + icon_target.png / icon_lock2.png)
        local sqSz = math.floor(btnH * 0.80)
        local iconCx = -btnW * 0.5 + sqSz * 0.62
        local badgeSq = newVanillaSprite(grp, "image/interface/buttons/button2.png", iconCx, 0, sqSz, sqSz)
        local targetIcon = newVanillaSprite(grp, "image/interface/icon/icon_target.png", iconCx, 0, math.floor(sqSz * 0.62), math.floor(sqSz * 0.62))
        local lockIcon   = newVanillaSprite(grp, "image/interface/icon/icon_lock2.png", iconCx, 0, math.floor(sqSz * 0.56), math.floor(sqSz * 0.56))
        if lockIcon then lockIcon.isVisible = false end

        local titleFont = loadHudFont("russo_one.ttf", true)
        local subFont   = loadHudFont("freemono_bold.ttf", true)
        local textLeft  = iconCx + sqSz * 0.54
        local textRight = btnW * 0.5 - btnH * 0.22
        local textW     = math.max(80, textRight - textLeft)
        local textX     = (textLeft + textRight) * 0.5
        local titleSz   = math.max(11, math.floor(btnH * 0.275))
        local subSz     = math.max(9, math.floor(btnH * 0.195))

        local titleTxt = display.newText({
            parent = grp,
            text = "BIPOD: FOLDED",
            x = textX,
            y = -btnH * 0.14,
            width = textW,
            align = "center",
            font = titleFont,
            fontSize = titleSz,
        })
        titleTxt:setFillColor(0.15, 0.10, 0.04, 1)

        local subTxt = display.newText({
            parent = grp,
            text = "-35% AIM • BRACE [B]",
            x = textX,
            y = btnH * 0.17,
            width = textW,
            align = "center",
            font = subFont,
            fontSize = subSz,
        })
        subTxt:setFillColor(0.46, 0.12, 0.05, 0.98)

        local hitRect = display.newRect(grp, 0, 0, btnW + 8, btnH + 8)
        hitRect.isVisible = false
        hitRect.isHitTestable = true

        if type(hitRect.addEventListener) == "function" then
            hitRect:addEventListener("tap", function()
                toggleBipodForActiveUnit()
                return true
            end)
            hitRect:addEventListener("touch", function(ev)
                if type(ev) ~= "table" then return false end
                if ev.phase == "began" then
                    if plateOver then plateOver.isVisible = true; plateOver.alpha = 0.55 end
                    grp.xScale, grp.yScale = 0.97, 0.97
                    return true
                elseif ev.phase == "ended" or ev.phase == "cancelled" then
                    if plateOver then plateOver.isVisible = false end
                    grp.xScale, grp.yScale = 1.0, 1.0
                    return true
                elseif ev.phase == "moved" then
                    return true
                end
                return false
            end)
        end

        local hud = {
            version = 2,
            group = grp,
            plateGrey = plateGrey,
            plateTan = plateTan,
            plateGreen = plateGreen,
            plateOver = plateOver,
            fallbackBg = fallbackBg,
            badgeSq = badgeSq,
            targetIcon = targetIcon,
            lockIcon = lockIcon,
            titleTxt = titleTxt,
            subTxt = subTxt,
        }
        uiObj._bipod50Hud = hud
        return hud
    end

    refreshBipodHud = function(uiObj)
        local targetUi = uiObj
        if type(targetUi) ~= "table" and type(_G.main) == "table" and type(_G.main.interface) == "table" and type(_G.main.interface.obj) == "table" then
            targetUi = _G.main.interface.obj["battle_ui"]
        end
        if type(targetUi) ~= "table" or type(targetUi.insert) ~= "function" then
            return
        end

        local unit, curUnit = getActiveHeroUnit()
        local bipodWpn, isSelected = findUnitBipodWeapon(unit)
        local isPlayerUnit = type(unit) == "table" and (unit.isControlPlayer == true or unit.isHero == true)
        local shouldShow = isPlayerUnit and (bipodWpn ~= nil or (type(unit) == "table" and unit._bipod50Deployed == true))

        local hud = targetUi._bipod50Hud
        if type(hud) == "table" and (tonumber(hud.version) or 0) < 2 then
            pcall(function() if hud.group and hud.group.removeSelf then hud.group:removeSelf() end end)
            targetUi._bipod50Hud = nil
            hud = nil
        end

        if not shouldShow then
            if type(hud) == "table" and hud.group then
                hud.group.isVisible = false
            end
            return
        end

        if type(hud) ~= "table" or not hud.group or type(hud.group.insert) ~= "function" then
            hud = buildBipodHud(targetUi)
        end
        if type(hud) ~= "table" or not hud.group then
            return
        end

        hud.group.isVisible = true
        pcall(function() hud.group:toFront() end)

        local ru = isRuLang()
        local deployed = unit._bipod50Deployed == true
        local lockedTurn = deployed and (unit._bipod50FiredThisRound == true)
        local isHeroTurn = (curUnit == nil) or (curUnit == unit)

        if hud.plateGreen then hud.plateGreen.isVisible = (deployed and not lockedTurn) end
        if hud.plateTan   then hud.plateTan.isVisible   = (not deployed) end
        if hud.plateGrey  then hud.plateGrey.isVisible  = lockedTurn end
        if hud.targetIcon then hud.targetIcon.isVisible = not lockedTurn end
        if hud.lockIcon   then hud.lockIcon.isVisible   = lockedTurn end

        if deployed then
            if lockedTurn then
                if hud.badgeSq then hud.badgeSq:setFillColor(0.84, 0.82, 0.78, 1) end
                if hud.lockIcon then hud.lockIcon:setFillColor(0.16, 0.14, 0.12, 0.96) end
                if hud.fallbackBg then hud.fallbackBg:setFillColor(0.56, 0.56, 0.56, 0.96) end
                hud.titleTxt.text = ru and "СОШКИ: УПОР" or "BIPOD: LOCKED"
                hud.titleTxt:setFillColor(0.12, 0.12, 0.11, 1)
                hud.subTxt.text = ru and "100% ТОЧН. • СЛЕД. ХОД" or "100% AIM • NEXT TURN"
                hud.subTxt:setFillColor(0.22, 0.20, 0.17, 0.96)
            else
                if hud.badgeSq then hud.badgeSq:setFillColor(0.86, 0.94, 0.68, 1) end
                if hud.targetIcon then hud.targetIcon:setFillColor(0.12, 0.20, 0.05, 0.98) end
                if hud.fallbackBg then hud.fallbackBg:setFillColor(0.55, 0.60, 0.34, 0.96) end
                hud.titleTxt.text = ru and "СОШКИ: РАЗЛОЖЕНЫ" or "BIPOD: DEPLOYED"
                hud.titleTxt:setFillColor(0.09, 0.11, 0.04, 1)
                hud.subTxt.text = ru and "100% ТОЧН. • СТОП [B]" or "100% AIM • NO MOVE [B]"
                hud.subTxt:setFillColor(0.14, 0.19, 0.06, 0.96)
            end
            hud.group.alpha = isHeroTurn and 1.0 or 0.74
        else
            if hud.badgeSq then hud.badgeSq:setFillColor(1.0, 0.90, 0.72, 1) end
            if hud.targetIcon then hud.targetIcon:setFillColor(0.48, 0.14, 0.06, 0.98) end
            if hud.fallbackBg then hud.fallbackBg:setFillColor(0.76, 0.60, 0.42, 0.96) end
            hud.titleTxt.text = ru and "СОШКИ: СЛОЖЕНЫ" or "BIPOD: FOLDED"
            hud.titleTxt:setFillColor(0.15, 0.10, 0.04, 1)
            if isSelected then
                hud.subTxt.text = ru and "-35% ТОЧН. • В УПОР [B]" or "-35% AIM • BRACE [B]"
            else
                hud.subTxt.text = ru and "ВЗЯТЬ .50 • В УПОР [B]" or "EQUIP .50 • BRACE [B]"
            end
            hud.subTxt:setFillColor(0.46, 0.12, 0.05, 0.98)
            hud.group.alpha = (isHeroTurn and (isSelected and 1.0 or 0.88)) or 0.72
        end
    end

    toggleBipodForActiveUnit = function()
        local b = type(_G.main) == "table" and _G.main.battle or nil
        if type(b) ~= "table" then
            return false
        end
        local unit, curUnit = getActiveHeroUnit()
        if type(unit) ~= "table" or not (unit.isControlPlayer == true or unit.isHero == true) then
            return false
        end
        if curUnit ~= nil and curUnit ~= unit then
            return false
        end

        local bipodWpn, isSelected = findUnitBipodWeapon(unit)
        if not bipodWpn and not unit._bipod50Deployed then
            return false
        end

        if unit._bipod50Deployed and unit._bipod50FiredThisRound then
            pcall(function()
                if _G.main.sound and _G.main.sound.play then
                    _G.main.sound:play("click")
                end
            end)
            refreshBipodHud(nil)
            return false
        end

        local nextDeployed = not (unit._bipod50Deployed == true)
        unit._bipod50Deployed = nextDeployed

        pcall(function()
            if _G.main.sound and _G.main.sound.play then
                _G.main.sound:play("click")
            end
        end)

        if type(unit.updatePath) == "function" then
            pcall(unit.updatePath, unit)
        end

        if nextDeployed then
            if bipodWpn and (not isSelected or unit.isMove) and b.unit and type(b.unit.chooseWeapon) == "function" then
                pcall(b.unit.chooseWeapon, b.unit, unit, bipodWpn)
            end
            if b.graphic and type(b.graphic.removeMoveCell) == "function" then
                pcall(b.graphic.removeMoveCell, b.graphic)
            end
        else
            if unit.isMove and b.graphic and type(b.graphic.selectMoveCell) == "function" then
                pcall(b.graphic.selectMoveCell, b.graphic, { unit1 = unit })
            end
        end

        if b.graphic then
            pcall(function()
                local unitChoose = type(b.get) == "function" and b:get("unitChoose") or nil
                local cellChoose = type(b.get) == "function" and b:get("cellChoose") or nil
                if unit.isAttack and (unitChoose or cellChoose) then
                    if type(b.graphic.removeAction) == "function" then
                        b.graphic:removeAction()
                    end
                    if type(b.graphic.selectAttack) == "function" then
                        b.graphic:selectAttack({ unit1 = unit, unit2 = unitChoose, cell2 = cellChoose })
                    end
                end
                if type(b.graphic.updateMapTerrainAll) == "function" then
                    b.graphic:updateMapTerrainAll()
                end
            end)
        end

        if type(_G.main.interface) == "table" and type(_G.main.interface.update) == "function" then
            pcall(_G.main.interface.update, _G.main.interface, "battle_ui")
        else
            refreshBipodHud(nil)
        end
        return true
    end

    sys.refreshHud = refreshBipodHud
    sys.toggleBipod = toggleBipodForActiveUnit
    sys.resolveWeaponId = resolveBipodWeaponId

    api.onModule("lib.battle.method.unit_method", function(unitMethod)
        if type(unitMethod) ~= "table" or unitMethod.__bipod50Wrapped then
            return unitMethod
        end
        unitMethod.__bipod50Wrapped = true

        if type(unitMethod.getMissChance) == "function" then
            local origGetMissChance = unitMethod.getMissChance
            unitMethod.getMissChance = function(self, params)
                local miss = origGetMissChance(self, params) or 0
                local wpn = (type(params) == "table" and params.weapon1)
                    or (type(self) == "table" and type(self.getWeapon) == "function" and self:getWeapon())
                    or (type(self) == "table" and self.weaponCurrent)
                    or nil
                if resolveBipodWeaponId(wpn) then
                    if not (type(self) == "table" and self._bipod50Deployed == true) then
                        miss = miss + (sys.offhandMissPenalty or 0.35)
                        if miss > 0.95 then miss = 0.95 end
                        if miss < 0 then miss = 0 end
                    end
                end
                return miss
            end
        end

        if type(unitMethod.getSpeed) == "function" then
            local origGetSpeed = unitMethod.getSpeed
            unitMethod.getSpeed = function(self, ...)
                if type(self) == "table" and self._bipod50Deployed == true then
                    return 0
                end
                return origGetSpeed(self, ...)
            end
        end

        if type(unitMethod.checkAccessMove) == "function" then
            local origCheckAccessMove = unitMethod.checkAccessMove
            unitMethod.checkAccessMove = function(self, ...)
                if type(self) == "table" and self._bipod50Deployed == true then
                    return false
                end
                return origCheckAccessMove(self, ...)
            end
        end

        if type(unitMethod.getMoveWarning) == "function" then
            local origGetMoveWarning = unitMethod.getMoveWarning
            unitMethod.getMoveWarning = function(self, ...)
                if type(self) == "table" and self._bipod50Deployed == true then
                    return isRuLang()
                        and "Сошки разложены: сложите сошки для движения"
                        or "Bipod deployed: fold bipod to move"
                end
                return origGetMoveWarning(self, ...)
            end
        end

        return unitMethod
    end)

    api.onModule("lib.battle.unit.unit_action", function(unitActionMod)
        local bUnit = type(_G.main) == "table" and type(_G.main.battle) == "table" and _G.main.battle.unit or unitActionMod
        if type(bUnit) == "table" and not bUnit.__bipod50ActionWrapped then
            bUnit.__bipod50ActionWrapped = true

            if type(bUnit.beginRound) == "function" then
                local origBeginRound = bUnit.beginRound
                bUnit.beginRound = function(self, unit1, ...)
                    if type(unit1) == "table" then
                        if unit1.isFirstRound then
                            unit1._bipod50Deployed = false
                        end
                        unit1._bipod50FiredThisRound = false
                    end
                    local res = origBeginRound(self, unit1, ...)
                    refreshBipodHud(nil)
                    return res
                end
            end

            if type(bUnit.chooseMove) == "function" then
                local origChooseMove = bUnit.chooseMove
                bUnit.chooseMove = function(self, unit1, ...)
                    if type(unit1) == "table" and unit1._bipod50Deployed == true then
                        if _G.main and _G.main.battle and _G.main.battle.graphic and type(_G.main.battle.graphic.removeMoveCell) == "function" then
                            pcall(_G.main.battle.graphic.removeMoveCell, _G.main.battle.graphic)
                        end
                        refreshBipodHud(nil)
                        return
                    end
                    return origChooseMove(self, unit1, ...)
                end
            end
        end
        return unitActionMod
    end)

    api.onModule("lib.battle.unit.unit_attack", function(unitAttackMod)
        local bUnit = type(_G.main) == "table" and type(_G.main.battle) == "table" and _G.main.battle.unit or nil
        if type(bUnit) == "table" and not bUnit.__bipod50AttackWrapped and type(bUnit.attack) == "function" then
            bUnit.__bipod50AttackWrapped = true
            local origAttack = bUnit.attack
            bUnit.attack = function(self, params, ...)
                local unit1 = type(params) == "table" and params.unit1 or nil
                local wpn = (type(params) == "table" and params.weapon1)
                    or (type(unit1) == "table" and type(unit1.getWeapon) == "function" and unit1:getWeapon())
                    or nil
                local prevUse = type(unit1) == "table" and (tonumber(unit1.countUseWeapon) or 0) or 0
                local prevWpnRound = type(wpn) == "table" and (tonumber(wpn.countUseRound) or 0) or 0
                local prevAp = type(unit1) == "table" and tonumber(unit1.ap) or nil

                local r1, r2, r3, r4 = origAttack(self, params, ...)

                if type(unit1) == "table" and unit1._bipod50Deployed == true and resolveBipodWeaponId(wpn) then
                    local isPassive = type(params) == "table" and (params.isCounterAttack or params.isFreeAttack)
                    if not isPassive then
                        local curUse = tonumber(unit1.countUseWeapon) or 0
                        local curWpnRound = type(wpn) == "table" and (tonumber(wpn.countUseRound) or 0) or 0
                        local curAp = tonumber(unit1.ap)
                        if curUse > prevUse or curWpnRound > prevWpnRound or (prevAp and curAp and curAp < prevAp) then
                            unit1._bipod50FiredThisRound = true
                            refreshBipodHud(nil)
                        end
                    end
                end
                return r1, r2, r3, r4
            end
        end
        return unitAttackMod
    end)

    api.onModule("lib.interface.battle.ui_battle", function(uiBattleMod)
        local iface = type(_G.main) == "table" and _G.main.interface or nil
        local def = type(iface) == "table" and type(iface.table) == "table" and iface.table["battle_ui"] or nil
        if type(def) == "table" and not def.__bipod50UiWrapped then
            def.__bipod50UiWrapped = true

            local origCreate = def.create
            def.create = function(uiObj, ...)
                local res
                if type(origCreate) == "function" then
                    res = origCreate(uiObj, ...)
                end
                pcall(sys.refreshHud or refreshBipodHud, uiObj)
                return res
            end

            local origUpdate = def.update
            def.update = function(uiObj, ...)
                local res
                if type(origUpdate) == "function" then
                    res = origUpdate(uiObj, ...)
                end
                pcall(sys.refreshHud or refreshBipodHud, uiObj)
                return res
            end

            local origClose = def.close
            def.close = function(uiObj, ...)
                if type(uiObj) == "table" and type(uiObj._bipod50Hud) == "table" then
                    pcall(function()
                        if uiObj._bipod50Hud.group and uiObj._bipod50Hud.group.removeSelf then
                            uiObj._bipod50Hud.group:removeSelf()
                        end
                    end)
                    uiObj._bipod50Hud = nil
                end
                if type(origClose) == "function" then
                    return origClose(uiObj, ...)
                end
            end
        end

        if not sys.keyListenerInstalled and type(Runtime) == "table" and type(Runtime.addEventListener) == "function" then
            sys.keyListenerInstalled = true
            pcall(function()
                Runtime:addEventListener("key", function(ev)
                    if type(ev) == "table" and ev.phase == "down" and ev.keyName == "b" then
                        local liveUi = _G.main and _G.main.interface and _G.main.interface.obj and _G.main.interface.obj["battle_ui"]
                        if type(liveUi) == "table" and liveUi.isOpen ~= false then
                            local fn = sys.toggleBipod or toggleBipodForActiveUnit
                            fn()
                        end
                    end
                    return false
                end)
            end)
        end

        return uiBattleMod
    end)

    return sys
end

installShared50CalBipodSystem(ModAPI, { W_M82A1 })

-- 5. Workbench Recipes & Unlocks (40 recipes: 9 ammo + 9 shell reloads + 22 weapons)
local RECIPE_ENTRIES = {
    -- Ammo & Reloads (18)
    {
        id = AMMO_9X19, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 8, sound = "craft", spendTime = 10, give = { { AMMO_9X19, 10, 0 } }, need = { { "lead", 10, true }, { "metal_plate", 1, true }, { "gunpowder", 10, true }, { "capsule", 10, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_9X19, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_9X19, 1, 0 } }, need = { { SHELL_9X19, 1, true }, { "lead", 1, true }, { "gunpowder", 1, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_45ACP, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 10, sound = "craft", spendTime = 10, give = { { AMMO_45ACP, 8, 0 } }, need = { { "lead", 12, true }, { "metal_plate", 1, true }, { "gunpowder", 12, true }, { "capsule", 8, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_45ACP, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_45ACP, 1, 0 } }, need = { { SHELL_45ACP, 1, true }, { "lead", 2, true }, { "gunpowder", 2, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_357, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 11, sound = "craft", spendTime = 10, give = { { AMMO_357, 8, 0 } }, need = { { "lead", 10, true }, { "metal_plate", 1, true }, { "gunpowder", 16, true }, { "capsule", 8, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_357, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_357, 1, 0 } }, need = { { SHELL_357, 1, true }, { "lead", 1, true }, { "gunpowder", 2, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_57X28, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 12, sound = "craft", spendTime = 12, give = { { AMMO_57X28, 12, 0 } }, need = { { "lead", 8, true }, { "steel", 1, true }, { "gunpowder", 14, true }, { "capsule", 12, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_57X28, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 2, sound = "craft", spendTime = 4, give = { { AMMO_57X28, 1, 0 } }, need = { { SHELL_57X28, 1, true }, { "lead", 1, true }, { "gunpowder", 1, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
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
        id = AMMO_762, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 14, sound = "craft", spendTime = 14, give = { { AMMO_762, 6, 0 } }, need = { { "lead", 12, true }, { "steel", 1, true }, { "gunpowder", 18, true }, { "capsule", 6, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_762, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 3, sound = "craft", spendTime = 5, give = { { AMMO_762, 1, 0 } }, need = { { SHELL_762, 1, true }, { "lead", 2, true }, { "gunpowder", 3, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_50BMG, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 16, sound = "craft", spendTime = 16, give = { { AMMO_50BMG, 6, 0 } }, need = { { "lead", 16, true }, { "steel", 2, true }, { "gunpowder", 24, true }, { "capsule", 6, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_50BMG, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 4, sound = "craft", spendTime = 6, give = { { AMMO_50BMG, 1, 0 } }, need = { { SHELL_50BMG, 1, true }, { "lead", 4, true }, { "gunpowder", 4, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    {
        id = AMMO_40MM, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 18, sound = "craft", spendTime = 16, give = { { AMMO_40MM, 4, 0 } }, need = { { "plastic_explosives", 2, true }, { "aluminium", 3, true }, { "gunpowder", 12, true }, { "capsule", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = RELOAD_40MM, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 5, sound = "craft", spendTime = 6, give = { { AMMO_40MM, 1, 0 } }, need = { { SHELL_40MM, 1, true }, { "plastic_explosives", 1, true }, { "gunpowder", 3, true }, { "capsule", 1, true }, { "tools_tag", 1 } } },
    },
    -- Weapons (22)
    {
        id = W_M9, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 450, sound = "carbuild", spendTime = 45, give = { { W_M9, 1, 0 } }, need = { { "steel", 2, true }, { "aluminium", 2, true }, { "screw", 4, true }, { "weapons_parts", 2, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M1911, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 480, sound = "carbuild", spendTime = 45, give = { { W_M1911, 1, 0 } }, need = { { "steel", 3, true }, { "plank", 1, true }, { "screw", 4, true }, { "weapons_parts", 2, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_FN57, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 600, sound = "carbuild", spendTime = 50, give = { { W_FN57, 1, 0 } }, need = { { "steel", 2, true }, { "aluminium", 2, true }, { "coil", 2, true }, { "screw", 4, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_PYTHON, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 680, sound = "carbuild", spendTime = 55, give = { { W_PYTHON, 1, 0 } }, need = { { "steel", 4, true }, { "plank", 1, true }, { "screw", 4, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_MP5, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 650, sound = "carbuild", spendTime = 55, give = { { W_MP5, 1, 0 } }, need = { { "steel", 3, true }, { "coil", 3, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_UMP45, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 700, sound = "carbuild", spendTime = 55, give = { { W_UMP45, 1, 0 } }, need = { { "steel", 3, true }, { "coil", 3, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_VECTOR, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 920, sound = "carbuild", spendTime = 65, give = { { W_VECTOR, 1, 0 } }, need = { { "titan", 1, true }, { "steel", 3, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_P90, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 950, sound = "carbuild", spendTime = 65, give = { { W_P90, 1, 0 } }, need = { { "titan", 1, true }, { "steel", 3, true }, { "aluminium", 2, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M590, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 720, sound = "carbuild", spendTime = 55, give = { { W_M590, 1, 0 } }, need = { { "steel", 4, true }, { "coil", 2, true }, { "screw", 5, true }, { "weapons_parts", 3, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_BENELLI, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 900, sound = "carbuild", spendTime = 65, give = { { W_BENELLI, 1, 0 } }, need = { { "steel", 4, true }, { "aluminium", 3, true }, { "coil", 3, true }, { "screw", 5, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M4A1, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 950, sound = "carbuild", spendTime = 65, give = { { W_M4A1, 1, 0 } }, need = { { "steel", 3, true }, { "aluminium", 3, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M16A4, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1000, sound = "carbuild", spendTime = 70, give = { { W_M16A4, 1, 0 } }, need = { { "steel", 4, true }, { "aluminium", 3, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_HK416, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1150, sound = "carbuild", spendTime = 75, give = { { W_HK416, 1, 0 } }, need = { { "titan", 1, true }, { "steel", 4, true }, { "aluminium", 3, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 5, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_AUG, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1100, sound = "carbuild", spendTime = 72, give = { { W_AUG, 1, 0 } }, need = { { "titan", 1, true }, { "steel", 4, true }, { "aluminium", 2, true }, { "coil", 4, true }, { "screw", 6, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_SCARH, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1250, sound = "carbuild", spendTime = 80, give = { { W_SCARH, 1, 0 } }, need = { { "titan", 2, true }, { "steel", 4, true }, { "aluminium", 2, true }, { "screw", 6, true }, { "weapons_parts", 5, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_MK14, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1280, sound = "carbuild", spendTime = 82, give = { { W_MK14, 1, 0 } }, need = { { "titan", 2, true }, { "steel", 4, true }, { "aluminium", 3, true }, { "screw", 6, true }, { "weapons_parts", 5, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M24, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1200, sound = "carbuild", spendTime = 75, give = { { W_M24, 1, 0 } }, need = { { "titan", 2, true }, { "steel", 4, true }, { "screw", 6, true }, { "weapons_parts", 5, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M249, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1400, sound = "carbuild", spendTime = 90, give = { { W_M249, 1, 0 } }, need = { { "titan", 3, true }, { "steel", 5, true }, { "coil", 5, true }, { "screw", 8, true }, { "weapons_parts", 6, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M240B, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1600, sound = "carbuild", spendTime = 100, give = { { W_M240B, 1, 0 } }, need = { { "titan", 4, true }, { "steel", 6, true }, { "coil", 6, true }, { "screw", 8, true }, { "weapons_parts", 7, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M82A1, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1750, sound = "carbuild", spendTime = 110, give = { { W_M82A1, 1, 0 } }, need = { { "titan", 5, true }, { "steel", 7, true }, { "coil", 5, true }, { "screw", 10, true }, { "weapons_parts", 8, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M79, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1150, sound = "carbuild", spendTime = 70, give = { { W_M79, 1, 0 } }, need = { { "steel", 4, true }, { "aluminium", 3, true }, { "plank", 2, true }, { "screw", 5, true }, { "weapons_parts", 4, true }, { "tools_tag", 1 } } },
    },
    {
        id = W_M32, tagList = { "weapon", "workbench_tag" },
        craft = { exp = 1650, sound = "carbuild", spendTime = 105, give = { { W_M32, 1, 0 } }, need = { { "titan", 4, true }, { "steel", 5, true }, { "aluminium", 4, true }, { "coil", 6, true }, { "screw", 8, true }, { "weapons_parts", 7, true }, { "tools_tag", 1 } } },
    },
}

local WORKBENCH_UNLOCKS = {
    { id = AMMO_9X19, benchLevel = 2 }, { id = RELOAD_9X19, benchLevel = 2 },
    { id = AMMO_45ACP, benchLevel = 2 }, { id = RELOAD_45ACP, benchLevel = 2 },
    { id = W_M9, benchLevel = 2 }, { id = W_M1911, benchLevel = 2 },
    { id = W_MP5, benchLevel = 2 }, { id = W_UMP45, benchLevel = 2 },
    { id = AMMO_357, benchLevel = 3 }, { id = RELOAD_357, benchLevel = 3 },
    { id = AMMO_57X28, benchLevel = 3 }, { id = RELOAD_57X28, benchLevel = 3 },
    { id = AMMO_12G, benchLevel = 3 }, { id = RELOAD_12G, benchLevel = 3 },
    { id = AMMO_556, benchLevel = 3 }, { id = RELOAD_556, benchLevel = 3 },
    { id = W_FN57, benchLevel = 3 }, { id = W_PYTHON, benchLevel = 3 },
    { id = W_VECTOR, benchLevel = 3 }, { id = W_P90, benchLevel = 3 },
    { id = W_M590, benchLevel = 3 }, { id = W_BENELLI, benchLevel = 3 },
    { id = W_M4A1, benchLevel = 3 }, { id = W_M16A4, benchLevel = 3 },
    { id = W_HK416, benchLevel = 3 }, { id = W_AUG, benchLevel = 3 },
    { id = AMMO_762, benchLevel = 4 }, { id = RELOAD_762, benchLevel = 4 },
    { id = AMMO_40MM, benchLevel = 4 }, { id = RELOAD_40MM, benchLevel = 4 },
    { id = W_SCARH, benchLevel = 4 }, { id = W_MK14, benchLevel = 4 },
    { id = W_M24, benchLevel = 4 }, { id = W_M249, benchLevel = 4 },
    { id = W_M79, benchLevel = 4 },
    { id = AMMO_50BMG, benchLevel = 4 }, { id = RELOAD_50BMG, benchLevel = 4 },
    { id = W_M240B, benchLevel = 5 }, { id = W_M82A1, benchLevel = 5 },
    { id = W_M32, benchLevel = 5 },
}

-- 6. Settlement Specialist Repair, Caps Shop & Settlement Traders
local REPAIR_ENTRIES = {
    { id = W_M9, itemWorth = 5200 }, { id = W_M1911, itemWorth = 5400 },
    { id = W_FN57, itemWorth = 6200 }, { id = W_PYTHON, itemWorth = 6800 },
    { id = W_MP5, itemWorth = 6800 }, { id = W_UMP45, itemWorth = 7200 },
    { id = W_VECTOR, itemWorth = 8400 }, { id = W_P90, itemWorth = 8600 },
    { id = W_M590, itemWorth = 7400 }, { id = W_BENELLI, itemWorth = 8600 },
    { id = W_M4A1, itemWorth = 8800 }, { id = W_M16A4, itemWorth = 9400 },
    { id = W_HK416, itemWorth = 10200 }, { id = W_AUG, itemWorth = 9800 },
    { id = W_SCARH, itemWorth = 11200 }, { id = W_MK14, itemWorth = 11600 },
    { id = W_M24, itemWorth = 11000 }, { id = W_M249, itemWorth = 12500 },
    { id = W_M240B, itemWorth = 14200 }, { id = W_M82A1, itemWorth = 16000 },
    { id = W_M79, itemWorth = 10500 }, { id = W_M32, itemWorth = 15500 },
}

local SHOP_ENTRIES = {
    { id = W_M9, item = { W_M9, 1 }, textId = { W_M9, "description" }, needCaps = 450 },
    { id = W_M1911, item = { W_M1911, 1 }, textId = { W_M1911, "description" }, needCaps = 480 },
    { id = W_FN57, item = { W_FN57, 1 }, textId = { W_FN57, "description" }, needCaps = 550 },
    { id = W_PYTHON, item = { W_PYTHON, 1 }, textId = { W_PYTHON, "description" }, needCaps = 580 },
    { id = W_MP5, item = { W_MP5, 1 }, textId = { W_MP5, "description" }, needCaps = 600 },
    { id = W_UMP45, item = { W_UMP45, 1 }, textId = { W_UMP45, "description" }, needCaps = 640 },
    { id = W_VECTOR, item = { W_VECTOR, 1 }, textId = { W_VECTOR, "description" }, needCaps = 760 },
    { id = W_P90, item = { W_P90, 1 }, textId = { W_P90, "description" }, needCaps = 780 },
    { id = W_M590, item = { W_M590, 1 }, textId = { W_M590, "description" }, needCaps = 660 },
    { id = W_BENELLI, item = { W_BENELLI, 1 }, textId = { W_BENELLI, "description" }, needCaps = 780 },
    { id = W_M4A1, item = { W_M4A1, 1 }, textId = { W_M4A1, "description" }, needCaps = 750 },
    { id = W_M16A4, item = { W_M16A4, 1 }, textId = { W_M16A4, "description" }, needCaps = 800 },
    { id = W_HK416, item = { W_HK416, 1 }, textId = { W_HK416, "description" }, needCaps = 880 },
    { id = W_AUG, item = { W_AUG, 1 }, textId = { W_AUG, "description" }, needCaps = 850 },
    { id = W_SCARH, item = { W_SCARH, 1 }, textId = { W_SCARH, "description" }, needCaps = 950 },
    { id = W_MK14, item = { W_MK14, 1 }, textId = { W_MK14, "description" }, needCaps = 980 },
    { id = W_M24, item = { W_M24, 1 }, textId = { W_M24, "description" }, needCaps = 920 },
    { id = W_M249, item = { W_M249, 1 }, textId = { W_M249, "description" }, needCaps = 1100 },
    { id = W_M240B, item = { W_M240B, 1 }, textId = { W_M240B, "description" }, needCaps = 1250 },
    { id = W_M82A1, item = { W_M82A1, 1 }, textId = { W_M82A1, "description" }, needCaps = 1400 },
    { id = W_M79, item = { W_M79, 1 }, textId = { W_M79, "description" }, needCaps = 900 },
    { id = W_M32, item = { W_M32, 1 }, textId = { W_M32, "description" }, needCaps = 1350 },
    { id = AMMO_9X19, item = { AMMO_9X19, 40 }, textId = { AMMO_9X19, "description" }, needCaps = 30 },
    { id = AMMO_45ACP, item = { AMMO_45ACP, 35 }, textId = { AMMO_45ACP, "description" }, needCaps = 32 },
    { id = AMMO_357, item = { AMMO_357, 30 }, textId = { AMMO_357, "description" }, needCaps = 35 },
    { id = AMMO_57X28, item = { AMMO_57X28, 45 }, textId = { AMMO_57X28, "description" }, needCaps = 38 },
    { id = AMMO_12G, item = { AMMO_12G, 25 }, textId = { AMMO_12G, "description" }, needCaps = 38 },
    { id = AMMO_556, item = { AMMO_556, 30 }, textId = { AMMO_556, "description" }, needCaps = 40 },
    { id = AMMO_762, item = { AMMO_762, 20 }, textId = { AMMO_762, "description" }, needCaps = 45 },
    { id = AMMO_50BMG, item = { AMMO_50BMG, 10 }, textId = { AMMO_50BMG, "description" }, needCaps = 55 },
    { id = AMMO_40MM, item = { AMMO_40MM, 6 }, textId = { AMMO_40MM, "description" }, needCaps = 60 },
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
    SHOP_WEIGHTS[wId] = 75 + idx
end
for idx, aId in ipairs(ALL_AMMOS) do
    SHOP_WEIGHTS[aId] = 18 + idx
end

local SHOP_BATTLE_IDS = {}
for _, wId in ipairs(ALL_WEAPONS) do SHOP_BATTLE_IDS[#SHOP_BATTLE_IDS + 1] = wId end
for _, aId in ipairs(ALL_AMMOS) do SHOP_BATTLE_IDS[#SHOP_BATTLE_IDS + 1] = aId end

local TRADER_BUY_ENTRIES = {
    { id = AMMO_9X19, quantity = 300, traderBuyMult = 3 },
    { id = AMMO_45ACP, quantity = 240, traderBuyMult = 3 },
    { id = AMMO_357, quantity = 160, traderBuyMult = 3 },
    { id = AMMO_57X28, quantity = 260, traderBuyMult = 3 },
    { id = AMMO_12G, quantity = 180, traderBuyMult = 3 },
    { id = AMMO_556, quantity = 240, traderBuyMult = 3 },
    { id = AMMO_762, quantity = 150, traderBuyMult = 3 },
    { id = AMMO_50BMG, quantity = 60, traderBuyMult = 3 },
    { id = AMMO_40MM, quantity = 30, traderBuyMult = 3 },
    { id = W_M9, quantity = 1, itemWorth = 3400, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M1911, quantity = 1, itemWorth = 3600, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_FN57, quantity = 1, itemWorth = 4200, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_PYTHON, quantity = 1, itemWorth = 4600, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_MP5, quantity = 1, itemWorth = 4500, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_UMP45, quantity = 1, itemWorth = 4800, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_VECTOR, quantity = 1, itemWorth = 5600, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_P90, quantity = 1, itemWorth = 5800, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M590, quantity = 1, itemWorth = 4900, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_BENELLI, quantity = 1, itemWorth = 5600, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M4A1, quantity = 1, itemWorth = 5800, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M16A4, quantity = 1, itemWorth = 6200, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_HK416, quantity = 1, itemWorth = 6800, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_AUG, quantity = 1, itemWorth = 6500, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_SCARH, quantity = 1, itemWorth = 7400, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_MK14, quantity = 1, itemWorth = 7800, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M24, quantity = 1, itemWorth = 7200, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M249, quantity = 1, itemWorth = 8200, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M240B, quantity = 1, itemWorth = 9500, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M82A1, quantity = 1, itemWorth = 11500, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M79, quantity = 1, itemWorth = 7000, reputationLevel = 1, traderBuyMult = 2 },
    { id = W_M32, quantity = 1, itemWorth = 11000, reputationLevel = 1, traderBuyMult = 2 },
}

local TRADER_ALL_IDS = {}
for _, aId in ipairs(ALL_AMMOS) do TRADER_ALL_IDS[#TRADER_ALL_IDS + 1] = aId end
for _, wId in ipairs(ALL_WEAPONS) do TRADER_ALL_IDS[#TRADER_ALL_IDS + 1] = wId end

local TRADER_LIGHT_IDS = { AMMO_9X19, AMMO_45ACP, AMMO_357, W_M9, W_M1911, W_PYTHON }

-- 7. Localization (49 IDs: 9 ammos + 9 shells + 9 reloads + 22 weapons)
local ITEMS_LOC = {
    -- Ammos
    { id = AMMO_9X19, en_name = "9x19mm AP 6.3", en_desc = "Armor-piercing NATO 9x19mm cartridge with hardened steel penetrator tip. Feeds the Beretta M9 and H&K MP5A3.", ru_name = "9x19 мм AP 6.3", ru_desc = "Бронебойный патрон НАТО 9x19 мм со стальным сердечником для Beretta M9 и H&K MP5A3." },
    { id = AMMO_45ACP, en_name = ".45 ACP AP", en_desc = "Heavy US .45 ACP armor-piercing round with black-tip penetrator and strong stopping power. Feeds the Colt M1911A1, H&K UMP-45, and KRISS Vector.", ru_name = ".45 ACP AP", ru_desc = "Крупнокалиберный бронебойный патрон США .45 ACP для M1911A1, UMP-45 и KRISS Vector." },
    { id = AMMO_357, en_name = ".357 Magnum JHP", en_desc = "High-pressure rimmed .357 Magnum jacketed hollow-point revolver cartridge. Feeds the Colt Python.", ru_name = ".357 Magnum JHP", ru_desc = "Мощный экспансивный револьверный патрон .357 Magnum JHP для револьвера Colt Python." },
    { id = AMMO_57X28, en_name = "5.7x28mm SS190", en_desc = "High-velocity NATO 5.7x28mm armor-piercing bottleneck PDW cartridge. Feeds the FN Five-seveN and FN P90.", ru_name = "5,7x28 мм SS190", ru_desc = "Высокоскоростной бронебойный патрон НАТО 5,7x28 мм для пистолета FN Five-seveN и ПДВ FN P90." },
    { id = AMMO_12G, en_name = "12G Rifled Slug", en_desc = "Tactical 12-gauge Hornady rifled slug in a matte-black high-brass hull. Doubles effective shotgun range to 4 and punches through armor. Mossberg 590A1 and Benelli M4 can switch between this slug and standard buckshot.", ru_name = "12 калибр НАТО (пуля)", ru_desc = "Тактический пулевой патрон 12-го калибра в чёрной гильзе. Бьёт на 4 клетки и пробивает броню. Дробовики M590A1 и Benelli M4 могут переключаться между пулей и обычной картечью." },
    { id = AMMO_556, en_name = "5.56x45mm M855A1", en_desc = "US military enhanced performance 5.56x45mm NATO round with steel penetrator tip. Feeds the M4A1, M16A4, HK416D, AUG A3, and M249 SAW.", ru_name = "5,56x45 мм M855A1", ru_desc = "Армейский патрон НАТО 5,56x45 мм со стальным сердечником для M4A1, M16A4, HK416D, AUG A3 и M249 SAW." },
    { id = AMMO_762, en_name = "7.62x51mm M80A1", en_desc = "Full-power 7.62x51mm NATO cartridge with hardened penetrator core. Feeds the FN SCAR-H, Mk 14 EBR, M24 SWS, and FN M240B.", ru_name = "7,62x51 мм M80A1", ru_desc = "Винтовочный патрон НАТО 7,62x51 мм для FN SCAR-H, Mk 14 EBR, M24 SWS и пулемёта FN M240B." },
    { id = AMMO_50BMG, en_name = ".50 BMG M21", en_desc = "Heavy 12.7x99mm (.50 BMG) armor-piercing anti-materiel cartridge shared between the Barrett M82A1 and AK-50.", ru_name = ".50 BMG M21", ru_desc = "Крупнокалиберный бронебойный патрон 12,7x99 мм (.50 BMG), общий для винтовок Barrett M82A1 и AK-50." },
    { id = AMMO_40MM, en_name = "40x46mm M433 HEDP", en_desc = "US military 40x46mm High-Explosive Dual-Purpose grenade with olive aluminum casing and golden ogive nose. Feeds the M79 Thumper and Milkor M32 MGL.", ru_name = "40x46 мм M433 HEDP", ru_desc = "Осколочно-кумулятивный выстрел 40x46 мм НАТО для гранатомётов M79 и Milkor M32 MGL." },
    -- Shells
    { id = SHELL_9X19, en_name = "9x19mm Brass Shell", en_desc = "Spent 9x19mm NATO brass casing. Can be reloaded at a workbench.", ru_name = "Гильза 9x19 мм НАТО", ru_desc = "Стреляная гильза 9x19 мм НАТО для переснаряжения." },
    { id = SHELL_45ACP, en_name = ".45 ACP Brass Shell", en_desc = "Spent .45 ACP brass casing. Can be reloaded at a workbench.", ru_name = "Гильза .45 ACP", ru_desc = "Стреляная гильза .45 ACP для переснаряжения." },
    { id = SHELL_357, en_name = ".357 Magnum Brass Shell", en_desc = "Spent long rimmed .357 Magnum brass casing. Can be reloaded at a workbench.", ru_name = "Гильза .357 Magnum", ru_desc = "Стреляная револьверная гильза .357 Magnum для переснаряжения." },
    { id = SHELL_57X28, en_name = "5.7x28mm Brass Shell", en_desc = "Spent miniature bottleneck 5.7x28mm brass casing. Can be reloaded at a workbench.", ru_name = "Гильза 5,7x28 мм", ru_desc = "Стреляная бутылочная гильза 5,7x28 мм для переснаряжения." },
    { id = SHELL_12G, en_name = "12G Black Slug Hull", en_desc = "Spent tactical black 12-gauge high-brass slug hull. Can be reloaded at a workbench.", ru_name = "Гильза 12 калибра (пулевая)", ru_desc = "Стреляная чёрная пулевая гильза 12-го калибра для переснаряжения." },
    { id = SHELL_556, en_name = "5.56x45mm Brass Shell", en_desc = "Spent 5.56x45mm NATO brass casing. Can be reloaded at a workbench.", ru_name = "Гильза 5,56x45 мм НАТО", ru_desc = "Стреляная гильза 5,56x45 мм НАТО для переснаряжения." },
    { id = SHELL_762, en_name = "7.62x51mm Brass Shell", en_desc = "Spent 7.62x51mm NATO brass casing. Can be reloaded at a workbench.", ru_name = "Гильза 7,62x51 мм НАТО", ru_desc = "Стреляная гильза 7,62x51 мм НАТО для переснаряжения." },
    { id = SHELL_50BMG, en_name = ".50 BMG Shell", en_desc = "Spent .50 BMG brass casing. Can be reloaded at a workbench.", ru_name = "Гильза .50 BMG", ru_desc = "Стреляная гильза .50 BMG для переснаряжения." },
    { id = SHELL_40MM, en_name = "40x46mm Aluminum Casing", en_desc = "Spent olive-anodized 40mm grenade propulsion cup. Can be reloaded at a workbench with plastic explosives.", ru_name = "Гильза 40x46 мм", ru_desc = "Стреляная алюминиевая гильза 40x46 мм для переснаряжения пластитом." },
    -- Reloads
    { id = RELOAD_9X19, en_name = "9x19mm NATO (Reload)", en_desc = "Reload a spent 9x19mm brass casing.", ru_name = "9x19 мм НАТО (переснаряжение)", ru_desc = "Переснаряжение гильзы 9x19 мм." },
    { id = RELOAD_45ACP, en_name = ".45 ACP Ball (Reload)", en_desc = "Reload a spent .45 ACP brass casing.", ru_name = ".45 ACP (переснаряжение)", ru_desc = "Переснаряжение гильзы .45 ACP." },
    { id = RELOAD_357, en_name = ".357 Magnum (Reload)", en_desc = "Reload a spent .357 Magnum brass casing.", ru_name = ".357 Magnum (переснаряжение)", ru_desc = "Переснаряжение гильзы .357 Magnum." },
    { id = RELOAD_57X28, en_name = "5.7x28mm SS190 (Reload)", en_desc = "Reload a spent 5.7x28mm brass casing.", ru_name = "5,7x28 мм SS190 (переснаряжение)", ru_desc = "Переснаряжение гильзы 5,7x28 мм." },
    { id = RELOAD_12G, en_name = "12G Rifled Slug (Reload)", en_desc = "Reload a spent 12-gauge black slug hull.", ru_name = "12 калибр пуля (переснаряжение)", ru_desc = "Переснаряжение пулевой гильзы 12-го калибра." },
    { id = RELOAD_556, en_name = "5.56x45mm M855A1 (Reload)", en_desc = "Reload a spent 5.56x45mm brass casing.", ru_name = "5,56x45 мм M855A1 (переснаряжение)", ru_desc = "Переснаряжение гильзы 5,56x45 мм." },
    { id = RELOAD_762, en_name = "7.62x51mm M80A1 (Reload)", en_desc = "Reload a spent 7.62x51mm brass casing.", ru_name = "7,62x51 мм M80A1 (переснаряжение)", ru_desc = "Переснаряжение гильзы 7,62x51 мм." },
    { id = RELOAD_50BMG, en_name = ".50 BMG M21 (Reload)", en_desc = "Reload a spent .50 BMG brass casing.", ru_name = ".50 BMG M21 (переснаряжение)", ru_desc = "Переснаряжение гильзы .50 BMG." },
    { id = RELOAD_40MM, en_name = "40x46mm HEDP (Reload)", en_desc = "Reload a spent 40mm aluminum casing with plastic explosives.", ru_name = "40x46 мм HEDP (переснаряжение)", ru_desc = "Переснаряжение гильзы 40x46 мм пластитом." },
    -- Weapons
    { id = W_M9, en_name = "Beretta M9", en_desc = "Standard US military 9x19mm semi-automatic service pistol. Fires crisp 2-round double-taps for 1 AP with a 15% critical hit chance.", ru_name = "Beretta M9", ru_desc = "Армейский пистолет США 9x19 мм. Быстрые двойки за 1 ОД с 15% шансом крита." },
    { id = W_M1911, en_name = "Colt M1911A1", en_desc = "Legendary US .45 ACP single-action military sidearm. Delivers hard-hitting single shots for 1 AP with a 25% critical hit and bleeding chance.", ru_name = "Colt M1911A1", ru_desc = "Легендарный пистолет США .45 ACP. Мощный выстрел за 1 ОД с 25% шансом крита." },
    { id = W_FN57, en_name = "FN Five-seveN", en_desc = "Lightweight polymer 5.7x28mm tactical pistol. Fires high-velocity armor-piercing 2-round double-taps for 1 AP with 20% crit chance.", ru_name = "FN Five-seveN", ru_desc = "Тактический пистолет калибра 5,7x28 мм. Бронебойные двойки за 1 ОД с 20% шансом крита." },
    { id = W_PYTHON, en_name = "Colt Python", en_desc = "Iconic 6-inch ventilated-rib .357 Magnum revolver. Packs devastating 1-AP hand-cannon precision out to range 4 with a 40% critical hit chance.", ru_name = "Colt Python", ru_desc = "Знаменитый револьвер .357 Magnum с 6-дюймовым стволом. Огромный шанс крита 40% за 1 ОД." },
    { id = W_MP5, en_name = "H&K MP5A3", en_desc = "Roller-delayed blowback 9x19mm submachine gun. Fires controllable 4-round bursts that ignore counterattacks with 20% crit chance.", ru_name = "H&K MP5A3", ru_desc = "Пистолет-пулемёт НАТО 9x19 мм. Очереди по 4 патрона без ответного огня." },
    { id = W_UMP45, en_name = "H&K UMP-45", en_desc = "Heavy .45 ACP polymer submachine gun. Fires hard-hitting 3-round subsonic bursts that ignore counterattacks with a 30% bleeding chance.", ru_name = "H&K UMP-45", ru_desc = "Пистолет-пулемёт под патрон .45 ACP. Мощные очереди по 3 патрона." },
    { id = W_VECTOR, en_name = "KRISS Vector", en_desc = "Recoil-mitigated 1200 RPM .45 ACP submachine gun. Shreds close-quarters targets with blistering 5-round bursts, 25% crit, and 35% bleeding.", ru_name = "KRISS Vector", ru_desc = "Скорострельный пистолет-пулемёт .45 ACP со сбалансированной отдачей. Разрывает вблизи очередями по 5 патронов." },
    { id = W_P90, en_name = "FN P90", en_desc = "Compact bullpup 5.7x28mm personal defense weapon with 50-round top magazine. Fires 5-round armor-piercing bursts that ignore counterattacks.", ru_name = "FN P90", ru_desc = "Булл-пап ПДВ калибра 5,7x28 мм. Бронебойные очереди по 5 патронов без ответного огня." },
    { id = W_M590, en_name = "Mossberg 590A1 [12G Slug]", en_desc = "Rugged US military pump-action 12-gauge shotgun. Dual-ammo capable: use the inventory button to switch instantly between armor-piercing 12G Rifled Slugs (range 4, 30% crit) and standard 12G Buckshot (range 2 cone blast).", ru_name = "Mossberg 590A1 [Пуля 12к]", ru_desc = "Армейский помповый дробовик США 12-го калибра. Поддерживает 2 типа патронов: переключайтесь в инвентаре между бронебойной пулей 12к (дальность 4) и обычной картечью (конус)." },
    { id = W_BENELLI, en_name = "Benelli M4 (M1014) [12G Slug]", en_desc = "USMC gas-operated 12-gauge semi-automatic combat shotgun. Dual-ammo capable: switch instantly in inventory between 3-round armor-piercing 12G Rifled Slug volleys (range 4, 30% crit) and 3-shell Buckshot cone blasts.", ru_name = "Benelli M4 (M1014) [Пуля 12к]", ru_desc = "Полуавтоматический боевой дробовик 12-го калибра. Переключайтесь в инвентаре между залпом из 3 бронебойных пуль 12к (дальность 4) и конусом из 3 патронов картечи." },
    { id = W_M4A1, en_name = "Colt M4A1", en_desc = "US Army modular 5.56x45mm carbine. Fires armor-piercing 4-round bursts with bonus armor damage and a 25% bleeding chance.", ru_name = "Colt M4A1", ru_desc = "Модульный карабин армии США 5,56x45 мм. Бронебойные очереди по 4 патрона." },
    { id = W_M16A4, en_name = "Colt M16A4", en_desc = "Full-length 20-inch USMC 5.56x45mm service rifle. Delivers accurate armor-piercing 3-round bursts out to range 6 with a 25% crit chance.", ru_name = "Colt M16A4", ru_desc = "Полноразмерная винтовка КМП США 5,56x45 мм. Точные очереди по 3 патрона до 6 клеток." },
    { id = W_HK416, en_name = "H&K HK416D", en_desc = "Tier-1 special operations gas-piston 5.56x45mm rifle with superior durability. Fires 4-round armor-piercing bursts with 25% crit and 30% bleeding.", ru_name = "H&K HK416D", ru_desc = "Штурмовая винтовка спецназа 5,56x45 мм с повышенной прочностью. Очереди по 4 патрона." },
    { id = W_AUG, en_name = "Steyr AUG A3", en_desc = "NATO 5.56x45mm bullpup service rifle packing a 20-inch barrel in a compact frame. Capable of overwatch counterattacks out to range 6.", ru_name = "Steyr AUG A3", ru_desc = "Булл-пап винтовка НАТО 5,56x45 мм с ответным огнём на дистанции до 6 клеток." },
    { id = W_SCARH, en_name = "FN SCAR-H", en_desc = "Heavy 7.62x51mm NATO battle rifle. Fires armor-piercing 2-round bursts out to range 7 for only 1 AP, dealing heavy armor damage.", ru_name = "FN SCAR-H", ru_desc = "Тяжёлая боевая винтовка НАТО 7,62x51 мм. Бронебойные двойки до 7 клеток за 1 ОД." },
    { id = W_MK14, en_name = "Mk 14 EBR", en_desc = "US Navy SEAL 7.62x51mm Enhanced Battle Rifle in an aluminum Sage chassis. Fires deadly 2-round marksman bursts out to range 7 with overwatch and 35% crit.", ru_name = "Mk 14 EBR", ru_desc = "Марксманская винтовка ВМС США 7,62x51 мм в шасси EBR. Ответный огонь и 35% шанс крита." },
    { id = W_M24, en_name = "Remington M24 SWS", en_desc = "US Army bolt-action 7.62x51mm Sniper Weapon System. Delivers surgical 1-AP shots out to range 8 with a 45% crit chance and heavy armor penetration.", ru_name = "Remington M24 SWS", ru_desc = "Снайперская винтовка армии США 7,62x51 мм. Дальность 8 клеток за 1 ОД и 45% крита." },
    { id = W_M249, en_name = "FN M249 SAW", en_desc = "Belt-fed 5.56x45mm Squad Automatic Weapon. Unleashes armor-piercing 8-round suppressing bursts across medium range with 30% bleeding.", ru_name = "FN M249 SAW", ru_desc = "Ручной пулемёт 5,56x45 мм. Бронебойные очереди по 8 патронов." },
    { id = W_M240B, en_name = "FN M240B", en_desc = "Heavy belt-fed 7.62x51mm NATO general-purpose machine gun. Tears through armored targets with thunderous 6-round bursts out to range 6.", ru_name = "FN M240B", ru_desc = "Единый пулемёт НАТО 7,62x51 мм. Разрывает броню очередями по 6 патронов." },
    { id = W_M82A1, en_name = "Barrett M82A1", en_desc = "Iconic US .50 BMG anti-materiel sniper rifle with folding bipod (shares .50 BMG M21 ammo with the AK-50). Punches through walls out to range 7 for 3 AP. Firing offhand incurs -35% hit chance; deploy the bipod in battle for full accuracy (locks movement while deployed).", ru_name = "Barrett M82A1", ru_desc = "Крупнокалиберная винтовка США под патрон .50 BMG M21 с сошками (общий боеприпас с AK-50). Пробивает стены до 7 клеток за 3 ОД. Стрельба с рук снижает точность на 35%; разложите сошки в бою для штатной точности (блокирует передвижение)." },
    { id = W_M79, en_name = "M79 Thumper", en_desc = "Classic US single-shot 40x46mm break-action grenade launcher. Lobs area-of-effect HEDP grenades for 2 AP that shatter cover and stun targets.", ru_name = "M79 Thumper", ru_desc = "Однозарядный 40-мм гранатомёт США. Взрывает укрытия и оглушает врагов по площади за 2 ОД." },
    { id = W_M32, en_name = "Milkor M32 MGL", en_desc = "Heavy 6-cylinder revolving 40x46mm grenade launcher. Fires twin high-explosive barrages out to range 5 that obliterate cover and stun enemy groups.", ru_name = "Milkor M32 MGL", ru_desc = "Шестизарядный револьверный 40-мм гранатомёт. Накрывает группы врагов двойным залпом и оглушает цели." },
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
                if pid == "ak74_ammo" then
                    hasAkAmmo = true
                elseif pid == "tt_ammo" then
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
            local hasTt, hasShot, hasAk, hasMosin, hasRpg = false, false, false, false, false
            local seen = {}
            for _, slot in ipairs(entry.itemList) do
                if type(slot) == "table" then
                    for _, drop in ipairs(slot) do
                        if type(drop) == "table" and drop.id then
                            seen[drop.id] = true
                            if drop.id == "tt_ammo" then hasTt = true
                            elseif drop.id == "shotgun_ammo" then hasShot = true
                            elseif drop.id == "ak74_ammo" then hasAk = true
                            elseif drop.id == "mosin_ammo" then hasMosin = true
                            elseif drop.id == "rpg7_ammo" then hasRpg = true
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
                addSlot(AMMO_9X19, 0.35, 5, 14)
                addSlot(AMMO_45ACP, 0.28, 4, 10)
                addSlot(AMMO_357, 0.22, 3, 8)
            end
            if hasShot then
                addSlot(AMMO_12G, 0.28, 3, 8)
            end
            if hasAk then
                addSlot(AMMO_556, 0.30, 4, 12)
                addSlot(AMMO_57X28, 0.24, 6, 16)
            end
            if hasMosin then
                addSlot(AMMO_762, 0.25, 3, 8)
            end
            if hasAk and hasMosin then
                addSlot(AMMO_50BMG, 0.16, 2, 5)
            end
            if hasRpg or (hasAk and hasMosin) then
                addSlot(AMMO_40MM, 0.14, 1, 4)
            end
        end
    end
    ModAPI.log(MOD_ID .. ": injected NATO ammo drops into " .. injected .. " miniloc_loot_list slot(s)")
    return list
end)

ModAPI.onModule("lib.lootbox.obj_list.lootbox_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local injected = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasTt, hasShot, hasAk, hasMosin, hasRpg = false, false, false, false, false
            local seen = {}
            local usesMassSchema = false
            for _, drop in ipairs(entry.itemList) do
                if type(drop) == "table" then
                    if drop.mass ~= nil or type(drop.quantity) == "number" then
                        usesMassSchema = true
                    end
                    if drop.id then
                        seen[drop.id] = true
                        if drop.id == "tt_ammo" then hasTt = true
                        elseif drop.id == "shotgun_ammo" then hasShot = true
                        elseif drop.id == "ak74_ammo" then hasAk = true
                        elseif drop.id == "mosin_ammo" then hasMosin = true
                        elseif drop.id == "rpg7_ammo" then hasRpg = true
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
                addDrop(AMMO_45ACP, 16, 0.07, 65, 0.25, { 4, 10 })
                addDrop(AMMO_357, 14, 0.06, 55, 0.20, { 3, 8 })
            end
            if hasShot then addDrop(AMMO_12G, 12, 0.06, 60, 0.25, { 3, 8 }) end
            if hasAk then
                addDrop(AMMO_556, 15, 0.07, 65, 0.25, { 4, 12 })
                addDrop(AMMO_57X28, 20, 0.06, 60, 0.22, { 6, 16 })
            end
            if hasMosin then addDrop(AMMO_762, 10, 0.05, 55, 0.20, { 3, 8 }) end
            if hasAk and hasMosin then addDrop(AMMO_50BMG, 6, 0.04, 40, 0.14, { 2, 5 }) end
            if hasRpg or (hasAk and hasMosin) then addDrop(AMMO_40MM, 4, 0.04, 35, 0.12, { 1, 4 }) end
        end
    end
    ModAPI.log(MOD_ID .. ": injected NATO ammo drops into " .. injected .. " lootbox_list slot(s)")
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

if ModAPI and type(ModAPI.addLocalization) == "function" then
    ModAPI.addLocalization({ en = STR_EN, ru_v2 = STR_RU })
else
    for _, code in ipairs(LANG_MODULES) do
        ModAPI.onModule("lib.localization." .. code, function(tbl)
            return applyLocalizationPairs(tbl, STR_EN)
        end)
    end

    ModAPI.onModule("lib.localization.ru_v2", function(tbl)
        return applyLocalizationPairs(tbl, STR_RU)
    end)
end

ModAPI.onGameBoot(function()
    if type(_G.strings) == "table" then
        for _, item in ipairs(ITEMS_LOC) do
            local cur = _G.strings[item.id]
            if type(cur) == "table" then
                cur.name = cur.name or item.en_name
                cur.description = cur.description or item.en_desc
            elseif cur == nil then
                _G.strings[item.id] = { name = item.en_name, description = item.en_desc }
            end
        end
    end
    loadSavedShotgunModes()
    applyShotgunMode(W_M590, SHOTGUN_MODES[W_M590])
    applyShotgunMode(W_BENELLI, SHOTGUN_MODES[W_BENELLI])
end)

ModAPI.log(MOD_ID .. ": initialized 22 NATO/US firearms and launchers across 9 calibers")
