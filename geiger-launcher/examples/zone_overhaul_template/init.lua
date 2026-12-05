-- Zone Overhaul Starter Template for ModLoader v4.0 ("Forge Core")
-- Clean-room Lua 5.1 module: contains zero vanilla copyrighted assets or bytecode.

local ZONE_ID = "zone_overhaul_template"
local WINDOW_ID = "zone_overhaul_dashboard"
local HUD_ID = "zone_focus_hud"

-- 1. Register custom virtual Lua modules & filter registries cleanly
ModAPI.registerModule("zone.balance", function()
    return {
        staminaFocusGainOnAttack = 6,
        staminaFocusMax = 100,
        radiationWardPct = 15,
        hpBonusPerFocusPoint = 0.5,
        hardcoreLootFilterEnabled = false,
    }
end)

ModAPI.registerModule("zone.loot_pool", {
    { id = "zone_ration_pack", tier = 1, active = true },
    { id = "zone_filter_cartridge", tier = 2, active = true },
    { id = "zone_deprecated_token", tier = 0, active = false },
})

ModAPI.filterRegistry("zone.loot_pool", function(entry)
    return type(entry) == "table" and entry.active ~= false
end)

local balance = require("zone.balance")

-- 2. Persistent per-save mod state (isolated from vanilla save slots when in sandbox mode)
ModAPI.registerSaveData(ZONE_ID, {
    default = {
        raidsSurvived = 0,
        totalAttacks = 0,
        zoneOverhaulActive = false,
    },
    onLoad = function(data)
        ModAPI.log("[" .. ZONE_ID .. "] Loaded save state: raids=" .. tostring(data.raidsSurvived or 0))
    end,
})

-- 3. Custom character stat with per-hour regen & threshold callbacks
ModAPI.registerStat({
    id = "stamina_focus",
    default = balance.staminaFocusMax,
    min = 0,
    max = balance.staminaFocusMax,
    perHour = 2.5,
    onZero = function()
        ModAPI.log("[" .. ZONE_ID .. "] Focus depleted")
    end,
})

-- 4. Formula overrides via lib.calculate hooks
ModAPI.overrideFormula("hpMax", function(origVal)
    local base = tonumber(origVal) or 100
    local focus = tonumber(ModAPI.getStat("stamina_focus")) or 0
    return math.floor(base + focus * balance.hpBonusPerFocusPoint)
end)

ModAPI.overrideFormula("radiationResist", function(origVal)
    local base = tonumber(origVal) or 0
    return base + balance.radiationWardPct
end)

-- 5. Priority cancellable event listeners
ModAPI.events.on("character:changeStat:pre", function(ctx)
    if ctx.stat == "rad" and tonumber(ctx.delta) and ctx.delta > 0 then
        local focus = tonumber(ModAPI.getStat("stamina_focus")) or 0
        if focus >= 80 then
            -- Dampen incoming radiation spikes while high focus is maintained
            ctx.value = (tonumber(ctx.current) or 0) + math.floor(ctx.delta * 0.75)
        end
    end
end, { priority = 10, id = "zone_rad_dampen" })

ModAPI.events.on("battle:round:begin", function()
    ModAPI.addStat("stamina_focus", 4)
end, { priority = 10, id = "zone_round_focus" })

-- 6. Safe class method wrapping on weapon instances (Solar2D / CAR class system)
ModAPI.wrapClassMethod("battle_weapon", "afterAttack", function(orig, weaponSelf, ...)
    local state = ModAPI.getSaveData(ZONE_ID)
    if state then
        state.totalAttacks = (tonumber(state.totalAttacks) or 0) + 1
    end
    ModAPI.addStat("stamina_focus", balance.staminaFocusGainOnAttack)
    if type(orig) == "function" then
        return orig(weaponSelf, ...)
    end
end)

