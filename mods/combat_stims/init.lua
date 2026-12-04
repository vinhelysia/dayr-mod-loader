-- Combat Stimulator Injectors (Propital, Zagustin, eTG-change, SJ6)
-- Compatible with Day R Survival 1.920.1.2+ on Windows PC & Android (ModLoader v2/v3)
local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local MOD_ID = "combat_stims"

local uiFw = ModAPI and ModAPI.getFramework and ModAPI.getFramework("dayr_loot_ui_framework", "1.2.0")
if ModAPI and ModAPI.log then
    ModAPI.log(MOD_ID .. (uiFw and ": UI framework active (v1.2.0+)" or ": warning - requires dayr_loot_ui_framework >= 1.2.0 for Caps Shop multi-stat card layout & scrollable loot previews"))
end

local STIM_IDS = {
    "stim_propital",
    "stim_zagustin",
    "stim_etg_change",
    "stim_sj6",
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

-- Universal PC + Android Custom Asset Overlay
local ASSET_MAP = {
    ["image/items/stim_propital.png"] = "mods/" .. MOD_ID .. "/assets/stim_propital.png",
    ["image/items/stim_zagustin.png"] = "mods/" .. MOD_ID .. "/assets/stim_zagustin.png",
    ["image/items/stim_etg_change.png"] = "mods/" .. MOD_ID .. "/assets/stim_etg_change.png",
    ["image/items/stim_sj6.png"] = "mods/" .. MOD_ID .. "/assets/stim_sj6.png",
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
        -- Android synced mods live in DocumentsDirectory; PC bundle mods live in ResourceDirectory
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
end

if ModAPI and type(ModAPI.registerAssets) == "function" then
    ModAPI.registerAssets(MOD_ID, ASSET_MAP)
else
    installAssetOverlay()
end

-- 1. Buff Definitions (lib.disease.obj_list.disease_list)
local BUFF_ENTRIES = {
    {
        id = "buff_stim_propital",
        template = "buff",
        duration = 43200,
        iconFile = "plus",
        isPainkiller = true,
        battlePerkId = "regen15",
        statePerHour = { { "hp", 8 } },
        effect = { selfDamageMult = -0.05 },
    },
    {
        id = "buff_stim_zagustin",
        template = "buff",
        duration = 43200,
        iconFile = "tablet",
        resistTable = {
            bleeding_damage_tag = 1.0,
            poison_damage_tag = 0.75,
            acid_damage_tag = 0.5,
        },
        effect = {
            durationDebuffMult = -0.35,
            selfDamageMult = -0.10,
        },
        statePerHour = { { "water", -2 } },
    },
    {
        id = "buff_stim_etg_change",
        template = "buff",
        duration = 28800,
        iconFile = "plus",
        battlePerkId = "regen",
        statePerHour = { { "hp", 15 }, { "radiation", -4 }, { "food", -3 } },
        effect = { hpMax = 50 },
    },
    {
        id = "buff_stim_sj6",
        template = "buff",
        duration = 43200,
        iconFile = "energy",
        effect = {
            apStart = 2,
            apRegen = 1,
            unitSpeed = 2,
            speedWalk = 4,
            speedTransportMult = 0.15,
            energyMax = 50,
        },
        statePerHour = { { "energy", 5 }, { "water", -2 } },
    },
}

-- 2. Medicine Item Definitions (lib.items.obj_list.medicine)
local MEDICINE_ENTRIES = {
    {
        id = "stim_propital",
        template = "medicine",
        imageFile = "stim_propital",
        comboImageFile = "combo/hp",
        comboImageSize = 0.38,
        comboImageX = -0.43,
        comboImageY = -0.43,
        rank = 5,
        weight = 60,
        costAfterDeath = 45,
        events = {
            use = {
                character = { hp = 35, water = -5 },
                diseaseList = { { "buff_stim_propital", 1, true } },
                isEatParam = true,
                isHotBar = true,
                quantity = -1,
                sound = "medicine",
                spendTime = 1,
            },
        },
    },
    {
        id = "stim_zagustin",
        template = "medicine",
        imageFile = "stim_zagustin",
        comboImageFile = "combo/hp",
        comboImageSize = 0.38,
        comboImageX = -0.43,
        comboImageY = -0.43,
        rank = 5,
        weight = 60,
        costAfterDeath = 45,
        events = {
            use = {
                character = { hp = 20, water = -15 },
                diseaseList = { { "buff_stim_zagustin", 1, true } },
                isEatParam = true,
                isHotBar = true,
                quantity = -1,
                sound = "medicine",
                spendTime = 1,
            },
        },
    },
    {
        id = "stim_etg_change",
        template = "medicine",
        imageFile = "stim_etg_change",
        comboImageFile = "combo/hp",
        comboImageSize = 0.38,
        comboImageX = -0.43,
        comboImageY = -0.43,
        rank = 5,
        weight = 60,
        costAfterDeath = 60,
        events = {
            use = {
                character = { hp = 120, radiation = -25, food = -15, energy = -10 },
                diseaseList = { { "buff_stim_etg_change", 1, true } },
                isEatParam = true,
                isHotBar = true,
                quantity = -1,
                sound = "medicine",
                spendTime = 1,
            },
        },
    },
    {
        id = "stim_sj6",
        template = "medicine",
        imageFile = "stim_sj6",
        comboImageFile = "combo/icon_energy",
        comboImageSize = 0.38,
        comboImageX = -0.43,
        comboImageY = -0.43,
        rank = 5,
        weight = 60,
        costAfterDeath = 50,
        events = {
            use = {
                character = { energy = 150, water = -10 },
                diseaseList = { { "buff_stim_sj6", 1, true } },
                isEatParam = true,
                isHotBar = true,
                quantity = -1,
                sound = "medicine",
                spendTime = 1,
            },
        },
    },
}

-- 3. Chemistry Lab Recipes & Unlocks
local RECIPE_ENTRIES = {
    {
        id = "stim_propital",
        tagList = { "medicine", "laboratory_tag" },
        craft = {
            exp = 160,
            give = { { "stim_propital", 1, 0 } },
            need = {
                { "lymph", 4, true },
                { "fleawort", 4, true },
                { "activated_carbon", 6, true },
                { "bottled_water", 2, true },
                { "alcohol", 1, true },
            },
            sound = "chemistry",
            spendTime = 20,
        },
    },
    {
        id = "stim_zagustin",
        tagList = { "medicine", "laboratory_tag" },
        craft = {
            exp = 170,
            give = { { "stim_zagustin", 1, 0 } },
            need = {
                { "lymph", 4, true },
                { "moss", 5, true },
                { "activated_carbon", 8, true },
                { "sulfuric_acid", 2, true },
                { "bottled_water", 2, true },
                { "alcohol", 1, true },
            },
            sound = "chemistry",
            spendTime = 20,
        },
    },
    {
        id = "stim_sj6",
        tagList = { "medicine", "laboratory_tag" },
        craft = {
            exp = 190,
            give = { { "stim_sj6", 1, 0 } },
            need = {
                { "lymph", 5, true },
                { "mushroom", 3, true },
                { "sugar", 4, true },
                { "sulfuric_acid", 3, true },
                { "bottled_water", 2, true },
                { "alcohol", 2, true },
            },
            sound = "chemistry",
            spendTime = 25,
        },
    },
    {
        id = "stim_etg_change",
        tagList = { "medicine", "laboratory_tag" },
        craft = {
            exp = 240,
            give = { { "stim_etg_change", 1, 0 } },
            need = {
                { "lymph", 6, true },
                { "blood_mold", 3, true },
                { "poison", 3, true },
                { "activated_carbon", 10, true },
                { "sulfuric_acid", 3, true },
                { "bottled_water", 3, true },
                { "alcohol", 2, true },
            },
            sound = "chemistry",
            spendTime = 30,
        },
    },
}

local LAB_BENCH_UNLOCKS = {
    { id = "stim_propital", benchLevel = 4, duration = 180 },
    { id = "stim_zagustin", benchLevel = 4, duration = 180 },
    { id = "stim_sj6", benchLevel = 5, duration = 180 },
    { id = "stim_etg_change", benchLevel = 5, duration = 180 },
}

-- 4. Caps Shop & Settlement Traders
local SHOP_ENTRIES = {
    { id = "stim_propital", item = { "stim_propital", 2 }, textId = { "stim_propital", "description" }, needCaps = 50 },
    { id = "stim_zagustin", item = { "stim_zagustin", 2 }, textId = { "stim_zagustin", "description" }, needCaps = 55 },
    { id = "stim_sj6", item = { "stim_sj6", 2 }, textId = { "stim_sj6", "description" }, needCaps = 60 },
    { id = "stim_etg_change", item = { "stim_etg_change", 2 }, textId = { "stim_etg_change", "description" }, needCaps = 75 },
}

local SHOP_CARD_TEMPLATES = {
    stim_propital = { cardId = "ui_shop_small_card" },
    stim_zagustin = { cardId = "ui_shop_small_card" },
    stim_sj6 = { cardId = "ui_shop_small_card" },
    stim_etg_change = { cardId = "ui_shop_small_card" },
}

local SHOP_WEIGHTS = {
    stim_propital = 36,
    stim_zagustin = 37,
    stim_sj6 = 38,
    stim_etg_change = 39,
}

local TRADER_BUY_ENTRIES = {
    { id = "stim_propital", quantity = 15, itemWorth = 280, reputationLevel = 1, traderBuyMult = 2 },
    { id = "stim_zagustin", quantity = 15, itemWorth = 300, reputationLevel = 1, traderBuyMult = 2 },
    { id = "stim_sj6", quantity = 15, itemWorth = 340, reputationLevel = 1, traderBuyMult = 2 },
    { id = "stim_etg_change", quantity = 15, itemWorth = 450, reputationLevel = 1, traderBuyMult = 2 },
}

-- 5. Localization (EN & RU for both items and active buff tooltips)
local ITEM_META_EN = {
    stim_propital = {
        name = "Propital Injector",
        desc = "Yellow regenerative combat stimulator. Grants painkiller effect, steady HP regeneration (+15 HP/round in battle, +8/hr), and -5% incoming damage for 12 hours (-5 Water).",
    },
    stim_zagustin = {
        name = "Zagustin Hemostatic Injector",
        desc = "Purple hemostatic combat stimulator. Grants 100% bleeding immunity, 75% poison resistance, 50% acid resistance, -35% debuff duration, and -10% incoming damage for 12 hours (-15 Water, -2 Water/hr).",
    },
    stim_etg_change = {
        name = "eTG-change Regenerative Injector",
        desc = "Green emergency regenerative stimulator. Restores 120 HP and purges 25 Rad instantly, then grants +50 Max HP, +50 HP/round battle regen, +15 HP/hr, and -4 Rad/hr for 8 hours (-15 Food, -3 Food/hr).",
    },
    stim_sj6 = {
        name = "SJ6 Combat Injector",
        desc = "Blue performance combat stimulator. Restores 150 Energy and grants +2 starting AP, +1 AP/round, +2 combat move speed, +50 Max Energy, +4 walk speed, and +15% vehicle speed for 12 hours (-10 Water, -2 Water/hr).",
    },
}

local DISEASE_META_EN = {
    buff_stim_propital = {
        name = "Propital Stim",
        desc = "Painkiller active; +15 HP/round in battle, +8 HP/hr, -5% damage taken.",
    },
    buff_stim_zagustin = {
        name = "Zagustin Coagulation",
        desc = "100% bleeding resistance, 75% poison resistance, 50% acid resistance, -35% debuff duration, -10% damage taken.",
    },
    buff_stim_etg_change = {
        name = "eTG-change Regen",
        desc = "+50 Max HP, +50 HP/round in battle, +15 HP/hr, -4 Rad/hr.",
    },
    buff_stim_sj6 = {
        name = "SJ6 Overdrive",
        desc = "+2 starting AP, +1 AP/round, +2 battle speed, +50 Max Energy, +4 walk speed, +15% travel speed.",
    },
}

local ITEM_META_RU = {
    stim_propital = {
        name = "Стимулятор Пропитал",
        desc = "Жёлтый регенеративный боевой стимулятор. Даёт эффект обезболивающего, восстановление здоровья (+15 ОЗ/ход в бою, +8 ОЗ/ч) и -5% получаемого урона на 12 часов (-5 воды).",
    },
    stim_zagustin = {
        name = "Гемостатик Загустин",
        desc = "Фиолетовый гемостатический стимулятор. Даёт 100% защиту от кровотечения, 75% от яда, 50% от кислоты, -35% длительности дебаффов и -10% получаемого урона на 12 часов (-15 воды, -2 воды/ч).",
    },
    stim_etg_change = {
        name = "Стимулятор eTG-change",
        desc = "Зелёный экстренный регенеративный стимулятор. Мгновенно лечит 120 ОЗ и снимает 25 рад., затем даёт +50 макс. ОЗ, +50 ОЗ/ход в бою, +15 ОЗ/ч и -4 рад./ч на 8 часов (-15 еды, -3 еды/ч).",
    },
    stim_sj6 = {
        name = "Стимулятор SJ6",
        desc = "Синий боевой стимулятор. Восстанавливает 150 энергии и даёт +2 ОД в начале боя, +1 ОД/ход, +2 скорости в бою, +50 макс. энергии, +4 к скорости пешком и +15% к скорости транспорта на 12 часов.",
    },
}

local DISEASE_META_RU = {
    buff_stim_propital = {
        name = "Эффект Пропитала",
        desc = "Обезболивающее; +15 ОЗ/ход в бою, +8 ОЗ/ч, -5% получаемого урона.",
    },
    buff_stim_zagustin = {
        name = "Эффект Загустина",
        desc = "Иммунитет к кровотечению, 75% защиты от яда, 50% от кислоты, -35% длительности дебаффов, -10% урона.",
    },
    buff_stim_etg_change = {
        name = "Регенерация eTG-change",
        desc = "+50 макс. ОЗ, +50 ОЗ/ход в бою, +15 ОЗ/ч, -4 рад./ч.",
    },
    buff_stim_sj6 = {
        name = "Форсаж SJ6",
        desc = "+2 стартовых ОД, +1 ОД/ход, +2 скорости в бою, +50 макс. энергии, +4 пешком, +15% транспорта.",
    },
}

-- Module Hooks
ModAPI.onModule("lib.disease.obj_list.disease_list", function(list)
    local out, n = appendUniqueById(list, BUFF_ENTRIES)
    ModAPI.log(MOD_ID .. ": registered " .. n .. " stimulator buff(s)")
    return out
end)

ModAPI.onModule("lib.items.obj_list.medicine", function(list)
    local out, n = appendUniqueById(list, MEDICINE_ENTRIES)
    ModAPI.log(MOD_ID .. ": injected " .. n .. " stimulator injector(s)")
    return out
end)

ModAPI.onModule("lib.recipe.obj_list.recipe_list", function(list)
    local synthName = type(_G.strings) == "table" and type(_G.strings.events) == "table"
        and type(_G.strings.events.synthesis) == "string" and _G.strings.events.synthesis or "Synthesize"
    for _, rec in ipairs(RECIPE_ENTRIES) do
        if type(rec.craft) == "table" then
            rec.craft.name = synthName
        end
    end
    local out, n = appendUniqueById(list, RECIPE_ENTRIES)
    ModAPI.log(MOD_ID .. ": injected " .. n .. " chemistry recipe(s)")
    return out
end)

ModAPI.onModule("lib.camp.obj_list.camp_bench_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    for _, bench in ipairs(list) do
        if type(bench) == "table" and bench.id == "laboratory_bench" and type(bench.recipeList) == "table" then
            local _, n = appendUniqueById(bench.recipeList, LAB_BENCH_UNLOCKS)
            ModAPI.log(MOD_ID .. ": unlocked " .. n .. " recipe(s) on laboratory_bench")
            break
        end
    end
    return list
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
        for _, catName in ipairs({ "survival", "survival2" }) do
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
                for _, id in ipairs(STIM_IDS) do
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
            local hasMed9 = false
            local hasId = {}
            for _, pid in ipairs(trader.productList) do
                hasId[pid] = true
                if pid == "medicine9" then
                    hasMed9 = true
                end
            end
            if hasMed9 then
                local changed = false
                for _, addId in ipairs(STIM_IDS) do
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
    ModAPI.log(MOD_ID .. ": stocked stimulators at " .. updated .. " settlement trader(s)")
    return list
end)

ModAPI.onModule("lib.loot.obj_list.miniloc_loot_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local injected = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasMed6 = false
            local hasStim = false
            for _, slot in ipairs(entry.itemList) do
                if type(slot) == "table" then
                    for _, drop in ipairs(slot) do
                        if type(drop) == "table" then
                            if drop.id == "medicine6" then
                                hasMed6 = true
                            elseif drop.id == "stim_propital" then
                                hasStim = true
                            end
                        end
                    end
                end
            end
            if hasMed6 and not hasStim then
                entry.itemList[#entry.itemList + 1] = {
                    { id = "stim_propital", chance = 0.12, quantity = { 1, 1 } },
                    { id = "stim_zagustin", chance = 0.10, quantity = { 1, 1 } },
                    { id = "stim_sj6", chance = 0.10, quantity = { 1, 1 } },
                    { id = "stim_etg_change", chance = 0.08, quantity = { 1, 1 } },
                }
                injected = injected + 1
            end
        end
    end
    ModAPI.log(MOD_ID .. ": injected stim drops into " .. injected .. " miniloc_loot_list location(s)")
    return list
end)

if uiFw and type(uiFw.registerLocalization) == "function" then
    uiFw.registerLocalization(MOD_ID, {
        items = { en = ITEM_META_EN, ru = ITEM_META_RU },
        diseases = { en = DISEASE_META_EN, ru = DISEASE_META_RU },
    })
else
    local function buildPairs(metaTable, prefix)
        local out = {}
        for id, info in pairs(metaTable) do
            out[#out + 1] = { prefix .. id .. ".name", info.name }
            out[#out + 1] = { prefix .. id .. ".description", info.desc }
        end
        return out
    end

    local STR_EN = buildPairs(ITEM_META_EN, "")
    for _, pair in ipairs(buildPairs(DISEASE_META_EN, "diseases.")) do
        STR_EN[#STR_EN + 1] = pair
    end

    local STR_RU = buildPairs(ITEM_META_RU, "")
    for _, pair in ipairs(buildPairs(DISEASE_META_RU, "diseases.")) do
        STR_RU[#STR_RU + 1] = pair
    end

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
        for id, info in pairs(ITEM_META_EN) do
            local cur = _G.strings[id]
            if type(cur) == "table" then
                cur.name = cur.name or info.name
                cur.description = cur.description or info.desc
            elseif cur == nil then
                _G.strings[id] = { name = info.name, description = info.desc }
            end
        end
        if type(_G.strings.diseases) ~= "table" then
            _G.strings.diseases = {}
        end
        for id, info in pairs(DISEASE_META_EN) do
            local cur = _G.strings.diseases[id]
            if type(cur) == "table" then
                cur.name = cur.name or info.name
                cur.description = cur.description or info.desc
            elseif cur == nil then
                _G.strings.diseases[id] = { name = info.name, description = info.desc }
            end
        end
    end)
end

ModAPI.log(MOD_ID .. ": initialized Propital, Zagustin, eTG-change, and SJ6 injectors")
