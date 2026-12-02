local ModAPI = ... or _G.ModAPI

local RIFLE_ID = "ak50_m21_rifle"
local AMMO_ID = "ammo_50_bmg_m21"
local SHELL_ID = "shell_50_bmg_m21"
local AMMO_RELOAD_ID = "ammo_50_bmg_m21_reload"
local BATTLE_ICON = "ak50_m21_battle"
local WORKBENCH_LEVEL = 3
local SHOT_SOUND_ID = "ak50_m21_shot"
local SHOT_SOUND_PATH = "sound/android/weapon/" .. SHOT_SOUND_ID .. ".ogg"

local rifleText = {
    name = "AK-50",
    description = "A semi-automatic anti-materiel rifle chambered for .50 BMG M21. Each shot can reach through walls and deals triple base damage to armor.",
}
local ammoText = {
    name = ".50 BMG M21",
    description = "A heavy .50 BMG cartridge for the AK-50.",
}
local shellText = {
    name = ".50 BMG Shell",
    description = "Spent .50 BMG brass casing. Can be reloaded at a workbench with lead, gunpowder, and a primer.",
}
local reloadText = {
    name = ".50 BMG M21 (Reload)",
    description = "Reload a spent .50 BMG brass casing into an M21 armor-piercing incendiary round.",
}

-- Resolve only this mod's virtual icons and audio. Android sync uses DocumentsDirectory.
local assets = {
    ["image/items/" .. RIFLE_ID .. ".png"] = "mods/ak50_m21/assets/" .. RIFLE_ID .. ".png",
    ["image/items/" .. AMMO_ID .. ".png"] = "mods/ak50_m21/assets/" .. AMMO_ID .. ".png",
    ["image/items/" .. SHELL_ID .. ".png"] = "mods/ak50_m21/assets/" .. SHELL_ID .. ".png",
    ["image/battle/weapon_icon/" .. BATTLE_ICON .. ".png"] = "mods/ak50_m21/assets/" .. BATTLE_ICON .. ".png",
    [SHOT_SOUND_PATH] = "mods/ak50_m21/sounds/" .. SHOT_SOUND_ID .. ".ogg",
}

local function installIconLookup()
    if _G.dayrAk50M21IconsInstalled or not system or type(system.pathForFile) ~= "function" then
        return
    end

    local pathForFile = system.pathForFile
    local directories = { system.DocumentsDirectory, system.ResourceDirectory }

    local function resolve(filename)
        if type(filename) ~= "string" then
            return
        end
        local key = filename:gsub("\\", "/"):gsub("^/+", "")
        local relative = assets[key]
        if not relative then
            return
        end

        for index = 1, 2 do
            local directory = directories[index]
            local absolute = directory and pathForFile(relative, directory)
            local file = absolute and io.open(absolute, "rb")
            if file then
                file:close()
                return relative, directory, absolute
            end
        end
    end

    local function wrapImageConstructor(constructor)
        if type(constructor) ~= "function" then
            return constructor
        end

        return function(...)
            local args, count = { ... }, select("#", ...)
            local filenameIndex = type(args[1]) == "string" and 1 or 2
            local relative, directory = resolve(args[filenameIndex])
            if not relative then
                return constructor(...)
            end

            local directoryIndex = filenameIndex + 1
            local supplied = args[directoryIndex]
            local hasDirectory = count >= directoryIndex and (
                supplied == nil
                or type(supplied) == "userdata"
                or supplied == system.ResourceDirectory
                or supplied == system.DocumentsDirectory
                or supplied == system.CachesDirectory
                or supplied == system.TemporaryDirectory
            )
            if not hasDirectory then
                for index = count, directoryIndex, -1 do
                    args[index + 1] = args[index]
                end
                count = count + 1
            end
            args[filenameIndex] = relative
            args[directoryIndex] = directory
            return constructor(unpack(args, 1, count))
        end
    end

    system.pathForFile = function(filename, baseDir)
        local _, _, absolute = resolve(filename)
        return absolute or pathForFile(filename, baseDir)
    end

    if display then
        display.newImage = wrapImageConstructor(display.newImage)
        display.newImageRect = wrapImageConstructor(display.newImageRect)
    end

    if graphics and type(graphics.newTexture) == "function" then
        local newTexture = graphics.newTexture
        graphics.newTexture = function(options)
            local relative, directory
            if type(options) == "table" then
                relative, directory = resolve(options.filename)
            end
            if not relative then
                return newTexture(options)
            end

            local mapped = {}
            for key, value in pairs(options) do
                mapped[key] = value
            end
            mapped.filename = relative
            mapped.baseDir = directory
            return newTexture(mapped)
        end
    end

    if type(audio) == "table" then
        if type(audio.loadSound) == "function" then
            local loadSound = audio.loadSound
            audio.loadSound = function(filename, baseDir)
                local relative, directory = resolve(filename)
                if relative then
                    return loadSound(relative, directory)
                end
                return loadSound(filename, baseDir)
            end
        end
        if type(audio.loadStream) == "function" then
            local loadStream = audio.loadStream
            audio.loadStream = function(filename, baseDir)
                local relative, directory = resolve(filename)
                if relative then
                    return loadStream(relative, directory)
                end
                return loadStream(filename, baseDir)
            end
        end
    end

    _G.dayrAk50M21IconsInstalled = true
