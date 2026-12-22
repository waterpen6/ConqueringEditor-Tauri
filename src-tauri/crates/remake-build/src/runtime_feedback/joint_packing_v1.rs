use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"#include <cmath>
#include <limits>"####],
        after: r####"#include <cmath>
#include <functional>
#include <limits>"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"float FixedObjectOverlap(const Rect &a, const Rect &b) {
    if (a.w <= 0 || a.h <= 0 || b.w <= 0 || b.h <= 0) return 0;
    return std::max(0.0f, std::min(a.x+a.w, b.x+b.w)-std::max(a.x, b.x)+ARMY_GAP)
        * std::max(0.0f, std::min(a.y+a.h, b.y+b.h)-std::max(a.y, b.y)+ARMY_GAP);
}

Rect FixedObjectBounds(const Rect &r, const Placement &p) { return {p.x+r.x, p.y+r.y, r.w, r.h}; }

Placement PlaceFixedObject(const std::vector<Rect> &regions, const Rect &footprint, const Rect &collision,
float x, float y, const std::vector<Rect> &blocked,
                           float overflowWeight = std::numeric_limits<float>::infinity()) {
    Placement best; best.x = x; best.y = y; best.scale = 1; best.visible = true;
    float bestOverflow = std::numeric_limits<float>::max(), bestOverlap = bestOverflow, bestDistance = bestOverflow;
    for (const auto &region : regions) for (bool contained : {true, false}) {
        const float left = region.x - (contained ? footprint.x : 0);
        const float top = region.y - (contained ? footprint.y : 0);
        const float right = region.x + region.w - (contained ? footprint.x+footprint.w : 0);
        const float bottom = region.y + region.h - (contained ? footprint.y+footprint.h : 0);
        const auto clampX = [&](float v) { return std::max(region.x, std::min(region.x+region.w,
            right >= left ? std::max(left, std::min(v, right)) : v)); };
        const auto clampY = [&](float v) { return std::max(region.y, std::min(region.y+region.h,
            bottom >= top ? std::max(top, std::min(v, bottom)) : v)); };
        std::vector<float> xs{clampX(x), clampX(left), clampX(right)}, ys{clampY(y), clampY(top), clampY(bottom)};
        for (const auto &b : blocked) {
            xs.push_back(clampX(b.x-ARMY_GAP-collision.x-collision.w));
            xs.push_back(clampX(b.x+b.w+ARMY_GAP-collision.x));
            ys.push_back(clampY(b.y-ARMY_GAP-collision.y-collision.h));
            ys.push_back(clampY(b.y+b.h+ARMY_GAP-collision.y));
        }
        for (float px : xs) for (float py : ys) {
            const Rect bounds{px+footprint.x, py+footprint.y, footprint.w, footprint.h};
            const float covered = std::max(0.0f, std::min(bounds.x+bounds.w, region.x+region.w)-std::max(bounds.x, region.x))
                * std::max(0.0f, std::min(bounds.y+bounds.h, region.y+region.h)-std::max(bounds.y, region.y));
            const float overflow = std::max(0.0f, bounds.w*bounds.h-covered);
            float overlap = 0;
            const Rect visible{px+collision.x, py+collision.y, collision.w, collision.h};
            for (const auto &b : blocked) overlap += FixedObjectOverlap(visible, b);
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            const float cost = std::isfinite(overflowWeight) ? overlap + overflow * overflowWeight : overflow;
            const float bestCost = std::isfinite(overflowWeight) ? bestOverlap + bestOverflow * overflowWeight : bestOverflow;
            if (cost < bestCost || (cost == bestCost && (overlap < bestOverlap
                || (overlap == bestOverlap && distance < bestDistance)))) {
                best.x = px; best.y = py; bestOverflow = overflow; bestOverlap = overlap; bestDistance = distance;
            }
        }
    }
    return best;
}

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
    const auto score = [&](float dx, float dy) {
        std::array<float, 2> result{{0, 0}};
        for (std::size_t i = 0; i < slots.size(); ++i) {
            const auto &b = bounds[i]; const auto &p = positions[i]; const auto &s = slots[i];
            float covered = 0;
            for (const auto &r : coverage) covered +=
                std::max(0.0f, std::min(b.x+dx+b.w, r.x+r.w)-std::max(b.x+dx, r.x))
                * std::max(0.0f, std::min(b.y+dy+b.h, r.y+r.h)-std::max(b.y+dy, r.y));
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
            for (std::size_t i = 1; i < bounds.size(); ++i) {
                const auto &b = bounds[i];
                candidates.push_back(vertical ? boundary.y-b.y : boundary.x-b.x);
                candidates.push_back(vertical ? boundary.y+boundary.h-b.y-b.h : boundary.x+boundary.w-b.x-b.w);
            }
            std::sort(candidates.begin(), candidates.end());
            candidates.erase(std::unique(candidates.begin(), candidates.end()), candidates.end());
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
                    if (b.w <= boundary.w && b.h <= boundary.h && (b.x+x < boundary.x || b.y+y < boundary.y
                        || b.x+x+b.w > boundary.x+boundary.w || b.y+y+b.h > boundary.y+boundary.h)) buildingsInside = false;
                }
                if (!buildingsInside) continue;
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

std::vector<Placement> FitFixedObjectsTogether(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> positions, const Rect &boundary) {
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
        if (available.empty()) return ReduceFixedGroupOverflow(regions, slots, std::move(positions), boundary);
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
    if (!std::isfinite(bestDistance)) return ReduceFixedGroupOverflow(regions, slots, std::move(positions), boundary);
    for (auto &p : positions) { p.x += bestX; p.y += bestY; }
    return positions;
}

std::vector<Placement> PackFixedObjectGroup(const std::vector<Rect> &regions, const std::vector<FixedObjectSlot> &slots, const Rect &boundary) {
    std::vector<Placement> authored;
    std::vector<int> indices;
    for (int i = 0; i < static_cast<int>(slots.size()); ++i) {
        Placement p; p.x = slots[i].x; p.y = slots[i].y; p.scale = 1; p.visible = true;
        authored.push_back(p); indices.push_back(i);
    }
    if (regions.empty()) return authored;
    const auto score = [&](const std::vector<Placement> &positions) {
        std::array<float, 3> result{{0, 0, 0}};
        for (int i : indices) {
            const auto &slot = slots[i]; const auto &p = positions[i];
            const Rect bounds = FixedObjectBounds(slot.contained, p);
            float covered = 0;
            for (const auto &r : regions) covered = std::max(covered,
                std::max(0.0f, std::min(bounds.x+bounds.w, r.x+r.w)-std::max(bounds.x, r.x))
                * std::max(0.0f, std::min(bounds.y+bounds.h, r.y+r.h)-std::max(bounds.y, r.y)));
            const float outside = std::max(0.0f, bounds.w*bounds.h-covered);
            if (std::isfinite(slot.overflowWeight)) result[1] += outside * slot.overflowWeight;
            else result[0] += outside;
            for (int j = 0; j < i; ++j)
                result[1] += FixedObjectOverlap(FixedObjectBounds(slot.collision, p), FixedObjectBounds(slots[j].collision, positions[j]));
            result[2] += (p.x-slot.x)*(p.x-slot.x)+(p.y-slot.y)*(p.y-slot.y);
        }
        return result;
    };
    const auto arrange = [&](const std::vector<int> &order) {
        auto positions = authored; std::vector<Rect> blocked;
        for (int i : order) {
            const auto &s = slots[i];
            positions[i] = PlaceFixedSlot(regions, s, s.x, s.y, blocked);
            blocked.push_back(FixedObjectBounds(s.collision, positions[i]));
        }
        return FitFixedObjectsTogether(regions, slots, std::move(positions), boundary);
    };
    auto best = arrange(indices); auto bestScore = score(best);
    if (bestScore[1] == 0) return best;
    auto rotated = indices; std::rotate(rotated.begin(), rotated.begin()+1, rotated.end());
    auto reversed = indices; std::reverse(reversed.begin(), reversed.end());
    for (const auto &order : {rotated, reversed}) {
        auto candidate = arrange(order); const auto value = score(candidate);
        if (value < bestScore) { best = std::move(candidate); bestScore = value; }
    }
    for (int pass = 0; pass < 3 && bestScore[1] > 0; ++pass) {
        bool changed = false;
        for (int i : indices) {
            const auto &s = slots[i]; std::vector<Rect> blocked;
            for (int j : indices) if (i != j) blocked.push_back(FixedObjectBounds(slots[j].collision, best[j]));
            auto candidate = best;
            candidate[i] = PlaceFixedSlot(regions, s, s.x, s.y, blocked);
            const auto value = score(candidate);
            if (value < bestScore) { best = std::move(candidate); bestScore = value; changed = true; }
        }
        if (!changed) break;
    }
    return FitFixedObjectsTogether(regions, slots, std::move(best), boundary);
}

std::vector<Placement> PackInteriorCluster(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, std::vector<Placement> fallback) {
    const float margin = 12;
    const auto score = [&](const std::vector<Placement> &positions) {
        std::array<float, 4> result{{0, 0, 0, 0}};
        std::vector<Rect> collisions;
        for (std::size_t i = 0; i < slots.size(); ++i)
            collisions.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
        for (std::size_t i = 0; i < slots.size(); ++i) {
            const auto &s = slots[i]; const auto &p = positions[i];
            const auto b = FixedObjectBounds(s.contained, p);
            float covered = 0, clearance = -std::numeric_limits<float>::infinity();
            for (const auto &r : regions) {
                covered = std::max(covered, std::max(0.0f, std::min(b.x+b.w, r.x+r.w)-std::max(b.x, r.x))
                    * std::max(0.0f, std::min(b.y+b.h, r.y+r.h)-std::max(b.y, r.y)));
                clearance = std::max(clearance, std::min({b.x-r.x, b.y-r.y, r.x+r.w-b.x-b.w, r.y+r.h-b.y-b.h}));
            }
            const float outside = std::max(0.0f, b.w*b.h-covered);
            if (std::isfinite(s.overflowWeight)) result[1] += outside*s.overflowWeight;
            else result[0] += outside;
            const float gap = std::max(0.0f, margin-clearance);
            if (b.w > 0 && b.h > 0) result[2] += gap*gap;
            for (std::size_t j = 0; j < i; ++j) {
                const auto &a = collisions[i]; const auto &other = collisions[j];
                result[1] += FixedObjectOverlap(a, other);
                const float dx = a.x+a.w/2-other.x-other.w/2, dy = a.y+a.h/2-other.y-other.h/2;
                result[3] += dx*dx+dy*dy;
            }
            result[3] += 0.05f*((p.x-s.x)*(p.x-s.x)+(p.y-s.y)*(p.y-s.y));
        }
        return result;
    };
    auto best = std::move(fallback); auto bestScore = score(best);
    std::vector<int> indices;
    for (int i = 0; i < static_cast<int>(slots.size()); ++i) indices.push_back(i);
    std::vector<std::vector<int>> orders;
    if (slots.size() == 4) orders = {{0,1,2,3},{0,3,1,2},{1,2,0,3},{1,3,0,2},{2,0,3,1},{2,3,1,0},{3,0,2,1},{3,1,2,0}};
    else if (slots.size() == 3) orders = {{0,1,2},{0,2,1},{1,0,2},{1,2,0},{2,0,1},{2,1,0}};
    else {
        orders.push_back(indices); std::reverse(indices.begin(), indices.end()); orders.push_back(indices);
    }
    for (const auto &order : orders) for (bool vertical : {false, true}) for (bool split : {false, true}) {
        std::vector<Placement> positions(slots.size());
        float cursor = 0, rowHeight = 0, rowOffset = 0;
        for (std::size_t index = 0; index < order.size(); ++index) {
            const int i = order[index]; const auto &b = slots[i].collision;
            const bool nextRow = split && index == 2;
            if (nextRow) { rowOffset = rowHeight+ARMY_GAP; cursor = 0; }
            const float u = cursor, v = rowOffset;
            auto &p = positions[i];
            p.x = (vertical ? v : u)-b.x; p.y = (vertical ? u : v)-b.y; p.scale = 1; p.visible = true;
            cursor += (vertical ? b.h : b.w)+ARMY_GAP;
            rowHeight = std::max(rowHeight, vertical ? b.w : b.h);
        }
        float left = std::numeric_limits<float>::infinity(), top = left, right = -left, bottom = -left;
        float preferredX = 0, preferredY = 0;
        for (std::size_t i = 0; i < slots.size(); ++i) {
            const auto &p = positions[i]; const auto b = FixedObjectBounds(slots[i].contained, p);
            left = std::min({left, b.x, p.x}); top = std::min({top, b.y, p.y});
            right = std::max({right, b.x+b.w, p.x}); bottom = std::max({bottom, b.y+b.h, p.y});
            preferredX += (slots[i].x-p.x)/slots.size(); preferredY += (slots[i].y-p.y)/slots.size();
        }
        const float width = right-left, height = bottom-top;
        std::vector<const Rect *> interiors;
        for (const auto &r : regions) if (r.w >= width && r.h >= height) interiors.push_back(&r);
        std::stable_sort(interiors.begin(), interiors.end(), [&](const Rect *a, const Rect *b) {
            return std::min(a->w-width, a->h-height) > std::min(b->w-width, b->h-height);
        });
        if (interiors.size() > 2) interiors.resize(2);
        for (const auto region : interiors) {
            const auto &r = *region;
            const float insetX = std::min(margin, (r.w-right+left)/2), insetY = std::min(margin, (r.h-bottom+top)/2);
            const float centeredX = r.x+r.w/2-(left+right)/2, centeredY = r.y+r.h/2-(top+bottom)/2;
            const float dx = std::max(r.x+insetX-left, std::min(0.8f*centeredX+0.2f*preferredX, r.x+r.w-insetX-right));
            const float dy = std::max(r.y+insetY-top, std::min(0.8f*centeredY+0.2f*preferredY, r.y+r.h-insetY-bottom));
            auto candidate = positions;
            for (auto &p : candidate) { p.x += dx; p.y += dy; }
            const auto value = score(candidate);
            for (std::size_t objective = 0; objective < value.size(); ++objective) {
                if (std::fabs(value[objective]-bestScore[objective]) <= 0.01f) continue;
                if (value[objective] < bestScore[objective]) { best = std::move(candidate); bestScore = value; }
                break;
            }
        }
    }
    return best;
}

std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, const Rect &boundary) {
    if (regions.empty() || slots.empty()) {
        std::vector<Placement> positions;
        for (const auto &s : slots) {
            Placement p; p.x = s.x; p.y = s.y; p.scale = 1; p.visible = true; positions.push_back(p);
        }
        return positions;
    }
    const std::size_t count = std::min<std::size_t>(4, slots.size()), first = std::min<std::size_t>(2, count);
    const std::vector<FixedObjectSlot> primary(slots.begin(), slots.begin()+count);
    auto positions = PackFixedObjectGroup(regions, {slots.begin(), slots.begin()+first}, boundary);
    std::vector<Rect> blocked;
    for (std::size_t i = 0; i < first; ++i) blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
    for (std::size_t i = first; i < count; ++i) {
        const auto &s = slots[i];
        positions.push_back(PlaceFixedSlot(regions, s, s.x, s.y, blocked));
        blocked.push_back(FixedObjectBounds(s.collision, positions.back()));
    }
    positions = PackInteriorCluster(regions, primary, std::move(positions));
    blocked.clear();
    float centerX = 0, centerY = 0;
    for (std::size_t i = 0; i < count; ++i) {
        blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
        centerX += positions[i].x/count; centerY += positions[i].y/count;
    }
    for (std::size_t i = count; i < slots.size(); ++i) {
        const auto &s = slots[i];
        const auto position = PlaceFixedSlot(regions, s,
            centerX-s.collision.x-s.collision.w/2, centerY-s.collision.y-s.collision.h/2, blocked);
        positions.push_back(position); blocked.push_back(FixedObjectBounds(s.collision, position));
    }
    return positions;
}
"####],
        after: r####"Rect FixedObjectBounds(const Rect &r, const Placement &p) { return {p.x+r.x, p.y+r.y, r.w, r.h}; }