-- 7. Solar2D HUD widget & interactive in-game overlay window (PC hotkey F7)
if display and display.newGroup then
    ModAPI.registerHudWidget(HUD_ID, {
        hideInMenu = true,
        build = function(group, state)
            local bg = display.newRoundedRect(group, 18, 86, 178, 30, 6)
            bg.anchorX = 0
            bg.anchorY = 0
            bg:setFillColor(0.06, 0.08, 0.11, 0.85)
            bg:setStrokeColor(0.75, 0.58, 0.25, 0.9)
            bg.strokeWidth = 1.5

            local label = display.newText({
                parent = group,
                text = "Focus: 100/100",
                x = 28,
                y = 101,
                font = native.systemFontBold,
                fontSize = 13,
            })
            label.anchorX = 0
            label:setFillColor(0.95, 0.85, 0.55)
            if type(state) == "table" then
                state.label = label
            end
        end,
        update = function(state)
            if type(state) == "table" and state.label then
                local focus = math.floor(tonumber(ModAPI.getStat("stamina_focus")) or 0)
                state.label.text = "Focus: " .. tostring(focus) .. "/" .. tostring(balance.staminaFocusMax)
            end
        end,
    })
end

ModAPI.registerWindow(WINDOW_ID, function(parent)
    if not (display and display.newGroup) then
        return { kind = "headless_window", focus = ModAPI.getStat("stamina_focus") }
    end
    local group = display.newGroup()
    local cx = (display.contentCenterX or 480)
    local cy = (display.contentCenterY or 270)

    local backdrop = display.newRect(group, cx, cy, 420, 230)
    backdrop:setFillColor(0.07, 0.08, 0.10, 0.94)
    backdrop:setStrokeColor(0.80, 0.62, 0.28, 1)
    backdrop.strokeWidth = 2

    local title = display.newText({
        parent = group,
        text = "ZONE OVERHAUL // FORGE CORE v4.0",
        x = cx,
        y = cy - 78,
        font = native.systemFontBold,
        fontSize = 17,
    })
    title:setFillColor(0.92, 0.78, 0.42)

    local state = ModAPI.getSaveData(ZONE_ID) or {}
    local bodyText = string.format(
        "Focus: %d / %d\nTotal Weapon Attacks: %d\nSandbox Mode: %s\n\nPress F7 to toggle this panel.",
        math.floor(tonumber(ModAPI.getStat("stamina_focus")) or 0),
        balance.staminaFocusMax,
        tonumber(state.totalAttacks) or 0,
        ModAPI.isSandboxMode() and "ACTIVE" or "VANILLA"
    )
    local body = display.newText({
        parent = group,
        text = bodyText,
        x = cx,
        y = cy + 6,
        width = 360,
        font = native.systemFont,
        fontSize = 14,
        align = "center",
    })
    body:setFillColor(0.90, 0.92, 0.94)

    if parent and parent.insert then
        parent:insert(group)
    end
    return group
end)

local windowVisible = false
ModAPI.addKeybind("f7", function()
    windowVisible = not windowVisible
    if windowVisible then
        ModAPI.openWindow(WINDOW_ID)
    else
        ModAPI.closeWindow(WINDOW_ID)
    end
end)

-- 8. Optional isolated Sandbox Map (SPT-style custom scenario without touching vanilla saves)
ModAPI.registerSandboxMap({
    id = "zone_sector_zero",
    title = "Sector Zero (Overhaul Starter)",
    description = "Isolated clean-room sandbox scenario demonstrating Forge Core v4.0 world overrides.",
    order = 10,
    hideVanillaWorld = true,
    spawn = { x = 0, y = 0, biome = "forest" },
    cities = {
        { id = "outpost_alpha", name = "Outpost Alpha", x = 180, y = -90, biome = "wasteland" },
        { id = "depot_three", name = "Depot Three", x = -220, y = 140, biome = "city" },
    },
    starterItems = {
        { id = "rag", count = 4 },
    },
    onEnter = function()
        local state = ModAPI.getSaveData(ZONE_ID)
        if state then
            state.zoneOverhaulActive = true
            state.raidsSurvived = (tonumber(state.raidsSurvived) or 0) + 1
        end
        ModAPI.setStat("stamina_focus", balance.staminaFocusMax)
    end,
    onExit = function()
        local state = ModAPI.getSaveData(ZONE_ID)
        if state then
            state.zoneOverhaulActive = false
        end
    end,
})

ModAPI.onGameBoot(function()
    ModAPI.log("[" .. ZONE_ID .. "] Forge Core template active (ModAPI v" .. tostring(ModAPI.version) .. ")")
end)
