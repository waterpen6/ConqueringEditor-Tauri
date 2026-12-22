use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"std::vector<Placement> FitFixedObjectsTogether(const std::vector<Rect> &regions,"###],
        after: r###"std::vector<Placement> ReduceFixedGroupOverflow(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions) {
    std::vector<Rect> bounds;
    for (std::size_t i = 0; i < slots.size(); ++i) bounds.push_back(FixedObjectBounds(slots[i].contained, positions[i]));
    const auto score = [&](float dx, float dy) {
        std::array<float, 2> result{{0, 0}};
        for (std::size_t i = 0; i < slots.size(); ++i) {
            const auto &b = bounds[i]; const auto &p = positions[i]; const auto &s = slots[i];
            float covered = 0;
            for (const auto &r : regions) covered = std::max(covered,
                std::max(0.0f, std::min(b.x+dx+b.w, r.x+r.w)-std::max(b.x+dx, r.x))
                * std::max(0.0f, std::min(b.y+dy+b.h, r.y+r.h)-std::max(b.y+dy, r.y)));
            result[0] += std::max(0.0f, b.w*b.h-covered);
            result[1] += (p.x+dx-s.x)*(p.x+dx-s.x)+(p.y+dy-s.y)*(p.y+dy-s.y);
        }
        return result;
    };
    float dx = 0, dy = 0;
    auto best = score(dx, dy);
    const float originalOverflow = best[0];
    for (int pass = 0; pass < 2 && best[0] > 0; ++pass) {
        bool changed = false;
        for (bool vertical : {true, false}) {
            float preferred = 0;
            for (std::size_t i = 0; i < slots.size(); ++i)
                preferred += (vertical ? slots[i].y-positions[i].y : slots[i].x-positions[i].x) / slots.size();
            std::vector<float> candidates{vertical ? dy : dx, preferred};
            for (std::size_t i = 0; i < slots.size(); ++i) for (const auto &r : regions) {
                const auto &b = bounds[i]; const auto &p = positions[i];
                const float origin = vertical ? r.y : r.x, length = vertical ? r.h : r.w;
                for (float edge : {origin, origin+length}) {
                    candidates.push_back(edge-(vertical ? b.y : b.x));
                    candidates.push_back(edge-(vertical ? b.y+b.h : b.x+b.w));
                    candidates.push_back(edge-(vertical ? p.y : p.x));
                }
            }
            std::sort(candidates.begin(), candidates.end());
            candidates.erase(std::unique(candidates.begin(), candidates.end()), candidates.end());
            for (float value : candidates) {
                const float x = vertical ? dx : value, y = vertical ? value : dy;
                const bool inside = std::all_of(positions.begin(), positions.end(), [&](const Placement &p) {
                    return std::any_of(regions.begin(), regions.end(), [&](const Rect &r) {
                        return p.x+x >= r.x && p.x+x <= r.x+r.w && p.y+y >= r.y && p.y+y <= r.y+r.h;
                    });
                });
                if (!inside) continue;
                const auto next = score(x, y);
                if (next < best) { dx = x; dy = y; best = next; changed = true; }
            }
        }
        if (!changed) break;
    }
    if (best[0] < originalOverflow) for (auto &p : positions) { p.x += dx; p.y += dy; }
    return positions;
}

std::vector<Placement> FitFixedObjectsTogether(const std::vector<Rect> &regions,"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"        if (available.empty()) return positions;"###],
        after: r###"        if (available.empty()) return ReduceFixedGroupOverflow(regions, slots, std::move(positions));"###,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r###"    if (std::isfinite(bestDistance)) for (auto &p : positions) { p.x += bestX; p.y += bestY; }
    return positions;
}

std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots) {"###],
        after: r###"    if (!std::isfinite(bestDistance)) return ReduceFixedGroupOverflow(regions, slots, std::move(positions));
    for (auto &p : positions) { p.x += bestX; p.y += bestY; }
    return positions;
}

std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots) {"###,
    },
];

