-- PC Quality-of-Life Pack (pc_qol v1.0.1)
-- Target: Day R Survival 1.920.1.2+ on Windows PC (ModLoader v2, Lua 5.1)
-- Zero save impact. Auto-skips on mobile platforms.

local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local platform = (ModAPI and ModAPI.platform) or (system and system.getInfo and system.getInfo("platform")) or "unknown"
if platform == "android" or platform == "ios" then
    if ModAPI and ModAPI.log then
        ModAPI.log("pc_qol: skipped on mobile platform `" .. tostring(platform) .. "`")
    end
    return
end

local modKeys = {
    shift = false,
    ctrl = false,
}

if not _G.__pc_qol_modkeys_installed and Runtime and type(Runtime.addEventListener) == "function" then
    _G.__pc_qol_modkeys_installed = true
    Runtime:addEventListener("key", function(event)
        if type(event) == "table" and event.keyName then
            local k = string.lower(tostring(event.keyName))
            local isDown = (event.phase == "down")
            if event.phase == "down" or event.phase == "up" then
                if k == "leftshift" or k == "rightshift" or k == "shift" then
                    modKeys.shift = isDown
                elseif k == "leftcontrol" or k == "rightcontrol" or k == "control" then
                    modKeys.ctrl = isDown
                end
            end
        end
        return false
    end)
end

