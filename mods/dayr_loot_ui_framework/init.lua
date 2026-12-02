local ModAPI = ...
local ID, VERSION = "dayr_loot_ui_framework", "1.1.0"
if not ModAPI or not ModAPI.provide then
    if ModAPI and ModAPI.log then ModAPI.log(ID .. ": requires ModLoader 3.2+") end
    return
end
local FW = { id = ID, version = VERSION }
if not ModAPI.provide(ID, VERSION, FW) then return end

local abs, max, min = math.abs, math.max, math.min
local function clamp(value, low, high) return max(low, min(high, value)) end
function FW.computeGridMetrics(itemCount, panelW, viewH, shk)
    local m = { cols = 4, rows = math.ceil(itemCount / 4), overflow = itemCount > 8,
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
    s.cuePill = display.newRoundedRect(s.cueGroup, -shk * 0.016, 0, shk * 0.044, shk * 0.016, shk * 0.008)
    s.cuePill:setFillColor(0.24, 0.19, 0.12, 0.72)
    s.cuePill.strokeWidth = shk * 0.001
    s.cuePill:setStrokeColor(0.62, 0.48, 0.28, 0.85)
    if type(display.newPolygon) == "function" then
        s.cueChevron = display.newPolygon(s.cueGroup, -shk * 0.016, 0, {
            -shk * 0.010, -shk * 0.003,
            shk * 0.010, -shk * 0.003,
            0, shk * 0.004,
        })
    else
        s.cueChevron = display.newRoundedRect(s.cueGroup, -shk * 0.016, 0, shk * 0.018, shk * 0.004, shk * 0.002)
    end
    s.cueChevron:setFillColor(0.86, 0.74, 0.52, 0.95)
    s.cueGroup.isVisible = false

    s.touchSurface = display.newRect(hostGroup, 0, 0, width - shk * 0.032, height)
    s.touchSurface.alpha = 0
    s.touchSurface:addEventListener("touch", function(e) return touch(s, false, e) end)
    s.railGroup = display.newGroup()
    hostGroup:insert(s.railGroup)
    s.track = display.newRoundedRect(s.railGroup, 0, 0, shk * 0.008, height, shk * 0.004)
    s.track:setFillColor(0.28, 0.22, 0.14, 0.45)
    s.thumb = display.newRoundedRect(s.railGroup, 0, 0, shk * 0.012, height, shk * 0.006)
    s.thumb:setFillColor(0.62, 0.48, 0.28, 0.92)
    s.thumb.strokeWidth = shk * 0.001
    s.thumb:setStrokeColor(0.28, 0.22, 0.14, 0.8)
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
local function safeLayout(fn, screen, reset)
    local ok, err = pcall(fn, screen, reset)
    if not ok then ModAPI.log(ID .. ": " .. tostring(err)) end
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
