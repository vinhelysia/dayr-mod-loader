-- Offline Item Spawner (Android) v1.0.0
-- Touch-first item spawner mod menu for Day R Survival 1.920.1.2+ on Android (offline saves only).
local ModAPI = (...) or _G.ModAPI
local MOD_ID = "item_spawner_android"

local platform = (ModAPI and ModAPI.platform)
    or (type(system) == "table" and type(system.getInfo) == "function" and system.getInfo("platform"))
    or "unknown"

if platform == "win32" or platform == "macos" or platform == "linux" then
    if ModAPI and ModAPI.log then
        ModAPI.log(MOD_ID .. ": skipped on desktop platform (" .. tostring(platform) .. ")")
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
    { id = "all", label = "All" },
    { id = "weapons", label = "Weapons" },
    { id = "medicine", label = "Med" },
    { id = "equipment", label = "Equip" },
    { id = "provisions", label = "Food" },
    { id = "tools", label = "Tools" },
    { id = "transport", label = "Vehicle" },
    { id = "components", label = "Parts" },
    { id = "quests", label = "Quest" },
    { id = "currency", label = "Caps" },
    { id = "other", label = "Other" },
}

local QTY_PRESETS = {
    { label = "1", value = 1 },
    { label = "10", value = 10 },
    { label = "50", value = 50 },
    { label = "100", value = 100 },
    { label = "500", value = 500 },
    { label = "1K", value = 1000 },
}

local function classifyItem(obj)
    if type(obj) ~= "table" then return "other" end
    if obj.isCaps or obj.isCurrency or (type(obj.checkCurrency) == "function" and obj:checkCurrency()) then
        return "currency"
    end
    local t = type(obj.tagTable) == "table" and obj.tagTable or {}
    if t.weapon or t.ammo or t.broken_weapon or t.category_weapon then
        return "weapons"
    end
    if t.medicine_tag then
        return "medicine"
    end
    if (t.category_equipment and not t.weapon and not t.ammo and not t.broken_weapon)
        or t.flashlight_tag or t.backpack then
        return "equipment"
    end
    if t.food or t.cooking_tag then
        return "provisions"
    end
    if t.transport_tag then
        return "transport"
    end
    if t.category_tools and not t.corpse and not t.building_tag
        and not t.category_equipment and not t.category_quest then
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

