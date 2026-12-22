use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"static int UploadKey = 0, UploadEdge = 0;
static std::uint64_t UploadAreaStyleSignature = 0;
static std::uint64_t UploadBytes = 0;
static std::vector<MapAtlasFrame> UploadAreaFrames;
static bool DiscardNextDecode = false;
static float PrefetchX = 0, PrefetchY = 0;
static std::chrono::steady_clock::time_point CameraInteractionUntil{};

bool IsMapCameraInteracting() {
"#####],
        after: r#####"static int UploadKey = 0, UploadEdge = 0;
static std::uint64_t UploadAreaStyleSignature = 0;
static std::uint64_t UploadBytes = 0;
static std::vector<MapAtlasFrame> UploadAreaFrames;
static float PrefetchX = 0, PrefetchY = 0;
static std::chrono::steady_clock::time_point CameraInteractionUntil{};

bool IsMapCameraInteracting() {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"static std::atomic<bool> HighDefinitionMemoryPressure(false);
static std::atomic<std::uint64_t> MapResidentBytes(0);
static std::atomic<std::uint64_t> MapAffordableBytes(std::numeric_limits<std::uint64_t>::max());
static std::atomic<int> HealthyMemorySamples(0);
static std::atomic<std::uint64_t> MapWorkingBytes(0);
static std::uint64_t MapDecodeReservation = 0;
static std::uint64_t MapPreviewBytes = 0;
static std::shared_ptr<const MapInteriorCoverage> MapInterior;
static std::uint64_t NativeAreaBytes = 0, NativeBackgroundBytes = 0, LargestMapTextureBytes = 0;
static bool HighDefinitionViewReady = false;
static bool HighDefinitionLoadFailed = false;
static bool PreparingMapView = false;
static CScene *StreamedAreaScene;
static void TrimMapResidencyToBudget(CScene *scene, std::uint64_t budget, bool allowVisible = false);
static void UpdateMapResidentBytes();
static void RecountMapTextureProfile();

void ResetMapRenderView() {
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
}

static std::uint64_t HighDefinitionBudget() {

    int mib = std::max(96, std::min(1536, MapTotalMemoryMb.load(std::memory_order_relaxed) / 3));
    if (sizeof(void *) == 4) mib = std::min(mib, 384);
    if (HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) mib /= 2;
    return std::min(static_cast<std::uint64_t>(mib) * 1024 * 1024,
                    MapAffordableBytes.load(std::memory_order_relaxed));
}

static void UpdateMapWorkingBytes() {
    MapWorkingBytes.store(MapDecodeReservation + PendingMapUpload.CpuBytes() * 2, std::memory_order_relaxed);
}

static bool CanQueueMapDecode(int key, std::uint64_t incomingBytes) {
    if (MapWebpBusy() || (PendingMapUpload.Busy() && UploadKey == key)) return false;
    const std::uint64_t budget = HighDefinitionBudget();

    const std::uint64_t working = PendingMapUpload.CpuBytes() * 2 + incomingBytes * 2 + 32ULL * 1024 * 1024;
    if (working > budget) return false;
    if (MapResidentBytes.load(std::memory_order_relaxed) > budget - working)
        TrimMapResidencyToBudget(StreamedAreaScene, budget - working);
    return MapResidentBytes.load(std::memory_order_relaxed) <= budget - working;
}

static bool QueueStreamedWebp(const char *name, int edge, int key, std::uint64_t bytes, bool background = false,
                              std::shared_ptr<const MapAtlasCoverage> coverage = {}) {
    if (!CanQueueMapDecode(key, bytes) || !QueueMapWebp(name, edge, key, background, coverage)) return false;
    MapDecodeReservation = bytes * 2 + 32ULL * 1024 * 1024;
    UpdateMapWorkingBytes();
    return true;
}

"#####],
        after: r#####"static std::atomic<bool> HighDefinitionMemoryPressure(false);
static std::atomic<std::uint64_t> MapResidentBytes(0);
static std::atomic<std::uint64_t> MapAffordableBytes(std::numeric_limits<std::uint64_t>::max());
static std::atomic<int> HealthyMemorySamples(0);
static std::atomic<std::int64_t> MapPressureUntilMs(0);
static std::atomic<std::int64_t> MapNextPressureReductionMs(0);
static std::atomic<std::uint64_t> MapWorkingBytes(0);
static std::uint64_t MapDecodeReservation = 0;
static std::uint64_t MapPreviewBytes = 0;
static std::shared_ptr<const MapInteriorCoverage> MapInterior;
static std::uint64_t NativeAreaBytes = 0, NativeBackgroundBytes = 0, LargestMapTextureBytes = 0;
static bool HighDefinitionViewReady = false;
static bool HighDefinitionLoadFailed = false;
static bool PreparingMapView = false;
static std::uint64_t MapTextureProgress = 0, PreparationProgress = 0;
static int PreparationRecoveries = 0;
static std::chrono::steady_clock::time_point PreparationLastProgress{};
static CScene *StreamedAreaScene;
static void TrimMapResidencyToBudget(CScene *scene, std::uint64_t budget, bool allowVisible = false);
static void UpdateMapResidentBytes();
static void RecountMapTextureProfile();

void ResetMapRenderView() {
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    PreparationLastProgress = {};
    PreparationProgress = MapTextureProgress;
    PreparationRecoveries = 0;
}

static std::int64_t MapMemoryClockMs() {
    return std::chrono::duration_cast<std::chrono::milliseconds>(
        std::chrono::steady_clock::now().time_since_epoch()).count();
}

static std::uint64_t HighDefinitionBudget() {

    int mib = std::max(96, std::min(1536, MapTotalMemoryMb.load(std::memory_order_relaxed) / 3));
    if (sizeof(void *) == 4) mib = std::min(mib, 384);
    return std::min(static_cast<std::uint64_t>(mib) * 1024 * 1024,
                    MapAffordableBytes.load(std::memory_order_relaxed));
}

static void UpdateMapWorkingBytes() {
    MapWorkingBytes.store(MapDecodeReservation + PendingMapUpload.CpuBytes() * 2, std::memory_order_relaxed);
}

static void CancelMapTextureWork() {
    CancelMapWebp();
    if (!MapWebpBusy()) MapDecodeReservation = 0;
    PendingMapUpload.Reset();
    UploadAreaFrames.clear();
    UploadKey = UploadEdge = 0;
    UploadBytes = UploadAreaStyleSignature = 0;
    UpdateMapWorkingBytes();
}

static std::uint64_t MapDecodeWorkingBytes(std::uint64_t bytes) {
    return bytes * 2 + 32ULL * 1024 * 1024;
}

static bool CanQueueMapDecode(std::uint64_t incomingBytes) {
    if (MapWebpBusy() || PendingMapUpload.Busy()) return false;
    const std::uint64_t budget = HighDefinitionBudget();

    const std::uint64_t working = MapDecodeWorkingBytes(incomingBytes);
    if (working > budget) return false;
    if (MapResidentBytes.load(std::memory_order_relaxed) > budget - working)
        TrimMapResidencyToBudget(StreamedAreaScene, budget - working);
    return MapResidentBytes.load(std::memory_order_relaxed) <= budget - working;
}

static bool QueueStreamedWebp(const char *name, int edge, int key, std::uint64_t bytes, bool background = false,
                              std::shared_ptr<const MapAtlasCoverage> coverage = {}) {
    if (!CanQueueMapDecode(bytes) || !QueueMapWebp(name, edge, key, background, coverage)) return false;
    MapDecodeReservation = MapDecodeWorkingBytes(bytes);
    UpdateMapWorkingBytes();
    return true;
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    if (lowMemory || headroom <= 0) {
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
        HighDefinitionMemoryPressure.store(true, std::memory_order_relaxed);
        MapTrimRequests.fetch_or(BACKGROUND_TRIM_REQUEST | AREA_ATLAS_TRIM_REQUEST, std::memory_order_relaxed);
    } else if (headroom >= 128) {
        if (HealthyMemorySamples.fetch_add(1, std::memory_order_relaxed) >= 2) {
            HighDefinitionMemoryPressure.store(false, std::memory_order_relaxed);
            if (affordable > previous)
                MapAffordableBytes.store(std::min<std::uint64_t>(affordable, previous + 64ULL * 1024 * 1024), std::memory_order_relaxed);
"#####],
        after: r#####"    if (lowMemory || headroom <= 0) {
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
        HighDefinitionMemoryPressure.store(true, std::memory_order_relaxed);
        MapTrimRequests.fetch_or(BACKGROUND_TRIM_REQUEST | AREA_ATLAS_TRIM_REQUEST, std::memory_order_relaxed);
    } else if (headroom >= 128 && MapMemoryClockMs() >= MapPressureUntilMs.load(std::memory_order_relaxed)) {
        if (HealthyMemorySamples.fetch_add(1, std::memory_order_relaxed) >= 2) {
            HighDefinitionMemoryPressure.store(false, std::memory_order_relaxed);
            if (affordable > previous)
                MapAffordableBytes.store(std::min<std::uint64_t>(affordable, previous + 64ULL * 1024 * 1024), std::memory_order_relaxed);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    int backgroundPadding;
    int areaAtlasPadding;
};

static MapCachePolicy CurrentMapCachePolicy() {
    const std::uint64_t budget = HighDefinitionBudget();
    const std::uint64_t workspace = std::min<std::uint64_t>(budget / 3, LargestMapTextureBytes * 3 + 32ULL * 1024 * 1024);
    const std::uint64_t detail = budget > MapPreviewBytes + workspace ? budget - MapPreviewBytes - workspace : 0;
    const std::uint64_t total = NativeBackgroundBytes + NativeAreaBytes;
    const std::uint64_t background = total ? detail * NativeBackgroundBytes / total : detail * 2 / 5;
    return {background, detail - background, 4, 3, 8, 4};
}

static float PreloadMargin(const CCamera &camera) {
    if (HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) return 0;
    return std::max(500.0f, std::min(2000.0f,
"#####],
        after: r#####"    int backgroundPadding;
    int areaAtlasPadding;
};

static MapCachePolicy CurrentMapCachePolicy();

static float PreloadMargin(const CCamera &camera) {
    if (HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) return 0;
    return std::max(500.0f, std::min(2000.0f,
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"}

void RequestMapMemoryTrim(int level) {
    if (level <= 0) return;
    if (level == 10 || level == 15 || level >= 60) {
        const std::uint64_t reduced = HighDefinitionBudget() * 3 / 4;
        MapAffordableBytes.store(std::min(MapAffordableBytes.load(std::memory_order_relaxed), reduced),
                                 std::memory_order_relaxed);
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
        HighDefinitionMemoryPressure.store(true, std::memory_order_relaxed);
    }
    MapTrimRequests.fetch_or(BACKGROUND_TRIM_REQUEST | AREA_ATLAS_TRIM_REQUEST, std::memory_order_relaxed);
"#####],
        after: r#####"}

void RequestMapMemoryTrim(int level) {
    if (level <= 0) return;
    if (level == 10 || level == 15) {
        const auto now = MapMemoryClockMs();
        auto next = MapNextPressureReductionMs.load(std::memory_order_relaxed);
        if (now >= next && MapNextPressureReductionMs.compare_exchange_strong(next, now + 2000)) {
            const std::uint64_t reduced = HighDefinitionBudget() * 3 / 4;
            MapAffordableBytes.store(std::min(MapAffordableBytes.load(std::memory_order_relaxed), reduced),
                                     std::memory_order_relaxed);
        }
        MapPressureUntilMs.store(now + 5000, std::memory_order_relaxed);
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
        HighDefinitionMemoryPressure.store(true, std::memory_order_relaxed);
    }
    MapTrimRequests.fetch_or(BACKGROUND_TRIM_REQUEST | AREA_ATLAS_TRIM_REQUEST, std::memory_order_relaxed);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    if (BackgroundLoadsRemaining > 0) --BackgroundLoadsRemaining;
    if (BackgroundPreviewImages[index] != nullptr) {
        const std::uint64_t edge = std::min(BackgroundNativeEdges[index], BackgroundDesiredEdge);
        const auto workingBytes = std::max(edge * edge * 4, BackgroundMinimumDecodeBytes[index]);
        if (!CanQueueMapDecode(-index - 1, workingBytes)) return false;
        char name[32];
        snprintf(name, sizeof(name), "map%d_%d.webp", ExtendedBackgroundMapId, index + 1);
        if (QueueStreamedWebp(name, BackgroundDesiredEdge, -index - 1, workingBytes, true)) {
            ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
"#####],
        after: r#####"    if (BackgroundLoadsRemaining > 0) --BackgroundLoadsRemaining;
    if (BackgroundPreviewImages[index] != nullptr) {
        const std::uint64_t edge = std::min(BackgroundNativeEdges[index], BackgroundDesiredEdge);
        const auto workingBytes = std::max(edge * edge * 4, BackgroundMinimumDecodeBytes[index]);
        if (!CanQueueMapDecode(workingBytes)) return false;
        char name[32];
        snprintf(name, sizeof(name), "map%d_%d.webp", ExtendedBackgroundMapId, index + 1);
        if (QueueStreamedWebp(name, BackgroundDesiredEdge, -index - 1, workingBytes, true)) {
            ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    this->boxImage[2] = nullptr;
}

CBackground::~CBackground() {
    CancelMapWebp();
    MapDecodeReservation = 0;
    PendingMapUpload.Reset();
    UpdateMapWorkingBytes();
    ecGraphics::Instance()->Flush();
    int i;
    for (i = 0; i < 3; i++) {

"#####],
        after: r#####"    this->boxImage[2] = nullptr;
}

CBackground::~CBackground() {
    CancelMapTextureWork();
    ecGraphics::Instance()->Flush();
    int i;
    for (i = 0; i < 3; i++) {

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    BackgroundActive.assign(background->mapCount, 0);
    BackgroundVisible.assign(background->mapCount, 0);
    VisibleBackgroundTiles.clear();
    MarkBackgroundView(background, camera, camera ? RequiredMapMargin(*camera) : 0.0f, true);
    if (highDefinition && !pressure && !PreparingMapView) {

        for (int i = 0; i < background->mapCount; ++i) BackgroundActive[i] = ExtendedBackgroundEligible[i];
    } else if (camera) MarkBackgroundView(background, camera, PreloadMargin(*camera), false);
    const int previousEdge = BackgroundDesiredEdge;
    BackgroundDesiredEdge = highDefinition ? 4096 : BackgroundPreviewEdge;
    const float projected = camera ? 512 * camera->scale * g_contenscalefactor * 1.25f : 1024;
    if (!highDefinition) {
"#####],
        after: r#####"    BackgroundActive.assign(background->mapCount, 0);
    BackgroundVisible.assign(background->mapCount, 0);
    VisibleBackgroundTiles.clear();
    MarkBackgroundView(background, camera, camera ? RequiredMapMargin(*camera) : 0.0f, true);
    if (camera && !PreparingMapView) MarkBackgroundView(background, camera, PreloadMargin(*camera), false);
    const int previousEdge = BackgroundDesiredEdge;
    BackgroundDesiredEdge = highDefinition ? 4096 : BackgroundPreviewEdge;
    const float projected = camera ? 512 * camera->scale * g_contenscalefactor * 1.25f : 1024;
    if (!highDefinition) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"        std::uint64_t bytes = 0;
        for (int i : VisibleBackgroundTiles) bytes += bytesAtEdge(i, BackgroundDesiredEdge);
        return bytes;
    };
    while (BackgroundDesiredEdge > BackgroundPreviewEdge && visibleDemand() > policy.backgroundBudgetBytes)
        BackgroundDesiredEdge /= 2;
    std::uint64_t loadedBytes = 0, missingBytes = 0;
    for (int i = 0; i < background->mapCount; ++i) {
        if (BackgroundVisible[i]) ExtendedBackgroundLastUsed[i] = ExtendedBackgroundFrame;

        if (ExtendedBackgroundImage[i] && BackgroundPreviewImages[i] &&
                ((trimRequested && !BackgroundVisible[i]) ||
                 (pressure && BackgroundDetailEdges[i] > BackgroundDesiredEdge)))
            ReleaseExtendedBackgroundTile(i);
        loadedBytes += BackgroundTextureBytes(i);
        if (BackgroundVisible[i] && BackgroundDesiredEdge > BackgroundPreviewEdge) {
            const std::uint64_t desired = bytesAtEdge(i, BackgroundDesiredEdge);
"#####],
        after: r#####"        std::uint64_t bytes = 0;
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
        loadedBytes += BackgroundTextureBytes(i);
        if (BackgroundVisible[i] && BackgroundDesiredEdge > BackgroundPreviewEdge) {
            const std::uint64_t desired = bytesAtEdge(i, BackgroundDesiredEdge);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"void ReleaseStreamedAreaImages(CScene *scene) {
    if (scene == nullptr || scene != StreamedAreaScene) return;
    ResetMapRenderView();
    ReleaseMapFlagRegions();
    CancelMapWebp();
    MapDecodeReservation = 0;
    PendingMapUpload.Reset();
    UpdateMapWorkingBytes();
    DiscardNextDecode = false;
    AreaSpatialIndex.Clear();
    VisibleAreaIds.clear();
    PreloadAreaIds.clear();
    StreamedAreaPreload.clear();
    ecGraphics::Instance()->Flush();
    for (int index = 0; index < static_cast<int>(StreamedAreaAtlases.size()); index++) {
        StreamedAreaAtlas &atlas = StreamedAreaAtlases[index];
        if (scene->zoneImage != nullptr) {
"#####],
        after: r#####"void ReleaseStreamedAreaImages(CScene *scene) {
    if (scene == nullptr || scene != StreamedAreaScene) return;
    ResetMapRenderView();
    ReleaseMapFlagRegions();
    CancelMapTextureWork();
    AreaSpatialIndex.Clear();
    VisibleAreaIds.clear();
    PreloadAreaIds.clear();
    StreamedAreaPreload.clear();
    StreamedAreaRequired.clear();
    ecGraphics::Instance()->Flush();
    for (int index = 0; index < static_cast<int>(StreamedAreaAtlases.size()); index++) {
        StreamedAreaAtlas &atlas = StreamedAreaAtlases[index];
        if (scene->zoneImage != nullptr) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    };
    for (int id : VisibleAreaIds) requireArea(id);
    if (scene->areaSelected) requireArea(scene->areaSelected->id);
    for (int id : scene->fightFlashAreaId) requireArea(id);
    if (highDefinition && !PreparingMapView && !HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) {
        std::fill(StreamedAreaPreload.begin(), StreamedAreaPreload.end(), 1);
    } else {
        QueryCameraAreaIds(scene, PreloadMargin(scene->camera), PreloadAreaIds);
        for (int id : PreloadAreaIds) {
            const int index = StreamedAreaAtlasById[id];
            if (index >= 0) StreamedAreaPreload[index] = 1;
"#####],
        after: r#####"    };
    for (int id : VisibleAreaIds) requireArea(id);
    if (scene->areaSelected) requireArea(scene->areaSelected->id);
    for (int id : scene->fightFlashAreaId) requireArea(id);
    if (!PreparingMapView) {
        QueryCameraAreaIds(scene, PreloadMargin(scene->camera), PreloadAreaIds);
        for (int id : PreloadAreaIds) {
            const int index = StreamedAreaAtlasById[id];
            if (index >= 0) StreamedAreaPreload[index] = 1;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"        BackgroundActive.assign(scene->background->mapCount, 0);
        BackgroundVisible.assign(scene->background->mapCount, 0);
        VisibleBackgroundTiles.clear();
        MarkBackgroundView(scene->background, &scene->camera, RequiredMapMargin(scene->camera), true);
        if (highDefinition && !PreparingMapView && !HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) {
            for (int i = 0; i < scene->background->mapCount; ++i) BackgroundActive[i] = ExtendedBackgroundEligible[i];
        } else MarkBackgroundView(scene->background, &scene->camera, PreloadMargin(scene->camera), false);
    }
}

static std::uint64_t AreaDecodeBytesAtEdge(const StreamedAreaAtlas &atlas, int edge) {
"#####],
        after: r#####"        BackgroundActive.assign(scene->background->mapCount, 0);
        BackgroundVisible.assign(scene->background->mapCount, 0);
        VisibleBackgroundTiles.clear();
        MarkBackgroundView(scene->background, &scene->camera, RequiredMapMargin(scene->camera), true);
        if (!PreparingMapView) MarkBackgroundView(scene->background, &scene->camera, PreloadMargin(scene->camera), false);
    }
}

static std::uint64_t AreaDecodeBytesAtEdge(const StreamedAreaAtlas &atlas, int edge) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"static std::uint64_t AreaBytesAtEdge(const StreamedAreaAtlas &atlas, int edge) {
    if (!atlas.preview || edge <= atlas.previewEdge) return 0;
    for (const auto &level : atlas.levelBytes) if (level.first >= edge) return level.second;
    return AreaDecodeBytesAtEdge(atlas, edge);
}

static void PrepareAreaDetailEdges(CScene *scene, bool highDefinition, std::uint64_t budget) {
    std::uint64_t projectedBytes = 0;
"#####],
        after: r#####"static std::uint64_t AreaBytesAtEdge(const StreamedAreaAtlas &atlas, int edge) {
    if (!atlas.preview || edge <= atlas.previewEdge) return 0;
    for (const auto &level : atlas.levelBytes) if (level.first >= edge) return level.second;
    return AreaDecodeBytesAtEdge(atlas, edge);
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
}

static void PrepareAreaDetailEdges(CScene *scene, bool highDefinition, std::uint64_t budget) {
    std::uint64_t projectedBytes = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"        projectedBytes = 0;
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            auto &atlas = StreamedAreaAtlases[i];
            if (!atlas.preview || !StreamedAreaRequired[i]) continue;
            if (atlas.desiredEdge > atlas.previewEdge) {
                atlas.desiredEdge = std::max(atlas.previewEdge, atlas.desiredEdge / 2);
                reduced = true;
            }
            projectedBytes += AreaBytesAtEdge(atlas, atlas.desiredEdge);
        }
"#####],
        after: r#####"        projectedBytes = 0;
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"
void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
    MAP_TIMING_SCOPE("map-streaming");
    if (!scene || scene != StreamedAreaScene || !scene->zoneImage) return;
    HighDefinitionLoadFailed = false;
    const bool highDefinition = IsMapHighDefinitionEnabled();
    static float previousX = 0, previousY = 0, previousScale = 0;
    const float x = scene->camera.centerPos[0], y = scene->camera.centerPos[1];
"#####],
        after: r#####"
void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
    MAP_TIMING_SCOPE("map-streaming");
    if (!scene || scene != StreamedAreaScene || !scene->zoneImage) return;
    if (!MapWebpBusy()) MapDecodeReservation = 0;
    HighDefinitionLoadFailed = false;
    const bool highDefinition = IsMapHighDefinitionEnabled();
    static float previousX = 0, previousY = 0, previousScale = 0;
    const float x = scene->camera.centerPos[0], y = scene->camera.centerPos[1];
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    const MapCachePolicy policy = CurrentMapCachePolicy();
    PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    const auto usefulRequest = [](int key, int edge) {
        if (key >= 0) return key < static_cast<int>(StreamedAreaAtlases.size())
            && edge >= StreamedAreaAtlases[key].desiredEdge
            && (StreamedAreaRequired[key] || StreamedAreaPreload[key]);
        const int i = -key - 1;
        return i < static_cast<int>(BackgroundActive.size()) && BackgroundActive[i];
    };
    const auto clearAttempt = [](int key) {
        if (key >= 0 && key < static_cast<int>(StreamedAreaAtlases.size())) StreamedAreaAtlases[key].lastLoadAttempt = 0;
        else if (key < 0 && -key - 1 < static_cast<int>(ExtendedBackgroundLastAttempt.size()))
            ExtendedBackgroundLastAttempt[-key - 1] = 0;
    };
    if (trimRequested && pressure) {
        DiscardNextDecode = MapWebpBusy();
        if (PendingMapUpload.Busy()) clearAttempt(UploadKey);
        PendingMapUpload.Reset();
    }
    if (PendingMapUpload.Busy() && (!usefulRequest(UploadKey, UploadEdge)
            || (UploadKey >= 0 && UploadAreaStyleSignature != StreamedAreaAtlases[UploadKey].styleSignature))) {
        PendingMapUpload.Reset();
        clearAttempt(UploadKey);
"#####],
        after: r#####"    const MapCachePolicy policy = CurrentMapCachePolicy();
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
    if (PendingMapUpload.Busy() && (!usefulRequest(UploadKey, UploadEdge)
            || (UploadKey >= 0 && UploadAreaStyleSignature != StreamedAreaAtlases[UploadKey].styleSignature))) {
        PendingMapUpload.Reset();
        clearAttempt(UploadKey);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"        clearAttempt(UploadKey);
        PendingMapUpload.Reset();
        UpdateMapWorkingBytes();
    }
    if (MapDecodeReservation > budget) DiscardNextDecode = MapWebpBusy();
    std::uint64_t working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, true);
    int completedKey = 0, completedEdge = 0;
    DecodedMapTexture decoded;
    const bool stackAnimating = IsArmyStackPresentationActive();
    if (!stackAnimating && !PendingMapUpload.Busy() && TakeMapWebp(completedKey, completedEdge, decoded)) {
        MapDecodeReservation = 0;
        if (DiscardNextDecode || !usefulRequest(completedKey, completedEdge)) {
            DiscardNextDecode = false;
            clearAttempt(completedKey);
            decoded = DecodedMapTexture{};
        } else if (decoded.pixels.empty()) {

"#####],
        after: r#####"        clearAttempt(UploadKey);
        PendingMapUpload.Reset();
        UpdateMapWorkingBytes();
    }
    if (MapDecodeReservation > budget) CancelMapWebp();
    std::uint64_t working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    int completedKey = 0, completedEdge = 0;
    DecodedMapTexture decoded;
    const bool stackAnimating = !preparing && IsArmyStackPresentationActive();
    if (!stackAnimating && !PendingMapUpload.Busy() && TakeMapWebp(completedKey, completedEdge, decoded)) {
        MapDecodeReservation = 0;
        if (!usefulRequest(completedKey, completedEdge)) {
            clearAttempt(completedKey);
            decoded = DecodedMapTexture{};
        } else if (decoded.pixels.empty()) {

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    }
    ecTexture *completedTexture = nullptr;
    if (!stackAnimating && PendingMapUpload.Busy() && PendingMapUpload.Step(completedTexture, IsMapCameraInteracting())) {
        if (!completedTexture) {
            RequestMapMemoryTrim(15);
            WriteNativeLog("MapStreaming", "Upload failed key=%d edge=%d", UploadKey, UploadEdge);
        } else if (usefulRequest(UploadKey, UploadEdge)) {
            if (UploadKey >= 0) {
                auto &atlas = StreamedAreaAtlases[UploadKey];
                ecTexture *old = atlas.detail;
                BindAreaAtlasImages(scene, UploadAreaFrames, completedTexture);
                atlas.detail = completedTexture; atlas.detailEdge = UploadEdge; atlas.detailBytes = UploadBytes;
                atlas.lastLoadAttempt = 0;
                completedTexture = nullptr;
                if (old) ecGraphics::Instance()->FreeTexture(old);
            } else {
"#####],
        after: r#####"    }
    ecTexture *completedTexture = nullptr;
    if (!stackAnimating && PendingMapUpload.Busy() && PendingMapUpload.Step(completedTexture, IsMapCameraInteracting())) {
        if (!completedTexture) {
            WriteNativeLog("MapStreaming", "Upload failed key=%d edge=%d", UploadKey, UploadEdge);
        } else if (usefulRequest(UploadKey, UploadEdge)) {
            if (UploadKey >= 0) {
                auto &atlas = StreamedAreaAtlases[UploadKey];
                ecTexture *old = atlas.detail;
                BindAreaAtlasImages(scene, UploadAreaFrames, completedTexture);
                atlas.detail = completedTexture; atlas.detailEdge = UploadEdge; atlas.detailBytes = UploadBytes;
                if (StreamedAreaRequired[UploadKey]) ++MapTextureProgress;
                atlas.lastLoadAttempt = 0;
                completedTexture = nullptr;
                if (old) ecGraphics::Instance()->FreeTexture(old);
            } else {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"                ReleaseExtendedBackgroundTile(i);
                ExtendedBackgroundTexture[i] = completedTexture;
                ExtendedBackgroundImage[i] = new (std::nothrow) ecImage(completedTexture, 0, 0, completedTexture->w, completedTexture->h);
                completedTexture = nullptr;
                if (ExtendedBackgroundImage[i]) { BackgroundDetailEdges[i] = UploadEdge; BackgroundDetailBytes[i] = UploadBytes; }
                else { ReleaseExtendedBackgroundTile(i); RequestMapMemoryTrim(15); }
            }
        }
        if (completedTexture) ecGraphics::Instance()->FreeTexture(completedTexture);
"#####],
        after: r#####"                ReleaseExtendedBackgroundTile(i);
                ExtendedBackgroundTexture[i] = completedTexture;
                ExtendedBackgroundImage[i] = new (std::nothrow) ecImage(completedTexture, 0, 0, completedTexture->w, completedTexture->h);
                completedTexture = nullptr;
                if (ExtendedBackgroundImage[i]) {
                    BackgroundDetailEdges[i] = UploadEdge; BackgroundDetailBytes[i] = UploadBytes;
                    if (BackgroundVisible[i]) ++MapTextureProgress;
                }
                else { ReleaseExtendedBackgroundTile(i); RequestMapMemoryTrim(15); }
            }
        }
        if (completedTexture) ecGraphics::Instance()->FreeTexture(completedTexture);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    std::uint64_t detailBytes = 0, missingAreaBytes = 0;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (required[i]) atlas.lastUsed = StreamedAreaFrame;
        if (atlas.detail && ((trimRequested && !required[i]) ||
                (pressure && atlas.detailEdge > atlas.desiredEdge))) ReleaseAreaDetail(scene, atlas);
        detailBytes += atlas.detailBytes + (atlas.resource ? atlas.estimatedBytes : 0);
        const std::uint64_t wanted = AreaBytesAtEdge(atlas, atlas.desiredEdge);
        if (required[i] && wanted > atlas.detailBytes) missingAreaBytes += wanted - atlas.detailBytes;
    }
"#####],
        after: r#####"    std::uint64_t detailBytes = 0, missingAreaBytes = 0;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (required[i]) atlas.lastUsed = StreamedAreaFrame;
        if (atlas.detail && trimRequested && !required[i]) ReleaseAreaDetail(scene, atlas);
        detailBytes += atlas.detailBytes + (atlas.resource ? atlas.estimatedBytes : 0);
        const std::uint64_t wanted = AreaBytesAtEdge(atlas, atlas.desiredEdge);
        if (required[i] && wanted > atlas.detailBytes) missingAreaBytes += wanted - atlas.detailBytes;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"        PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    }
    UpdateMapResidentBytes();
    working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, true);
    HighDefinitionViewReady = !missingBackground && !HighDefinitionLoadFailed;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (required[i] && (atlas.preview ? atlas.desiredEdge > atlas.previewEdge && atlas.detailEdge < atlas.desiredEdge : !atlas.resource))
"#####],
        after: r#####"        PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    }
    UpdateMapResidentBytes();
    working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if ((!ExtendedBackgroundImage[i] && (!BackgroundPreviewImages[i] || BackgroundDesiredEdge > BackgroundPreviewEdge))
                || (BackgroundDetailEdges[i] != 0
                && BackgroundDetailEdges[i] < BackgroundDesiredEdge)) missingBackground = true;
    HighDefinitionViewReady = !missingBackground && !HighDefinitionLoadFailed;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (required[i] && (atlas.preview ? atlas.desiredEdge > atlas.previewEdge && atlas.detailEdge < atlas.desiredEdge : !atlas.resource))
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    return true;
}

void CancelMapPreparation(CScene *scene) {
    CancelMapWebp();
    MapDecodeReservation = 0;
    PendingMapUpload.Reset();
    UpdateMapWorkingBytes();
    if (scene != StreamedAreaScene) return;
    ResetMapRenderView();
    for (size_t index = 0; index < ExtendedBackgroundLastUsed.size(); ++index) ReleaseExtendedBackgroundTile(index);
    for (int index = 0; index < static_cast<int>(StreamedAreaAtlases.size()); ++index) {
        ReleaseAreaDetail(scene, StreamedAreaAtlases[index]);
"#####],
        after: r#####"    return true;
}

void CancelMapPreparation(CScene *scene) {
    if (scene != StreamedAreaScene) return;
    CancelMapTextureWork();
    ResetMapRenderView();
    for (size_t index = 0; index < ExtendedBackgroundLastUsed.size(); ++index) ReleaseExtendedBackgroundTile(index);
    for (int index = 0; index < static_cast<int>(StreamedAreaAtlases.size()); ++index) {
        ReleaseAreaDetail(scene, StreamedAreaAtlases[index]);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"    PreparingMapView = true;
    UpdateVisibleAreaImages(scene, true);
    PreparingMapView = false;
    if (HighDefinitionLoadFailed) return MapPreparationStatus::Failed;

    return HighDefinitionViewReady ? MapPreparationStatus::Ready : MapPreparationStatus::Loading;
}

static std::shared_ptr<const MapInteriorCoverage> PrepareMapInteriorCoverage(CScene *scene, int mapId) {
    auto result = std::make_shared<MapInteriorCoverage>();
"#####],
        after: r#####"    PreparingMapView = true;
    UpdateVisibleAreaImages(scene, true);
    PreparingMapView = false;
    if (HighDefinitionLoadFailed) return MapPreparationStatus::Failed;
    if (HighDefinitionViewReady) return MapPreparationStatus::Ready;
    const auto now = std::chrono::steady_clock::now();
    if (PreparationLastProgress == std::chrono::steady_clock::time_point{} || PreparationProgress != MapTextureProgress) {
        PreparationLastProgress = now;
        PreparationProgress = MapTextureProgress;
    }
    if (now - PreparationLastProgress < std::chrono::seconds(10)) return MapPreparationStatus::Loading;
    WriteNativeLog("MapStreaming", "preparation stalled recovery=%d budgetMiB=%llu residentMiB=%llu workingMiB=%llu decode=%d upload=%d",
        PreparationRecoveries, static_cast<unsigned long long>(HighDefinitionBudget() / 1024 / 1024),
        static_cast<unsigned long long>(MapResidentBytes.load() / 1024 / 1024),
        static_cast<unsigned long long>(MapWorkingBytes.load() / 1024 / 1024), MapWebpBusy(), PendingMapUpload.Busy());
    if (PreparationRecoveries++ >= 2) return MapPreparationStatus::Failed;
    CancelMapTextureWork();
    for (int i : VisibleBackgroundTiles) ExtendedBackgroundLastAttempt[i] = 0;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i)
        if (StreamedAreaRequired[i]) StreamedAreaAtlases[i].lastLoadAttempt = 0;
    PreparationLastProgress = now;
    return MapPreparationStatus::Loading;
}

static std::shared_ptr<const MapInteriorCoverage> PrepareMapInteriorCoverage(CScene *scene, int mapId) {
    auto result = std::make_shared<MapInteriorCoverage>();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"#include "MapPreviewCache.h"
#include "../third_party/webp/decode.h"

#include <algorithm>
#include <chrono>
#include <dlfcn.h>
#include <future>
#include <memory>
"#####],
        after: r#####"#include "MapPreviewCache.h"
#include "../third_party/webp/decode.h"

#include <algorithm>
#include <atomic>
#include <chrono>
#include <dlfcn.h>
#include <future>
#include <memory>
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"    return result;
}

std::future<DecodedMapTexture> pending;
bool pendingFailure = false;
int pendingKey = 0, pendingEdge = 0;
}

"#####],
        after: r#####"    return result;
}

std::future<DecodedMapTexture> pending;
std::shared_ptr<std::atomic<bool>> pendingCancellation;
bool pendingFailure = false;
int pendingKey = 0, pendingEdge = 0;
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"        return false;
    }
}

bool MapWebpBusy() { return pending.valid() || pendingFailure; }

bool QueueMapWebp(const char *name, int edge, int key, bool cropBackground,
                  std::shared_ptr<const MapAtlasCoverage> coverage) {
    if (MapWebpBusy()) return false;
"#####],
        after: r#####"        return false;
    }
}

bool MapWebpBusy() {
    if (pending.valid() && pendingCancellation && pendingCancellation->load()
            && pending.wait_for(std::chrono::seconds(0)) == std::future_status::ready) {
        pending.get();
        pendingCancellation.reset();
    }
    return pending.valid() || pendingFailure;
}

bool QueueMapWebp(const char *name, int edge, int key, bool cropBackground,
                  std::shared_ptr<const MapAtlasCoverage> coverage) {
    if (MapWebpBusy()) return false;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"    try {
        const auto resolved = ResolveSource(name);
        if (resolved.path.empty()) return false;

        pending = std::async(std::launch::async, [resolved, edge, cropBackground, coverage] {
#if defined(__ANDROID__)

            setpriority(PRIO_PROCESS, 0, 5);
#endif
            try {
                auto source = ReadSource(resolved);
                auto result = source ? DecodeSource(*source, coverage ? 0 : edge, cropBackground) : DecodedMapTexture{};
                source.reset();
                if (coverage && !result.pixels.empty()) {
                    result.minimumDecodeBytes = std::max<std::uint64_t>(result.minimumDecodeBytes, result.pixels.size());
                    PrepareMapAtlas(*coverage, result, edge);
                }
                return result;
            }
            catch (const std::bad_alloc &) {
                RequestMapMemoryTrim(15);
                WriteNativeLog("MapStreaming", "decode allocation failed");
                return DecodedMapTexture{};
            }
        });
"#####],
        after: r#####"    try {
        const auto resolved = ResolveSource(name);
        if (resolved.path.empty()) return false;

        const auto cancelled = std::make_shared<std::atomic<bool>>(false);
        pendingCancellation = cancelled;
        pending = std::async(std::launch::async, [resolved, edge, cropBackground, coverage, cancelled] {
#if defined(__ANDROID__)

            setpriority(PRIO_PROCESS, 0, 5);
#endif
            try {
                if (cancelled->load()) return DecodedMapTexture{};
                auto source = ReadSource(resolved);
                if (cancelled->load()) return DecodedMapTexture{};
                auto result = source ? DecodeSource(*source, coverage ? 0 : edge, cropBackground) : DecodedMapTexture{};
                source.reset();
                if (cancelled->load()) return DecodedMapTexture{};
                if (coverage && !result.pixels.empty()) {
                    result.minimumDecodeBytes = std::max<std::uint64_t>(result.minimumDecodeBytes, result.pixels.size());
                    PrepareMapAtlas(*coverage, result, edge);
                }
                return cancelled->load() ? DecodedMapTexture{} : std::move(result);
            }
            catch (const std::bad_alloc &) {
                if (!cancelled->load()) RequestMapMemoryTrim(15);
                WriteNativeLog("MapStreaming", "decode allocation failed");
                return DecodedMapTexture{};
            }
        });
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"    return true;
}

bool TakeMapWebp(int &key, int &edge, DecodedMapTexture &result) {
    if (pendingFailure) {
        pendingFailure = false;
        key = pendingKey;
        edge = pendingEdge;
"#####],
        after: r#####"    return true;
}

bool TakeMapWebp(int &key, int &edge, DecodedMapTexture &result) {
    if (!MapWebpBusy()) return false;
    if (pendingFailure) {
        pendingFailure = false;
        key = pendingKey;
        edge = pendingEdge;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"    if (!pending.valid() || pending.wait_for(std::chrono::seconds(0)) != std::future_status::ready) return false;
    key = pendingKey;
    edge = pendingEdge;
    result = pending.get();
    return true;
}

void CancelMapWebp() {
    pendingFailure = false;

    if (pending.valid()) { pending.wait(); pending.get(); }
}

ecTexture *AllocateMapTexture(const DecodedMapTexture &decoded, const unsigned char *pixels) {
    if (decoded.pixels.empty()) return nullptr;
    TextureUploadScope upload;
    if (glGetError() != GL_NO_ERROR) return nullptr;
    GLuint handle = 0;
    glGenTextures(1, &handle);
    if (!handle) return nullptr;
    glBindTexture(GL_TEXTURE_2D, handle);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, decoded.frames.empty() ? GL_LINEAR : GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, decoded.width, decoded.height, 0, GL_RGBA,
                 GL_UNSIGNED_BYTE, pixels);
    if (glGetError() != GL_NO_ERROR) { glDeleteTextures(1, &handle); return nullptr; }
    ecTexture *texture = new (std::nothrow) ecTexture{};
    if (!texture) { glDeleteTextures(1, &handle); return nullptr; }
    texture->refCount = 1;

    texture->w = decoded.sourceWidth / decoded.density;
    texture->h = decoded.sourceHeight / decoded.density;
"#####],
        after: r#####"    if (!pending.valid() || pending.wait_for(std::chrono::seconds(0)) != std::future_status::ready) return false;
    key = pendingKey;
    edge = pendingEdge;
    result = pending.get();
    pendingCancellation.reset();
    return true;
}

void CancelMapWebp() {
    pendingFailure = false;
    if (pendingCancellation) pendingCancellation->store(true);
    MapWebpBusy();
}

static void ReportMapTextureError(const char *operation, GLenum error) {
    WriteNativeLog("MapStreaming", "texture %s failed gl=0x%x", operation, static_cast<unsigned int>(error));
    if (error == GL_OUT_OF_MEMORY) RequestMapMemoryTrim(15);
}

static bool ClearPrecedingTextureErrors() {
    for (int i = 0; i < 16; ++i) {
        const GLenum previous = glGetError();
        if (previous == GL_NO_ERROR) return true;
        WriteNativeLog("MapStreaming", "preceding draw error gl=0x%x before texture allocation",
                       static_cast<unsigned int>(previous));
    }
    return false;
}

ecTexture *AllocateMapTexture(const DecodedMapTexture &decoded, const unsigned char *pixels) {
    if (decoded.pixels.empty()) return nullptr;
    TextureUploadScope upload;
    if (!ClearPrecedingTextureErrors()) return nullptr;
    GLuint handle = 0;
    glGenTextures(1, &handle);
    if (!handle) { ReportMapTextureError("create", glGetError()); return nullptr; }
    glBindTexture(GL_TEXTURE_2D, handle);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, decoded.frames.empty() ? GL_LINEAR : GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, decoded.width, decoded.height, 0, GL_RGBA,
                 GL_UNSIGNED_BYTE, pixels);
    const GLenum error = glGetError();
    if (error != GL_NO_ERROR) {
        glDeleteTextures(1, &handle);
        ReportMapTextureError("allocate", error);
        return nullptr;
    }
    ecTexture *texture = new (std::nothrow) ecTexture{};
    if (!texture) { glDeleteTextures(1, &handle); RequestMapMemoryTrim(15); return nullptr; }
    texture->refCount = 1;

    texture->w = decoded.sourceWidth / decoded.density;
    texture->h = decoded.sourceHeight / decoded.density;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"        if (!texture) { Reset(); return true; }
        if (elapsedMs() >= budgetMs) return false;
    }
    TextureUploadScope upload;
    glBindTexture(GL_TEXTURE_2D, texture->handle);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    const std::size_t stride = static_cast<std::size_t>(decoded.width) * 4;
    std::size_t transferred = 0;
"#####],
        after: r#####"        if (!texture) { Reset(); return true; }
        if (elapsedMs() >= budgetMs) return false;
    }
    TextureUploadScope upload;
    if (!ClearPrecedingTextureErrors()) { Reset(); return true; }
    glBindTexture(GL_TEXTURE_2D, texture->handle);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    const std::size_t stride = static_cast<std::size_t>(decoded.width) * 4;
    std::size_t transferred = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.cpp",
        before: &[r#####"        const int rows = std::min(decoded.height - row, std::max(1, static_cast<int>(batchBytes / stride)));
        const auto batchStarted = std::chrono::steady_clock::now();
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, row, decoded.width, rows, GL_RGBA, GL_UNSIGNED_BYTE,
                        decoded.pixels.data() + static_cast<std::size_t>(row) * stride);
        if (glGetError() != GL_NO_ERROR) { Reset(); return true; }
        const double batchMs = std::chrono::duration<double, std::milli>(
                std::chrono::steady_clock::now() - batchStarted).count();

        if (batchMs > 0.8) chunkBytes = std::max<std::size_t>(64 * 1024, chunkBytes / 2);
"#####],
        after: r#####"        const int rows = std::min(decoded.height - row, std::max(1, static_cast<int>(batchBytes / stride)));
        const auto batchStarted = std::chrono::steady_clock::now();
        glTexSubImage2D(GL_TEXTURE_2D, 0, 0, row, decoded.width, rows, GL_RGBA, GL_UNSIGNED_BYTE,
                        decoded.pixels.data() + static_cast<std::size_t>(row) * stride);
        const GLenum error = glGetError();
        if (error != GL_NO_ERROR) {
            ReportMapTextureError("upload", error);
            Reset();
            return true;
        }
        const double batchMs = std::chrono::duration<double, std::milli>(
                std::chrono::steady_clock::now() - batchStarted).count();

        if (batchMs > 0.8) chunkBytes = std::max<std::size_t>(64 * 1024, chunkBytes / 2);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CLoadState.cpp",
        before: &[r#####"            preparingMap = false;
            WriteNativeLog("MapStreaming", "map preparation aborted; retaining menu instead of incomplete game");
            CancelMapPreparation(&g_Scene);
            CStateManager::Instance()->SetCurState(MENU);
            return;
        }
    }
    if (preparingCommander && PrepareLlmBattleEntry()) {
"#####],
        after: r#####"            preparingMap = false;
            WriteNativeLog("MapStreaming", "map preparation aborted; retaining menu instead of incomplete game");
            CancelMapPreparation(&g_Scene);
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(nullptr, "map texture preparation failed");
            return;
        }
    }
    if (preparingCommander && PrepareLlmBattleEntry()) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/SilentMarketActivity.java",
        before: &[r#####"
    @Override
    public void onLowMemory() {
        reportMapMemory();
        nativeRequestMapMemoryTrim(ComponentCallbacks2.TRIM_MEMORY_COMPLETE);
        super.onLowMemory();
    }

    public static void setChainActionMenuVisible(final boolean visible) {
"#####],
        after: r#####"
    @Override
    public void onLowMemory() {
        reportMapMemory();
        nativeRequestMapMemoryTrim(ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL);
        super.onLowMemory();
    }

    public static void setChainActionMenuVisible(final boolean visible) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/SilentMarketActivity.java",
        before: &[r#####"
    private static String scenarioFailureDetail(SilentMarketActivity activity, String reason) {
        final boolean chinese = activity.getResources().getConfiguration().locale.getLanguage().startsWith("zh");
        switch (reason == null ? "" : reason) {
            case "no player country yet":
                return chinese ? "没有设置可用的玩家国家。请在编辑器的地图→国家属性中，将至少一个拥有地块的非中立国家的「控制方」设为「玩家控制」，然后重新构建。"
                        : "No playable player country is configured. In the editor, set Controller to Player for at least one non-neutral country that owns territory, then rebuild.";
            case "no playable owned areas yet":
"#####],
        after: r#####"
    private static String scenarioFailureDetail(SilentMarketActivity activity, String reason) {
        final boolean chinese = activity.getResources().getConfiguration().locale.getLanguage().startsWith("zh");
        switch (reason == null ? "" : reason) {
            case "map texture preparation failed":
                return chinese ? "地图纹理未能完成加载，已返回菜单，存档已保留。请重新进入对局；如果仍然失败，请反馈游戏日志。"
                        : "Map textures could not finish loading. You are back at the menu and your save is preserved. Try entering the game again; if it still fails, share the game log.";
            case "no player country yet":
                return chinese ? "没有设置可用的玩家国家。请在编辑器的地图→国家属性中，将至少一个拥有地块的非中立国家的「控制方」设为「玩家控制」，然后重新构建。"
                        : "No playable player country is configured. In the editor, set Controller to Player for at least one non-neutral country that owns territory, then rebuild.";
            case "no playable owned areas yet":
"#####,
    },
];
