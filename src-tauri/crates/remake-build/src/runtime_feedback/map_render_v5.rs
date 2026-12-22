use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"static int PreparationRecoveries = 0;
static std::chrono::steady_clock::time_point PreparationLastProgress{};
static CScene *StreamedAreaScene;
static void TrimMapResidencyToBudget(CScene *scene, std::uint64_t budget, bool allowVisible = false);
static void UpdateMapResidentBytes();
static void RecountMapTextureProfile();

void ResetMapRenderView() {
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    MapVisiblePreviewsReady = false;
    PreparationLastProgress = {};
"######], after: r######"static int PreparationRecoveries = 0;
static std::chrono::steady_clock::time_point PreparationLastProgress{};
static CScene *StreamedAreaScene;
static void TrimMapResidencyToBudget(CScene *scene, std::uint64_t budget, bool allowVisible = false);
static void UpdateMapResidentBytes();
static void RecountMapTextureProfile();
static bool RetainWholeMapDetails();

void ResetMapRenderView() {
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    MapVisiblePreviewsReady = false;
    PreparationLastProgress = {};
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"        char name[32];
        snprintf(name, sizeof(name), "map%d_%d.webp", ExtendedBackgroundMapId, index + 1);
        if (QueueStreamedWebp(name, BackgroundDesiredEdge, -index - 1, workingBytes, true)) {
            ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
            return false;
        }
        if (MapWebpBusy()) return false;
    }
    ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
    MAP_TIMING_SCOPE("background-decode-upload");
    char fileName[32];
    snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
    ecGraphics *graphics = ecGraphics::Instance();
"######], after: r######"        char name[32];
        snprintf(name, sizeof(name), "map%d_%d.webp", ExtendedBackgroundMapId, index + 1);
        if (QueueStreamedWebp(name, BackgroundDesiredEdge, -index - 1, workingBytes, true)) {
            ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
            return false;
        }
        // A busy upload or a full budget defers bitmap detail. Falling through
        // would synchronously load the full source outside the streaming budget.
        if (MapWebpBusy() || PendingMapUpload.Busy() || HasMapBitmapSource(name)) return false;
    }
    ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
    MAP_TIMING_SCOPE("background-decode-upload");
    char fileName[32];
    snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
    ecGraphics *graphics = ecGraphics::Instance();
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"        const int lastColumn = std::min(columns - 1, static_cast<int>(std::floor((x + halfWidth) / 500)));
        for (int row = firstRow; row <= lastRow; ++row)
            for (int column = firstColumn; column <= lastColumn; ++column) mark(row * columns + column);
    }
}

static void PrepareBackground(CBackground *background, CCamera *camera) {
    const bool pressure = HighDefinitionMemoryPressure.load(std::memory_order_relaxed);
    const bool trimRequested = ConsumeMapTrimRequest(BACKGROUND_TRIM_REQUEST);
    const MapCachePolicy policy = CurrentMapCachePolicy();
    BackgroundActive.assign(background->mapCount, 0);
    BackgroundVisible.assign(background->mapCount, 0);
    VisibleBackgroundTiles.clear();
    MarkBackgroundView(background, camera, camera ? RequiredMapMargin(*camera) : 0.0f, true);
    if (camera && !PreparingMapView) MarkBackgroundView(background, camera, PreloadMargin(*camera), false);
    // Visible background uses source detail; the permanently resident preview
    // covers the rest of the world. The budget below still bounds residency.
    BackgroundDesiredEdge = 4096 >> (PreparingMapView ? std::min(PreparationRecoveries, 2) : 0);
    const auto bytesAtEdge = [](int i, int edge) {
        const std::uint64_t size = std::min(BackgroundNativeEdges[i], edge);
        return size * size * 4;
"######], after: r######"        const int lastColumn = std::min(columns - 1, static_cast<int>(std::floor((x + halfWidth) / 500)));
        for (int row = firstRow; row <= lastRow; ++row)
            for (int column = firstColumn; column <= lastColumn; ++column) mark(row * columns + column);
    }
}