local function resolveItemName(obj)
    if type(obj) ~= "table" then return "" end
    local name = obj.name
    if (type(name) ~= "string" or name == "" or name:match("^<strings%."))
        and type(_G.strings) == "table" and type(obj.id) == "string" then
        local entry = _G.strings[obj.id]
        if type(entry) == "table" and type(entry.name) == "string" and entry.name ~= "" then
            name = entry.name
        end
    end
    if type(name) ~= "string" or name == "" then
        name = tostring(obj.id or "unknown")
    end
    return name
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
            if showHidden or not obj.isHideUI then
                local name = resolveItemName(obj)
                out[#out + 1] = {
                    id = obj.id,
                    name = name,
                    nameLower = string.lower(name),
                    idLower = string.lower(obj.id),
                    category = classifyItem(obj),
                    pos = type(obj.posInList) == "number" and obj.posInList or 999999,
                    obj = obj,
                }
            end
        end
    end
    table.sort(out, function(a, b)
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
    local perPage = max(1, floor(pageSize or 12))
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
    if type(mainTbl.interface.getObj) == "function" then
        for _, uiId in ipairs({ "main_menu", "loading", "loading_game", "profile", "game_new", "game_new_first" }) do
            local obj = mainTbl.interface:getObj(uiId)
            if type(obj) == "table" and obj.isOpen then
                return false, "menu"
            end
        end
    end
    return true, "ok"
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
        return false, "Tap an item to select"
    end
    local qty = floor(tonumber(quantity) or 0)
    if qty < 1 then qty = 1 end
    if qty > 99999999 then qty = 99999999 end

    local mainTbl = _G.main
    local ok, err = pcall(function()
        if itemObj.isCaps then
            if type(mainTbl.profile) == "table" and type(mainTbl.profile.addCaps) == "function" then
                mainTbl.profile:addCaps(qty)
                if type(mainTbl.profile.save) == "function" then
                    pcall(function() mainTbl.profile:save() end)
                end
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
        else
            mainTbl.inventory.add({ id = itemObj.id, quantity = qty, depreciation = 0 })
        end
    end)
    if not ok then
        return false, "Spawn error: " .. tostring(err)
    end

    if type(mainTbl.interface) == "table" and type(mainTbl.interface.update) == "function" then
        for _, uiId in ipairs({ "inventory", "droplist", "game_top", "game_bottom", "equipment" }) do
            pcall(function() mainTbl.interface:update(uiId) end)
        end
    end
    if type(mainTbl.game) == "table" and type(mainTbl.game.save) == "function" then
        pcall(function() mainTbl.game:save() end)
    end
    return true, "Spawned " .. tostring(qty) .. "x " .. resolveItemName(itemObj)
end

local function readSafeInsets()
    local top, left, bottom, right = 0, 0, 0, 0
    if type(display) == "table" and type(display.getSafeAreaInsets) == "function" then
        local ok, t, l, b, r = pcall(display.getSafeAreaInsets)
        if ok then
            top = type(t) == "number" and max(0, t) or 0
            left = type(l) == "number" and max(0, l) or 0
            bottom = type(b) == "number" and max(0, b) or 0
            right = type(r) == "number" and max(0, r) or 0
        end
    end
    return top, left, bottom, right
end

local function computeLayout(sw, sh, swk, shk, topIn, leftIn, bottomIn, rightIn)
    sw = (type(sw) == "number" and sw > 0) and sw or 1920
    sh = (type(sh) == "number" and sh > 0) and sh or 1080
    swk = (type(swk) == "number" and swk > 0) and swk or min(sw, sh * 16 / 9)
    shk = (type(shk) == "number" and shk > 0) and shk or min(sh, sw * 9 / 16)

    local tIn = max(0, topIn or 0)
    local lIn = max(0, leftIn or 0)
    local bIn = max(0, bottomIn or 0)
    local rIn = max(0, rightIn or 0)

    local margin = max(8, shk * 0.015)
    local safeLeft = lIn + margin
    local safeRight = sw - rIn - margin
    local safeTop = tIn + margin
    local safeBottom = sh - bIn - margin

    local panelW = max(320, safeRight - safeLeft)
    local panelH = max(240, safeBottom - safeTop)
    local cx = (safeLeft + safeRight) * 0.5
    local cy = (safeTop + safeBottom) * 0.5
    local innerPad = shk * 0.014

    local topH = shk * 0.088
    local catH = shk * 0.115
    local pageH = shk * 0.068
    local dockH = shk * 0.145
    local gridTop = safeTop + topH + catH + innerPad * 2.5
    local gridBottom = safeBottom - dockH - pageH - innerPad * 2.5
    local gridH = max(shk * 0.25, gridBottom - gridTop)

    return {
        sw = sw, sh = sh, swk = swk, shk = shk,
        safeLeft = safeLeft, safeRight = safeRight,
        safeTop = safeTop, safeBottom = safeBottom,
        cx = cx, cy = cy,
        panelW = panelW, panelH = panelH,
        innerPad = innerPad,
        topH = topH,
        topY = safeTop + innerPad + topH * 0.5,
        catH = catH,
        catTop = safeTop + innerPad * 1.5 + topH,
        gridTop = gridTop,
        gridBottom = gridBottom,
        gridW = panelW - innerPad * 2,
        gridH = gridH,
        pageH = pageH,
        pageY = gridBottom + innerPad * 0.6 + pageH * 0.5,
        dockH = dockH,
        dockY = safeBottom - innerPad * 0.6 - dockH * 0.5,
        cols = 4,
        rows = 3,
    }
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
            iconWidth = boxSize * 0.84,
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
        else
            okImg, img = pcall(display.newImage, holder, path)
        end
        if okImg and type(img) == "table" and (img.width or 0) > 0 and (img.height or 0) > 0 then
            local s = min((boxSize * 0.82) / img.width, (boxSize * 0.82) / img.height)
            img.xScale, img.yScale = s, s
            img.x, img.y = 0, 0
            created = true
        elseif type(img) == "table" and img.removeSelf then
            pcall(function() img:removeSelf() end)
        end
    end

    if not created then
        local box = display.newRoundedRect(holder, 0, 0, boxSize * 0.72, boxSize * 0.72, 4)
        box:setFillColor(0.22, 0.24, 0.19, 0.9)
        box.strokeWidth = 1.5
        box:setStrokeColor(0.60, 0.50, 0.30, 0.8)
        local font = (type(native) == "table" and native.systemFontBold) or "Arial"
        local short = string.upper(string.sub(tostring(fallbackLabel or itemObj.id or "?"), 1, 2))
        local lbl = display.newText(holder, short, 0, 0, font, max(10, boxSize * 0.30))
        lbl:setFillColor(0.88, 0.80, 0.60)
    end
    return holder
end

_G.__dayr_spawner_android_api = {
    CATEGORY_LIST = CATEGORY_LIST,
    QTY_PRESETS = QTY_PRESETS,
    classifyItem = classifyItem,
    buildCatalog = buildCatalog,
    filterCatalog = filterCatalog,
    paginate = paginate,
    isInOfflineGame = isInOfflineGame,
    spawnItem = spawnItem,
    computeLayout = computeLayout,
}

local ui = {
    isOpen = false,
    category = "all",
    query = "",
    showHidden = false,
    page = 1,
    qty = 1,
    selectedItem = nil,
    catalog = nil,
    filtered = {},
    statusText = "",
    statusColor = { 0.75, 0.78, 0.68 },
    rootGroup = nil,
    bodyGroup = nil,
    searchField = nil,
    floatBtn = nil,
    floatX = nil,
    floatY = nil,
}

local function getFont(bold)
    if type(native) ~= "table" then return "Arial" end
    return (bold and native.systemFontBold) or native.systemFont or "Arial"
end

local function makeButton(parent, x, y, w, h, label, bgCol, strokeCol, textCol, fontSize, onTap)
    local g = display.newGroup()
    parent:insert(g)
    g.x, g.y = x, y
    local bg = display.newRoundedRect(g, 0, 0, w, h, max(4, min(w, h) * 0.18))
    bg:setFillColor(bgCol[1], bgCol[2], bgCol[3], bgCol[4] or 1)
    bg.strokeWidth = 1.6
    bg:setStrokeColor(strokeCol[1], strokeCol[2], strokeCol[3], strokeCol[4] or 1)
    local txt = display.newText({
        parent = g,
        text = label,
        x = 0,
        y = 0,
        width = max(10, w - 8),
        align = "center",
        font = getFont(true),
        fontSize = fontSize,
    })
    txt:setFillColor(textCol[1], textCol[2], textCol[3], textCol[4] or 1)

    g:addEventListener("touch", function(e)
        if e.phase == "began" then
            bg.alpha = 0.72
            return true
        elseif e.phase == "ended" or e.phase == "cancelled" then
            bg.alpha = 1
            if e.phase == "ended" and type(onTap) == "function" then
                onTap()
            end
            return true
        end
        return true
    end)
    g:addEventListener("tap", function() return true end)
    return g, bg, txt
end

local function setStatus(msg, isError)
    ui.statusText = tostring(msg or "")
    ui.statusColor = isError and { 0.96, 0.45, 0.40 } or { 0.62, 0.88, 0.42 }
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

local function destroySearchField()
    if ui.searchField then
        local tf = ui.searchField
        ui.searchField = nil
        pcall(function()
            if type(native) == "table" and type(native.setKeyboardFocus) == "function" then
                native.setKeyboardFocus(nil)
            end
        end)
        pcall(function() if tf.removeSelf then tf:removeSelf() end end)
    end
end

local destroyMenu
local rebuildBody
local updateFloatingButton

local function buildSearchField(root, cx, cy, w, h)
    if type(native) ~= "table" or type(native.newTextField) ~= "function" then return nil end
    local ok, tf = pcall(native.newTextField, cx, cy, w, h)
    if not ok or type(tf) ~= "table" then return nil end
    root:insert(tf)
    tf.text = ui.query or ""
    tf.placeholder = "Search item..."
    tf.font = native.newFont(getFont(false), max(13, h * 0.45))
    pcall(function() tf.isFontSizeScaled = true end)
    pcall(function() tf:resizeFontToFitHeight() end)
    pcall(function() tf.hasBackground = false end)
    pcall(function() tf:setTextColor(0.95, 0.92, 0.84) end)
    tf:addEventListener("userInput", function(e)
        if not ui.isOpen then return end
        if e.phase == "editing" then
            ui.query = tostring(e.text or "")
            refreshFiltered(true)
            rebuildBody()
        elseif e.phase == "ended" or e.phase == "submitted" then
            ui.query = tostring((e.target and e.target.text) or ui.query or "")
            if e.phase == "submitted" then
                pcall(function() native.setKeyboardFocus(nil) end)
            end
        end
    end)
    return tf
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
    updateFloatingButton()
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
    local tIn, lIn, bIn, rIn = readSafeInsets()
    local lay = computeLayout(sw, sh, _G.SWK, _G.SHK, tIn, lIn, bIn, rIn)

    local body = display.newGroup()
    ui.rootGroup:insert(body)
    ui.bodyGroup = body

    local fontB, fontR = getFont(true), getFont(false)

    -- 1. 2-Row Large Touch Category Chips
    local colsCat = 6
    local chipGap = lay.innerPad * 0.55
    local chipW = (lay.gridW - chipGap * (colsCat - 1)) / colsCat
    local chipH = (lay.catH - chipGap) * 0.5
    local catLeft = lay.cx - lay.gridW * 0.5
    for i, cat in ipairs(CATEGORY_LIST) do
        local col = (i - 1) % colsCat
        local row = floor((i - 1) / colsCat)
        local cx = catLeft + (col + 0.5) * chipW + col * chipGap
        local cy = lay.catTop + (row + 0.5) * chipH + row * chipGap
        local active = ui.category == cat.id
        makeButton(body, cx, cy, chipW, chipH, cat.label,
            active and { 0.30, 0.24, 0.13 } or { 0.12, 0.14, 0.12 },
            active and { 0.90, 0.74, 0.36 } or { 0.28, 0.30, 0.24 },
            active and { 0.98, 0.92, 0.72 } or { 0.80, 0.78, 0.70 },
            max(11, lay.shk * 0.020),
            function()
                ui.category = cat.id
                refreshFiltered(true)
                rebuildBody()
            end)
    end

    -- 2. Main 4x3 Large Touch Grid + Horizontal Swipe Pagination
    local pageItems, curPage, totalPages, totalMatched = paginate(ui.filtered, ui.page, lay.cols * lay.rows)
    ui.page = curPage

    local swipeBg = display.newRect(body, lay.cx, lay.gridTop + lay.gridH * 0.5, lay.gridW, lay.gridH)
    swipeBg.alpha = 0.01
    local swipeStartX = nil
    swipeBg:addEventListener("touch", function(e)
        if e.phase == "began" then
            swipeStartX = e.x
            return true
        elseif e.phase == "ended" or e.phase == "cancelled" then
            if e.phase == "ended" and swipeStartX then
                local dx = e.x - swipeStartX
                if dx < -lay.shk * 0.06 and ui.page < totalPages then
                    ui.page = ui.page + 1
                    rebuildBody()
                elseif dx > lay.shk * 0.06 and ui.page > 1 then
                    ui.page = ui.page - 1
                    rebuildBody()
                end
            end
            swipeStartX = nil
            return true
        end
        return true
    end)

    local gapX = lay.gridW * 0.018
    local gapY = lay.gridH * 0.028
    local cellW = (lay.gridW - gapX * (lay.cols - 1)) / lay.cols
    local cellH = (lay.gridH - gapY * (lay.rows - 1)) / lay.rows
    local gridLeft = lay.cx - lay.gridW * 0.5

    if #pageItems == 0 then
        local emptyTxt = display.newText({
            parent = body,
            text = "No matching items.",
            x = lay.cx,
            y = lay.gridTop + lay.gridH * 0.45,
            font = fontR,
            fontSize = max(14, lay.shk * 0.028),
        })
        emptyTxt:setFillColor(0.70, 0.68, 0.60)
    else
        for idx, itemEntry in ipairs(pageItems) do
            local col = (idx - 1) % lay.cols
            local row = floor((idx - 1) / lay.cols)
            local cx = gridLeft + (col + 0.5) * cellW + col * gapX
            local cy = lay.gridTop + (row + 0.5) * cellH + row * gapY
            local isSel = ui.selectedItem and ui.selectedItem.id == itemEntry.id

            local card = display.newGroup()
            body:insert(card)
            card.x, card.y = cx, cy

            local cardBg = display.newRoundedRect(card, 0, 0, cellW, cellH, 6)
            if isSel then
                cardBg:setFillColor(0.24, 0.21, 0.13, 0.98)
                cardBg.strokeWidth = 2.4
                cardBg:setStrokeColor(0.92, 0.76, 0.36, 1)
            else
                cardBg:setFillColor(0.11, 0.12, 0.10, 0.94)
                cardBg.strokeWidth = 1.4
                cardBg:setStrokeColor(0.30, 0.28, 0.22, 0.85)
            end

            local iconSize = min(cellW * 0.58, cellH * 0.56)
            local ih = createSafeItemIcon(card, itemEntry.obj, iconSize, itemEntry.name)
            ih.y = -cellH * 0.15

            local labelStr = itemEntry.name
            if #labelStr > 22 then labelStr = string.sub(labelStr, 1, 20) .. ".." end
            local lbl = display.newText({
                parent = card,
                text = labelStr,
                x = 0,
                y = cellH * 0.27,
                width = cellW - 10,
                height = cellH * 0.34,
                align = "center",
                font = isSel and fontB or fontR,
                fontSize = max(11, min(lay.shk * 0.019, cellH * 0.15)),
            })
            lbl:setFillColor(isSel and 0.98 or 0.88, isSel and 0.92 or 0.84, isSel and 0.72 or 0.74)

            local tapStartX = nil
            card:addEventListener("touch", function(e)
                if e.phase == "began" then
                    tapStartX = e.x
                    cardBg.alpha = 0.78
                    return true
                elseif e.phase == "ended" or e.phase == "cancelled" then
                    cardBg.alpha = 1
                    if e.phase == "ended" and tapStartX then
                        local dx = e.x - tapStartX
                        if dx < -lay.shk * 0.06 and ui.page < totalPages then
                            ui.page = ui.page + 1
                            rebuildBody()
                        elseif dx > lay.shk * 0.06 and ui.page > 1 then
                            ui.page = ui.page - 1
                            rebuildBody()
                        else
                            ui.selectedItem = itemEntry
                            rebuildBody()
                        end
                    end
                    tapStartX = nil
                    return true
                end
                return true
            end)
            card:addEventListener("tap", function() return true end)
        end
    end

    -- 3. Large Touch Pagination Bar
    local navW = max(lay.shk * 0.14, lay.gridW * 0.22)
    makeButton(body, lay.cx - lay.gridW * 0.5 + navW * 0.5, lay.pageY, navW, lay.pageH * 0.88,
        "< PREV", { 0.14, 0.16, 0.13 }, { 0.48, 0.42, 0.26 }, { 0.92, 0.86, 0.70 }, max(12, lay.shk * 0.022), function()
            if ui.page > 1 then
                ui.page = ui.page - 1
                rebuildBody()
            end
        end)

    local pageTxt = display.newText({
        parent = body,
        text = string.format("Page %d / %d  (%d)", curPage, totalPages, totalMatched),
        x = lay.cx,
        y = lay.pageY,
        font = fontR,
        fontSize = max(12, lay.shk * 0.022),
    })
    pageTxt:setFillColor(0.86, 0.82, 0.72)

    makeButton(body, lay.cx + lay.gridW * 0.5 - navW * 0.5, lay.pageY, navW, lay.pageH * 0.88,
        "NEXT >", { 0.14, 0.16, 0.13 }, { 0.48, 0.42, 0.26 }, { 0.92, 0.86, 0.70 }, max(12, lay.shk * 0.022), function()
            if ui.page < totalPages then
                ui.page = ui.page + 1
                rebuildBody()
            end
        end)

    -- 4. Bottom Thumb Dock (Selected Info | Qty Pills | Big SPAWN)
    local dockBg = display.newRoundedRect(body, lay.cx, lay.dockY, lay.gridW, lay.dockH, 6)
    dockBg:setFillColor(0.08, 0.09, 0.08, 0.96)
    dockBg.strokeWidth = 1.5
    dockBg:setStrokeColor(0.42, 0.35, 0.22, 0.85)

    local dockLeft = lay.cx - lay.gridW * 0.5 + lay.innerPad
    local infoW = lay.gridW * 0.28
    local sel = ui.selectedItem
    if sel then
        local iconS = lay.dockH * 0.68
        local ih = createSafeItemIcon(body, sel.obj, iconS, sel.name)
        ih.x, ih.y = dockLeft + iconS * 0.5, lay.dockY

        local tx = dockLeft + iconS + lay.innerPad * 0.7
        local tw = max(60, infoW - iconS - lay.innerPad)
        local nTxt = display.newText({
            parent = body,
            text = sel.name,
            x = tx + tw * 0.5,
            y = lay.dockY - lay.dockH * 0.20,
            width = tw,
            height = lay.dockH * 0.42,
            align = "left",
            font = fontB,
            fontSize = max(11, lay.shk * 0.020),
        })
        nTxt:setFillColor(0.96, 0.90, 0.72)

        local stLine = ui.statusText ~= "" and ui.statusText or ("ID: " .. sel.id)
        local sTxt = display.newText({
            parent = body,
            text = stLine,
            x = tx + tw * 0.5,
            y = lay.dockY + lay.dockH * 0.24,
            width = tw,
            height = lay.dockH * 0.34,
            align = "left",
            font = fontR,
            fontSize = max(10, lay.shk * 0.0175),
        })
        if ui.statusText ~= "" then
            sTxt:setFillColor(ui.statusColor[1], ui.statusColor[2], ui.statusColor[3])
        else
            sTxt:setFillColor(0.68, 0.74, 0.58)
        end
    end

    local spawnW = max(lay.shk * 0.18, lay.gridW * 0.20)
    local spawnX = lay.cx + lay.gridW * 0.5 - lay.innerPad - spawnW * 0.5
    makeButton(body, spawnX, lay.dockY, spawnW, lay.dockH * 0.78,
        "SPAWN\nx" .. tostring(ui.qty),
        { 0.24, 0.38, 0.18 }, { 0.62, 0.86, 0.40 }, { 0.96, 0.98, 0.88 },
        max(13, lay.shk * 0.023),
        function()
            local ok, msg = spawnItem(ui.selectedItem and ui.selectedItem.obj, ui.qty)
            setStatus(msg, not ok)
            rebuildBody()
        end)

    -- Qty Pills in center of dock
    local pillsLeft = dockLeft + infoW + lay.innerPad * 0.6
    local pillsRight = spawnX - spawnW * 0.5 - lay.innerPad * 0.8
    local pillsW = max(120, pillsRight - pillsLeft)
    local pGap = pillsW * 0.018
    local pCols = 4
    local pW = (pillsW - pGap * (pCols - 1)) / pCols
    local pH = (lay.dockH * 0.80 - pGap) * 0.5
    local pRow1Y = lay.dockY - pH * 0.5 - pGap * 0.5
    for i, preset in ipairs(QTY_PRESETS) do
        local col = (i - 1) % pCols
        local row = floor((i - 1) / pCols)
        local px = pillsLeft + (col + 0.5) * pW + col * pGap
        local py = pRow1Y + row * (pH + pGap)
        local active = ui.qty == preset.value
        makeButton(body, px, py, pW, pH, preset.label,
            active and { 0.30, 0.25, 0.13 } or { 0.14, 0.16, 0.13 },
            active and { 0.90, 0.74, 0.36 } or { 0.34, 0.34, 0.28 },
            active and { 0.98, 0.92, 0.72 } or { 0.86, 0.82, 0.70 },
            max(11, lay.shk * 0.020),
            function()
                ui.qty = preset.value
                rebuildBody()
            end)
    end
    local r2Y = pRow1Y + pH + pGap
    local pm3X = pillsLeft + 2.5 * pW + 2 * pGap
    local pm4X = pillsLeft + 3.5 * pW + 3 * pGap
    makeButton(body, pm3X, r2Y, pW, pH, "-1",
        { 0.16, 0.16, 0.14 }, { 0.44, 0.38, 0.28 }, { 0.92, 0.86, 0.70 }, max(12, lay.shk * 0.021), function()
            ui.qty = max(1, ui.qty - 1)
            rebuildBody()
        end)
    makeButton(body, pm4X, r2Y, pW, pH, "+1",
        { 0.16, 0.16, 0.14 }, { 0.44, 0.38, 0.28 }, { 0.92, 0.86, 0.70 }, max(12, lay.shk * 0.021), function()
            ui.qty = min(99999999, ui.qty + 1)
            rebuildBody()
        end)
end

local function openMenu()
    local ready, reason = isInOfflineGame()
    if not ready then
        if reason == "online" and ModAPI and ModAPI.log then
            ModAPI.log(MOD_ID .. ": blocked — offline saves only")
        end
        return
    end
    local parent = getOverlayParent()
    if not parent then return end

    destroyMenu()
    ui.isOpen = true
    ui.catalog = buildCatalog(ui.showHidden)
    refreshFiltered(false)

    local sw = (_G.SW and _G.SW > 0 and _G.SW) or display.actualContentWidth or 1920
    local sh = (_G.SH and _G.SH > 0 and _G.SH) or display.actualContentHeight or 1080
    local tIn, lIn, bIn, rIn = readSafeInsets()
    local lay = computeLayout(sw, sh, _G.SWK, _G.SHK, tIn, lIn, bIn, rIn)

    local root = display.newGroup()
    parent:insert(root)
    ui.rootGroup = root

    local dim = display.newRect(root, sw * 0.5, sh * 0.5, sw * 2, sh * 2)
    dim:setFillColor(0, 0, 0, 0.62)
    dim:addEventListener("touch", function() return true end)
    dim:addEventListener("tap", function() return true end)

    local bg = display.newRoundedRect(root, lay.cx, lay.cy, lay.panelW, lay.panelH, 8)
    bg:setFillColor(0.10, 0.11, 0.09, 0.97)
    bg.strokeWidth = 2
    bg:setStrokeColor(0.78, 0.62, 0.32, 0.95)
    bg:addEventListener("touch", function() return true end)
    bg:addEventListener("tap", function() return true end)

    local topBar = display.newRoundedRect(root, lay.cx, lay.topY, lay.gridW, lay.topH, 5)
    topBar:setFillColor(0.14, 0.13, 0.10, 1)
    topBar.strokeWidth = 1
    topBar:setStrokeColor(0.45, 0.38, 0.24, 0.8)

    local titleTxt = display.newText({
        parent = root,
        text = "OFFLINE SPAWNER",
        x = lay.cx - lay.gridW * 0.5 + lay.innerPad,
        y = lay.topY,
        font = getFont(true),
        fontSize = max(13, lay.shk * 0.025),
    })
    pcall(function() titleTxt.anchorX = 0 end)
    titleTxt:setFillColor(0.95, 0.84, 0.52)

    local closeSize = lay.topH * 0.80
    local closeX = lay.cx + lay.gridW * 0.5 - lay.innerPad * 0.5 - closeSize * 0.5
    makeButton(root, closeX, lay.topY, closeSize, closeSize, "X",
        { 0.38, 0.14, 0.13 }, { 0.85, 0.42, 0.36 }, { 0.98, 0.88, 0.86 },
        max(14, lay.shk * 0.024), destroyMenu)

    local hidW = max(lay.shk * 0.13, lay.gridW * 0.12)
    local hidX = closeX - closeSize * 0.5 - lay.innerPad * 0.5 - hidW * 0.5
    makeButton(root, hidX, lay.topY, hidW, closeSize,
        ui.showHidden and "Hidden: ON" or "Hidden: OFF",
        ui.showHidden and { 0.28, 0.24, 0.13 } or { 0.16, 0.17, 0.14 },
        { 0.48, 0.42, 0.28 }, { 0.90, 0.86, 0.72 },
        max(11, lay.shk * 0.018),
        function()
            ui.showHidden = not ui.showHidden
            ui.catalog = buildCatalog(ui.showHidden)
            refreshFiltered(true)
            openMenu()
        end)

    local clrW = closeSize
    local clrX = hidX - hidW * 0.5 - lay.innerPad * 0.4 - clrW * 0.5
    makeButton(root, clrX, lay.topY, clrW, closeSize, "CLR",
        { 0.16, 0.17, 0.14 }, { 0.42, 0.38, 0.26 }, { 0.88, 0.84, 0.72 },
        max(11, lay.shk * 0.018),
        function()
            ui.query = ""
            if ui.searchField then pcall(function() ui.searchField.text = "" end) end
            refreshFiltered(true)
            rebuildBody()
        end)

    local searchRight = clrX - clrW * 0.5 - lay.innerPad * 0.5
    local searchLeft = lay.cx - lay.gridW * 0.5 + lay.innerPad + lay.shk * 0.25
    local searchW = max(120, searchRight - searchLeft)
    local searchCX = (searchLeft + searchRight) * 0.5
    local searchH = lay.topH * 0.76
    local searchBox = display.newRoundedRect(root, searchCX, lay.topY, searchW, searchH, 5)
    searchBox:setFillColor(0.07, 0.08, 0.07, 1)
    searchBox.strokeWidth = 1.2
    searchBox:setStrokeColor(0.42, 0.36, 0.22, 0.9)

    ui.searchField = buildSearchField(root, searchCX, lay.topY, searchW - 10, searchH * 0.9)
    rebuildBody()
    updateFloatingButton()
end

local function toggleMenu()
    if ui.isOpen then
        destroyMenu()
    else
        openMenu()
    end
end

updateFloatingButton = function()
    local ready = isInOfflineGame()
    if not ready then
        if ui.isOpen then destroyMenu() end
        if ui.floatBtn then ui.floatBtn.isVisible = false end
        return
    end
    local parent = getOverlayParent()
    if not parent then return end

    local sw = (_G.SW and _G.SW > 0 and _G.SW) or display.actualContentWidth or 1920
    local sh = (_G.SH and _G.SH > 0 and _G.SH) or display.actualContentHeight or 1080
    local shk = (_G.SHK and _G.SHK > 0 and _G.SHK) or min(sh, sw * 9 / 16)
    local tIn, lIn, bIn, rIn = readSafeInsets()
    local r = clamp(shk * 0.044, 24, 52)
    local minX, maxX = lIn + r + 8, sw - rIn - r - 8
    local minY, maxY = tIn + r + 8, sh - bIn - r - 8

    if not ui.floatBtn or ui.floatBtn.removeSelf == nil then
        ui.floatX = clamp(ui.floatX or (minX + shk * 0.02), minX, maxX)
        ui.floatY = clamp(ui.floatY or (sh * 0.24), minY, maxY)

        local g = display.newGroup()
        parent:insert(g)
        g.x, g.y = ui.floatX, ui.floatY

        local circle = display.newCircle(g, 0, 0, r)
        circle:setFillColor(0.11, 0.12, 0.10, 0.90)
        circle.strokeWidth = 2.2
        circle:setStrokeColor(0.86, 0.70, 0.34, 0.95)

        local lbl = display.newText({
            parent = g,
            text = "MOD",
            x = 0,
            y = 0,
            font = getFont(true),
            fontSize = max(11, r * 0.44),
        })
        lbl:setFillColor(0.96, 0.88, 0.62)

        local dragState = nil
        local thresh = max(10, shk * 0.015)
        g:addEventListener("touch", function(e)
            if e.phase == "began" then
                dragState = { sx = e.x, sy = e.y, ox = g.x, oy = g.y, dragged = false }
                local stage = display.getCurrentStage and display.getCurrentStage()
                if stage and stage.setFocus then pcall(function() stage:setFocus(g, e.id) end) end
                circle.alpha = 0.75
                return true
            elseif dragState then
                if e.phase == "moved" then
                    local dx, dy = e.x - dragState.sx, e.y - dragState.sy
                    if abs(dx) > thresh or abs(dy) > thresh then dragState.dragged = true end
                    if dragState.dragged then
                        g.x = clamp(dragState.ox + dx, minX, maxX)
                        g.y = clamp(dragState.oy + dy, minY, maxY)
                        ui.floatX, ui.floatY = g.x, g.y
                    end
                    return true
                elseif e.phase == "ended" or e.phase == "cancelled" then
                    circle.alpha = 1
                    local stage = display.getCurrentStage and display.getCurrentStage()
                    if stage and stage.setFocus then pcall(function() stage:setFocus(nil, e.id) end) end
                    local wasTap = (e.phase == "ended" and not dragState.dragged)
                    dragState = nil
                    if wasTap then toggleMenu() end
                    return true
                end
            end
            return true
        end)
        g:addEventListener("tap", function() return true end)
        ui.floatBtn = g
    end
    ui.floatBtn.isVisible = not ui.isOpen
end

-- Wrap Android hardware Back button cleanly so pressing Back closes our menu first
local function hookBackControl(modName)
    ModAPI.onModule(modName, function(ctrl)
        if type(ctrl) ~= "table" then return ctrl end
        if type(ctrl.keyDownTable) == "table" and ctrl.keyDownTable["back"] then
            local orig = ctrl.keyDownTable["back"]
            ctrl.keyDownTable["back"] = function(...)
                if ui.isOpen then
                    destroyMenu()
                    return true
                end
                return orig(...)
            end
        end
        if type(ctrl.onBackAction) == "function" and not ctrl.__dayrSpawnerAndroidBack then
            ctrl.__dayrSpawnerAndroidBack = true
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

hookBackControl("lib.control._control_master")
hookBackControl("lib.control.control_mobile")

ModAPI.onGameBoot(function()
    if type(Runtime) == "table" and type(Runtime.addEventListener) == "function" and not Runtime.__dayrSpawnerAndroidBackKey then
        Runtime.__dayrSpawnerAndroidBackKey = true
        Runtime:addEventListener("key", function(event)
            if type(event) == "table" and event.phase == "down" and string.lower(tostring(event.keyName or "")) == "back" then
                if ui.isOpen then
                    destroyMenu()
                    return true
                end
            end
            return false
        end)
    end
    updateFloatingButton()
    if type(timer) == "table" and type(timer.performWithDelay) == "function" then
        timer.performWithDelay(500, updateFloatingButton, 0)
    end
end)

if ModAPI and ModAPI.log then
    ModAPI.log(MOD_ID .. ": initialized (Android offline touch item spawner)")
end
