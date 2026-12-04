-- 12.7x55mm Arsenal: ASh-12 Bullpup Rifle, RSh-12 Assault Revolver & 12.7x55mm PS12B
-- Compatible with Day R Survival 1.920.1.2+ on Windows PC & Android (ModLoader v2/v3)
local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local MOD_ID = "ash12_127x55"
local WEAPON_ID = "ash12_rifle"
local REVOLVER_ID = "rsh12_revolver"
local AMMO_ID = "ammo_127x55_ps12b"
local SHELL_ID = "shell_127x55"
local AMMO_RELOAD_ID = "ammo_127x55_ps12b_reload"
local BATTLE_ICON = "ash12_battle"
local REVOLVER_BATTLE_ICON = "rsh12_battle"
local SHOT_SOUND_ID = "ash12_shot"
local SHOT_SOUND_PATH = "sound/android/weapon/" .. SHOT_SOUND_ID .. ".ogg"
local REVOLVER_SOUND_ID = "rsh12_shot"
local REVOLVER_SOUND_PATH = "sound/android/weapon/" .. REVOLVER_SOUND_ID .. ".ogg"
local WORKBENCH_LEVEL = 3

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
local ASSET_MAP = {
    ["image/items/" .. WEAPON_ID .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. WEAPON_ID .. ".png",
    ["image/items/" .. REVOLVER_ID .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. REVOLVER_ID .. ".png",
    ["image/items/" .. AMMO_ID .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. AMMO_ID .. ".png",
    ["image/items/" .. SHELL_ID .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. SHELL_ID .. ".png",
    ["image/battle/weapon_icon/" .. BATTLE_ICON .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. BATTLE_ICON .. ".png",
    ["image/battle/weapon_icon/" .. REVOLVER_BATTLE_ICON .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. REVOLVER_BATTLE_ICON .. ".png",
    [SHOT_SOUND_PATH] = "mods/" .. MOD_ID .. "/sounds/" .. SHOT_SOUND_ID .. ".ogg",
    [REVOLVER_SOUND_PATH] = "mods/" .. MOD_ID .. "/sounds/" .. REVOLVER_SOUND_ID .. ".ogg",
}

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
        -- Check DocumentsDirectory first (Android synced mods), then ResourceDirectory (PC bundled mods)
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

-- 1. 12.7x55mm PS12B Cartridge
local AMMO_ENTRIES = {
    {
        id = AMMO_ID,
        template = "ammo",
        imageFile = AMMO_ID,
        rank = 5,
        weight = 52,
        costAfterDeath = 8,
        addTags = { "ammo_tag", "ammo_loot_tag" },
        events = {
            craft = {
                need = {
                    { AMMO_ID, 1, true },
                    { "tools_tag", 1 },
                },
                give = {
                    { "gunpowder", 3 },
                    { "capsule", 1 },
                },
            },
        },
    },
}

-- 1b. Spent 12.7x55mm Brass Casing
local COMPONENT_ENTRIES = {
    {
        id = SHELL_ID,
        template = "shell",
        imageFile = SHELL_ID,
        weight = 14,
    },
}

-- 2. Inventory Weapons: ASh-12 & RSh-12
local WEAPON_ENTRIES = {
    {
        id = WEAPON_ID,
        template = "firearm_template",
        imageFile = WEAPON_ID,
        rank = 5,
        weight = 5200,
        durabilityMax = 85,
        level = { "weapon", 92 },
        addTags = { "heavy_weapon", "not_package", "assault_rifle_tag" },
        ammo = { AMMO_ID, 3 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = {
                    { SHELL_ID, { 0, 3 } },
                },
            },
        },
    },
    {
        id = REVOLVER_ID,
        template = "firearm_template",
        imageFile = REVOLVER_ID,
        rank = 5,
        weight = 2200,
        durabilityMax = 95,
        level = { "weapon", 88 },
        addTags = { "light_weapon", "not_package", "pistol_tag" },
        ammo = { AMMO_ID, 1 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = {
                    { SHELL_ID, { 0, 1 } },
                },
            },
        },
    },
}

-- 3. Battle Weapons: ASh-12 & RSh-12
local BATTLE_WEAPON_ENTRIES = {
    {
        id = WEAPON_ID,
        ap = 2,
        damage = { 760, 940 },
        isArmorPiercing = true,
        damageArmorMult = 0.5,
        range = 4,
        destroyDurability = 3,
        iconFile = BATTLE_ICON,
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = {
            { id = "bleeding", chance = 0.45 },
        },
        animTable = {
            onAttack = {
                id = "projectile_attack",
                shotNum = 3,
                type = "assaultRifle",
                soundId = SHOT_SOUND_ID,
            },
        },
    },
    {
        id = REVOLVER_ID,
        ap = 1,
        damage = { 340, 440 },
        isArmorPiercing = true,
        damageArmorMult = 0.5,
        chanceCrit = 0.20,
        damageCrit = { 540, 700 },
        range = 3,
        destroyDurability = 3,
        iconFile = REVOLVER_BATTLE_ICON,
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "pistol_tag" },
        effectList = {
            { id = "bleeding", chance = 0.35 },
        },
        animTable = {
            onAttack = {
                id = "projectile_attack",
                shotNum = 1,
                type = "revolver",
                soundId = REVOLVER_SOUND_ID,
            },
        },
    },
}

-- 4. Weapon Audio
local SOUND_ENTRIES = {
    {
        id = SHOT_SOUND_ID,
        pathFile = SHOT_SOUND_PATH,
    },
    {
        id = REVOLVER_SOUND_ID,
        pathFile = REVOLVER_SOUND_PATH,
    },
}

-- 5. Workbench Recipes & Unlocks
local RECIPE_ENTRIES = {
    {
        id = AMMO_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 12,
            sound = "craft",
            spendTime = 12,
            give = { { AMMO_ID, 6, 0 } },
            need = {
                { "lead", 12, true },
                { "steel", 1, true },
                { "gunpowder", 12, true },
                { "capsule", 6, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = AMMO_RELOAD_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 3,
            sound = "craft",
            spendTime = 5,
            give = { { AMMO_ID, 1, 0 } },
            need = {
                { SHELL_ID, 1, true },
                { "lead", 2, true },
                { "gunpowder", 2, true },
                { "capsule", 1, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = WEAPON_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 1000,
            sound = "carbuild",
            spendTime = 80,
            give = { { WEAPON_ID, 1, 0 } },
            need = {
                { "steel", 5, true },
                { "titan", 2, true },
                { "screw", 6, true },
                { "weapons_parts", 5, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = REVOLVER_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 750,
            sound = "carbuild",
            spendTime = 50,
            give = { { REVOLVER_ID, 1, 0 } },
            need = {
                { "steel", 3, true },
                { "titan", 1, true },
                { "screw", 4, true },
                { "weapons_parts", 3, true },
                { "tools_tag", 1 },
            },
        },
    },
}

local WORKBENCH_UNLOCKS = {
    { id = AMMO_ID, benchLevel = WORKBENCH_LEVEL },
    { id = AMMO_RELOAD_ID, benchLevel = WORKBENCH_LEVEL },
    { id = WEAPON_ID, benchLevel = WORKBENCH_LEVEL },
    { id = REVOLVER_ID, benchLevel = WORKBENCH_LEVEL },
}

-- 6. Settlement Specialist Repair, Caps Shop & Settlement Traders
local REPAIR_ENTRIES = {
    { id = WEAPON_ID, itemWorth = 10500 },
    { id = REVOLVER_ID, itemWorth = 7800 },
}

local SHOP_ENTRIES = {
    { id = WEAPON_ID, item = { WEAPON_ID, 1 }, textId = { WEAPON_ID, "description" }, needCaps = 900 },
    { id = REVOLVER_ID, item = { REVOLVER_ID, 1 }, textId = { REVOLVER_ID, "description" }, needCaps = 650 },
    { id = AMMO_ID, item = { AMMO_ID, 20 }, textId = { AMMO_ID, "description" }, needCaps = 50 },
}

local SHOP_CARD_TEMPLATES = {
    [WEAPON_ID] = { cardId = "ui_shop_medium_card" },
    [REVOLVER_ID] = { cardId = "ui_shop_medium_card" },
    [AMMO_ID] = { cardId = "ui_shop_small_card" },
}

local SHOP_WEIGHTS = {
    [WEAPON_ID] = 89,
    [REVOLVER_ID] = 87,
    [AMMO_ID] = 25,
}

local SHOP_BATTLE_IDS = { WEAPON_ID, REVOLVER_ID, AMMO_ID }

local TRADER_BUY_ENTRIES = {
    { id = AMMO_ID, quantity = 120, traderBuyMult = 3 },
    { id = REVOLVER_ID, quantity = 1, itemWorth = 5200, reputationLevel = 1, traderBuyMult = 2 },
    { id = WEAPON_ID, quantity = 1, itemWorth = 6800, reputationLevel = 1, traderBuyMult = 2 },
}

local TRADER_PRODUCT_IDS = { AMMO_ID, REVOLVER_ID, WEAPON_ID }

-- 7. Localization
local AMMO_NAME_EN = "12.7x55mm PS12B"
local AMMO_DESC_EN = "Heavy armor-piercing 12.7x55mm cartridge with a hardened steel core. Engineered for the ASh-12 assault rifle and RSh-12 revolver to punch through heavy body armor."
local SHELL_NAME_EN = "12.7x55mm Shell"
local SHELL_DESC_EN = "Spent 12.7x55mm brass casing. Can be reloaded at a workbench with lead, gunpowder, and a primer."
local RELOAD_NAME_EN = "12.7x55mm PS12B (Reload)"
local RELOAD_DESC_EN = "Reload a spent 12.7x55mm casing into a PS12B armor-piercing round."
local WEAPON_NAME_EN = "ASh-12"
local WEAPON_DESC_EN = "Russian bullpup heavy assault rifle chambered in 12.7x55mm PS12B. Fires devastating 3-round armor-piercing bursts at close-to-medium range with bonus armor damage and a 45% chance to inflict bleeding."
local REVOLVER_NAME_EN = "RSh-12"
local REVOLVER_DESC_EN = "Massive Russian 12.7x55mm assault revolver firing from the bottom chamber. Packs armor-piercing single-action punch for 1 AP with a 20% critical chance and 35% chance to inflict bleeding."

local AMMO_NAME_RU = "12,7x55 мм ПС12Б"
local AMMO_DESC_RU = "Тяжёлый бронебойный патрон калибра 12,7x55 мм с закалённым стальным сердечником для штурмового автомата АШ-12 и револьвера РШ-12."
local SHELL_NAME_RU = "Гильза 12,7x55 мм"
local SHELL_DESC_RU = "Стреляная латунная гильза 12,7x55 мм. Можно переснарядить на верстаке со свинцом, порохом и капсюлем."
local RELOAD_NAME_RU = "12,7x55 мм ПС12Б (переснаряжение)"
local RELOAD_DESC_RU = "Переснаряжение стреляной гильзы 12,7x55 мм в бронебойный патрон ПС12Б."
local WEAPON_NAME_RU = "АШ-12"
local WEAPON_DESC_RU = "Российский крупнокалиберный булл-пап автомат под патрон 12,7x55 мм ПС12Б. Стреляет сокрушительными бронебойными очередями по 3 патрона с повышенным уроном по броне и 45% шансом вызвать кровотечение."
local REVOLVER_NAME_RU = "РШ-12"
local REVOLVER_DESC_RU = "Крупнокалиберный штурмовой револьвер калибра 12,7x55 мм со стрельбой из нижней каморы. Наносит мощный бронебойный урон за 1 ОД с 20% шансом крита и 35% шансом вызвать кровотечение."

local STR_EN = {
    { AMMO_ID .. ".name", AMMO_NAME_EN },
    { AMMO_ID .. ".description", AMMO_DESC_EN },
    { SHELL_ID .. ".name", SHELL_NAME_EN },
    { SHELL_ID .. ".description", SHELL_DESC_EN },
    { AMMO_RELOAD_ID .. ".name", RELOAD_NAME_EN },
    { AMMO_RELOAD_ID .. ".description", RELOAD_DESC_EN },
    { WEAPON_ID .. ".name", WEAPON_NAME_EN },
    { WEAPON_ID .. ".description", WEAPON_DESC_EN },
    { REVOLVER_ID .. ".name", REVOLVER_NAME_EN },
    { REVOLVER_ID .. ".description", REVOLVER_DESC_EN },
}

local STR_RU = {
    { AMMO_ID .. ".name", AMMO_NAME_RU },
    { AMMO_ID .. ".description", AMMO_DESC_RU },
    { SHELL_ID .. ".name", SHELL_NAME_RU },
    { SHELL_ID .. ".description", SHELL_DESC_RU },
    { AMMO_RELOAD_ID .. ".name", RELOAD_NAME_RU },
    { AMMO_RELOAD_ID .. ".description", RELOAD_DESC_RU },
    { WEAPON_ID .. ".name", WEAPON_NAME_RU },
    { WEAPON_ID .. ".description", WEAPON_DESC_RU },
    { REVOLVER_ID .. ".name", REVOLVER_NAME_RU },
    { REVOLVER_ID .. ".description", REVOLVER_DESC_RU },
}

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
            local hasId = {}
            for _, pid in ipairs(trader.productList) do
                hasId[pid] = true
                if pid == "ak74_ammo" then
                    hasAkAmmo = true
                end
            end
            if hasAkAmmo then
                local changed = false
                for _, addId in ipairs(TRADER_PRODUCT_IDS) do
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
            local hasAkAmmo = false
            local hasPs12b = false
            for _, slot in ipairs(entry.itemList) do
                if type(slot) == "table" then
                    for _, drop in ipairs(slot) do
                        if type(drop) == "table" then
                            if drop.id == "ak74_ammo" then
                                hasAkAmmo = true
                            elseif drop.id == AMMO_ID then
                                hasPs12b = true
                            end
                        end
                    end
                end
            end
            if hasAkAmmo and not hasPs12b then
                entry.itemList[#entry.itemList + 1] = {
                    { id = AMMO_ID, chance = 0.25, quantity = { 3, 9 } },
                }
                injected = injected + 1
            end
        end
    end
    ModAPI.log(MOD_ID .. ": injected 12.7x55mm PS12B drops into " .. injected .. " miniloc_loot_list location(s)")
    return list
end)

ModAPI.onModule("lib.lootbox.obj_list.lootbox_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local injected = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasAkAmmo = false
            local hasPs12b = false
            local usesMassSchema = false
            for _, drop in ipairs(entry.itemList) do
                if type(drop) == "table" then
                    if drop.mass ~= nil or type(drop.quantity) == "number" then
                        usesMassSchema = true
                    end
                    if drop.id == "ak74_ammo" then
                        hasAkAmmo = true
                    elseif drop.id == AMMO_ID then
                        hasPs12b = true
                    end
                end
            end
            if hasAkAmmo and not hasPs12b then
                if usesMassSchema then
                    entry.itemList[#entry.itemList + 1] = {
                        id = AMMO_ID,
                        quantity = 12,
                        chanceText = 0.06,
                        mass = 65,
                    }
                else
                    entry.itemList[#entry.itemList + 1] = {
                        id = AMMO_ID,
                        chance = 0.25,
                        quantity = { 3, 9 },
                    }
                end
                injected = injected + 1
            end
        end
    end
    ModAPI.log(MOD_ID .. ": injected 12.7x55mm PS12B drops into " .. injected .. " lootbox_list entry(s)")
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
    if type(_G.strings) ~= "table" then
        return
    end
    local itemsMeta = {
        { id = AMMO_ID, name = AMMO_NAME_EN, desc = AMMO_DESC_EN },
        { id = SHELL_ID, name = SHELL_NAME_EN, desc = SHELL_DESC_EN },
        { id = AMMO_RELOAD_ID, name = RELOAD_NAME_EN, desc = RELOAD_DESC_EN },
        { id = WEAPON_ID, name = WEAPON_NAME_EN, desc = WEAPON_DESC_EN },
        { id = REVOLVER_ID, name = REVOLVER_NAME_EN, desc = REVOLVER_DESC_EN },
    }
    for _, item in ipairs(itemsMeta) do
        local cur = _G.strings[item.id]
        if type(cur) == "table" then
            cur.name = cur.name or item.name
            cur.description = cur.description or item.desc
        elseif cur == nil then
            _G.strings[item.id] = { name = item.name, description = item.desc }
        end
    end
end)

ModAPI.log(MOD_ID .. ": initialized ASh-12, RSh-12, and 12.7x55mm PS12B")