static void PrepareBackgroundDetailEdge(const MapCachePolicy &policy) {
    // Visible background uses source detail; the permanently resident preview
    // covers the rest of the world. The budget below still bounds residency.
    BackgroundDesiredEdge = 4096 >> (PreparingMapView ? std::min(PreparationRecoveries, 2) : 0);
    const auto bytesAtEdge = [](int i, int edge) {
        const std::uint64_t size = std::min(BackgroundNativeEdges[i], edge);
        return size * size * 4;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"        std::uint64_t bytes = 0;
        for (int i : VisibleBackgroundTiles) bytes += bytesAtEdge(i, BackgroundDesiredEdge);
        return bytes;
    };
    while (BackgroundDesiredEdge > BackgroundPreviewEdge * 2 && visibleDemand() > policy.backgroundBudgetBytes)
        BackgroundDesiredEdge /= 2;
    std::uint64_t loadedBytes = 0, missingBytes = 0;
    for (int i = 0; i < background->mapCount; ++i) {
        if (BackgroundVisible[i]) ExtendedBackgroundLastUsed[i] = ExtendedBackgroundFrame;

        if (ExtendedBackgroundImage[i] && BackgroundPreviewImages[i] && trimRequested && !BackgroundVisible[i])
            ReleaseExtendedBackgroundTile(i);
"######], after: r######"        std::uint64_t bytes = 0;
        for (int i : VisibleBackgroundTiles) bytes += bytesAtEdge(i, BackgroundDesiredEdge);
        return bytes;
    };
    while (BackgroundDesiredEdge > BackgroundPreviewEdge * 2 && visibleDemand() > policy.backgroundBudgetBytes)
        BackgroundDesiredEdge /= 2;
}

