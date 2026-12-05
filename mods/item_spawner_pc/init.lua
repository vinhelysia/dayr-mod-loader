-- Offline Item Spawner (PC) v1.1.0
-- Authentic vanilla leather-parchment Quartermaster Supply menu for Day R Survival 1.920.1.2+ on PC (offline saves only).
local ModAPI = (...) or _G.ModAPI
local MOD_ID = "item_spawner_pc"

local platform = (ModAPI and ModAPI.platform)
    or (type(system) == "table" and type(system.getInfo) == "function" and system.getInfo("platform"))
    or "unknown"

if platform == "android" or platform == "ios" then
    if ModAPI and ModAPI.log then
        ModAPI.log(MOD_ID .. ": skipped on mobile platform (" .. tostring(platform) .. ")")
    end
    return
end

local abs, ceil, floor, max, min = math.abs, math.ceil, math.floor, math.max, math.min

local function clamp(v, lo, hi)
    if v < lo then return lo end
    if v > hi then return hi end
    return v
end

local CATEGORY_LIST = {
    { id = "all",        label = "All",       icon = "image/interface/icon/icon_search.png" },
    { id = "weapons",    label = "Weapons",   icon = "image/interface/icon/icon_fight.png" },
    { id = "medicine",   label = "Medicine",  icon = "image/interface/icon/icon_healing.png" },
    { id = "equipment",  label = "Equipment", icon = "image/interface/icon/icon_armor.png" },
    { id = "provisions", label = "Food",      icon = "image/interface/icon/icon_fullness.png" },
    { id = "tools",      label = "Tools",     icon = "image/interface/icon/icon_params.png" },
    { id = "transport",  label = "Vehicles",  icon = "image/interface/icon/icon_car.png" },
    { id = "components", label = "Parts",     icon = "image/interface/icon/icon_lab.png" },
    { id = "quests",     label = "Quests",    icon = "image/interface/icon/icon_quest.png" },
    { id = "currency",   label = "Currency",  icon = "image/interface/icon/icon_star.png" },
    { id = "other",      label = "Other",     icon = "image/interface/icon/icon_route.png" },
}

local CAT_SHORT_TAG = {
    weapons = "WPN",
    medicine = "MED",
    equipment = "GEAR",
    provisions = "FOOD",
    tools = "TOOL",
    transport = "RIDE",
    components = "PART",
    quests = "QST",
    currency = "CURR",
    other = "MISC",
}

local QTY_PRESETS = {
    { label = "x1",   value = 1 },
    { label = "x5",   value = 5 },
    { label = "x10",  value = 10 },
    { label = "x50",  value = 50 },
    { label = "x100", value = 100 },
    { label = "x500", value = 500 },
    { label = "x1K",  value = 1000 },
}

local DEAD_PLACEHOLDER_IDS = {
    premium = true,
    premium_extra = true,
    minepass = true,
    random_item = true,
    crvn26_medal = true,
    abandoned_house = true,
    abandoned_well = true,
    forge_on = true,
    a_workbench = true,
    photo_melt2 = true,
}

local DEAD_EXP_IDS = {
    exp_halloween = true,
    exp_new_year = true,
    exp_new_year26 = true,
    exp_emba = true,
    exp_china = true,
}

local function isDeadPlaceholder(obj)
    if type(obj) ~= "table" then return true end
    if obj.isItemResource == true then return true end
    local id = tostring(obj.id or "")
    if id == "" or DEAD_PLACEHOLDER_IDS[id] or DEAD_EXP_IDS[id] then return true end
    if id:match("^bp_") or id:match("^rep_") or id:match("^ch_chest_exchange_") then return true end
    if id:match("^exp_.*battlepass$") or id:match("^sashaInjured_") then return true end
    if id:match("_armor_explosion$") or id:match("_armor_convert$")
        or id:match("_armor_recoveryAP$") or id:match("_armor_superpower$")
        or id:match("_armor_binoculars$") then
        return true
    end
    return false
end

local function classifyItem(obj)
    if type(obj) ~= "table" then return "other" end
    if obj.isCaps or obj.isCurrency or (type(obj.checkCurrency) == "function" and obj:checkCurrency()) then
        return "currency"
    end
    local id = tostring(obj.id or "")
    if id == "exp" or id == "lvl" or id == "lvl_up" then
        return "currency"
    end
    local t = type(obj.tagTable) == "table" and obj.tagTable or {}
    if t.weapon or t.ammo or t.broken_weapon or t.category_weapon then
        return "weapons"
    end
    if t.medicine_tag then
        return "medicine"
    end
    if t.transport_tag then
        return "transport"
    end
    if type(obj.getEquipSlotId) == "function" then
        local okS, slotId = pcall(obj.getEquipSlotId, obj)
        if okS and slotId == "transport" then
            return "transport"
        end
    end
    if not t.wear and (id:find("^broken_") or id:find("^disassembl")) then
        return "components"
    end
    if (t.category_equipment and not t.weapon and not t.ammo and not t.broken_weapon)
        or t.flashlight_tag or t.backpack then
        return "equipment"
    end
    if t.food or t.cooking_tag then
        return "provisions"
    end
    if (t.category_tools and not t.corpse and not t.category_equipment and not t.category_quest)
        or t.building_tag then
        return "tools"
    end
    if t.category_component and not t.cooking_tag and not t.medicine_tag then
        return "components"
    end
    if t.category_quest and not t.old_rare_tag then
        return "quests"
    end
    return "other"
end

local function humanizeAllyId(allyId)
    local mainTbl = _G.main
    if type(mainTbl) == "table" and type(mainTbl.ally) == "table" and type(mainTbl.ally.get) == "function" then
        local okA, allyObj = pcall(mainTbl.ally.get, mainTbl.ally, allyId)
        if okA and type(allyObj) == "table" and type(allyObj.name) == "string" and allyObj.name ~= "" then
            return allyObj.name
        end
    end
    if type(_G.strings) == "table" then
        local entry = _G.strings[allyId]
        if type(entry) == "table" and type(entry.name) == "string" and entry.name ~= "" then
            return entry.name
        end
    end
    local clean = tostring(allyId or ""):gsub("_", " ")
    return clean:gsub("(%a)([%w']*)", function(a, b) return string.upper(a) .. b end)
end

local function resolveItemName(obj)
    if type(obj) ~= "table" then return "" end
    local id = tostring(obj.id or "")
    local allyId = id:match("^exp_ally_(.+)$")
    if allyId then
        return "Pet: " .. humanizeAllyId(allyId)
    end
    local name = obj.name
    if (type(name) ~= "string" or name == "" or name:match("^<strings%."))
        and type(_G.strings) == "table" and id ~= "" then
        local entry = _G.strings[id]
        if type(entry) == "table" and type(entry.name) == "string" and entry.name ~= "" then
            name = entry.name
        end
    end
    if type(name) ~= "string" or name == "" then
        name = id ~= "" and id or "unknown"
    end
    return name
end

local function resolveItemDesc(obj)
    if type(obj) ~= "table" then return "" end
    local desc = obj.description
    if (type(desc) ~= "string" or desc == "" or desc:match("^<strings%."))
        and type(_G.strings) == "table" and type(obj.id) == "string" then
        local entry = _G.strings[obj.id]
        if type(entry) == "table" and type(entry.description) == "string" then
            desc = entry.description
        end
    end
    if type(desc) ~= "string" then return "" end
    return desc
end

local function resolveItemRank(obj)
    if type(obj) ~= "table" then return 1 end
    local r = tonumber(obj.rank) or tonumber(obj.rare) or tonumber(obj.rarity) or 1
    return clamp(floor(r), 1, 5)
end

local function resolveItemObj(itemOrId)
    if type(itemOrId) == "table" then return itemOrId end
    if type(itemOrId) == "string" and itemOrId ~= "" then
        local mainTbl = _G.main
        if type(mainTbl) == "table" and type(mainTbl.itemlist) == "table" and type(mainTbl.itemlist.get) == "function" then
            local okO, obj = pcall(mainTbl.itemlist.get, mainTbl.itemlist, itemOrId)
            if okO and type(obj) == "table" then return obj end
        end
    end
    return nil
end

local function getInventoryOnlyCount(itemId)
    if type(itemId) ~= "string" or itemId == "" then return 0 end
    local mainTbl = _G.main
    local inv = type(mainTbl) == "table" and mainTbl.inventory or nil
    if type(inv) ~= "table" or type(inv.getItemCount) ~= "function" then return 0 end
    local ok1, q1 = pcall(inv.getItemCount, itemId)
    if ok1 and type(q1) == "number" then return max(0, floor(q1)) end
    local ok2, q2 = pcall(inv.getItemCount, inv, itemId)
    if ok2 and type(q2) == "number" then return max(0, floor(q2)) end
    return 0
end

local function getGroundOnlyCount(itemId)
    if type(itemId) ~= "string" or itemId == "" then return 0 end
    local mainTbl = _G.main
    local inv = type(mainTbl) == "table" and mainTbl.inventory or nil
    if type(inv) ~= "table" or type(inv.getDropCount) ~= "function" then return 0 end
    local ok1, q1 = pcall(inv.getDropCount, itemId)
    if ok1 and type(q1) == "number" then return max(0, floor(q1)) end
    local ok2, q2 = pcall(inv.getDropCount, inv, itemId)
    if ok2 and type(q2) == "number" then return max(0, floor(q2)) end
    return 0
end

local function getOwnedCount(itemOrId)
    local obj = type(itemOrId) == "table" and itemOrId or resolveItemObj(itemOrId)
    local itemId = type(itemOrId) == "string" and itemOrId or (type(obj) == "table" and obj.id or "")
    if type(itemId) ~= "string" or itemId == "" then return 0 end
    local mainTbl = _G.main
    if type(mainTbl) ~= "table" then return 0 end
    if (itemId == "caps" or (obj and obj.isCaps))
        and type(mainTbl.profile) == "table" and type(mainTbl.profile.getCaps) == "function" then
        local okC, c = pcall(mainTbl.profile.getCaps, mainTbl.profile)
        if okC and type(c) == "number" then return max(0, floor(c)) end
    end
    if obj and ((type(obj.checkCurrency) == "function" and obj:checkCurrency()) or obj.isCurrency)
        and type(mainTbl.level) == "table" and type(mainTbl.level.getCurrency) == "function" then
        local okCur, curVal = pcall(mainTbl.level.getCurrency, mainTbl.level, itemId)
        if okCur and type(curVal) == "number" then return max(0, floor(curVal)) end
    end
    if obj and obj.isItemProtect and type(obj.getProtectQuantity) == "function" then
        local okP, pq = pcall(obj.getProtectQuantity, obj)
        if okP and type(pq) == "number" then return max(0, floor(pq)) end
    end
    local allyId = itemId:match("^exp_ally_(.+)$")
    if allyId and type(mainTbl.character) == "table" and type(mainTbl.character.get) == "function" then
        local okAl, allyList = pcall(mainTbl.character.get, mainTbl.character, "allyList")
        if okAl and type(allyList) == "table" then
            for _, a in pairs(allyList) do
                if type(a) == "table" and (a.id == allyId or a.allyId == allyId) then
                    return 1
                end
            end
        end
        return 0
    end
    return getInventoryOnlyCount(itemId) + getGroundOnlyCount(itemId)