end

local function appendMissing(list, additions)
    if type(list) ~= "table" then
        return list
    end
    local known = {}
    for _, item in ipairs(list) do
        if type(item) == "table" and item.id then
            known[item.id] = true
        end
    end
    for _, item in ipairs(additions) do
        if not known[item.id] then
            list[#list + 1] = item
            known[item.id] = true
        end
    end
    return list
end

local function addEntries(moduleName, entries)
    ModAPI.onModule(moduleName, function(list)
        return appendMissing(list, entries)
    end)
end

installIconLookup()

addEntries("lib.items.obj_list.ammo", {
    {
        id = AMMO_ID,
        template = "ammo",
        name = ammoText.name,
        description = ammoText.description,
        imageFile = AMMO_ID,
        rank = 5,
        weight = 110,
        costAfterDeath = 10,
        addTags = { "ammo_tag" },
    },
})

addEntries("lib.items.obj_list.component", {
    {
        id = SHELL_ID,
        template = "shell",
        name = shellText.name,
        description = shellText.description,
        imageFile = SHELL_ID,
        weight = 55,
    },
})

addEntries("lib.items.obj_list.weapon", {
    {
        id = RIFLE_ID,
        template = "firearm_template",
        name = rifleText.name,
        description = rifleText.description,
        imageFile = RIFLE_ID,
        rank = 5,
        weight = 10500,
        durabilityMax = 80,
        level = { "weapon", 85 },
        ammo = { AMMO_ID, 1 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = {
                    { SHELL_ID, { 0, 1 } },
                },
            },
        },
    },
})

addEntries("lib.battle.obj_list.weapon_human_list", {
    {
        id = RIFLE_ID,
        ap = 2,
        damage = { 500, 620 },
        isIgnoreWall = true,
        isArmorPiercing = true,
        damageArmorMult = 1, -- Add 1 to the native 2x armor-piercing multiplier.
        range = 6,
        destroyDurability = 3,
        iconFile = BATTLE_ICON,
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        animTable = {
            onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = SHOT_SOUND_ID },
        },
    },
})

addEntries("lib.audio.obj_list.sound_list", {
    {
        id = SHOT_SOUND_ID,
        pathFile = SHOT_SOUND_PATH,
    },
})