static void PrepareBackground(CBackground *background, CCamera *camera) {
    const bool pressure = HighDefinitionMemoryPressure.load(std::memory_order_relaxed);
    const bool trimRequested = ConsumeMapTrimRequest(BACKGROUND_TRIM_REQUEST);
    BackgroundActive.assign(background->mapCount, 0);
    BackgroundVisible.assign(background->mapCount, 0);
    VisibleBackgroundTiles.clear();
    MarkBackgroundView(background, camera, camera ? RequiredMapMargin(*camera) : 0.0f, true);
    if (camera && !PreparingMapView) MarkBackgroundView(background, camera, PreloadMargin(*camera), false);
    if (!PreparingMapView && RetainWholeMapDetails()) BackgroundActive = ExtendedBackgroundEligible;
    const MapCachePolicy policy = CurrentMapCachePolicy();
    PrepareBackgroundDetailEdge(policy);
    const auto bytesAtEdge = [](int i, int edge) {
        const std::uint64_t size = std::min(BackgroundNativeEdges[i], edge);
        return size * size * 4;
    };
    std::uint64_t loadedBytes = 0, missingBytes = 0;
    for (int i = 0; i < background->mapCount; ++i) {
        if (BackgroundVisible[i]) ExtendedBackgroundLastUsed[i] = ExtendedBackgroundFrame;

        if (ExtendedBackgroundImage[i] && BackgroundPreviewImages[i] && trimRequested && !BackgroundVisible[i])
            ReleaseExtendedBackgroundTile(i);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"    MapPreviewBytes += ClosedLandMaterialSource().pixels.size();
    for (const auto &level : ClosedLandMaterialLevels()) MapPreviewBytes += level.pixels.size();
    for (size_t i = 0; i < BackgroundNativeEdges.size(); ++i) {
        if (ExtendedBackgroundEligible[i]) {
            const std::uint64_t bytes = static_cast<std::uint64_t>(BackgroundNativeEdges[i]) * BackgroundNativeEdges[i] * 4;
            NativeBackgroundBytes += bytes;
            LargestMapTextureBytes = std::max(LargestMapTextureBytes, bytes);
        }
        const auto *preview = BackgroundPreviewTextures[i];
        if (preview) MapPreviewBytes += static_cast<std::uint64_t>(preview->w) * preview->h * 4;
    }
    for (const auto &atlas : StreamedAreaAtlases) {
        MapPreviewBytes += atlas.previewBytes + atlas.previewSource.pixels.size();
        NativeAreaBytes += atlas.nativeBytes;
        LargestMapTextureBytes = std::max(LargestMapTextureBytes, atlas.nativeBytes);
    }
    UpdateMapResidentBytes();
}

static void UpdateMapResidentBytes() {
    std::uint64_t bytes = MapPreviewBytes;
    for (size_t i = 0; i < BackgroundDetailBytes.size(); ++i) AddEstimatedBytes(bytes, BackgroundTextureBytes(i));
    for (const auto &atlas : StreamedAreaAtlases)
"######], after: r######"    MapPreviewBytes += ClosedLandMaterialSource().pixels.size();
    for (const auto &level : ClosedLandMaterialLevels()) MapPreviewBytes += level.pixels.size();
    for (size_t i = 0; i < BackgroundNativeEdges.size(); ++i) {
        if (ExtendedBackgroundEligible[i]) {
            const std::uint64_t bytes = static_cast<std::uint64_t>(BackgroundNativeEdges[i]) * BackgroundNativeEdges[i] * 4;
            NativeBackgroundBytes += bytes;
            LargestMapTextureBytes = std::max({LargestMapTextureBytes, bytes, BackgroundMinimumDecodeBytes[i]});
        }
        const auto *preview = BackgroundPreviewTextures[i];
        if (preview) MapPreviewBytes += static_cast<std::uint64_t>(preview->w) * preview->h * 4;
    }
    for (const auto &atlas : StreamedAreaAtlases) {
        MapPreviewBytes += atlas.previewBytes + atlas.previewSource.pixels.size();
        NativeAreaBytes += atlas.resource ? atlas.estimatedBytes : atlas.nativeBytes;
        LargestMapTextureBytes = std::max({LargestMapTextureBytes, atlas.nativeBytes, atlas.minimumDecodeBytes});
    }
    UpdateMapResidentBytes();
}

static bool RetainWholeMapDetails() {
    if (!MapOverviewReady || HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) return false;
    for (const auto &atlas : StreamedAreaAtlases)
        if (!atlas.preview && !atlas.resource) return false;
    const std::uint64_t required = MapPreviewBytes + NativeAreaBytes + NativeBackgroundBytes
        + MapDecodeWorkingBytes(LargestMapTextureBytes);
    // Use the decoded footprint, including staging, instead of a map-size cutoff.
    return required <= HighDefinitionBudget();
}

static void UpdateMapResidentBytes() {
    std::uint64_t bytes = MapPreviewBytes;
    for (size_t i = 0; i < BackgroundDetailBytes.size(); ++i) AddEstimatedBytes(bytes, BackgroundTextureBytes(i));
    for (const auto &atlas : StreamedAreaAtlases)
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"    if (!PreparingMapView) {
        QueryCameraAreaIds(scene, PreloadMargin(scene->camera), PreloadAreaIds);
        for (int id : PreloadAreaIds) {
            const int index = StreamedAreaAtlasById[id];
            if (index >= 0) StreamedAreaPreload[index] = 1;
        }
    }

    if (scene->background) {
        BackgroundActive.assign(scene->background->mapCount, 0);
        BackgroundVisible.assign(scene->background->mapCount, 0);
        VisibleBackgroundTiles.clear();
        MarkBackgroundView(scene->background, &scene->camera, RequiredMapMargin(scene->camera), true);
        if (!PreparingMapView) MarkBackgroundView(scene->background, &scene->camera, PreloadMargin(scene->camera), false);
    }
}

