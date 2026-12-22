use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    for (int i = 0; i < static_cast<int>(slots.size()); ++i) indices.push_back(i);
    std::vector<std::vector<int>> orders;
    if (slots.size() == 3) orders = {{0,1,2},{0,2,1},{1,0,2},{1,2,0},{2,0,1},{2,1,0}};
    else {
        orders.push_back(indices); std::reverse(indices.begin(), indices.end()); orders.push_back(indices);
"####],
        after: r####"    for (int i = 0; i < static_cast<int>(slots.size()); ++i) indices.push_back(i);
    std::vector<std::vector<int>> orders;
    if (slots.size() == 4) orders = {{0,1,2,3},{0,3,1,2},{1,2,0,3},{1,3,0,2},{2,0,3,1},{2,3,1,0},{3,0,2,1},{3,1,2,0}};
    else if (slots.size() == 3) orders = {{0,1,2},{0,2,1},{1,0,2},{1,2,0},{2,0,1},{2,1,0}};
    else {
        orders.push_back(indices); std::reverse(indices.begin(), indices.end()); orders.push_back(indices);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    for (const auto &order : orders) for (bool vertical : {false, true}) for (bool split : {false, true}) {
        std::vector<Placement> positions(slots.size());
        float cursor = 0, rowHeight = 0;
        for (std::size_t index = 0; index < order.size(); ++index) {
            const int i = order[index]; const auto &b = slots[i].collision;
            const bool nextRow = split && index == 2;
            const float u = nextRow ? 0 : cursor, v = nextRow ? rowHeight+ARMY_GAP : 0;
            auto &p = positions[i];
            p.x = (vertical ? v : u)-b.x; p.y = (vertical ? u : v)-b.y; p.scale = 1; p.visible = true;
"####],
        after: r####"    for (const auto &order : orders) for (bool vertical : {false, true}) for (bool split : {false, true}) {
        std::vector<Placement> positions(slots.size());
        float cursor = 0, rowHeight = 0, rowOffset = 0;
        for (std::size_t index = 0; index < order.size(); ++index) {
            const int i = order[index]; const auto &b = slots[i].collision;
            const bool nextRow = split && index == 2;
            if (nextRow) { rowOffset = rowHeight+ARMY_GAP; cursor = 0; }
            const float u = cursor, v = rowOffset;
            auto &p = positions[i];
            p.x = (vertical ? v : u)-b.x; p.y = (vertical ? u : v)-b.y; p.scale = 1; p.visible = true;
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        return positions;
    }
    const std::size_t count = std::min<std::size_t>(3, slots.size()), first = std::min<std::size_t>(2, count);
    const std::vector<FixedObjectSlot> primary(slots.begin(), slots.begin()+count);
    auto positions = PackFixedObjectGroup(regions, {slots.begin(), slots.begin()+first}, boundary);
    std::vector<Rect> blocked;
    for (std::size_t i = 0; i < first; ++i) blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
    if (count > first) {
        const auto &s = slots[first];
        positions.push_back(PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight));
    }
    positions = PackInteriorCluster(regions, primary, std::move(positions));
"####],
        after: r####"        return positions;
    }
    const std::size_t count = std::min<std::size_t>(4, slots.size()), first = std::min<std::size_t>(2, count);
    const std::vector<FixedObjectSlot> primary(slots.begin(), slots.begin()+count);
    auto positions = PackFixedObjectGroup(regions, {slots.begin(), slots.begin()+first}, boundary);
    std::vector<Rect> blocked;
    for (std::size_t i = 0; i < first; ++i) blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
    for (std::size_t i = first; i < count; ++i) {
        const auto &s = slots[i];
        positions.push_back(PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight));
        blocked.push_back(FixedObjectBounds(s.collision, positions.back()));
    }
    positions = PackInteriorCluster(regions, primary, std::move(positions));
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    std::sort(resourceIds.begin(), resourceIds.end());
    const Sprite flag{FLAG_WIDTH, FLAG_HEIGHT, FLAG_WIDTH/2, FLAG_HEIGHT};
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
"####],
        after: r####"    std::sort(resourceIds.begin(), resourceIds.end());
    const Sprite flag{FLAG_WIDTH, FLAG_HEIGHT, FLAG_WIDTH/2, FLAG_HEIGHT};
    const Rect flagBounds = SpriteBounds(0, 0, flag, flagScale, flagScale);
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        std::vector<FixedObjectSlot> slots{
            {base, body, armyX, armyY, 0.5f}, {construction, construction, constructionX, constructionY},
            {installation, installation, installationX, installationY}};
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
            slots.push_back({resource, resource, constructionX, constructionY});
"####],
        after: r####"        std::vector<FixedObjectSlot> slots{
            {base, body, armyX, armyY, 0.5f}, {construction, construction, constructionX, constructionY},
            {installation, installation, installationX, installationY},
            {flagBounds, flagBounds, constructionX, constructionY}};
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
            slots.push_back({resource, resource, constructionX, constructionY});
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        armyPlacements[id].placement = positions[0]; armyPlacements[id].valid = true;
        constructionAnchors[id] = positions[1]; installationAnchors[id] = positions[2];
        for (std::size_t i = 0; i < resourceIds.size(); ++i) resourceAnchors[id].emplace(resourceIds[i], positions[i+3]);
        obstacles.clear();
        for (std::size_t i = 0; i < slots.size(); ++i) obstacles.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
        std::sort(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            if (a.x != b.x) return a.x < b.x;
            if (a.y != b.y) return a.y < b.y;
            if (a.w != b.w) return a.w < b.w;
            return a.h < b.h;
        });
        placements[id] = PlaceFlag(regions, flag, area->info.constructionPos[0], area->info.constructionPos[1], flagScale);
    }
    obstacles.clear();
"####],
        after: r####"        armyPlacements[id].placement = positions[0]; armyPlacements[id].valid = true;
        constructionAnchors[id] = positions[1]; installationAnchors[id] = positions[2];
        for (std::size_t i = 0; i < resourceIds.size(); ++i) resourceAnchors[id].emplace(resourceIds[i], positions[i+4]);
        placements[id] = positions[3];
        placements[id].scale = flagScale;
    }
    obstacles.clear();
"####,
    },
];
