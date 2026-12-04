local ModAPI = ...

local profiles = {
    rock = { name = "rock", width = 1.02, height = 0.30, y = 0.31 },
    roots = { name = "roots", width = 0.60, height = 0.19, y = 0.39, opacity = 0.66 },
    bush = { name = "roots", width = 0.90, height = 0.25, y = 0.33 },
    stump = { name = "roots", width = 0.91, height = 0.26, y = 0.37 },
    wood = { name = "wood", width = 0.98, height = 0.31, y = 0.20 },
    broad = { name = "scuff", width = 0.96, height = 0.26, y = 0.34 },
    barrel = { name = "scuff", width = 0.61, height = 0.21, y = 0.41 },
}
local props = {
    [4] = profiles.rock, [2] = profiles.roots, [41] = profiles.roots,
    [3] = profiles.bush, [20] = profiles.stump,
    [42] = profiles.wood, [43] = profiles.wood,
    ny_tree1 = profiles.roots, ny_tree2 = profiles.roots,
    ny_tree_f1 = profiles.wood, ny_tree_f2 = profiles.wood,
    [13] = profiles.broad, [14] = profiles.broad, [15] = profiles.broad,
    [16] = profiles.broad, [18] = profiles.barrel, [101] = profiles.broad,
    [19] = profiles.stump, hl1 = profiles.roots,
    hl9 = profiles.rock, hlb26 = profiles.rock,
    hw25_tomb1 = profiles.rock, hw25_tomb3 = profiles.rock, hw25_tomb5 = profiles.rock,
    em18 = profiles.roots, em19 = profiles.wood,
    ny_b3_1 = profiles.broad, ny_boxes = profiles.broad, ny_sandbags = profiles.broad,
    ny_barrel = profiles.barrel, nyb5 = profiles.barrel,
    ch_barrel = profiles.barrel, gunpowder_barrel = profiles.barrel, jack_barrel = profiles.barrel,
}
local surfaces = {
    battle_grass = "grass", battle_city = "city", battle_emba = "industrial",
    battle_glitch = "glitch", battle_snow = "snow",
}
local paths = {}
local assets = {}
for _, surface in ipairs({ "earth", "grass", "marsh", "sand", "city", "industrial", "glitch", "snow" }) do
    paths[surface] = {}
    for _, shape in ipairs({ "rock", "roots", "wood", "scuff" }) do
        local name = surface .. "_" .. shape .. ".png"
        local path = "image/battle/prop_blend/" .. name
        paths[surface][shape] = path
        assets[path] = "assets/" .. name
    end
end
ModAPI.registerAssets("battle_prop_blend", assets)

local function getSurface(args)
    if args.obj.objId == "depot_skirmish" then return nil end
    local decor = args.decorObj
    local ground = (decor and decor.bgGrass) or args.obj.bgGrass
    if ground then return surfaces[ground] end
    local layout = tostring((decor and decor.objId) or args.obj.mapDecorId or args.obj.objId)
    if layout:match("^swamp") or layout:match("^sw_") then return "marsh" end
    if layout:match("^dune") then return "sand" end
    if layout:match("^forest") then return "grass" end
    return "earth"
end

ModAPI.onModule("lib.battle.graphic.graphic_cell", function()
    local renderer = main.battle.graphic.cell
    local newObj = renderer.newObj
    function renderer:newObj(args)
        local cell = newObj(self, args)
        if cell and args.obj then cell.propBlendProfile = props[args.obj.objId] end
        return cell
    end
end)

ModAPI.onModule("lib.battle.graphic.graphic_map", function()
    local renderer = main.battle.graphic.map
    local newMapGroup = renderer.newMapGroup
    function renderer:newMapGroup(args)
        local view = newMapGroup(self, args)
        local surface = getSurface(args)
        if not view or not surface then return view end
        local addCellObj = view.addCellObj
        function view:addCellObj(cell, x, y)
            local p = cell.propBlendProfile
            if p and not cell.propBlendBase and cell.img then
                -- Keep the patch inside the cell group so changing or destroying terrain removes it.
                local cx, cy = x or cell.cellX, y or cell.cellY
                local variant = (cx * 7 + cy * 3 + cx * cy) % 5
                local width = self.cellWidth
                local base = display.newImageRect(cell, paths[surface][p.name],
                    width * p.width * (0.95 + variant * 0.02), width * p.height)
                if base then
                    cell:insert(1, base)
                    base.x = (variant - 2) * width * 0.006
                    base.y = p.y * width
                    if variant % 2 == 1 then base.xScale = -1 end
                    base.alpha = (0.79 + variant * 0.035) * (p.opacity or 1)
                    cell.propBlendBase = base
                end
            end
            return addCellObj(self, cell, x, y)
        end
        return view
    end
end)
