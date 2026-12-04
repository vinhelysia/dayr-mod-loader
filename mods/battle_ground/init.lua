local ModAPI = ...
local materials = {
    "bg_paper", "bg_paper_256", "battle_grass", "battle_city",
    "battle_emba", "battle_glitch", "battle_snow",
}

local paths, assets = {}, {}
for _, id in ipairs(materials) do
    local path = "image/battle/ground/" .. id .. ".jpg"
    paths[id] = path
    assets[path] = "assets/" .. id .. ".jpg"
end
ModAPI.registerAssets("battle_ground", assets)

ModAPI.onModule("lib.battle.graphic.graphic_map", function()
    local renderer = main.battle.graphic.map
    local newMapGroup = renderer.newMapGroup

    function renderer:newMapGroup(args)
        local view = newMapGroup(self, args)
        if not view or not view.bg or not view.groupBg or args.obj.objId == "depot_skirmish" then
            return view
        end
        local id = (args.decorObj and args.decorObj.bgGrass) or args.obj.bgGrass
        if not id then
            id = main.graphic:getConfigValue("isLowTexture") and "bg_paper_256" or "bg_paper"
        end
        if not paths[id] then return view end

        local ground = display.newImageRect(view.groupBg, paths[id], view.bg.width, view.bg.height)
        if ground then
            ground.x, ground.y = view.bg.x, view.bg.y
            -- The native paper is child 1. The grid and move highlights render above it.
            view.groupBg:insert(2, ground)
            if view.grass then view.grass.isVisible = false end
        end
        return view
    end
end)
