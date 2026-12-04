local ModAPI = ...
local sizes = { "1x1", "2x3", "3x2", "3x3" }
local terrainVariants = { 6, 4, 4, 6 }
local floorVariants = { 6, 2, 3, 3 }
local families = {
    forest = terrainVariants,
    swamp = terrainVariants,
    dune = terrainVariants,
    wasteland = terrainVariants,
    planks = floorVariants,
    tile = floorVariants,
}

local assets = {}
for family, counts in pairs(families) do
    for index, count in ipairs(counts) do
        for variant = 1, count do
            local name = string.format("%s_%s_%d.png", family, sizes[index], variant)
            assets["image/battle/terrain/decor/" .. name] = "assets/" .. name
        end
    end
end
ModAPI.registerAssets("battle_decor", assets)
