-- Wasteland Caps (Legitimate Offline Caps) v1.0.0
-- Cross-platform progression mod for Day R Survival 1.920.1.2+ (Windows PC & Android Offline).
-- Restores balanced, lore-authentic ways to find, earn, and spend vanilla "caps" across
-- early, mid, and late gameplay without adding custom item IDs (100% save-safe).

local ModAPI = (...) or _G.ModAPI
local MOD_ID = "wasteland_caps"
local MOD_VERSION = "1.0.0"

if not ModAPI or type(ModAPI.onModule) ~= "function" then
    return
end

local floor = math.floor
local max = math.max

local function logInfo(msg)
    if ModAPI and type(ModAPI.log) == "function" then
        ModAPI.log(MOD_ID .. ": " .. tostring(msg))
    end
end

local function roundNum(x)
    if type(_G.math) == "table" and type(_G.math.round) == "function" then
        return _G.math.round(x)
    end
    if x >= 0 then
        return floor(x + 0.5)
    end
    return -floor(-x + 0.5)
end

-- ============================================================================
-- Verified Drop & Reward Configuration (Measured against Day R 1.920.1.2 CAR)
-- Item ID: "caps" in lib.items.obj_list.service (isCaps = true, rank = 5)
-- ============================================================================

local CONFIG = {
    build = "1.920.1.2",

    -- 1. Pre-war bottled drinks (lib.items.obj_list.drink -> events.eat.give)
    drinks = {
        pepsicola = 1,
        eo_lemonade = 2,
    },

    -- 2. Offline Abandoned TV salvage (lib.items.obj_list.service -> ad_tv.events.craft)
    salvageAdTv = {
        spendTime = 10,
        quantity = 20,
    },

    -- 3. Settlement specialist contracts (lib.quest.obj_list.bar_quest_list -> rewardList[1].give)
    questRewardsByDifficulty = {
        [1] = 3,
        [2] = 5,
        [3] = 10,
    },
    questFallbackReward = 5,
}

-- 4. Building search tables (lib.loot.obj_list.miniloc_loot_list)
-- Base chances receive vanilla flashlight searchBonus during lib.search_area:getLootResult.
local MINILOC_CAPS_GROUPS = {
    -- Residential cash drawers & coats
    {
        chance = 0.08,
        quantity = { 1, 3 },
        ids = {
            "house", "house_wooden",
            "emba_house1", "emba_house3", "emba_house5",
        },
    },
    {
        chance = 0.18,
        quantity = { 2, 5 },
        ids = {
            "house_lock", "house_wooden_lock",
            "emba_house1_lock", "emba_house5_lock",
        },
    },

    -- Commercial registers, diners, shops, pharmacies, gas stations & post offices
    {
        chance = 0.16,
        quantity = { 2, 5 },
        ids = {
            "cafe", "cantina", "restaurant", "gastronome",
            "shop", "goods_shop", "pharmacy", "post_office",
            "azs", "atelier", "radio_shop", "hunter_shop", "hunter_shop_hf26",
            "emba_goodshop", "emba_atelier", "emba_gastronome", "emba_gastronome2",
            "emba_pharmacy", "emba_restaurant", "emba_restaurant2", "emba_cantina",
            "emba_radio", "emba_radio2", "emba_azs",
        },
    },
    {
        chance = 0.28,
        quantity = { 3, 8 },
        ids = {
            "cantina_lock", "restaurant_lock", "gastronome_lock",
            "goods_shop_lock", "pharmacy_lock",
            "emba_goodshop_lock", "emba_atelier_lock",
            "emba_gastronome_lock", "emba_gastronome2_lock",
            "emba_pharmacy_lock", "emba_restaurant_lock", "emba_restaurant2_lock",
            "emba_cantina_lock", "emba_radio_lock", "emba_radio2_lock",
        },
    },

    -- Police stations, administration offices & bank vaults
    {
        chance = 0.18,
        quantity = { 2, 6 },
        ids = {
            "militia_small", "militia_1", "militia_2", "militia_3", "militia_4",
        },
    },
    {
        chance = 0.35,
        quantity = { 4, 10 },
        ids = {
            "militia_lock3", "administration",
        },
    },
    {
        chance = 0.55,
        quantity = { 8, 18 },
        ids = {
            "bank", "bank1",
        },
    },

    -- Shelters, military garrisons, bunkers & bandit strongholds
    {
        chance = 0.25,
        quantity = { 4, 10 },
        ids = {
            "bomb_shelter", "bomb_shelter1",
            "militarybase_1", "militarybase_2", "militarybase_3",
            "militarybase_4", "militarybase_5", "militarybase_6",
            "militarybase_7", "militarybase_8", "militarybase_9",
            "base_marauder", "base_marauder_hf26",
            "base_bandit", "bandit_base", "bandit_base_hf26",
        },
    },
    {
        chance = 0.40,
        quantity = { 6, 15 },
        ids = {
            "militarybase_lock2", "ufa_militarybase-3",
            "bunker", "bunker1", "emba_bunker", "emba_bunker1",
            "bandit_base2-1", "bandit_base2-2", "bandit_base2-3", "bandit_base2-4",
        },
    },
    {
        chance = 0.55,
        quantity = { 10, 22 },
        ids = {
            "bandit_base3-1", "bandit_base3-2", "bandit_base3-3",
            "bandit_base3-4", "bandit_base3-5", "bandit_base3-6",
            "bandit_base3-7", "bandit_base3-8", "bandit_base3-9",
        },
    },
}