std::vector<Rect> FixedFootprintParts(const std::vector<Rect> &rectangles) {
    std::vector<Rect> valid, result;
    std::vector<float> ys;
    for (const auto &r : rectangles) if (r.w > 0 && r.h > 0) {
        valid.push_back(r); ys.push_back(r.y); ys.push_back(r.y+r.h);
    }
    std::sort(ys.begin(), ys.end()); ys.erase(std::unique(ys.begin(), ys.end()), ys.end());
    for (std::size_t i = 1; i < ys.size(); ++i) {
        const float top = ys[i-1], bottom = ys[i];
        std::vector<Rect> spans, merged;
        for (const auto &r : valid) if (r.y <= top && r.y+r.h >= bottom) spans.push_back(r);
        std::sort(spans.begin(), spans.end(), [](const Rect &a, const Rect &b) { return a.x < b.x; });
        for (const auto &r : spans) {
            if (!merged.empty() && r.x <= merged.back().x+merged.back().w)
                merged.back().w = std::max(merged.back().x+merged.back().w, r.x+r.w)-merged.back().x;
            else merged.push_back({r.x, top, r.w, bottom-top});
        }
        for (const auto &r : merged) {
            auto previous = std::find_if(result.begin(), result.end(), [&](const Rect &p) {
                return p.x == r.x && p.w == r.w && p.y+p.h == top;
            });
            if (previous != result.end()) previous->h += r.h;
            else result.push_back(r);
        }
    }
    return result;
}

