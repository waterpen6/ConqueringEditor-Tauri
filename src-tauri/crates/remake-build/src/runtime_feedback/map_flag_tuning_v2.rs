use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r######"    const auto &p = placements[area->id];
    if (p.visible && source.w >= source.h) {"######],
        after: r######"    auto p = placements[area->id];
    const auto tuning = FindMapObjectTuningName(area, "flag", std::string("flag_") + area->country->name + ".png");
    if (tuning) {
        p.x = area->info.constructionPos[0] + tuning->x;
        p.y = area->info.constructionPos[1] + tuning->y;
        p.scale = GetMapFlagRenderScale();
        p.visible = true;
    }
    const InterfaceArtworkScope flagTransform({p.x, p.y, 1, 1},
        {p.x, p.y, tuning ? tuning->scaleX : 1, tuning ? tuning->scaleY : 1});
    if (p.visible && source.w >= source.h) {"######,
    },
];
