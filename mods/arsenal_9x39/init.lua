-- 9x39mm Spec-Ops Arsenal
-- Compatible with Day R Survival 1.920.1.2+ on Windows PC & Android (ModLoader v2)
local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local function appendUniqueById(list, entries)
    if type(list) ~= "table" then
        return list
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
    ["image/items/ammo_9x39.png"] = "mods/arsenal_9x39/assets/ammo_9x39.png",
    ["image/items/shell_9x39.png"] = "mods/arsenal_9x39/assets/shell_9x39.png",
    ["image/items/as_val_mod4.png"] = "mods/arsenal_9x39/assets/as_val_mod4.png",
    ["image/items/as_val.png"] = "mods/arsenal_9x39/assets/as_val.png",
    ["image/items/sr3m_vikhr.png"] = "mods/arsenal_9x39/assets/sr3m_vikhr.png",
    ["image/items/kbp_9a91.png"] = "mods/arsenal_9x39/assets/kbp_9a91.png",
    ["image/items/kbp_vsk94.png"] = "mods/arsenal_9x39/assets/kbp_vsk94.png",
    ["image/battle/weapon_icon/as_val_mod4_battle.png"] = "mods/arsenal_9x39/assets/as_val_mod4_battle.png",
    ["image/battle/weapon_icon/as_val_battle.png"] = "mods/arsenal_9x39/assets/as_val_battle.png",
    ["image/battle/weapon_icon/sr3m_vikhr_battle.png"] = "mods/arsenal_9x39/assets/sr3m_vikhr_battle.png",
    ["image/battle/weapon_icon/kbp_9a91_battle.png"] = "mods/arsenal_9x39/assets/kbp_9a91_battle.png",
    ["image/battle/weapon_icon/kbp_vsk94_battle.png"] = "mods/arsenal_9x39/assets/kbp_vsk94_battle.png",
    ["sound/android/weapon/val_mod4_9x39_shot.ogg"] = "mods/arsenal_9x39/sounds/val_mod4_9x39_shot.ogg",
    ["sound/android/weapon/val_9x39_shot.ogg"] = "mods/arsenal_9x39/sounds/val_9x39_shot.ogg",
    ["sound/android/weapon/sr3m_9x39_shot.ogg"] = "mods/arsenal_9x39/sounds/sr3m_9x39_shot.ogg",
    ["sound/android/weapon/9a91_9x39_shot.ogg"] = "mods/arsenal_9x39/sounds/9a91_9x39_shot.ogg",
    ["sound/android/weapon/vsk94_9x39_shot.ogg"] = "mods/arsenal_9x39/sounds/vsk94_9x39_shot.ogg",
}

local function normalizeAssetPath(p)
    if type(p) ~= "string" then
        return nil
    end
    local norm = p:gsub("\\", "/"):gsub("^/+", "")
    return norm
end

local function installAssetOverlay()
    if _G.__arsenal_9x39_overlay_installed then
        return
    end
    if type(system) ~= "table" or type(system.pathForFile) ~= "function" then
        return
    end
    _G.__arsenal_9x39_overlay_installed = true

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
        if not norm then
            return nil, nil, nil
        end
        local rel = ASSET_MAP[norm]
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
        if type(args[1]) == "string" then
            local rel, dir = resolveAsset(args[1])
            if rel then
                args[1] = rel
                if isDirToken(args[2]) then
                    args[2] = dir
                else
                    for i = n, 2, -1 do
                        args[i + 1] = args[i]
                    end
                    args[2] = dir
                    n = n + 1
                end
            end
        elseif n >= 2 and type(args[2]) == "string" then
            local rel, dir = resolveAsset(args[2])
            if rel then
                args[2] = rel
                if isDirToken(args[3]) then
                    args[3] = dir
                else
                    for i = n, 3, -1 do
                        args[i + 1] = args[i]
                    end
                    args[3] = dir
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
                if type(filename) == "string" then
                    local rel, dir = resolveAsset(filename)
                    if rel then
                        return origLoadSound(rel, dir)
                    end
                end
                return origLoadSound(filename, baseDir)
            end
        end
        if type(audio.loadStream) == "function" then
            local origLoadStream = audio.loadStream
            audio.loadStream = function(filename, baseDir)
                if type(filename) == "string" then
                    local rel, dir = resolveAsset(filename)
                    if rel then
                        return origLoadStream(rel, dir)
                    end
                end
                return origLoadStream(filename, baseDir)
            end
        end
    end