static std::uint64_t AreaDecodeBytesAtEdge(const StreamedAreaAtlas &atlas, int edge) {
    const int density = atlas.maximumEdge / std::max(atlas.sourceWidth, atlas.sourceHeight);
    int divisor = 1;
"######], after: r######"    if (!PreparingMapView) {
        QueryCameraAreaIds(scene, PreloadMargin(scene->camera), PreloadAreaIds);
        for (int id : PreloadAreaIds) {
            const int index = StreamedAreaAtlasById[id];
            if (index >= 0) StreamedAreaPreload[index] = 1;
        }
        if (RetainWholeMapDetails()) std::fill(StreamedAreaPreload.begin(), StreamedAreaPreload.end(), 1);
    }

    if (scene->background) {
        BackgroundActive.assign(scene->background->mapCount, 0);
        BackgroundVisible.assign(scene->background->mapCount, 0);
        VisibleBackgroundTiles.clear();
        MarkBackgroundView(scene->background, &scene->camera, RequiredMapMargin(scene->camera), true);
        if (!PreparingMapView) MarkBackgroundView(scene->background, &scene->camera, PreloadMargin(scene->camera), false);
        if (!PreparingMapView && RetainWholeMapDetails()) BackgroundActive = ExtendedBackgroundEligible;
    }
}

static std::uint64_t AreaDecodeBytesAtEdge(const StreamedAreaAtlas &atlas, int edge) {
    const int density = atlas.maximumEdge / std::max(atlas.sourceWidth, atlas.sourceHeight);
    int divisor = 1;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"    return AreaDecodeBytesAtEdge(atlas, edge);
}

static MapCachePolicy CurrentMapCachePolicy() {
    const std::uint64_t budget = HighDefinitionBudget();
    std::uint64_t backgroundDemand = 0, areaDemand = 0, largestDecode = 0;
    for (int i : VisibleBackgroundTiles) {
        const std::uint64_t edge = BackgroundNativeEdges[i];
        const std::uint64_t bytes = edge * edge * 4;
        backgroundDemand += bytes;
        largestDecode = std::max({largestDecode, bytes, BackgroundMinimumDecodeBytes[i]});
    }
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        if (i >= StreamedAreaRequired.size() || !StreamedAreaRequired[i]) continue;
        const auto &atlas = StreamedAreaAtlases[i];
        areaDemand += atlas.preview ? atlas.nativeBytes : atlas.estimatedBytes;
        largestDecode = std::max({largestDecode, atlas.nativeBytes, atlas.minimumDecodeBytes});
    }
    const std::uint64_t workspace = MapDecodeWorkingBytes(largestDecode);
    const std::uint64_t detail = budget > MapPreviewBytes + workspace ? budget - MapPreviewBytes - workspace : 0;
    const std::uint64_t total = backgroundDemand + areaDemand;
    const std::uint64_t background = total ? detail * backgroundDemand / total : detail * 2 / 5;
    return {background, detail - background, 4, 3, 8, 4};
"######], after: r######"    return AreaDecodeBytesAtEdge(atlas, edge);
}

