# Smart Navigator (`smart_navigator`)

Cross-platform navigation QoL mod for **Day R Survival `1.920.1.2+`** on **Windows PC** and **Android (`Day R Offline`)**.

## Features

- **Automatic Shortest-Detour Pathfinding**: Whenever straight-line travel is blocked by terrain, computes the shortest passable route across the nearest bridge, causeway, or shoreline using Day R's `512x512` macro-tile biome grids and dynamic city/coast overrides.
- **Supports Every Vehicle Type & Season**:
  - **Land vehicles & walking** (cars, motorcycles, bicycles, trucks, BelAZ): detours around open water in non-winter and drives straight across frozen lakes/rivers in winter.
  - **Watercraft** (raft, motor raft, motorboat, ferry): routes along rivers, coastlines, and swamps around land bends and solid road dams.
  - **Amphibious & flying vehicles** (MAV-46, BAV-485, Mi-8, Polar ATV): goes straight with zero overhead whenever all biomes along the line are passable.
- **Unreachable Islands & Water Clicks**: Clicking an island with no bridge or clicking slightly inside water routes cleanly to the closest reachable shoreline point facing your target.
- **Live Route Polyline & Both Tap Modes**: Works in both **Single-Tap** and **Double-Tap** modes on PC and Android, drawing the active route on the world map via `map_route_manager` and advancing corners without pausing.
- **100% Save-Safe**: Adds zero custom item IDs and can be enabled or disabled at any time on existing saves.