addEntries("lib.recipe.obj_list.recipe_list", {
    {
        id = AMMO_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 15,
            sound = "craft",
            spendTime = 15,
            give = { { AMMO_ID, 6, 0 } },
            need = {
                { "scrap_metal", 8, true },
                { "weapons_parts", 1, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = AMMO_RELOAD_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 4,
            sound = "craft",
            spendTime = 6,
            give = { { AMMO_ID, 1, 0 } },
            need = {
                { SHELL_ID, 1, true },
                { "lead", 4, true },
                { "gunpowder", 4, true },
                { "capsule", 1, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = RIFLE_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 1050,
            sound = "carbuild",
            spendTime = 90,
            give = { { RIFLE_ID, 1, 0 } },
            need = {
                { "steel", 6, true },
                { "titan", 3, true },
                { "screw", 6, true },
                { "weapons_parts", 6, true },
                { "tools_tag", 1 },
            },
        },
    },
})

ModAPI.onModule("lib.camp.obj_list.camp_bench_list", function(list)
    if type(list) == "table" then
        for _, bench in ipairs(list) do
            if type(bench) == "table" and bench.id == "workbench" then
                appendMissing(bench.recipeList, {
                    { id = AMMO_ID, benchLevel = WORKBENCH_LEVEL },
                    { id = AMMO_RELOAD_ID, benchLevel = WORKBENCH_LEVEL },
                    { id = RIFLE_ID, benchLevel = WORKBENCH_LEVEL },
                })
                break
            end
        end
    end
    return list
end)

addEntries("lib.base_npc.obj_list.product_repair_list", {
    { id = RIFLE_ID, itemWorth = 12000 },
})

addEntries("lib.shop.obj_list.shop_list", {
    { id = RIFLE_ID, item = { RIFLE_ID, 1 }, textId = { RIFLE_ID, "description" }, needCaps = 1000 },
    { id = AMMO_ID, item = { AMMO_ID, 20 }, textId = { AMMO_ID, "description" }, needCaps = 60 },
})

local SHOP_CARD_TEMPLATES = {
    [RIFLE_ID] = { cardId = "ui_shop_medium_card" },
    [AMMO_ID] = { cardId = "ui_shop_small_card" },
}

local SHOP_WEIGHTS = {
    [RIFLE_ID] = 90,
    [AMMO_ID] = 26,
}

local SHOP_BATTLE_IDS = { RIFLE_ID, AMMO_ID }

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

addEntries("lib.base_npc.obj_list.product_buy_list", {
    { id = AMMO_ID, quantity = 100, traderBuyMult = 3 },
    { id = RIFLE_ID, quantity = 1, itemWorth = 7500, reputationLevel = 1, traderBuyMult = 2 },
})

local TRADER_PRODUCT_IDS = { AMMO_ID, RIFLE_ID }

ModAPI.onModule("lib.base_npc.obj_list.trader_list", function(list)
    if type(list) ~= "table" then
        return list
    end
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
                for _, addId in ipairs(TRADER_PRODUCT_IDS) do
                    if not hasId[addId] then
                        trader.productList[#trader.productList + 1] = addId
                        hasId[addId] = true
                    end
                end
            end
        end
    end
    return list
end)

local stringsById = {
    [RIFLE_ID] = rifleText,
    [AMMO_ID] = ammoText,
    [SHELL_ID] = shellText,
    [AMMO_RELOAD_ID] = reloadText,
}

local function addEnglishStrings(list)
    if type(list) == "table" then
        local present = {}
        for _, pair in ipairs(list) do
            if type(pair) == "table" and type(pair[1]) == "string" then
                present[pair[1]] = true
            end
        end
        for id, info in pairs(stringsById) do
            for field, value in pairs(info) do
                local key = id .. "." .. field
                if not present[key] then
                    list[#list + 1] = { key, value }
                end
            end
        end
    end
    return list
end

ModAPI.onModule("lib.localization.en", addEnglishStrings)
ModAPI.onModule("lib.localization.en_v2", addEnglishStrings)
ModAPI.onGameBoot(function()
    if type(_G.strings) == "table" then
        for id, info in pairs(stringsById) do
            local existing = _G.strings[id]
            local item = type(existing) == "table" and existing or {}
            item.name = item.name or info.name
            item.description = item.description or info.description
            _G.strings[id] = item
        end
    end
end)

ModAPI.log("ak50_m21: loaded rifle, M21 ammo, workbench recipes, Caps Shop & Settlement Trader stock, original icons, and AK-50 firing sound")