static MapCachePolicy CurrentMapCachePolicy() {
    const std::uint64_t budget = HighDefinitionBudget();
    std::uint64_t backgroundDemand = 0, areaDemand = 0, largestDecode = 0;
    const bool retainAll = RetainWholeMapDetails();
    for (int i : VisibleBackgroundTiles) {
        const std::uint64_t edge = BackgroundNativeEdges[i];
        const std::uint64_t bytes = edge * edge * 4;
        backgroundDemand += bytes;
        largestDecode = std::max({largestDecode, bytes, BackgroundMinimumDecodeBytes[i]});
    }
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        if (i >= StreamedAreaRequired.size() || !StreamedAreaRequired[i]) continue;
        const auto &atlas = StreamedAreaAtlases[i];
        areaDemand += atlas.preview ? atlas.nativeBytes : atlas.estimatedBytes;
        largestDecode = std::max({largestDecode, atlas.nativeBytes, atlas.minimumDecodeBytes});
    }
    if (retainAll) {
        backgroundDemand = NativeBackgroundBytes;
        areaDemand = NativeAreaBytes;
        largestDecode = LargestMapTextureBytes;
    }
    const std::uint64_t workspace = MapDecodeWorkingBytes(largestDecode);
    const std::uint64_t detail = budget > MapPreviewBytes + workspace ? budget - MapPreviewBytes - workspace : 0;
    const std::uint64_t total = backgroundDemand + areaDemand;
    const std::uint64_t background = total ? detail * backgroundDemand / total : detail * 2 / 5;
    return {background, detail - background, 4, 3, 8, 4};
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"
static void PrepareAreaDetailEdges(CScene *scene, bool highDefinition, std::uint64_t budget) {
    std::uint64_t projectedBytes = 0;
    const ecGraphics *graphics = ecGraphics::Instance();
    const float pixelsPerUnit = std::max(graphics->layoutToScreenMultiplier[0], graphics->layoutToScreenMultiplier[1])
        * (g_contenscalefactor == 1.0f ? 2.0f : 1.0f);
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (!atlas.preview) continue;
        int edge = highDefinition || StreamedAreaRequired[i] ? atlas.maximumEdge : atlas.previewEdge;
        if (PreparingMapView && PreparationRecoveries > 0 && StreamedAreaRequired[i])
            edge = std::max(std::min(atlas.maximumEdge, atlas.previewEdge * 2),
                           edge >> std::min(PreparationRecoveries, 2));
        if (!highDefinition && !StreamedAreaRequired[i] && StreamedAreaPreload[i]) {
            const float pixels = std::max(atlas.sourceWidth, atlas.sourceHeight) * atlas.renderScale
                * scene->camera.scale * std::max(2.5f, pixelsPerUnit);
            while (edge < pixels && edge < atlas.maximumEdge) edge = std::min(edge * 2, atlas.maximumEdge);
            if (edge < atlas.desiredEdge && pixels > atlas.desiredEdge * 0.4f) edge = atlas.desiredEdge;
        }
        atlas.desiredEdge = edge;
        if (StreamedAreaRequired[i]) projectedBytes += AreaBytesAtEdge(atlas, edge);
    }
    while (projectedBytes > budget) {
        bool reduced = false;
        projectedBytes = 0;
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            auto &atlas = StreamedAreaAtlases[i];
            if (!atlas.preview || !StreamedAreaRequired[i]) continue;
            const int minimumEdge = std::min(atlas.maximumEdge, atlas.previewEdge * 2);
            if (atlas.desiredEdge > minimumEdge) {
                atlas.desiredEdge = std::max(minimumEdge, atlas.desiredEdge / 2);
                reduced = true;
            }
            projectedBytes += AreaBytesAtEdge(atlas, atlas.desiredEdge);
        }
        if (!reduced) break;
    }
}

void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
    MAP_TIMING_SCOPE("map-streaming");
    if (!scene || scene != StreamedAreaScene || !scene->zoneImage) return;
