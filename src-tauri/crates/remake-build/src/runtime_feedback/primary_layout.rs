use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"std::vector<Placement> ReduceFixedGroupOverflow(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions) {"###],
        after: r###"std::vector<Placement> ReduceFixedGroupOverflow(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions, const Rect &boundary) {"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"    for (std::size_t i = 0; i < slots.size(); ++i) bounds.push_back(FixedObjectBounds(slots[i].contained, positions[i]));
    const auto score = [&](float dx, float dy) {"###],
        after: r###"    for (std::size_t i = 0; i < slots.size(); ++i) bounds.push_back(FixedObjectBounds(slots[i].contained, positions[i]));
    std::vector<float> edges;
    for (const auto &r : regions) { edges.push_back(r.x); edges.push_back(r.x+r.w); }
    std::sort(edges.begin(), edges.end());
    edges.erase(std::unique(edges.begin(), edges.end()), edges.end());
    std::vector<Rect> coverage;
    for (std::size_t x = 1; x < edges.size(); ++x) {
        const float left = edges[x-1], right = edges[x];
        std::vector<Rect> strips;
        for (const auto &r : regions) if (r.x <= left && r.x+r.w >= right) strips.push_back(r);
        std::sort(strips.begin(), strips.end(), [](const Rect &a, const Rect &b) { return a.y < b.y; });
        std::vector<Rect> merged;
        for (const auto &r : strips) {
            if (!merged.empty() && r.y <= merged.back().y+merged.back().h)
                merged.back().h = std::max(merged.back().y+merged.back().h, r.y+r.h)-merged.back().y;
            else merged.push_back({left, r.y, right-left, r.h});
        }
        coverage.insert(coverage.end(), merged.begin(), merged.end());
    }
    const auto score = [&](float dx, float dy) {"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"            for (const auto &r : regions) covered = std::max(covered,
                std::max(0.0f, std::min(b.x+dx+b.w, r.x+r.w)-std::max(b.x+dx, r.x))
                * std::max(0.0f, std::min(b.y+dy+b.h, r.y+r.h)-std::max(b.y+dy, r.y)));"###],
        after: r###"            for (const auto &r : coverage) covered +=
                std::max(0.0f, std::min(b.x+dx+b.w, r.x+r.w)-std::max(b.x+dx, r.x))
                * std::max(0.0f, std::min(b.y+dy+b.h, r.y+r.h)-std::max(b.y+dy, r.y));"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"            std::sort(candidates.begin(), candidates.end());"###],
        after: r###"            for (std::size_t i = 1; i < bounds.size(); ++i) {
                const auto &b = bounds[i];
                candidates.push_back(vertical ? boundary.y-b.y : boundary.x-b.x);
                candidates.push_back(vertical ? boundary.y+boundary.h-b.y-b.h : boundary.x+boundary.w-b.x-b.w);
            }
            std::sort(candidates.begin(), candidates.end());"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"                const float x = vertical ? dx : value, y = vertical ? value : dy;
                const bool inside = std::all_of(positions.begin(), positions.end(), [&](const Placement &p) {"###],
        after: r###"                const float x = vertical ? dx : value, y = vertical ? value : dy;
                bool buildingsInside = true;
                for (std::size_t i = 1; i < bounds.size(); ++i) {
                    const auto &b = bounds[i];
                    if (b.w <= boundary.w && b.h <= boundary.h && (b.x+x < boundary.x || b.y+y < boundary.y
                        || b.x+x+b.w > boundary.x+boundary.w || b.y+y+b.h > boundary.y+boundary.h)) buildingsInside = false;
                }
                if (!buildingsInside) continue;
                const bool inside = std::all_of(positions.begin(), positions.end(), [&](const Placement &p) {"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"std::vector<Placement> FitFixedObjectsTogether(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions) {"###],
        after: r###"std::vector<Placement> FitFixedObjectsTogether(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions, const Rect &boundary) {"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"        if (available.empty()) return ReduceFixedGroupOverflow(regions, slots, std::move(positions));"###],
        after: r###"        if (available.empty()) return ReduceFixedGroupOverflow(regions, slots, std::move(positions), boundary);"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"    if (!std::isfinite(bestDistance)) return ReduceFixedGroupOverflow(regions, slots, std::move(positions));"###],
        after: r###"    if (!std::isfinite(bestDistance)) return ReduceFixedGroupOverflow(regions, slots, std::move(positions), boundary);"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots) {"###],
        after: r###"std::vector<Placement> PackFixedObjectGroup(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots, const Rect &boundary) {"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"        return FitFixedObjectsTogether(regions, slots, std::move(positions));"###],
        after: r###"        return FitFixedObjectsTogether(regions, slots, std::move(positions), boundary);"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"    return FitFixedObjectsTogether(regions, slots, std::move(best));"###],
        after: r###"    return FitFixedObjectsTogether(regions, slots, std::move(best), boundary);"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"void PrepareFixedFlagPlacements(CScene *scene) {"###],
        after: r###"std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, const Rect &boundary) {
    const std::size_t count = std::min<std::size_t>(2, slots.size());
    const std::vector<FixedObjectSlot> primary(slots.begin(), slots.begin()+count);
    auto positions = PackFixedObjectGroup(regions, primary, boundary);
    std::vector<Rect> blocked;
    for (std::size_t i = 0; i < count; ++i) blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
    for (std::size_t i = count; i < slots.size(); ++i) {
        const auto &s = slots[i];
        const auto position = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);
        positions.push_back(position); blocked.push_back(FixedObjectBounds(s.collision, position));
    }
    return positions;
}

void PrepareFixedFlagPlacements(CScene *scene) {"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"        const auto positions = PackFixedMapObjects(regions, slots);"###],
        after: r###"        const auto &data = scene->areaData[id];
        const Rect boundary{static_cast<float>(data.AreaPos[0]), static_cast<float>(data.AreaPos[1]),
            static_cast<float>(data.AreaSize[0]), static_cast<float>(data.AreaSize[1])};
        const auto positions = PackFixedMapObjects(regions, slots, boundary);"###,
    },
];