end

if ModAPI and type(ModAPI.registerAssets) == "function" then
    ModAPI.registerAssets("arsenal_9x39", ASSET_MAP)
else
    installAssetOverlay()
end

-- 1. 9x39mm SP-6 Cartridge
local AMMO_ENTRIES = {
    {
        id = "ammo_9x39",
        template = "ammo",
        imageFile = "ammo_9x39",
        rank = 4,
        weight = 23,
        costAfterDeath = 6,
        addTags = { "ammo_tag", "ammo_loot_tag" },
        events = {
            craft = {
                need = {
                    { "ammo_9x39", 1, true },
                    { "tools_tag", 1 },
                },
                give = {
                    { "gunpowder", 2 },
                    { "capsule", 1 },
                },
            },
        },
    },
}

-- 2. Spent 9x39mm Steel Casing
local COMPONENT_ENTRIES = {
    {
        id = "shell_9x39",
        template = "shell",
        imageFile = "shell_9x39",
        weight = 7,
    },
}

-- 3. Inventory Weapon Definitions (leaves vanilla `vss` intact for save compatibility)
local WEAPON_ENTRIES = {
    {
        id = "as_val_mod4",
        template = "firearm_template",
        imageFile = "as_val_mod4",
        rank = 5,
        weight = 2700,
        durabilityMax = 120,
        level = { "weapon", 95 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" },
        ammo = { "ammo_9x39", 4 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = {
                    { "shell_9x39", { 0, 4 } },
                },
            },
        },
    },
    {
        id = "as_val",
        template = "firearm_template",
        imageFile = "as_val",
        rank = 5,
        weight = 2500,
        durabilityMax = 90,
        level = { "weapon", 91 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" },
        ammo = { "ammo_9x39", 3 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = {
                    { "shell_9x39", { 0, 3 } },
                },
            },
        },
    },
    {
        id = "vss_9x39",
        template = "firearm_template",
        imageFile = "vss",
        rank = 5,
        weight = 2600,
        durabilityMax = 100,
        level = { "weapon", 93 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" },
        ammo = { "ammo_9x39", 2 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = {
                    { "shell_9x39", { 0, 2 } },
                },
            },
        },
    },
    {
        id = "sr3m_vikhr",
        template = "firearm_template",
        imageFile = "sr3m_vikhr",
        rank = 5,
        weight = 2000,
        durabilityMax = 85,
        level = { "weapon", 88 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" },
        ammo = { "ammo_9x39", 2 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = {
                    { "shell_9x39", { 0, 2 } },
                },
            },
        },
    },
    {
        id = "kbp_9a91",
        template = "firearm_template",
        imageFile = "kbp_9a91",
        rank = 4,
        weight = 1950,
        durabilityMax = 80,
        level = { "weapon", 72 },
        addTags = { "light_weapon", "not_package", "assault_rifle_tag" },
        ammo = { "ammo_9x39", 2 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = { { "shell_9x39", { 0, 2 } } },
            },
        },
    },
    {
        id = "kbp_vsk94",
        template = "firearm_template",
        imageFile = "kbp_vsk94",
        rank = 5,
        weight = 2800,
        durabilityMax = 95,
        level = { "weapon", 90 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" },
        ammo = { "ammo_9x39", 1 },
        events = {
            usedInBattle = {
                depreciation = 1,
                give = { { "shell_9x39", { 0, 1 } } },
            },
        },
    },
}

