local ModAPI = ...
local ID, VERSION = "geiger_loot_ui_framework", "1.3.0"
if not ModAPI or not ModAPI.provide then
    if ModAPI and ModAPI.log then ModAPI.log(ID .. ": requires ModLoader 3.2+") end
    return
end
local FW = { id = ID, version = VERSION }
if not ModAPI.provide(ID, VERSION, FW) then return end
pcall(ModAPI.provide, "dayr_loot_ui_framework", VERSION, FW)

local abs, ceil, max, min, sqrt = math.abs, math.ceil, math.max, math.min, math.sqrt
local function clamp(value, low, high) return max(low, min(high, value)) end
function FW.computeGridMetrics(itemCount, panelW, viewH, shk)
    local m = { cols = 4, rows = ceil(itemCount / 4), overflow = itemCount > 8,
        cardW = shk * 0.14, cardH = shk * 0.196, scale = 1, maxScroll = 0, contentH = 0 }
    if not m.overflow then return m end
    local gridW = panelW * 0.90 - shk * 0.028
    m.cardW = min(m.cardW, (gridW - 3 * shk * 0.012) / 4)
    m.cardH = m.cardW * 1.4
    m.gapX = (gridW - 4 * m.cardW) / 3
    m.gapY = max(shk * 0.010, m.gapX)
    m.padTop, m.padBottom = shk * 0.012, shk * 0.016
    m.contentH = m.padTop + m.rows * m.cardH + max(0, m.rows - 1) * m.gapY + m.padBottom
    m.maxScroll = max(0, m.contentH - viewH)
    m.scale = m.cardW / (shk * 0.14)
    m.gridLeft = -panelW * 0.45
    return m
end
function FW.clampScroll(scrollY, maxScroll)
    return clamp(scrollY, -max(0, maxScroll or 0), 0)
end
function FW.computeThumbGeometry(scrollY, viewH, contentH, trackH, shk)
    local maxScroll = max(0, contentH - viewH)
    local thumbH = contentH > 0 and clamp(trackH * viewH / contentH, min(trackH, shk * 0.055), trackH) or trackH
    local travel = max(0, trackH - thumbH)
    local progress = maxScroll > 0 and clamp(-scrollY / maxScroll, 0, 1) or 0
    return { thumbH = thumbH, travel = travel, progress = progress,
        thumbCenterY = -trackH * 0.5 + progress * travel + thumbH * 0.5 }
end
function FW.scrollFromTrackY(localY, trackH, thumbH, maxScroll)
    local travel = trackH - thumbH
    if travel <= 0 or maxScroll <= 0 then return 0 end
    return -clamp((localY + travel * 0.5) / travel, 0, 1) * maxScroll
end