struct FixedObjectSlot {
    Rect contained, collision; float x, y, overflowWeight; bool keepInside;
    std::vector<Rect> collisionParts;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity(), bool inside = false)
        : contained(a), collision(b), x(px), y(py), overflowWeight(weight), keepInside(inside) {}
};
using FixedDomains = std::vector<std::vector<Rect>>;

std::vector<Rect> ContainedAnchorRegions(const std::vector<Rect> &regions, const Rect &footprint) {
    std::vector<Rect> anchors;
    for (const auto &r : regions) {
        const float x = std::max(r.x, r.x-footprint.x), y = std::max(r.y, r.y-footprint.y);
        const float right = std::min(r.x+r.w, r.x+r.w-footprint.x-footprint.w);
        const float bottom = std::min(r.y+r.h, r.y+r.h-footprint.y-footprint.h);
        if (x <= right && y <= bottom) anchors.push_back({x, y, right-x, bottom-y});
    }
    return anchors;
}

Placement FixedPoint(float x, float y) {
    Placement p; p.x = x; p.y = y; p.scale = 1; p.visible = true; return p;
}
Placement NearestFixedPoint(const Rect &r, float x, float y) {
    return FixedPoint(std::max(r.x, std::min(x, r.x+r.w)), std::max(r.y, std::min(y, r.y+r.h)));
}
float FixedDistance(const Placement &p, float x, float y) { return (p.x-x)*(p.x-x)+(p.y-y)*(p.y-y); }