end

local function getEquipKind(itemObj)
    if type(itemObj) ~= "table" then return nil, nil end
    local slotId = nil
    if type(itemObj.getEquipSlotId) == "function" then
        local okS, s = pcall(itemObj.getEquipSlotId, itemObj)
        if okS and type(s) == "string" and s ~= "" then
            slotId = s
        end
    end
    local t = type(itemObj.tagTable) == "table" and itemObj.tagTable or {}
    if not slotId and t.wear and t.transport_tag then
        slotId = "transport"
    end
    if slotId and (t.wear or slotId == "transport") then
        return "slot", slotId
    end
    if t.weapon and not t.broken_weapon and not t.ammo then
        return "weapon", "weapon"
    end
    return nil, nil
end

local function isItemEquipped(itemOrId)
    local obj = type(itemOrId) == "table" and itemOrId or resolveItemObj(itemOrId)
    if type(obj) ~= "table" or type(obj.id) ~= "string" then return false end
    local mainTbl = _G.main
    local eq = type(mainTbl) == "table" and mainTbl.equipment or nil
    if type(eq) ~= "table" then return false end
    local kind, slotId = getEquipKind(obj)
    if kind == "slot" and type(eq.getSlotItemId) == "function" then
        local okE, curId = pcall(eq.getSlotItemId, eq, slotId)
        return okE and curId == obj.id
    elseif kind == "weapon" and type(eq.checkWearWeapon) == "function" then
        local okW, worn = pcall(eq.checkWearWeapon, eq, obj.id)
        return okW and worn == true
    end
    return false
end

local function formatCompactCount(n)
    n = floor(tonumber(n) or 0)
    if n >= 1000000 then
        return string.format("%.1fM", n / 1000000)
    elseif n >= 10000 then
        return string.format("%dK", floor(n / 1000))
    end
    return tostring(n)
end

local catalogMemo = {}

local function buildCatalog(showHidden)
    local mainTbl = _G.main
    if type(mainTbl) ~= "table" or type(mainTbl.itemlist) ~= "table" then return {} end
    local all = (type(mainTbl.itemlist.getAll) == "function" and mainTbl.itemlist:getAll())
        or mainTbl.itemlist.table
    if type(all) ~= "table" then return {} end

    local totalRaw = 0
    for _ in pairs(all) do
        totalRaw = totalRaw + 1
    end
    local langTag = (type(_G.strings) == "table" and tostring(_G.strings.language or _G.strings.lang or "")) or ""
    local memoKey = (showHidden and "1:" or "0:") .. tostring(totalRaw) .. ":" .. langTag
    if catalogMemo[memoKey] then
        return catalogMemo[memoKey]
    end

    local out = {}
    for _, obj in pairs(all) do
        if type(obj) == "table" and type(obj.id) == "string" and obj.id ~= "" then
            if showHidden or (not obj.isHideUI and not isDeadPlaceholder(obj)) then
                local name = resolveItemName(obj)
                local idLower = string.lower(obj.id)
                local cat = classifyItem(obj)
                out[#out + 1] = {
                    id = obj.id,
                    name = name,
                    nameLower = string.lower(name),
                    idLower = idLower,
                    desc = resolveItemDesc(obj),
                    category = cat,
                    isDamaged = (cat == "transport" and idLower:find("_damaged$") ~= nil) or false,
                    rank = resolveItemRank(obj),
                    isHidden = obj.isHideUI == true,
                    pos = type(obj.posInList) == "number" and obj.posInList or 999999,
                    obj = obj,
                }
            end
        end
    end
    table.sort(out, function(a, b)
        if a.category == "transport" and b.category == "transport" and a.isDamaged ~= b.isDamaged then
            return not a.isDamaged
        end
        if a.pos ~= b.pos then return a.pos < b.pos end
        if a.nameLower ~= b.nameLower then return a.nameLower < b.nameLower end
        return a.idLower < b.idLower
    end)
    catalogMemo[memoKey] = out
    return out
end

