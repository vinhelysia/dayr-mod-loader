-- AK-50 & Shared .50 BMG M21 v1.5.1 (Rebalanced Anti-Materiel Rifle + Tactical Folding Bipod + Unified .50 BMG)
-- Compatible with Day R Survival 1.920.1.2+ on Windows PC & Android (ModLoader v2/v3/v4)
-- Shares ammo_50_bmg_m21, shell_50_bmg_m21, ammo_50_bmg_m21_reload, and _G.__dayr50CalBipod seamlessly with nato_us_arsenal.
local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local unpack = table.unpack or unpack

local MOD_ID = "ak50_m21"
local RIFLE_ID = "ak50_m21_rifle"
local AMMO_ID = "ammo_50_bmg_m21"
local SHELL_ID = "shell_50_bmg_m21"
local AMMO_RELOAD_ID = "ammo_50_bmg_m21_reload"
local BATTLE_ICON = "ak50_m21_battle"
local AMMO_BENCH_LEVEL = 4
local RIFLE_BENCH_LEVEL = 4
local SHOT_SOUND_ID = "ak50_m21_shot"
local SHOT_SOUND_PATH = "sound/android/weapon/" .. SHOT_SOUND_ID .. ".ogg"

-- Universal PC + Android Custom Asset Overlay (DocumentsDirectory first for Android, ResourceDirectory second for PC)
local ASSET_MAP = {
    ["image/items/" .. RIFLE_ID .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. RIFLE_ID .. ".png",
    ["image/items/" .. AMMO_ID .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. AMMO_ID .. ".png",
    ["image/items/" .. SHELL_ID .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. SHELL_ID .. ".png",
    ["image/battle/weapon_icon/" .. BATTLE_ICON .. ".png"] = "mods/" .. MOD_ID .. "/assets/" .. BATTLE_ICON .. ".png",
    [SHOT_SOUND_PATH] = "mods/" .. MOD_ID .. "/sounds/" .. SHOT_SOUND_ID .. ".ogg",
}

local function normalizeAssetPath(p)
    if type(p) ~= "string" then
        return nil
    end
    return (p:gsub("\\", "/"):gsub("^/+", ""))
end

local function installAssetOverlay()
    if _G.dayrAk50M21IconsInstalled then
        return
    end
    if type(system) ~= "table" or type(system.pathForFile) ~= "function" then
        return
    end
    _G.dayrAk50M21IconsInstalled = true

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
        local callArgs = { ... }
        local fnIdx = type(callArgs[1]) == "string" and 1 or (n >= 2 and type(callArgs[2]) == "string" and 2 or nil)
        if fnIdx then
            local rel, dir = resolveAsset(callArgs[fnIdx])
            if rel then
                callArgs[fnIdx] = rel
                local dirIdx = fnIdx + 1
                if isDirToken(callArgs[dirIdx]) then
                    callArgs[dirIdx] = dir
                else
                    for i = n, dirIdx, -1 do
                        callArgs[i + 1] = callArgs[i]
                    end
                    callArgs[dirIdx] = dir
                    n = n + 1
                end
            end
        end
        return origFn(unpack(callArgs, 1, n))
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

-- ============================================================================
-- Shared Idempotent .50 BMG Tactical Bipod System (_G.__dayr50CalBipod)
-- Identical across ak50_m21 and nato_us_arsenal:
--   * Offhand (bipod folded): -35% hit chance (+0.35 missChance), normal movement.
--   * Bipod deployed: normal hit chance (0 penalty), movement locked (speed = 0).
--   * Firing on bipod locks folding until the unit's next round to prevent exploit.
-- ============================================================================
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

    -- 1. Accuracy & Movement Hooks (lib.battle.method.unit_method)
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

    -- 2. Round Start & Move Selection Guard (lib.battle.unit.unit_action)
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

    -- 3. Post-Shot Same-Turn Lock (lib.battle.unit.unit_attack)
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

    -- 4. Battle HUD Widget & Keyboard Shortcut [B] (lib.interface.battle.ui_battle)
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

installShared50CalBipodSystem(ModAPI, { RIFLE_ID })

-- ============================================================================
-- Unified .50 BMG M21 Ammunition, Shell & Rebalanced AK-50 Definitions
-- ============================================================================
local AMMO_ENTRIES = {
    {
        id = AMMO_ID,
        template = "ammo",
        imageFile = AMMO_ID,
        rank = 5,
        weight = 110,
        costAfterDeath = 10,
        addTags = { "ammo_tag", "ammo_loot_tag" },
        events = {
            craft = {
                need = { { AMMO_ID, 1, true }, { "tools_tag", 1 } },
                give = { { "gunpowder", 4 }, { "capsule", 1 } },
            },
        },
    },
}

local COMPONENT_ENTRIES = {
    {
        id = SHELL_ID,
        template = "shell",
        imageFile = SHELL_ID,
        weight = 55,
    },
}

local WEAPON_ENTRIES = {
    {
        id = RIFLE_ID,
        template = "firearm_template",
        imageFile = RIFLE_ID,
        rank = 5,
        weight = 12200,
        durabilityMax = 70,
        level = { "weapon", 92 },
        ammo = { AMMO_ID, 1 },
        addTags = { "heavy_weapon", "not_package", "rifle_tag" },
        events = {
            usedInBattle = {
                depreciation = 2,
                give = {
                    { SHELL_ID, { 0, 1 } },
                },
            },
        },
    },
}

local BATTLE_WEAPON_ENTRIES = {
    {
        id = RIFLE_ID,
        ap = 3,
        damage = { 420, 530 },
        chanceCrit = 0.20,
        damageCrit = { 630, 800 },
        isIgnoreWall = true,
        isArmorPiercing = true,
        damageArmorMult = 0.55,
        range = 6,
        destroyDurability = 3,
        iconFile = BATTLE_ICON,
        traumaGroupId = "firearm",
        tagList = { "range_tag", "firearm_tag", "rifle_tag" },
        effectList = { { id = "bleeding", chance = 0.40 } },
        animTable = {
            onAttack = { id = "projectile_attack", shotNum = 1, type = "rifle", soundId = SHOT_SOUND_ID },
        },
    },
}

local SOUND_ENTRIES = {
    {
        id = SHOT_SOUND_ID,
        pathFile = SHOT_SOUND_PATH,
    },
}

local RECIPE_ENTRIES = {
    {
        id = AMMO_ID,
        tagList = { "weapon", "workbench_tag" },
        craft = {
            exp = 16,
            sound = "craft",
            spendTime = 16,
            give = { { AMMO_ID, 6, 0 } },
            need = {
                { "lead", 16, true },
                { "steel", 2, true },
                { "gunpowder", 24, true },
                { "capsule", 6, true },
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
            exp = 1550,
            sound = "carbuild",
            spendTime = 100,
            give = { { RIFLE_ID, 1, 0 } },
            need = {
                { "titan", 4, true },
                { "steel", 6, true },
                { "coil", 4, true },
                { "screw", 8, true },
                { "weapons_parts", 7, true },
                { "tools_tag", 1 },
            },
        },
    },
}

local WORKBENCH_UNLOCKS = {
    { id = AMMO_ID, benchLevel = AMMO_BENCH_LEVEL },
    { id = AMMO_RELOAD_ID, benchLevel = AMMO_BENCH_LEVEL },
    { id = RIFLE_ID, benchLevel = RIFLE_BENCH_LEVEL },
}

local REPAIR_ENTRIES = {
    { id = RIFLE_ID, itemWorth = 14500 },
}

local SHOP_ENTRIES = {
    { id = RIFLE_ID, item = { RIFLE_ID, 1 }, textId = { RIFLE_ID, "description" }, needCaps = 1250 },
    { id = AMMO_ID, item = { AMMO_ID, 10 }, textId = { AMMO_ID, "description" }, needCaps = 55 },
}

local SHOP_CARD_TEMPLATES = {
    [RIFLE_ID] = { cardId = "ui_shop_medium_card" },
    [AMMO_ID] = { cardId = "ui_shop_small_card" },
}

local SHOP_WEIGHTS = {
    [RIFLE_ID] = 94,
    [AMMO_ID] = 26,
}

local SHOP_BATTLE_IDS = { RIFLE_ID, AMMO_ID }

local TRADER_BUY_ENTRIES = {
    { id = AMMO_ID, quantity = 60, traderBuyMult = 3 },
    { id = RIFLE_ID, quantity = 1, itemWorth = 9800, reputationLevel = 1, traderBuyMult = 2 },
}

local TRADER_PRODUCT_IDS = { AMMO_ID, RIFLE_ID }

-- Bilingual Localization (100% unified .50 BMG strings with nato_us_arsenal)
local ITEMS_LOC = {
    {
        id = AMMO_ID,
        en_name = ".50 BMG M21",
        en_desc = "Heavy 12.7x99mm (.50 BMG) armor-piercing anti-materiel cartridge shared between the Barrett M82A1 and AK-50.",
        ru_name = ".50 BMG M21",
        ru_desc = "Крупнокалиберный бронебойный патрон 12,7x99 мм (.50 BMG), общий для винтовок Barrett M82A1 и AK-50.",
    },
    {
        id = SHELL_ID,
        en_name = ".50 BMG Shell",
        en_desc = "Spent .50 BMG brass casing. Can be reloaded at a workbench.",
        ru_name = "Гильза .50 BMG",
        ru_desc = "Стреляная гильза .50 BMG для переснаряжения.",
    },
    {
        id = AMMO_RELOAD_ID,
        en_name = ".50 BMG M21 (Reload)",
        en_desc = "Reload a spent .50 BMG brass casing.",
        ru_name = ".50 BMG M21 (переснаряжение)",
        ru_desc = "Переснаряжение гильзы .50 BMG.",
    },
    {
        id = RIFLE_ID,
        en_name = "AK-50",
        en_desc = "Experimental Kalashnikov .50 BMG anti-materiel rifle with folding front bipod (shares .50 BMG M21 ammo with the Barrett M82A1). Punches through walls for 3 AP. Firing offhand incurs -35% hit chance; deploy the bipod in battle for full accuracy (locks movement while deployed).",
        ru_name = "AK-50",
        ru_desc = "Крупнокалиберная винтовка Калашникова под патрон .50 BMG M21 с сошками (общий боеприпас с Barrett M82A1). Пробивает стены за 3 ОД. Стрельба с рук снижает точность на 35%; разложите сошки в бою для штатной точности (блокирует передвижение).",
    },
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
    local out = appendUniqueById(list, AMMO_ENTRIES)
    return out
end)

ModAPI.onModule("lib.items.obj_list.component", function(list)
    local out = appendUniqueById(list, COMPONENT_ENTRIES)
    return out
end)

ModAPI.onModule("lib.items.obj_list.weapon", function(list)
    local out = appendUniqueById(list, WEAPON_ENTRIES)
    return out
end)

ModAPI.onModule("lib.battle.obj_list.weapon_human_list", function(list)
    local out = appendUniqueById(list, BATTLE_WEAPON_ENTRIES)
    return out
end)

ModAPI.onModule("lib.audio.obj_list.sound_list", function(list)
    local out = appendUniqueById(list, SOUND_ENTRIES)
    return out
end)

ModAPI.onModule("lib.recipe.obj_list.recipe_list", function(list)
    local out = appendUniqueById(list, RECIPE_ENTRIES)
    return out
end)

ModAPI.onModule("lib.camp.obj_list.camp_bench_list", function(list)
    if type(list) == "table" then
        for _, bench in ipairs(list) do
            if type(bench) == "table" and bench.id == "workbench" and type(bench.recipeList) == "table" then
                appendUniqueById(bench.recipeList, WORKBENCH_UNLOCKS)
                break
            end
        end
    end
    return list
end)

ModAPI.onModule("lib.base_npc.obj_list.product_repair_list", function(list)
    local out = appendUniqueById(list, REPAIR_ENTRIES)
    return out
end)

ModAPI.onModule("lib.shop.obj_list.shop_list", function(list)
    local out = appendUniqueById(list, SHOP_ENTRIES)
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
    local out = appendUniqueById(list, TRADER_BUY_ENTRIES)
    return out
end)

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

ModAPI.onModule("lib.loot.obj_list.miniloc_loot_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasAk, hasMosin = false, false
            local seen = {}
            for _, slot in ipairs(entry.itemList) do
                if type(slot) == "table" then
                    for _, drop in ipairs(slot) do
                        if type(drop) == "table" and drop.id then
                            seen[drop.id] = true
                            if drop.id == "ak74_ammo" then hasAk = true
                            elseif drop.id == "mosin_ammo" then hasMosin = true
                            end
                        end
                    end
                end
            end
            if hasAk and hasMosin and not seen[AMMO_ID] then
                entry.itemList[#entry.itemList + 1] = { { id = AMMO_ID, chance = 0.16, quantity = { 2, 5 } } }
            end
        end
    end
    return list
end)

ModAPI.onModule("lib.lootbox.obj_list.lootbox_list", function(list)
    if type(list) ~= "table" then
        return list
    end
    for _, entry in ipairs(list) do
        if type(entry) == "table" and type(entry.itemList) == "table" then
            local hasAk, hasMosin = false, false
            local seen = {}
            local usesMassSchema = false
            for _, drop in ipairs(entry.itemList) do
                if type(drop) == "table" then
                    if drop.mass ~= nil or type(drop.quantity) == "number" then
                        usesMassSchema = true
                    end
                    if drop.id then
                        seen[drop.id] = true
                        if drop.id == "ak74_ammo" then hasAk = true
                        elseif drop.id == "mosin_ammo" then hasMosin = true
                        end
                    end
                end
            end
            if hasAk and hasMosin and not seen[AMMO_ID] then
                if usesMassSchema then
                    entry.itemList[#entry.itemList + 1] = { id = AMMO_ID, quantity = 6, chanceText = 0.04, mass = 40 }
                else
                    entry.itemList[#entry.itemList + 1] = { id = AMMO_ID, chance = 0.14, quantity = { 2, 5 } }
                end
            end
        end
    end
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
end)

ModAPI.log(MOD_ID .. ": loaded rebalanced AK-50 with tactical bipod stance & unified .50 BMG M21")