-- 5. Safes, crates, stashes & combat loot (lib.chest.obj_list.chest_list)
local CHEST_CAPS_GROUPS = {
    -- Tiered safes & weapon safes
    { rare = 0.65, quantity = { 8, 16 }, ids = { "safe1" } },
    { rare = 0.75, quantity = { 15, 30 }, ids = { "safe2" } },
    { rare = 0.90, quantity = { 30, 60 }, ids = { "safe3" } },
    {
        rare = 0.60,
        quantity = { 10, 25 },
        ids = {
            "safe_pistol", "safe_shotgun", "safe_rifle", "safe_ar", "safe_mg",
            "weapon_safe_chest", "ch_safe", "smug_safe", "smug_metaldetector_safe",
        },
    },

    -- Parcels, sealed crates, daily crates & hidden stashes
    { rare = 0.25, quantity = { 2, 5 }, ids = { "post_package" } },
    { rare = 0.35, quantity = { 4, 10 }, ids = { "closed_crate" } },
    { rare = 0.45, quantity = { 8, 18 }, ids = { "weapon_crate" } },
    { rare = 0.40, quantity = { 4, 8 }, ids = { "daily_crate2" } },
    { rare = 0.55, quantity = { 8, 15 }, ids = { "daily_crate3" } },
    { rare = 0.75, quantity = { 12, 25 }, ids = { "daily_crate4" } },
    { rare = 0.45, quantity = { 5, 12 }, ids = { "event_stash_common" } },
    { rare = 0.60, quantity = { 8, 18 }, ids = { "event_stash_bandit" } },
    { rare = 0.65, quantity = { 10, 20 }, ids = { "quest_stash_crate" } },
    { rare = 0.80, quantity = { 15, 30 }, ids = { "polar_fox_stash" } },

    -- Marauders, crazed looters & early-game bandits
    {
        rare = 0.22,
        quantity = { 1, 4 },
        ids = {
            "corpse_marauder", "corpse_marauder2", "corpse_marauder3", "corpse_marauder4",
            "corpse_mad_man", "corpse_mad_man2", "corpse_mad_man3", "corpse_mad_man_small",
            "corpse_bandit_pm", "corpse_bandit_spear", "corpse_bandit_shotgun",
            "corpse_bandit_nagant", "corpse_bandit_izh", "corpse_bandit_crossbow",
            "corpse_bandit_ispear",
        },
    },

    -- Armed raiders & mid/late-game heavy bandits
    {
        rare = 0.35,
        quantity = { 3, 8 },
        ids = {
            "corpse_bandit_grenade", "corpse_bandit_rifle", "corpse_bandit_mosin",
            "corpse_bandit_ar", "corpse_bandit_aks74u", "corpse_bandit_mg",
            "corpse_bandit_ak74", "corpse_bandit_sspear", "corpse_bandit_svt",
            "corpse_bandit_dp", "corpse_bandit_rocket", "corpse_giga_bandit_sspear",
            "corpse_human_reward1", "corpse_human_reward2",
        },
    },

    -- Bosses & miniboss reward chests
    { rare = 0.85, quantity = { 8, 15 }, ids = { "miniboss_1" } },
    { rare = 0.85, quantity = { 10, 20 }, ids = { "corpse_mad_man_boss", "miniboss_2" } },
    { rare = 0.90, quantity = { 14, 26 }, ids = { "miniboss_3" } },
    { rare = 0.95, quantity = { 18, 35 }, ids = { "miniboss_4" } },
    { rare = 1.00, quantity = { 25, 45 }, ids = { "miniboss_5" } },
    { rare = 1.00, quantity = { 30, 60 }, ids = { "miniboss_6" } },
}