"######], after: r######"
static void PrepareAreaDetailEdges(CScene *scene, bool highDefinition, std::uint64_t budget) {
    std::uint64_t projectedBytes = 0;
    const ecGraphics *graphics = ecGraphics::Instance();
    const float pixelsPerUnit = std::max(graphics->layoutToScreenMultiplier[0], graphics->layoutToScreenMultiplier[1])
        * (g_contenscalefactor == 1.0f ? 2.0f : 1.0f);
    const bool retainAll = RetainWholeMapDetails();
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (!atlas.preview) continue;
        int edge = highDefinition || retainAll || StreamedAreaRequired[i] ? atlas.maximumEdge : atlas.previewEdge;
        if (PreparingMapView && PreparationRecoveries > 0 && StreamedAreaRequired[i])
            edge = std::max(std::min(atlas.maximumEdge, atlas.previewEdge * 2),
                           edge >> std::min(PreparationRecoveries, 2));
        if (!highDefinition && !retainAll && !StreamedAreaRequired[i] && StreamedAreaPreload[i]) {
            const float pixels = std::max(atlas.sourceWidth, atlas.sourceHeight) * atlas.renderScale
                * scene->camera.scale * std::max(2.5f, pixelsPerUnit);
            while (edge < pixels && edge < atlas.maximumEdge) edge = std::min(edge * 2, atlas.maximumEdge);
            if (edge < atlas.desiredEdge && pixels > atlas.desiredEdge * 0.4f) edge = atlas.desiredEdge;
        }
        atlas.desiredEdge = edge;
        if (StreamedAreaRequired[i]) projectedBytes += AreaBytesAtEdge(atlas, edge);
    }
    while (projectedBytes > budget) {
        int candidate = -1, reducedEdge = 0;
        float largestOversampling = -1;
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (!atlas.preview || !StreamedAreaRequired[i]) continue;
            const int minimumEdge = std::min(atlas.maximumEdge, atlas.previewEdge * 2);
            if (atlas.desiredEdge <= minimumEdge) continue;
            int nextEdge = std::max(minimumEdge, atlas.desiredEdge / 2);
            const auto currentBytes = AreaBytesAtEdge(atlas, atlas.desiredEdge);
            while (nextEdge > minimumEdge && AreaBytesAtEdge(atlas, nextEdge) >= currentBytes)
                nextEdge = std::max(minimumEdge, nextEdge / 2);
            if (AreaBytesAtEdge(atlas, nextEdge) >= currentBytes) continue;
            const float screenPixels = std::max(atlas.sourceWidth, atlas.sourceHeight) * atlas.renderScale
                * scene->camera.scale * pixelsPerUnit;
            const float oversampling = nextEdge / std::max(1.0f, screenPixels);
            if (oversampling > largestOversampling) {
                candidate = static_cast<int>(i); reducedEdge = nextEdge; largestOversampling = oversampling;
            }
        }
        if (candidate < 0) break;
        auto &atlas = StreamedAreaAtlases[candidate];
        projectedBytes -= AreaBytesAtEdge(atlas, atlas.desiredEdge) - AreaBytesAtEdge(atlas, reducedEdge);
        atlas.desiredEdge = reducedEdge;
    }
}

void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
    MAP_TIMING_SCOPE("map-streaming");
    if (!scene || scene != StreamedAreaScene || !scene->zoneImage) return;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r######"    PrepareMapPreviews(scene, preparing);
    RefreshClosedAreaPreviews(scene);
    const bool trimRequested = ConsumeMapTrimRequest(AREA_ATLAS_TRIM_REQUEST);
    const bool pressure = HighDefinitionMemoryPressure.load(std::memory_order_relaxed);
    const MapCachePolicy policy = CurrentMapCachePolicy();
    PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    const auto usefulRequest = [](int key, int edge) {
        if (key >= 0) return key < static_cast<int>(StreamedAreaAtlases.size())
            && edge > StreamedAreaAtlases[key].detailEdge
            && (StreamedAreaRequired[key] || StreamedAreaPreload[key]);
        const int i = -key - 1;
        return i < static_cast<int>(BackgroundActive.size()) && BackgroundActive[i]
            && edge > BackgroundDetailEdges[i];
    };
    const auto clearAttempt = [](int key) {
        if (key >= 0 && key < static_cast<int>(StreamedAreaAtlases.size())) StreamedAreaAtlases[key].lastLoadAttempt = 0;
        else if (key < 0 && -key - 1 < static_cast<int>(ExtendedBackgroundLastAttempt.size()))
            ExtendedBackgroundLastAttempt[-key - 1] = 0;
    };
