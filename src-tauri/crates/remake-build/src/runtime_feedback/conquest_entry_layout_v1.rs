use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[SourcePatch {
    path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
    before: &[r#"        for (const auto &p : candidates) {
            const std::array<float, 3> value{{FixedPartsOverlap(parts[i], p, obstacles),
                FixedOverflow(regions, s.contained, p), FixedDistance(p, s.x, s.y)}};"#],
    after: r#"        // Clamping obstacle corners to small domains often produces the same point.
        // Replay scores in the original order, including ties within the tolerance.
        struct ScoreEntry { float x, y; std::array<float, 3> value; bool valid; };
        std::array<ScoreEntry, 128> scores{};
        for (const auto &p : candidates) {
            const auto key = std::hash<float>{}(p.x) ^ (std::hash<float>{}(p.y) * 31u);
            auto &entry = scores[key % scores.size()];
            if (!entry.valid || entry.x != p.x || entry.y != p.y) {
                entry = {p.x, p.y, {{FixedPartsOverlap(parts[i], p, obstacles),
                    FixedOverflow(regions, s.contained, p), FixedDistance(p, s.x, s.y)}}, true};
            }
            const auto &value = entry.value;"#,
},
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp", before: &[r#"void PrepareFixedFlagPlacements(CScene *scene);"#], after: r#"std::function<void(int)> prepareAreaLayout;
int nextLayoutArea = 0;
void PrepareFixedFlagPlacements(CScene *scene);"# },
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp", before: &[r#"    ResetArmyStackPresentation();
    regionScene = nullptr;"#], after: r#"    prepareAreaLayout = {};
    nextLayoutArea = 0;
    ResetArmyStackPresentation();
    regionScene = nullptr;"# },
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp", before: &[r#"void BeginMapFlagFrame(CScene *scene) {"#], after: r#"bool PrepareMapLayoutStep(CScene *scene) {
    if (!scene || scene != regionScene || layoutPrepared) return true;
    if (!prepareAreaLayout) PrepareFixedFlagPlacements(scene);
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(6);
    do {
        prepareAreaLayout(nextLayoutArea++);
    } while (nextLayoutArea < scene->areaCount && std::chrono::steady_clock::now() < deadline);
    if (nextLayoutArea == scene->areaCount) {
        layoutPrepared = true;
        prepareAreaLayout = {};
    }
    return layoutPrepared;
}

void BeginMapFlagFrame(CScene *scene) {"# },
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp", before: &[r#"        PrepareFixedFlagPlacements(scene);
        layoutPrepared = true;"#], after: r#"        while (!PrepareMapLayoutStep(scene)) {}"# },
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp", before: &[r#"    const Rect flagBounds = SpriteBounds(0, 0, flag, flagScale, flagScale);
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
        if (!area) continue;"#], after: r#"    const Rect flagBounds = SpriteBounds(0, 0, flag, flagScale, flagScale);
    prepareAreaLayout = [=](int id) {
        CArea *area = scene->GetArea(id);
        if (!area) return;"# },
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp", before: &[r#"        placements[id].scale = flagScale * positions[3].scale;
    }"#], after: r#"        placements[id].scale = flagScale * positions[3].scale;
    };"# },
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp", before: &[r#"#include <functional>"#], after: r#"#include <functional>
#include <chrono>"# },
SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.h", before: &[r#"void BeginMapFlagFrame(CScene *scene);"#], after: r#"bool PrepareMapLayoutStep(CScene *scene);
void BeginMapFlagFrame(CScene *scene);"# },
SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r#"        if (status == MapPreparationStatus::Ready) {"#], after: r#"        const bool layoutReady = status != MapPreparationStatus::Failed && PrepareMapLayoutStep(&g_Scene);
        if (status == MapPreparationStatus::Ready && layoutReady) {"# },
];
