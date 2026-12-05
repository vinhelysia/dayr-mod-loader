-- Smart Navigator (smart_navigator v1.1.2)
-- Cross-platform shortest-detour world map pathfinding for 1.920.1.2+
-- Works on Windows PC & Android (Single-Tap and Double-Tap modes) across all vehicles.
-- Clean-room Lua 5.1 module. Zero custom items; 100% save-safe.

local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

if _G.__smart_navigator_loaded then
    return _G.SmartNavigator
end
_G.__smart_navigator_loaded = true

local math_abs = math.abs
local math_ceil = math.ceil
local math_floor = math.floor
local math_max = math.max
local math_min = math.min
local math_sqrt = math.sqrt
local string_byte = string.byte
local string_char = string.char
local string_gmatch = string.gmatch
local string_rep = string.rep
local string_sub = string.sub
local table_concat = table.concat
local unpack_fn = unpack or table.unpack

local TILE_COLS = 16
local TILE_ROWS = 9
local TILE_COUNT = 144
local TILE_SIZE = 512
local INV_TILE_SIZE = 1.0 / 512.0
local WORLD_CELL_W = TILE_COLS * TILE_SIZE -- 8192
local WORLD_CELL_H = TILE_ROWS * TILE_SIZE -- 4608

local BIOME_WATER = 4
local BIOME_COAST = 3
local BIOME_CITY = 10

local ROUTE_ID = "__smart_nav_route"
local ROUTE_STYLE_ID = "smart_nav"

local MAX_CACHED_TILES = 28
local MAX_EXACT_NODES = 60000
local MAX_COARSE_NODES = 60000
local COARSE_STRIDE = 3

local function logInfo(msg)
    if ModAPI and type(ModAPI.log) == "function" then
        ModAPI.log("[smart_navigator] " .. tostring(msg))
    end
end

local function isFinite(v)
    return type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge
end

local function clamp(v, lo, hi)
    if v < lo then return lo end
    if v > hi then return hi end
    return v
end

local function distXY(ax, ay, bx, by)
    local dx = bx - ax
    local dy = by - ay
    return math_sqrt(dx * dx + dy * dy)
end

-- ============================================================================
-- 1. Compact Biome Tile Cache (512 byte-strings of length 512 per macro-tile)
-- ============================================================================
local okNativePlugin, nativeAccel = pcall(require, "plugin.geiger_native")
if not (okNativePlugin and type(nativeAccel) == "table" and type(nativeAccel.decode_biome_rows) == "function") then
    okNativePlugin, nativeAccel = pcall(require, "plugin.dayr_native")
end
if not (okNativePlugin and type(nativeAccel) == "table" and type(nativeAccel.decode_biome_rows) == "function") then
    nativeAccel = nil
end

local tileCache = {}
local tileLruOrder = {}
local routeMemo = {}
local routeMemoOrder = {}
local MAX_ROUTE_MEMO = 64