std::vector<Placement> FixedPoints(const std::vector<Rect> &regions, float x, float y) {
    std::vector<Placement> points;
    for (const auto &r : regions) {
        points.push_back(NearestFixedPoint(r, x, y)); points.push_back(FixedPoint(r.x+r.w/2, r.y+r.h/2));
        for (float px : {r.x, r.x+r.w}) for (float py : {r.y, r.y+r.h}) points.push_back(FixedPoint(px, py));
    }
    std::sort(points.begin(), points.end(), [](const Placement &a, const Placement &b) { return a.x != b.x ? a.x < b.x : a.y < b.y; });
    points.erase(std::unique(points.begin(), points.end(), [](const Placement &a, const Placement &b) { return a.x == b.x && a.y == b.y; }), points.end());
    std::sort(points.begin(), points.end(), [&](const Placement &a, const Placement &b) {
        const float da = FixedDistance(a, x, y), db = FixedDistance(b, x, y);
        if (da != db) return da < db;
        return a.x != b.x ? a.x < b.x : a.y < b.y;
    });
    return points;
}

Rect FixedForbidden(const Rect &part, const Rect &obstacle) {
    return {obstacle.x-part.x-part.w-ARMY_GAP, obstacle.y-part.y-part.h-ARMY_GAP,
        obstacle.w+part.w+2*ARMY_GAP, obstacle.h+part.h+2*ARMY_GAP};
}
std::vector<Rect> SubtractFixedDomain(const std::vector<Rect> &regions, const Rect &block) {
    std::vector<Rect> result;
    const auto add = [&](float x, float y, float right, float bottom) {
        if (x <= right && y <= bottom) result.push_back({x, y, right-x, bottom-y});
    };
    for (const auto &r : regions) {
        const float right = r.x+r.w, bottom = r.y+r.h, br = block.x+block.w, bb = block.y+block.h;
        if (right <= block.x || r.x >= br || bottom <= block.y || r.y >= bb) { result.push_back(r); continue; }
        add(r.x, r.y, std::min(right, block.x), bottom);
        add(std::max(r.x, br), r.y, right, bottom);
        add(std::max(r.x, block.x), r.y, std::min(right, br), std::min(bottom, block.y));
        add(std::max(r.x, block.x), std::max(r.y, bb), std::min(right, br), bottom);
    }
    return result;
}
std::vector<Rect> AvoidFixedParts(std::vector<Rect> regions, const std::vector<Rect> &parts, const std::vector<Rect> &obstacles) {
    for (const auto &obstacle : obstacles) for (const auto &part : parts) {
        regions = SubtractFixedDomain(regions, FixedForbidden(part, obstacle));
        if (regions.empty()) return regions;
    }
    return regions;
}
float FixedPartsOverlap(const std::vector<Rect> &parts, const Placement &p, const std::vector<Rect> &obstacles) {
    float total = 0;
    for (const auto &part : parts) for (const auto &obstacle : obstacles) {
        const auto b = FixedForbidden(part, obstacle);
        const float dx = std::min({p.x-b.x, b.x+b.w-p.x, part.w+ARMY_GAP, obstacle.w+ARMY_GAP});
        const float dy = std::min({p.y-b.y, b.y+b.h-p.y, part.h+ARMY_GAP, obstacle.h+ARMY_GAP});
        total += std::max(0.0f, dx)*std::max(0.0f, dy);
    }
    return total;
}
float FixedOverflow(const std::vector<Rect> &regions, const Rect &footprint, const Placement &p) {
    const auto b = FixedObjectBounds(footprint, p);
    float covered = 0;
    for (const auto &r : regions) covered = std::max(covered,
        std::max(0.0f, std::min(b.x+b.w, r.x+r.w)-std::max(b.x, r.x))
        *std::max(0.0f, std::min(b.y+b.h, r.y+r.h)-std::max(b.y, r.y)));
    return std::max(0.0f, b.w*b.h-covered);
}
std::vector<Rect> FixedPlacementRegions(const std::vector<Rect> &regions, const Rect &footprint) {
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
}