do
    local moduleName = "lib.loot.obj_list.miniloc_loot_list"
    local registry, hooked = {}, false
    local function apply(list)
        if type(list) ~= "table" then return list end
        for _, entry in ipairs(list) do
            local specs = type(entry) == "table" and registry[entry.id]
            if specs and type(entry.itemList) == "table" then
                local seen = {}
                for _, slot in ipairs(entry.itemList) do
                    if type(slot) == "table" then
                        for _, drop in ipairs(slot) do
                            if type(drop) == "table" and drop.id then seen[drop.id] = true end
                        end
                    end
                end
                for _, spec in ipairs(specs) do
                    if not seen[spec.id] then
                        entry.itemList[#entry.itemList + 1] = {
                            { id = spec.id, chance = spec.chance, quantity = { spec.min, spec.max } },
                        }
                        seen[spec.id] = true
                    end
                end
            end
        end
        return list
    end
    function FW.addLocationLoot(modId, itemSpecs)
        if type(modId) ~= "string" or modId == "" or type(itemSpecs) ~= "table" then return 0 end
        local accepted = 0
        local function add(location, id, chance, quantity)
            if type(location) ~= "string" or location == "" or type(id) ~= "string" or id == "" then return end
            quantity = quantity or { 1, 1 }
            if chance == nil then chance = 1 end
            if type(chance) ~= "number" or not (chance >= 0 and chance <= 1) or type(quantity) ~= "table" then return end
            local lo, hi = quantity[1], quantity[2]
            if type(lo) ~= "number" or type(hi) ~= "number" or not (lo >= 1 and hi >= lo and hi < math.huge)
                or lo % 1 ~= 0 or hi % 1 ~= 0 then return end
            local entries = registry[location] or {}
            registry[location] = entries
            for _, spec in ipairs(entries) do if spec.id == id then return end end
            entries[#entries + 1] = { id = id, chance = chance, min = lo, max = hi, owner = modId }
            accepted = accepted + 1
        end
        for _, spec in ipairs(itemSpecs) do
            if type(spec) == "table" then
                if type(spec.locations) == "table" then
                    for _, loc in ipairs(spec.locations) do
                        if type(loc) == "table" then add(loc.id, spec.id, loc.chance or spec.chance, loc.quantity or spec.quantity) end
                    end
                else
                    add(spec.locationId or spec.location, spec.id, spec.chance, spec.quantity)
                end
            end
        end
        if accepted > 0 then
            if not hooked then hooked = true; ModAPI.onModule(moduleName, apply) end
            apply(package.loaded[moduleName])
        end
        return accepted
    end
end

local activeSurface
local passiveHud = { system_info = true, game_top = true, game_bottom = true, game_navigator = true,
    chat_mini = true, tutorial_ui_on_map = true, tutorial_display = true, tutorial_display_B = true }
local function isPeekOpen(screen)
    local pr = screen and screen.peekResult
    return screen and screen.groupLock and screen.groupLock.isVisible == true and screen.peekState == 1
        and type(pr) == "table" and pr.removeSelf ~= nil and pr.isVisible ~= false and pr.itemGroup ~= nil
end
local function isSurfaceInteractive(s)
    if not s or not s.active or s.maxScroll <= 0 or not s.screen then return false end
    local screen = s.screen
    if screen.isOpen == false or screen.isVisible == false
        or not s.hostGroup or s.hostGroup.removeSelf == nil then return false end
    if s.mode == "peek" then
        if not isPeekOpen(screen) or screen.peekResult ~= s.peekResult then return false end
    else
        if not screen.groupLocation or screen.groupLocation.isVisible ~= true or isPeekOpen(screen) then return false end
    end
    local ui = main and main.interface
    if ui and type(ui.getOpenedInterfaceList) == "function" then
        local stack = ui:getOpenedInterfaceList()
        for _, view in ipairs(stack or {}) do
            if view.isOpen ~= false and not passiveHud[view.id] then return view.id == "area" end
        end
        return false
    end
    return true
end

local function setScroll(s, value)
    s.scrollY = FW.clampScroll(value, s.maxScroll)
    s.contentGroup.y = -s.viewH * 0.5 + s.scrollY
    local thumb = FW.computeThumbGeometry(s.scrollY, s.viewH, s.metrics.contentH, s.trackH, s.shk)
    s.thumb.height, s.thumb.y = thumb.thumbH, thumb.thumbCenterY
    if s.cueGroup and s.cueGroup.removeSelf then
        s.cueGroup.isVisible = s.maxScroll > 0 and s.scrollY > (-s.maxScroll + 1)
    end
end

local function focus(target, id)
    local stage = display.getCurrentStage and display.getCurrentStage()
    if not stage then return end
    if id ~= nil then stage:setFocus(target, id) else stage:setFocus(target) end
end
local function clearGesture(s)
    if not s.gesture then return end
    focus(nil, s.gesture.id)
    s.gesture = nil
end
local function inViewport(s, x, y, rightPadding)
    return x >= -s.viewW * 0.5 and x <= s.viewW * 0.5 + (rightPadding or 0) and abs(y) <= s.viewH * 0.5
end
local function inspectCard(s, x, y)
    if not inViewport(s, x, y) then return end
    y = y - s.contentGroup.y
    for _, card in ipairs(s.cards) do
        if abs(x - card.x) <= s.metrics.cardW * 0.5 and abs(y - card.y) <= s.metrics.cardH * 0.5 then
            local id = card.itemId or (card.itemInfo and card.itemInfo.id)
            local item = id and main and main.itemlist and main.itemlist:get(id)
            if item and main.interface then main.interface:open({ id = "item_obj_info", itemObj = item, target = card.imageItem or card }) end
            return
        end
    end
end

local function touch(s, rail, event)
    local g = s.gesture
    if event.phase == "began" then
        if not isSurfaceInteractive(s) then return false end
        if g then g.noTap = true; return true end
        local x, y = s.viewport:contentToLocal(event.x, event.y)
        g = { id = event.id, rail = rail, x = x, y = y, scrollY = s.scrollY }
        s.gesture = g
        focus(event.target, event.id)
        if rail then
            local _, trackY = s.railGroup:contentToLocal(event.x, event.y)
            local thumb = s.thumb
            g.offsetY = abs(trackY - thumb.y) <= thumb.height * 0.5 and trackY - thumb.y or 0
            setScroll(s, FW.scrollFromTrackY(trackY - g.offsetY, s.trackH, thumb.height, s.maxScroll))
        end
        return true
    end
    if not g or g.id ~= event.id or g.rail ~= rail then return g ~= nil end
    if not isSurfaceInteractive(s) then clearGesture(s); return true end
    if event.phase == "cancelled" then clearGesture(s); return true end
    if event.phase == "moved" or event.phase == "ended" then
        local x, y = s.viewport:contentToLocal(event.x, event.y)
        if rail then
            local _, trackY = s.railGroup:contentToLocal(event.x, event.y)
            setScroll(s, FW.scrollFromTrackY(trackY - g.offsetY, s.trackH, s.thumb.height, s.maxScroll))
        else
            local dx, dy = x - g.x, y - g.y
            local threshold = s.shk * 0.012
            if abs(dx) >= threshold or abs(dy) >= threshold then g.dragging = true end
            if g.dragging then setScroll(s, g.scrollY + dy) end
        end
        if event.phase == "ended" then
            clearGesture(s)
            if not rail and not g.dragging and not g.noTap then inspectCard(s, x, y) end
        end
    end
    return true
end

local function deactivateSurface(s, reset)
    if not s then return end
    if activeSurface == s then activeSurface = nil end
    clearGesture(s)
    s.active, s.cards = false, nil
    if s.viewport and s.viewport.removeSelf then s.viewport.isVisible = false end
    if s.cueGroup and s.cueGroup.removeSelf then s.cueGroup.isVisible = false end
    if s.railGroup and s.railGroup.removeSelf then s.railGroup.isVisible = false end
    if s.touchSurface and s.touchSurface.removeSelf then
        s.touchSurface.isVisible, s.touchSurface.isHitTestable = false, false
    end
    if s.railHit and s.railHit.removeSelf then
        s.railHit.isVisible, s.railHit.isHitTestable = false, false
    end
    if reset then s.scrollY, s.lastAreaId = 0, nil end
end

local function deactivateScreen(screen, reset)
    if not screen then return end
    deactivateSurface(screen._dayrLootScroll, reset)
    local pr = screen._dayrActivePeekResult
    if pr then
        deactivateSurface(pr._dayrLootScroll, reset)
        if reset then screen._dayrActivePeekResult = nil end
    end
end

local function newLootVanillaImage(parent, relPath, cx, cy, iw, ih)
    if type(display) ~= "table" or type(display.newImageRect) ~= "function" then
        return nil
    end
    local im = nil
    if type(system) == "table" and system.ResourceDirectory ~= nil then
        local ok, obj = pcall(display.newImageRect, parent, relPath, system.ResourceDirectory, iw, ih)
        if ok and obj then im = obj end
    end
    if not im and type(system) == "table" and system.DocumentsDirectory ~= nil then
        local okD, objD = pcall(display.newImageRect, parent, relPath, system.DocumentsDirectory, iw, ih)
        if okD and objD then im = objD end
    end
    if not im then
        local ok2, obj2 = pcall(display.newImageRect, parent, relPath, iw, ih)
        if ok2 and obj2 then im = obj2 end
    end
    if im then im.x, im.y = cx, cy end
    return im
end

local function createChrome(screen, owner, hostGroup, mode, width, height, shk)
    local s = { screen = screen, mode = mode, hostGroup = hostGroup,
        peekResult = (mode == "peek") and owner or nil, scrollY = 0, originalScales = setmetatable({}, { __mode = "k" }) }
    s.viewport = display.newContainer(hostGroup, width, height)
    s.contentGroup = display.newGroup()
    s.viewport:insert(s.contentGroup)
    s.cueGroup = display.newGroup()
    hostGroup:insert(s.cueGroup)
    s.cueFade = display.newRect(s.cueGroup, -shk * 0.016, 0, max(shk * 0.04, width - shk * 0.036), shk * 0.022)
    local okGrad = pcall(function()
        s.cueFade.fill = {
            type = "gradient",
            color1 = { 0.22, 0.16, 0.10, 0 },
            color2 = { 0.22, 0.16, 0.10, 0.24 },
            direction = "down",
        }
    end)
    if not okGrad and s.cueFade.setFillColor then s.cueFade:setFillColor(0.22, 0.16, 0.10, 0.16) end
    s.cuePill = newLootVanillaImage(s.cueGroup, "image/interface/buttons/button_gray2_short.png", -shk * 0.016, 0, shk * 0.050, shk * 0.019)
    if s.cuePill then
        s.cuePill:setFillColor(0.32, 0.23, 0.13, 0.88)
    else
        s.cuePill = display.newRect(s.cueGroup, -shk * 0.016, 0, shk * 0.044, shk * 0.016)
        s.cuePill:setFillColor(0.24, 0.19, 0.12, 0.78)
    end
    s.cueChevron = newLootVanillaImage(s.cueGroup, "image/interface/arrow/back.png", -shk * 0.016, 0, shk * 0.015, shk * 0.015)
    if s.cueChevron then
        s.cueChevron.rotation = 90
        s.cueChevron:setFillColor(0.98, 0.88, 0.56, 0.96)
    else
        s.cueChevron = display.newRect(s.cueGroup, -shk * 0.016, 0, shk * 0.018, shk * 0.004)
        s.cueChevron:setFillColor(0.86, 0.74, 0.52, 0.95)
    end
    s.cueGroup.isVisible = false

    s.touchSurface = display.newRect(hostGroup, 0, 0, width - shk * 0.032, height)
    s.touchSurface.alpha = 0
    s.touchSurface:addEventListener("touch", function(e) return touch(s, false, e) end)
    s.railGroup = display.newGroup()
    hostGroup:insert(s.railGroup)
    s.track = newLootVanillaImage(s.railGroup, "image/interface/npc_base/bg_refresh_base.png", 0, 0, shk * 0.009, height)
    if s.track then
        s.track:setFillColor(0.24, 0.16, 0.08, 0.58)
    else
        s.track = display.newRect(s.railGroup, 0, 0, shk * 0.008, height)
        s.track:setFillColor(0.28, 0.22, 0.14, 0.45)
    end
    s.thumb = newLootVanillaImage(s.railGroup, "image/interface/npc_base/icon_refresh_base.png", 0, 0, shk * 0.013, height)
    if s.thumb then
        s.thumb:setFillColor(0.76, 0.58, 0.28, 0.95)
    else
        s.thumb = display.newRect(s.railGroup, 0, 0, shk * 0.012, height)
        s.thumb:setFillColor(0.62, 0.48, 0.28, 0.92)
    end
    s.railHit = display.newRect(s.railGroup, 0, 0, shk * 0.044, height)
    s.railHit.alpha = 0
    s.railHit:addEventListener("touch", function(e) return touch(s, true, e) end)
    owner._dayrLootScroll = s
    return s
end

local function gatherLocationCards(screen)
    local indices, cards = {}, {}
    for i, card in pairs(screen.minilocItemTable or {}) do
        if type(i) == "number" and type(card) == "table" and card.removeSelf and card.parent then indices[#indices + 1] = i end
    end
    table.sort(indices)
    for i, index in ipairs(indices) do cards[i] = screen.minilocItemTable[index] end
    return cards
end

local function gatherPeekCards(peekResult, shk)
    local entries, cards = {}, {}
    local rowStep = shk * 0.05
    for k, card in pairs(peekResult.peekItemTable or {}) do
        if type(card) == "table" and card.removeSelf and card.parent then
            entries[#entries + 1] = {
                key = tostring(k),
                card = card,
                row = math.floor((card.y or 0) / rowStep + 0.5),
                x = card.x or 0,
            }
        end
    end
    table.sort(entries, function(a, b)
        if a.row ~= b.row then return a.row < b.row end
        if a.x ~= b.x then return a.x < b.x end
        return a.key < b.key
    end)
    for i, item in ipairs(entries) do cards[i] = item.card end
    return cards
end

local function updateSurfaceLayout(screen, owner, hostGroup, mode, cards, panelW, top, bottom, shk)
    local s = owner._dayrLootScroll
    if #cards <= 8 then
        if s then
            for _, card in ipairs(cards) do
                if card.parent == s.contentGroup then
                    local x, y = card.x, card.y -- Vanilla update just wrote native positions.
                    hostGroup:insert(card)
                    local scale = s.originalScales[card]
                    card.xScale, card.yScale = scale and scale[1] or 1, scale and scale[2] or 1
                    card.x, card.y = x, y
                    s.originalScales[card] = nil
                end
            end
            if s.lastAreaId ~= screen.areaId then s.scrollY = 0 end
            s.lastAreaId = screen.areaId
            deactivateSurface(s)
        end
        return
    end
    local width, height, centerY = panelW * 0.92, bottom - top, (bottom + top) * 0.5
    if height <= 0 or width <= shk * 0.08 then deactivateSurface(s); return end
    local m = FW.computeGridMetrics(#cards, panelW, height, shk)
    s = s or createChrome(screen, owner, hostGroup, mode, width, height, shk)
    if s.lastAreaId ~= screen.areaId then clearGesture(s); s.scrollY = 0 end
    s.lastAreaId = screen.areaId
    s.hostGroup, s.peekResult = hostGroup, (mode == "peek") and owner or nil
    s.viewW, s.viewH, s.shk, s.trackH = width, height, shk, height
    s.cards, s.metrics, s.maxScroll = cards, m, m.maxScroll
    s.viewport.y, s.viewport.width, s.viewport.height, s.viewport.isVisible = centerY, width, height, true
    s.cueGroup.y = bottom - shk * 0.011
    s.cueFade.width = max(shk * 0.04, width - shk * 0.036)
    s.touchSurface.x, s.touchSurface.y = -shk * 0.016, centerY
    s.touchSurface.width, s.touchSurface.height = width - shk * 0.032, height
    s.touchSurface.isVisible, s.touchSurface.isHitTestable = m.maxScroll > 0, m.maxScroll > 0
    s.railGroup.x, s.railGroup.y = panelW * 0.45 - shk * 0.006, centerY
    s.track.width, s.track.height, s.thumb.width = shk * 0.008, height, shk * 0.012
    s.railHit.width, s.railHit.height = shk * 0.044, height
    s.railGroup.isVisible = m.maxScroll > 0
    s.railHit.isVisible, s.railHit.isHitTestable = m.maxScroll > 0, m.maxScroll > 0
    for i, card in ipairs(cards) do
        if card.parent ~= s.contentGroup then
            s.originalScales[card] = { card.xScale, card.yScale }
            s.contentGroup:insert(card)
        end
        local col, row = (i - 1) % 4, math.floor((i - 1) / 4)
        card.xScale, card.yScale = m.scale, m.scale
        card.x = m.gridLeft + (col + 0.5) * m.cardW + col * m.gapX
        card.y = m.padTop + (row + 0.5) * m.cardH + row * m.gapY
    end
    setScroll(s, s.scrollY)
    s.active, activeSurface = true, s
end

local function applyLootScroll(screen)
    local underline, divider = screen.titleUnderline, screen.lineBottom
    local shk = _G.SHK or 1000
    local panelW = (divider and divider.width) or (screen.bg and screen.bg.width) or shk * 0.65
    if isPeekOpen(screen) and underline then
        deactivateSurface(screen._dayrLootScroll)
        local pr = screen.peekResult
        if screen._dayrActivePeekResult and screen._dayrActivePeekResult ~= pr then
            deactivateSurface(screen._dayrActivePeekResult._dayrLootScroll, true)
        end
        screen._dayrActivePeekResult = pr
        local top = (type(underline.getBottom) == "function" and underline:getBottom()
            or ((underline.y or 0) + (underline.height or 0) * 0.5)) + shk * 0.008
        local paper = (pr.obj and pr.obj[2]) or pr[2]
        local paperBottom = (type(paper) == "table" and type(paper.y) == "number"
            and type(paper.height) == "number" and paper.height > 0)
            and (paper.y + paper.height * 0.5 - shk * 0.016) or (top + shk * 0.405)
        local bottom = divider and min(paperBottom, (divider.y or paperBottom) - (divider.height or shk * 0.004) * 0.5 - shk * 0.010)
            or paperBottom
        updateSurfaceLayout(screen, pr, pr.itemGroup, "peek", gatherPeekCards(pr, shk), panelW, top, bottom, shk)
        return
    end
    if screen._dayrActivePeekResult then
        deactivateSurface(screen._dayrActivePeekResult._dayrLootScroll, true)
        screen._dayrActivePeekResult = nil
    end
    local group = screen.groupLocation
    if not group or group.isVisible == false or not underline or not divider then
        deactivateSurface(screen._dayrLootScroll)
        return
    end
    local top = (type(underline.getBottom) == "function" and underline:getBottom()
        or ((underline.y or 0) + (underline.height or 0) * 0.5)) + shk * 0.008
    local bottom = (divider.y or 0) - (divider.height or shk * 0.004) * 0.5 - shk * 0.010
    updateSurfaceLayout(screen, screen, group, "location", gatherLocationCards(screen), panelW, top, bottom, shk)
end

local function suppressNativeMouse(event)
    if not activeSurface or event.type ~= "scroll" or type(event.scrollY) ~= "number" or event.scrollY == 0
        or type(event.x) ~= "number" or type(event.y) ~= "number" or not isSurfaceInteractive(activeSurface) then return false end
    local x, y = activeSurface.viewport:contentToLocal(event.x, event.y)
    return inViewport(activeSurface, x, y, activeSurface.shk * 0.025)
end
local function onMouse(event)
    if suppressNativeMouse(event) then
        local step = activeSurface.metrics.cardH * 0.65
        setScroll(activeSurface, activeSurface.scrollY + (event.scrollY > 0 and -step or step))
        return true
    end
end
FW._onMouseEvent, FW._shouldSuppressNativeMouse = onMouse, suppressNativeMouse

local function installWheelGate(runtime)
    if not runtime or type(runtime.addEventListener) ~= "function" or type(runtime.removeEventListener) ~= "function" then return end
    if runtime.__dayrLootWheelGate then return end
    local add, remove = runtime.addEventListener, runtime.removeEventListener
    local wrappers = setmetatable({}, { __mode = "k" })
    local ok, err = pcall(function()
        runtime.addEventListener = function(self, name, listener, ...)
            if self == runtime and name == "mouse" and listener ~= onMouse
                and (type(listener) == "function" or (type(listener) == "table" and type(listener.mouse) == "function")) then
                local original = listener
                local wrapper = wrappers[original]
                if not wrapper then
                    wrapper = function(event)
                        if suppressNativeMouse(event) then return end
                        if type(original) == "function" then return original(event) end
                        return original:mouse(event)
                    end
                    wrappers[original] = wrapper
                end
                return add(self, name, wrapper, ...)
            end
            return add(self, name, listener, ...)
        end
        runtime.removeEventListener = function(self, name, listener, ...)
            if self == runtime and name == "mouse" and wrappers[listener] then
                local wrapper = wrappers[listener]
                local result = remove(self, name, wrapper, ...)
                wrappers[listener] = nil
                return result
            end
            return remove(self, name, listener, ...)
        end
        add(runtime, "mouse", onMouse)
        runtime.__dayrLootWheelGate = true
    end)
    if not ok then
        pcall(function() runtime.addEventListener, runtime.removeEventListener = add, remove end)
        pcall(remove, runtime, "mouse", onMouse)
        ModAPI.log(ID .. ": wheel gate unavailable: " .. tostring(err))
    end
end
FW._installWheelGate = installWheelGate
installWheelGate(Runtime)
ModAPI.onGameBoot(function() installWheelGate(Runtime) end)

local function pack(...) return { n = select("#", ...), ... } end
local function safeLayout(fn, a, b)
    local ok, err = pcall(fn, a, b)
    if not ok and ModAPI and ModAPI.log then ModAPI.log(ID .. ": " .. tostring(err)) end
end
ModAPI.onModule("lib.interface.ui_logic", function(t)
    if type(t) ~= "table" or type(t.init) ~= "function" or rawget(t, "__dayrLootInit") then return t end
    local orig = t.init
    t.__dayrLootInit = true
    t.init = function(self, def, ...)
        if type(def) == "table" and def.id == "area" and not def.__dayr_loot_scroll_wrapped and type(def.update) == "function" then
            def.__dayr_loot_scroll_wrapped = true
            local update, close = def.update, def.updateAfterClose
            def.update = function(screen, ...)
                local results = pack(update(screen, ...))
                safeLayout(applyLootScroll, screen)
                return unpack(results, 1, results.n)
            end
            def.updateAfterClose = function(screen, ...)
                safeLayout(deactivateScreen, screen, true)
                if close then return close(screen, ...) end
            end
        end
        return orig(self, def, ...)
    end
    return t
end)

-- Caps Shop multi-stat card auto-reflow (v1.2.0)
function FW.computeShopStatLayout(count, zoneLeft, zoneRight, zoneTop, zoneBottom, slotW, slotH)
    if type(count) ~= "number" or count <= 0 then return nil end
    if count <= 2 then return { mode = "vanilla" } end
    local zoneW = max(1, (zoneRight or 0) - (zoneLeft or 0))
    local zoneH = max(1, (zoneBottom or 0) - (zoneTop or 0))
    local cx = ((zoneLeft or 0) + (zoneRight or 0)) * 0.5
    local cy = ((zoneTop or 0) + (zoneBottom or 0)) * 0.5
    if count == 3 then
        local cellW, cellH = zoneW / 3, zoneH
        local sw = (type(slotW) == "number" and slotW > 0) and slotW or cellW
        local sh = (type(slotH) == "number" and slotH > 0) and slotH or cellH
        local scale = min(1, (cellW * 0.92) / sw, (zoneH * 0.95) / sh)
        local cells = {}
        for i = 1, 3 do
            cells[i] = { x = zoneLeft + (i - 0.5) * cellW, y = cy }
        end
        return { mode = "row", cols = 3, rows = 1, cellW = cellW, cellH = cellH, scale = scale, cells = cells }
    end
    local cols = 2
    local rows = ceil(count / 2)
    local cellW = zoneW / cols
    local cellH = zoneH / rows
    local cells = {}
    for i = 1, count do
        local row = ceil(i / cols) - 1
        local col = (i - 1) % cols
        local x = (count % 2 == 1 and i == count) and cx or (zoneLeft + (col + 0.5) * cellW)
        local y = zoneTop + (row + 0.5) * cellH
        cells[i] = { x = x, y = y }
    end
    return { mode = "grid_compact", cols = cols, rows = rows, cellW = cellW, cellH = cellH, cells = cells }
end

local function collectStatSlots(card)
    local slots = {}
    if type(card) ~= "table" or type(card.stateTable) ~= "table" then return slots end
    for i = 1, #card.stateTable do
        local slot = card.stateTable[i]
        if type(slot) == "table" and slot.removeSelf ~= nil then
            slots[#slots + 1] = slot
        end
    end
    return slots
end

local function findSlotChild(slot, targetId, fallbackIdx)
    local direct = slot[targetId]
    if type(direct) == "table" then return direct end
    local count = (type(slot.numChildren) == "number" and slot.numChildren) or #slot
    for k = 1, count do
        local child = slot[k]
        if type(child) == "table" and child.id == targetId then return child end
    end
    if fallbackIdx and count == 2 and type(slot[fallbackIdx]) == "table" then return slot[fallbackIdx] end
    return nil
end

local function ensureSlotOriginals(slot)
    if type(slot._dayrStatOrig) == "table" then return slot._dayrStatOrig end
    local icon = findSlotChild(slot, "stat_icon", 1)
    local text = findSlotChild(slot, "stat_text", 2)
    local o = {
        slotXS = type(slot.xScale) == "number" and slot.xScale or 1,
        slotYS = type(slot.yScale) == "number" and slot.yScale or 1,
        slotW = (type(slot.width) == "number" and slot.width > 0) and slot.width or nil,
        slotH = (type(slot.height) == "number" and slot.height > 0) and slot.height or nil,
        icon = icon,
        text = text,
    }
    if icon then
        o.iconX = type(icon.x) == "number" and icon.x or 0
        o.iconY = type(icon.y) == "number" and icon.y or 0
        o.iconXS = type(icon.xScale) == "number" and icon.xScale or 1
        o.iconYS = type(icon.yScale) == "number" and icon.yScale or 1
        o.iconRawW = (type(icon.width) == "number" and icon.width > 0) and icon.width or 32
        o.iconRawH = (type(icon.height) == "number" and icon.height > 0) and icon.height or 32
        o.iconVisW = o.iconRawW * abs(o.iconXS)
        o.iconVisH = o.iconRawH * abs(o.iconYS)
        o.iconAX = type(icon.anchorX) == "number" and icon.anchorX or 0.5
        o.iconAY = type(icon.anchorY) == "number" and icon.anchorY or 0.5
    end
    if text then
        o.textX = type(text.x) == "number" and text.x or 0
        o.textY = type(text.y) == "number" and text.y or 0
        o.textXS = type(text.xScale) == "number" and text.xScale or 1
        o.textYS = type(text.yScale) == "number" and text.yScale or 1
        o.textRawW = (type(text.width) == "number" and text.width > 0) and text.width or 36
        o.textRawH = (type(text.height) == "number" and text.height > 0) and text.height or 20
        o.textVisW = o.textRawW * abs(o.textXS)
        o.textVisH = o.textRawH * abs(o.textYS)
        o.textAX = type(text.anchorX) == "number" and text.anchorX or 0.5
        o.textAY = type(text.anchorY) == "number" and text.anchorY or 0.5
    end
    slot._dayrStatOrig = o
    return o
end

local function restoreSlotChildren(slot, o)
    if o.icon then
        pcall(function() o.icon.anchorX, o.icon.anchorY = o.iconAX, o.iconAY end)
        o.icon.x, o.icon.y = o.iconX, o.iconY
        o.icon.xScale, o.icon.yScale = o.iconXS, o.iconYS
    end
    if o.text then
        pcall(function() o.text.anchorX, o.text.anchorY = o.textAX, o.textAY end)
        o.text.x, o.text.y = o.textX, o.textY
        o.text.xScale, o.text.yScale = o.textXS, o.textYS
    end
    slot.xScale, slot.yScale = o.slotXS, o.slotYS
end

local function reflowSmallCardStats(card)
    local slots = collectStatSlots(card)
    if #slots == 0 then return end
    if #slots <= 2 then
        local targetScale = 0.75
        local origs = {}
        for i, slot in ipairs(slots) do
            local o = ensureSlotOriginals(slot)
            origs[i] = o
            if o.text then
                local sc = min(abs(o.textXS), abs(o.textYS))
                if sc > 0 and sc < targetScale then
                    targetScale = sc
                end
            end
        end
        for i = 1, #slots do
            local o = origs[i]
            if o and o.text then
                o.text.xScale = (o.textXS < 0 and -1 or 1) * targetScale
                o.text.yScale = (o.textYS < 0 and -1 or 1) * targetScale
            end
        end
        return
    end
    local swk, shk = _G.SWK or 1000, _G.SHK or 1000
    local cardW = (type(card.background) == "table" and type(card.background.width) == "number" and card.background.width > 0)
        and card.background.width or (swk * 0.214)
    local cardH = (type(card.background) == "table" and type(card.background.height) == "number" and card.background.height > 0)
        and card.background.height or (cardW * 0.78)
    local itemSize = cardH * 0.48
    local itemRight = -cardW * 0.276 + itemSize * 0.4
    if type(card.item_bg) == "table" and type(card.item_bg.x) == "number"
        and type(card.item_bg.width) == "number" and card.item_bg.width > 0 then
        itemRight = card.item_bg.x + card.item_bg.width * abs(card.item_bg.xScale or 1) * 0.5
    end
    local zoneLeft = itemRight + cardW * 0.022
    local zoneRight = cardW * 0.475
    local zoneTop = -cardH * 0.255
    local zoneBottom = cardH * 0.165
    local firstOrig = ensureSlotOriginals(slots[1])
    local baseSlotW = firstOrig.slotW or (itemSize * 0.6 + shk * 0.02)
    local baseSlotH = firstOrig.slotH or (itemSize * 0.85)
    local layout = FW.computeShopStatLayout(#slots, zoneLeft, zoneRight, zoneTop, zoneBottom, baseSlotW, baseSlotH)
    if not layout or layout.mode == "vanilla" then return end

    if layout.mode == "row" then
        for i, slot in ipairs(slots) do
            local o = ensureSlotOriginals(slot)
            restoreSlotChildren(slot, o)
            slot.xScale = o.slotXS * layout.scale
            slot.yScale = o.slotYS * layout.scale
            slot.x, slot.y = layout.cells[i].x, layout.cells[i].y
        end
        return
    end

    local padX, padY = layout.cellW * 0.03, layout.cellH * 0.06
    local gap = layout.cellW * 0.045
    local availW, availH = max(1, layout.cellW - padX * 2), max(1, layout.cellH - padY * 2)
    local targetIcon = min(availH * 0.72, availW * 0.34)
    local maxTextW = max(1, availW - targetIcon - gap)

    local origList = {}
    local maxVanillaTextH = 0
    for i, slot in ipairs(slots) do
        local o = ensureSlotOriginals(slot)
        origList[i] = o
        if o.text and o.textVisH > maxVanillaTextH then
            maxVanillaTextH = o.textVisH
        end
    end

    local uniformTextH = min(availH * 0.68, maxVanillaTextH > 0 and maxVanillaTextH or availH * 0.68)
    for i = 1, #slots do
        local o = origList[i]
        if o.icon and o.text then
            local aspect = max(0.3, o.textRawW / max(1, o.textRawH))
            local hFit = maxTextW / aspect
            if hFit < uniformTextH then
                uniformTextH = hFit
            end
        end
    end

    local colBlockW = {}
    local slotMetrics = {}
    for i = 1, #slots do
        local o = origList[i]
        if o.icon and o.text then
            local maxVanillaIconScale = max(abs(o.iconXS), abs(o.iconYS))
            local iconScale = min(maxVanillaIconScale, targetIcon / max(1, o.iconRawW, o.iconRawH))
            local visIconW = o.iconRawW * iconScale
            local textScale = uniformTextH / max(1, o.textRawH)
            local visTextW = o.textRawW * textScale
            local blockW = visIconW + gap + visTextW
            slotMetrics[i] = {
                iconScale = iconScale,
                textScale = textScale,
                visIconW = visIconW,
                visTextW = visTextW,
                blockW = blockW,
            }
            local col = (i - 1) % layout.cols
            if not colBlockW[col] or blockW > colBlockW[col] then
                colBlockW[col] = blockW
            end
        end
    end

    for i, slot in ipairs(slots) do
        local o = origList[i]
        local sm = slotMetrics[i]
        if o.icon and o.text and sm then
            local iconSX = (o.iconXS < 0 and -1 or 1) * sm.iconScale
            local iconSY = (o.iconYS < 0 and -1 or 1) * sm.iconScale
            local textSX = (o.textXS < 0 and -1 or 1) * sm.textScale
            local textSY = (o.textYS < 0 and -1 or 1) * sm.textScale

            pcall(function()
                o.icon.anchorX, o.icon.anchorY = 0.5, 0.5
                o.text.anchorX, o.text.anchorY = 0.5, 0.5
            end)
            o.icon.xScale, o.icon.yScale = iconSX, iconSY
            o.text.xScale, o.text.yScale = textSX, textSY
            o.icon.x, o.icon.y = -sm.blockW * 0.5 + sm.visIconW * 0.5, 0
            o.text.x, o.text.y = sm.blockW * 0.5 - sm.visTextW * 0.5, 0
            slot.xScale, slot.yScale = 1, 1

            local isCenteredOdd = (#slots % layout.cols == 1 and i == #slots)
            if isCenteredOdd then
                slot.x = layout.cells[i].x
            else
                local col = (i - 1) % layout.cols
                local colW = colBlockW[col] or sm.blockW
                slot.x = layout.cells[i].x - colW * 0.5 + sm.blockW * 0.5
            end
            slot.y = layout.cells[i].y
        else
            restoreSlotChildren(slot, o)
            local fallbackScale = min(1, (max(1, zoneRight - zoneLeft) / #slots * 0.92) / max(1, o.slotW or baseSlotW),
                (max(1, zoneBottom - zoneTop) * 0.95) / max(1, o.slotH or baseSlotH))
            slot.xScale, slot.yScale = o.slotXS * fallbackScale, o.slotYS * fallbackScale
            slot.x = zoneLeft + (i - 0.5) * (max(1, zoneRight - zoneLeft) / #slots)
            slot.y = (zoneTop + zoneBottom) * 0.5
        end
    end
end
FW._reflowSmallCardStats = reflowSmallCardStats

function FW.computeMediumDescFontSize(baseFontSize, rawHeight, availHeight, minFontSize)
    local base = (type(baseFontSize) == "number" and baseFontSize > 0) and baseFontSize or 20
    local lo = (type(minFontSize) == "number" and minFontSize > 0) and minFontSize or (base * 0.55)
    local rawH = (type(rawHeight) == "number" and rawHeight > 0) and rawHeight or availHeight
    local availH = (type(availHeight) == "number" and availHeight > 0) and availHeight or rawH
    if rawH <= availH then return base end
    local fs = base * sqrt(availH / rawH) * 0.94
    return clamp(fs, lo, base)
end

local function reflowMediumCardDesc(card)
    if type(card) ~= "table" or type(card.main_desc) ~= "table" then return end
    local mainTbl = _G.main
    if type(mainTbl) ~= "table" or type(mainTbl.obj) ~= "table" or type(mainTbl.obj.new) ~= "function" then
        return
    end
    local oldDesc = card.main_desc
    local textStr = oldDesc._text or oldDesc.text
        or (type(card.objData) == "table" and type(card.objData.obj) == "table" and card.objData.obj.text)
        or ""
    if type(textStr) ~= "string" or textStr == "" or oldDesc._dayrMediumDescFitted == textStr then
        return
    end
    local curScale = min(abs(oldDesc.xScale or 1), abs(oldDesc.yScale or 1))
    if curScale >= 0.90 then return end

    local swk, shk = _G.SWK or 1000, _G.SHK or 1000
    local cardW = (type(card.background) == "table" and type(card.background.width) == "number" and card.background.width > 0 and card.background.width)
        or (type(card.bg) == "table" and type(card.bg.width) == "number" and card.bg.width > 0 and card.bg.width)
        or (swk * 0.192)
    local cardH = (type(card.background) == "table" and type(card.background.height) == "number" and card.background.height > 0 and card.background.height)
        or (type(card.bg) == "table" and type(card.bg.height) == "number" and card.bg.height > 0 and card.bg.height)
        or (cardW * 1.82)

    if type(card.main_icon) == "table" and type(card.main_icon.y) == "number" then
        card.main_icon.y = -cardH * 0.265
    end

    local descTop = -cardH * 0.130
    local descBottom = cardH * 0.042
    if type(card.items_group) == "table" and type(card.items_group.y) == "number"
        and type(card.items_group.height) == "number" and card.items_group.height > 0 then
        local igTop = card.items_group.y - card.items_group.height * abs(card.items_group.yScale or 1) * 0.5 - cardH * 0.012
        if igTop < descBottom then descBottom = igTop end
    end
    local availDescH = max(cardH * 0.11, descBottom - descTop)
    local descWidth = cardW * 0.90
    local centerY = (descTop + descBottom) * 0.5

    local baseFs = shk * 0.020
    local minFs = shk * 0.0115
    local rawH = (type(oldDesc.height) == "number" and oldDesc.height > 0) and oldDesc.height
        or (availDescH / max(0.15, curScale))
    local fs = FW.computeMediumDescFontSize(baseFs, rawH, availDescH, minFs)

    local newDesc = mainTbl.obj:new({
        parent = card,
        text = textStr,
        fontSize = fs,
        color = "shop_beige3",
        x = 0,
        y = centerY,
        width = descWidth,
        align = "center",
        heightMax = availDescH,
    })
    if type(newDesc) ~= "table" then return end

    local newScale = min(abs(newDesc.xScale or 1), abs(newDesc.yScale or 1))
    if newScale < 0.92 and fs > minFs then
        local fs2 = max(minFs, fs * sqrt(max(0.1, newScale)) * 0.95)
        local refined = mainTbl.obj:new({
            parent = card,
            text = textStr,
            fontSize = fs2,
            color = "shop_beige3",
            x = 0,
            y = centerY,
            width = descWidth,
            align = "center",
            heightMax = availDescH,
        })
        if type(refined) == "table" then
            pcall(function() if newDesc.removeSelf then newDesc:removeSelf() end end)
            newDesc = refined
        end
    end

    pcall(function() newDesc.anchorX, newDesc.anchorY = 0.5, 0.5 end)
    newDesc.x, newDesc.y = 0, centerY
    newDesc._dayrMediumDescFitted = textStr
    pcall(function() if oldDesc.removeSelf then oldDesc:removeSelf() end end)
    card.main_desc = newDesc
end
FW._reflowMediumCardDesc = reflowMediumCardDesc

local function reflowMediumCardStats(card)
    reflowMediumCardDesc(card)
    local slots = collectStatSlots(card)
    if #slots < 3 then return end
    local swk = _G.SWK or 1000
    local cardW = (type(card.bg) == "table" and type(card.bg.width) == "number" and card.bg.width > 0 and card.bg.width)
        or (type(card.background) == "table" and type(card.background.width) == "number" and card.background.width > 0 and card.background.width)
        or (swk * 0.192)
    local availSpan = cardW * 0.90
    local firstOrig = ensureSlotOriginals(slots[1])
    local naturalSlotW = firstOrig.slotW or (cardW * 0.25)
    if naturalSlotW * #slots <= availSpan then return end
    local cellW = availSpan / #slots
    local scale = min(1, (cellW * 0.92) / max(1, naturalSlotW))
    for i, slot in ipairs(slots) do
        local o = ensureSlotOriginals(slot)
        restoreSlotChildren(slot, o)
        slot.xScale, slot.yScale = o.slotXS * scale, o.slotYS * scale
        slot.x = -availSpan * 0.5 + (i - 0.5) * cellW
    end
end
FW._reflowMediumCardStats = reflowMediumCardStats

local function hookShopCardModule(moduleName, guardKey, reflowFn)
    ModAPI.onModule(moduleName, function(t)
        if type(t) ~= "table" or type(t.createCard) ~= "function" or rawget(t, guardKey) then return t end
        local origCreate = t.createCard
        t[guardKey] = true
        t.createCard = function(self, params, ...)
            local results = pack(origCreate(self, params, ...))
            local card = results[1]
            if type(card) == "table" then
                if type(card.update) == "function" and not card.__dayrStatUpdateWrapped then
                    local origUpdate = card.update
                    card.__dayrStatUpdateWrapped = true
                    card.update = function(c, ...)
                        local r = pack(origUpdate(c, ...))
                        safeLayout(reflowFn, c)
                        return unpack(r, 1, r.n)
                    end
                end
                safeLayout(reflowFn, card)
            end
            return unpack(results, 1, results.n)
        end
        return t
    end)
end

hookShopCardModule("lib.interface.shop2.ui_shop_small_card", "__dayrSmallCardStatHook", reflowSmallCardStats)
hookShopCardModule("lib.interface.shop2.ui_shop_medium_card", "__dayrMediumCardStatHook", reflowMediumCardStats)

-- Shared localization registration & <strings.*> UI guard (v1.2.0)
function FW.resolveStringRef(value, stringsRoot)
    if type(value) ~= "string" then return nil end
    local path = value:match("^<strings%.([%w_%.]+)>$")
    if not path then return nil end
    local root = type(stringsRoot) == "table" and stringsRoot or _G.strings
    if type(root) ~= "table" then return nil end
    local segs = {}
    for seg in path:gmatch("[^%.]+") do segs[#segs + 1] = seg end
    if #segs == 0 then return nil end
    local function walk(tbl, parts)
        local cur = tbl
        for _, part in ipairs(parts) do
            if type(cur) ~= "table" then return nil end
            cur = cur[part]
        end
        if type(cur) == "string" and cur ~= "" then return cur end
        return nil
    end
    local direct = walk(root, segs)
    if direct then return direct end
    if segs[1] ~= "diseases" and type(root.diseases) == "table" then
        return walk(root.diseases, segs)
    end
    return nil
end

do
    local EN_LANG_MODULES = {
        "en", "en_v2", "br", "br_v2", "ch", "ch_v2", "ch_tr", "ch_tr_v2",
        "de", "de_v2", "es", "es_v2", "fr", "fr_v2", "id", "id_v2",
        "it", "it_v2", "ja", "ja_v2", "ko", "ko_v2",
    }
    local registrations = {}
    local locHooksInstalled = false
    local function buildLocPairs(spec, langKey)
        local pairsList = {}
        local function addMeta(meta, prefix)
            if type(meta) ~= "table" then return end
            for id, info in pairs(meta) do
                if type(id) == "string" and type(info) == "table" then
                    if type(info.name) == "string" then pairsList[#pairsList + 1] = { prefix .. id .. ".name", info.name } end
                    local desc = info.desc or info.description
                    if type(desc) == "string" then pairsList[#pairsList + 1] = { prefix .. id .. ".description", desc } end
                end
            end
        end
        if type(spec.items) == "table" then addMeta(spec.items[langKey] or spec.items.en, "") end
        if type(spec.diseases) == "table" then addMeta(spec.diseases[langKey] or spec.diseases.en, "diseases.") end
        if type(spec.raw) == "table" and type(spec.raw[langKey] or spec.raw.en) == "table" then
            for _, p in ipairs(spec.raw[langKey] or spec.raw.en) do
                if type(p) == "table" and type(p[1]) == "string" and type(p[2]) == "string" then
                    pairsList[#pairsList + 1] = { p[1], p[2] }
                end
            end
        end
        return pairsList
    end

    local function applyLocPairsToTable(tbl, pairsList)
        if type(tbl) ~= "table" or #pairsList == 0 then return tbl end
        local seen = {}
        for _, row in ipairs(tbl) do
            if type(row) == "table" and type(row[1]) == "string" then seen[row[1]] = true end
        end
        for _, p in ipairs(pairsList) do
            if not seen[p[1]] then
                tbl[#tbl + 1] = { p[1], p[2] }
                seen[p[1]] = true
            end
        end
        return tbl
    end

    local function applyAllForLang(tbl, langKey)
        if type(tbl) ~= "table" or #registrations == 0 then return tbl end
        local seen = {}
        for _, row in ipairs(tbl) do
            if type(row) == "table" and type(row[1]) == "string" then seen[row[1]] = true end
        end
        for _, reg in ipairs(registrations) do
            local pairsList = langKey == "ru" and reg.ruPairs or reg.enPairs
            for _, p in ipairs(pairsList) do
                if not seen[p[1]] then
                    tbl[#tbl + 1] = { p[1], p[2] }
                    seen[p[1]] = true
                end
            end
        end
        return tbl
    end

    local function setNestedString(root, dotKey, val)
        if type(root) ~= "table" or type(dotKey) ~= "string" or type(val) ~= "string" then return end
        local parts = {}
        for part in dotKey:gmatch("[^%.]+") do parts[#parts + 1] = part end
        if #parts == 0 then return end
        local cur = root
        for i = 1, #parts - 1 do
            local key = parts[i]
            if type(cur[key]) ~= "table" then
                if cur[key] ~= nil then return end
                cur[key] = {}
            end
            cur = cur[key]
        end
        local leaf = parts[#parts]
        if type(cur[leaf]) ~= "string" or cur[leaf] == "" then cur[leaf] = val end
    end

    local function isPlaceholder(val)
        return type(val) == "string" and val:match("^<strings%.[%w_%.]+>$") ~= nil
    end

    local function repairDiseaseObj(obj, stringsRoot)
        if type(obj) ~= "table" then return end
        local id = obj.id
        local disEntry = (type(id) == "string" and type(stringsRoot.diseases) == "table") and stringsRoot.diseases[id] or nil
        if isPlaceholder(obj.name) then
            obj.name = FW.resolveStringRef(obj.name, stringsRoot) or (type(disEntry) == "table" and disEntry.name) or obj.name
        elseif (obj.name == nil or obj.name == id) and type(disEntry) == "table" and type(disEntry.name) == "string" then
            obj.name = disEntry.name
        end
        if isPlaceholder(obj.text) then
            obj.text = FW.resolveStringRef(obj.text, stringsRoot) or (type(disEntry) == "table" and disEntry.description) or obj.text
        elseif (obj.text == nil or obj.text == "") and type(disEntry) == "table" and type(disEntry.description) == "string" then
            obj.text = disEntry.description
        end
    end

    local function repairItemObj(obj, stringsRoot)
        if type(obj) ~= "table" then return end
        if isPlaceholder(obj.name) then obj.name = FW.resolveStringRef(obj.name, stringsRoot) or obj.name end
        if isPlaceholder(obj.text) then obj.text = FW.resolveStringRef(obj.text, stringsRoot) or obj.text end
        if type(obj.events) == "table" then
            for _, ev in pairs(obj.events) do
                if type(ev) == "table" and isPlaceholder(ev.name) then
                    ev.name = FW.resolveStringRef(ev.name, stringsRoot) or ev.name
                end
            end
        end
    end

    local useNativeModApiLoc = (type(ModAPI.addLocalization) == "function")
    local function installLocalizationHooks()
        if locHooksInstalled then return end
        locHooksInstalled = true
        if not useNativeModApiLoc then
            for _, code in ipairs(EN_LANG_MODULES) do
                ModAPI.onModule("lib.localization." .. code, function(tbl) return applyAllForLang(tbl, "en") end)
            end
            ModAPI.onModule("lib.localization.ru_v2", function(tbl) return applyAllForLang(tbl, "ru") end)
        end
        ModAPI.onModule("lib.disease.disease_logic", function(t)
            if type(t) ~= "table" or type(t.getDescription) ~= "function" or rawget(t, "__dayrDiseaseStrGuard") then
                return t
            end
            local origGetDesc = t.getDescription
            t.__dayrDiseaseStrGuard = true
            t.getDescription = function(self, params, ...)
                local res = origGetDesc(self, params, ...)
                if type(res) == "table" and type(_G.strings) == "table" then
                    local srcObj = type(params) == "table" and (params.obj or params) or nil
                    local id = srcObj and srcObj.id
                    local dis = (type(id) == "string" and type(_G.strings.diseases) == "table") and _G.strings.diseases[id] or nil
                    if isPlaceholder(res.name) then
                        res.name = FW.resolveStringRef(res.name, _G.strings) or (type(dis) == "table" and dis.name) or res.name
                    elseif (res.name == id or res.name == "") and type(dis) == "table" and type(dis.name) == "string" then
                        res.name = dis.name
                    end
                    if isPlaceholder(res.text) then
                        res.text = FW.resolveStringRef(res.text, _G.strings) or (type(dis) == "table" and dis.description) or res.text
                    elseif (res.text == "" or res.text == nil) and type(dis) == "table" and type(dis.description) == "string" then
                        res.text = dis.description
                    end
                end
                return res
            end
            return t
        end)
        ModAPI.onGameBoot(function()
            if #registrations == 0 or type(_G.strings) ~= "table" then return end
            local isRu = (_G.strings.language == "ru" or _G.strings.lang == "ru")
                or (type(package.loaded["lib.localization.ru_v2"]) == "table" and type(package.loaded["lib.localization.en_v2"]) ~= "table")
            for _, reg in ipairs(registrations) do
                for _, p in ipairs(isRu and reg.ruPairs or reg.enPairs) do
                    setNestedString(_G.strings, p[1], p[2])
                end
            end
            if type(_G.main) == "table" then
                if type(_G.main.disease) == "table" then
                    local list = _G.main.disease.list
                    if type(list) ~= "table" and type(_G.main.disease.getList) == "function" then
                        local ok, res = pcall(function() return _G.main.disease:getList() end)
                        if ok and type(res) == "table" then list = res end
                    end
                    if type(list) == "table" then
                        for _, obj in pairs(list) do repairDiseaseObj(obj, _G.strings) end
                    end
                end
                if type(_G.main.itemlist) == "table" then
                    local list = _G.main.itemlist.list
                    if type(list) ~= "table" and type(_G.main.itemlist.getList) == "function" then
                        local ok, res = pcall(function() return _G.main.itemlist:getList() end)
                        if ok and type(res) == "table" then list = res end
                    end
                    if type(list) == "table" then
                        for _, obj in pairs(list) do repairItemObj(obj, _G.strings) end
                    end
                end
            end
            local loadedRecipes = package.loaded["lib.recipe.obj_list.recipe_list"]
            if type(loadedRecipes) == "table" then
                for _, rec in ipairs(loadedRecipes) do
                    if type(rec) == "table" and type(rec.craft) == "table" and isPlaceholder(rec.craft.name) then
                        rec.craft.name = FW.resolveStringRef(rec.craft.name, _G.strings) or rec.craft.name
                    end
                end
            end
        end)
    end

    function FW.registerLocalization(modId, spec)
        if type(modId) ~= "string" or modId == "" or type(spec) ~= "table" then return 0 end
        installLocalizationHooks()
        local entry = {
            owner = modId,
            enPairs = buildLocPairs(spec, "en"),
            ruPairs = buildLocPairs(spec, "ru"),
        }
        local replaced = false
        for i, existing in ipairs(registrations) do
            if existing.owner == modId then
                registrations[i] = entry
                replaced = true
                break
            end
        end
        if not replaced then registrations[#registrations + 1] = entry end
        if useNativeModApiLoc and not replaced then
            ModAPI.addLocalization({ en = entry.enPairs, ru_v2 = entry.ruPairs })
        end
        for _, code in ipairs(EN_LANG_MODULES) do
            applyLocPairsToTable(package.loaded["lib.localization." .. code], entry.enPairs)
        end
        applyLocPairsToTable(package.loaded["lib.localization.ru_v2"], entry.ruPairs)
        return #entry.enPairs
    end
end
