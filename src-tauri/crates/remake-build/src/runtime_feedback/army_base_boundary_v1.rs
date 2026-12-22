use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"
struct FixedObjectSlot {
    Rect contained, collision; float x, y, overflowWeight;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity())
        : contained(a), collision(b), x(px), y(py), overflowWeight(weight) {}
};

std::vector<Placement> ReduceFixedGroupOverflow(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions, const Rect &boundary) {
    std::vector<Rect> bounds;
    for (std::size_t i = 0; i < slots.size(); ++i) bounds.push_back(FixedObjectBounds(slots[i].contained, positions[i]));
    std::vector<float> edges;
    for (const auto &r : regions) { edges.push_back(r.x); edges.push_back(r.x+r.w); }
    std::sort(edges.begin(), edges.end());
"####],
        after: r####"
struct FixedObjectSlot {
    Rect contained, collision; float x, y, overflowWeight;
    bool keepInside;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity(), bool inside = false)
        : contained(a), collision(b), x(px), y(py), overflowWeight(weight), keepInside(inside) {}
};

std::vector<Rect> ContainedAnchorRegions(const std::vector<Rect> &regions, const Rect &footprint) {
    std::vector<Rect> anchors;
    for (const auto &r : regions) {
        const float left = std::max(r.x, r.x-footprint.x), top = std::max(r.y, r.y-footprint.y);
        const float right = std::min(r.x+r.w, r.x+r.w-footprint.x-footprint.w);
        const float bottom = std::min(r.y+r.h, r.y+r.h-footprint.y-footprint.h);
        if (left <= right && top <= bottom) anchors.push_back({left, top, right-left, bottom-top});
    }
    return anchors;
}

Placement PlaceFixedSlot(const std::vector<Rect> &regions, const FixedObjectSlot &slot,
        float x, float y, const std::vector<Rect> &blocked) {
    if (slot.keepInside) {
        const auto anchors = ContainedAnchorRegions(regions, slot.contained);
        if (!anchors.empty()) return PlaceFixedObject(anchors, {}, slot.collision, x, y, blocked);
    }
    return PlaceFixedObject(regions, slot.contained, slot.collision, x, y, blocked, slot.overflowWeight);
}

std::vector<Placement> ReduceFixedGroupOverflow(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions, const Rect &boundary) {
    std::vector<Rect> bounds;
    for (std::size_t i = 0; i < slots.size(); ++i) bounds.push_back(FixedObjectBounds(slots[i].contained, positions[i]));
    std::vector<std::vector<Rect>> protectedAnchors;
    for (const auto &slot : slots)
        protectedAnchors.push_back(slot.keepInside ? ContainedAnchorRegions(regions, slot.contained) : std::vector<Rect>{});
    std::vector<float> edges;
    for (const auto &r : regions) { edges.push_back(r.x); edges.push_back(r.x+r.w); }
    std::sort(edges.begin(), edges.end());
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"            candidates.erase(std::unique(candidates.begin(), candidates.end()), candidates.end());
            for (float value : candidates) {
                const float x = vertical ? dx : value, y = vertical ? value : dy;
                bool buildingsInside = true;
                for (std::size_t i = 1; i < bounds.size(); ++i) {
                    const auto &b = bounds[i];
"####],
        after: r####"            candidates.erase(std::unique(candidates.begin(), candidates.end()), candidates.end());
            for (float value : candidates) {
                const float x = vertical ? dx : value, y = vertical ? value : dy;
                bool protectedInside = true;
                for (std::size_t i = 0; i < protectedAnchors.size(); ++i) {
                    const auto &anchors = protectedAnchors[i]; const auto &p = positions[i];
                    if (!anchors.empty() && !std::any_of(anchors.begin(), anchors.end(), [&](const Rect &r) {
                        return p.x+x >= r.x && p.x+x <= r.x+r.w && p.y+y >= r.y && p.y+y <= r.y+r.h;
                    })) { protectedInside = false; break; }
                }
                if (!protectedInside) continue;
                bool buildingsInside = true;
                for (std::size_t i = 1; i < bounds.size(); ++i) {
                    const auto &b = bounds[i];
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        auto positions = authored; std::vector<Rect> blocked;
        for (int i : order) {
            const auto &s = slots[i];
positions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);
            blocked.push_back(FixedObjectBounds(s.collision, positions[i]));
        }
        return FitFixedObjectsTogether(regions, slots, std::move(positions), boundary);
"####],
        after: r####"        auto positions = authored; std::vector<Rect> blocked;
        for (int i : order) {
            const auto &s = slots[i];
            positions[i] = PlaceFixedSlot(regions, s, s.x, s.y, blocked);
            blocked.push_back(FixedObjectBounds(s.collision, positions[i]));
        }
        return FitFixedObjectsTogether(regions, slots, std::move(positions), boundary);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"            const auto &s = slots[i]; std::vector<Rect> blocked;
            for (int j : indices) if (i != j) blocked.push_back(FixedObjectBounds(slots[j].collision, best[j]));
            auto candidate = best;
candidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);
            const auto value = score(candidate);
            if (value < bestScore) { best = std::move(candidate); bestScore = value; changed = true; }
        }
"####],
        after: r####"            const auto &s = slots[i]; std::vector<Rect> blocked;
            for (int j : indices) if (i != j) blocked.push_back(FixedObjectBounds(slots[j].collision, best[j]));
            auto candidate = best;
            candidate[i] = PlaceFixedSlot(regions, s, s.x, s.y, blocked);
            const auto value = score(candidate);
            if (value < bestScore) { best = std::move(candidate); bestScore = value; changed = true; }
        }
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    for (std::size_t i = 0; i < first; ++i) blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
    for (std::size_t i = first; i < count; ++i) {
        const auto &s = slots[i];
        positions.push_back(PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight));
        blocked.push_back(FixedObjectBounds(s.collision, positions.back()));
    }
    positions = PackInteriorCluster(regions, primary, std::move(positions));
