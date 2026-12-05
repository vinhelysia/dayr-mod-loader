-- Vietnamese Translation (Tiếng Việt) for Day R Survival 1.920.1.2+ (ModLoader v4.0, Lua 5.1)
local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end
local unpack = table.unpack or unpack

local MOD_ID = "vietnamese_translation"
local MOD_VERSION = "2.0.1"
local VI_FONT_FILE = "freemono_bold.ttf"
local VI_FONT_NAME = "freemono_bold"
local CACHE_FILE = "dayr_vi_dict_v1.cache"

local BAD_FONTS = {
    ["russo_one"] = true,
    ["russo_one.ttf"] = true,
    ["otomanopee"] = true,
    ["otomanopee.ttf"] = true,
}

local function remapFont(fontVal)
    if type(fontVal) == "string" then
        local low = string.lower(fontVal)
        if BAD_FONTS[low] then
            return VI_FONT_FILE
        end
    end
    return fontVal
end

local function installFontRedirect()
    if _G.__vi_translation_font_hooked then
        return
    end
    _G.__vi_translation_font_hooked = true

    if type(native) == "table" and type(native.newFont) == "function" then
        local origNewFont = native.newFont
        native.newFont = function(fontName, fontSize)
            return origNewFont(remapFont(fontName), fontSize)
        end
    end

    if type(display) == "table" and type(display.newText) == "function" then
        local origNewText = display.newText
        display.newText = function(...)
            local n = select("#", ...)
            local args = { ... }
            if n >= 1 and type(args[1]) == "table" then
                local opts = args[1]
                if opts.font ~= nil and remapFont(opts.font) ~= opts.font then
                    local copy = {}
                    for k, v in pairs(opts) do
                        copy[k] = v
                    end
                    copy.font = remapFont(opts.font)
                    args[1] = copy
                end
            else
                for i = 1, n do
                    if type(args[i]) == "string" and BAD_FONTS[string.lower(args[i])] then
                        args[i] = VI_FONT_FILE
                    end
                end
            end
            return origNewText(unpack(args, 1, n))
        end
    end
end

installFontRedirect()

-- Resolve directory of this init.lua for headless simulation fallback.
local scriptDir = ""
if debug and type(debug.getinfo) == "function" then
    local info = debug.getinfo(1, "S")
    if info and type(info.source) == "string" and string.sub(info.source, 1, 1) == "@" then
        local p = string.sub(info.source, 2)
        scriptDir = string.match(p, "^(.*[/\\])[^/\\]+$") or ""
    end
end

