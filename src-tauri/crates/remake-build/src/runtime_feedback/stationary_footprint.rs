use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"            || name == "transportship.png" || name == "fighter.png" || name == "bomber.png" || name == "bomb.png";"#],
        after: r#"            || name == "transportship.png";"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"float x, float y, const std::vector<Rect> &blocked) {"#],
        after: r#"float x, float y, const std::vector<Rect> &blocked,
                           float overflowWeight = std::numeric_limits<float>::infinity()) {"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"            const float overflow = bounds.w*bounds.h-covered;"#],
        after: r#"            const float overflow = std::max(0.0f, bounds.w*bounds.h-covered);"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"            if (overflow < bestOverflow || (overflow == bestOverflow && (overlap < bestOverlap
                || (overlap == bestOverlap && distance < bestDistance)))) {"#],
        after: r#"            const float cost = std::isfinite(overflowWeight) ? overlap + overflow * overflowWeight : overflow;
            const float bestCost = std::isfinite(overflowWeight) ? bestOverlap + bestOverflow * overflowWeight : bestOverflow;
            if (cost < bestCost || (cost == bestCost && (overlap < bestOverlap
                || (overlap == bestOverlap && distance < bestDistance)))) {"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"struct FixedObjectSlot { Rect contained, collision; float x, y; };"#],
        after: r#"struct FixedObjectSlot {
    Rect contained, collision; float x, y, overflowWeight;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity())
        : contained(a), collision(b), x(px), y(py), overflowWeight(weight) {}
};"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"            result[0] += bounds.w*bounds.h-covered;"#],
        after: r#"            const float outside = std::max(0.0f, bounds.w*bounds.h-covered);
            if (std::isfinite(slot.overflowWeight)) result[1] += outside * slot.overflowWeight;
            else result[0] += outside;"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"positions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);"#],
        after: r#"positions[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"candidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked);"#],
        after: r#"candidate[i] = PlaceFixedObject(regions, s.contained, s.collision, s.x, s.y, blocked, s.overflowWeight);"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#"            {base, body, armyX, armyY}, {construction, construction, constructionX, constructionY},"#],
        after: r#"            {base, body, armyX, armyY, 0.5f}, {construction, construction, constructionX, constructionY},"#,
    },
];
