-- Offline Item Spawner (PC) v1.0.0
-- Dedicated Windows/Desktop PC item spawner mod menu for Day R Survival 1.920.1.2+ (offline saves only).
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
    { id = "all", label = "All" },
    { id = "weapons", label = "Weapons" },
    { id = "medicine", label = "Medicine" },
    { id = "equipment", label = "Equipment" },
    { id = "provisions", label = "Food" },
    { id = "tools", label = "Tools" },
    { id = "transport", label = "Vehicles" },
    { id = "components", label = "Parts" },
    { id = "quests", label = "Quests" },
    { id = "currency", label = "Currency" },
    { id = "other", label = "Other" },
}

local QTY_PRESETS = {
    { label = "1", value = 1 },
    { label = "5", value = 5 },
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
                    desc = resolveItemDesc(obj),
                    category = classifyItem(obj),
                    isHidden = obj.isHideUI == true,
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
        return false, "Select an item first"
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

local function computeLayout(sw, sh, swk, shk)
    sw = (type(sw) == "number" and sw > 0) and sw or 1920
    sh = (type(sh) == "number" and sh > 0) and sh or 1080
    swk = (type(swk) == "number" and swk > 0) and swk or min(sw, sh * 16 / 9)
    shk = (type(shk) == "number" and shk > 0) and shk or min(sh, sw * 9 / 16)

    local pad = max(8, shk * 0.02)
    local panelW = clamp(min(sw - pad * 2, swk * 0.88), 640, sw - pad * 2)
    local panelH = clamp(min(sh - pad * 2, shk * 0.86), 440, sh - pad * 2)
    local cx, cy = sw * 0.5, sh * 0.5
    local innerPad = panelH * 0.022
    local topH = panelH * 0.095
    local leftW = panelW * 0.145
    local rightW = panelW * 0.255
    local gridW = panelW - innerPad * 4 - leftW - rightW
    local bodyTop = cy - panelH * 0.5 + topH + innerPad * 1.5
    local bodyBottom = cy + panelH * 0.5 - innerPad
    local bodyH = bodyBottom - bodyTop
    local pageBarH = panelH * 0.075
    local gridH = bodyH - pageBarH - innerPad * 0.6

    return {
        sw = sw, sh = sh, swk = swk, shk = shk,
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

-- Expose pure core helpers for offline verification
_G.__dayr_spawner_pc_api = {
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
    statusColor = { 0.75, 0.78, 0.68 },
    rootGroup = nil,
    searchField = nil,
    hudGroup = nil,
    hudVisible = false,
    mouseHooked = false,
    rightDown = false,
    backWrapped = false,
}

local function getFont(bold)
    if type(native) ~= "table" then return "Arial" end
    return (bold and native.systemFontBold) or native.systemFont or "Arial"
end

local function makeButton(parent, x, y, w, h, label, bgCol, strokeCol, textCol, fontSize, onTap)
    local g = display.newGroup()
    parent:insert(g)
    g.x, g.y = x, y
    local bg = display.newRoundedRect(g, 0, 0, w, h, max(3, min(w, h) * 0.14))
    bg:setFillColor(bgCol[1], bgCol[2], bgCol[3], bgCol[4] or 1)
    bg.strokeWidth = 1.5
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

local destroyMenu
local rebuildBody

local function setStatus(msg, isError)
    ui.statusText = tostring(msg or "")
    if isError then
        ui.statusColor = { 0.96, 0.45, 0.40 }
    else
        ui.statusColor = { 0.62, 0.88, 0.42 }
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
    tf.font = native.newFont(getFont(false), max(12, h * 0.46))
    pcall(function() tf.isFontSizeScaled = true end)
    pcall(function() tf:resizeFontToFitHeight() end)
    pcall(function() tf.hasBackground = false end)
    pcall(function() tf:setTextColor(0.94, 0.91, 0.82) end)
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

    local fontB, fontR = getFont(true), getFont(false)

    -- 1. Left Category Sidebar
    local sideBg = display.newRoundedRect(body, lay.leftX, (lay.bodyTop + lay.bodyBottom) * 0.5, lay.leftW, lay.bodyH, 4)
    sideBg:setFillColor(0.08, 0.09, 0.08, 0.92)
    sideBg.strokeWidth = 1
    sideBg:setStrokeColor(0.32, 0.28, 0.18, 0.7)

    local catCount = #CATEGORY_LIST
    local catPad = lay.innerPad * 0.45
    local catH = min(lay.shk * 0.052, (lay.bodyH - catPad * (catCount + 1)) / catCount)
    for i, cat in ipairs(CATEGORY_LIST) do
        local cy = lay.bodyTop + catPad + (i - 0.5) * catH + (i - 1) * catPad
        local active = ui.category == cat.id
        local bgCol = active and { 0.30, 0.24, 0.13, 1 } or { 0.12, 0.14, 0.12, 0.95 }
        local stCol = active and { 0.88, 0.72, 0.38, 1 } or { 0.26, 0.28, 0.24, 0.85 }
        local fgCol = active and { 0.98, 0.92, 0.72, 1 } or { 0.76, 0.75, 0.68, 1 }
        makeButton(body, lay.leftX, cy, lay.leftW - catPad * 2, catH, cat.label, bgCol, stCol, fgCol, max(11, lay.shk * 0.019), function()
            ui.category = cat.id
            refreshFiltered(true)
            rebuildBody()
        end)
    end

    -- 2. Center Grid (5x4 = 20 items/page)
    local pageItems, curPage, totalPages, totalMatched = paginate(ui.filtered, ui.page, lay.cols * lay.rows)
    ui.page = curPage

    local gapX = lay.gridW * 0.018
    local gapY = lay.gridH * 0.022
    local cellW = (lay.gridW - gapX * (lay.cols - 1)) / lay.cols
    local cellH = (lay.gridH - gapY * (lay.rows - 1)) / lay.rows
    local gridLeft = lay.gridX - lay.gridW * 0.5

    if #pageItems == 0 then
        local emptyTxt = display.newText({
            parent = body,
            text = "No matching items.",
            x = lay.gridX,
            y = lay.gridTop + lay.gridH * 0.45,
            font = fontR,
            fontSize = max(14, lay.shk * 0.026),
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

            local cardBg = display.newRoundedRect(card, 0, 0, cellW, cellH, 4)
            if isSel then
                cardBg:setFillColor(0.22, 0.20, 0.13, 0.98)
                cardBg.strokeWidth = 2
                cardBg:setStrokeColor(0.90, 0.74, 0.36, 1)
            else
                cardBg:setFillColor(0.11, 0.12, 0.10, 0.94)
                cardBg.strokeWidth = 1.2
                cardBg:setStrokeColor(0.28, 0.26, 0.20, 0.85)
            end

            local iconSize = min(cellW * 0.64, cellH * 0.56)
            local iconHolder = createSafeItemIcon(card, itemEntry.obj, iconSize, itemEntry.name)
            iconHolder.y = -cellH * 0.14

            local labelStr = itemEntry.name
            if #labelStr > 24 then labelStr = string.sub(labelStr, 1, 22) .. ".." end
            local lbl = display.newText({
                parent = card,
                text = labelStr,
                x = 0,
                y = cellH * 0.28,
                width = cellW - 8,
                height = cellH * 0.34,
                align = "center",
                font = isSel and fontB or fontR,
                fontSize = max(10, min(lay.shk * 0.017, cellH * 0.14)),
            })
            lbl:setFillColor(isSel and 0.98 or 0.88, isSel and 0.92 or 0.84, isSel and 0.72 or 0.74)

            card:addEventListener("touch", function(e)
                if e.phase == "began" then
                    cardBg.alpha = 0.78
                    return true
                elseif e.phase == "ended" or e.phase == "cancelled" then
                    cardBg.alpha = 1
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
    end

    -- Grid bottom pagination bar
    local navW = min(lay.gridW * 0.22, lay.swk * 0.12)
    makeButton(body, lay.gridX - lay.gridW * 0.5 + navW * 0.5, lay.pageBarY, navW, lay.pageBarH * 0.86,
        "< Prev", { 0.14, 0.16, 0.13 }, { 0.44, 0.38, 0.24 }, { 0.90, 0.84, 0.68 }, max(12, lay.shk * 0.020), function()
            if ui.page > 1 then
                ui.page = ui.page - 1
                rebuildBody()
            end
        end)

    local pageTxt = display.newText({
        parent = body,
        text = string.format("Page %d / %d  (%d items)", curPage, totalPages, totalMatched),
        x = lay.gridX,
        y = lay.pageBarY,
        font = fontR,
        fontSize = max(11, lay.shk * 0.020),
    })
    pageTxt:setFillColor(0.84, 0.80, 0.70)

    makeButton(body, lay.gridX + lay.gridW * 0.5 - navW * 0.5, lay.pageBarY, navW, lay.pageBarH * 0.86,
        "Next >", { 0.14, 0.16, 0.13 }, { 0.44, 0.38, 0.24 }, { 0.90, 0.84, 0.68 }, max(12, lay.shk * 0.020), function()
            if ui.page < totalPages then
                ui.page = ui.page + 1
                rebuildBody()
            end
        end)

    -- 3. Right Inspector & Spawn Column
    local inspBg = display.newRoundedRect(body, lay.rightX, (lay.bodyTop + lay.bodyBottom) * 0.5, lay.rightW, lay.bodyH, 4)
    inspBg:setFillColor(0.08, 0.09, 0.08, 0.94)
    inspBg.strokeWidth = 1
    inspBg:setStrokeColor(0.38, 0.32, 0.20, 0.8)

    local rPad = lay.rightW * 0.06
    local rInnerW = lay.rightW - rPad * 2
    local curY = lay.bodyTop + rPad

    local sel = ui.selectedItem
    if sel then
        local bigIcon = min(lay.shk * 0.105, lay.rightW * 0.34)
        local ih = createSafeItemIcon(body, sel.obj, bigIcon, sel.name)
        ih.x, ih.y = lay.rightX, curY + bigIcon * 0.5
        curY = curY + bigIcon + rPad * 0.6

        local nameTxt = display.newText({
            parent = body,
            text = sel.name,
            x = lay.rightX,
            y = curY + lay.shk * 0.028,
            width = rInnerW,
            height = lay.shk * 0.062,
            align = "center",
            font = fontB,
            fontSize = max(13, lay.shk * 0.023),
        })
        nameTxt:setFillColor(0.96, 0.90, 0.72)
        curY = curY + lay.shk * 0.064

        local idTxt = display.newText({
            parent = body,
            text = "ID: " .. sel.id .. "  [" .. sel.category .. "]",
            x = lay.rightX,
            y = curY + lay.shk * 0.014,
            width = rInnerW,
            align = "center",
            font = fontR,
            fontSize = max(10, lay.shk * 0.017),
        })
        idTxt:setFillColor(0.68, 0.74, 0.58)
        curY = curY + lay.shk * 0.036

        local descStr = sel.desc ~= "" and sel.desc or "No description."
        if #descStr > 150 then descStr = string.sub(descStr, 1, 147) .. "..." end
        local descH = lay.shk * 0.115
        local descTxt = display.newText({
            parent = body,
            text = descStr,
            x = lay.rightX,
            y = curY + descH * 0.5,
            width = rInnerW,
            height = descH,
            align = "center",
            font = fontR,
            fontSize = max(10, lay.shk * 0.0165),
        })
        descTxt:setFillColor(0.76, 0.74, 0.66)
        curY = curY + descH + rPad * 0.5
    else
        local hint = display.newText({
            parent = body,
            text = "Select an item",
            x = lay.rightX,
            y = curY + lay.shk * 0.08,
            font = fontR,
            fontSize = max(12, lay.shk * 0.022),
        })
        hint:setFillColor(0.70, 0.68, 0.60)
        curY = curY + lay.shk * 0.22
    end

    -- Quantity presets + +/-
    local qtyY = max(curY + lay.shk * 0.02, lay.bodyBottom - lay.shk * 0.30)
    local qtyLbl = display.newText({
        parent = body,
        text = "Quantity: " .. tostring(ui.qty),
        x = lay.rightX,
        y = qtyY,
        font = fontB,
        fontSize = max(13, lay.shk * 0.022),
    })
    qtyLbl:setFillColor(0.95, 0.88, 0.64)

    local pillGap = rInnerW * 0.025
    local pillW = (rInnerW - pillGap * 3) / 4
    local pillH = lay.shk * 0.044
    local pStartX = lay.rightX - rInnerW * 0.5
    local pRow1Y = qtyY + lay.shk * 0.046
    for i, preset in ipairs(QTY_PRESETS) do
        local col = (i - 1) % 4
        local row = floor((i - 1) / 4)
        local px = pStartX + (col + 0.5) * pillW + col * pillGap
        local py = pRow1Y + row * (pillH + pillGap)
        local active = ui.qty == preset.value
        makeButton(body, px, py, pillW, pillH, preset.label,
            active and { 0.30, 0.25, 0.13 } or { 0.14, 0.16, 0.13 },
            active and { 0.90, 0.74, 0.36 } or { 0.34, 0.34, 0.28 },
            active and { 0.98, 0.92, 0.72 } or { 0.86, 0.82, 0.70 },
            max(11, lay.shk * 0.018),
            function()
                ui.qty = preset.value
                rebuildBody()
            end)
    end
    -- +/- in last slot of row 2
    local pmW = (pillW - pillGap * 0.5) * 0.5
    local pmCenterX = pStartX + 3.5 * pillW + 3 * pillGap
    local pmRowY = pRow1Y + (pillH + pillGap)
    makeButton(body, pmCenterX - pmW * 0.5 - pillGap * 0.25, pmRowY, pmW, pillH, "-",
        { 0.16, 0.16, 0.14 }, { 0.42, 0.38, 0.28 }, { 0.92, 0.86, 0.70 }, max(12, lay.shk * 0.022), function()
            ui.qty = max(1, ui.qty - 1)
            rebuildBody()
        end)
    makeButton(body, pmCenterX + pmW * 0.5 + pillGap * 0.25, pmRowY, pmW, pillH, "+",
        { 0.16, 0.16, 0.14 }, { 0.42, 0.38, 0.28 }, { 0.92, 0.86, 0.70 }, max(12, lay.shk * 0.022), function()
            ui.qty = min(99999999, ui.qty + 1)
            rebuildBody()
        end)

    -- Big SPAWN button
    local spawnBtnY = pmRowY + pillH + lay.shk * 0.036
    local spawnBtnH = lay.shk * 0.062
    makeButton(body, lay.rightX, spawnBtnY, rInnerW, spawnBtnH,
        "SPAWN x" .. tostring(ui.qty),
        { 0.24, 0.38, 0.18 }, { 0.58, 0.82, 0.38 }, { 0.96, 0.98, 0.88 },
        max(14, lay.shk * 0.025),
        function()
            local ok, msg = spawnItem(ui.selectedItem and ui.selectedItem.obj, ui.qty)
            setStatus(msg, not ok)
            if ok and ui.selectedItem then
                pushRecent(ui.selectedItem)
            end
            rebuildBody()
        end)

    -- Status line
    local stY = spawnBtnY + spawnBtnH * 0.5 + lay.shk * 0.024
    local stTxt = display.newText({
        parent = body,
        text = ui.statusText ~= "" and ui.statusText or "Offline mode active",
        x = lay.rightX,
        y = stY,
        width = rInnerW,
        align = "center",
        font = fontR,
        fontSize = max(10, lay.shk * 0.0165),
    })
    stTxt:setFillColor(ui.statusColor[1], ui.statusColor[2], ui.statusColor[3])

    -- Recent strip
    if #ui.recent > 0 then
        local recY = lay.bodyBottom - lay.shk * 0.024
        local slotS = min(lay.shk * 0.042, rInnerW / 5)
        for i, rec in ipairs(ui.recent) do
            local rx = lay.rightX - rInnerW * 0.5 + (i - 0.5) * (slotS + 6)
            local rg = display.newGroup()
            body:insert(rg)
            rg.x, rg.y = rx, recY
            local rbg = display.newRoundedRect(rg, 0, 0, slotS, slotS, 3)
            rbg:setFillColor(0.14, 0.16, 0.13, 0.95)
            rbg.strokeWidth = 1
            rbg:setStrokeColor(0.45, 0.38, 0.24, 0.85)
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

local function openMenu()
    local ready, reason = isInOfflineGame()
    if not ready then
        if reason == "online" then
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
    local lay = computeLayout(sw, sh, _G.SWK, _G.SHK)

    local root = display.newGroup()
    parent:insert(root)
    ui.rootGroup = root

    -- Dimmed click-eating backdrop
    local dim = display.newRect(root, lay.cx, lay.cy, sw * 2, sh * 2)
    dim:setFillColor(0, 0, 0, 0.58)
    dim:addEventListener("touch", function() return true end)
    dim:addEventListener("tap", function() return true end)

    -- Main frame
    local bg = display.newRoundedRect(root, lay.cx, lay.cy, lay.panelW, lay.panelH, 6)
    bg:setFillColor(0.10, 0.11, 0.09, 0.97)
    bg.strokeWidth = 2
    bg:setStrokeColor(0.76, 0.62, 0.32, 0.95)
    bg:addEventListener("touch", function() return true end)
    bg:addEventListener("tap", function() return true end)

    -- Top bar
    local topY = lay.top + lay.topH * 0.5 + lay.innerPad * 0.5
    local topBar = display.newRoundedRect(root, lay.cx, topY, lay.panelW - lay.innerPad * 2, lay.topH, 4)
    topBar:setFillColor(0.14, 0.13, 0.10, 1)
    topBar.strokeWidth = 1
    topBar:setStrokeColor(0.45, 0.38, 0.24, 0.8)

    local titleTxt = display.newText({
        parent = root,
        text = "OFFLINE ITEM SPAWNER  [F8]",
        x = lay.left + lay.innerPad * 1.5,
        y = topY,
        font = getFont(true),
        fontSize = max(14, lay.shk * 0.025),
    })
    pcall(function() titleTxt.anchorX = 0 end)
    titleTxt:setFillColor(0.95, 0.84, 0.52)

    local closeSize = lay.topH * 0.72
    local closeX = lay.right - lay.innerPad * 1.3 - closeSize * 0.5
    makeButton(root, closeX, topY, closeSize, closeSize, "X",
        { 0.38, 0.14, 0.13 }, { 0.85, 0.42, 0.36 }, { 0.98, 0.88, 0.86 },
        max(13, lay.shk * 0.022), destroyMenu)

    local hidW = lay.swk * 0.085
    local hidX = closeX - closeSize * 0.5 - lay.innerPad * 0.5 - hidW * 0.5
    makeButton(root, hidX, topY, hidW, closeSize,
        ui.showHidden and "Hidden: ON" or "Hidden: OFF",
        ui.showHidden and { 0.28, 0.24, 0.13 } or { 0.16, 0.17, 0.14 },
        { 0.48, 0.42, 0.28 }, { 0.90, 0.86, 0.72 },
        max(10, lay.shk * 0.0165),
        function()
            ui.showHidden = not ui.showHidden
            ui.catalog = buildCatalog(ui.showHidden)
            refreshFiltered(true)
            openMenu()
        end)

    local clrW = lay.swk * 0.058
    local clrX = hidX - hidW * 0.5 - lay.innerPad * 0.4 - clrW * 0.5
    makeButton(root, clrX, topY, clrW, closeSize, "Clear",
        { 0.16, 0.17, 0.14 }, { 0.42, 0.38, 0.26 }, { 0.88, 0.84, 0.72 },
        max(11, lay.shk * 0.017),
        function()
            ui.query = ""
            if ui.searchField then pcall(function() ui.searchField.text = "" end) end
            refreshFiltered(true)
            rebuildBody()
        end)

    local searchRight = clrX - clrW * 0.5 - lay.innerPad * 0.4
    local searchLeft = lay.left + lay.innerPad * 1.5 + lay.swk * 0.23
    local searchW = max(140, searchRight - searchLeft)
    local searchCX = (searchLeft + searchRight) * 0.5
    local searchH = lay.topH * 0.72
    local searchBox = display.newRoundedRect(root, searchCX, topY, searchW, searchH, 4)
    searchBox:setFillColor(0.07, 0.08, 0.07, 1)
    searchBox.strokeWidth = 1.2
    searchBox:setStrokeColor(0.42, 0.36, 0.22, 0.9)

    ui.searchField = buildSearchField(root, searchCX, topY, searchW - 10, searchH * 0.9)
    rebuildBody()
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
        local _, left, _, _ = 0, 0, 0, 0
        if type(display) == "table" and type(display.getSafeAreaInsets) == "function" then
            local okI, _, l2 = pcall(display.getSafeAreaInsets)
            if okI and type(l2) == "number" then left = l2 end
        end
        local bw, bh = max(84, swk * 0.068), max(28, shk * 0.038)
        local g = makeButton(parent, max(left, 10) + bw * 0.5 + shk * 0.01, shk * 0.135, bw, bh,
            "[F8] SPAWN", { 0.11, 0.12, 0.10, 0.88 }, { 0.74, 0.60, 0.30, 0.92 }, { 0.95, 0.86, 0.56 },
            max(10, shk * 0.016), toggleMenu)
        ui.hudGroup = g
    end
    ui.hudGroup.isVisible = not ui.isOpen
    ui.hudVisible = ui.hudGroup.isVisible
end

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
    ModAPI.log(MOD_ID .. ": initialized (PC offline item spawner, hotkey F8)")
end
