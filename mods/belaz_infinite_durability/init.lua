local ModAPI = ...
if not ModAPI then
    ModAPI = _G.ModAPI
end

local function ensureRemoveTag(entry, tag)
    if type(entry.removeTags) ~= "table" then
        entry.removeTags = { tag }
        return
    end
    for _, existing in ipairs(entry.removeTags) do
        if existing == tag then
            return
        end
    end
    entry.removeTags[#entry.removeTags + 1] = tag
end

ModAPI.onModule("lib.items.obj_list.transport", function(list)
    if type(list) ~= "table" then
        return list
    end

    local patched = false
    for _, entry in ipairs(list) do
        if type(entry) == "table" and entry.id == "belaz" then
            entry.template = "vehicle"
            entry.durabilityMax = nil
            ensureRemoveTag(entry, "repairable_transport")

            if type(entry.events) == "table" then
                entry.events.repair = false
                entry.events.broke = nil
                if type(entry.events.oneKmTransport) == "table" then
                    entry.events.oneKmTransport.depreciation = nil
                    if next(entry.events.oneKmTransport) == nil then
                        entry.events.oneKmTransport = nil
                    end
                end
            end

            patched = true
            break
        end
    end

    if patched then
        ModAPI.log("belaz_infinite_durability: patched belaz to unbreakable vehicle template")
    else
        ModAPI.log("belaz_infinite_durability: WARNING belaz entry not found in lib.items.obj_list.transport")
    end

    return list
end)
