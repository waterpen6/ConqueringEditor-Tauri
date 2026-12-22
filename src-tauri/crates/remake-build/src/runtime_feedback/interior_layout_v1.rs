use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[SourcePatch {
    path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
    before: &[r###"std::vector<Placement> PackFixedMapObjects(const std::vector<Rect> &regions,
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
}"###],
    after: r###"std::vector<Placement> PackInteriorCluster(const std::vector<Rect> &regions,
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
    if (slots.size() == 3) orders = {{0,1,2},{0,2,1},{1,0,2},{1,2,0},{2,0,1},{2,1,0}};
    else {
        orders.push_back(indices); std::reverse(indices.begin(), indices.end()); orders.push_back(indices);
    }
    for (const auto &order : orders) for (bool vertical : {false, true}) for (bool split : {false, true}) {
        std::vector<Placement> positions(slots.size());
        float cursor = 0, rowHeight = 0;
        for (std::size_t index = 0; index < order.size(); ++index) {
            const int i = order[index]; const auto &b = slots[i].collision;
            const bool nextRow = split && index == 2;
            const float u = nextRow ? 0 : cursor, v = nextRow ? rowHeight+ARMY_GAP : 0;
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
    blocked.clear();
    float centerX = 0, centerY = 0;
    for (std::size_t i = 0; i < count; ++i) {
        blocked.push_back(FixedObjectBounds(slots[i].collision, positions[i]));
        centerX += positions[i].x/count; centerY += positions[i].y/count;
    }
    for (std::size_t i = count; i < slots.size(); ++i) {
        const auto &s = slots[i];
        const auto position = PlaceFixedObject(regions, s.contained, s.collision,
            centerX-s.collision.x-s.collision.w/2, centerY-s.collision.y-s.collision.h/2, blocked, s.overflowWeight);
        positions.push_back(position); blocked.push_back(FixedObjectBounds(s.collision, position));
    }
    return positions;
}"###,
}];
