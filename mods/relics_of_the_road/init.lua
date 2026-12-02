-- Relics of the Road (v0.2.1)
-- Site-specific collectible keepsakes for Day R Survival 1.920.1.2+ (ModLoader v3).
-- Adds independent collectible slots without editing vanilla slots or searchBonus.

local ModAPI = (...) or _G.ModAPI
local MOD_ID = "relics_of_the_road"
local lootUi = ModAPI.getFramework and ModAPI.getFramework("dayr_loot_ui_framework", "1.0.0")
ModAPI.log(MOD_ID .. (lootUi and ": loot preview framework active" or ": loot preview framework unavailable; collectible drops remain active"))

local RELIC_DEFS = {
    {
        id = "ror_last_postcard",
        name = "Last Dispatch Postcard",
        description = "Stamped days before the sirens; the return address was crossed out twice and marked Return to Sender.",
        imageFile = "base_ticket",
        weight = 5,
        locations = {
            { id = "post_office", chance = 0.03 },
        },
    },
    {
        id = "ror_readers_ledger",
        name = "EMBA Readers' Ledger",
        description = "A checkout book whose blank margins became a quiet diary between two strangers sheltering after hours.",
        imageFile = "book",
        weight = 180,
        locations = {
            { id = "emba_library", chance = 0.04 },
            { id = "emba_library_lock", chance = 0.04 },
        },
    },
    {
        id = "ror_muster_badge",
        name = "Ufa Muster Badge",
        description = "A stamped garrison pass from Ufa with its shift number worn smooth against someone's coat.",
        imageFile = "hf26_badge",
        weight = 25,
        locations = {
            { id = "ufa_militarybase-3", chance = 0.05 },
        },
    },
    {
        id = "ror_batya_badge",
        name = "Bogatyr Squad Patch",
        description = "A heavy embroidered shield chevron from a lost BEAR recon detachment. The silver thread is frayed at the hem.",
        imageFile = "ror_batya_badge",
        weight = 20,
        locations = {
            { id = "militarybase_1", chance = 0.04 },
            { id = "militarybase_2", chance = 0.04 },
            { id = "militarybase_3", chance = 0.04 },
            { id = "ufa_militarybase-3", chance = 0.05 },
        },
    },
    {
        id = "ror_black_ops_dogtag",
        name = "Unknown Black Operative Dogtag",
        description = "A blackened steel tag ringed in worn crimson rubber, scored with three slash marks and a dot where a serial should be.",
        imageFile = "ror_black_ops_dogtag",
        weight = 35,
        locations = {
            { id = "bunker", chance = 0.03 },
            { id = "bunker1", chance = 0.03 },
            { id = "emba_bunker", chance = 0.03 },
            { id = "emba_bunker1", chance = 0.03 },
            { id = "ufa_militarybase-3", chance = 0.04 },
        },
    },
    {
        id = "ror_black_dossier",
        name = "Redacted State Dossier",
        description = "A water-stained cardboard state folder bound with an elastic band. Most inside pages are inked out, leaving only sector coordinates.",
        imageFile = "ror_black_dossier",
        weight = 220,
        locations = {
            { id = "administration", chance = 0.04 },
            { id = "emba_institute", chance = 0.04 },
            { id = "emba_institute_lock", chance = 0.04 },
            { id = "emba_library", chance = 0.04 },
            { id = "emba_library_lock", chance = 0.04 },
        },
    },
    {
        id = "ror_cipher_cassette",
        name = "Voevoda Field Tape",
        description = "An oxblood micro-spool cassette labeled in faded blue ink. The magnetic ribbon still holds a broken recon report.",
        imageFile = "ror_cipher_cassette",
        weight = 45,
        locations = {
            { id = "radio_shop", chance = 0.04 },
            { id = "emba_radio", chance = 0.04 },
            { id = "emba_radio_lock", chance = 0.04 },
            { id = "emba_radio2", chance = 0.04 },
            { id = "emba_radio2_lock", chance = 0.04 },
            { id = "post_office", chance = 0.04 },
        },
    },
}

local ASSET_MAP = {
    ["image/items/ror_batya_badge.png"] = "mods/" .. MOD_ID .. "/assets/ror_batya_badge.png",
    ["image/items/ror_black_ops_dogtag.png"] = "mods/" .. MOD_ID .. "/assets/ror_black_ops_dogtag.png",
    ["image/items/ror_black_dossier.png"] = "mods/" .. MOD_ID .. "/assets/ror_black_dossier.png",
    ["image/items/ror_cipher_cassette.png"] = "mods/" .. MOD_ID .. "/assets/ror_cipher_cassette.png",
}

