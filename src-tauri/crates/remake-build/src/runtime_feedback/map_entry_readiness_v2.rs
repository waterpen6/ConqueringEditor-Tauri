use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#"static bool PreparingMapView = false;"#],
        after: r#"static bool PreparingMapView = false;
static bool ConfirmingGameplayView = false;"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#"    MapVisiblePreviewsReady = false;
    PreparationLastProgress = {};"#],
        after: r#"    MapVisiblePreviewsReady = false;
    ConfirmingGameplayView = false;
    PreparationLastProgress = {};"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#"if (!visible && (preparing || MapOverviewReady || !MapVisiblePreviewsReady ||"#],
        after: r#"if (!visible && (MapOverviewReady || !MapVisiblePreviewsReady ||"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#"if (!(StreamedAreaRequired[i] || StreamedAreaPreload[i]) || !atlas.preview || atlas.previewSource.pixels.empty()) continue;"#],
        after: r#"if ((!PreparingMapView && !(StreamedAreaRequired[i] || StreamedAreaPreload[i])) || !atlas.preview || atlas.previewSource.pixels.empty()) continue;"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#"    PreparingMapView = true;
    UpdateVisibleAreaImages(scene, true);"#],
        after: r#"    PreparingMapView = !ConfirmingGameplayView;
    UpdateVisibleAreaImages(scene, true);"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#"    if (HighDefinitionViewReady) {
        WriteNativeLog("MapStreaming", "initial view detail ready background=%zu atlases=%zu totalAtlases=%zu overviewReady=%d","#],
        after: r#"    if (MapOverviewReady && HighDefinitionViewReady && !memoryFailure) {
        // Recalculate the upload targets with the same margin and budget as gameplay.
        if (!ConfirmingGameplayView) {
            ConfirmingGameplayView = true;
            PreparationLastProgress = std::chrono::steady_clock::now();
            return MapPreparationStatus::Loading;
        }
        WriteNativeLog("MapStreaming", "initial view detail ready background=%zu atlases=%zu totalAtlases=%zu overviewReady=%d","#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#"    if (PreparationRecoveries++ >= 2) return MapPreparationStatus::Failed;"#],
        after: r#"    if (PreparationRecoveries++ >= 2) return MapPreparationStatus::Failed;
    ConfirmingGameplayView = false;"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#"                auto result = source ? DecodeSource(*source, coverage ? 0 : edge, cropBackground) : DecodedMapTexture{};"#],
        after: r#"                if (!source) return DecodedMapTexture{};
                // Cache only the decoded source. The render thread applies scenario colours after retrieval.
                const auto cacheKey = MapPreviewCacheKey(source->bytes, source->density, edge, cropBackground, coverage.get());
                DecodedMapTexture result;
                if (ReadMapPreviewCache(cacheKey, result))
                    return cancelled->load() ? DecodedMapTexture{} : std::move(result);
                result = DecodeSource(*source, coverage ? 0 : edge, cropBackground);"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#"                    PrepareMapAtlas(*coverage, result, edge);
                }
                return cancelled->load() ? DecodedMapTexture{} : std::move(result);"#],
        after: r#"                    PrepareMapAtlas(*coverage, result, edge);
                }
                if (!cancelled->load() && !result.pixels.empty()) WriteMapPreviewCache(cacheKey, result);
                return cancelled->load() ? DecodedMapTexture{} : std::move(result);"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapPreviewCache.cpp",
        before: &[r#"const std::size_t EntryLimit = 4 * 1024 * 1024;"#],
        after: r#"// Include frame metadata alongside a 1024-square RGBA detail tile.
const std::size_t EntryLimit = 5 * 1024 * 1024;"#,
    },
];