bool BetterFixedScore(const std::array<float, 3> &a, const std::array<float, 3> &b) {
    for (std::size_t i = 0; i < a.size(); ++i) if (std::fabs(a[i]-b[i]) > 0.001f) return a[i] < b[i];
    return false;
}
float FixedFreedom(const std::vector<Rect> &regions) {
    float total = 0; for (const auto &r : regions) total += (r.w+1)*(r.h+1); return total;
}

bool SearchFixedObjects(const FixedDomains &domains, const std::vector<FixedObjectSlot> &slots,
        const FixedDomains &parts, std::vector<Placement> &positions) {
    positions.assign(slots.size(), Placement{});
    int remaining = 1024;
    std::function<bool(const FixedDomains &, std::size_t)> visit;
    visit = [&](const FixedDomains &free, std::size_t depth) {
        if (depth == slots.size()) return true;
        if (remaining <= 0) return false;
        std::size_t selected = 0; float smallest = std::numeric_limits<float>::infinity();
        for (std::size_t i = 0; i < slots.size(); ++i) if (!positions[i].visible) {
            if (free[i].empty()) return false;
            const float value = FixedFreedom(free[i])/std::max(1.0f, slots[i].collision.w*slots[i].collision.h);
            if (value < smallest) { selected = i; smallest = value; }
        }
        for (const auto &p : FixedPoints(free[selected], slots[selected].x, slots[selected].y)) {
            if (--remaining < 0) return false;
            std::vector<Rect> obstacles;
            for (const auto &part : parts[selected]) obstacles.push_back(FixedObjectBounds(part, p));
            auto next = free; bool valid = true;
            for (std::size_t i = 0; i < slots.size(); ++i) if (i != selected && !positions[i].visible) {
                next[i] = AvoidFixedParts(free[i], parts[i], obstacles);
                if (next[i].empty()) { valid = false; break; }
            }
            if (!valid) continue;
            positions[selected] = p;
            if (visit(next, depth+1)) return true;
            positions[selected].visible = false;
            if (remaining < 0) break;
        }
        return false;
    };
    return visit(domains, 0);
}