-- ============================================================================
-- 1. Wider Local & Global Map Zoom (preserves Day R LOD tier counts)
-- ============================================================================
ModAPI.onModule("lib.config.map_config", function(cfg)
    if type(cfg) ~= "table" then
        return cfg
    end

    if type(cfg.zoomList) == "table" and #cfg.zoomList >= 2 then
        cfg.zoomList[1] = math.min(cfg.zoomList[1], 0.0014)
        cfg.zoomList[#cfg.zoomList] = math.max(cfg.zoomList[#cfg.zoomList], 0.48)
    end

    if type(cfg.zoomGlobalList) == "table" and #cfg.zoomGlobalList >= 2 then
        cfg.zoomGlobalList[1] = math.min(cfg.zoomGlobalList[1], 0.06)
        cfg.zoomGlobalList[#cfg.zoomGlobalList] = math.max(cfg.zoomGlobalList[#cfg.zoomGlobalList], 1.15)
    end

    ModAPI.log("pc_qol: widened map_config zoom range")
    return cfg
end)

-- ============================================================================
-- 2. ScrollView Tracking & Mouse Wheel UI Scrolling
-- ============================================================================
local scrollRegistry = setmetatable({}, { __mode = "k" })
local scrollOrder = 0

local function isVisibleInHierarchy(node)
    local cur = node
    for _ = 1, 32 do
        if type(cur) ~= "table" and type(cur) ~= "userdata" then
            return false
        end
        if cur.removeSelf == nil then
            return false
        end
        if cur.isVisible == false then
            return false
        end
        local alpha = tonumber(cur.alpha)
        if alpha ~= nil and alpha <= 0.01 then
            return false
        end
        if cur.parent == nil then
            return true
        end
        cur = cur.parent
    end
    return false
end

local function getScrollDims(sv)
    local visW = tonumber(sv.width) or 0
    local visH = tonumber(sv.height) or 0
    local viewW = 0
    local viewH = 0

    if type(sv.getViewHeight) == "function" then
        local okH, resH = pcall(sv.getViewHeight, sv)
        if okH and type(resH) == "number" then
            viewH = resH
        end
    end
    if viewH <= 0 and type(sv._view) == "table" and type(sv._view.contentHeight) == "number" then
        viewH = sv._view.contentHeight
    end

    if type(sv.getViewWidth) == "function" then
        local okW, resW = pcall(sv.getViewWidth, sv)
        if okW and type(resW) == "number" then
            viewW = resW
        end
    end
    if viewW <= 0 and type(sv._view) == "table" and type(sv._view.contentWidth) == "number" then
        viewW = sv._view.contentWidth
    end

    return visW, visH, viewW, viewH
end

local function isPointInsideBounds(bounds, x, y)
    if type(bounds) ~= "table" or type(x) ~= "number" or type(y) ~= "number" then
        return false
    end
    if type(bounds.xMin) ~= "number" or type(bounds.xMax) ~= "number"
        or type(bounds.yMin) ~= "number" or type(bounds.yMax) ~= "number" then
        return false
    end
    return x >= bounds.xMin and x <= bounds.xMax and y >= bounds.yMin and y <= bounds.yMax
end

local function findBestScrollView(mx, my, allowFallback)
    local bestHit = nil
    local bestHitOrder = -1
    local bestFallback = nil
    local bestFallbackOrder = -1

    for sv, order in pairs(scrollRegistry) do
        if isVisibleInHierarchy(sv) then
            local visW, visH, viewW, viewH = getScrollDims(sv)
            local canV = (sv.verticalScrollDisabled ~= true) and (viewH > visH + 2) and (type(sv.setScrollPosY) == "function")
            local canH = (sv.horizontalScrollDisabled ~= true) and (viewW > visW + 2) and (type(sv.setScrollPosX) == "function")
            if canV or canH then
                if isPointInsideBounds(sv.contentBounds, mx, my) then
                    if order > bestHitOrder then
                        bestHit = sv
                        bestHitOrder = order
                    end
                elseif allowFallback and order > bestFallbackOrder then
                    bestFallback = sv
                    bestFallbackOrder = order
                end
            end
        end
    end

    return bestHit or bestFallback
end

local function scrollViewByWheel(sv, scrollY, isShift)
    local visW, visH, viewW, viewH = getScrollDims(sv)
    local mult = isShift and 2.2 or 1.0

    local maxY = math.max(0, viewH - visH)
    if sv.verticalScrollDisabled ~= true and maxY > 2 and type(sv.setScrollPosY) == "function" then
        local curY = 0
        if type(sv.getScrollPosY) == "function" then
            local okY, yVal = pcall(sv.getScrollPosY, sv)
            if okY and type(yVal) == "number" then
                curY = yVal
            end
        end
        local step = math.max(90, math.min(240, visH * 0.28)) * mult
        -- Windows Solar2D: scrollY > 0 means wheel scrolled down -> scroll content upward (negative Y)
        local dir = (scrollY > 0) and -1 or 1
        local newY = math.max(-maxY, math.min(0, curY + dir * step))
        pcall(sv.setScrollPosY, sv, newY, 60)
        if type(sv.updateScrollHints) == "function" then
            pcall(sv.updateScrollHints, sv)
        end
        return true
    end

    local maxX = math.max(0, viewW - visW)
    if sv.horizontalScrollDisabled ~= true and maxX > 2 and type(sv.setScrollPosX) == "function" then
        local curX = 0
        if type(sv.getScrollPosX) == "function" then
            local okX, xVal = pcall(sv.getScrollPosX, sv)
            if okX and type(xVal) == "number" then
                curX = xVal
            end
        end
        local step = math.max(90, math.min(240, visW * 0.28)) * mult
        local dir = (scrollY > 0) and -1 or 1
        local newX = math.max(-maxX, math.min(0, curX + dir * step))
        pcall(sv.setScrollPosX, sv, newX, 60)
        if type(sv.updateScrollHints) == "function" then
            pcall(sv.updateScrollHints, sv)
        end
        return true
    end

    return false
end

ModAPI.onModule("lib.interface.obj", function(obj)
    if type(obj) ~= "table" or type(obj.newScrollView) ~= "function" then
        return obj
    end
    if not _G.__pc_qol_scroll_wrapped then
        _G.__pc_qol_scroll_wrapped = true
        local origNewScrollView = obj.newScrollView
        obj.newScrollView = function(...)
            local sv = origNewScrollView(...)
            if type(sv) == "table" or type(sv) == "userdata" then
                scrollOrder = scrollOrder + 1
                scrollRegistry[sv] = scrollOrder
            end
            return sv
        end
        ModAPI.log("pc_qol: wrapped lib.interface.obj.newScrollView for mouse-wheel UI scrolling")
    end
    return obj
end)

-- ============================================================================
-- 3. Help Overlay (F9) & Fullscreen Toggle (F11) & Camera Helpers
-- ============================================================================
local helpOverlayGroup = nil

local function newQolVanillaImage(parent, relPath, cx, cy, iw, ih)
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

local function loadQolFont(ttfName, boldFallback)
    if type(native) == "table" then
        if type(native.newFont) == "function" then
            local ok, f = pcall(native.newFont, ttfName)
            if ok and f then return f end
        end
        return (boldFallback and native.systemFontBold) or native.systemFont or "Arial"
    end
    return "Arial"
end

local function closeHelpOverlay()
    if helpOverlayGroup then
        pcall(function()
            if helpOverlayGroup.removeSelf then
                helpOverlayGroup:removeSelf()
            end
        end)
        helpOverlayGroup = nil
        return true
    end
    return false
end

local function toggleHelpOverlay()
    if closeHelpOverlay() then
        return
    end
    if type(display) ~= "table" or type(display.newGroup) ~= "function" then
        return
    end

    local cx = tonumber(display.contentCenterX) or 640
    local cy = tonumber(display.contentCenterY) or 360
    local cw = tonumber(display.actualContentWidth) or tonumber(display.contentWidth) or 1280
    local ch = tonumber(display.actualContentHeight) or tonumber(display.contentHeight) or 720
    local U = math.max(0.55, math.min(1.25, math.min(cw, ch) / 1080.0))
    local cardW = math.min(840, math.max(540, cw * 0.72))
    local cardH = math.min(680, math.max(470, ch * 0.84))

    local group = display.newGroup()
    helpOverlayGroup = group

    local backdrop = newQolVanillaImage(group, "image/texture/bg_net.jpg", cx, cy, cw * 1.5, ch * 1.5)
    if backdrop then
        backdrop:setFillColor(0.8, 0.8, 0.8, 0.90)
    else
        backdrop = display.newRect(group, cx, cy, cw * 2, ch * 2)
        if backdrop and backdrop.setFillColor then backdrop:setFillColor(0, 0, 0, 0.68) end
    end
    if backdrop and backdrop.addEventListener then
        backdrop:addEventListener("tap", function()
            closeHelpOverlay()
            return true
        end)
        backdrop:addEventListener("touch", function()
            return true
        end)
    end

    local panel = newQolVanillaImage(group, "image/texture/bg_paper.jpg", cx, cy, cardW, cardH)
    if panel then
        panel:setFillColor(1.0, 0.90, 0.80, 1)
    else
        panel = display.newRect(group, cx, cy, cardW, cardH)
        if panel and panel.setFillColor then panel:setFillColor(0.76, 0.64, 0.48, 0.98) end
    end
    if panel and panel.addEventListener then
        panel:addEventListener("tap", function() return true end)
        panel:addEventListener("touch", function() return true end)
    end

    local edgeT = math.max(8, math.min(14, 12 * U))
    local topE = newQolVanillaImage(group, "image/texture/edge_leather.png", cx, cy - cardH * 0.5 + edgeT * 0.5, cardW, edgeT)
    if topE then topE.yScale = -1 end
    newQolVanillaImage(group, "image/texture/edge_leather.png", cx, cy + cardH * 0.5 - edgeT * 0.5, cardW, edgeT)
    local leftE = newQolVanillaImage(group, "image/texture/edge_leather.png", cx - cardW * 0.5 + edgeT * 0.5, cy, cardH, edgeT)
    if leftE then leftE.rotation = 90 end
    local rightE = newQolVanillaImage(group, "image/texture/edge_leather.png", cx + cardW * 0.5 - edgeT * 0.5, cy, cardH, edgeT)
    if rightE then rightE.rotation = -90 end

    local cSz = math.max(24, math.min(44, 38 * U))
    local corners = { { -1, -1, 0 }, { 1, -1, 90 }, { 1, 1, 180 }, { -1, 1, -90 } }
    for _, c in ipairs(corners) do
        local ci = newQolVanillaImage(group, "image/interface/leather_corner.png",
            cx + c[1] * (cardW * 0.5 - cSz * 0.42), cy + c[2] * (cardH * 0.5 - cSz * 0.42), cSz, cSz)
        if ci then ci.rotation = c[3] end
    end

    local titleFont = loadQolFont("russo_one.ttf", true)
    local monoFont  = loadQolFont("freemono_bold.ttf", true)
    local bodyFont  = loadQolFont("freemono.ttf", false)

    local hdrH = math.max(40, cardH * 0.088)
    local titleY = cy - cardH * 0.5 + edgeT + hdrH * 0.5 + 6
    local hdrW = cardW - edgeT * 2 - 20
    local hdrBg = newQolVanillaImage(group, "image/interface/bg/name_bg.png", cx, titleY, hdrW, hdrH)
    if hdrBg then hdrBg:setFillColor(0.22, 0.14, 0.07, 0.92) end

    local helpSz = math.floor(hdrH * 0.56)
    local helpIc = newQolVanillaImage(group, "image/interface/icon/icon_help.png", cx - hdrW * 0.5 + helpSz * 0.85, titleY, helpSz, helpSz)
    if helpIc then helpIc:setFillColor(0.98, 0.88, 0.58, 0.96) end

    local title = display.newText({
        parent = group,
        text = "SURVIVOR FIELD CONTROLS  [F9]",
        x = cx - hdrW * 0.5 + helpSz * 1.55,
        y = titleY,
        font = titleFont,
        fontSize = math.max(15, math.floor(hdrH * 0.42)),
    })
    if title then
        pcall(function() title.anchorX = 0 end)
        if title.setFillColor then title:setFillColor(1.0, 0.92, 0.74) end
    end

    local closeSz = math.floor(hdrH * 0.78)
    local closeX = cx + hdrW * 0.5 - closeSz * 0.62
    local closeBtn = newQolVanillaImage(group, "image/interface/buttons/button2.png", closeX, titleY, closeSz, closeSz)
    if closeBtn then
        closeBtn:setFillColor(0.82, 0.36, 0.30, 1)
        closeBtn:addEventListener("tap", function() closeHelpOverlay(); return true end)
        closeBtn:addEventListener("touch", function(e)
            if e.phase == "ended" then closeHelpOverlay() end
            return true
        end)
    end
    newQolVanillaImage(group, "image/interface/buttons/shop_button2.png", closeX, titleY, closeSz * 0.58, closeSz * 0.58)

    local rows = {
        { "I  /  Tab", "Inventory" },
        { "E", "Equipment" },
        { "C", "Camp" },
        { "Q  /  J", "Quests / Journal" },
        { "G", "Ground / Drop List" },
        { "B", "Caps Shop" },
        { "P", "Character / Perks" },
        { "WASD  /  Arrows", "Pan overworld map" },
        { "Home  /  Space", "Recenter camera on survivor" },
        { "Wheel  /  Ctrl+Wheel", "Smooth / fast map zoom" },
        { "Wheel / Shift+Wheel", "Scroll UI lists (fast with Shift)" },
        { "Right-Click / Esc", "Close active modal or dialog" },
        { "F11", "Toggle Fullscreen / Windowed" },
        { "F9", "Toggle this Field Manual" },
    }

    local listTop = titleY + hdrH * 0.5 + 18
    local listBottom = cy + cardH * 0.5 - edgeT - 16
    local rowStep = (listBottom - listTop) / #rows
    local keyBadgeW = cardW * 0.34
    local keyCenterX = cx - cardW * 0.43 + keyBadgeW * 0.5
    local rightX = cx - cardW * 0.04

    for i, pair in ipairs(rows) do
        local y = listTop + (i - 0.5) * rowStep
        if i > 1 then
            local div = newQolVanillaImage(group, "image/texture/dotted_line.png", cx, y - rowStep * 0.5, hdrW * 0.96, 2)
            if div then div:setFillColor(0, 0, 0, 0.32) end
        end

        local badgeH = math.min(26, rowStep * 0.78)
        local keyBg = newQolVanillaImage(group, "image/interface/bg/currency_bg3.png", keyCenterX, y, keyBadgeW, badgeH)
        if not keyBg then
            keyBg = display.newRect(group, keyCenterX, y, keyBadgeW, badgeH)
            if keyBg and keyBg.setFillColor then keyBg:setFillColor(0.14, 0.10, 0.05, 0.90) end
        end

        local kTxt = display.newText({
            parent = group,
            text = pair[1],
            x = keyCenterX,
            y = y,
            width = keyBadgeW - 12,
            font = monoFont,
            fontSize = math.max(12, math.min(15, math.floor(badgeH * 0.56))),
            align = "center",
        })
        if kTxt and kTxt.setFillColor then
            kTxt:setFillColor(0.98, 0.91, 0.72)
        end

        local vTxt = display.newText({
            parent = group,
            text = pair[2],
            x = rightX,
            y = y,
            width = cardW * 0.46,
            font = bodyFont,
            fontSize = math.max(13, math.min(16, math.floor(rowStep * 0.52))),
            align = "left",
        })
        if vTxt then
            pcall(function() vTxt.anchorX = 0 end)
            if vTxt.setFillColor then vTxt:setFillColor(0.16, 0.11, 0.05) end
        end
    end
end

local function toggleFullscreen()
    if type(native) ~= "table" or type(native.getProperty) ~= "function" or type(native.setProperty) ~= "function" then
        return
    end
    local okGet, mode = pcall(native.getProperty, "windowMode")
    if not okGet then
        return
    end
    local nextMode = (mode == "fullscreen") and "normal" or "fullscreen"
    local okSet = pcall(native.setProperty, "windowMode", nextMode)
    if okSet then
        ModAPI.log("pc_qol: windowMode -> " .. tostring(nextMode))
    end
end

local function isMapInteractive(control)
    if type(control) ~= "table" or type(control.checkMapKeyEvent) ~= "function" then
        return false
    end
    local ok, res = pcall(control.checkMapKeyEvent, control)
    return ok and res == true
end

local function isTutorialFixedMap()
    if type(main) ~= "table" or type(main.tutorial) ~= "table" then
        return false
    end
    if type(main.tutorial.isFixedMap) == "function" then
        local ok, fixed = pcall(main.tutorial.isFixedMap, main.tutorial)
        return ok and fixed == true
    end
    return false
end

local function zoomMapByFactor(control, factor)
    if not isMapInteractive(control) or isTutorialFixedMap() then
        return false
    end
    if type(main) ~= "table" or type(main.map) ~= "table" then
        return false
    end
    local g = main.map.group
    if (type(g) ~= "table" and type(g) ~= "userdata") or type(g.xScale) ~= "number" then
        return false
    end
    if type(main.map.zoom) == "function" then
        pcall(main.map.zoom, main.map, { scale = g.xScale * factor })
    end
    if type(main.map.update) == "function" then
        pcall(main.map.update, main.map)
    end
    return true
end

local function recenterOnPlayer()
    if type(main) ~= "table" or type(main.map) ~= "table" then
        return false
    end
    if type(main.map.move) == "function" then
        pcall(main.map.move, main.map, { time = 220 })
        return true
    end
    return false
end

-- ============================================================================
-- 4. Unified Mouse Handler (replaces vanilla map wheel listener cleanly)
-- ============================================================================
local controlMasterRef = nil
local prevRightDown = false

local function canRightClickCloseModal()
    if type(main) ~= "table" or type(main.interface) ~= "table" then
        return false
    end
    if type(main.cache) == "table" and type(main.cache.get) == "function" then
        local okR, restricted = pcall(main.cache.get, main.cache, "isBackActionRestricted")
        if okR and restricted then
            return false
        end
    end
    if type(main.character) == "table" and type(main.character.get) == "function" then
        local okT, tut = pcall(main.character.get, main.character, "tutorialInfo")
        if okT and tut then
            return false
        end
    end
    return type(main.interface.closeCurrentInterface) == "function"
end

local function onPcMouseEvent(event)
    if type(event) ~= "table" then
        return false
    end

    -- Edge-triggered Right-Click to close Help Overlay or open modal (never opens Settings on bare map)
    local isRightDown = (event.isSecondaryButtonDown == true)
    if isRightDown and not prevRightDown then
        prevRightDown = true
        if helpOverlayGroup then
            closeHelpOverlay()
            return true
        end
        if controlMasterRef and not isMapInteractive(controlMasterRef) and canRightClickCloseModal() then
            pcall(main.interface.closeCurrentInterface, main.interface, { isBackAction = true })
            return true
        end
    elseif not isRightDown then
        prevRightDown = false
    end

    -- Mouse wheel handling
    local scrollY = tonumber(event.scrollY) or 0
    if math.abs(scrollY) > 0.05 then
        if helpOverlayGroup then
            return true
        end

        local onMap = isMapInteractive(controlMasterRef)
        local sv = findBestScrollView(event.x, event.y, not onMap)
        if sv then
            scrollViewByWheel(sv, scrollY, modKeys.shift)
            return true
        end

        if onMap and not isTutorialFixedMap() and type(main) == "table" and type(main.map) == "table" then
            if type(main.map.global) == "table"
                and type(main.map.global.checkOpen) == "function"
                and main.map.global:checkOpen() then
                local gg = main.map.global.group
                if (type(gg) == "table" or type(gg) == "userdata")
                    and type(gg.xScale) == "number"
                    and type(main.map.global.zoom) == "function" then
                    local gFactor = modKeys.ctrl
                        and (scrollY > 0 and 0.72 or 1.38)
                        or (scrollY > 0 and 0.88 or 1.14)
                    pcall(main.map.global.zoom, main.map.global, { scale = gg.xScale * gFactor })
                    if type(main.map.global.update) == "function" then
                        pcall(main.map.global.update, main.map.global)
                    end
                    return true
                end
            end

            local factor = modKeys.ctrl
                and (scrollY > 0 and 0.72 or 1.38)
                or (scrollY > 0 and 0.88 or 1.14)
            zoomMapByFactor(controlMasterRef, factor)
            return true
        end
    end

    return false
end

ModAPI.onModule("lib.control._control_master", function(control)
    if type(control) ~= "table" then
        return control
    end
    controlMasterRef = control

    if not _G.__pc_qol_mouse_wrapped and type(control.initAll) == "function" then
        _G.__pc_qol_mouse_wrapped = true
        local origInitAll = control.initAll

        control.initAll = function(self, ...)
            controlMasterRef = self or control
            local replacedMouse = false

            if Runtime and type(Runtime.addEventListener) == "function" then
                local origAdd = Runtime.addEventListener
                Runtime.addEventListener = function(rt, eventName, listener, ...)
                    if eventName == "mouse" then
                        replacedMouse = true
                        return origAdd(rt, "mouse", onPcMouseEvent, ...)
                    end
                    return origAdd(rt, eventName, listener, ...)
                end
                local okInit, errInit = pcall(origInitAll, self, ...)
                Runtime.addEventListener = origAdd
                if not okInit then
                    error(errInit)
                end
            else
                origInitAll(self, ...)
            end

            if not replacedMouse and not _G.__pc_qol_mouse_attached and Runtime and type(Runtime.addEventListener) == "function" then
                _G.__pc_qol_mouse_attached = true
                Runtime:addEventListener("mouse", onPcMouseEvent)
            end
        end
        ModAPI.log("pc_qol: hooked lib.control._control_master.initAll for unified PC mouse control")
    end

    return control
end)

-- ============================================================================
-- 5. PC Hotkeys, Arrow Panning, Home/Idle-Space Recenter, Keyboard Zoom
-- ============================================================================
local function isCutsceneOrDreamOpen()
    if type(main) ~= "table" or type(main.interface) ~= "table" or type(main.interface.getObj) ~= "function" then
        return false
    end
    for _, uiId in ipairs({ "cutscene", "dream" }) do
        local ok, obj = pcall(main.interface.getObj, main.interface, uiId)
        if ok and type(obj) == "table" and obj.isOpen then
            return true
        end
    end
    return false
end

local function isPlayerMovingOrHasTarget()
    if type(main) ~= "table" or type(main.cache) ~= "table" or type(main.cache.get) ~= "function" then
        return false
    end
    local okGo, isGoing = pcall(main.cache.get, main.cache, "go")
    local okLast, isLast = pcall(main.cache.get, main.cache, "isLastStep")
    if (okGo and isGoing) and not (okLast and isLast) then
        return true
    end
    local okTgt, targetPos = pcall(main.cache.get, main.cache, "targetPos")
    local okPos, curPos = false, nil
    if type(main.character) == "table" and type(main.character.get) == "function" then
        okPos, curPos = pcall(main.character.get, main.character, "position")
    end
    if okTgt and type(targetPos) == "table" and okPos and type(curPos) == "table" then
        if targetPos.x ~= curPos.x or targetPos.y ~= curPos.y then
            return true
        end
    end
    return false
end

ModAPI.onModule("lib.control.control_gpg", function(control)
    if type(control) ~= "table" or type(control.keyDownTable) ~= "table" then
        return control
    end
    controlMasterRef = control

    local kd = control.keyDownTable
    local ku = type(control.keyUpTable) == "table" and control.keyUpTable or nil

    -- Panel hotkeys (only register if not already assigned unless explicitly desired)
    local panelKeys = {
        i = "inventory",
        tab = "inventory",
        e = "equipment",
        c = "camp",
        q = "quest",
        j = "quest",
        g = "droplist",
        b = "shop",
        p = "character",
    }
    for keyName, catName in pairs(panelKeys) do
        if kd[keyName] == nil then
            kd[keyName] = function()
                if helpOverlayGroup then
                    closeHelpOverlay()
                    return
                end
                if type(control.checkBottomMenuKeyEvent) == "function" and control:checkBottomMenuKeyEvent() then
                    if type(control.onBottomMenuAction) == "function" then
                        control:onBottomMenuAction(catName)
                    end
                end
            end
        end
    end

    -- Arrow-key map panning mirroring W / A / S / D
    local arrowPairs = {
        { "up", "w" },
        { "left", "a" },
        { "down", "s" },
        { "right", "d" },
    }
    for _, pair in ipairs(arrowPairs) do
        local arrow, wasd = pair[1], pair[2]
        if kd[arrow] == nil and type(kd[wasd]) == "function" then
            kd[arrow] = kd[wasd]
        end
        if ku and ku[arrow] == nil and type(ku[wasd]) == "function" then
            ku[arrow] = ku[wasd]
        end
    end

    -- Keyboard zoom (+/-)
    local zoomInFn = function()
        zoomMapByFactor(control, 1.18)
    end
    local zoomOutFn = function()
        zoomMapByFactor(control, 0.84)
    end
    if kd["="] == nil then kd["="] = zoomInFn end
    if kd["+"] == nil then kd["+"] = zoomInFn end
    if kd["numPadAdd"] == nil then kd["numPadAdd"] = zoomInFn end
    if kd["-"] == nil then kd["-"] = zoomOutFn end
    if kd["numPadSubtract"] == nil then kd["numPadSubtract"] = zoomOutFn end

    -- Home recenter
    if kd["home"] == nil then
        kd["home"] = function()
            if isMapInteractive(control) then
                recenterOnPlayer()
            end
        end
    end

    -- Idle Space recenter (keeps vanilla stop-move / target-player / cutscene-skip behavior intact)
    if type(kd["space"]) == "function" and not kd.__pc_qol_space_wrapped then
        local origSpace = kd["space"]
        kd["space"] = function(...)
            if isMapInteractive(control) and not isCutsceneOrDreamOpen() and not isPlayerMovingOrHasTarget() then
                if recenterOnPlayer() then
                    return
                end
            end
            return origSpace(...)
        end
        kd.__pc_qol_space_wrapped = true
    end

    -- Escape / Back closes Help Overlay first when open
    for _, backKey in ipairs({ "escape", "back" }) do
        if type(kd[backKey]) == "function" and not kd["__pc_qol_" .. backKey] then
            local origFn = kd[backKey]
            kd[backKey] = function(...)
                if helpOverlayGroup then
                    closeHelpOverlay()
                    return
                end
                return origFn(...)
            end
            kd["__pc_qol_" .. backKey] = true
        end
    end

    ModAPI.log("pc_qol: installed PC hotkeys, arrow panning, keyboard zoom, and Home/idle-Space recenter")
    return control
end)

ModAPI.addKeybind("f11", toggleFullscreen)
ModAPI.addKeybind("f9", toggleHelpOverlay)

ModAPI.log("pc_qol: initialized v1.0.0 on platform `" .. tostring(platform) .. "`")
