local ModAPI = ...
local assets = {}
for i = 1, 8 do
    local name = "water" .. i .. ".png"
    assets["image/battle/terrain/decor/" .. name] = "assets/" .. name
end
ModAPI.registerAssets("battle_water", assets)