-- 4. Battle Combat Definitions
local BATTLE_WEAPON_ENTRIES = {
    {
        id = "as_val_mod4",
        ap = 2,
        damage = { 760, 940 },
        isArmorPiercing = true,
        isIgnoreCounterAttack = true,
        chanceCrit = 0.25,
        damageCrit = { 980, 1220 },
        range = 6,
        destroyDurability = 3,
        iconFile = "as_val_mod4_battle",
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = {
            { id = "bleeding", chance = 0.45 },
        },
        animTable = {
            onAttack = {
                id = "projectile_attack",
                shotNum = 4,
                type = "assaultRifle",
                soundId = "val_mod4_9x39_shot",
            },
        },
    },
    {
        id = "as_val",
        ap = 2,
        damage = { 580, 740 },
        isArmorPiercing = true,
        isIgnoreCounterAttack = true,
        range = 5,
        destroyDurability = 3,
        iconFile = "as_val_battle",
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = {
            { id = "bleeding", chance = 0.35 },
        },
        animTable = {
            onAttack = {
                id = "projectile_attack",
                shotNum = 3,
                type = "assaultRifle",
                soundId = "val_9x39_shot",
            },
        },
    },
    {
        id = "vss_9x39",
        ap = 1,
        damage = { 340, 440 },
        isArmorPiercing = true,
        isIgnoreCounterAttack = true,
        isIgnoreWall = true,
        chanceCrit = 0.25,
        damageCrit = { 750, 970 },
        range = 7,
        destroyDurability = 3,
        iconFile = "svd",
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        animTable = {
            onAttack = {
                id = "projectile_attack",
                shotNum = 2,
                type = "rifle",
                soundId = "val_9x39_shot",
            },
        },
    },
    {
        id = "sr3m_vikhr",
        ap = 1,
        damage = { 290, 380 },
        isArmorPiercing = true,
        isCounterAttack = true,
        range = 4,
        destroyDurability = 3,
        iconFile = "sr3m_vikhr_battle",
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        effectList = {
            { id = "bleeding", chance = 0.35 },
        },
        animTable = {
            onAttack = {
                id = "projectile_attack",
                shotNum = 2,
                type = "assaultRifle",
                soundId = "sr3m_9x39_shot",
            },
        },
    },
    {
        id = "kbp_9a91",
        ap = 1,
        damage = { 240, 320 },
        isArmorPiercing = true,
        range = 4,
        destroyDurability = 3,
        iconFile = "kbp_9a91_battle",
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "assault_rifle_tag" },
        animTable = {
            onAttack = { id = "projectile_attack", shotNum = 2, type = "assaultRifle", soundId = "9a91_9x39_shot" },
        },
    },
    {
        id = "kbp_vsk94",
        ap = 2,
        damage = { 500, 640 },
        isArmorPiercing = true,
        isIgnoreCounterAttack = true,
        range = 6,
        destroyDurability = 3,
        iconFile = "kbp_vsk94_battle",
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        animTable = {
            onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = "vsk94_9x39_shot" },
        },
    },
}

-- 4b. Audio Sound Definitions (resolved via custom asset overlay)
local SOUND_ENTRIES = {
    {
        id = "val_mod4_9x39_shot",
        pathFile = "sound/android/weapon/val_mod4_9x39_shot.ogg",
    },
    {
        id = "val_9x39_shot",
        pathFile = "sound/android/weapon/val_9x39_shot.ogg",
    },
    {
        id = "sr3m_9x39_shot",
        pathFile = "sound/android/weapon/sr3m_9x39_shot.ogg",
    },
    {
        id = "9a91_9x39_shot",
        pathFile = "sound/android/weapon/9a91_9x39_shot.ogg",
    },
    {
        id = "vsk94_9x39_shot",
        pathFile = "sound/android/weapon/vsk94_9x39_shot.ogg",
    },
}

