use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ConquestScenarioFlags.cpp",
        before: &["        || grid[0] <= 0 || grid[1] <= 0 || grid[0] > 12500 || grid[1] > 12500"],
        after: "        || grid[0] <= 0 || grid[1] <= 0\n        || grid[0] > std::numeric_limits<int>::max() / 8\n        || grid[1] > std::numeric_limits<int>::max() / 8\n        || 8LL + 2LL * grid[0] * grid[1] > std::numeric_limits<int>::max()",
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/Camera.cpp",
        before: &["    if (Scale > 1.0)\n        Scale = 1.0;"],
        after: "    const float maximumScale = std::max(1.0f, fMinScale);\n    if (Scale > maximumScale)\n        Scale = maximumScale;",
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapDisplayConfig.cpp",
        before: &["    return std::max(0.0001f, logicalScale * MapDisplayScaleFactor());"],
        after: "    return std::max(1.0e-9f, logicalScale * MapDisplayScaleFactor());",
    },
];