local MINILOC_LOOKUP = {}
for _, group in ipairs(MINILOC_CAPS_GROUPS) do
    for _, locId in ipairs(group.ids) do
        MINILOC_LOOKUP[locId] = {
            chance = group.chance,
            min = group.quantity[1],
            max = group.quantity[2],
        }
    end
end

local CHEST_LOOKUP = {}
for _, group in ipairs(CHEST_CAPS_GROUPS) do
    for _, chestId in ipairs(group.ids) do
        CHEST_LOOKUP[chestId] = {
            rare = group.rare,
            min = group.quantity[1],
            max = group.quantity[2],
        }
    end
end

local STATE = {
    version = MOD_VERSION,
    build = CONFIG.build,
    infinitePatchOverridden = false,
    patchedSentinel = nil,
    lootFrameworkActive = false,
    stats = {
        drinksPatched = 0,
        adTvPatched = false,
        minilocPatched = 0,
        chestsPatched = 0,
        questsPatched = 0,
        searchCapsCredited = 0,
    },
}

-- ============================================================================
-- Wallet Integrity: Genuine capsInfo getCaps / spendCaps & Search Loot Bridge
-- ============================================================================

-- Decodes profile.capsInfo using the exact inverse of lib.profile:setCaps:
-- value = { numToCipher(n)[1], numToCode2(numToCipher(n)[2]) }
-- valueOld = { numToCipher((n + 10) * 125)[1], numToCode2(numToCipher((n + 10) * 125)[2]) }
local function decodeCapsFromProfile(profileObj)
    if type(profileObj) ~= "table" or type(profileObj.get) ~= "function" then
        return 0, false
    end
    local m2 = _G.math2
    if type(m2) ~= "table"
        or type(m2.codeToNum2) ~= "function"
        or type(m2.cipherToNum) ~= "function" then
        return 0, false
    end
    local okInfo, capsInfo = pcall(profileObj.get, profileObj, "capsInfo")
    if not okInfo or type(capsInfo) ~= "table" then
        return 0, false
    end
    local val = capsInfo.value
    local valOld = capsInfo.valueOld
    if type(val) ~= "table" or type(valOld) ~= "table" then
        return 0, false
    end
    local c1, c2Raw = val[1], val[2]
    local o1, o2Raw = valOld[1], valOld[2]
    if type(c1) ~= "number" or c2Raw == nil or type(o1) ~= "number" or o2Raw == nil then
        return 0, false
    end
    local c2 = m2.codeToNum2(c2Raw)
    local o2 = m2.codeToNum2(o2Raw)
    if type(c2) ~= "number" or type(o2) ~= "number" then
        return 0, false
    end
    local decoded = roundNum(m2.cipherToNum(c1, c2))
    local decodedOld = roundNum(m2.cipherToNum(o1, o2) / 125 - 10)
    if decoded ~= decodedOld or decoded < 0 then
        return 0, false
    end
    return decoded, true
end

STATE.decodeCapsFromProfile = decodeCapsFromProfile

local function refreshTopCapsHud()
    local mainTbl = _G.main
    if type(mainTbl) == "table"
        and type(mainTbl.interface) == "table"
        and type(mainTbl.interface.update) == "function" then
        pcall(mainTbl.interface.update, mainTbl.interface, "game_top")
    end
end