local function filterCatalog(catalog, category, query)
    if type(catalog) ~= "table" then return {} end
    local cat = (type(category) == "string" and category ~= "") and category or "all"
    local q = type(query) == "string" and string.lower(query):gsub("^%s+", ""):gsub("%s+$", "") or ""
    local out = {}
    for _, item in ipairs(catalog) do
        if cat == "all" or item.category == cat then
            if q == "" or item.nameLower:find(q, 1, true) or item.idLower:find(q, 1, true) then
                out[#out + 1] = item
            end
        end
    end
    return out
end

local function paginate(list, page, pageSize)
    local total = type(list) == "table" and #list or 0
    local perPage = max(1, floor(pageSize or 20))
    local totalPages = max(1, ceil(total / perPage))
    local curPage = clamp(floor(page or 1), 1, totalPages)
    local startIdx = (curPage - 1) * perPage + 1
    local endIdx = min(total, startIdx + perPage - 1)
    local slice = {}
    for i = startIdx, endIdx do
        slice[#slice + 1] = list[i]
    end
    return slice, curPage, totalPages, total
end

local function isInOfflineGame()
    local mainTbl = _G.main
    if type(mainTbl) ~= "table" then return false, "not_ready" end
    if type(mainTbl.loading) ~= "table" or type(mainTbl.loading.checkFinish) ~= "function"
        or not mainTbl.loading:checkFinish() then
        return false, "loading"
    end
    if type(mainTbl.character) ~= "table" or type(mainTbl.character.get) ~= "function" then
        return false, "no_character"
    end
    if mainTbl.character:get("online") == true then
        return false, "online"
    end
    if mainTbl.character:get("inventory") == nil then
        return false, "no_save"
    end
    if type(mainTbl.interface) ~= "table" or not mainTbl.interface.isCreated then
        return false, "no_hud"
    end
    if type(mainTbl.cache) == "table" and type(mainTbl.cache.get) == "function" and mainTbl.cache:get("isBattle") == true then
        return false, "battle"
    end
    if type(mainTbl.interface.getObj) == "function" then
        for _, uiId in ipairs({ "main_menu", "loading", "loading_game", "profile", "game_new", "game_new_first", "battle_ui" }) do
            local obj = mainTbl.interface:getObj(uiId)
            if type(obj) == "table" and obj.isOpen then
                return false, "menu"
            end
        end
    end
    return true, "ok"
end

local function getVehicleFuelId(itemObj)
    if type(itemObj) ~= "table" or type(itemObj.events) ~= "table" then return nil end
    local okm = itemObj.events.oneKmTransport
    local need = type(okm) == "table" and okm.need or nil
    if type(need) == "table" and type(need[1]) == "table" and type(need[1][1]) == "string" and need[1][1] ~= "" then
        return need[1][1]
    end
    return nil
end

local function ensureVehicleFuel(mainTbl, itemObj)
    local fuelId = getVehicleFuelId(itemObj)
    if not fuelId then return nil end
    if type(mainTbl) ~= "table" or type(mainTbl.inventory) ~= "table" or type(mainTbl.inventory.add) ~= "function" then
        return nil
    end
    if getInventoryOnlyCount(fuelId) < 50000 then
        pcall(mainTbl.inventory.add, { id = fuelId, quantity = 50000, depreciation = 0 })
        return fuelId
    end
    return nil
end

local function ensureWeaponAmmo(mainTbl, itemObj)
    if type(itemObj) ~= "table" or type(itemObj.ammo) ~= "table" then return nil end
    local ammoId = itemObj.ammo[1]
    local minReq = tonumber(itemObj.ammo[2]) or 1
    if type(ammoId) ~= "string" or ammoId == "" then return nil end
    if type(mainTbl) ~= "table" or type(mainTbl.inventory) ~= "table" or type(mainTbl.inventory.add) ~= "function" then
        return nil
    end
    if getInventoryOnlyCount(ammoId) < minReq then
        local grant = max(30, floor(minReq * 10))
        pcall(mainTbl.inventory.add, { id = ammoId, quantity = grant, depreciation = 0 })
        return ammoId, grant
    end
    return nil
end

local function refreshGameUiAndSave(mainTbl)
    if type(mainTbl) ~= "table" then return end
    if type(mainTbl.equipment) == "table" and type(mainTbl.equipment.updateAll) == "function" then
        pcall(mainTbl.equipment.updateAll, mainTbl.equipment)
    end
    if type(mainTbl.sound) == "table" and type(mainTbl.sound.play) == "function" then
        pcall(mainTbl.sound.play, mainTbl.sound, "click")
    end
    if type(mainTbl.interface) == "table" and type(mainTbl.interface.update) == "function" then
        for _, uiId in ipairs({ "inventory", "droplist", "game_top", "game_bottom", "equipment", "map" }) do
            pcall(function() mainTbl.interface:update(uiId) end)
        end
    end
    if type(mainTbl.game) == "table" and type(mainTbl.game.save) == "function" then
        pcall(function() mainTbl.game:save() end)
    end
end

local function spawnItem(itemObj, quantity)
    local ready, reason = isInOfflineGame()
    if not ready then
        if reason == "online" then
            return false, "Blocked: Offline saves only"
        end
        return false, "Open an offline save first"
    end
    if type(itemObj) ~= "table" or type(itemObj.id) ~= "string" or itemObj.id == "" then
        return false, "Select an item first"
    end
    if isDeadPlaceholder(itemObj) then
        return false, "Internal game token (cannot be used)"
    end
    local qty = floor(tonumber(quantity) or 0)
    if qty < 1 then qty = 1 end
    if qty > 99999999 then qty = 99999999 end

    local mainTbl = _G.main
    local itemName = resolveItemName(itemObj)
    local statusMsg = "Delivered " .. tostring(qty) .. "x " .. itemName
    local allyId = itemObj.id:match("^exp_ally_(.+)$")

    local ok, err = pcall(function()
        if itemObj.id == "exp" then
            if type(mainTbl.level) == "table" and type(mainTbl.level.addExp) == "function" then
                local xpGain = qty * 100
                mainTbl.level:addExp({ expValue = xpGain })
                statusMsg = "Granted +" .. tostring(xpGain) .. " Survivor XP"
            else
                error("level:addExp unavailable")
            end
        elseif itemObj.id == "lvl" or itemObj.id == "lvl_up" then
            if type(mainTbl.level) == "table" and type(mainTbl.level.setLevel) == "function" then
                local curLvl = (type(mainTbl.level.getHeroValue) == "function" and tonumber(mainTbl.level:getHeroValue("level"))) or 1
                local nextLvl = max(1, floor(curLvl + qty))
                mainTbl.level:setLevel(nextLvl)
                statusMsg = "Survivor Level set to " .. tostring(nextLvl)
            else
                error("level:setLevel unavailable")
            end
        elseif allyId then
            if type(mainTbl.ally) ~= "table" then
                error("ally subsystem unavailable")
            end
            local canAdd = type(mainTbl.ally.checkAdd) == "function" and mainTbl.ally:checkAdd({ id = allyId })
            if canAdd and type(mainTbl.ally.add) == "function" then
                mainTbl.ally:add({ id = allyId, level = 1 })
                if qty > 1 and type(mainTbl.ally.addExp) == "function" then
                    pcall(mainTbl.ally.addExp, mainTbl.ally, { id = allyId, allyId = allyId, expValue = (qty - 1) * 100 })
                end
                statusMsg = "Summoned " .. itemName
            elseif type(mainTbl.ally.addExp) == "function" then
                local petXp = qty * 100
                mainTbl.ally:addExp({ id = allyId, allyId = allyId, expValue = petXp })
                statusMsg = "Granted +" .. tostring(petXp) .. " XP to " .. itemName
            else
                error("ally:add unavailable")
            end
        elseif itemObj.isCaps then
            if type(mainTbl.profile) == "table" and type(mainTbl.profile.addCaps) == "function" then
                mainTbl.profile:addCaps(qty)
                if type(mainTbl.profile.save) == "function" then
                    pcall(function() mainTbl.profile:save() end)
                end
                statusMsg = "Delivered +" .. tostring(qty) .. " Caps"
            else
                error("profile:addCaps unavailable")
            end
        elseif (type(itemObj.checkCurrency) == "function" and itemObj:checkCurrency()) or itemObj.isCurrency then
            if type(mainTbl.level) == "table" and type(mainTbl.level.addCurrency) == "function" then
                mainTbl.level:addCurrency(itemObj.id, qty)
            else
                mainTbl.inventory.add({ id = itemObj.id, quantity = qty, depreciation = 0 })
            end
        elseif itemObj.isItemProtect and type(itemObj.addProtectQuantity) == "function" then
            itemObj:addProtectQuantity({ quantity = qty, depreciation = 0 })
            if type(mainTbl.inventory) == "table" and type(mainTbl.inventory.verifyCollectionUnlock) == "function" then
                pcall(mainTbl.inventory.verifyCollectionUnlock, mainTbl.inventory, itemObj)
            end
            statusMsg = "Unlocked " .. tostring(qty) .. "x " .. itemName
        elseif itemObj.alwaysOnDrop and not itemObj.notDrop then
            if type(mainTbl.inventory) == "table" and type(mainTbl.inventory.putItemTo) == "function" then
                mainTbl.inventory.putItemTo({ id = itemObj.id, quantity = qty, depreciation = 0 })
                if type(mainTbl.inventory.verifyCollectionUnlock) == "function" then
                    pcall(mainTbl.inventory.verifyCollectionUnlock, mainTbl.inventory, itemObj)
                end
                statusMsg = "Placed " .. tostring(qty) .. "x " .. itemName .. " on Ground"
            else
                mainTbl.inventory.add({ id = itemObj.id, quantity = qty, depreciation = 0 })
            end
        else
            mainTbl.inventory.add({ id = itemObj.id, quantity = qty, depreciation = 0 })
            local kind, slotId = getEquipKind(itemObj)
            if kind == "slot" and slotId == "transport" then
                local addedFuel = ensureVehicleFuel(mainTbl, itemObj)
                local fuelSuffix = addedFuel and " (+50L Fuel)" or ""
                local eq = mainTbl.equipment
                if type(eq) == "table" and type(eq.wear) == "function" then
                    local canBiome = true
                    if type(eq.checkCanWearBiome) == "function" then
                        local okB, bRes = pcall(eq.checkCanWearBiome, eq, itemObj)
                        if okB and bRes == false then
                            canBiome = false
                        end
                    end
                    if canBiome then
                        pcall(eq.wear, eq, itemObj.id)
                    end
                    if isItemEquipped(itemObj) then
                        statusMsg = "Spawned & Equipped " .. itemName .. fuelSuffix
                    elseif not canBiome then
                        statusMsg = "Spawned " .. itemName .. " • Move to water to equip"
                    else
                        statusMsg = "Delivered " .. tostring(qty) .. "x " .. itemName .. fuelSuffix
                    end
                else
                    statusMsg = "Delivered " .. tostring(qty) .. "x " .. itemName .. fuelSuffix
                end
            end
        end
    end)
    if not ok then
        return false, "Spawn error: " .. tostring(err)
    end

    refreshGameUiAndSave(mainTbl)
    return true, statusMsg
end

local function toggleEquipItem(itemObj)
    local ready, reason = isInOfflineGame()
    if not ready then
        if reason == "online" then
            return false, "Blocked: Offline saves only"
        end
        return false, "Open an offline save first"
    end
    if type(itemObj) ~= "table" or type(itemObj.id) ~= "string" or itemObj.id == "" then
        return false, "Select an item first"
    end
    local kind, slotId = getEquipKind(itemObj)
    if not kind then
        return false, "Item is not equippable"
    end
    local mainTbl = _G.main
    local eq = type(mainTbl) == "table" and mainTbl.equipment or nil
    if type(eq) ~= "table" then
        return false, "Equipment subsystem unavailable"
    end
    local itemName = resolveItemName(itemObj)

    if isItemEquipped(itemObj) then
        if kind == "slot" and type(eq.takeOff) == "function" then
            pcall(eq.takeOff, eq, itemObj.id)
        elseif kind == "weapon" and type(eq.takeOffWeapon) == "function" then
            pcall(eq.takeOffWeapon, eq, itemObj.id)
        end
        refreshGameUiAndSave(mainTbl)
        if isItemEquipped(itemObj) then
            return false, "Cannot unequip " .. itemName .. " on current terrain"
        end
        return true, "Unequipped " .. itemName
    end

    if getInventoryOnlyCount(itemObj.id) < 1 and type(mainTbl.inventory) == "table" and type(mainTbl.inventory.add) == "function" then
        pcall(mainTbl.inventory.add, { id = itemObj.id, quantity = 1, depreciation = 0 })
    end

    if kind == "slot" then
        local fuelNote = ""
        if slotId == "transport" then
            if ensureVehicleFuel(mainTbl, itemObj) then
                fuelNote = " (+50L Fuel)"
            end
            if type(eq.checkCanWearBiome) == "function" then
                local okB, bRes = pcall(eq.checkCanWearBiome, eq, itemObj)
                if okB and bRes == false then
                    refreshGameUiAndSave(mainTbl)
                    return false, itemName .. " requires water tile to equip"
                end
            end
        end
        if type(eq.wear) == "function" then
            pcall(eq.wear, eq, itemObj.id)
        end
        refreshGameUiAndSave(mainTbl)
        if isItemEquipped(itemObj) then
            return true, "Equipped " .. itemName .. fuelNote
        end
        return false, "Cannot equip " .. itemName .. " right now"
    elseif kind == "weapon" then
        local ammoId, ammoQty = ensureWeaponAmmo(mainTbl, itemObj)
        if type(eq.wearWeapon) == "function" then
            pcall(eq.wearWeapon, eq, itemObj.id)
        end
        refreshGameUiAndSave(mainTbl)
        if isItemEquipped(itemObj) then
            local ammoNote = ammoId and (" (+" .. tostring(ammoQty) .. " Ammo)") or ""
            return true, "Equipped " .. itemName .. ammoNote
        end
        return false, "Cannot equip " .. itemName .. " right now"
    end
    return false, "Cannot equip " .. itemName
end

local function computeLayout(sw, sh, swk, shk)
    sw = (type(sw) == "number" and sw > 0) and sw or 1920
    sh = (type(sh) == "number" and sh > 0) and sh or 1080
    swk = (type(swk) == "number" and swk > 0) and swk or min(sw, sh * 16 / 9)
    shk = (type(shk) == "number" and shk > 0) and shk or min(sh, sw * 9 / 16)

    local pad = max(8, shk * 0.020)
    local panelW = clamp(min(sw - pad * 2, swk * 0.95), 680, sw - pad * 2)
    local panelH = clamp(min(sh - pad * 2, shk * 0.94), 460, sh - pad * 2)
    local cx, cy = sw * 0.5, sh * 0.5
    local U = clamp(min(panelW, panelH) / 1080.0, 0.52, 1.25)
    local innerPad = panelH * 0.020
    local topH = panelH * 0.092
    local leftW = panelW * 0.148
    local rightW = panelW * 0.258
    local gridW = panelW - innerPad * 4 - leftW - rightW
    local bodyTop = cy - panelH * 0.5 + topH + innerPad * 1.45
    local bodyBottom = cy + panelH * 0.5 - innerPad * 1.15
    local bodyH = bodyBottom - bodyTop
    local pageBarH = panelH * 0.072
    local gridH = bodyH - pageBarH - innerPad * 0.65

    return {
        sw = sw, sh = sh, swk = swk, shk = shk, U = U,
        cx = cx, cy = cy,
        panelW = panelW, panelH = panelH,
        left = cx - panelW * 0.5, right = cx + panelW * 0.5,
        top = cy - panelH * 0.5, bottom = cy + panelH * 0.5,
        innerPad = innerPad,
        topH = topH,
        leftW = leftW,
        leftX = cx - panelW * 0.5 + innerPad + leftW * 0.5,
        gridW = gridW,
        gridH = gridH,
        gridX = cx - panelW * 0.5 + innerPad * 2 + leftW + gridW * 0.5,
        gridTop = bodyTop,
        pageBarH = pageBarH,
        pageBarY = bodyBottom - pageBarH * 0.5,
        rightW = rightW,
        rightX = cx + panelW * 0.5 - innerPad - rightW * 0.5,
        bodyTop = bodyTop,
        bodyBottom = bodyBottom,
        bodyH = bodyH,
        cols = 5,
        rows = 4,
    }
end

-- ============================================================================
-- Clean-Room Vanilla Day R Sprite & Font Primitives
-- ============================================================================
local fontCache = {}

local function getVanillaFont(ttfName, boldFallback)
    if fontCache[ttfName] then
        return fontCache[ttfName]
    end
    if type(native) == "table" then
        if type(native.newFont) == "function" then
            local ok, f = pcall(native.newFont, ttfName)
            if ok and f then
                fontCache[ttfName] = f
                return f
            end
        end
        return (boldFallback and native.systemFontBold) or native.systemFont or "Arial"
    end
    return "Arial"
end

local function fontTitle() return getVanillaFont("russo_one.ttf", true) end
local function fontMono()  return getVanillaFont("freemono_bold.ttf", true) end
local function fontBody()  return getVanillaFont("freemono.ttf", false) end

local function newVanillaImage(parent, relPath, cx, cy, iw, ih)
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

local function buildVanillaLeatherSheet(parent, cx, cy, sw, sh, U, paperTint, withCorners)
    local paper = newVanillaImage(parent, "image/texture/bg_paper.jpg", cx, cy, sw, sh)
    local pt = paperTint or { 1.0, 0.90, 0.80, 1 }
    if paper then
        paper:setFillColor(pt[1], pt[2], pt[3], pt[4] or 1)
    else
        paper = display.newRect(parent, cx, cy, sw, sh)
        paper:setFillColor(pt[1] * 0.76, pt[2] * 0.72, pt[3] * 0.62, pt[4] or 1)
    end
    paper:addEventListener("touch", function() return true end)
    paper:addEventListener("tap", function() return true end)

    local edgeT = clamp((withCorners == false and 7 or 12) * U, 5, 15)
    local topE = newVanillaImage(parent, "image/texture/edge_leather.png", cx, cy - sh * 0.5 + edgeT * 0.5, sw, edgeT)
    if topE then topE.yScale = -1 end
    newVanillaImage(parent, "image/texture/edge_leather.png", cx, cy + sh * 0.5 - edgeT * 0.5, sw, edgeT)
    local leftE = newVanillaImage(parent, "image/texture/edge_leather.png", cx - sw * 0.5 + edgeT * 0.5, cy, sh, edgeT)
    if leftE then leftE.rotation = 90 end
    local rightE = newVanillaImage(parent, "image/texture/edge_leather.png", cx + sw * 0.5 - edgeT * 0.5, cy, sh, edgeT)
    if rightE then rightE.rotation = -90 end

    if withCorners ~= false then
        local cSz = clamp(38 * U, 24, 46)
        local corners = {
            { -1, -1, 0 }, { 1, -1, 90 }, { 1, 1, 180 }, { -1, 1, -90 }
        }
        for _, c in ipairs(corners) do
            local ci = newVanillaImage(parent, "image/interface/leather_corner.png",
                cx + c[1] * (sw * 0.5 - cSz * 0.42), cy + c[2] * (sh * 0.5 - cSz * 0.42), cSz, cSz)
            if ci then ci.rotation = c[3] end
        end
    end
    return paper
end

local function makeVanillaButton(parent, x, y, w, h, opts)
    opts = opts or {}
    local g = display.newGroup()
    parent:insert(g)
    g.x, g.y = x, y

    local sprite = opts.sprite or "image/interface/buttons/button_gray2_short.png"
    local tint = opts.tint or { 1.0, 0.820, 0.557, 1 }
    local ink = opts.ink or { 0.11, 0.08, 0.04, 1 }
    local bg = newVanillaImage(g, sprite, 0, 0, w, h)
    if bg then
        bg:setFillColor(tint[1], tint[2], tint[3], tint[4] or 1)
    else
        bg = display.newRect(g, 0, 0, w, h)
        bg:setFillColor(tint[1] * 0.72, tint[2] * 0.70, tint[3] * 0.64, tint[4] or 1)
    end

    local textOffsetX = 0
    local availTextW = max(12, w - 10)
    if type(opts.icon) == "string" and opts.icon ~= "" then
        local icSz = floor(min(h * 0.58, w * 0.28))
        local hasLabel = type(opts.label) == "string" and opts.label ~= ""
        local icX = hasLabel and (-w * 0.5 + icSz * 0.78) or 0
        local ic = newVanillaImage(g, opts.icon, icX, 0, icSz, icSz)
        if ic then
            local icCol = opts.iconTint or ink
            ic:setFillColor(icCol[1], icCol[2], icCol[3], icCol[4] or 0.95)
            if type(opts.iconRotation) == "number" then
                ic.rotation = opts.iconRotation
            end
        end
        if hasLabel then
            textOffsetX = icSz * 0.42
            availTextW = max(12, w - icSz - 14)
        end
    end

    local txt = nil
    if type(opts.label) == "string" and opts.label ~= "" then
        local fSize = opts.fontSize or max(11, floor(h * 0.36))
        if #opts.label * fSize * 0.54 > availTextW and not opts.label:find("\n", 1, true) then
            fSize = max(9, floor(availTextW / max(1, #opts.label * 0.56)))
        end
        txt = display.newText({
            parent = g,
            text = opts.label,
            x = textOffsetX,
            y = 0,
            width = availTextW,
            align = opts.align or "center",
            font = opts.font or fontTitle(),
            fontSize = fSize,
        })
        txt:setFillColor(ink[1], ink[2], ink[3], ink[4] or 1)
    end

    local hit = display.newRect(g, 0, 0, w + 4, h + 4)
    hit.isVisible = false
    hit.isHitTestable = true

    local pressing = false
    hit:addEventListener("touch", function(e)
        if e.phase == "began" then
            pressing = true
            bg:setFillColor(tint[1] * 0.78, tint[2] * 0.76, tint[3] * 0.70, tint[4] or 1)
            g.xScale, g.yScale = 0.97, 0.97
            local stg = display.getCurrentStage and display.getCurrentStage()
            if stg and stg.setFocus then pcall(function() stg:setFocus(hit, e.id) end) end
            return true
        elseif pressing then
            if e.phase == "ended" or e.phase == "cancelled" then
                pressing = false
                bg:setFillColor(tint[1], tint[2], tint[3], tint[4] or 1)
                g.xScale, g.yScale = 1.0, 1.0
                local stg = display.getCurrentStage and display.getCurrentStage()
                if stg and stg.setFocus then pcall(function() stg:setFocus(nil, e.id) end) end
                if e.phase == "ended" and type(opts.onTap) == "function" then
                    local okB = true
                    local bnd = hit.contentBounds
                    if type(bnd) == "table" and e.x and e.y then
                        okB = (e.x >= bnd.xMin - 8 and e.x <= bnd.xMax + 8 and e.y >= bnd.yMin - 8 and e.y <= bnd.yMax + 8)
                    end
                    if okB then opts.onTap() end
                end
                return true
            end
        end
        return true
    end)
    hit:addEventListener("tap", function() return true end)
    return g, bg, txt
end

local function createSafeItemIcon(parentGroup, itemObj, boxSize, fallbackLabel)
    local mainTbl = _G.main
    local holder = display.newGroup()
    parentGroup:insert(holder)

    local created = false
    if type(mainTbl) == "table" and type(mainTbl.button) == "table"
        and type(mainTbl.button.createItemIcon) == "function" then
        local ok, icon = pcall(mainTbl.button.createItemIcon, mainTbl.button, {
            parent = holder,
            id = itemObj.id,
            obj = itemObj,
            width = boxSize,
            iconWidth = boxSize * 0.92,
            notBg = true,
            notRare = true,
            notAction = true,
        })
        if ok and type(icon) == "table" then
            pcall(function()
                if icon.parent ~= holder then holder:insert(icon) end
                icon.x, icon.y = 0, 0
            end)
            created = true
        end
    end

    if not created then
        local path = (type(itemObj.getItemIcon) == "function" and itemObj:getItemIcon())
            or itemObj.image
            or ("image/items/" .. tostring(itemObj.imageFile or itemObj.id) .. ".png")
        local baseDir = nil
        if type(mainTbl) == "table" and type(mainTbl.images) == "table"
            and type(mainTbl.images.get) == "function" and mainTbl.images:get(path)
            and type(mainTbl.images.getImagePath) == "function" then
            local okP, p2, d2 = pcall(mainTbl.images.getImagePath, mainTbl.images, path)
            if okP and type(p2) == "string" then
                path, baseDir = p2, d2
            end
        end
        local okImg, img
        if baseDir ~= nil then
            okImg, img = pcall(display.newImage, holder, path, baseDir)
        elseif type(system) == "table" and system.DocumentsDirectory ~= nil then
            okImg, img = pcall(display.newImage, holder, path, system.DocumentsDirectory)
            if not (okImg and type(img) == "table" and (img.width or 0) > 0) then
                if type(img) == "table" and img.removeSelf then pcall(function() img:removeSelf() end) end
                okImg, img = pcall(display.newImage, holder, path, system.ResourceDirectory)
            end
        else
            okImg, img = pcall(display.newImage, holder, path)
        end
        if okImg and type(img) == "table" and (img.width or 0) > 0 and (img.height or 0) > 0 then
            local s = min((boxSize * 0.90) / img.width, (boxSize * 0.90) / img.height)
            img.xScale, img.yScale = s, s
            img.x, img.y = 0, 0
            created = true
        elseif type(img) == "table" and img.removeSelf then
            pcall(function() img:removeSelf() end)
        end
    end

    if not created then
        local fallbackCard = newVanillaImage(holder, "image/interface/bg/slot_bg_ragged.png", 0, 0, boxSize * 0.76, boxSize * 0.76)
        if not fallbackCard then
            local box = display.newRect(holder, 0, 0, boxSize * 0.72, boxSize * 0.72)
            box:setFillColor(0.32, 0.24, 0.15, 0.90)
        end
        local short = string.upper(string.sub(tostring(fallbackLabel or itemObj.id or "?"), 1, 2))
        local lbl = display.newText(holder, short, 0, 0, fontTitle(), max(10, boxSize * 0.28))
        lbl:setFillColor(0.18, 0.12, 0.05)
    end
    return holder
end

-- UI State & Controller
local ui = {
    isOpen = false,
    category = "all",
    query = "",
    showHidden = false,
    page = 1,
    qty = 1,
    selectedItem = nil,
    recent = {},
    catalog = nil,
    filtered = {},
    searchFocused = false,
    statusText = "",
    statusColor = { 0.20, 0.34, 0.08 },
    rootGroup = nil,
    bodyGroup = nil,
    searchField = nil,
    hudGroup = nil,
    hudVisible = false,
    mouseHooked = false,
    rightDown = false,
    backWrapped = false,
}

local destroyMenu
local rebuildBody
local openMenu

local function setStatus(msg, isError)
    ui.statusText = tostring(msg or "")
    if isError then
        ui.statusColor = { 0.62, 0.12, 0.08 }
    else
        ui.statusColor = { 0.16, 0.36, 0.06 }
    end
end

local function pushRecent(itemEntry)
    if not itemEntry then return end
    local nextList = { itemEntry }
    for _, prev in ipairs(ui.recent) do
        if prev.id ~= itemEntry.id and #nextList < 4 then
            nextList[#nextList + 1] = prev
        end
    end
    ui.recent = nextList
end

local function refreshFiltered(resetPage)
    if not ui.catalog then
        ui.catalog = buildCatalog(ui.showHidden)
    end
    ui.filtered = filterCatalog(ui.catalog, ui.category, ui.query)
    if resetPage then ui.page = 1 end
    if not ui.selectedItem and #ui.filtered > 0 then
        ui.selectedItem = ui.filtered[1]
    end
end

local function getOverlayParent()
    if ModAPI and type(ModAPI.getOverlayLayer) == "function" then
        local layer = ModAPI.getOverlayLayer()
        if type(layer) == "table" and layer.insert then return layer end
    end
    if type(display) == "table" and type(display.getCurrentStage) == "function" then
        return display.getCurrentStage()
    end
    return nil
end

local function buildSearchField(topGroup, cx, cy, w, h)
    if type(native) ~= "table" or type(native.newTextField) ~= "function" then return nil end
    local ok, tf = pcall(native.newTextField, cx, cy, w, h)
    if not ok or type(tf) ~= "table" then return nil end
    topGroup:insert(tf)
    tf.text = ui.query or ""
    tf.placeholder = "Search item name or ID..."
    local fObj = fontBody()
    if type(native.newFont) == "function" then
        pcall(function() tf.font = native.newFont(fObj, max(12, floor(h * 0.35))) end)
    end
    pcall(function() tf.hasBackground = false end)
    pcall(function() tf:setTextColor(0.97, 0.92, 0.80) end)
    tf:addEventListener("userInput", function(e)
        if not ui.isOpen then return end
        if e.phase == "began" then
            ui.searchFocused = true
        elseif e.phase == "editing" then
            ui.searchFocused = true
            ui.query = tostring(e.text or "")
            refreshFiltered(true)
            rebuildBody()
        elseif e.phase == "ended" or e.phase == "submitted" then
            ui.searchFocused = false
            ui.query = tostring((e.target and e.target.text) or ui.query or "")
            if e.phase == "submitted" then
                pcall(function() native.setKeyboardFocus(nil) end)
            end
        end
    end)
    return tf
end

local function destroySearchField()
    ui.searchFocused = false
    if ui.searchField then
        local tf = ui.searchField
        ui.searchField = nil
        pcall(function()
            if type(native) == "table" and type(native.setKeyboardFocus) == "function" then
                native.setKeyboardFocus(nil)
            end
        end)
        pcall(function()
            if tf.removeSelf then tf:removeSelf() end
        end)
    end
end

destroyMenu = function()
    destroySearchField()
    ui.isOpen = false
    if ui.rootGroup then
        local g = ui.rootGroup
        ui.rootGroup = nil
        ui.bodyGroup = nil
        pcall(function() if g.removeSelf then g:removeSelf() end end)
    end
end

-- ============================================================================
-- Modular Vanilla 3-Column Sub-Views (Keeps Lua 5.1 Function Locals Compact)
-- ============================================================================
local function buildPcSidebar(body, lay)
    buildVanillaLeatherSheet(body, lay.leftX, (lay.bodyTop + lay.bodyBottom) * 0.5, lay.leftW, lay.bodyH, lay.U,
        { 0.92, 0.80, 0.65, 0.96 }, false)

    local catCount = #CATEGORY_LIST
    local catPad = lay.innerPad * 0.42
    local catH = min(lay.shk * 0.052, (lay.bodyH - catPad * (catCount + 1)) / catCount)

    for i, cat in ipairs(CATEGORY_LIST) do
        local cy = lay.bodyTop + catPad + (i - 0.5) * catH + (i - 1) * catPad
        local active = ui.category == cat.id
        makeVanillaButton(body, lay.leftX, cy, lay.leftW - catPad * 2.2, catH, {
            sprite = "image/interface/buttons/button_gray2_short.png",
            tint = active and { 0.745, 0.749, 0.341, 1 } or { 1.0, 0.820, 0.557, 0.96 },
            ink = { 0.11, 0.08, 0.04, 1 },
            icon = cat.icon,
            iconTint = active and { 0.10, 0.14, 0.04, 0.98 } or { 0.24, 0.16, 0.08, 0.92 },
            label = cat.label,
            align = "left",
            fontSize = max(11, floor(lay.shk * 0.0185)),
            onTap = function()
                ui.category = cat.id
                refreshFiltered(true)
                rebuildBody()
            end,
        })
    end
end

local function buildPcSlotCard(body, lay, itemEntry, cx, cy, cellW, cellH)
    local isSel = ui.selectedItem and ui.selectedItem.id == itemEntry.id
    local rank = itemEntry.rank or resolveItemRank(itemEntry.obj)

    local card = display.newGroup()
    body:insert(card)
    card.x, card.y = cx, cy

    local slotSprite = "image/interface/item_rarity/slot_bg_ragged_r" .. tostring(rank) .. ".png"
    local cardBg = newVanillaImage(card, slotSprite, 0, 0, cellW, cellH)
    if not cardBg then
        cardBg = newVanillaImage(card, "image/interface/bg/slot_bg_ragged.png", 0, 0, cellW, cellH)
    end
    if not cardBg then
        cardBg = display.newRect(card, 0, 0, cellW, cellH)
        cardBg:setFillColor(0.68, 0.56, 0.40, 0.95)
    else
        cardBg.alpha = 0.96
    end

    if rank >= 2 then
        local rarGlow = newVanillaImage(card, "image/interface/item_rarity/item_rar" .. tostring(rank) .. ".png",
            0, -cellH * 0.02, cellW * 0.86, cellH * 0.80)
        if rarGlow then rarGlow.alpha = 0.46 end
    end

    if isSel then
        local qLight = newVanillaImage(card, "image/interface/light/quest_light.png", 0, 0, cellW * 0.96, cellH * 0.96)
        if qLight then qLight.alpha = 0.46 end
        local brFrame = newVanillaImage(card, "image/interface/bg/frame_bright.png", 0, 0, cellW * 1.02, cellH * 1.02)
        if brFrame then brFrame:setFillColor(0.76, 1.0, 0.45, 0.96) end
    end

    local iconSize = floor(min(cellW * 0.82, cellH * 0.72))
    local iconHolder = createSafeItemIcon(card, itemEntry.obj, iconSize, itemEntry.name)
    iconHolder.y = -cellH * 0.02

    local equipped = isItemEquipped(itemEntry.obj)
    local owned = getOwnedCount(itemEntry.obj)
    local isGroundItem = itemEntry.obj and itemEntry.obj.alwaysOnDrop and not itemEntry.obj.notDrop
    local plateH = max(16, floor(cellH * 0.175))
    local plateW = cellW * 0.92
    local plateY = -cellH * 0.5 + plateH * 0.56
    local topPlate = newVanillaImage(card, "image/interface/price_plate.png", 0, plateY, plateW, plateH)
    local topTagText
    if equipped then
        if topPlate then topPlate:setFillColor(0.50, 0.92, 0.34, 0.98) end
        topTagText = "EQUIPPED"
    elseif owned > 0 and isGroundItem then
        if topPlate then topPlate:setFillColor(0.74, 0.86, 0.36, 0.96) end
        topTagText = "CAMP x" .. formatCompactCount(owned)
    elseif owned > 0 then
        if topPlate then topPlate:setFillColor(0.631, 0.867, 0.380, 0.96) end
        topTagText = "OWN x" .. formatCompactCount(owned)
    else
        if topPlate then topPlate:setFillColor(1.0, 0.902, 0.706, 0.92) end
        topTagText = CAT_SHORT_TAG[itemEntry.category] or "ITEM"
    end
    local tagLbl = display.newText({
        parent = card,
        text = topTagText,
        x = 0,
        y = plateY,
        width = plateW - 8,
        align = "center",
        font = fontMono(),
        fontSize = clamp(floor(plateH * 0.58), 9, 13),
    })
    tagLbl:setFillColor(0.10, 0.13, 0.05, 0.98)

    local stripH = max(21, floor(cellH * 0.230))
    local stripY = cellH * 0.5 - stripH * 0.52
    local footBand = display.newRect(card, 0, stripY, cellW * 0.93, stripH)
    footBand:setFillColor(0.09, 0.06, 0.03, isSel and 0.92 or 0.84)

    local labelStr = itemEntry.name
    if #labelStr > 24 then labelStr = string.sub(labelStr, 1, 22) .. ".." end
    local lbl = display.newText({
        parent = card,
        text = labelStr,
        x = 0,
        y = stripY,
        width = cellW * 0.88,
        align = "center",
        font = fontTitle(),
        fontSize = clamp(floor(cellH * 0.098), 9.5, 14),
    })
    if isSel then
        lbl:setFillColor(0.86, 1.0, 0.58, 1)
    else
        lbl:setFillColor(0.97, 0.91, 0.76, 1)
    end

    card:addEventListener("touch", function(e)
        if e.phase == "began" then
            card.xScale, card.yScale = 0.97, 0.97
            return true
        elseif e.phase == "ended" or e.phase == "cancelled" then
            card.xScale, card.yScale = 1.0, 1.0
            if e.phase == "ended" then
                ui.selectedItem = itemEntry
                rebuildBody()
            end
            return true
        end
        return true
    end)
    card:addEventListener("tap", function() return true end)
end

local function buildPcCenterGrid(body, lay, pageItems, curPage, totalPages, totalMatched)
    local topDot = newVanillaImage(body, "image/texture/dotted_line.png", lay.gridX, lay.gridTop - lay.innerPad * 0.28, lay.gridW, max(3, 4 * lay.U))
    if topDot then topDot:setFillColor(0, 0, 0, 0.52) end
    local botDot = newVanillaImage(body, "image/texture/dotted_line.png", lay.gridX, lay.gridTop + lay.gridH + lay.innerPad * 0.22, lay.gridW, max(3, 4 * lay.U))
    if botDot then botDot:setFillColor(0, 0, 0, 0.52) end

    local gridCy = lay.gridTop + lay.gridH * 0.5
    local gridBackdrop = display.newRect(body, lay.gridX, gridCy, lay.gridW, lay.gridH)
    gridBackdrop:setFillColor(0.24, 0.16, 0.08, 0.06)
    pcall(function()
        gridBackdrop.fill.effect = "filter.custom.borderlessCeils"
        gridBackdrop.fill.effect.xNum = lay.cols
        gridBackdrop.fill.effect.yNum = lay.rows
        gridBackdrop.alpha = 0.38
        gridBackdrop.blendMode = "multiply"
    end)

    if #pageItems == 0 then
        local emptyPlate = newVanillaImage(body, "image/interface/bg/name_bg.png", lay.gridX, gridCy, lay.gridW * 0.58, lay.shk * 0.085)
        if emptyPlate then emptyPlate:setFillColor(0.22, 0.14, 0.07, 0.86) end
        local emptyTxt = display.newText({
            parent = body,
            text = "NO MATCHING SUPPLIES",
            x = lay.gridX,
            y = gridCy,
            font = fontTitle(),
            fontSize = max(14, floor(lay.shk * 0.024)),
        })
        emptyTxt:setFillColor(0.96, 0.88, 0.70)
    else
        local gapX = lay.gridW * 0.015
        local gapY = lay.gridH * 0.020
        local cellW = (lay.gridW - gapX * (lay.cols - 1)) / lay.cols
        local cellH = (lay.gridH - gapY * (lay.rows - 1)) / lay.rows
        local gridLeft = lay.gridX - lay.gridW * 0.5

        for idx, itemEntry in ipairs(pageItems) do
            local col = (idx - 1) % lay.cols
            local row = floor((idx - 1) / lay.cols)
            local cx = gridLeft + (col + 0.5) * cellW + col * gapX
            local cy = lay.gridTop + (row + 0.5) * cellH + row * gapY
            buildPcSlotCard(body, lay, itemEntry, cx, cy, cellW, cellH)
        end
    end

    local navW = min(lay.gridW * 0.22, lay.swk * 0.12)
    local navH = lay.pageBarH * 0.86
    local canPrev = curPage > 1
    local canNext = curPage < totalPages

    makeVanillaButton(body, lay.gridX - lay.gridW * 0.5 + navW * 0.5, lay.pageBarY, navW, navH, {
        sprite = "image/interface/buttons/button_gray2_short.png",
        tint = canPrev and { 1.0, 0.820, 0.557, 1 } or { 0.72, 0.66, 0.58, 0.65 },
        ink = { 0.11, 0.08, 0.04, canPrev and 1 or 0.55 },
        icon = "image/interface/arrow/back.png",
        iconRotation = 180,
        label = "PREV",
        fontSize = max(11, floor(lay.shk * 0.0195)),
        onTap = function()
            if ui.page > 1 then
                ui.page = ui.page - 1
                rebuildBody()
            end
        end,
    })

    local pagePlateW = max(180, lay.gridW * 0.44)
    local pagePlate = newVanillaImage(body, "image/interface/bg/currency_bg3.png", lay.gridX, lay.pageBarY, pagePlateW, navH * 0.90)
    if not pagePlate then
        pagePlate = display.newRect(body, lay.gridX, lay.pageBarY, pagePlateW, navH * 0.86)
        pagePlate:setFillColor(0.14, 0.10, 0.05, 0.92)
    end
    local pageTxt = display.newText({
        parent = body,
        text = string.format("PAGE %d / %d  •  %d ITEMS", curPage, totalPages, totalMatched),
        x = lay.gridX,
        y = lay.pageBarY,
        font = fontMono(),
        fontSize = max(11, floor(lay.shk * 0.019)),
    })
    pageTxt:setFillColor(0.96, 0.90, 0.74)

    makeVanillaButton(body, lay.gridX + lay.gridW * 0.5 - navW * 0.5, lay.pageBarY, navW, navH, {
        sprite = "image/interface/buttons/button_gray2_short.png",
        tint = canNext and { 1.0, 0.820, 0.557, 1 } or { 0.72, 0.66, 0.58, 0.65 },
        ink = { 0.11, 0.08, 0.04, canNext and 1 or 0.55 },
        icon = "image/interface/arrow/back.png",
        iconRotation = 0,
        label = "NEXT",
        fontSize = max(11, floor(lay.shk * 0.0195)),
        onTap = function()
            if ui.page < totalPages then
                ui.page = ui.page + 1
                rebuildBody()
            end
        end,
    })
end

local function buildPcInspector(body, lay)
    buildVanillaLeatherSheet(body, lay.rightX, (lay.bodyTop + lay.bodyBottom) * 0.5, lay.rightW, lay.bodyH, lay.U,
        { 0.94, 0.83, 0.69, 0.98 }, false)

    local rPad = lay.rightW * 0.055
    local rInnerW = lay.rightW - rPad * 2
    local curY = lay.bodyTop + rPad * 0.95

    local sel = ui.selectedItem
    if sel then
        local bigSlot = min(lay.shk * 0.118, lay.rightW * 0.38)
        local slotCy = curY + bigSlot * 0.5
        local rank = sel.rank or resolveItemRank(sel.obj)
        local prevFrame = newVanillaImage(body, "image/interface/item_rarity/slot_bg_ragged_r" .. tostring(rank) .. ".png",
            lay.rightX, slotCy, bigSlot, bigSlot)
        if not prevFrame then
            newVanillaImage(body, "image/interface/bg/slot_bg_ragged.png", lay.rightX, slotCy, bigSlot, bigSlot)
        end
        if rank >= 2 then
            local rg = newVanillaImage(body, "image/interface/item_rarity/item_rar" .. tostring(rank) .. ".png",
                lay.rightX, slotCy, bigSlot * 0.88, bigSlot * 0.88)
            if rg then rg.alpha = 0.48 end
        end
        newVanillaImage(body, "image/interface/npc_border.png", lay.rightX, slotCy, bigSlot + 8 * lay.U, bigSlot + 8 * lay.U)
        local ih = createSafeItemIcon(body, sel.obj, bigSlot * 0.86, sel.name)
        ih.x, ih.y = lay.rightX, slotCy
        curY = curY + bigSlot + rPad * 0.60

        local nameBannerH = lay.shk * 0.056
        local nameCy = curY + nameBannerH * 0.5
        local nameRibbon = newVanillaImage(body, "image/interface/bg/name_bg.png", lay.rightX, nameCy, rInnerW, nameBannerH)
        if nameRibbon then nameRibbon:setFillColor(0.22, 0.14, 0.07, 0.90) end
        local nameTxt = display.newText({
            parent = body,
            text = sel.name,
            x = lay.rightX,
            y = nameCy,
            width = rInnerW - 12,
            align = "center",
            font = fontTitle(),
            fontSize = max(12, floor(lay.shk * 0.021)),
        })
        nameTxt:setFillColor(1.0, 0.92, 0.74)
        curY = curY + nameBannerH + rPad * 0.35

        local owned = getOwnedCount(sel.obj)
        local eqSuffix = isItemEquipped(sel.obj) and "  •  EQUIPPED" or ""
        local idBarH = lay.shk * 0.032
        local idCy = curY + idBarH * 0.5
        local idPlate = newVanillaImage(body, "image/interface/bg/currency_bg3.png", lay.rightX, idCy, rInnerW, idBarH)
        if not idPlate then
            idPlate = display.newRect(body, lay.rightX, idCy, rInnerW, idBarH)
            idPlate:setFillColor(0.14, 0.10, 0.05, 0.92)
        end
        local idLabel = "ID: " .. sel.id .. "  •  OWN: " .. tostring(owned) .. eqSuffix
        local idTxt = display.newText({
            parent = body,
            text = idLabel,
            x = lay.rightX,
            y = idCy,
            width = rInnerW - 10,
            align = "center",
            font = fontMono(),
            fontSize = max(9.5, floor(lay.shk * 0.0155)),
        })
        idTxt:setFillColor(0.92, 0.86, 0.68)
        curY = curY + idBarH + rPad * 0.35

        local descStr = sel.desc ~= "" and sel.desc or "Standard issue wasteland supply."
        if #descStr > 150 then descStr = string.sub(descStr, 1, 147) .. "..." end
        local descH = lay.shk * 0.105
        local descTxt = display.newText({
            parent = body,
            text = descStr,
            x = lay.rightX,
            y = curY + descH * 0.5,
            width = rInnerW,
            height = descH,
            align = "center",
            font = fontBody(),
            fontSize = max(10, floor(lay.shk * 0.016)),
        })
        descTxt:setFillColor(0.18, 0.12, 0.06)
        curY = curY + descH + rPad * 0.30
    else
        local hint = display.newText({
            parent = body,
            text = "Select an item",
            x = lay.rightX,
            y = curY + lay.shk * 0.08,
            font = fontTitle(),
            fontSize = max(12, floor(lay.shk * 0.022)),
        })
        hint:setFillColor(0.24, 0.16, 0.08)
        curY = curY + lay.shk * 0.22
    end

    local sep = newVanillaImage(body, "image/texture/dotted_line.png", lay.rightX, max(curY, lay.bodyBottom - lay.shk * 0.315), rInnerW, max(3, 4 * lay.U))
    if sep then sep:setFillColor(0, 0, 0, 0.50) end

    local qtyY = max(curY + lay.shk * 0.020, lay.bodyBottom - lay.shk * 0.292)
    local qtyLbl = display.newText({
        parent = body,
        text = "DELIVERY QTY: x" .. tostring(ui.qty),
        x = lay.rightX,
        y = qtyY,
        font = fontTitle(),
        fontSize = max(12, floor(lay.shk * 0.020)),
    })
    qtyLbl:setFillColor(0.16, 0.10, 0.04)

    local pillGap = rInnerW * 0.024
    local pillW = (rInnerW - pillGap * 3) / 4
    local pillH = lay.shk * 0.043
    local pStartX = lay.rightX - rInnerW * 0.5
    local pRow1Y = qtyY + lay.shk * 0.042
    for i, preset in ipairs(QTY_PRESETS) do
        local col = (i - 1) % 4
        local row = floor((i - 1) / 4)
        local px = pStartX + (col + 0.5) * pillW + col * pillGap
        local py = pRow1Y + row * (pillH + pillGap)
        local active = ui.qty == preset.value
        makeVanillaButton(body, px, py, pillW, pillH, {
            sprite = "image/interface/buttons/button_gray2_short.png",
            tint = active and { 0.745, 0.749, 0.341, 1 } or { 1.0, 0.820, 0.557, 0.96 },
            ink = { 0.11, 0.08, 0.04, 1 },
            label = preset.label,
            fontSize = max(10.5, floor(lay.shk * 0.0175)),
            onTap = function()
                ui.qty = preset.value
                rebuildBody()
            end,
        })
    end

    local pmW = (pillW - pillGap * 0.5) * 0.5
    local pmCenterX = pStartX + 3.5 * pillW + 3 * pillGap
    local pmRowY = pRow1Y + (pillH + pillGap)
    makeVanillaButton(body, pmCenterX - pmW * 0.5 - pillGap * 0.25, pmRowY, pmW, pillH, {
        sprite = "image/interface/buttons/button_gray2_square.png",
        tint = { 0.94, 0.76, 0.50, 0.96 },
        ink = { 0.11, 0.08, 0.04, 1 },
        label = "-",
        fontSize = max(12, floor(lay.shk * 0.021)),
        onTap = function()
            ui.qty = max(1, ui.qty - 1)
            rebuildBody()
        end,
    })
    makeVanillaButton(body, pmCenterX + pmW * 0.5 + pillGap * 0.25, pmRowY, pmW, pillH, {
        sprite = "image/interface/buttons/button_gray2_square.png",
        tint = { 0.94, 0.76, 0.50, 0.96 },
        ink = { 0.11, 0.08, 0.04, 1 },
        label = "+",
        fontSize = max(12, floor(lay.shk * 0.021)),
        onTap = function()
            ui.qty = min(99999999, ui.qty + 1)
            rebuildBody()
        end,
    })

    local spawnBtnY = pmRowY + pillH + lay.shk * 0.036
    local spawnBtnH = lay.shk * 0.060
    local canEquipSel = sel and (getEquipKind(sel.obj) ~= nil) or false
    if canEquipSel then
        local isEq = isItemEquipped(sel.obj)
        local btnGap = rInnerW * 0.032
        local eqW = rInnerW * 0.42
        local spW = rInnerW - eqW - btnGap
        local leftEdge = lay.rightX - rInnerW * 0.5
        makeVanillaButton(body, leftEdge + eqW * 0.5, spawnBtnY, eqW, spawnBtnH, {
            sprite = "image/interface/buttons/button_gray2_short.png",
            tint = isEq and { 0.745, 0.749, 0.341, 1 } or { 1.0, 0.820, 0.557, 1 },
            ink = { 0.11, 0.08, 0.04, 1 },
            label = isEq and "UNEQUIP" or "EQUIP",
            fontSize = max(11, floor(lay.shk * 0.0195)),
            onTap = function()
                local okE, msgE = toggleEquipItem(ui.selectedItem and ui.selectedItem.obj)
                setStatus(msgE, not okE)
                rebuildBody()
            end,
        })
        makeVanillaButton(body, leftEdge + eqW + btnGap + spW * 0.5, spawnBtnY, spW, spawnBtnH, {
            sprite = "image/interface/buttons/button1_green.png",
            tint = { 1, 1, 1, 1 },
            ink = { 0.09, 0.11, 0.04, 1 },
            label = "SPAWN x" .. tostring(ui.qty),
            fontSize = max(11.5, floor(lay.shk * 0.0205)),
            onTap = function()
                local ok, msg = spawnItem(ui.selectedItem and ui.selectedItem.obj, ui.qty)
                setStatus(msg, not ok)
                if ok and ui.selectedItem then
                    pushRecent(ui.selectedItem)
                end
                rebuildBody()
            end,
        })
    else
        makeVanillaButton(body, lay.rightX, spawnBtnY, rInnerW, spawnBtnH, {
            sprite = "image/interface/buttons/button1_green.png",
            tint = { 1, 1, 1, 1 },
            ink = { 0.09, 0.11, 0.04, 1 },
            label = "SPAWN x" .. tostring(ui.qty),
            fontSize = max(13, floor(lay.shk * 0.0235)),
            onTap = function()
                local ok, msg = spawnItem(ui.selectedItem and ui.selectedItem.obj, ui.qty)
                setStatus(msg, not ok)
                if ok and ui.selectedItem then
                    pushRecent(ui.selectedItem)
                end
                rebuildBody()
            end,
        })
    end

    local stY = spawnBtnY + spawnBtnH * 0.5 + lay.shk * 0.022
    local stTxt = display.newText({
        parent = body,
        text = ui.statusText ~= "" and ui.statusText or "Offline mode • Wheel: Page • RMB: Close",
        x = lay.rightX,
        y = stY,
        width = rInnerW,
        align = "center",
        font = fontMono(),
        fontSize = max(9.5, floor(lay.shk * 0.015)),
    })
    stTxt:setFillColor(ui.statusColor[1], ui.statusColor[2], ui.statusColor[3])

    if #ui.recent > 0 then
        local recY = lay.bodyBottom - lay.shk * 0.025
        local slotS = min(lay.shk * 0.042, rInnerW / 5)
        for i, rec in ipairs(ui.recent) do
            local rx = lay.rightX - rInnerW * 0.5 + (i - 0.5) * (slotS + 6)
            local rg = display.newGroup()
            body:insert(rg)
            rg.x, rg.y = rx, recY
            local rRank = rec.rank or resolveItemRank(rec.obj)
            local rbg = newVanillaImage(rg, "image/interface/item_rarity/slot_bg_ragged_r" .. tostring(rRank) .. ".png", 0, 0, slotS, slotS)
            if not rbg then
                rbg = newVanillaImage(rg, "image/interface/bg/slot_bg_ragged.png", 0, 0, slotS, slotS)
            end
            if not rbg then
                rbg = display.newRect(rg, 0, 0, slotS, slotS)
                rbg:setFillColor(0.68, 0.56, 0.40, 0.94)
            end
            createSafeItemIcon(rg, rec.obj, slotS * 0.86, rec.name)
            rg:addEventListener("touch", function(e)
                if e.phase == "ended" then
                    ui.selectedItem = rec
                    rebuildBody()
                end
                return true
            end)
            rg:addEventListener("tap", function() return true end)
        end
    end
end

rebuildBody = function()
    if not ui.isOpen or not ui.rootGroup then return end
    if ui.bodyGroup then
        local old = ui.bodyGroup
        ui.bodyGroup = nil
        pcall(function() if old.removeSelf then old:removeSelf() end end)
    end

    local sw = (_G.SW and _G.SW > 0 and _G.SW) or display.actualContentWidth or 1920
    local sh = (_G.SH and _G.SH > 0 and _G.SH) or display.actualContentHeight or 1080
    local lay = computeLayout(sw, sh, _G.SWK, _G.SHK)
    local body = display.newGroup()
    ui.rootGroup:insert(body)
    ui.bodyGroup = body

    buildPcSidebar(body, lay)
    local pageItems, curPage, totalPages, totalMatched = paginate(ui.filtered, ui.page, lay.cols * lay.rows)
    ui.page = curPage
    buildPcCenterGrid(body, lay, pageItems, curPage, totalPages, totalMatched)
    buildPcInspector(body, lay)
end

openMenu = function()
    local ready, reason = isInOfflineGame()
    if not ready then
        if reason == "online" and ModAPI and ModAPI.log then
            ModAPI.log(MOD_ID .. ": blocked — offline saves only")
        end
        return false
    end
    local parent = getOverlayParent()
    if not parent then return false end

    destroyMenu()
    ui.isOpen = true
    ui.catalog = buildCatalog(ui.showHidden)
    refreshFiltered(false)

    local sw = (_G.SW and _G.SW > 0 and _G.SW) or display.actualContentWidth or 1920
    local sh = (_G.SH and _G.SH > 0 and _G.SH) or display.actualContentHeight or 1080
    local lay = computeLayout(sw, sh, _G.SWK, _G.SHK)

    local root = display.newGroup()
    parent:insert(root)
    ui.rootGroup = root

    local netScrim = newVanillaImage(root, "image/texture/bg_net.jpg", lay.cx, lay.cy, sw * 1.4, sh * 1.4)
    if netScrim then
        netScrim:setFillColor(0.8, 0.8, 0.8, 0.90)
    else
        netScrim = display.newRect(root, lay.cx, lay.cy, sw * 2, sh * 2)
        netScrim:setFillColor(0, 0, 0, 0.66)
    end
    netScrim:addEventListener("touch", function() return true end)
    netScrim:addEventListener("tap", function() return true end)

    buildVanillaLeatherSheet(root, lay.cx, lay.cy, lay.panelW, lay.panelH, lay.U)

    local topY = lay.top + lay.topH * 0.5 + lay.innerPad * 0.55
    local topBarW = lay.panelW - lay.innerPad * 2
    local hdrRibbon = newVanillaImage(root, "image/interface/bg/name_bg.png", lay.cx, topY, topBarW, lay.topH)
    if hdrRibbon then
        hdrRibbon:setFillColor(0.22, 0.14, 0.07, 0.92)
    else
        hdrRibbon = display.newRect(root, lay.cx, topY, topBarW, lay.topH)
        hdrRibbon:setFillColor(0.22, 0.14, 0.07, 0.92)
    end

    local hdrLeft = lay.left + lay.innerPad * 1.6
    local starSz = floor(lay.topH * 0.52)
    local starIc = newVanillaImage(root, "image/interface/icon/icon_star.png", hdrLeft + starSz * 0.5, topY, starSz, starSz)
    if starIc then starIc:setFillColor(0.98, 0.88, 0.56, 0.96) end

    local titleTxt = display.newText({
        parent = root,
        text = "QUARTERMASTER SUPPLY  [F8]",
        x = hdrLeft + starSz + lay.innerPad * 0.45,
        y = topY,
        font = fontTitle(),
        fontSize = max(14, floor(lay.shk * 0.024)),
    })
    pcall(function() titleTxt.anchorX = 0 end)
    titleTxt:setFillColor(1.0, 0.92, 0.74)

    local closeSize = lay.topH * 0.76
    local closeX = lay.right - lay.innerPad * 1.4 - closeSize * 0.5
    local closeGrp = makeVanillaButton(root, closeX, topY, closeSize, closeSize, {
        sprite = "image/interface/buttons/button2.png",
        tint = { 0.82, 0.36, 0.30, 1 },
        onTap = destroyMenu,
    })
    local xGlyph = newVanillaImage(closeGrp, "image/interface/buttons/shop_button2.png", 0, 0, closeSize * 0.58, closeSize * 0.58)
    if not xGlyph then
        local xTxt = display.newText(closeGrp, "X", 0, 0, fontTitle(), max(13, floor(closeSize * 0.46)))
        xTxt:setFillColor(0.98, 0.90, 0.78)
    end

    local hidW = max(110, lay.swk * 0.095)
    local hidX = closeX - closeSize * 0.5 - lay.innerPad * 0.5 - hidW * 0.5
    makeVanillaButton(root, hidX, topY, hidW, closeSize * 0.94, {
        sprite = "image/interface/buttons/button_gray2_short.png",
        tint = ui.showHidden and { 0.745, 0.749, 0.341, 1 } or { 1.0, 0.820, 0.557, 0.95 },
        ink = { 0.11, 0.08, 0.04, 1 },
        icon = ui.showHidden and "image/interface/icon/icon_eye_show.png" or "image/interface/icon/icon_eye_hide.png",
        label = ui.showHidden and "Hidden: ON" or "Hidden: OFF",
        fontSize = max(10, floor(lay.shk * 0.0165)),
        onTap = function()
            ui.showHidden = not ui.showHidden
            ui.catalog = buildCatalog(ui.showHidden)
            refreshFiltered(true)
            openMenu()
        end,
    })

    local clrW = max(72, lay.swk * 0.062)
    local clrX = hidX - hidW * 0.5 - lay.innerPad * 0.42 - clrW * 0.5
    makeVanillaButton(root, clrX, topY, clrW, closeSize * 0.94, {
        sprite = "image/interface/buttons/button_gray2_short.png",
        tint = { 0.96, 0.80, 0.54, 0.96 },
        ink = { 0.11, 0.08, 0.04, 1 },
        icon = "image/interface/icon/icon_clear.png",
        label = "Clear",
        fontSize = max(10.5, floor(lay.shk * 0.0165)),
        onTap = function()
            ui.query = ""
            if ui.searchField then pcall(function() ui.searchField.text = "" end) end
            refreshFiltered(true)
            rebuildBody()
        end,
    })

    local searchRight = clrX - clrW * 0.5 - lay.innerPad * 0.45
    local searchLeft = hdrLeft + starSz + lay.swk * 0.255
    local searchW = max(140, searchRight - searchLeft)
    local searchCX = (searchLeft + searchRight) * 0.5
    local searchH = lay.topH * 0.74
    local searchPlate = newVanillaImage(root, "image/interface/bg/currency_bg3.png", searchCX, topY, searchW, searchH)
    if not searchPlate then
        searchPlate = display.newRect(root, searchCX, topY, searchW, searchH)
        searchPlate:setFillColor(0.10, 0.08, 0.04, 0.94)
    end
    local sIconSz = floor(searchH * 0.54)
    local sIcon = newVanillaImage(root, "image/interface/icon/icon_search.png", searchLeft + sIconSz * 0.82, topY, sIconSz, sIconSz)
    if sIcon then sIcon:setFillColor(0.94, 0.84, 0.58, 0.90) end

    local fieldLeft = searchLeft + sIconSz * 1.70
    local fieldW = max(80, searchRight - fieldLeft - 10)
    ui.searchField = buildSearchField(root, fieldLeft + fieldW * 0.5, topY, fieldW, searchH * 0.82)
    rebuildBody()
    return true
end

local function toggleMenu()
    if ui.isOpen then
        destroyMenu()
    else
        openMenu()
    end
end

local function updateHudButton()
    local ready = isInOfflineGame()
    if not ready then
        if ui.isOpen then destroyMenu() end
        if ui.hudGroup then ui.hudGroup.isVisible = false end
        ui.hudVisible = false
        return
    end
    local parent = getOverlayParent()
    if not parent then return end
    if not ui.hudGroup or ui.hudGroup.removeSelf == nil then
        local swk = (_G.SWK and _G.SWK > 0 and _G.SWK) or 1920
        local shk = (_G.SHK and _G.SHK > 0 and _G.SHK) or 1080
        local left = 0
        if type(display) == "table" and type(display.getSafeAreaInsets) == "function" then
            local okI, _, l2 = pcall(display.getSafeAreaInsets)
            if okI and type(l2) == "number" then left = l2 end
        end
        local bw, bh = max(112, swk * 0.082), max(32, shk * 0.042)
        local g = makeVanillaButton(parent, max(left, 10) + bw * 0.5 + shk * 0.01, shk * 0.135, bw, bh, {
            sprite = "image/interface/buttons/button1.png",
            tint = { 1, 1, 1, 1 },
            ink = { 0.15, 0.10, 0.04, 1 },
            icon = "image/interface/icon/icon_plus.png",
            label = "[F8] SUPPLY",
            fontSize = max(10.5, floor(shk * 0.0155)),
            onTap = toggleMenu,
        })
        ui.hudGroup = g
    end
    ui.hudGroup.isVisible = not ui.isOpen
    ui.hudVisible = ui.hudGroup.isVisible
end

-- Expose pure core helpers + UI toggles for offline verification
_G.__dayr_spawner_pc_api = {
    CATEGORY_LIST = CATEGORY_LIST,
    QTY_PRESETS = QTY_PRESETS,
    classifyItem = classifyItem,
    buildCatalog = buildCatalog,
    filterCatalog = filterCatalog,
    paginate = paginate,
    isInOfflineGame = isInOfflineGame,
    isDeadPlaceholder = isDeadPlaceholder,
    getOwnedCount = getOwnedCount,
    isItemEquipped = isItemEquipped,
    toggleEquipItem = toggleEquipItem,
    spawnItem = spawnItem,
    computeLayout = computeLayout,
    openMenu = openMenu,
    closeMenu = destroyMenu,
    toggleMenu = toggleMenu,
    setCategory = function(catId)
        ui.category = tostring(catId or "all")
        refreshFiltered(true)
        rebuildBody()
    end,
    selectItemById = function(itemId)
        if type(ui.filtered) == "table" then
            for idx, entry in ipairs(ui.filtered) do
                if entry.id == itemId then
                    ui.selectedItem = entry
                    ui.page = floor((idx - 1) / 20) + 1
                    rebuildBody()
                    return true
                end
            end
        end
        return false
    end,
    getUiState = function() return ui end,
}

-- Wrap Escape/Back cleanly so Esc closes our menu instead of opening Settings
local function hookControlModule(modName)
    ModAPI.onModule(modName, function(ctrl)
        if type(ctrl) ~= "table" then return ctrl end
        if type(ctrl.keyDownTable) == "table" then
            for _, k in ipairs({ "escape", "back" }) do
                local orig = ctrl.keyDownTable[k]
                ctrl.keyDownTable[k] = function(...)
                    if ui.isOpen then
                        destroyMenu()
                        return true
                    end
                    if type(orig) == "function" then return orig(...) end
                end
            end
        end
        if type(ctrl.onBackAction) == "function" and not ctrl.__dayrSpawnerPcBackWrapped then
            ctrl.__dayrSpawnerPcBackWrapped = true
            local origBack = ctrl.onBackAction
            ctrl.onBackAction = function(...)
                if ui.isOpen then
                    destroyMenu()
                    return true
                end
                return origBack(...)
            end
        end
        return ctrl
    end)
end

hookControlModule("lib.control._control_master")
hookControlModule("lib.control.control_gpg")

-- Mouse wheel paging + Right-click close gate on Runtime
local function installMouseGate()
    if ui.mouseHooked or type(Runtime) ~= "table" or type(Runtime.addEventListener) ~= "function" then return end
    ui.mouseHooked = true
    local origAdd, origRemove = Runtime.addEventListener, Runtime.removeEventListener
    local wrappers = setmetatable({}, { __mode = "k" })

    local function shouldSuppressGameMouse(event)
        if not ui.isOpen or type(event) ~= "table" then return false end
        return event.type == "scroll" or event.isSecondaryButtonDown == true
    end

    local function onSpawnerMouse(event)
        if not ui.isOpen or type(event) ~= "table" then return false end
        if event.type == "scroll" and type(event.scrollY) == "number" and event.scrollY ~= 0 then
            local _, _, totalPages = paginate(ui.filtered, ui.page, 20)
            if event.scrollY > 0 and ui.page < totalPages then
                ui.page = ui.page + 1
                rebuildBody()
            elseif event.scrollY < 0 and ui.page > 1 then
                ui.page = ui.page - 1
                rebuildBody()
            end
            return true
        end
        if event.isSecondaryButtonDown then
            if not ui.rightDown then
                ui.rightDown = true
                destroyMenu()
                return true
            end
        else
            ui.rightDown = false
        end
        return false
    end

    pcall(function()
        Runtime.addEventListener = function(self, name, listener, ...)
            if self == Runtime and name == "mouse" and listener ~= onSpawnerMouse
                and (type(listener) == "function" or (type(listener) == "table" and type(listener.mouse) == "function")) then
                local orig = listener
                local w = wrappers[orig]
                if not w then
                    w = function(ev)
                        if shouldSuppressGameMouse(ev) then return end
                        if type(orig) == "function" then return orig(ev) end
                        return orig:mouse(ev)
                    end
                    wrappers[orig] = w
                end
                return origAdd(self, name, w, ...)
            end
            return origAdd(self, name, listener, ...)
        end
        if type(origRemove) == "function" then
            Runtime.removeEventListener = function(self, name, listener, ...)
                if self == Runtime and name == "mouse" and wrappers[listener] then
                    local w = wrappers[listener]
                    wrappers[listener] = nil
                    return origRemove(self, name, w, ...)
                end
                return origRemove(self, name, listener, ...)
            end
        end
        origAdd(Runtime, "mouse", onSpawnerMouse)
    end)
end

-- Keybinds: F8 toggle + PageUp/PageDown/Escape while open
if ModAPI and type(ModAPI.addKeybind) == "function" then
    ModAPI.addKeybind("f8", toggleMenu)
end

local function installExtraKeys()
    if type(Runtime) ~= "table" or type(Runtime.addEventListener) ~= "function" or Runtime.__dayrSpawnerPcKeys then
        return
    end
    Runtime.__dayrSpawnerPcKeys = true
    Runtime:addEventListener("key", function(event)
        if type(event) ~= "table" or event.phase ~= "down" then return false end
        local k = string.lower(tostring(event.keyName or ""))
        if k == "f8" and not (ModAPI and ModAPI.addKeybind) then
            toggleMenu()
            return true
        end
        if not ui.isOpen then return false end
        if k == "escape" or k == "back" then
            destroyMenu()
            return true
        end
        if ui.searchFocused then return false end
        local _, _, totalPages = paginate(ui.filtered, ui.page, 20)
        if k == "pagedown" and ui.page < totalPages then
            ui.page = ui.page + 1
            rebuildBody()
            return true
        elseif k == "pageup" and ui.page > 1 then
            ui.page = ui.page - 1
            rebuildBody()
            return true
        end
        return false
    end)
end

ModAPI.onGameBoot(function()
    installMouseGate()
    installExtraKeys()
    updateHudButton()
    if type(timer) == "table" and type(timer.performWithDelay) == "function" then
        timer.performWithDelay(500, updateHudButton, 0)
    end
end)

if ModAPI and ModAPI.log then
    ModAPI.log(MOD_ID .. ": initialized (PC vanilla leather-parchment item spawner, hotkey F8)")
end