std::vector<Placement> BestEffortFixedObjects(const std::vector<Rect> &regions, const FixedDomains &domains,
        const std::vector<FixedObjectSlot> &slots, const FixedDomains &parts) {
    const auto score = [&](const std::vector<Placement> &positions) {
        std::array<float, 3> result{{0, 0, 0}}; std::vector<Rect> blocked;
        for (std::size_t i = 0; i < slots.size(); ++i) {
            const auto &p = positions[i]; const auto &s = slots[i];
            result[0] += FixedPartsOverlap(parts[i], p, blocked);
            result[1] += FixedOverflow(regions, s.contained, p);
            result[2] += FixedDistance(p, s.x, s.y);
            for (const auto &part : parts[i]) blocked.push_back(FixedObjectBounds(part, p));
        }
        return result;
    };
    const auto choose = [&](std::size_t i, const std::vector<Rect> &obstacles) {
        const auto &s = slots[i]; auto candidates = FixedPoints(domains[i], s.x, s.y);
        for (const auto &r : domains[i]) for (const auto &part : parts[i]) for (const auto &obstacle : obstacles) {
            const auto b = FixedForbidden(part, obstacle); const auto p = NearestFixedPoint(r, s.x, s.y);
            for (float x : {b.x, b.x+b.w}) candidates.push_back(NearestFixedPoint(r, x, p.y));
            for (float y : {b.y, b.y+b.h}) candidates.push_back(NearestFixedPoint(r, p.x, y));
        }
        auto best = candidates.front();
        const float infinity = std::numeric_limits<float>::infinity();
        std::array<float, 3> bestScore{{infinity, infinity, infinity}};
        for (const auto &p : candidates) {
            const std::array<float, 3> value{{FixedPartsOverlap(parts[i], p, obstacles),
                FixedOverflow(regions, s.contained, p), FixedDistance(p, s.x, s.y)}};
            if (BetterFixedScore(value, bestScore)) { best = p; bestScore = value; }
        }
        return best;
    };
    std::vector<std::size_t> order;
    for (std::size_t i = 0; i < slots.size(); ++i) order.push_back(i);
    std::sort(order.begin(), order.end(), [&](std::size_t a, std::size_t b) {
        const float fa = FixedFreedom(domains[a]), fb = FixedFreedom(domains[b]);
        return fa != fb ? fa < fb : a < b;
    });
    auto reversed = order; std::reverse(reversed.begin(), reversed.end());
    std::vector<Placement> best;
    const float infinity = std::numeric_limits<float>::infinity();
    std::array<float, 3> bestScore{{infinity, infinity, infinity}};
    for (const auto &indices : {order, reversed}) {
        std::vector<Placement> positions;
        for (const auto &s : slots) positions.push_back(FixedPoint(s.x, s.y));
        std::vector<Rect> blocked;
        for (auto i : indices) {
            positions[i] = choose(i, blocked);
            for (const auto &part : parts[i]) blocked.push_back(FixedObjectBounds(part, positions[i]));
        }
        auto value = score(positions);
        for (int pass = 0; pass < 3 && value[0] > 0.001f; ++pass) {
            bool changed = false;
            for (auto i : indices) {
                std::vector<Rect> obstacles;
                for (std::size_t j = 0; j < slots.size(); ++j) if (i != j)
                    for (const auto &part : parts[j]) obstacles.push_back(FixedObjectBounds(part, positions[j]));
                const auto old = positions[i]; positions[i] = choose(i, obstacles);
                const auto candidate = score(positions);
                if (BetterFixedScore(candidate, value)) { value = candidate; changed = true; }
                else positions[i] = old;
            }
            if (!changed) break;
        }
        if (BetterFixedScore(value, bestScore)) { best = std::move(positions); bestScore = value; }
    }
    return best;
}

