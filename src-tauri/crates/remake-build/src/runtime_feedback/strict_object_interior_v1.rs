use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"#include <new>
#include <vector>"####],
        after: r####"#include <new>
#include <stdexcept>
#include <vector>"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"bool layoutPrepared = false;"####],
        after: r####"bool layoutPrepared = false;
float armyScaleAdjustment = 1;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    queryIds.clear(); obstacles.clear(); frameAvailable = false;"####],
        after: r####"    queryIds.clear(); obstacles.clear(); frameAvailable = false; armyScaleAdjustment = 1;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"float GetMapArmyScaleAdjustment() { return 1; }

ScopedMapArmyPresentation::ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y)
    : previous(1) {}

ScopedMapArmyPresentation::~ScopedMapArmyPresentation() {}"####],
        after: r####"float GetMapArmyScaleAdjustment() { return armyScaleAdjustment; }

ScopedMapArmyPresentation::ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y)
    : previous(armyScaleAdjustment) {
    armyScaleAdjustment = 1;
    if (layoutPrepared && area && area->id >= 0 && area->id < static_cast<int>(armyPlacements.size())) {
        const auto &cache = armyPlacements[area->id];
        if (cache.valid && cache.placement.visible) armyScaleAdjustment = cache.placement.scale;
    }
}

ScopedMapArmyPresentation::~ScopedMapArmyPresentation() { armyScaleAdjustment = previous; }"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        if (p.visible) { x = p.x; y = p.y; }
        image->RenderEx(x, y, 0, scale, scale);"####],
        after: r####"        if (p.visible) { x = p.x; y = p.y; scale *= p.scale; }
        image->RenderEx(x, y, 0, scale, scale);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        x = found->second.x; y = found->second.y; scale = 1; return true;"####],
        after: r####"        x = found->second.x; y = found->second.y; scale = found->second.scale; return true;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    Placement placement; placement.x = x; placement.y = y; placement.scale = 1; placement.visible = true;"####],
        after: r####"    Placement placement; placement.x = x; placement.y = y; placement.scale = scale; placement.visible = true;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    Rect contained, collision; float x, y, overflowWeight; bool keepInside;
    std::vector<Rect> collisionParts;"####],
        after: r####"    Rect contained, collision; float x, y, overflowWeight; bool keepInside;
    bool preserveHud = false;
    std::vector<Rect> collisionParts;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"std::vector<Rect> FixedPlacementRegions(const std::vector<Rect> &regions, const Rect &footprint) {
    auto contained = ContainedAnchorRegions(regions, footprint);
    if (!contained.empty()) return contained;
    float best = std::numeric_limits<float>::infinity();
    std::vector<std::pair<Rect, float>> candidates;
    for (const auto &r : regions) {
        const float x0 = r.x-footprint.x, x1 = r.x+r.w-footprint.x-footprint.w;
        const float y0 = r.y-footprint.y, y1 = r.y+r.h-footprint.y-footprint.h;
        const auto left = NearestFixedPoint(r, std::min(x0, x1), std::min(y0, y1));
        const auto right = NearestFixedPoint(r, std::max(x0, x1), std::max(y0, y1));
        const Rect domain{left.x, left.y, right.x-left.x, right.y-left.y};
        const float outside = FixedOverflow({r}, footprint, FixedPoint((left.x+right.x)/2, (left.y+right.y)/2));
        best = std::min(best, outside); candidates.push_back({domain, outside});
    }
    std::vector<Rect> result;
    for (const auto &candidate : candidates) if (candidate.second <= best+0.001f) result.push_back(candidate.first);
    return result;
}"####],
        after: r####"std::vector<Rect> FitFixedSlot(const std::vector<Rect> &regions, FixedObjectSlot &slot, float &scale) {
    auto domains = ContainedAnchorRegions(regions, slot.contained);
    scale = 1;
    if (!domains.empty()) return domains;
    const auto b = slot.contained;
    const float width = std::max(0.0f, b.x+b.w)-std::min(0.0f, b.x);
    const float height = std::max(0.0f, b.y+b.h)-std::min(0.0f, b.y);
    scale = 0;
    for (const auto &r : regions) {
        const float inset = std::min({0.125f, r.w/4, r.h/4});
        scale = std::max(scale, std::min({1.0f, width > 0 ? (r.w-2*inset)/width : 1,
            height > 0 ? (r.h-2*inset)/height : 1}));
    }
    const auto scaled = [&](const Rect &r) -> Rect { return {r.x*scale, r.y*scale, r.w*scale, r.h*scale}; };
    std::vector<Rect> parts;
    for (const auto &r : slot.collisionParts.empty() ? std::vector<Rect>{slot.collision} : slot.collisionParts)
        parts.push_back(scaled(r));
    if (slot.preserveHud) parts.push_back({-30, slot.collision.y, 64, 12-slot.collision.y});
    Rect collision = scaled(slot.collision);
    for (const auto &r : parts) collision = UnionBounds(collision, r);
    slot.contained = scaled(b); slot.collision = collision; slot.collisionParts = FixedFootprintParts(parts);
    domains = ContainedAnchorRegions(regions, slot.contained);
    if (!(scale > 0) || domains.empty()) throw std::logic_error("No valid interior domain for map object");
    return domains;
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    FixedDomains parts, inside, relaxed;
    for (const auto &s : slots) {
        std::vector<Rect> shape;
        for (const auto &r : s.collisionParts.empty() ? std::vector<Rect>{s.collision} : s.collisionParts)
            if (r.w > 0 && r.h > 0) shape.push_back(r);
        parts.push_back(std::move(shape));
        inside.push_back(FixedPlacementRegions(regions, s.contained));
        relaxed.push_back(s.keepInside ? inside.back() : regions);
    }
    if (SearchFixedObjects(inside, slots, parts, positions)) return positions;
    if (SearchFixedObjects(relaxed, slots, parts, positions)) return positions;
    return BestEffortFixedObjects(regions, relaxed, slots, parts);"####],
        after: r####"    auto fitted = slots;
    FixedDomains parts, inside;
    std::vector<float> scales(fitted.size(), 1);
    for (std::size_t i = 0; i < fitted.size(); ++i) {
        auto &s = fitted[i];
        inside.push_back(FitFixedSlot(regions, s, scales[i]));
        std::vector<Rect> shape;
        for (const auto &r : s.collisionParts.empty() ? std::vector<Rect>{s.collision} : s.collisionParts)
            if (r.w > 0 && r.h > 0) shape.push_back(r);
        parts.push_back(std::move(shape));
    }
    if (!SearchFixedObjects(inside, fitted, parts, positions))
        positions = BestEffortFixedObjects(regions, inside, fitted, parts);
    for (std::size_t i = 0; i < positions.size(); ++i) positions[i].scale = scales[i];
    return positions;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"            {{}, flagBounds, constructionX, constructionY}};
        slots.front().collisionParts = bodyParts;"####],
        after: r####"            {flagBounds, flagBounds, constructionX, constructionY}};
        slots.front().collisionParts = bodyParts;
        slots.front().preserveHud = true;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        placements[id].scale = flagScale;"####],
        after: r####"        placements[id].scale = flagScale * positions[3].scale;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"float GetMapArmyRenderScale() {
    return g_mapArmyRenderScale;
}"####],
        after: r####"float GetMapArmyRenderScale() {
    return g_mapArmyRenderScale * GetMapArmyScaleAdjustment();
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"            float bestOverflow = std::numeric_limits<float>::max();
            for (const auto &region : areaRegions[area->id]) {
                const float fit = 1.0f;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;"####],
        after: r####"            float bestOverflow = std::numeric_limits<float>::max();
            float fit = 0;
            for (const auto &region : areaRegions[area->id]) {
                const float inset = std::min({0.125f, region.w/4, region.h/4});
                const float candidate = region.w >= gridWidth && region.h >= gridHeight ? 1
                    : std::min({1.0f, (region.w-2*inset)/gridWidth, (region.h-2*inset)/gridHeight});
                fit = std::max(fit, candidate);
            }
            for (const auto &region : areaRegions[area->id]) {
                if (!(fit > 0) || region.w < gridWidth*fit || region.h < gridHeight*fit) continue;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;"####,
    },
];