local function installAssetFallback()
    if _G.__relics_of_the_road_overlay_installed
        or type(system) ~= "table" or type(system.pathForFile) ~= "function" then
        return
    end
    local pathForFile = system.pathForFile

    local function resolveAsset(filename)
        if type(filename) ~= "string" then return end
        local relative = ASSET_MAP[(filename:gsub("\\", "/"):gsub("^/+", ""))]
        if not relative then return end
        local dirs = { system.DocumentsDirectory, system.ResourceDirectory }
        for i = 1, 2 do
            local dir = dirs[i]
            local full = dir and pathForFile(relative, dir)
            if type(full) == "string" and full ~= "" then
                local file = io.open(full, "rb")
                if file then
                    file:close()
                    return relative, dir, full
                end
            end
        end
    end

    local function isDirectory(value)
        return value ~= nil and (value == system.DocumentsDirectory
            or value == system.ResourceDirectory or value == system.TemporaryDirectory
            or value == system.CachesDirectory or type(value) == "userdata")
    end

    local function wrapImage(original)
        return function(...)
            local count = select("#", ...)
            local args = { ... }
            local index = type(args[1]) == "string" and 1 or 2
            local relative, dir = resolveAsset(args[index])
            if not relative then return original(...) end
            args[index] = relative
            local dirIndex = index + 1
            if not isDirectory(args[dirIndex]) then
                for i = count, dirIndex, -1 do args[i + 1] = args[i] end
                count = count + 1
            end
            args[dirIndex] = dir
            return original(unpack(args, 1, count))
        end
    end

    system.pathForFile = function(filename, baseDir)
        local _, _, full = resolveAsset(filename)
        if full then return full end
        return pathForFile(filename, baseDir)
    end
    if type(display) == "table" then
        if type(display.newImage) == "function" then display.newImage = wrapImage(display.newImage) end
        if type(display.newImageRect) == "function" then display.newImageRect = wrapImage(display.newImageRect) end
    end
    if type(graphics) == "table" and type(graphics.newTexture) == "function" then
        local newTexture = graphics.newTexture
        graphics.newTexture = function(options)
            if type(options) == "table" then
                local relative, dir = resolveAsset(options.filename)
                if relative then
                    local copy = {}
                    for k, v in pairs(options) do copy[k] = v end
                    copy.filename, copy.baseDir = relative, dir
                    return newTexture(copy)
                end
            end
            return newTexture(options)
        end
    end
    _G.__relics_of_the_road_overlay_installed = true
end

if type(ModAPI.registerAssets) == "function" then
    ModAPI.registerAssets(MOD_ID, ASSET_MAP)
else
    installAssetFallback()
end

local englishStrings = {}
local ITEMS = {}
local COLLECTIONS = {}
local TARGET_DROPS = {}
local RELIC_ID_SET = {}

for _, def in ipairs(RELIC_DEFS) do
    RELIC_ID_SET[def.id] = true
    englishStrings[def.id .. ".name"] = def.name
    englishStrings[def.id .. ".description"] = def.description

    ITEMS[#ITEMS + 1] = {
        id = def.id,
        template = "component",
        imageFile = def.imageFile,
        weight = def.weight,
    }

    COLLECTIONS[#COLLECTIONS + 1] = {
        id = def.id,
        tagList = { "old_rare_tag" },
        eventForAccess = {
            needAnywhere = {
                { def.id, 1 },
            },
        },
        eventForUnlock = {
            need = {
                { def.id, 1, false },
            },
        },
    }

    for _, loc in ipairs(def.locations) do
        local specs = TARGET_DROPS[loc.id]
        if not specs then
            specs = {}
            TARGET_DROPS[loc.id] = specs
        end
        specs[#specs + 1] = { id = def.id, chance = loc.chance }
    end
end

-- Populate English and all standard CAR fallback localization tables (avoids
-- hooking absent lib.localization.vi module).
ModAPI.addLocalization({ en = englishStrings })

-- Register collectible items in component list and camp collection list.
ModAPI.appendUniqueById("lib.items.obj_list.component", ITEMS)
ModAPI.registerCollection(COLLECTIONS)

local function hasDropId(itemList, targetItemId)
    for _, slot in ipairs(itemList) do
        if type(slot) == "table" then
            for _, drop in ipairs(slot) do
                if type(drop) == "table" and drop.id == targetItemId then
                    return true
                end
            end
        end
    end
    return false
end

-- Append one rare singleton drop slot at the end of each selected location's itemList.
ModAPI.onModule("lib.loot.obj_list.miniloc_loot_list", function(list)
    if type(list) ~= "table" then
        return list
    end

    local injected, locations = 0, 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.id) == "string" and type(entry.itemList) == "table" then
            local specs = TARGET_DROPS[entry.id]
            if specs then
                local before = injected
                for _, spec in ipairs(specs) do
                    if not hasDropId(entry.itemList, spec.id) then
                        entry.itemList[#entry.itemList + 1] = {
                            { id = spec.id, chance = spec.chance, quantity = { 1, 1 } },
                        }
                        injected = injected + 1
                    end
                end
                if injected > before then locations = locations + 1 end
            end
        end
    end

    ModAPI.log(string.format("%s: added %d collectible slots across %d loot tables", MOD_ID, injected, locations))
    return list
end)

if type(ModAPI.onAreaLoot) == "function" and type(ModAPI.isSandboxMode) == "function" then
    ModAPI.onAreaLoot(function(_, lootList)
        if not ModAPI.isSandboxMode() or ModAPI._sandboxRelicsBoost ~= true or type(lootList) ~= "table" then
            return lootList
        end
        for _, row in ipairs(lootList) do
            if type(row) == "table" and RELIC_ID_SET[row[1]] then
                row[3] = 1.0
                if row.chance ~= nil then row.chance = 1.0 end
                if row.chanceVisual ~= nil then row.chanceVisual = 1.0 end
            end
        end
        return lootList
    end)
end
