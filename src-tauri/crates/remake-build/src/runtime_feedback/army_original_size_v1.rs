use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    std::vector<Rect> collisionParts;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity(), bool inside = false)"####],
        after: r####"    std::vector<Rect> collisionParts;
    bool preserveSize = false;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity(), bool inside = false)"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    if (!domains.empty()) return domains;
    const auto b = slot.contained;
    const float width = std::max(0.0f, b.x+b.w)-std::min(0.0f, b.x);"####],
        after: r####"    if (!domains.empty()) return domains;
    const auto b = slot.contained;
    if (slot.preserveSize) {
        std::vector<float> costs;
        float minimum = std::numeric_limits<float>::infinity();
        for (const auto &r : regions) {
            const auto a = NearestFixedPoint(r, std::min(r.x-b.x, r.x+r.w-b.x-b.w),
                std::min(r.y-b.y, r.y+r.h-b.y-b.h));
            const auto z = NearestFixedPoint(r, std::max(r.x-b.x, r.x+r.w-b.x-b.w),
                std::max(r.y-b.y, r.y+r.h-b.y-b.h));
            const Rect domain{a.x, a.y, z.x-a.x, z.y-a.y};
            domains.push_back(domain);
            const float cost = FixedOverflow({r}, b, NearestFixedPoint(domain, slot.x, slot.y));
            costs.push_back(cost); minimum = std::min(minimum, cost);
        }
        std::vector<Rect> closest;
        for (std::size_t i = 0; i < domains.size(); ++i)
            if (costs[i] <= minimum + 0.001f) closest.push_back(domains[i]);
        return closest;
    }
    const float width = std::max(0.0f, b.x+b.w)-std::min(0.0f, b.x);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"        slots.front().collisionParts = bodyParts;
        for (std::size_t i = 0; i < resourceIds.size(); ++i)"####],
        after: r####"        slots.front().collisionParts = bodyParts;
        slots.front().preserveSize = true;
        for (std::size_t i = 0; i < resourceIds.size(); ++i)"####,
    },
];