local function readFileRelative(relPath)
    local dirs = {}
    if type(system) == "table" then
        if system.DocumentsDirectory ~= nil then dirs[#dirs + 1] = system.DocumentsDirectory end
        if system.ResourceDirectory ~= nil then dirs[#dirs + 1] = system.ResourceDirectory end
    end
    if type(system) == "table" and type(system.pathForFile) == "function" then
        for _, dir in ipairs(dirs) do
            local full = system.pathForFile(relPath, dir)
            if type(full) == "string" and full ~= "" then
                local fh = io.open(full, "rb")
                if fh then
                    local raw = fh:read("*a")
                    fh:close()
                    return raw
                end
            end
        end
    end
    if scriptDir ~= "" then
        local subRel = string.gsub(relPath, "^mods/" .. MOD_ID .. "/", "")
        local fh = io.open(scriptDir .. subRel, "rb")
        if fh then
            local raw = fh:read("*a")
            fh:close()
            return raw
        end
    end
    return nil
end

local okJson, jsonMod = pcall(require, "json")
local function decodeJsonSafe(raw)
    if type(raw) ~= "string" or raw == "" then
        return nil
    end
    if string.sub(raw, 1, 3) == "\239\187\191" then
        raw = string.sub(raw, 4)
    end
    if okJson and type(jsonMod) == "table" and type(jsonMod.decode) == "function" then
        local okD, dec = pcall(jsonMod.decode, raw)
        if okD and type(dec) == "table" then
            return dec
        end
    end
    -- Fast pure-Lua fallback for flat JSON arrays/objects during bare Lua 5.1 simulation.
    local pos = 1
    local len = #raw
    local function skipWs()
        local _, wsEnd = string.find(raw, "^%s+", pos)
        if wsEnd then
            pos = wsEnd + 1
        end
    end
    local function utf8Encode(cp)
        if cp < 0x80 then
            return string.char(cp)
        elseif cp < 0x800 then
            return string.char(0xC0 + math.floor(cp / 64), 0x80 + (cp % 64))
        else
            return string.char(0xE0 + math.floor(cp / 4096), 0x80 + (math.floor(cp / 64) % 64), 0x80 + (cp % 64))
        end
    end
    local function parseString()
        pos = pos + 1
        local startSeg = pos
        local out = nil
        while pos <= len do
            local hit = string.find(raw, '["\\]', pos)
            if not hit then
                if out then
                    out[#out + 1] = string.sub(raw, startSeg, len)
                    pos = len + 1
                    return table.concat(out)
                end
                pos = len + 1
                return string.sub(raw, startSeg, len)
            end
            local ch = string.sub(raw, hit, hit)
            if ch == '"' then
                local tail = string.sub(raw, startSeg, hit - 1)
                pos = hit + 1
                if not out then
                    return tail
                end
                if tail ~= "" then
                    out[#out + 1] = tail
                end
                return table.concat(out)
            else
                out = out or {}
                if hit > startSeg then
                    out[#out + 1] = string.sub(raw, startSeg, hit - 1)
                end
                local esc = string.sub(raw, hit + 1, hit + 1)
                if esc == "n" then out[#out + 1] = "\n"; pos = hit + 2
                elseif esc == "r" then out[#out + 1] = "\r"; pos = hit + 2
                elseif esc == "t" then out[#out + 1] = "\t"; pos = hit + 2
                elseif esc == "u" then
                    local hex = string.sub(raw, hit + 2, hit + 5)
                    local cp = tonumber(hex, 16)
                    if cp then
                        out[#out + 1] = utf8Encode(cp)
                        pos = hit + 6
                    else
                        out[#out + 1] = "u"
                        pos = hit + 2
                    end
                else
                    out[#out + 1] = esc
                    pos = hit + 2
                end
                startSeg = pos
            end
        end
        return out and table.concat(out) or ""
    end
    skipWs()
    local first = string.sub(raw, pos, pos)
    if first == "[" then
        local arr = {}
        pos = pos + 1
        while pos <= len do
            skipWs()
            if string.sub(raw, pos, pos) == "]" then pos = pos + 1; break end
            if string.sub(raw, pos, pos) == '"' then
                arr[#arr + 1] = parseString()
            end
            skipWs()
            if string.sub(raw, pos, pos) == "," then pos = pos + 1 end
        end
        return arr
    elseif first == "{" then
        local obj = {}
        pos = pos + 1
        while pos <= len do
            skipWs()
            if string.sub(raw, pos, pos) == "}" then pos = pos + 1; break end
            if string.sub(raw, pos, pos) == '"' then
                local k = parseString()
                skipWs()
                if string.sub(raw, pos, pos) == ":" then pos = pos + 1 end
                skipWs()
                if string.sub(raw, pos, pos) == '"' then
                    obj[k] = parseString()
                end
            end
            skipWs()
            if string.sub(raw, pos, pos) == "," then pos = pos + 1 end
        end
        return obj
    end
    return nil
end

local VI_MAP = {}
local VI_COUNT = 0

local function resolveDictCachePath()
    if type(system) ~= "table" or type(system.pathForFile) ~= "function" then
        return nil
    end
    for _, base in ipairs({ system.CachesDirectory, system.DocumentsDirectory }) do
        if base ~= nil then
            local p = system.pathForFile(CACHE_FILE, base)
            if type(p) == "string" and p ~= "" then
                return p
            end
        end
    end
    return nil
end

local function computeManifestStamp(manifest, lfs)
    if type(system) ~= "table" or type(system.pathForFile) ~= "function" then
        return nil
    end
    local parts = {}
    for i = 1, #manifest do
        local fname = manifest[i]
        if type(fname) == "string" and fname ~= "" then
            local rel = "mods/vietnamese_translation/translations/" .. fname
            local sz = 0
            local abs = system.pathForFile(rel, system.DocumentsDirectory) or system.pathForFile(rel, system.ResourceDirectory)
            if abs and lfs then
                local attr = lfs.attributes(abs)
                if attr and attr.size then
                    sz = attr.size
                end
            end
            parts[#parts + 1] = fname .. "=" .. tostring(sz)
        end
    end
    return "VIDICT1:" .. MOD_VERSION .. ":" .. table.concat(parts, ",")
end

local function tryLoadDictCache(expectedStamp)
    local cachePath = resolveDictCachePath()
    if not cachePath or not expectedStamp then
        return false
    end
    local f = io.open(cachePath, "rb")
    if not f then
        return false
    end
    local blob = f:read("*a")
    f:close()
    if type(blob) ~= "string" or #blob < 16 then
        return false
    end
    local nl = string.find(blob, "\n", 1, true)
    if not nl or string.sub(blob, 1, nl - 1) ~= expectedStamp then
        return false
    end
    local pos = nl + 1
    local len = #blob
    local sfind = string.find
    local ssub = string.sub
    local cnt = 0
    while pos <= len do
        local kEnd = sfind(blob, "\0", pos, true)
        if not kEnd then
            break
        end
        local vEnd = sfind(blob, "\0", kEnd + 1, true)
        if not vEnd then
            break
        end
        local k = ssub(blob, pos, kEnd - 1)
        local v = ssub(blob, kEnd + 1, vEnd - 1)
        if k ~= "" and v ~= "" then
            if VI_MAP[k] == nil then
                cnt = cnt + 1
            end
            VI_MAP[k] = v
        end
        pos = vEnd + 1
    end
    if cnt > 0 then
        VI_COUNT = cnt
        return true
    end
    return false
end

local function writeDictCache(stamp)
    local cachePath = resolveDictCachePath()
    if not cachePath or not stamp then
        return
    end
    local chunks = { stamp, "\n" }
    for k, v in pairs(VI_MAP) do
        chunks[#chunks + 1] = k
        chunks[#chunks + 1] = "\0"
        chunks[#chunks + 1] = v
        chunks[#chunks + 1] = "\0"
    end
    local wf = io.open(cachePath, "wb")
    if wf then
        wf:write(table.concat(chunks))
        wf:flush()
        wf:close()
    end
end

local function loadTranslationPacks()
    local manifestRaw = readFileRelative("mods/vietnamese_translation/translations/manifest.json")
    local manifest = decodeJsonSafe(manifestRaw)
    if type(manifest) ~= "table" then
        ModAPI.log(MOD_ID .. ": failed to load translations/manifest.json")
        return
    end
    local okLfs, lfs = pcall(require, "lfs")
    if not okLfs then
        lfs = nil
    end
    local stamp = computeManifestStamp(manifest, lfs)
    if lfs and stamp and tryLoadDictCache(stamp) then
        ModAPI.log(string.format("%s: loaded %d translation key(s) [dict-cache]", MOD_ID, VI_COUNT))
        return
    end
    local loadedPacks = 0
    local stampParts = {}
    for _, fname in ipairs(manifest) do
        if type(fname) == "string" and fname ~= "" then
            local raw = readFileRelative("mods/vietnamese_translation/translations/" .. fname)
            stampParts[#stampParts + 1] = fname .. "=" .. tostring(type(raw) == "string" and #raw or 0)
            local tbl = decodeJsonSafe(raw)
            if type(tbl) == "table" then
                loadedPacks = loadedPacks + 1
                for k, v in pairs(tbl) do
                    if type(k) == "string" and type(v) == "string" and v ~= "" then
                        if VI_MAP[k] == nil then
                            VI_COUNT = VI_COUNT + 1
                        end
                        VI_MAP[k] = v
                    end
                end
            else
                ModAPI.log(MOD_ID .. ": failed to decode pack " .. tostring(fname))
            end
        end
    end
    if VI_COUNT > 0 then
        writeDictCache("VIDICT1:" .. MOD_VERSION .. ":" .. table.concat(stampParts, ","))
    end
    ModAPI.log(string.format("%s: loaded %d translation key(s) from %d pack(s)", MOD_ID, VI_COUNT, loadedPacks))
end

loadTranslationPacks()

ModAPI.onModule("lib.config.file_config", function(cfg)
    if type(cfg) == "table" and type(cfg.fontLocalTable) == "table" then
        cfg.fontLocalTable.all = { font = VI_FONT_NAME }
        cfg.fontLocalTable.en = { font = VI_FONT_NAME, isOnly = true }
        cfg.fontLocalTable.vi = { font = VI_FONT_NAME, isOnly = true }
    end
    return cfg
end)

local function applyToLocModule(tbl, modName)
    if type(tbl) ~= "table" then
        return tbl
    end
    local applied = 0
    if #tbl > 0 then
        for i = 1, #tbl do
            local row = tbl[i]
            if type(row) == "table" and type(row[1]) == "string" then
                local viVal = VI_MAP[row[1]]
                if viVal ~= nil then
                    row[2] = viVal
                    applied = applied + 1
                end
            end
        end
    else
        for k, viVal in pairs(VI_MAP) do
            if tbl[k] ~= nil then
                tbl[k] = viVal
                applied = applied + 1
            end
        end
    end
    ModAPI.log(string.format("%s: applied %d key(s) to %s", MOD_ID, applied, tostring(modName)))
    return tbl
end

ModAPI.onModule("lib.localization.en", applyToLocModule)
ModAPI.onModule("lib.localization.en_v2", applyToLocModule)

local sfind = string.find
local ssub = string.sub

local function patchStringsTree(root, key, val)
    if type(root) ~= "table" then
        return false
    end
    local direct = root[key]
    if direct ~= nil and type(direct) ~= "table" then
        root[key] = val
        return true
    end
    local dot = sfind(key, ".", 1, true)
    if not dot then
        return false
    end
    local cur = root
    local pos = 1
    while dot do
        local seg = ssub(key, pos, dot - 1)
        local nxt = cur[seg]
        if type(nxt) ~= "table" then
            return false
        end
        cur = nxt
        pos = dot + 1
        dot = sfind(key, ".", pos, true)
    end
    local leaf = ssub(key, pos)
    if cur[leaf] ~= nil and type(cur[leaf]) ~= "table" then
        cur[leaf] = val
        return true
    end
    return false
end

local lastPatchedStringsRef = nil
local lastPatchedRootCount = -1

local function countRootKeys(tbl)
    local n = 0
    for _ in pairs(tbl) do
        n = n + 1
    end
    return n
end

local function syncBootStrings(force)
    local patchedLoc = 0
    for _, locMod in ipairs({ "lib.localization.en", "lib.localization.en_v2" }) do
        local loadedTbl = package and type(package.loaded) == "table" and package.loaded[locMod]
        if type(loadedTbl) == "table" and not loadedTbl.__vi_trans_applied then
            applyToLocModule(loadedTbl, locMod .. " [late]")
            loadedTbl.__vi_trans_applied = true
            patchedLoc = patchedLoc + 1
        end
    end

    local patchedBoot = 0
    local gs = _G.strings
    if type(gs) == "table" then
        local rootCnt = countRootKeys(gs)
        if force or gs ~= lastPatchedStringsRef or rootCnt ~= lastPatchedRootCount then
            for k, v in pairs(VI_MAP) do
                if patchStringsTree(gs, k, v) then
                    patchedBoot = patchedBoot + 1
                end
            end
            lastPatchedStringsRef = gs
            lastPatchedRootCount = rootCnt
        end
    end
    return patchedBoot, patchedLoc
end

ModAPI.onGameBoot(function()
    installFontRedirect()
    -- Re-register after all mods' init scripts so late require("lib.localization.en*") runs our hook last.
    ModAPI.onModule("lib.localization.en", applyToLocModule)
    ModAPI.onModule("lib.localization.en_v2", applyToLocModule)

    local patchedBoot = syncBootStrings(true)
    if timer and type(timer.performWithDelay) == "function" then
        timer.performWithDelay(50, function()
            syncBootStrings(false)
        end)
        timer.performWithDelay(400, function()
            syncBootStrings(false)
        end)
    end
    ModAPI.log(string.format("%s: boot ready (%d runtime strings synced, total dict=%d)", MOD_ID, patchedBoot, VI_COUNT))
end)