-- 5. Crafting Recipes (Workbench)
local RECIPE_ENTRIES = {
    {
        id = "ammo_9x39",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 5,
            sound = "craft",
            spendTime = 10,
            give = {
                { "ammo_9x39", 5, 0 },
            },
            need = {
                { "lead", 15, true },
                { "gunpowder", 8, true },
                { "capsule", 5, true },
                { "scrap_metal", 5, true },
            },
        },
    },
    {
        id = "ammo_9x39_reload",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 2,
            sound = "craft",
            spendTime = 5,
            give = {
                { "ammo_9x39", 1, 0 },
            },
            need = {
                { "shell_9x39", 1, true },
                { "lead", 3, true },
                { "gunpowder", 2, true },
                { "capsule", 1, true },
            },
        },
    },
    {
        id = "as_val_mod4",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 1200,
            sound = "carbuild",
            spendTime = 75,
            give = {
                { "as_val_mod4", 1, 0 },
            },
            need = {
                { "steel", 4, true },
                { "titan", 3, true },
                { "aluminium", 3, true },
                { "screw", 6, true },
                { "coil", 4, true },
                { "weapons_parts", 4, true },
                { "electricity", 3, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = "as_val",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 900,
            sound = "carbuild",
            spendTime = 60,
            give = {
                { "as_val", 1, 0 },
            },
            need = {
                { "steel", 3, true },
                { "titan", 2, true },
                { "screw", 4, true },
                { "coil", 3, true },
                { "weapons_parts", 3, true },
                { "electricity", 2, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = "vss_9x39",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 950,
            sound = "carbuild",
            spendTime = 60,
            give = {
                { "vss_9x39", 1, 0 },
            },
            need = {
                { "steel", 3, true },
                { "titan", 2, true },
                { "plank", 2, true },
                { "screw", 4, true },
                { "coil", 3, true },
                { "weapons_parts", 3, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = "sr3m_vikhr",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 800,
            sound = "carbuild",
            spendTime = 45,
            give = {
                { "sr3m_vikhr", 1, 0 },
            },
            need = {
                { "steel", 2, true },
                { "aluminium", 3, true },
                { "screw", 4, true },
                { "coil", 3, true },
                { "weapons_parts", 3, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = "kbp_9a91",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 650,
            sound = "carbuild",
            spendTime = 35,
            give = { { "kbp_9a91", 1, 0 } },
            need = {
                { "steel", 2, true },
                { "aluminium", 2, true },
                { "screw", 3, true },
                { "coil", 2, true },
                { "weapons_parts", 2, true },
                { "tools_tag", 1 },
            },
        },
    },
    {
        id = "kbp_vsk94",
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 875,
            sound = "carbuild",
            spendTime = 55,
            give = { { "kbp_vsk94", 1, 0 } },
            need = {
                { "steel", 3, true },
                { "titan", 1, true },
                { "aluminium", 2, true },
                { "screw", 4, true },
                { "coil", 3, true },
                { "weapons_parts", 3, true },
                { "tools_tag", 1 },
            },
        },
    },
}

local WORKBENCH_UNLOCKS = {
    { id = "ammo_9x39", benchLevel = 1 },
    { id = "ammo_9x39_reload", benchLevel = 1 },
    { id = "as_val_mod4", benchLevel = 1 },
    { id = "as_val", benchLevel = 1 },
    { id = "vss_9x39", benchLevel = 1 },
    { id = "sr3m_vikhr", benchLevel = 1 },
    { id = "kbp_9a91", benchLevel = 1 },
    { id = "kbp_vsk94", benchLevel = 1 },
}

-- 6. Settlement Specialist Repair Worth
local REPAIR_ENTRIES = {
    { id = "as_val_mod4", itemWorth = 12000 },
    { id = "as_val", itemWorth = 9000 },
    { id = "vss_9x39", itemWorth = 10000 },
    { id = "sr3m_vikhr", itemWorth = 7500 },
    { id = "kbp_9a91", itemWorth = 6200 },
    { id = "kbp_vsk94", itemWorth = 8800 },
}

-- 6b. In-Game Caps Shop & Settlement Trader Shop Stock
local SHOP_ENTRIES = {
    { id = "as_val_mod4", item = { "as_val_mod4", 1 }, textId = { "as_val_mod4", "description" }, needCaps = 1050 },
    { id = "as_val", item = { "as_val", 1 }, textId = { "as_val", "description" }, needCaps = 750 },
    { id = "vss_9x39", item = { "vss_9x39", 1 }, textId = { "vss_9x39", "description" }, needCaps = 850 },
    { id = "sr3m_vikhr", item = { "sr3m_vikhr", 1 }, textId = { "sr3m_vikhr", "description" }, needCaps = 600 },
    { id = "kbp_9a91", item = { "kbp_9a91", 1 }, textId = { "kbp_9a91", "description" }, needCaps = 450 },
    { id = "kbp_vsk94", item = { "kbp_vsk94", 1 }, textId = { "kbp_vsk94", "description" }, needCaps = 700 },
    { id = "ammo_9x39", item = { "ammo_9x39", 40 }, textId = { "ammo_9x39", "description" }, needCaps = 50 },
}

local SHOP_CARD_TEMPLATES = {
    as_val_mod4 = { cardId = "ui_shop_medium_card" },
    as_val = { cardId = "ui_shop_medium_card" },
    vss_9x39 = { cardId = "ui_shop_medium_card" },
    sr3m_vikhr = { cardId = "ui_shop_medium_card" },
    kbp_9a91 = { cardId = "ui_shop_medium_card" },
    kbp_vsk94 = { cardId = "ui_shop_medium_card" },
    ammo_9x39 = { cardId = "ui_shop_small_card" },
}

local SHOP_WEIGHTS = {
    as_val_mod4 = 90,
    as_val = 88,
    vss_9x39 = 86,
    sr3m_vikhr = 84,
    kbp_9a91 = 80,
    kbp_vsk94 = 82,
    ammo_9x39 = 25,
}

local SHOP_BATTLE_IDS = { "as_val_mod4", "as_val", "vss_9x39", "sr3m_vikhr", "kbp_9a91", "kbp_vsk94", "ammo_9x39" }

local TRADER_BUY_ENTRIES = {
    { id = "ammo_9x39", quantity = 300, traderBuyMult = 3 },
    { id = "sr3m_vikhr", quantity = 1, itemWorth = 4500, reputationLevel = 1, traderBuyMult = 2 },
    { id = "as_val", quantity = 1, itemWorth = 5500, reputationLevel = 1, traderBuyMult = 2 },
    { id = "vss_9x39", quantity = 1, itemWorth = 6000, reputationLevel = 1, traderBuyMult = 2 },
    { id = "as_val_mod4", quantity = 1, itemWorth = 7500, reputationLevel = 1, traderBuyMult = 2 },
    { id = "kbp_9a91", quantity = 1, itemWorth = 3800, reputationLevel = 1, traderBuyMult = 2 },
    { id = "kbp_vsk94", quantity = 1, itemWorth = 5300, reputationLevel = 1, traderBuyMult = 2 },
}

local TRADER_PRODUCT_IDS = { "ammo_9x39", "sr3m_vikhr", "as_val", "vss_9x39", "as_val_mod4", "kbp_9a91", "kbp_vsk94" }

-- 7. Localization Pairs (Day R localization modules return {{key, val}, ...})
local SP6_DESCRIPTION = "Subsonic armor-piercing cartridges for rifles chambered in 9x39mm."
local KBP_9A91_DESCRIPTION = "A compact 9x39mm carbine with a folding stock. Fires a two-round armor-piercing burst."
local KBP_VSK94_DESCRIPTION = "A 9x39mm marksman rifle fitted with a suppressor. Fires one armor-piercing round without triggering counterattacks."

local AS_VAL_MOD4_DESCRIPTION = "Modernized 900 RPM 9x39mm special-operations assault rifle with a free-floated M-LOK suppressor shroud, holographic sight, ergonomic foregrip, and 30-round magazine. Silent (ignores counterattacks), shreds heavy armor, deals 25% critical hits, inflicts 45% bleeding, and fires 4-round AP bursts."

local STR_EN = {
    { "ammo_9x39.name", "9x39mm SP-6 Cartridge" },
    { "ammo_9x39.description", SP6_DESCRIPTION },
    { "shell_9x39.name", "9x39mm Shell" },
    { "shell_9x39.description", "Spent 9x39mm steel casing. Can be reloaded at a workbench with lead, gunpowder, and primers." },
    { "ammo_9x39_reload.name", "9x39mm SP-6 Cartridge (Reload)" },
    { "as_val_mod4.name", "AS VAL MOD.4" },
    { "as_val_mod4.description", AS_VAL_MOD4_DESCRIPTION },
    { "as_val.name", "AS Val" },
    { "as_val.description", "Suppressed 9x39mm Russian special-forces assault rifle. Silent (ignores counterattacks), shreds heavy armor, inflicts 35% bleeding, and fires 3-round AP bursts." },
    { "vss_9x39.name", "VSS Vintorez (9x39)" },
    { "vss_9x39.description", "True 9x39mm special sniper rifle with an integral suppressor. Silent (ignores counterattacks), bypasses cover (ignores walls), deals 25% critical hits, and shreds armor at long range." },
    { "sr3m_vikhr.name", "SR-3M Vikhr" },
    { "sr3m_vikhr.description", "Compact 9x39mm special-forces carbine built for aggressive CQB. Supports overwatch counterattacks, shreds armor, and inflicts 35% bleeding." },
    { "kbp_9a91.name", "KBP 9A-91" },
    { "kbp_9a91.description", KBP_9A91_DESCRIPTION },
    { "kbp_vsk94.name", "KBP VSK-94" },
    { "kbp_vsk94.description", KBP_VSK94_DESCRIPTION },
}

local STR_RU = {
    { "ammo_9x39.name", "Патрон 9x39 мм СП-6" },
    { "ammo_9x39.description", "Дозвуковой бронебойный патрон для оружия калибра 9x39 мм." },
    { "shell_9x39.name", "Гильза 9x39 мм" },
    { "shell_9x39.description", "Стреляная гильза 9x39 мм. Можно переснарядить на верстаке со свинцом, порохом и капсюлем." },
    { "ammo_9x39_reload.name", "Патрон 9x39 мм СП-6 (переснаряжение)" },
    { "as_val_mod4.name", "АС «Вал» МОД.4" },
    { "as_val_mod4.description", "Модернизированный бесшумный автомат калибра 9x39 мм (900 выстр./мин) с цевьём M-LOK, голографическим прицелом, тактической рукояткой и магазином на 30 патронов. Игнорирует контратаки, пробивает броню, 25% шанс крита и 45% шанс кровотечения (очередь из 4 выстрелов)." },
    { "as_val.name", "АС «Вал»" },
    { "as_val.description", "Бесшумный автомат калибра 9x39 мм. Не вызывает контратак, пробивает броню и с 35% шансом вызывает кровотечение (очередь из 3 выстрелов)." },
    { "vss_9x39.name", "ВСС «Винторез» (9x39)" },
    { "vss_9x39.description", "Специальная снайперская винтовка 9x39 мм с интегрированным глушителем. Игнорирует контратаки и укрытия, 25% шанс крита, бронебойный огонь на дальней дистанции." },
    { "sr3m_vikhr.name", "СР-3М «Вихрь»" },
    { "sr3m_vikhr.description", "Компактный автомат калибра 9x39 мм для ближнего боя. Выполняет контратаки, пробивает броню и с 35% шансом вызывает кровотечение." },
    { "kbp_9a91.name", "КБП 9А-91" },
    { "kbp_9a91.description", "Компактный автомат калибра 9x39 мм со складным прикладом. Стреляет очередями по два бронебойных патрона." },
    { "kbp_vsk94.name", "КБП ВСК-94" },
    { "kbp_vsk94.description", "Снайперская винтовка калибра 9x39 мм с установленным глушителем. Одиночные бронебойные выстрелы не вызывают контратак." },
}

ModAPI.onModule("lib.items.obj_list.ammo", function(list)
    local out, n = appendUniqueById(list, AMMO_ENTRIES)
    ModAPI.log("arsenal_9x39: injected " .. n .. " caliber(s) into ammo")
    return out
end)

ModAPI.onModule("lib.items.obj_list.component", function(list)
    local out, n = appendUniqueById(list, COMPONENT_ENTRIES)
    ModAPI.log("arsenal_9x39: injected " .. n .. " shell(s) into component")
    return out
end)

ModAPI.onModule("lib.items.obj_list.weapon", function(list)
    local out, n = appendUniqueById(list, WEAPON_ENTRIES)
    ModAPI.log("arsenal_9x39: injected " .. n .. " rifle(s) into weapon")
    return out
end)

ModAPI.onModule("lib.battle.obj_list.weapon_human_list", function(list)
    local out, n = appendUniqueById(list, BATTLE_WEAPON_ENTRIES)
    ModAPI.log("arsenal_9x39: injected " .. n .. " weapon(s) into weapon_human_list")
    return out
end)

ModAPI.onModule("lib.recipe.obj_list.recipe_list", function(list)
    local out, n = appendUniqueById(list, RECIPE_ENTRIES)
    ModAPI.log("arsenal_9x39: injected " .. n .. " recipe(s) into recipe_list")
    return out
end)

ModAPI.onModule("lib.camp.obj_list.camp_bench_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    for _, bench in ipairs(list) do
        if type(bench) == "table" and bench.id == "workbench" and type(bench.recipeList) == "table" then
            local _, n = appendUniqueById(bench.recipeList, WORKBENCH_UNLOCKS)
            ModAPI.log("arsenal_9x39: unlocked " .. n .. " recipe(s) on workbench")
            break
        end
    end
    return list
end)

ModAPI.onModule("lib.base_npc.obj_list.product_repair_list", function(list)
    local out, n = appendUniqueById(list, REPAIR_ENTRIES)
    ModAPI.log("arsenal_9x39: registered " .. n .. " weapon(s) for specialist repair")
    return out
end)

ModAPI.onModule("lib.audio.obj_list.sound_list", function(list)
    local out, n = appendUniqueById(list, SOUND_ENTRIES)
    ModAPI.log("arsenal_9x39: registered " .. n .. " weapon sound(s) in sound_list")
    return out
end)

ModAPI.onModule("lib.loot.obj_list.miniloc_loot_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local injected = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasMilitaryAmmo = false
            local has9x39 = false
            for _, slot in ipairs(entry.itemList) do
                if type(slot) == "table" then
                    for _, drop in ipairs(slot) do
                        if type(drop) == "table" then
                            if drop.id == "ak74_ammo" or drop.id == "mosin_ammo" then
                                hasMilitaryAmmo = true
                            elseif drop.id == "ammo_9x39" then
                                has9x39 = true
                            end
                        end
                    end
                end
            end
            if hasMilitaryAmmo and not has9x39 then
                entry.itemList[#entry.itemList + 1] = {
                    { id = "ammo_9x39", chance = 0.35, quantity = { 4, 10 } },
                }
                injected = injected + 1
            end
        end
    end
    ModAPI.log("arsenal_9x39: injected 9x39mm ammo drops into " .. injected .. " miniloc_loot_list location(s)")
    return list
end)

ModAPI.onModule("lib.lootbox.obj_list.lootbox_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    local injected = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasMilitaryAmmo = false
            local has9x39 = false
            local usesMassSchema = false
            for _, drop in ipairs(entry.itemList) do
                if type(drop) == "table" then
                    if drop.mass ~= nil or type(drop.quantity) == "number" then
                        usesMassSchema = true
                    end
                    if drop.id == "ak74_ammo" or drop.id == "mosin_ammo" then
                        hasMilitaryAmmo = true
                    elseif drop.id == "ammo_9x39" then
                        has9x39 = true
                    end
                end
            end
            if hasMilitaryAmmo and not has9x39 then
                if usesMassSchema then
                    entry.itemList[#entry.itemList + 1] = {
                        id = "ammo_9x39",
                        quantity = 15,
                        chanceText = 0.08,
                        mass = 80,
                    }
                else
                    entry.itemList[#entry.itemList + 1] = {
                        id = "ammo_9x39",
                        chance = 0.35,
                        quantity = { 4, 10 },
                    }
                end
                injected = injected + 1
            end
        end
    end
    ModAPI.log("arsenal_9x39: injected 9x39mm ammo drops into " .. injected .. " lootbox_list entry(s)")
    return list
end)

ModAPI.onModule("lib.shop.obj_list.shop_list", function(list)
    local out, n = appendUniqueById(list, SHOP_ENTRIES)
    ModAPI.log("arsenal_9x39: added " .. n .. " offer(s) to Caps shop_list")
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
    local addedSlots = 0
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
                        addedSlots = addedSlots + 1
                    end
                end
            end
        end
    end
    ModAPI.log("arsenal_9x39: registered " .. addedSlots .. " battle shop slot(s) in shop_config")
    return cfg
end)

ModAPI.onModule("lib.base_npc.obj_list.product_buy_list", function(list)
    local out, n = appendUniqueById(list, TRADER_BUY_ENTRIES)
    ModAPI.log("arsenal_9x39: registered " .. n .. " item(s) in product_buy_list")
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
    ModAPI.log("arsenal_9x39: stocked 9x39mm arsenal at " .. updated .. " settlement trader(s)")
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
    "br", "br_v2",
    "ch", "ch_v2",
    "ch_tr", "ch_tr_v2",
    "de", "de_v2",
    "es", "es_v2",
    "fr", "fr_v2",
    "id", "id_v2",
    "it", "it_v2",
    "ja", "ja_v2",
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
        { id = "ammo_9x39", name = "9x39mm SP-6 Cartridge", desc = SP6_DESCRIPTION },
        { id = "shell_9x39", name = "9x39mm Shell", desc = "Spent 9x39mm steel casing for reloading." },
        { id = "as_val_mod4", name = "AS VAL MOD.4", desc = AS_VAL_MOD4_DESCRIPTION },
        { id = "as_val", name = "AS Val", desc = "Suppressed 9x39mm Russian special-forces assault rifle. Silent (ignores counterattacks), shreds heavy armor, inflicts 35% bleeding, and fires 3-round AP bursts." },
        { id = "vss_9x39", name = "VSS Vintorez (9x39)", desc = "True 9x39mm special sniper rifle with an integral suppressor. Silent (ignores counterattacks), bypasses cover (ignores walls), deals 25% critical hits, and shreds armor at long range." },
        { id = "sr3m_vikhr", name = "SR-3M Vikhr", desc = "Compact 9x39mm special-forces carbine built for aggressive CQB. Supports overwatch counterattacks, shreds armor, and inflicts 35% bleeding." },
        { id = "kbp_9a91", name = "KBP 9A-91", desc = KBP_9A91_DESCRIPTION },
        { id = "kbp_vsk94", name = "KBP VSK-94", desc = KBP_VSK94_DESCRIPTION },
    }
    for _, item in ipairs(itemsMeta) do
        if type(_G.strings[item.id]) == "table" then
            if _G.strings[item.id].name == nil then _G.strings[item.id].name = item.name end
            if _G.strings[item.id].description == nil then _G.strings[item.id].description = item.desc end
        elseif _G.strings[item.id] == nil then
            _G.strings[item.id] = { name = item.name, description = item.desc }
        end
    end
end)

ModAPI.log("arsenal_9x39: initialized SP-6 ammo and six 9x39mm rifles")
