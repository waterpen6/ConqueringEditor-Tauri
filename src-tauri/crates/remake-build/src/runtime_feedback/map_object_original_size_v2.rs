use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r######"        if (!best.visible) {
            float bestOverlap = std::numeric_limits<float>::max();
            float bestOverflow = std::numeric_limits<float>::max();
            float fit = 0;
            for (const auto &region : areaRegions[area->id]) {
                const float inset = std::min({0.125f, region.w/4, region.h/4});
                const float candidate = region.w >= gridWidth && region.h >= gridHeight ? 1
                    : std::min({1.0f, (region.w-2*inset)/gridWidth, (region.h-2*inset)/gridHeight});
                fit = std::max(fit, candidate);
            }
            for (const auto &region : areaRegions[area->id]) {
                if (!(fit > 0) || region.w < gridWidth*fit || region.h < gridHeight*fit) continue;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
                const float insetX = std::min(halfWidth, region.w / 2);
                const float insetY = std::min(halfHeight, region.h / 2);
"######],
        after: r######"        if (!best.visible) {
            float bestOverlap = std::numeric_limits<float>::max();
            float bestOverflow = std::numeric_limits<float>::max();
            const float fit = 1.0f;
            for (const auto &region : areaRegions[area->id]) {
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
                const float insetX = std::min(halfWidth, region.w / 2);
                const float insetY = std::min(halfHeight, region.h / 2);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r######"            const auto b = FixedForbidden(part, obstacle); const auto p = NearestFixedPoint(r, s.x, s.y);
            for (float x : {b.x, b.x+b.w}) candidates.push_back(NearestFixedPoint(r, x, p.y));
            for (float y : {b.y, b.y+b.h}) candidates.push_back(NearestFixedPoint(r, p.x, y));
        }
        auto best = candidates.front();
        const float infinity = std::numeric_limits<float>::infinity();
"######],
        after: r######"            const auto b = FixedForbidden(part, obstacle); const auto p = NearestFixedPoint(r, s.x, s.y);
            for (float x : {b.x, b.x+b.w}) candidates.push_back(NearestFixedPoint(r, x, p.y));
            for (float y : {b.y, b.y+b.h}) candidates.push_back(NearestFixedPoint(r, p.x, y));
            // A crowded corner can require moving on both axes at once.
            for (float x : {b.x, b.x+b.w}) for (float y : {b.y, b.y+b.h}) candidates.push_back(NearestFixedPoint(r, x, y));
        }
        auto best = candidates.front();
        const float infinity = std::numeric_limits<float>::infinity();
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r######"        slots.front().preserveSize = true;
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
            slots.push_back({resource, resource, constructionX, constructionY});
        const auto &data = scene->areaData[id];
        const Rect boundary{static_cast<float>(data.AreaPos[0]), static_cast<float>(data.AreaPos[1]),
            static_cast<float>(data.AreaSize[0]), static_cast<float>(data.AreaSize[1])};
"######],
        after: r######"        slots.front().preserveSize = true;
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
            slots.push_back({resource, resource, constructionX, constructionY});
        for (auto &slot : slots) slot.preserveSize = true;
        const auto &data = scene->areaData[id];
        const Rect boundary{static_cast<float>(data.AreaPos[0]), static_cast<float>(data.AreaPos[1]),
            static_cast<float>(data.AreaSize[0]), static_cast<float>(data.AreaSize[1])};
"######,
    },
];