"####],
        after: r####"    for (std::size_t i = 0; i < first; ++i) blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
    for (std::size_t i = first; i < count; ++i) {
        const auto &s = slots[i];
        positions.push_back(PlaceFixedSlot(regions, s, s.x, s.y, blocked));
        blocked.push_back(FixedObjectBounds(s.collision, positions.back()));
    }
    positions = PackInteriorCluster(regions, primary, std::move(positions));
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    }
    for (std::size_t i = count; i < slots.size(); ++i) {
        const auto &s = slots[i];
        const auto position = PlaceFixedObject(regions, s.contained, s.collision,
            centerX-s.collision.x-s.collision.w/2, centerY-s.collision.y-s.collision.h/2, blocked, s.overflowWeight);
        positions.push_back(position); blocked.push_back(FixedObjectBounds(s.collision, position));
    }
    return positions;
"####],
        after: r####"    }
    for (std::size_t i = count; i < slots.size(); ++i) {
        const auto &s = slots[i];
        const auto position = PlaceFixedSlot(regions, s,
            centerX-s.collision.x-s.collision.w/2, centerY-s.collision.y-s.collision.h/2, blocked);
        positions.push_back(position); blocked.push_back(FixedObjectBounds(s.collision, position));
    }
    return positions;
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        const float constructionX = area->info.constructionPos[0], constructionY = area->info.constructionPos[1];
        const float installationX = area->info.installationPos[0], installationY = area->info.installationPos[1];
        std::vector<FixedObjectSlot> slots{
            {base, body, armyX, armyY, 0.5f}, {construction, construction, constructionX, constructionY},
            {installation, installation, installationX, installationY},
            {flagBounds, flagBounds, constructionX, constructionY}};
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
"####],
        after: r####"        const float constructionX = area->info.constructionPos[0], constructionY = area->info.constructionPos[1];
        const float installationX = area->info.installationPos[0], installationY = area->info.installationPos[1];
        std::vector<FixedObjectSlot> slots{
            {base, body, armyX, armyY, std::numeric_limits<float>::infinity(), true},
            {construction, construction, constructionX, constructionY},
            {installation, installation, installationX, installationY},
            {flagBounds, flagBounds, constructionX, constructionY}};
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
"####,
    },
];