local function patchProfileModule(prof)
    if type(prof) ~= "table" or prof._wastelandCapsWrapped then
        return prof
    end
    prof._wastelandCapsWrapped = true

    local origGetCaps = prof.getCaps
    local origSpendCaps = prof.spendCaps

    -- Detect whether dayr_patched.car has patch_profile_caps (hardcoded getCaps constant + no-op spendCaps).
    local patchedSentinel = nil
    if type(origGetCaps) == "function" then
        local okProbe, probeVal = pcall(origGetCaps, {
            get = function()
                return nil
            end,
        })
        if okProbe and type(probeVal) == "number" and probeVal > 0 then
            patchedSentinel = probeVal
        end
    end

    if patchedSentinel ~= nil then
        STATE.infinitePatchOverridden = true
        STATE.patchedSentinel = patchedSentinel

        prof.getCaps = function(self)
            local decoded, valid = decodeCapsFromProfile(self)
            if not valid then
                return 0
            end
            if patchedSentinel >= 10000000 and decoded >= patchedSentinel then
                decoded = max(0, decoded - patchedSentinel)
                if type(self.setCaps) == "function" then
                    pcall(self.setCaps, self, decoded)
                end
            end
            return decoded
        end

        prof.spendCaps = function(self, amount)
            local spend = max(0, floor(tonumber(amount) or 0))
            local current = (type(self.getCaps) == "function" and self:getCaps()) or 0
            local remaining = max(0, current - spend)
            if type(self.setCaps) == "function" then
                self:setCaps(remaining)
            end
            if type(self.save) == "function" then
                pcall(self.save, self)
            end
            refreshTopCapsHud()
        end

        logInfo("restored real capsInfo wallet over CAR sentinel (" .. tostring(patchedSentinel) .. ")")
    elseif type(origSpendCaps) == "function" then
        -- Clean CAR: preserve vanilla getCaps/spendCaps and simply ensure HUD refresh on spend.
        prof.spendCaps = function(self, amount)
            local res = origSpendCaps(self, amount)
            refreshTopCapsHud()
            return res
        end
    end

    return prof
end

ModAPI.onModule("lib.profile", patchProfileModule)
if package.loaded["lib.profile"] then
    patchProfileModule(package.loaded["lib.profile"])
end

-- Bridge lib.inventory.putItemTo and lib.inventory.add so "caps" rolled during
-- building searches (lib.search_area:complete) credits main.profile:addCaps(qty)
-- instead of writing a hidden currency entry into droplist/inventory.
local function isCapsPayload(payload)
    if type(payload) ~= "table" then
        return false
    end
    local itemId = payload.id
    if itemId == "caps" then
        return true
    end
    if type(itemId) == "string" and itemId ~= "" then
        local mainTbl = _G.main
        if type(mainTbl) == "table"
            and type(mainTbl.itemlist) == "table"
            and type(mainTbl.itemlist.get) == "function" then
            local okObj, itemObj = pcall(mainTbl.itemlist.get, mainTbl.itemlist, itemId)
            if okObj and type(itemObj) == "table" and itemObj.isCaps == true then
                return true
            end
        end
    end
    return false
end

local function creditCapsFromInventoryCall(payload)
    local qty = floor(tonumber(payload.quantity) or 0)
    if qty <= 0 then
        return true
    end
    local mainTbl = _G.main
    if type(mainTbl) == "table"
        and type(mainTbl.profile) == "table"
        and type(mainTbl.profile.addCaps) == "function" then
        mainTbl.profile:addCaps(qty)
        STATE.stats.searchCapsCredited = STATE.stats.searchCapsCredited + qty
        if type(mainTbl.profile.save) == "function" then
            pcall(mainTbl.profile.save, mainTbl.profile)
        end
        refreshTopCapsHud()
        return true
    end
    return false
end

local function patchInventoryModule(inv)
    if type(inv) ~= "table" or inv._wastelandCapsWrapped then
        return inv
    end
    inv._wastelandCapsWrapped = true

    local origPutItemTo = inv.putItemTo
    if type(origPutItemTo) == "function" then
        inv.putItemTo = function(payload, ...)
            if isCapsPayload(payload) and creditCapsFromInventoryCall(payload) then
                return
            end
            return origPutItemTo(payload, ...)
        end
    end

    local origAdd = inv.add
    if type(origAdd) == "function" then
        inv.add = function(payload, ...)
            if isCapsPayload(payload) and creditCapsFromInventoryCall(payload) then
                return
            end
            return origAdd(payload, ...)
        end
    end

    return inv