"######], after: r######"    PrepareMapPreviews(scene, preparing);
    RefreshClosedAreaPreviews(scene);
    const bool trimRequested = ConsumeMapTrimRequest(AREA_ATLAS_TRIM_REQUEST);
    const bool pressure = HighDefinitionMemoryPressure.load(std::memory_order_relaxed);
    const MapCachePolicy policy = CurrentMapCachePolicy();
    PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    PrepareBackgroundDetailEdge(policy);
    const auto usefulRequest = [](int key, int edge) {
        if (key >= 0) return key < static_cast<int>(StreamedAreaAtlases.size())
            && edge > StreamedAreaAtlases[key].detailEdge
            && edge <= StreamedAreaAtlases[key].desiredEdge
            && (StreamedAreaRequired[key] || StreamedAreaPreload[key]);
        const int i = -key - 1;
        return i < static_cast<int>(BackgroundActive.size()) && BackgroundActive[i]
            && edge > BackgroundDetailEdges[i] && edge <= BackgroundDesiredEdge;
    };
    const auto clearAttempt = [](int key) {
        if (key >= 0 && key < static_cast<int>(StreamedAreaAtlases.size())) StreamedAreaAtlases[key].lastLoadAttempt = 0;
        else if (key < 0 && -key - 1 < static_cast<int>(ExtendedBackgroundLastAttempt.size()))
            ExtendedBackgroundLastAttempt[-key - 1] = 0;
    };
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapAtlasCoverage.h", before: &[r######"            && coverage.interior->land[source.frame.areaId]) {
            const auto &interior = *coverage.interior;
            const double step = source.worldScale / layout.scale;
            const int requiredClearance = std::max(2, static_cast<int>(std::ceil(step * 2 / 8)) + 1);
            for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
                auto *pixel = pixelAt(x, y);
                if (pixel[3] == 255 || distances[static_cast<size_t>(y) * width + x] > 1) continue;
                const double wx = source.worldX + ((x + 0.5) / layout.scale - r.refx) * source.worldScale;
                const double wy = source.worldY + ((y + 0.5) / layout.scale - r.refy) * source.worldScale;
                const int gx = static_cast<int>(std::floor(wx / 8)), gy = static_cast<int>(std::floor(wy / 8));
                if (gx < 0 || gy < 0 || gx >= interior.width || gy >= interior.height) continue;
                if (interior.clearance[static_cast<size_t>(gy) * interior.width + gx] < requiredClearance) continue;
                pixel[3] = 255;
"######], after: r######"            && coverage.interior->land[source.frame.areaId]) {
            const auto &interior = *coverage.interior;
            const double step = source.worldScale / layout.scale;
            const int requiredClearance = std::max(2, static_cast<int>(std::ceil(step * 2 / 8)) + 1);
            for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
                auto *pixel = pixelAt(x, y);
                // Coarse texels include transparent parts of the native outline.
                // Making them opaque expands every boundary into overlapping blocks.
                if (pixel[3] != 0 || step > 1.0 || layout.scale < decoded.density) continue;
                const int px = static_cast<int>(std::floor((r.x + (x + 0.5) / layout.scale) * decoded.density));
                const int py = static_cast<int>(std::floor((r.y + (y + 0.5) / layout.scale) * decoded.density));
                const auto opaque = [&](int nx, int ny) {
                    return nx >= r.x * decoded.density && nx < (r.x + r.w) * decoded.density &&
                        ny >= r.y * decoded.density && ny < (r.y + r.h) * decoded.density &&
                        nx >= 0 && nx < decoded.width && ny >= 0 && ny < decoded.height &&
                        decoded.pixels[(static_cast<size_t>(ny) * decoded.width + nx) * 4 + 3] == 255;
                };
                if (!(opaque(px - 1, py) && opaque(px + 1, py)) &&
                    !(opaque(px, py - 1) && opaque(px, py + 1))) continue;
                const double wx = source.worldX + ((x + 0.5) / layout.scale - r.refx) * source.worldScale;
                const double wy = source.worldY + ((y + 0.5) / layout.scale - r.refy) * source.worldScale;
                const int gx = static_cast<int>(std::floor(wx / 8)), gy = static_cast<int>(std::floor(wy / 8));
                if (gx < 0 || gy < 0 || gx >= interior.width || gy >= interior.height) continue;
                if (interior.clearance[static_cast<size_t>(gy) * interior.width + gx] < requiredClearance) continue;
                pixel[3] = 255;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r######"
std::string MapPreviewCacheKey(const std::vector<unsigned char> &source, int density, int edge,
                               bool cropBackground, const MapAtlasCoverage *coverage) {
    std::vector<unsigned char> bytes;
    // Source bytes and the complete layout already identify the result. APK
    // timestamps change on every update and needlessly invalidate every tile.
    Append(bytes, static_cast<std::uint32_t>(3));
    Append(bytes, Hash(source.data(), source.size()));
    Append(bytes, static_cast<std::uint64_t>(source.size()));
    Append(bytes, static_cast<std::int32_t>(density));
    Append(bytes, static_cast<std::int32_t>(edge));
    Append(bytes, static_cast<std::uint32_t>(cropBackground));
    Append(bytes, static_cast<std::uint32_t>(coverage ? coverage->maximumTextureEdge : 0));
"######], after: r######"
std::string MapPreviewCacheKey(const std::vector<unsigned char> &source, int density, int edge,
                               bool cropBackground, const MapAtlasCoverage *coverage) {
    std::vector<unsigned char> bytes;
    // Source bytes and the complete layout already identify the result. APK
    // timestamps change on every update and needlessly invalidate every tile.
    Append(bytes, static_cast<std::uint32_t>(4));
    Append(bytes, Hash(source.data(), source.size()));
    Append(bytes, static_cast<std::uint64_t>(source.size()));
    Append(bytes, static_cast<std::int32_t>(density));
    Append(bytes, static_cast<std::int32_t>(edge));
    Append(bytes, static_cast<std::uint32_t>(cropBackground));
    Append(bytes, static_cast<std::uint32_t>(coverage ? coverage->maximumTextureEdge : 0));
"###### },
    SourcePatch { path: "app/src/main/cpp/code/MapTilePreview.cpp", before: &[r######"        WriteNativeLog("MapStreaming", "Invalid preview tile dimensions: %s %ux%u", name, width, height);
        return nullptr;
    }
    const size_t blocksPerRow = (width + 3U) / 4U;
    const size_t encodedSize = blocksPerRow * ((height + 3U) / 4U) * 8U;
    if (encodedSize + 16U != encoded.size()) return nullptr;
    std::vector<unsigned char> pixels(static_cast<size_t>(edge) * edge * 4);
    unsigned char block[48];
    size_t previousBlock = encodedSize;
    for (int y = 0; y < edge; ++y) {
        const int sourceY = (6 * 2 * edge + (2 * y + 1) * 500) * density / (2 * edge);
        for (int x = 0; x < edge; ++x) {
"######], after: r######"        WriteNativeLog("MapStreaming", "Invalid preview tile dimensions: %s %ux%u", name, width, height);
        return nullptr;
    }
    const size_t blocksPerRow = (width + 3U) / 4U;
    const size_t encodedSize = blocksPerRow * ((height + 3U) / 4U) * 8U;
    if (encodedSize + 16U != encoded.size()) return nullptr;
    if (nativeEdge) *nativeEdge = std::max(width, height);
    std::vector<unsigned char> pixels(static_cast<size_t>(edge) * edge * 4);
    unsigned char block[48];
    size_t previousBlock = encodedSize;
    for (int y = 0; y < edge; ++y) {
        const int sourceY = (6 * 2 * edge + (2 * y + 1) * 500) * density / (2 * edge);
        for (int x = 0; x < edge; ++x) {
"###### },
];
