use super::SourcePatch;


pub(super) fn normalize_known_indentation(source: &str) -> String {
    source.replace("\nfloat x, float y, const std::vector<Rect> &blocked,\n",
                   "\n                           float x, float y, const std::vector<Rect> &blocked,\n")
        .replace("\npositions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);",
                 "\n            positions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);")
        .replace("\ncandidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);",
                 "\n            candidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);")
        .replace("\nfloat x, float y, const std::vector<Rect> &blocked) {",
                 "\n                           float x, float y, const std::vector<Rect> &blocked) {")
        .replace("\npositions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);",
                 "\n            positions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);")
        .replace("\ncandidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);",
                 "\n            candidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);")
}

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots) {"###],
        after: r###"std::vector<Placement> FitFixedObjectsTogether(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions) {
    if (slots.empty()) return positions;
    struct OffsetRect { float left, top, right, bottom; };
    std::vector<std::vector<OffsetRect>> options;
    bool alreadyContained = true;
    float preferredX = 0, preferredY = 0;
    for (std::size_t i = 0; i < slots.size(); ++i) {
        const auto &p = positions[i];
        const Rect b = FixedObjectBounds(slots[i].contained, p);
        std::vector<OffsetRect> available;
        bool contained = false;
        for (const auto &r : regions) {
            const OffsetRect offset{
                std::max(r.x-b.x, r.x-p.x), std::max(r.y-b.y, r.y-p.y),
                std::min(r.x+r.w-b.x-b.w, r.x+r.w-p.x),
                std::min(r.y+r.h-b.y-b.h, r.y+r.h-p.y)};
            if (offset.left > offset.right || offset.top > offset.bottom) continue;
            available.push_back(offset);
            if (offset.left <= 0 && offset.right >= 0 && offset.top <= 0 && offset.bottom >= 0) contained = true;
        }
        if (available.empty()) return positions;
        alreadyContained = alreadyContained && contained;
        options.push_back(std::move(available));
        preferredX += (slots[i].x-p.x) / slots.size();
        preferredY += (slots[i].y-p.y) / slots.size();
    }
    if (alreadyContained) return positions;
    std::vector<float> xs{preferredX};
    for (const auto &rects : options) for (const auto &r : rects) {
        xs.push_back(r.left); xs.push_back(r.right);
    }
    std::sort(xs.begin(), xs.end());
    xs.erase(std::unique(xs.begin(), xs.end()), xs.end());
    float bestX = 0, bestY = 0, bestDistance = std::numeric_limits<float>::infinity();
    for (float x : xs) {
        using Interval = std::pair<float, float>;
        std::vector<Interval> ys{{-std::numeric_limits<float>::infinity(), std::numeric_limits<float>::infinity()}};
        for (const auto &rects : options) {
            std::vector<Interval> available, merged;
            for (const auto &r : rects) if (r.left <= x && x <= r.right) available.emplace_back(r.top, r.bottom);
            std::sort(available.begin(), available.end());
            for (const auto &r : available) {
                if (!merged.empty() && r.first <= merged.back().second)
                    merged.back().second = std::max(merged.back().second, r.second);
                else merged.push_back(r);
            }
            std::vector<Interval> intersections;
            std::size_t i = 0, j = 0;
            while (i < ys.size() && j < merged.size()) {
                const auto &a = ys[i]; const auto &b = merged[j];
                const float top = std::max(a.first, b.first), bottom = std::min(a.second, b.second);
                if (top <= bottom) intersections.emplace_back(top, bottom);
                if (a.second < b.second) ++i; else ++j;
            }
            ys = std::move(intersections);
            if (ys.empty()) break;
        }
        for (const auto &r : ys) {
            const float y = std::max(r.first, std::min(preferredY, r.second));
            const float distance = (x-preferredX)*(x-preferredX)+(y-preferredY)*(y-preferredY);
            if (distance < bestDistance) { bestX = x; bestY = y; bestDistance = distance; }
        }
    }
    if (std::isfinite(bestDistance)) for (auto &p : positions) { p.x += bestX; p.y += bestY; }
    return positions;
}

std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots) {"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"        return positions;
    };
    auto best = arrange(indices); auto bestScore = score(best);"###],
        after: r###"        return FitFixedObjectsTogether(regions, slots, std::move(positions));
    };
    auto best = arrange(indices); auto bestScore = score(best);"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"    return best;
}

void PrepareFixedFlagPlacements(CScene *scene) {"###],
        after: r###"    return FitFixedObjectsTogether(regions, slots, std::move(best));
}

void PrepareFixedFlagPlacements(CScene *scene) {"###,
    },
];