end

ModAPI.onModule("lib.inventory", patchInventoryModule)
if package.loaded["lib.inventory"] then
    patchInventoryModule(package.loaded["lib.inventory"])
end

-- ============================================================================
-- Pillar 1: Pre-War Bottled Sodas (lib.items.obj_list.drink)
-- ============================================================================

local function giveListHasItem(giveList, itemId)
    if type(giveList) ~= "table" then
        return false
    end
    for _, row in ipairs(giveList) do
        if type(row) == "table" and (row[1] == itemId or row.id == itemId) then
            return true
        end
    end
    return false
end

local function patchDrinks(list)
    if type(list) ~= "table" then
        return list
    end
    local count = 0
    for _, entry in ipairs(list) do
        local capQty = type(entry) == "table" and CONFIG.drinks[entry.id]
        if capQty and type(entry.events) == "table" and type(entry.events.eat) == "table" then
            local eat = entry.events.eat
            if type(eat.give) ~= "table" then
                eat.give = {}
            end
            if not giveListHasItem(eat.give, "caps") then
                eat.give[#eat.give + 1] = { "caps", capQty, 0 }
                count = count + 1
            end
        end
    end
    STATE.stats.drinksPatched = STATE.stats.drinksPatched + count
    return list
end

ModAPI.onModule("lib.items.obj_list.drink", patchDrinks)
if package.loaded["lib.items.obj_list.drink"] then
    patchDrinks(package.loaded["lib.items.obj_list.drink"])
end

-- ============================================================================
-- Pillar 2: Offline Abandoned TV Salvage (lib.items.obj_list.service -> ad_tv)
-- ============================================================================

local function patchServiceItems(list)
    if type(list) ~= "table" then
        return list
    end
    for _, entry in ipairs(list) do
        if type(entry) == "table" and entry.id == "ad_tv" then
            entry.events = entry.events or {}
            local existingCraft = entry.events.craft
            if not (type(existingCraft) == "table" and giveListHasItem(existingCraft.give, "caps")) then
                entry.events.craft1 = nil
                entry.events.craft = {
                    name = "Scavenge Caps",
                    isGiveWarning = true,
                    sound = "search",
                    spendTime = CONFIG.salvageAdTv.spendTime,
                    need = { { "ad_tv", 1, true } },
                    give = { { "caps", CONFIG.salvageAdTv.quantity, 0 } },
                }
                STATE.stats.adTvPatched = true
            end
        end
    end
    return list
end

ModAPI.onModule("lib.items.obj_list.service", patchServiceItems)
if package.loaded["lib.items.obj_list.service"] then
    patchServiceItems(package.loaded["lib.items.obj_list.service"])
end

-- ============================================================================
-- Pillar 3: Building Scavenging (lib.loot.obj_list.miniloc_loot_list)
-- ============================================================================

local function slotListHasItem(itemList, targetId)
    if type(itemList) ~= "table" then
        return false
    end
    for _, slot in ipairs(itemList) do
        if type(slot) == "table" then
            for _, drop in ipairs(slot) do
                if drop == targetId or (type(drop) == "table" and (drop.id == targetId or drop[1] == targetId)) then
                    return true
                end
            end
        end
    end
    return false
end

local function ensureMinilocCapsFlags(itemList)
    if type(itemList) ~= "table" then
        return
    end
    for _, slot in ipairs(itemList) do
        if type(slot) == "table" then
            for _, drop in ipairs(slot) do
                if type(drop) == "table" and drop.id == "caps" then
                    if drop.notQuantityMult == nil then
                        drop.notQuantityMult = true
                    end
                    if drop.notCheckLevel == nil then
                        drop.notCheckLevel = true
                    end
                end
            end
        end
    end
end

local lootUi = ModAPI.getFramework and ModAPI.getFramework("dayr_loot_ui_framework", "1.0.0")
if lootUi and type(lootUi.addLocationLoot) == "function" then
    STATE.lootFrameworkActive = true
    local fwSpecs = {}
    for _, group in ipairs(MINILOC_CAPS_GROUPS) do
        local locs = {}
        for _, locId in ipairs(group.ids) do
            locs[#locs + 1] = {
                id = locId,
                chance = group.chance,
                quantity = { group.quantity[1], group.quantity[2] },
            }
        end
        fwSpecs[#fwSpecs + 1] = {
            id = "caps",
            locations = locs,
        }
    end
    lootUi.addLocationLoot(MOD_ID, fwSpecs)
end

local function patchMinilocLoot(list)
    if type(list) ~= "table" then
        return list
    end
    local added = 0
    for _, entry in ipairs(list) do
        local spec = type(entry) == "table" and MINILOC_LOOKUP[entry.id]
        if spec and type(entry.itemList) == "table" then
            if not slotListHasItem(entry.itemList, "caps") then
                entry.itemList[#entry.itemList + 1] = {
                    {
                        id = "caps",
                        chance = spec.chance,
                        quantity = { spec.min, spec.max },
                        notQuantityMult = true,
                        notCheckLevel = true,
                    },
                }
                added = added + 1
            else
                ensureMinilocCapsFlags(entry.itemList)
            end
        end
    end
    if added > 0 then
        STATE.stats.minilocPatched = STATE.stats.minilocPatched + added
    elseif STATE.lootFrameworkActive and STATE.stats.minilocPatched == 0 then
        local present = 0
        for _, entry in ipairs(list) do
            if type(entry) == "table" and MINILOC_LOOKUP[entry.id] and slotListHasItem(entry.itemList, "caps") then
                present = present + 1
            end
        end
        STATE.stats.minilocPatched = present
    end
    return list
end

ModAPI.onModule("lib.loot.obj_list.miniloc_loot_list", patchMinilocLoot)
if package.loaded["lib.loot.obj_list.miniloc_loot_list"] then
    patchMinilocLoot(package.loaded["lib.loot.obj_list.miniloc_loot_list"])
end

-- ============================================================================
-- Pillar 4: Safes, Crates, Stashes & Bandit/Boss Loot (lib.chest.obj_list.chest_list)
-- ============================================================================

local function patchChestList(list)
    if type(list) ~= "table" then
        return list
    end
    local count = 0
    for _, entry in ipairs(list) do
        local spec = type(entry) == "table" and CHEST_LOOKUP[entry.id]
        if spec and type(entry.itemList) == "table" then
            if not slotListHasItem(entry.itemList, "caps") then
                entry.itemList[#entry.itemList + 1] = {
                    {
                        id = "caps",
                        rare = spec.rare,
                        quantity = { spec.min, spec.max },
                        notQuantityMult = true,
                        notCheckLevel = true,
                    },
                }
                count = count + 1
            end
        end
    end
    STATE.stats.chestsPatched = STATE.stats.chestsPatched + count
    return list
end

ModAPI.onModule("lib.chest.obj_list.chest_list", patchChestList)
if package.loaded["lib.chest.obj_list.chest_list"] then
    patchChestList(package.loaded["lib.chest.obj_list.chest_list"])
end

-- ============================================================================
-- Pillar 5: Settlement Specialist Quests (lib.quest.obj_list.bar_quest_list)
-- ============================================================================

local function patchBarQuests(list)
    if type(list) ~= "table" then
        return list
    end
    local count = 0
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.rewardList) == "table" then
            local reward = entry.rewardList[1]
            if type(reward) == "table" then
                if type(reward.give) ~= "table" then
                    reward.give = {}
                end
                if not giveListHasItem(reward.give, "caps") then
                    local diff = floor(tonumber(entry.difficulty) or 2)
                    local capsAmt = CONFIG.questRewardsByDifficulty[diff]
                    if not capsAmt then
                        capsAmt = diff >= 3 and CONFIG.questRewardsByDifficulty[3] or CONFIG.questFallbackReward
                    end
                    reward.give[#reward.give + 1] = { "caps", capsAmt }
                    count = count + 1
                end
            end
        end
    end
    STATE.stats.questsPatched = STATE.stats.questsPatched + count
    return list
end

ModAPI.onModule("lib.quest.obj_list.bar_quest_list", patchBarQuests)
if package.loaded["lib.quest.obj_list.bar_quest_list"] then
    patchBarQuests(package.loaded["lib.quest.obj_list.bar_quest_list"])
end

_G.WastelandCaps = STATE
logInfo("initialized v" .. MOD_VERSION .. (STATE.lootFrameworkActive and " (loot UI framework active)" or " (standalone)"))