local function touchTileLru(tid)
    for i = #tileLruOrder, 1, -1 do
        if tileLruOrder[i] == tid then
            table.remove(tileLruOrder, i)
            break
        end
    end
    tileLruOrder[#tileLruOrder + 1] = tid
    local maxTiles = (ModAPI and ModAPI.highRamMode) and TILE_COUNT or MAX_CACHED_TILES
    while #tileLruOrder > maxTiles do
        local evictId = table.remove(tileLruOrder, 1)
        tileCache[evictId] = nil
    end
end

local function cloneWaypoints(wps)
    local out = {}
    for i = 1, #wps do
        out[i] = { x = wps[i].x, y = wps[i].y }
    end
    return out
end

local function readBiomeJsonText(tid)
    local rel = "lib/biome/map_biome/map_biome_v5_" .. tostring(tid) .. ".jsn"
    if type(main) == "table" and type(main.file) == "table" and type(main.file.load) == "function" and system then
        local ok, raw = pcall(main.file.load, main.file, rel, system.ResourceDirectory)
        if ok and type(raw) == "string" and raw ~= "" then
            return raw
        end
    end
    if type(system) == "table" and type(system.pathForFile) == "function" then
        local okP, absPath = pcall(system.pathForFile, rel, system.ResourceDirectory)
        if okP and type(absPath) == "string" and absPath ~= "" then
            local fh = io.open(absPath, "rb")
            if fh then
                local data = fh:read("*a")
                fh:close()
                if type(data) == "string" and data ~= "" then
                    return data
                end
            end
        end
    end
    return nil
end

local function decodeTileBaseRows(tid)
    local cached = tileCache[tid]
    if cached then
        touchTileLru(tid)
        return cached
    end

    local raw = readBiomeJsonText(tid)
    if not raw then
        return nil
    end

    if nativeAccel then
        local okRows, fastRows = pcall(nativeAccel.decode_biome_rows, raw)
        if okRows and type(fastRows) == "table" and #fastRows == TILE_SIZE then
            tileCache[tid] = fastRows
            touchTileLru(tid)
            return fastRows
        end
    end

    local rows = {}
    local rowBuf = {}
    local col = 0
    local rowIdx = 0
    local pendingCount = nil

    for tok in string_gmatch(raw, "%d+") do
        local num = tonumber(tok)
        if pendingCount ~= nil then
            local b = num
            local rem = pendingCount
            pendingCount = nil
            while rem > 0 do
                local space = TILE_SIZE - col
                if rem >= space then
                    for k = col + 1, TILE_SIZE do
                        rowBuf[k] = b
                    end
                    rowIdx = rowIdx + 1
                    rows[rowIdx] = string_char(unpack_fn(rowBuf, 1, TILE_SIZE))
                    col = 0
                    rem = rem - space
                else
                    for k = col + 1, col + rem do
                        rowBuf[k] = b
                    end
                    col = col + rem
                    rem = 0
                end
            end
        elseif num > 10 then
            pendingCount = num - 10
        else
            col = col + 1
            rowBuf[col] = num
            if col == TILE_SIZE then
                rowIdx = rowIdx + 1
                rows[rowIdx] = string_char(unpack_fn(rowBuf, 1, TILE_SIZE))
                col = 0
            end
        end
    end

    if rowIdx ~= TILE_SIZE then
        return nil
    end

    tileCache[tid] = rows
    touchTileLru(tid)
    return rows
end

-- ============================================================================
-- 2. Coordinate Mapping & Dynamic City/Miniloc Biome Overlay (getAccurateId)
-- ============================================================================
local function worldToCell(wx, wy)
    local x = clamp(wx, 0.0001, 15.9999)
    local y = clamp(wy, 0.0001, 8.9999)
    local tx = clamp(math_ceil(x), 1, TILE_COLS)
    local ty = clamp(math_ceil(y), 1, TILE_ROWS)
    local rx = x - (tx - 1)
    local ry = y - (ty - 1)
    local cx = clamp(math_ceil(rx * TILE_SIZE), 1, TILE_SIZE)
    local cy = clamp(math_ceil(ry * TILE_SIZE), 1, TILE_SIZE)
    local gx = (tx - 1) * TILE_SIZE + (cx - 1)
    local gy = (ty - 1) * TILE_SIZE + (cy - 1)
    return gx, gy
end

local function cellToWorld(gx, gy)
    return (gx + 0.5) * INV_TILE_SIZE, (gy + 0.5) * INV_TILE_SIZE
end

local function buildTileLocationOverlay(tid, baseRows)
    if type(main) ~= "table" or type(main.location) ~= "table" then
        return nil
    end
    local locMgr = main.location
    if type(locMgr.getLogAreaList) ~= "function" or type(locMgr.get) ~= "function" then
        return nil
    end

    local okList, idList = pcall(locMgr.getLogAreaList, locMgr, tid)
    if not okList or type(idList) ~= "table" or #idList == 0 then
        return nil
    end

    local cityCoastRange = 0
    if type(main.config) == "table" and type(main.config.map) == "table" and type(main.config.map.get) == "function" then
        local okC, cVal = pcall(main.config.map.get, main.config.map, "cityCoastRange")
        if okC and type(cVal) == "number" and cVal > 0 then
            cityCoastRange = cVal
        end
    end

    local cityType = _G.CITY or 1
    local minilocType = _G.MINILOC or 2
    local tx = ((tid - 1) % TILE_COLS) + 1
    local ty = math_floor((tid - 1) / TILE_COLS) + 1
    local originX = tx - 1
    local originY = ty - 1

    local rowOverrides = nil

    local function ensureMutableRow(cy)
        if not rowOverrides then
            rowOverrides = {}
        end
        local r = rowOverrides[cy]
        if not r then
            r = {}
            local s = baseRows[cy]
            for i = 1, TILE_SIZE do
                r[i] = string_byte(s, i)
            end
            rowOverrides[cy] = r
        end
        return r
    end

    -- Apply in forward order 1..#idList so higher indices (#idList checked first in getAccurateId) win last
    for idx = 1, #idList do
        local locId = idList[idx]
        local okObj, loc = pcall(locMgr.get, locMgr, locId)
        if okObj and type(loc) == "table" and isFinite(loc.x) and isFinite(loc.y) then
            local okAcc, canAccess = true, true
            if type(locMgr.checkAccess) == "function" then
                okAcc, canAccess = pcall(locMgr.checkAccess, locMgr, loc)
            end
            if okAcc and canAccess then
                local size = tonumber(loc.size) or 0
                local halfR = size * 0.5
                local aType = loc.areaType
                local isCityOrMini = (aType == cityType) or (aType == minilocType)

                local targetBiome = loc.biomeId
                if not targetBiome and loc.parentId then
                    local okP, parent = pcall(locMgr.get, locMgr, loc.parentId)
                    if okP and type(parent) == "table" and parent.biomeId then
                        local okPA, pAcc = true, true
                        if type(locMgr.checkAccess) == "function" then
                            okPA, pAcc = pcall(locMgr.checkAccess, locMgr, parent)
                        end
                        if okPA and pAcc then
                            targetBiome = parent.biomeId
                        end
                    end
                end
                if isCityOrMini and not targetBiome then
                    targetBiome = _G.BIOME_CITY or BIOME_CITY
                end

                local outerR = halfR
                local hasCoastRing = (aType == cityType) and (cityCoastRange > 0) and (targetBiome ~= nil)
                if hasCoastRing then
                    outerR = halfR + cityCoastRange
                end

                if outerR > 0 and (targetBiome ~= nil or type(loc.getReplaceBiomeObj) == "function") then
                    local minCx = clamp(math_ceil((loc.x - outerR - originX) * TILE_SIZE), 1, TILE_SIZE)
                    local maxCx = clamp(math_ceil((loc.x + outerR - originX) * TILE_SIZE), 1, TILE_SIZE)
                    local minCy = clamp(math_ceil((loc.y - outerR - originY) * TILE_SIZE), 1, TILE_SIZE)
                    local maxCy = clamp(math_ceil((loc.y + outerR - originY) * TILE_SIZE), 1, TILE_SIZE)
                    local halfRSq = halfR * halfR
                    local outerRSq = outerR * outerR

                    for cy = minCy, maxCy do
                        local wy = originY + (cy - 0.5) * INV_TILE_SIZE
                        local dy = wy - loc.y
                        local dySq = dy * dy
                        if dySq <= outerRSq then
                            local rTbl = nil
                            local baseStr = baseRows[cy]
                            for cx = minCx, maxCx do
                                local wx = originX + (cx - 0.5) * INV_TILE_SIZE
                                local dx = wx - loc.x
                                local dSq = dx * dx + dySq
                                if dSq < halfRSq then
                                    if isCityOrMini and targetBiome ~= nil then
                                        rTbl = rTbl or ensureMutableRow(cy)
                                        rTbl[cx] = targetBiome
                                    elseif type(loc.getReplaceBiomeObj) == "function" then
                                        local baseB = string_byte(baseStr, cx)
                                        local okRep, repObj = pcall(loc.getReplaceBiomeObj, loc, baseB)
                                        if okRep and type(repObj) == "table" and type(repObj.id) == "number" then
                                            rTbl = rTbl or ensureMutableRow(cy)
                                            rTbl[cx] = repObj.id
                                        end
                                    end
                                elseif hasCoastRing and dSq < outerRSq then
                                    local curB = rTbl and rTbl[cx] or string_byte(baseStr, cx)
                                    if curB == BIOME_WATER then
                                        rTbl = rTbl or ensureMutableRow(cy)
                                        rTbl[cx] = BIOME_COAST
                                    end
                                end
                            end
                        end
                    end
                end
            end
        end
    end

    return rowOverrides
end

local function makeSearchBiomeSampler(customSampler)
    if type(customSampler) == "function" then
        local function extractCustomSubgrid(minX, minY, boxW, boxH)
            if boxW * boxH > 262144 or boxW > 2048 then
                return nil
            end
            local rows = {}
            local rowBuf = {}
            for ry = 0, boxH - 1 do
                local gy = minY + ry
                for rx = 1, boxW do
                    local b = customSampler(minX + rx - 1, gy)
                    rowBuf[rx] = (type(b) == "number" and b >= 0 and b <= 255) and b or 0
                end
                rows[ry + 1] = string_char(unpack_fn(rowBuf, 1, boxW))
            end
            return table_concat(rows)
        end
        return customSampler, extractCustomSubgrid
    end

    local loadedTiles = {}
    local loadedOverlays = {}

    local function ensureTileLoaded(tid)
        local baseRows = loadedTiles[tid]
        if baseRows == nil then
            baseRows = decodeTileBaseRows(tid) or false
            loadedTiles[tid] = baseRows
            if baseRows then
                loadedOverlays[tid] = buildTileLocationOverlay(tid, baseRows) or false
            end
        end
        return baseRows
    end

    local function sampleWorldBiome(gx, gy)
        if gx < 0 or gx >= WORLD_CELL_W or gy < 0 or gy >= WORLD_CELL_H then
            return BIOME_WATER
        end
        local tx = math_floor(gx * INV_TILE_SIZE) + 1
        local ty = math_floor(gy * INV_TILE_SIZE) + 1
        local tid = (ty - 1) * TILE_COLS + tx

        local baseRows = ensureTileLoaded(tid)
        if not baseRows then
            return 0
        end

        local cx = (gx % TILE_SIZE) + 1
        local cy = (gy % TILE_SIZE) + 1
        local ov = loadedOverlays[tid]
        if ov then
            local ovRow = ov[cy]
            if ovRow then
                return ovRow[cx]
            end
        end
        return string_byte(baseRows[cy], cx)
    end

    local function extractWorldSubgrid(minX, minY, boxW, boxH)
        local maxX = minX + boxW - 1
        local maxY = minY + boxH - 1
        local txStart = math_floor(minX * INV_TILE_SIZE) + 1
        local txEnd = math_floor(maxX * INV_TILE_SIZE) + 1
        local chunks = {}
        local nChunks = 0

        for gy = minY, maxY do
            local ty = math_floor(gy * INV_TILE_SIZE) + 1
            local cy = (gy % TILE_SIZE) + 1
            local rowTileBase = (ty - 1) * TILE_COLS
            for tx = txStart, txEnd do
                local tileMinGX = (tx - 1) * TILE_SIZE
                local tileMaxGX = tileMinGX + TILE_SIZE - 1
                local segMinGX = (minX > tileMinGX) and minX or tileMinGX
                local segMaxGX = (maxX < tileMaxGX) and maxX or tileMaxGX
                local c1 = (segMinGX - tileMinGX) + 1
                local c2 = (segMaxGX - tileMinGX) + 1
                local tid = rowTileBase + tx
                local baseRows = ensureTileLoaded(tid)
                nChunks = nChunks + 1
                if not baseRows then
                    chunks[nChunks] = string_rep("\0", c2 - c1 + 1)
                else
                    local ov = loadedOverlays[tid]
                    local ovRow = ov and ov[cy]
                    if ovRow then
                        chunks[nChunks] = string_char(unpack_fn(ovRow, c1, c2))
                    elseif c1 == 1 and c2 == TILE_SIZE then
                        chunks[nChunks] = baseRows[cy]
                    else
                        chunks[nChunks] = string_sub(baseRows[cy], c1, c2)
                    end
                end
            end
        end

        return table_concat(chunks)
    end

    return sampleWorldBiome, extractWorldSubgrid
end

-- ============================================================================
-- 3. Universal Vehicle Passability Rules (All Land, Water, Amphibious, Flying)
-- ============================================================================
local function buildPassabilityProfile(overrideProfile)
    if type(overrideProfile) == "table" then
        return overrideProfile
    end

    local profile = {
        canStart = true,
        allPassable = true,
        transportId = "walk",
        isWinter = false,
        passable = {},
    }

    if type(main) ~= "table" or type(main.biome) ~= "table" or type(main.calculate) ~= "table" then
        for b = 0, 10 do profile.passable[b] = true end
        return profile
    end

    local transportObj = nil
    if type(main.equipment) == "table" and type(main.equipment.getSlotItemObj) == "function" then
        local okT, tObj = pcall(main.equipment.getSlotItemObj, main.equipment, "transport")
        if okT and type(tObj) == "table" then
            transportObj = tObj
            profile.transportId = tostring(tObj.id or "transport")
        end
    end

    local isWinter = false
    if type(main.weather) == "table" and type(main.weather.checkWinter) == "function" then
        local okW, wRes = pcall(main.weather.checkWinter, main.weather)
        isWinter = (okW and wRes == true) or false
    end
    profile.isWinter = isWinter

    -- Water-only craft cannot start moving in winter (vanilla going_ice_hint)
    if transportObj and type(transportObj.canTravelByBiomeType) == "function" then
        local okWat, canWater = pcall(transportObj.canTravelByBiomeType, transportObj, "water")
        local okLnd, canLand = pcall(transportObj.canTravelByBiomeType, transportObj, "land")
        if okWat and canWater and okLnd and not canLand and isWinter then
            profile.canStart = false
            return profile
        end
    end

    local hasBlocked = false
    for b = 0, 10 do
        local okB, biomeObj = pcall(main.biome.get, main.biome, b)
        local terrainVal = 0
        if okB and type(biomeObj) == "table" then
            local okC, calcVal = pcall(main.calculate.get, main.calculate, "terrain", transportObj, biomeObj)
            if okC and type(calcVal) == "number" then
                terrainVal = calcVal
            else
                terrainVal = tonumber(biomeObj.terrain) or 0
            end
        end
        -- Matches lib.graphic checkMoveStop (`80.0 <= terrain` -> stop)
        local okMove = (terrainVal < 80.0)
        profile.passable[b] = okMove
        if not okMove then
            hasBlocked = true
        end
    end

    profile.allPassable = (not hasBlocked)
    return profile
end

-- ============================================================================
-- 4. Shortest-Detour A* Pathfinder + Supercover LOS String-Pulling
-- ============================================================================
local DIR_DX = { 1, -1, 0, 0, 1, 1, -1, -1 }
local DIR_DY = { 0, 0, 1, -1, 1, -1, 1, -1 }
local DIR_COST = { 1.0, 1.0, 1.0, 1.0, 1.41421356, 1.41421356, 1.41421356, 1.41421356 }

local function isStepAllowed(bFrom, bTo, passable)
    if not passable[bTo] then
        return false
    end
    -- Matches lib.graphic notCoastNext: direct WATER (4) -> BIOME_CITY (10) stops without coast
    if bFrom == BIOME_WATER and bTo == BIOME_CITY then
        return false
    end
    return true
end

-- Continuous world-space thick raycast so floating-point enterFrame steps never nick blocked corners
local function isSegmentClearWorld(ax, ay, bx, by, sampleBiome, passable)
    local dx = bx - ax
    local dy = by - ay
    local distCells = math_sqrt(dx * dx + dy * dy) * TILE_SIZE
    if distCells <= 1e-4 then
        local gx, gy = worldToCell(bx, by)
        return passable[sampleBiome(gx, gy)] == true
    end

    local steps = math_max(2, math_ceil(distCells * 3.0)) -- ~0.33 cell step
    local invSteps = 1.0 / steps

    -- Perpendicular offset (~0.20 cell) to guard against grazing diagonal water pixels
    local len = math_sqrt(dx * dx + dy * dy)
    local px = (-dy / len) * (0.20 * INV_TILE_SIZE)
    local py = (dx / len) * (0.20 * INV_TILE_SIZE)

    local gx0, gy0 = worldToCell(ax, ay)
    local prevB = sampleBiome(gx0, gy0)
    if not passable[prevB] then
        return false
    end

    for i = 1, steps do
        local t = i * invSteps
        local cx = ax + dx * t
        local cy = ay + dy * t

        local gx, gy = worldToCell(cx, cy)
        local b = sampleBiome(gx, gy)
        if not isStepAllowed(prevB, b, passable) then
            return false
        end

        if i < steps then
            local lgx, lgy = worldToCell(cx + px, cy + py)
            local lb = sampleBiome(lgx, lgy)
            if not isStepAllowed(prevB, lb, passable) then
                return false
            end
            local rgx, rgy = worldToCell(cx - px, cy - py)
            local rb = sampleBiome(rgx, rgy)
            if not isStepAllowed(prevB, rb, passable) then
                return false
            end
        end

        prevB = b
    end

    return true
end

local function findNearestPassableCell(gx, gy, maxRadius, sampleBiome, passable)
    if passable[sampleBiome(gx, gy)] then
        return gx, gy, false
    end
    local bestX, bestY = nil, nil
    local bestDSq = 1e18

    for r = 1, maxRadius do
        local foundRing = false
        for dy = -r, r do
            local ny = gy + dy
            if ny >= 0 and ny < WORLD_CELL_H then
                local absDy = math_abs(dy)
                for dx = -r, r do
                    if absDy == r or math_abs(dx) == r then
                        local nx = gx + dx
                        if nx >= 0 and nx < WORLD_CELL_W then
                            if passable[sampleBiome(nx, ny)] then
                                local dSq = dx * dx + dy * dy
                                if dSq < bestDSq then
                                    bestDSq = dSq
                                    bestX, bestY = nx, ny
                                    foundRing = true
                                end
                            end
                        end
                    end
                end
            end
        end
        if foundRing and r >= 2 then
            -- One extra ring guarantees Euclidean optimum vs Chebyshev square corners
            local limitR = math_min(maxRadius, math_ceil(math_sqrt(bestDSq)))
            if r >= limitR then
                break
            end
        end
    end

    if bestX then
        return bestX, bestY, true
    end
    return nil, nil, false
end

local function canCoarseStep(x0, y0, dx, dy, stride, sampleBiome, passable)
    local prevB = sampleBiome(x0, y0)
    for s = 1, stride do
        local nx = x0 + dx * s
        local ny = y0 + dy * s
        if nx < 0 or nx >= WORLD_CELL_W or ny < 0 or ny >= WORLD_CELL_H then
            return false
        end
        local nb = sampleBiome(nx, ny)
        if not isStepAllowed(prevB, nb, passable) then
            return false
        end
        if dx ~= 0 and dy ~= 0 then
            local b1 = sampleBiome(x0 + dx * (s - 1) + dx, y0 + dy * (s - 1))
            local b2 = sampleBiome(x0 + dx * (s - 1), y0 + dy * (s - 1) + dy)
            if not isStepAllowed(prevB, b1, passable) or not isStepAllowed(prevB, b2, passable) then
                return false
            end
        end
        prevB = nb
    end
    return true
end

local function encodePassableBytes(passable)
    local chars = {}
    for b, ok in pairs(passable) do
        if ok and type(b) == "number" and b >= 0 and b <= 255 and b == math_floor(b) then
            chars[#chars + 1] = b
        end
    end
    if #chars == 0 then
        return ""
    end
    return string_char(unpack_fn(chars, 1, #chars))
end

local function tryNativeCorridorAStar(sx, sy, gx, gy, stride, maxNodes, sampleBiome, extractSubgrid, passable)
    if not (nativeAccel and type(nativeAccel.astar_subgrid) == "function" and type(extractSubgrid) == "function") then
        return nil
    end
    if not passable[sampleBiome(gx, gy)] then
        return nil
    end

    local pad = (stride == 1) and 256 or (128 * stride)
    local minX = clamp(math_min(sx, gx) - pad, 0, WORLD_CELL_W - 1)
    local maxX = clamp(math_max(sx, gx) + pad, 0, WORLD_CELL_W - 1)
    local minY = clamp(math_min(sy, gy) - pad, 0, WORLD_CELL_H - 1)
    local maxY = clamp(math_max(sy, gy) + pad, 0, WORLD_CELL_H - 1)

    if stride > 1 then
        minX = minX - (minX % stride)
        minY = minY - (minY % stride)
    end

    local boxW = maxX - minX + 1
    local boxH = maxY - minY + 1
    if boxW <= 0 or boxH <= 0 or (boxW * boxH) > 1310720 then
        return nil
    end

    local gridBytes = extractSubgrid(minX, minY, boxW, boxH)
    if type(gridBytes) ~= "string" or #gridBytes < (boxW * boxH) then
        return nil
    end

    local passBytes = encodePassableBytes(passable)
    local okCall, flatPath, reached = pcall(
        nativeAccel.astar_subgrid,
        gridBytes,
        boxW,
        boxH,
        passBytes,
        sx - minX,
        sy - minY,
        gx - minX,
        gy - minY,
        stride,
        maxNodes
    )
    if not okCall or type(flatPath) ~= "table" or #flatPath < 2 then
        return nil
    end

    local coversFullWorld = (minX == 0 and maxX == WORLD_CELL_W - 1 and minY == 0 and maxY == WORLD_CELL_H - 1)
    if not reached and not coversFullWorld then
        -- Detour may wrap outside the padded corridor; let unbounded grid search verify
        return nil
    end

    local nPts = math_floor(#flatPath * 0.5)
    if nPts <= 1 and not reached then
        return nil
    end

    local cellPath = {}
    for i = 1, nPts do
        local base = (i - 1) * 2
        cellPath[i] = {
            gx = minX + flatPath[base + 1],
            gy = minY + flatPath[base + 2],
        }
    end
    if reached and (cellPath[#cellPath].gx ~= gx or cellPath[#cellPath].gy ~= gy) then
        cellPath[#cellPath + 1] = { gx = gx, gy = gy }
    end
    return cellPath, reached, nPts
end

local function runGridAStar(sx, sy, gx, gy, stride, maxNodes, sampleBiome, passable, extractSubgrid)
    if stride > 1 then
        sx = sx - (sx % stride)
        sy = sy - (sy % stride)
        -- Snap snapped coarse start if needed
        if not passable[sampleBiome(sx, sy)] then
            local nsx, nsy = findNearestPassableCell(sx, sy, stride * 2, sampleBiome, passable)
            if not nsx then return nil, false, 0 end
            sx, sy = nsx, nsy
        end
    end

    local nPath, nReached, nPts = tryNativeCorridorAStar(
        sx, sy, gx, gy, stride, maxNodes, sampleBiome, extractSubgrid, passable
    )
    if nPath then
        return nPath, nReached, nPts
    end

    local startKey = sy * WORLD_CELL_W + sx
    local goalKey = gy * WORLD_CELL_W + gx

    local gScore = {}
    local parent = {}
    local closed = {}

    local heapKeys = {}
    local heapF = {}
    local heapSize = 0

    local function heapPush(k, f)
        heapSize = heapSize + 1
        local i = heapSize
        while i > 1 do
            local p = math_floor(i * 0.5)
            if heapF[p] <= f then
                break
            end
            heapKeys[i] = heapKeys[p]
            heapF[i] = heapF[p]
            i = p
        end
        heapKeys[i] = k
        heapF[i] = f
    end

    local function heapPop()
        local topK = heapKeys[1]
        local lastK = heapKeys[heapSize]
        local lastF = heapF[heapSize]
        heapKeys[heapSize] = nil
        heapF[heapSize] = nil
        heapSize = heapSize - 1
        if heapSize > 0 then
            local i = 1
            local half = math_floor(heapSize * 0.5)
            while i <= half do
                local l = i + i
                local r = l + 1
                local best = l
                if r <= heapSize and heapF[r] < heapF[l] then
                    best = r
                end
                if lastF <= heapF[best] then
                    break
                end
                heapKeys[i] = heapKeys[best]
                heapF[i] = heapF[best]
                i = best
            end
            heapKeys[i] = lastK
            heapF[i] = lastF
        end
        return topK
    end

    local function octileH(cx, cy)
        local adx = math_abs(gx - cx)
        local ady = math_abs(gy - cy)
        if adx > ady then
            return (adx + 0.41421356 * ady) * 1.06
        else
            return (ady + 0.41421356 * adx) * 1.06
        end
    end

    gScore[startKey] = 0.0
    parent[startKey] = -1
    heapPush(startKey, octileH(sx, sy))

    local bestKey = startKey
    local bestGoalDistSq = (gx - sx) * (gx - sx) + (gy - sy) * (gy - sy)
    local bestGoalG = 0.0
    local reachedExact = false
    local expanded = 0
    local goalTolSq = (stride > 1) and (stride * stride * 2) or 0

    while heapSize > 0 and expanded < maxNodes do
        local curKey = heapPop()
        if not closed[curKey] then
            closed[curKey] = true
            expanded = expanded + 1

            local cx = curKey % WORLD_CELL_W
            local cy = (curKey - cx) / WORLD_CELL_W
            local curG = gScore[curKey]

            local dGoalSq = (gx - cx) * (gx - cx) + (gy - cy) * (gy - cy)
            if dGoalSq < bestGoalDistSq or (dGoalSq == bestGoalDistSq and curG < bestGoalG) then
                bestGoalDistSq = dGoalSq
                bestKey = curKey
                bestGoalG = curG
            end

            if curKey == goalKey or (goalTolSq > 0 and dGoalSq <= goalTolSq) then
                bestKey = curKey
                reachedExact = true
                break
            end

            local curB = sampleBiome(cx, cy)

            if stride == 1 then
                local eOk = (cx + 1 < WORLD_CELL_W) and isStepAllowed(curB, sampleBiome(cx + 1, cy), passable)
                local wOk = (cx - 1 >= 0) and isStepAllowed(curB, sampleBiome(cx - 1, cy), passable)
                local sOk = (cy + 1 < WORLD_CELL_H) and isStepAllowed(curB, sampleBiome(cx, cy + 1), passable)
                local nOk = (cy - 1 >= 0) and isStepAllowed(curB, sampleBiome(cx, cy - 1), passable)

                -- Slight +0.08 penalty when hugging an impassable edge so routes keep 1-cell clearance on open shores
                local nearShorePenalty = (eOk and wOk and sOk and nOk) and 0.0 or 0.08

                for dir = 1, 8 do
                    local dx = DIR_DX[dir]
                    local dy = DIR_DY[dir]
                    local nx = cx + dx
                    local ny = cy + dy
                    if nx >= 0 and nx < WORLD_CELL_W and ny >= 0 and ny < WORLD_CELL_H then
                        local okStep = false
                        if dir == 1 then okStep = eOk
                        elseif dir == 2 then okStep = wOk
                        elseif dir == 3 then okStep = sOk
                        elseif dir == 4 then okStep = nOk
                        elseif dir == 5 then okStep = (eOk and sOk) and isStepAllowed(curB, sampleBiome(nx, ny), passable)
                        elseif dir == 6 then okStep = (eOk and nOk) and isStepAllowed(curB, sampleBiome(nx, ny), passable)
                        elseif dir == 7 then okStep = (wOk and sOk) and isStepAllowed(curB, sampleBiome(nx, ny), passable)
                        elseif dir == 8 then okStep = (wOk and nOk) and isStepAllowed(curB, sampleBiome(nx, ny), passable)
                        end

                        if okStep then
                            local nKey = ny * WORLD_CELL_W + nx
                            if not closed[nKey] then
                                local ng = curG + DIR_COST[dir] + nearShorePenalty
                                local prevG = gScore[nKey]
                                if prevG == nil or ng < prevG then
                                    gScore[nKey] = ng
                                    parent[nKey] = curKey
                                    heapPush(nKey, ng + octileH(nx, ny))
                                end
                            end
                        end
                    end
                end
            else
                for dir = 1, 8 do
                    local dx = DIR_DX[dir]
                    local dy = DIR_DY[dir]
                    local nx = cx + dx * stride
                    local ny = cy + dy * stride
                    if nx >= 0 and nx < WORLD_CELL_W and ny >= 0 and ny < WORLD_CELL_H then
                        local nKey = ny * WORLD_CELL_W + nx
                        if not closed[nKey] and canCoarseStep(cx, cy, dx, dy, stride, sampleBiome, passable) then
                            local ng = curG + DIR_COST[dir] * stride
                            local prevG = gScore[nKey]
                            if prevG == nil or ng < prevG then
                                gScore[nKey] = ng
                                parent[nKey] = curKey
                                heapPush(nKey, ng + octileH(nx, ny))
                            end
                        end
                    end
                end
            end
        end
    end

    if bestKey == startKey and not reachedExact then
        return nil, false, expanded
    end

    local rev = {}
    local k = bestKey
    local guard = 0
    while k ~= nil and k >= 0 and guard < 200000 do
        guard = guard + 1
        local x = k % WORLD_CELL_W
        local y = (k - x) / WORLD_CELL_W
        rev[#rev + 1] = { gx = x, gy = y }
        k = parent[k]
    end

    local cellPath = {}
    for i = #rev, 1, -1 do
        cellPath[#cellPath + 1] = rev[i]
    end

    if reachedExact and (cellPath[#cellPath].gx ~= gx or cellPath[#cellPath].gy ~= gy) then
        cellPath[#cellPath + 1] = { gx = gx, gy = gy }
    end

    return cellPath, reachedExact, expanded
end

local function smoothCellPathToWorld(startWX, startWY, goalWX, goalWY, cellPath, reachedExact, snappedGoal, sampleBiome, passable)
    local rawPts = { { x = startWX, y = startWY } }
    for i = 2, #cellPath do
        local wx, wy = cellToWorld(cellPath[i].gx, cellPath[i].gy)
        rawPts[#rawPts + 1] = { x = wx, y = wy }
    end

    if reachedExact and not snappedGoal then
        local last = rawPts[#rawPts]
        if isSegmentClearWorld(last.x, last.y, goalWX, goalWY, sampleBiome, passable) then
            rawPts[#rawPts] = { x = goalWX, y = goalWY }
        end
    end

    if #rawPts <= 2 then
        return { rawPts[#rawPts] }
    end

    -- Greedy string-pulling with binary jump probes for long smooth coastlines
    local waypoints = {}
    local anchorIdx = 1
    local total = #rawPts

    while anchorIdx < total do
        local ax = rawPts[anchorIdx].x
        local ay = rawPts[anchorIdx].y
        local bestIdx = anchorIdx + 1

        -- Exponential + binary probe forward from anchorIdx
        local step = 1
        while anchorIdx + step <= total do
            local probe = anchorIdx + step
            if isSegmentClearWorld(ax, ay, rawPts[probe].x, rawPts[probe].y, sampleBiome, passable) then
                bestIdx = probe
                step = step * 2
            else
                break
            end
        end

        local lo = bestIdx + 1
        local hi = math_min(total, anchorIdx + step)
        while lo <= hi do
            local mid = math_floor((lo + hi) * 0.5)
            if isSegmentClearWorld(ax, ay, rawPts[mid].x, rawPts[mid].y, sampleBiome, passable) then
                bestIdx = mid
                lo = mid + 1
            else
                hi = mid - 1
            end
        end

        -- Also check direct jump to final point in case curved coast cleared around an obstacle
        if bestIdx < total and isSegmentClearWorld(ax, ay, rawPts[total].x, rawPts[total].y, sampleBiome, passable) then
            bestIdx = total
        end

        waypoints[#waypoints + 1] = { x = rawPts[bestIdx].x, y = rawPts[bestIdx].y }
        anchorIdx = bestIdx
    end

    return waypoints
end

local function computeShortestDetour(startWX, startWY, goalWX, goalWY, opts)
    opts = opts or {}
    if not (isFinite(startWX) and isFinite(startWY) and isFinite(goalWX) and isFinite(goalWY)) then
        return nil, "invalid_coords"
    end

    local profile = buildPassabilityProfile(opts.profile)
    if not profile.canStart then
        return nil, "blocked_start_season"
    end

    local dWorld = distXY(startWX, startWY, goalWX, goalWY)
    if dWorld < 0.0015 then
        return { { x = goalWX, y = goalWY } }, "direct_short"
    end

    local sampleBiome, extractSubgrid = makeSearchBiomeSampler(opts.sampleBiome)
    local passable = profile.passable

    if profile.allPassable and isSegmentClearWorld(startWX, startWY, goalWX, goalWY, sampleBiome, passable) then
        return { { x = goalWX, y = goalWY } }, "direct_all_passable"
    end

    -- Fast Path: straight line has zero blocked cells
    if isSegmentClearWorld(startWX, startWY, goalWX, goalWY, sampleBiome, passable) then
        return { { x = goalWX, y = goalWY } }, "direct_clear"
    end

    local sx, sy = worldToCell(startWX, startWY)
    local gx, gy = worldToCell(goalWX, goalWY)

    local nsx, nsy = findNearestPassableCell(sx, sy, 3, sampleBiome, passable)
    if not nsx then
        return nil, "start_trapped"
    end
    sx, sy = nsx, nsy

    local ngx, ngy, snappedGoal = findNearestPassableCell(gx, gy, 64, sampleBiome, passable)
    if not ngx then
        -- Entire target vicinity is blocked (e.g. click deep in middle of ocean); aim toward gx,gy so A* finds closest shore
        ngx, ngy, snappedGoal = gx, gy, true
    end

    local memoKey = nil
    if ModAPI and ModAPI.highRamMode and opts.sampleBiome == nil then
        memoKey = string.format("%d:%d:%d:%d:%s:%s", sx, sy, ngx, ngy, tostring(profile.transportId), tostring(profile.isWinter))
        local hit = routeMemo[memoKey]
        if hit then
            return cloneWaypoints(hit.wps), hit.mode
        end
    end

    -- Tier 1: Exact 1-cell resolution (catches narrow 1..3 cell river bridges accurately)
    local cellPath, reachedExact, expanded = runGridAStar(
        sx, sy, ngx, ngy, 1, MAX_EXACT_NODES, sampleBiome, passable, extractSubgrid
    )

    -- Tier 2: Coarse 3-cell fallback for continent-spanning sea detours
    local cellDist = distXY(sx, sy, ngx, ngy)
    if (not reachedExact) and expanded >= MAX_EXACT_NODES and cellDist > 220 then
        local cPath, cExact = runGridAStar(
            sx, sy, ngx, ngy, COARSE_STRIDE, MAX_COARSE_NODES, sampleBiome, passable, extractSubgrid
        )
        if cPath and (cExact or (not cellPath) or #cPath > 2) then
            cellPath = cPath
            reachedExact = cExact
        end
    end

    if not cellPath or #cellPath == 0 then
        return nil, "no_detour"
    end

    local waypoints = smoothCellPathToWorld(
        startWX, startWY, goalWX, goalWY,
        cellPath, reachedExact, snappedGoal,
        sampleBiome, passable
    )

    local mode = reachedExact and (snappedGoal and "detour_shore" or "detour") or "detour_closest_shore"
    if memoKey and waypoints and #waypoints > 0 then
        routeMemo[memoKey] = { wps = cloneWaypoints(waypoints), mode = mode }
        routeMemoOrder[#routeMemoOrder + 1] = memoKey
        while #routeMemoOrder > MAX_ROUTE_MEMO do
            local ev = table.remove(routeMemoOrder, 1)
            routeMemo[ev] = nil
        end
    end
    return waypoints, mode
end

-- ============================================================================
-- 5. Live Route Line Visualization (lib.map.map_route_manager)
-- ============================================================================
ModAPI.onModule("lib.config.map_route_config", function(cfg)
    if type(cfg) == "table" then
        cfg.enabled = true
        cfg.styleList = cfg.styleList or {}
        if not cfg.styleList[ROUTE_STYLE_ID] then
            cfg.styleList[ROUTE_STYLE_ID] = {
                arrowLength = 0.046,
                arrowWidth = 0.042,
                blendMode = "normal",
                color = { 0.34, 0.86, 0.42, 0.80 },
                lineWidth = 0.016,
                maxZoom = 0.85,
                zoomCompensation = 0.72,
            }
        end
    end
    return cfg
end)

local function clearRouteVisual()
    if type(main) ~= "table" or type(main.map) ~= "table" then
        return
    end
    local rm = main.map.routeManager
    if type(rm) == "table" and type(rm.removeRoute) == "function" then
        pcall(rm.removeRoute, rm, ROUTE_ID)
    end
end

local function drawRouteVisual(originPos, waypoints, startIdx)
    if type(main) ~= "table" or type(main.map) ~= "table" then
        return
    end
    local rm = main.map.routeManager
    if type(rm) ~= "table" or type(rm.createRoute) ~= "function" then
        return
    end
    if type(originPos) ~= "table" or type(waypoints) ~= "table" then
        clearRouteVisual()
        return
    end

    local pts = { { x = originPos.x, y = originPos.y } }
    for i = (startIdx or 1), #waypoints do
        local wp = waypoints[i]
        if wp and isFinite(wp.x) and isFinite(wp.y) then
            pts[#pts + 1] = { x = wp.x, y = wp.y }
        end
    end
    if #pts < 2 then
        clearRouteVisual()
        return
    end

    pcall(function()
        if type(rm.create) == "function" then
            rm:create()
        end
        rm:createRoute({
            id = ROUTE_ID,
            styleId = ROUTE_STYLE_ID,
            points = pts,
        })
        if type(rm.setRouteVisible) == "function" then
            rm:setRouteVisible(ROUTE_ID, true)
        end
        if type(rm.update) == "function" then
            rm:update()
        end
    end)
end

-- ============================================================================
-- 6. Waypoint Queue Controller (PC & Android, Single-Tap & Double-Tap)
-- ============================================================================
local navState = {
    enabled = true,
    active = false,
    internalCacheEdit = false,
    waypoints = nil,
    idx = 1,
    finalDest = nil,
    mode = nil,
    frameTick = 0,
    previewDest = nil,
    previewStart = nil,
    previewWaypoints = nil,
    previewMode = nil,
    previewTransport = nil,
    previewWinter = nil,
}

local function resetNavState(keepPreview)
    navState.active = false
    navState.waypoints = nil
    navState.idx = 1
    navState.finalDest = nil
    navState.mode = nil
    navState.frameTick = 0
    if not keepPreview then
        navState.previewDest = nil
        navState.previewStart = nil
        navState.previewWaypoints = nil
        navState.previewMode = nil
        clearRouteVisual()
    end
end

local function setEngineTargetPos(pt)
    if type(main) ~= "table" or type(main.cache) ~= "table" or type(main.cache.edit) ~= "function" then
        return
    end
    navState.internalCacheEdit = true
    pcall(main.cache.edit, main.cache, "targetPos", pt and { x = pt.x, y = pt.y } or nil)
    navState.internalCacheEdit = false
end

local function getPlayerPos()
    if type(main) == "table" and type(main.character) == "table" and type(main.character.get) == "function" then
        local ok, pos = pcall(main.character.get, main.character, "position")
        if ok and type(pos) == "table" and isFinite(pos.x) and isFinite(pos.y) then
            return pos
        end
    end
    return nil
end

local function isNavigationEligible()
    if not navState.enabled then
        return false
    end
    if ModAPI and type(ModAPI.isSandboxMode) == "function" and ModAPI.isSandboxMode() then
        return false
    end
    if type(main) ~= "table" or main.gamePaused then
        return false
    end
    if type(main.tutorial) == "table" and type(main.tutorial.isFixedMap) == "function" then
        local okF, fixed = pcall(main.tutorial.isFixedMap, main.tutorial)
        if okF and fixed then
            return false
        end
    end
    return true
end

local function planRouteForTarget(destPt)
    local pos = getPlayerPos()
    if not pos or type(destPt) ~= "table" or not (isFinite(destPt.x) and isFinite(destPt.y)) then
        return nil, "no_pos"
    end

    local profile = buildPassabilityProfile()
    if not profile.canStart then
        return nil, "blocked_start_season"
    end

    -- Reuse fresh double-tap preview if start, destination, vehicle, and weather still match
    if navState.previewWaypoints
        and navState.previewDest
        and navState.previewStart
        and navState.previewTransport == profile.transportId
        and navState.previewWinter == profile.isWinter
        and distXY(navState.previewDest.x, navState.previewDest.y, destPt.x, destPt.y) < 1e-4
        and distXY(navState.previewStart.x, navState.previewStart.y, pos.x, pos.y) < 0.001
    then
        return navState.previewWaypoints, navState.previewMode
    end

    local waypoints, mode = computeShortestDetour(pos.x, pos.y, destPt.x, destPt.y, { profile = profile })
    return waypoints, mode
end

local function needsManagedRoute(waypoints, mode, rawDest)
    if type(waypoints) ~= "table" or #waypoints == 0 then
        return false
    end
    if #waypoints >= 2 then
        return true
    end
    if mode == "detour_shore" or mode == "detour_closest_shore" then
        local wp1 = waypoints[1]
        if rawDest and distXY(wp1.x, wp1.y, rawDest.x, rawDest.y) > 0.0008 then
            return true
        end
    end
    return false
end

local function activateManagedRoute(waypoints, mode)
    local pos = getPlayerPos()
    navState.active = true
    navState.waypoints = waypoints
    navState.idx = 1
    navState.finalDest = waypoints[#waypoints]
    navState.mode = mode
    navState.frameTick = 0
    navState.previewWaypoints = nil
    setEngineTargetPos(waypoints[1])
    if pos then
        drawRouteVisual(pos, waypoints, 1)
    end
end

-- Hook 1: Intercept external targetPos edits (map tap on PC & Android, single-tap & double-tap)
ModAPI.onModule("lib.cache", function(cacheMod)
    if type(cacheMod) ~= "table" or type(cacheMod.edit) ~= "function" then
        return cacheMod
    end
    if cacheMod.__smart_nav_wrapped then
        return cacheMod
    end
    cacheMod.__smart_nav_wrapped = true

    local origEdit = cacheMod.edit
    cacheMod.edit = function(self, key, val, ...)
        local res = origEdit(self, key, val, ...)
        if key == "targetPos" and not navState.internalCacheEdit then
            if val == nil then
                resetNavState(false)
            elseif type(val) == "table" and isFinite(val.x) and isFinite(val.y) and isNavigationEligible() then
                -- New external destination chosen
                resetNavState(false)
                local pos = getPlayerPos()
                local isDoubleTap = false
                if type(main) == "table" and type(main.setting) == "table" and type(main.setting.get) == "function" then
                    local okD, dtVal = pcall(main.setting.get, main.setting, "doubleTap")
                    isDoubleTap = (okD and dtVal == 1)
                end
                local isGoing = false
                if type(self.get) == "function" then
                    local okG, gVal = pcall(self.get, self, "go")
                    isGoing = (okG and gVal == true)
                end

                if pos and (isDoubleTap or isGoing) then
                    local profile = buildPassabilityProfile()
                    local wps, mode = computeShortestDetour(pos.x, pos.y, val.x, val.y, { profile = profile })
                    if isGoing and isDoubleTap then
                        -- Mid-travel retarget while doubleTap==1 does not call character:move again
                        if needsManagedRoute(wps, mode, val) then
                            activateManagedRoute(wps, mode)
                        end
                    elseif isDoubleTap and not isGoing then
                        -- Double-Tap 1st tap: keep targetPos on final destination so dest_mark pin stays at click,
                        -- and draw live route preview line around water!
                        navState.previewDest = { x = val.x, y = val.y }
                        navState.previewStart = { x = pos.x, y = pos.y }
                        navState.previewWaypoints = wps
                        navState.previewMode = mode
                        navState.previewTransport = profile.transportId
                        navState.previewWinter = profile.isWinter
                        if needsManagedRoute(wps, mode, val) then
                            drawRouteVisual(pos, wps, 1)
                        end
                    end
                end
            end
        end
        return res
    end
    return cacheMod
end)

-- Hook 2: Intercept character:move (starts movement in both Single-Tap and Double-Tap/Navigator UI, or stops)
ModAPI.onModule("lib.character", function(charMod)
    if type(charMod) ~= "table" or type(charMod.move) ~= "function" then
        return charMod
    end
    if charMod.__smart_nav_wrapped then
        return charMod
    end
    charMod.__smart_nav_wrapped = true

    local origMove = charMod.move
    charMod.move = function(self, opts, ...)
        local isStop = (type(opts) == "table" and opts.stop == true)
        if isStop then
            resetNavState(false)
            return origMove(self, opts, ...)
        end

        if isNavigationEligible() and type(main) == "table" and type(main.cache) == "table" then
            local okT, tgt = pcall(main.cache.get, main.cache, "targetPos")
            if okT and type(tgt) == "table" and isFinite(tgt.x) and isFinite(tgt.y) then
                -- Skip re-planning if already actively steering toward current waypoint
                local curWp = navState.active and navState.waypoints and navState.waypoints[navState.idx] or nil
                local alreadySteering = curWp and (distXY(curWp.x, curWp.y, tgt.x, tgt.y) < 1e-5)

                if not alreadySteering then
                    local wps, mode = planRouteForTarget(tgt)
                    if needsManagedRoute(wps, mode, tgt) then
                        activateManagedRoute(wps, mode)
                    else
                        resetNavState(false)
                    end
                end
            end
        end

        local res = origMove(self, opts, ...)

        -- If move was rejected (no fuel, overloaded, frozen water), clean up route state
        if navState.active and type(main) == "table" and type(main.cache) == "table" then
            local okG, isGoing = pcall(main.cache.get, main.cache, "go")
            if not (okG and isGoing) then
                -- Restore final targetPos pin so player keeps their marker
                if navState.finalDest then
                    setEngineTargetPos(navState.finalDest)
                end
                resetNavState(false)
            end
        end

        return res
    end

    if type(charMod.oneStep) == "function" and not charMod.__smart_nav_onestep_wrapped then
        charMod.__smart_nav_onestep_wrapped = true
        local origOneStep = charMod.oneStep
        charMod.oneStep = function(self, ...)
            if navState.active and navState.waypoints and navState.idx < #navState.waypoints then
                if type(main) == "table" and type(main.cache) == "table" and type(main.cache.table) == "table" then
                    local ct = main.cache.table
                    if ct.isLastStep and not (ct.isOverload or ct.isStopMove or ct.isWaterNext or ct.isLandNext or ct.notCoastNext) then
                        local pos = getPlayerPos()
                        local wp = navState.waypoints[navState.idx]
                        if pos and wp and distXY(pos.x, pos.y, wp.x, wp.y) <= 0.004 then
                            navState.idx = navState.idx + 1
                            setEngineTargetPos(navState.waypoints[navState.idx])
                            ct.isLastStep = nil
                            ct.go = true
                        end
                    end
                end
            end
            return origOneStep(self, ...)
        end
    end

    return charMod
end)

-- Hook 3: Clean up on explicit clearTargetPos
ModAPI.onModule("lib.map.map", function(mapMod)
    if type(mapMod) == "table" and type(mapMod.clearTargetPos) == "function" and not mapMod.__smart_nav_wrapped then
        mapMod.__smart_nav_wrapped = true
        local origClear = mapMod.clearTargetPos
        mapMod.clearTargetPos = function(self, ...)
            resetNavState(false)
            return origClear(self, ...)
        end
    end
    return mapMod
end)

-- Hook 4: Per-frame waypoint handoff (registered before lib.graphic so corners advance with zero pause)
local function onEnterFrame()
    if not navState.active then
        return
    end
    if not isNavigationEligible() then
        resetNavState(false)
        return
    end
    if type(main) ~= "table" or type(main.cache) ~= "table" or type(main.cache.table) ~= "table" then
        return
    end

    local cacheTbl = main.cache.table
    local pos = getPlayerPos()
    local waypoints = navState.waypoints
    if not pos or type(waypoints) ~= "table" or #waypoints == 0 then
        resetNavState(false)
        return
    end

    if cacheTbl.isOverload or cacheTbl.isStopMove or cacheTbl.isWaterNext or cacheTbl.isLandNext or cacheTbl.notCoastNext then
        resetNavState(false)
        return
    end

    -- Compute exact per-frame step distance matching lib.graphic
    local baseStep = tonumber(cacheTbl.step) or (INV_TILE_SIZE * 500.0 * 0.001)
    local dtMult = (type(_G.deltatime) == "table" and tonumber(_G.deltatime.deltaMult)) or 1.0
    local frameStep = math_max(baseStep * dtMult, 0.0005)

    local advanced = false
    while navState.idx < #waypoints do
        local wp = waypoints[navState.idx]
        local d = distXY(pos.x, pos.y, wp.x, wp.y)
        if d <= frameStep * 1.08 then
            pos.x = wp.x
            pos.y = wp.y
            frameStep = math_max(0.0002, frameStep - d)
            navState.idx = navState.idx + 1
            local nextWp = waypoints[navState.idx]
            setEngineTargetPos(nextWp)
            cacheTbl.isLastStep = nil
            cacheTbl.go = true
            advanced = true
        else
            break
        end
    end

    if not cacheTbl.go then
        local finalWp = waypoints[#waypoints]
        if navState.idx >= #waypoints and finalWp and distXY(pos.x, pos.y, finalWp.x, finalWp.y) <= math_max(frameStep * 1.5, 0.002) then
            resetNavState(false)
        else
            -- Stopped externally (e.g. battle, event popup, out of fuel)
            resetNavState(false)
        end
        return
    end

    navState.frameTick = navState.frameTick + 1
    if advanced or (navState.frameTick % 12 == 0) then
        drawRouteVisual(pos, waypoints, navState.idx)
    end
end

local enterFrameAttached = false
local function ensureEnterFrameListener()
    if not enterFrameAttached and Runtime and type(Runtime.addEventListener) == "function" then
        enterFrameAttached = true
        Runtime:addEventListener("enterFrame", onEnterFrame)
    end
end
ensureEnterFrameListener()
if ModAPI and type(ModAPI.onGameBoot) == "function" then
    ModAPI.onGameBoot(ensureEnterFrameListener)
end

-- Clean up active route on game load / battle init if ModAPI.events is available
if ModAPI and type(ModAPI.events) == "table" and type(ModAPI.events.on) == "function" then
    ModAPI.events.on("game:load:post", function()
        resetNavState(false)
    end, { id = "smart_nav_on_load" })
    ModAPI.events.on("battle:init", function()
        resetNavState(false)
    end, { id = "smart_nav_on_battle" })
end

-- Public API for diagnostics, other mods, and live autotest verification
local SmartNavigator = {
    version = "1.1.0",
    computeShortestDetour = computeShortestDetour,
    worldToCell = worldToCell,
    cellToWorld = cellToWorld,
    decodeTileBaseRows = decodeTileBaseRows,
    buildPassabilityProfile = buildPassabilityProfile,
    setEnabled = function(flag)
        navState.enabled = (flag ~= false)
        if not navState.enabled then
            resetNavState(false)
        end
    end,
    isEnabled = function()
        return navState.enabled
    end,
    getState = function()
        return {
            enabled = navState.enabled,
            active = navState.active,
            idx = navState.idx,
            waypointCount = navState.waypoints and #navState.waypoints or 0,
            mode = navState.mode,
            finalDest = navState.finalDest,
            nativePlugin = (nativeAccel ~= nil),
            highRamMode = (ModAPI and ModAPI.highRamMode == true) or false,
            cachedTiles = #tileLruOrder,
        }
    end,
}

_G.SmartNavigator = SmartNavigator
if ModAPI and type(ModAPI.registerModule) == "function" then
    pcall(ModAPI.registerModule, "smart_navigator.api", SmartNavigator)
end

logInfo("initialized v1.1.1 (cross-platform shortest-detour pathfinding" .. (nativeAccel and ", Rust native accel ON)" or " for all vehicles)"))
return SmartNavigator
