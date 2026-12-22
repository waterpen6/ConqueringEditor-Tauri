use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech/CGameRes.h",
        before: &[r####"float GetMapFlagRenderScale();"####],
        after: r####"float GetMapFlagRenderScale();
bool GetMapFlagsOnlyWithArmies();"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"float g_mapFlagRenderScale = MAP_OBJECT_SCALE_DEFAULT;"####],
        after: r####"float g_mapFlagRenderScale = MAP_OBJECT_SCALE_DEFAULT;
bool g_mapFlagsOnlyWithArmies = false;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"    g_mapFlagRenderScale = MAP_OBJECT_SCALE_DEFAULT;"####],
        after: r####"    g_mapFlagRenderScale = MAP_OBJECT_SCALE_DEFAULT;
    g_mapFlagsOnlyWithArmies = false;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"    float army = MAP_OBJECT_SCALE_DEFAULT;"####],
        after: r####"    const char *flagVisibility = root->Attribute("flagsOnlyWithArmies");
    g_mapFlagsOnlyWithArmies = flagVisibility && (!strcmp(flagVisibility, "true") || !strcmp(flagVisibility, "1"));
    float army = MAP_OBJECT_SCALE_DEFAULT;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"float GetMapFlagRenderScale() {"####],
        after: r####"bool GetMapFlagsOnlyWithArmies() { return g_mapFlagsOnlyWithArmies; }

float GetMapFlagRenderScale() {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"void RenderMapFlagAtSafeAnchor(CScene *scene, CArea *area) {"####],
        after: r####"void RenderMapFlagAtSafeAnchor(CScene *scene, CArea *area) {
    if (GetMapFlagsOnlyWithArmies() && (!area || area->armyCount <= 0)) return;"####,
    },
];

