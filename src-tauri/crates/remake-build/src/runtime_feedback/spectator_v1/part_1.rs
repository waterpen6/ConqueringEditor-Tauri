use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/FogOfWar.cpp", before: &[r############"#include "FogOfWar.h"

#include "MapDisplayConfig.h"
"############], after: r############"#include "FogOfWar.h"
#include "GameplayRules.h"

#include "MapDisplayConfig.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/FogOfWar.cpp", before: &[r############"    MAP_TIMING_SCOPE("fog-visibility");
    FogOfWarFrame frame = {false, {}};
    if (scene == nullptr || scene->areaCount <= 0) return frame;
    const FogOfWarConfig config = ResolveFogOfWarConfig(g_GameManager.battleFileName);
"############], after: r############"    MAP_TIMING_SCOPE("fog-visibility");
    FogOfWarFrame frame = {false, {}};
    if (IsGameplaySpectator()) return frame;
    if (scene == nullptr || scene->areaCount <= 0) return frame;
    const FogOfWarConfig config = ResolveFogOfWarConfig(g_GameManager.battleFileName);
"############ },
];