std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions,
        const std::vector<FixedObjectSlot> &slots, const Rect &) {
    std::vector<Placement> positions;
    for (const auto &s : slots) positions.push_back(FixedPoint(s.x, s.y));
    if (regions.empty() || slots.empty()) return positions;
    FixedDomains parts, inside, relaxed;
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
    return BestEffortFixedObjects(regions, relaxed, slots, parts);
}
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    Rect body = UnionBounds(base, {-30, -17*armyScale-12, 64, 7*armyScale+24});
"####],
        after: r####"    Rect body = UnionBounds(base, {-30, -17*armyScale-12, 64, 7*armyScale+24});
    std::vector<Rect> bodyParts{base, {-30, -17*armyScale-12, 64, 7*armyScale+24}};
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        for (float direction : {-1.0f, 1.0f}) for (float offset : {10.0f, 17.0f})
            body = UnionBounds(body, SpriteBounds(0, -offset*armyScale, sprite, direction*armyScale, armyScale));
    }
"####],
        after: r####"        for (float direction : {-1.0f, 1.0f}) for (float offset : {10.0f, 17.0f}) {
            const auto bounds = SpriteBounds(0, -offset*armyScale, sprite, direction*armyScale, armyScale);
            body = UnionBounds(body, bounds); bodyParts.push_back(bounds);
        }
    }
    bodyParts = FixedFootprintParts(bodyParts);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"            {flagBounds, flagBounds, constructionX, constructionY}};
"####],
        after: r####"            {{}, flagBounds, constructionX, constructionY}};
        slots.front().collisionParts = bodyParts;
"####,
    },
];
