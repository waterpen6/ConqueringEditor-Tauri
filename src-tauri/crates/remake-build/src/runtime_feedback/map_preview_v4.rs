use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"void ResetMapRenderView() {
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    MapVisiblePreviewsReady = false;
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

void UpdateMapAvailableMemory(int availableMb, int thresholdMb, bool lowMemory) {
    const std::int64_t headroom = static_cast<std::int64_t>(availableMb) - std::max(0, thresholdMb) - 256;
    const std::int64_t allocated = static_cast<std::int64_t>(
            MapResidentBytes.load(std::memory_order_relaxed) + MapWorkingBytes.load(std::memory_order_relaxed));
    const std::uint64_t affordable = static_cast<std::uint64_t>(std::max<std::int64_t>(0,
            allocated + (headroom > 0 ? headroom / 2 : headroom) * 1024 * 1024));
    const std::uint64_t previous = MapAffordableBytes.load(std::memory_order_relaxed);

    if (affordable < previous) MapAffordableBytes.store(affordable, std::memory_order_relaxed);
    if (lowMemory || headroom <= 0) {
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
        HighDefinitionMemoryPressure.store(true, std::memory_order_relaxed);
        MapTrimRequests.fetch_or(BACKGROUND_TRIM_REQUEST | AREA_ATLAS_TRIM_REQUEST, std::memory_order_relaxed);
    } else if (headroom >= 128 && MapMemoryClockMs() >= MapPressureUntilMs.load(std::memory_order_relaxed)) {
        if (HealthyMemorySamples.fetch_add(1, std::memory_order_relaxed) >= 2) {
            HighDefinitionMemoryPressure.store(false, std::memory_order_relaxed);
            if (affordable > previous)
                MapAffordableBytes.store(std::min<std::uint64_t>(affordable, previous + 64ULL * 1024 * 1024), std::memory_order_relaxed);
        }
    } else {
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
    }
}

bool IsMapViewReady() { return HighDefinitionViewReady; }

struct MapCachePolicy {
    std::uint64_t backgroundBudgetBytes;
    std::uint64_t areaAtlasBudgetBytes;
    int minimumBackgroundCount;
    int minimumAreaAtlasCount;
    int backgroundPadding;
    int areaAtlasPadding;
};

static MapCachePolicy CurrentMapCachePolicy();

static float PreloadMargin(const CCamera &camera) {
    if (HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) return 0;
    return std::max(500.0f, std::min(2000.0f,
            std::max(camera.screenHalfSize[0], camera.screenHalfSize[1]) / std::max(0.001f, camera.scale)));
}

static float RequiredMapMargin(const CCamera &camera) {
    if (!PreparingMapView || HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) return 0;

    return std::min(500.0f, std::max(camera.screenHalfSize[0], camera.screenHalfSize[1])
                                / std::max(0.001f, camera.scale) * 0.25f);
}

static bool ConsumeMapTrimRequest(unsigned int request) {
    return (MapTrimRequests.fetch_and(~request, std::memory_order_relaxed) & request) != 0U;
}

void ConfigureMapMemoryProfile(int memoryClassMb, int totalMemoryMb) {
    MapMemoryClassMb.store(std::max(32, std::min(memoryClassMb, 1024)), std::memory_order_relaxed);
    MapTotalMemoryMb.store(std::max(256, std::min(totalMemoryMb, 65536)), std::memory_order_relaxed);
    HighDefinitionMemoryPressure.store(false, std::memory_order_relaxed);
    WriteNativeLog("MapStreaming", "memoryClassMb=%d totalMemoryMb=%d nativeBudgetMiB=%llu",
                   memoryClassMb, totalMemoryMb,
                   static_cast<unsigned long long>(HighDefinitionBudget() / 1024 / 1024));
}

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
    WriteNativeLog("MapStreaming", "trim requested level=%d", level);
}

struct StreamedAreaAtlas {
    using Frame = MapAtlasFrame;
    std::string fileName;
    std::string textureName;
    bool standaloneMask = false;
    std::vector<int> areaIds;
    std::vector<Frame> frames;
    ecTexture *preview = nullptr;
    DecodedMapTexture previewSource;
    std::shared_ptr<const MapAtlasCoverage> coverage;
    std::vector<Frame> previewFrames;
    std::vector<std::pair<int, std::uint64_t>> levelBytes;
    std::uint64_t styleSignature = 0;
    ecTexture *detail = nullptr;
    int previewEdge = 0, detailEdge = 0, desiredEdge = 0;
    int sourceWidth = 0, sourceHeight = 0, maximumEdge = 0;
    float renderScale = 1.0f;
    float centerX = 0.0f, centerY = 0.0f;
    std::uint64_t nativeBytes = 0;
    std::uint64_t minimumDecodeBytes = 0;
    std::uint64_t detailBytes = 0;
    std::uint64_t previewBytes = 0;
    ecTextureRes *resource = nullptr;
    std::uint64_t estimatedBytes = 0;
    std::uint64_t lastUsed = 0;
    std::uint64_t lastLoadAttempt = 0;
    bool loadAttempted = false;
};

static std::vector<StreamedAreaAtlas> StreamedAreaAtlases;
static int AreaPreviewEdge = 128;
static std::vector<int> StreamedAreaAtlasById;
static std::vector<float> StreamedAreaScaleById;
static std::vector<unsigned char> StreamedAreaRequired;
static std::vector<unsigned char> StreamedAreaPreload;
static std::uint64_t StreamedAreaFrame;

static MapAreaSpatialIndex AreaSpatialIndex;
static std::vector<int> VisibleAreaIds;
static std::vector<int> PreloadAreaIds;

const std::vector<int> &VisibleMapAreaIds() { return VisibleAreaIds; }

static void QueryCameraAreaIds(CScene *scene, float margin, std::vector<int> &ids) {
    ids.clear();
    const CCamera &camera = scene->camera;
    if (!std::isfinite(camera.scale) || camera.scale <= 0.0f) return;

    const float halfWidth = camera.screenHalfSize[0] / camera.scale + margin;
    const float halfHeight = camera.screenHalfSize[1] / camera.scale + margin;
    const bool wrap = WorldWrap::IsValid(camera.mapSize[0]);
    const float centerX = wrap ? WorldWrap::Coordinate(camera.centerPos[0],
            camera.topLeftPos[0], camera.mapSize[0]) : camera.centerPos[0];
    for (int copy = wrap ? -1 : 0; copy <= (wrap ? 1 : 0); ++copy) {
        const float x = centerX + copy * camera.mapSize[0];
        AreaSpatialIndex.Query({x - halfWidth, camera.centerPos[1] - halfHeight,
                               x + halfWidth, camera.centerPos[1] + halfHeight}, ids);
    }
    std::sort(ids.begin(), ids.end());
    ids.erase(std::unique(ids.begin(), ids.end()), ids.end());
}

float AreaImageRenderScale(int areaId) {
    if (areaId < 0 || areaId >= static_cast<int>(StreamedAreaScaleById.size())) return 1.0f;
    const float scale = StreamedAreaScaleById[areaId];
    return scale >= 1.0f && scale <= 64.0f ? scale : 1.0f;
}

static std::uint64_t EstimateTextureBytes(const ecTexture *texture) {
    if (texture == nullptr || texture->w <= 0 || texture->h <= 0) return 0;

    const std::uint64_t density = g_contenscalefactor == 2.0f ? 2 : 1;
    const std::uint64_t width = static_cast<std::uint64_t>(texture->w) * density;
    const std::uint64_t height = static_cast<std::uint64_t>(texture->h) * density;
    if (width > std::numeric_limits<std::uint64_t>::max() / height / 4ULL) {
        return std::numeric_limits<std::uint64_t>::max();
    }
    return width * height * 4ULL;
}

static std::uint64_t EstimateResourceBytes(const ecTextureRes *resource) {
    if (resource == nullptr) return 0;
    std::uint64_t total = 0;
    std::set<const ecTexture *> uniqueTextures;
    for (const auto &entry : resource->texture) {
        if (entry.second == nullptr || !uniqueTextures.insert(entry.second).second) continue;
        const std::uint64_t bytes = EstimateTextureBytes(entry.second);
        if (bytes > std::numeric_limits<std::uint64_t>::max() - total) {
            return std::numeric_limits<std::uint64_t>::max();
        }
        total += bytes;
    }
    return total;
}

static void AddEstimatedBytes(std::uint64_t &total, std::uint64_t bytes) {
    total = bytes > std::numeric_limits<std::uint64_t>::max() - total
            ? std::numeric_limits<std::uint64_t>::max()
            : total + bytes;
}

static void ReleaseExtendedBackgroundTile(int index) {
    if (index < 0 || index >= static_cast<int>(ExtendedBackgroundLastUsed.size())) {
        return;
    }
    delete ExtendedBackgroundImage[index];
    ExtendedBackgroundImage[index] = nullptr;
    if (ExtendedBackgroundTexture[index] != nullptr) {
        ecGraphics *graphics = ecGraphics::Instance();
        if (graphics->boundTexture == ExtendedBackgroundTexture[index]) graphics->Flush();
        graphics->FreeTexture(ExtendedBackgroundTexture[index]);
        ExtendedBackgroundTexture[index] = nullptr;
    }
    ExtendedBackgroundLastAttempt[index] = 0;
    BackgroundDetailEdges[index] = 0;
    BackgroundDetailBytes[index] = 0;
}

static std::uint64_t BackgroundTextureBytes(int index) {
    return BackgroundDetailBytes[index] ? BackgroundDetailBytes[index] : EstimateTextureBytes(ExtendedBackgroundTexture[index]);
}

static bool LoadExtendedBackgroundTile(int index) {
    if (IsMapHighDefinitionEnabled() && HighDefinitionLoadFailed) return false;
    if (index < 0 || index >= static_cast<int>(ExtendedBackgroundEligible.size()) ||
        ExtendedBackgroundEligible[index] == 0) {
        return false;
    }
    if (ExtendedBackgroundImage[index] != nullptr &&
        (BackgroundDetailEdges[index] == 0 || BackgroundDetailEdges[index] >= BackgroundDesiredEdge)) {
        return true;
    }
    if (BackgroundPreviewImages[index] && BackgroundDesiredEdge <= BackgroundPreviewEdge) return false;
    if (ExtendedBackgroundLastAttempt[index] != 0 &&
        ExtendedBackgroundFrame - ExtendedBackgroundLastAttempt[index] < 120) {
        return false;
    }

    if (BackgroundLoadsRemaining <= 0) return false;
    --BackgroundLoadsRemaining;
    if (BackgroundPreviewImages[index] != nullptr) {
        const std::uint64_t edge = std::min(BackgroundNativeEdges[index], BackgroundDesiredEdge);
        const auto workingBytes = std::max(edge * edge * 4, BackgroundMinimumDecodeBytes[index]);
        if (!CanQueueMapDecode(workingBytes)) return false;
        char name[32];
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
    ecTexture *texture = nullptr;
    bool replacement = false;

    for (const char *extension : {"png", "webp"}) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.%s", ExtendedBackgroundMapId, index + 1, extension);
        if ((g_contenscalefactor == 2.0f && Get2XPath(fileName, nullptr) != nullptr) || GetPath(fileName, nullptr) != nullptr) {
            replacement = true;
            texture = strcmp(extension, "webp") == 0
                    ? graphics->LoadWEBPTexture(fileName) : graphics->LoadTexture(fileName);
            break;
        }
    }
    if (!replacement) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
        texture = graphics->LoadETCTexture(fileName);
    }
    if (texture == nullptr) {
        WriteNativeLog("MapStreaming", "Background load failed: %s", fileName);
        return false;
    }
    ReleaseExtendedBackgroundTile(index);
    ExtendedBackgroundTexture[index] = texture;
    if (IsMapHighDefinitionEnabled()) BackgroundDetailEdges[index] = 4096;

    const float sourceScaleX = static_cast<float>(texture->w) / 512.0f;
    const float sourceScaleY = static_cast<float>(texture->h) / 512.0f;
    ExtendedBackgroundImage[index] = new ecImage(texture, 6.5f * sourceScaleX, 6.5f * sourceScaleY,
                                                499.0f * sourceScaleX, 499.0f * sourceScaleY);
    return true;
}

static AREA_TYPE ParseAreaTaxType(const char *Type) {
    return Type != nullptr ?
           !strcmp(Type, "capital") ? CAPITAL :
           !strcmp(Type, "port") ? PORT :
           !strcmp(Type, "large city") ? LARGE_CITY :
           !strcmp(Type, "normal city") ? NORMAL_CITY : NORMAL
                           : AREA_TYPE::NORMAL;
}

static int ClampAreaIndustryValue(int Tax) {
    if (Tax < 0) {
        return 0;
    }
    if (Tax > 9999) {
        return 9999;
    }
    return Tax;
}

int GetAreaBaseIndustryIncome(int AreaID) {
    if (AreaID < 0 || AreaID >= static_cast<int>(ScenarioAreaBaseIndustry.size())) {
        return 0;
    }
    return ScenarioAreaBaseIndustry[AreaID];
}

CBackground::CBackground(){
    this->mapCount = 0;
    int i;
    for (i = 0; i < 112; i++) {
        this->backgroundTexture[i] = nullptr;
        this->backgroundImage[i] = nullptr;
    }
    this->boxTexture[0] = nullptr;
    this->boxTexture[1] = nullptr;
    this->boxTexture[2] = nullptr;
    this->boxImage[0] = nullptr;
    this->boxImage[1] = nullptr;
    this->boxImage[2] = nullptr;
}

CBackground::~CBackground() {
    CancelMapTextureWork();
    ecGraphics::Instance()->Flush();
    int i;
    for (i = 0; i < 3; i++) {

        delete (this->boxImage[i]);
        this->boxImage[i] = nullptr;
    }
    for (i = 0; i < 3; i++) {
        ecGraphics::Instance()->FreeTexture(this->boxTexture[i]);
        this->boxTexture[i] = nullptr;
    }
    for (i = 0; i < this->mapCount; i++) {
        ReleaseExtendedBackgroundTile(i);
    }
    delete[] ExtendedBackgroundImage;
    delete[] ExtendedBackgroundTexture;
    ExtendedBackgroundImage = nullptr;
    ExtendedBackgroundTexture = nullptr;
    ExtendedBackgroundEligible.clear();
    ExtendedBackgroundLastUsed.clear();
    ExtendedBackgroundLastAttempt.clear();
    for (ecImage *image : BackgroundPreviewImages) delete image;
    for (ecTexture *texture : BackgroundPreviewTextures) {
        if (texture != nullptr) ecGraphics::Instance()->FreeTexture(texture);
    }
    BackgroundPreviewImages.clear();
    BackgroundPreviewTextures.clear();
    BackgroundActive.clear();
    BackgroundVisible.clear();
    VisibleBackgroundTiles.clear();
    BackgroundDetailEdges.clear();
    BackgroundDetailBytes.clear();
    BackgroundNativeEdges.clear();
    BackgroundMinimumDecodeBytes.clear();
    RecountMapTextureProfile();
}

void CBackground::Init(int MapID, int TotalX, int TotalY, int TotalW, int TotalH, float EnableX,
                       float EnableY, float EnableW, float EnableH) {
    this->mapTopRightPos[0] = TotalX;
    this->mapTopRightPos[1] = TotalY;
    this->mapSize[0] = TotalW;
    this->mapSize[1] = TotalH;
    int MapGridSize[2];
    MapGridSize[0] = (TotalW / 500 + (TotalW % 500 != 0));
    MapGridSize[1] = (TotalH / 500 + (TotalH % 500 != 0));
    int EnableMapCount = 0;
    this->mapCount = MapGridSize[0] * MapGridSize[1];
    ExtendedBackgroundMapId = MapID;
    MapOverviewReady = false;
    ExtendedBackgroundFrame = 0;
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
    int i;
    ExtendedBackgroundTexture = new ecTexture *[this->mapCount];
    ExtendedBackgroundImage = new ecImage *[this->mapCount];
    ExtendedBackgroundEligible.assign(this->mapCount, 0);
    ExtendedBackgroundLastUsed.assign(this->mapCount, 0);
    ExtendedBackgroundLastAttempt.assign(this->mapCount, 0);
    BackgroundPreviewTextures.assign(this->mapCount, nullptr);
    BackgroundPreviewImages.assign(this->mapCount, nullptr);
    BackgroundDetailEdges.assign(this->mapCount, 0);
    BackgroundDetailBytes.assign(this->mapCount, 0);
    BackgroundNativeEdges.assign(this->mapCount, 1024);
    BackgroundMinimumDecodeBytes.assign(this->mapCount, 0);
    char FileName[32];
    for (i = 0; i < this->mapCount; i++) {
        const double CurrentPos[2] = {static_cast<double>(i % MapGridSize[0]) * 500.0,
                                      static_cast<double>(i / MapGridSize[0]) * 500.0};
        ExtendedBackgroundTexture[i] = nullptr;
        ExtendedBackgroundImage[i] = nullptr;
        if (CurrentPos[0] < (EnableX + EnableW)
            && CurrentPos[1] < (EnableY + EnableH)
            && (CurrentPos[0] + 500.0) >= EnableX
            && (CurrentPos[1] + 500.0) >= EnableY) {
            ExtendedBackgroundEligible[i] = 1;
            EnableMapCount++;
        }
    }
    printf("streamable num bg = %d\n", EnableMapCount);
    int previewEdge = 128;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(EnableMapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "deferred background previews tiles=%d edge=%d", EnableMapCount, previewEdge);
    const ecTextureRect rect[] = {{0.0, 0.0, 82.0,  82.0,  0.0, 0.0},
                                  {1.0, 0.0, 139.0, 82.0,  0.0, 0.0},
                                  {0.0, 1.0, 82.0,  139.0, 0.0, 0.0}};
    for (i = 0; i < 3; i++) {
        sprintf(FileName, "box%d.png", i + 1);
        this->boxTexture[i] = ecGraphics::Instance()->LoadTexture(FileName);
        this->boxImage[i] = new ecImage(this->boxTexture[i], rect[i]);

    }
}

void ConfigureMapWorldWrap(CScene *scene) {
    if (!WorldWrap::IsEnabled() || !scene || !scene->background) return;
    CBackground *background = scene->background;

    scene->topLeftPos[0] = scene->camera.topLeftPos[0] = background->mapTopRightPos[0];
    scene->size[0] = scene->camera.mapSize[0] = background->mapSize[0];
    if (scene->size[1] <= 0 || scene->camera.mapSize[1] <= 0) {
        scene->topLeftPos[1] = scene->camera.topLeftPos[1] = background->mapTopRightPos[1];
        scene->size[1] = scene->camera.mapSize[1] = background->mapSize[1];
    }
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    if (columns <= 0) return;
    int previewEdge = BackgroundPreviewEdge;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(background->mapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    for (int index = 0; index < background->mapCount; ++index) {
        const float y = static_cast<float>((index / columns) * 500);
        if (y >= scene->topLeftPos[1] + scene->size[1] || y + 500 < scene->topLeftPos[1] ||
                ExtendedBackgroundEligible[index]) continue;
        ExtendedBackgroundEligible[index] = 1;
    }
    RecountMapTextureProfile();
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
}

static void MarkBackgroundView(CBackground *background, CCamera *camera, float margin, bool visible) {
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    const int rows = (background->mapSize[1] / 500 + (background->mapSize[1] % 500 != 0));
    if (columns <= 0 || rows <= 0) return;
    const auto mark = [visible](int index) {
        if (!ExtendedBackgroundEligible[index]) return;
        BackgroundActive[index] = 1;
        if (visible && !BackgroundVisible[index]) {
            BackgroundVisible[index] = 1;
            VisibleBackgroundTiles.push_back(index);
        }
    };
    if (!camera) {
        for (int index = 0; index < background->mapCount; ++index) mark(index);
        return;
    }
    if (!std::isfinite(camera->scale) || camera->scale <= 0.0f) return;
    const float halfWidth = camera->screenHalfSize[0] / camera->scale + margin;
    const float halfHeight = camera->screenHalfSize[1] / camera->scale + margin;
    const int firstRow = std::max(0, static_cast<int>(std::ceil((camera->centerPos[1] - halfHeight) / 500)) - 1);
    const int lastRow = std::min(rows - 1, static_cast<int>(std::floor((camera->centerPos[1] + halfHeight) / 500)));
    const bool wrap = WorldWrap::IsValid(camera->mapSize[0]);
    const float center = WorldWrap::Coordinate(camera->centerPos[0], camera->topLeftPos[0], camera->mapSize[0]);
    for (int copy = wrap ? -1 : 0; copy <= (wrap ? 1 : 0); ++copy) {
        const float x = center + copy * camera->mapSize[0];
        const int firstColumn = std::max(0, static_cast<int>(std::ceil((x - halfWidth) / 500)) - 1);
        const int lastColumn = std::min(columns - 1, static_cast<int>(std::floor((x + halfWidth) / 500)));
        for (int row = firstRow; row <= lastRow; ++row)
            for (int column = firstColumn; column <= lastColumn; ++column) mark(row * columns + column);
    }
}

static void PrepareBackground(CBackground *background, CCamera *camera) {
    const bool highDefinition = IsMapHighDefinitionEnabled();
    const bool pressure = HighDefinitionMemoryPressure.load(std::memory_order_relaxed);
    const bool trimRequested = ConsumeMapTrimRequest(BACKGROUND_TRIM_REQUEST);
    const MapCachePolicy policy = CurrentMapCachePolicy();
    BackgroundActive.assign(background->mapCount, 0);
    BackgroundVisible.assign(background->mapCount, 0);
    VisibleBackgroundTiles.clear();
    MarkBackgroundView(background, camera, camera ? RequiredMapMargin(*camera) : 0.0f, true);
    if (camera && !PreparingMapView) MarkBackgroundView(background, camera, PreloadMargin(*camera), false);
    const int previousEdge = BackgroundDesiredEdge;
    BackgroundDesiredEdge = highDefinition ? 4096 : BackgroundPreviewEdge;
    const float projected = camera ? 512 * camera->scale * g_contenscalefactor * 1.25f : 1024;
    if (!highDefinition) {
        while (BackgroundDesiredEdge < projected && BackgroundDesiredEdge < 1024) BackgroundDesiredEdge *= 2;
        if (previousEdge <= 1024 && BackgroundDesiredEdge < previousEdge && projected > previousEdge * 0.4f)
            BackgroundDesiredEdge = previousEdge;
    }
    const auto bytesAtEdge = [](int i, int edge) {
        const std::uint64_t size = std::min(BackgroundNativeEdges[i], edge);
        return size * size * 4;
    };
    const auto visibleDemand = [&]() {
        std::uint64_t bytes = 0;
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
            if (desired > BackgroundTextureBytes(i)) missingBytes += desired - BackgroundTextureBytes(i);
        }
    }
    while (loadedBytes + missingBytes > policy.backgroundBudgetBytes) {
        int candidate = -1;
        for (int i = 0; i < background->mapCount; ++i) {
            if (!ExtendedBackgroundImage[i] || !BackgroundPreviewImages[i]) continue;
            if (BackgroundVisible[i] && BackgroundDetailEdges[i] <= BackgroundDesiredEdge) continue;
            if (candidate < 0 || BackgroundVisible[candidate] > BackgroundVisible[i] ||
                (BackgroundVisible[candidate] == BackgroundVisible[i] &&
                 ExtendedBackgroundLastUsed[i] < ExtendedBackgroundLastUsed[candidate])) candidate = i;
        }
        if (candidate < 0) break;
        loadedBytes -= std::min(loadedBytes, BackgroundTextureBytes(candidate));
        ReleaseExtendedBackgroundTile(candidate);
        if (BackgroundVisible[candidate] && BackgroundDesiredEdge > BackgroundPreviewEdge)
            missingBytes += bytesAtEdge(candidate, BackgroundDesiredEdge);
    }
    UpdateMapResidentBytes();
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    const float mapWidth = static_cast<float>(background->mapSize[0]);
    const auto distance = [columns, mapWidth, camera](int index) {
        float dx = std::fabs((index % columns) * 500.0f + 250.0f - PrefetchX);
        if (camera && WorldWrap::IsValid(camera->mapSize[0]) && mapWidth > 0) {
            dx = std::fmod(dx, mapWidth); dx = std::min(dx, mapWidth - dx);
        }
        const float dy = (index / columns) * 500.0f + 250.0f - PrefetchY;
        return dx * dx + dy * dy;
    };
    std::sort(VisibleBackgroundTiles.begin(), VisibleBackgroundTiles.end(), [&](int a, int b) { return distance(a) < distance(b); });
    for (int i : VisibleBackgroundTiles) {
        if (LoadExtendedBackgroundTile(i)) {

            UpdateMapResidentBytes();
        }
        if (MapWebpBusy()) break;
    }
    if (!PreparingMapView && !trimRequested && !pressure && missingBytes == 0 && BackgroundLoadsRemaining > 0 && !MapWebpBusy()) {
        int next = -1;
        float nearest = std::numeric_limits<float>::max();
        for (int i = 0; i < background->mapCount; ++i) {
            if (!BackgroundActive[i] || BackgroundVisible[i] ||
                (ExtendedBackgroundImage[i] && (BackgroundDetailEdges[i] == 0 || BackgroundDetailEdges[i] >= BackgroundDesiredEdge)))
                continue;
            const std::uint64_t incoming = bytesAtEdge(i, BackgroundDesiredEdge);
            if (loadedBytes - std::min(loadedBytes, BackgroundTextureBytes(i)) + incoming > policy.backgroundBudgetBytes)
                continue;
            const float d = distance(i);
            if (d < nearest) { nearest = d; next = i; }
        }
        if (next >= 0) LoadExtendedBackgroundTile(next);
    }
    BackgroundPrepareFrame = ExtendedBackgroundFrame;
}
"############], after: r############"void ResetMapRenderView() {
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    MapVisiblePreviewsReady = false;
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

void UpdateMapAvailableMemory(int availableMb, int thresholdMb, bool lowMemory) {
    const std::int64_t headroom = static_cast<std::int64_t>(availableMb) - std::max(0, thresholdMb) - 256;
    const std::int64_t allocated = static_cast<std::int64_t>(
            MapResidentBytes.load(std::memory_order_relaxed) + MapWorkingBytes.load(std::memory_order_relaxed));
    const std::uint64_t affordable = static_cast<std::uint64_t>(std::max<std::int64_t>(0,
            allocated + (headroom > 0 ? headroom / 2 : headroom) * 1024 * 1024));
    const std::uint64_t previous = MapAffordableBytes.load(std::memory_order_relaxed);

    if (affordable < previous) MapAffordableBytes.store(affordable, std::memory_order_relaxed);
    if (lowMemory || headroom <= 0) {
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
        HighDefinitionMemoryPressure.store(true, std::memory_order_relaxed);
        MapTrimRequests.fetch_or(BACKGROUND_TRIM_REQUEST | AREA_ATLAS_TRIM_REQUEST, std::memory_order_relaxed);
    } else if (headroom >= 128 && MapMemoryClockMs() >= MapPressureUntilMs.load(std::memory_order_relaxed)) {
        if (HealthyMemorySamples.fetch_add(1, std::memory_order_relaxed) >= 2) {
            HighDefinitionMemoryPressure.store(false, std::memory_order_relaxed);
            if (affordable > previous)
                MapAffordableBytes.store(std::min<std::uint64_t>(affordable, previous + 64ULL * 1024 * 1024), std::memory_order_relaxed);
        }
    } else {
        HealthyMemorySamples.store(0, std::memory_order_relaxed);
    }
}

bool IsMapViewReady() { return HighDefinitionViewReady; }

struct MapCachePolicy {
    std::uint64_t backgroundBudgetBytes;
    std::uint64_t areaAtlasBudgetBytes;
    int minimumBackgroundCount;
    int minimumAreaAtlasCount;
    int backgroundPadding;
    int areaAtlasPadding;
};

static MapCachePolicy CurrentMapCachePolicy();

static float PreloadMargin(const CCamera &camera) {
    if (HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) return 0;
    return std::max(500.0f, std::min(2000.0f,
            std::max(camera.screenHalfSize[0], camera.screenHalfSize[1]) / std::max(0.001f, camera.scale)));
}

static float RequiredMapMargin(const CCamera &camera) {
    if (!PreparingMapView || HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) return 0;

    return std::min(500.0f, std::max(camera.screenHalfSize[0], camera.screenHalfSize[1])
                                / std::max(0.001f, camera.scale) * 0.25f);
}

static bool ConsumeMapTrimRequest(unsigned int request) {
    return (MapTrimRequests.fetch_and(~request, std::memory_order_relaxed) & request) != 0U;
}

void ConfigureMapMemoryProfile(int memoryClassMb, int totalMemoryMb) {
    MapMemoryClassMb.store(std::max(32, std::min(memoryClassMb, 1024)), std::memory_order_relaxed);
    MapTotalMemoryMb.store(std::max(256, std::min(totalMemoryMb, 65536)), std::memory_order_relaxed);
    HighDefinitionMemoryPressure.store(false, std::memory_order_relaxed);
    WriteNativeLog("MapStreaming", "memoryClassMb=%d totalMemoryMb=%d nativeBudgetMiB=%llu",
                   memoryClassMb, totalMemoryMb,
                   static_cast<unsigned long long>(HighDefinitionBudget() / 1024 / 1024));
}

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
    WriteNativeLog("MapStreaming", "trim requested level=%d", level);
}

struct StreamedAreaAtlas {
    using Frame = MapAtlasFrame;
    std::string fileName;
    std::string textureName;
    bool standaloneMask = false;
    std::vector<int> areaIds;
    std::vector<Frame> frames;
    ecTexture *preview = nullptr;
    DecodedMapTexture previewSource;
    std::shared_ptr<const MapAtlasCoverage> coverage;
    std::vector<Frame> previewFrames;
    std::vector<std::pair<int, std::uint64_t>> levelBytes;
    std::uint64_t styleSignature = 0;
    ecTexture *detail = nullptr;
    int previewEdge = 0, detailEdge = 0, desiredEdge = 0;
    int sourceWidth = 0, sourceHeight = 0, maximumEdge = 0;
    float renderScale = 1.0f;
    float centerX = 0.0f, centerY = 0.0f;
    std::uint64_t nativeBytes = 0;
    std::uint64_t minimumDecodeBytes = 0;
    std::uint64_t detailBytes = 0;
    std::uint64_t previewBytes = 0;
    ecTextureRes *resource = nullptr;
    std::uint64_t estimatedBytes = 0;
    std::uint64_t lastUsed = 0;
    std::uint64_t lastLoadAttempt = 0;
    bool loadAttempted = false;
};

static std::vector<StreamedAreaAtlas> StreamedAreaAtlases;
static int AreaPreviewEdge = 128;
static std::vector<int> StreamedAreaAtlasById;
static std::vector<float> StreamedAreaScaleById;
static std::vector<unsigned char> StreamedAreaRequired;
static std::vector<unsigned char> StreamedAreaPreload;
static std::uint64_t StreamedAreaFrame;

static MapAreaSpatialIndex AreaSpatialIndex;
static std::vector<int> VisibleAreaIds;
static std::vector<int> PreloadAreaIds;

const std::vector<int> &VisibleMapAreaIds() { return VisibleAreaIds; }

static void QueryCameraAreaIds(CScene *scene, float margin, std::vector<int> &ids) {
    ids.clear();
    const CCamera &camera = scene->camera;
    if (!std::isfinite(camera.scale) || camera.scale <= 0.0f) return;

    const float halfWidth = camera.screenHalfSize[0] / camera.scale + margin;
    const float halfHeight = camera.screenHalfSize[1] / camera.scale + margin;
    const bool wrap = WorldWrap::IsValid(camera.mapSize[0]);
    const float centerX = wrap ? WorldWrap::Coordinate(camera.centerPos[0],
            camera.topLeftPos[0], camera.mapSize[0]) : camera.centerPos[0];
    for (int copy = wrap ? -1 : 0; copy <= (wrap ? 1 : 0); ++copy) {
        const float x = centerX + copy * camera.mapSize[0];
        AreaSpatialIndex.Query({x - halfWidth, camera.centerPos[1] - halfHeight,
                               x + halfWidth, camera.centerPos[1] + halfHeight}, ids);
    }
    std::sort(ids.begin(), ids.end());
    ids.erase(std::unique(ids.begin(), ids.end()), ids.end());
}

float AreaImageRenderScale(int areaId) {
    if (areaId < 0 || areaId >= static_cast<int>(StreamedAreaScaleById.size())) return 1.0f;
    const float scale = StreamedAreaScaleById[areaId];
    return scale >= 1.0f && scale <= 64.0f ? scale : 1.0f;
}

static std::uint64_t EstimateTextureBytes(const ecTexture *texture) {
    if (texture == nullptr || texture->w <= 0 || texture->h <= 0) return 0;

    const std::uint64_t density = g_contenscalefactor == 2.0f ? 2 : 1;
    const std::uint64_t width = static_cast<std::uint64_t>(texture->w) * density;
    const std::uint64_t height = static_cast<std::uint64_t>(texture->h) * density;
    if (width > std::numeric_limits<std::uint64_t>::max() / height / 4ULL) {
        return std::numeric_limits<std::uint64_t>::max();
    }
    return width * height * 4ULL;
}

static std::uint64_t EstimateResourceBytes(const ecTextureRes *resource) {
    if (resource == nullptr) return 0;
    std::uint64_t total = 0;
    std::set<const ecTexture *> uniqueTextures;
    for (const auto &entry : resource->texture) {
        if (entry.second == nullptr || !uniqueTextures.insert(entry.second).second) continue;
        const std::uint64_t bytes = EstimateTextureBytes(entry.second);
        if (bytes > std::numeric_limits<std::uint64_t>::max() - total) {
            return std::numeric_limits<std::uint64_t>::max();
        }
        total += bytes;
    }
    return total;
}

static void AddEstimatedBytes(std::uint64_t &total, std::uint64_t bytes) {
    total = bytes > std::numeric_limits<std::uint64_t>::max() - total
            ? std::numeric_limits<std::uint64_t>::max()
            : total + bytes;
}

static void ReleaseExtendedBackgroundTile(int index) {
    if (index < 0 || index >= static_cast<int>(ExtendedBackgroundLastUsed.size())) {
        return;
    }
    delete ExtendedBackgroundImage[index];
    ExtendedBackgroundImage[index] = nullptr;
    if (ExtendedBackgroundTexture[index] != nullptr) {
        ecGraphics *graphics = ecGraphics::Instance();
        if (graphics->boundTexture == ExtendedBackgroundTexture[index]) graphics->Flush();
        graphics->FreeTexture(ExtendedBackgroundTexture[index]);
        ExtendedBackgroundTexture[index] = nullptr;
    }
    ExtendedBackgroundLastAttempt[index] = 0;
    BackgroundDetailEdges[index] = 0;
    BackgroundDetailBytes[index] = 0;
}

static std::uint64_t BackgroundTextureBytes(int index) {
    return BackgroundDetailBytes[index] ? BackgroundDetailBytes[index] : EstimateTextureBytes(ExtendedBackgroundTexture[index]);
}

static bool LoadExtendedBackgroundTile(int index) {
    if (IsMapHighDefinitionEnabled() && HighDefinitionLoadFailed) return false;
    if (index < 0 || index >= static_cast<int>(ExtendedBackgroundEligible.size()) ||
        ExtendedBackgroundEligible[index] == 0) {
        return false;
    }
    if (ExtendedBackgroundImage[index] != nullptr &&
        (BackgroundDetailEdges[index] == 0 || BackgroundDetailEdges[index] >= BackgroundDesiredEdge)) {
        return true;
    }
    if (BackgroundPreviewImages[index] && BackgroundDesiredEdge <= BackgroundPreviewEdge) return false;
    if (ExtendedBackgroundLastAttempt[index] != 0 &&
        ExtendedBackgroundFrame - ExtendedBackgroundLastAttempt[index] < 120) {
        return false;
    }

    if (BackgroundLoadsRemaining <= 0) return false;
    --BackgroundLoadsRemaining;
    if (BackgroundPreviewImages[index] != nullptr) {
        const std::uint64_t edge = std::min(BackgroundNativeEdges[index], BackgroundDesiredEdge);
        const auto workingBytes = std::max(edge * edge * 4, BackgroundMinimumDecodeBytes[index]);
        if (!CanQueueMapDecode(workingBytes)) return false;
        char name[32];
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
    ecTexture *texture = nullptr;
    bool replacement = false;

    for (const char *extension : {"png", "webp"}) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.%s", ExtendedBackgroundMapId, index + 1, extension);
        if ((g_contenscalefactor == 2.0f && Get2XPath(fileName, nullptr) != nullptr) || GetPath(fileName, nullptr) != nullptr) {
            replacement = true;
            texture = strcmp(extension, "webp") == 0
                    ? graphics->LoadWEBPTexture(fileName) : graphics->LoadTexture(fileName);
            break;
        }
    }
    if (!replacement) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
        texture = graphics->LoadETCTexture(fileName);
    }
    if (texture == nullptr) {
        WriteNativeLog("MapStreaming", "Background load failed: %s", fileName);
        return false;
    }
    ReleaseExtendedBackgroundTile(index);
    ExtendedBackgroundTexture[index] = texture;
    if (IsMapHighDefinitionEnabled()) BackgroundDetailEdges[index] = 4096;

    const float sourceScaleX = static_cast<float>(texture->w) / 512.0f;
    const float sourceScaleY = static_cast<float>(texture->h) / 512.0f;
    ExtendedBackgroundImage[index] = new ecImage(texture, 6.5f * sourceScaleX, 6.5f * sourceScaleY,
                                                499.0f * sourceScaleX, 499.0f * sourceScaleY);
    return true;
}

static AREA_TYPE ParseAreaTaxType(const char *Type) {
    return Type != nullptr ?
           !strcmp(Type, "capital") ? CAPITAL :
           !strcmp(Type, "port") ? PORT :
           !strcmp(Type, "large city") ? LARGE_CITY :
           !strcmp(Type, "normal city") ? NORMAL_CITY : NORMAL
                           : AREA_TYPE::NORMAL;
}

static int ClampAreaIndustryValue(int Tax) {
    if (Tax < 0) {
        return 0;
    }
    if (Tax > 9999) {
        return 9999;
    }
    return Tax;
}

int GetAreaBaseIndustryIncome(int AreaID) {
    if (AreaID < 0 || AreaID >= static_cast<int>(ScenarioAreaBaseIndustry.size())) {
        return 0;
    }
    return ScenarioAreaBaseIndustry[AreaID];
}

CBackground::CBackground(){
    this->mapCount = 0;
    int i;
    for (i = 0; i < 112; i++) {
        this->backgroundTexture[i] = nullptr;
        this->backgroundImage[i] = nullptr;
    }
    this->boxTexture[0] = nullptr;
    this->boxTexture[1] = nullptr;
    this->boxTexture[2] = nullptr;
    this->boxImage[0] = nullptr;
    this->boxImage[1] = nullptr;
    this->boxImage[2] = nullptr;
}

CBackground::~CBackground() {
    CancelMapTextureWork();
    ecGraphics::Instance()->Flush();
    int i;
    for (i = 0; i < 3; i++) {

        delete (this->boxImage[i]);
        this->boxImage[i] = nullptr;
    }
    for (i = 0; i < 3; i++) {
        ecGraphics::Instance()->FreeTexture(this->boxTexture[i]);
        this->boxTexture[i] = nullptr;
    }
    for (i = 0; i < this->mapCount; i++) {
        ReleaseExtendedBackgroundTile(i);
    }
    delete[] ExtendedBackgroundImage;
    delete[] ExtendedBackgroundTexture;
    ExtendedBackgroundImage = nullptr;
    ExtendedBackgroundTexture = nullptr;
    ExtendedBackgroundEligible.clear();
    ExtendedBackgroundLastUsed.clear();
    ExtendedBackgroundLastAttempt.clear();
    for (ecImage *image : BackgroundPreviewImages) delete image;
    for (ecTexture *texture : BackgroundPreviewTextures) {
        if (texture != nullptr) ecGraphics::Instance()->FreeTexture(texture);
    }
    BackgroundPreviewImages.clear();
    BackgroundPreviewTextures.clear();
    BackgroundActive.clear();
    BackgroundVisible.clear();
    VisibleBackgroundTiles.clear();
    BackgroundDetailEdges.clear();
    BackgroundDetailBytes.clear();
    BackgroundNativeEdges.clear();
    BackgroundMinimumDecodeBytes.clear();
    RecountMapTextureProfile();
}

void CBackground::Init(int MapID, int TotalX, int TotalY, int TotalW, int TotalH, float EnableX,
                       float EnableY, float EnableW, float EnableH) {
    this->mapTopRightPos[0] = TotalX;
    this->mapTopRightPos[1] = TotalY;
    this->mapSize[0] = TotalW;
    this->mapSize[1] = TotalH;
    int MapGridSize[2];
    MapGridSize[0] = (TotalW / 500 + (TotalW % 500 != 0));
    MapGridSize[1] = (TotalH / 500 + (TotalH % 500 != 0));
    int EnableMapCount = 0;
    this->mapCount = MapGridSize[0] * MapGridSize[1];
    ExtendedBackgroundMapId = MapID;
    MapOverviewReady = false;
    ExtendedBackgroundFrame = 0;
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
    int i;
    ExtendedBackgroundTexture = new ecTexture *[this->mapCount];
    ExtendedBackgroundImage = new ecImage *[this->mapCount];
    ExtendedBackgroundEligible.assign(this->mapCount, 0);
    ExtendedBackgroundLastUsed.assign(this->mapCount, 0);
    ExtendedBackgroundLastAttempt.assign(this->mapCount, 0);
    BackgroundPreviewTextures.assign(this->mapCount, nullptr);
    BackgroundPreviewImages.assign(this->mapCount, nullptr);
    BackgroundDetailEdges.assign(this->mapCount, 0);
    BackgroundDetailBytes.assign(this->mapCount, 0);
    BackgroundNativeEdges.assign(this->mapCount, 1024);
    BackgroundMinimumDecodeBytes.assign(this->mapCount, 0);
    char FileName[32];
    for (i = 0; i < this->mapCount; i++) {
        const double CurrentPos[2] = {static_cast<double>(i % MapGridSize[0]) * 500.0,
                                      static_cast<double>(i / MapGridSize[0]) * 500.0};
        ExtendedBackgroundTexture[i] = nullptr;
        ExtendedBackgroundImage[i] = nullptr;
        if (CurrentPos[0] < (EnableX + EnableW)
            && CurrentPos[1] < (EnableY + EnableH)
            && (CurrentPos[0] + 500.0) >= EnableX
            && (CurrentPos[1] + 500.0) >= EnableY) {
            ExtendedBackgroundEligible[i] = 1;
            EnableMapCount++;
        }
    }
    printf("streamable num bg = %d\n", EnableMapCount);
    int previewEdge = 128;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(EnableMapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "deferred background previews tiles=%d edge=%d", EnableMapCount, previewEdge);
    const ecTextureRect rect[] = {{0.0, 0.0, 82.0,  82.0,  0.0, 0.0},
                                  {1.0, 0.0, 139.0, 82.0,  0.0, 0.0},
                                  {0.0, 1.0, 82.0,  139.0, 0.0, 0.0}};
    for (i = 0; i < 3; i++) {
        sprintf(FileName, "box%d.png", i + 1);
        this->boxTexture[i] = ecGraphics::Instance()->LoadTexture(FileName);
        this->boxImage[i] = new ecImage(this->boxTexture[i], rect[i]);

    }
}

void ConfigureMapWorldWrap(CScene *scene) {
    if (!WorldWrap::IsEnabled() || !scene || !scene->background) return;
    CBackground *background = scene->background;

    scene->topLeftPos[0] = scene->camera.topLeftPos[0] = background->mapTopRightPos[0];
    scene->size[0] = scene->camera.mapSize[0] = background->mapSize[0];
    if (scene->size[1] <= 0 || scene->camera.mapSize[1] <= 0) {
        scene->topLeftPos[1] = scene->camera.topLeftPos[1] = background->mapTopRightPos[1];
        scene->size[1] = scene->camera.mapSize[1] = background->mapSize[1];
    }
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    if (columns <= 0) return;
    int previewEdge = BackgroundPreviewEdge;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(background->mapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    for (int index = 0; index < background->mapCount; ++index) {
        const float y = static_cast<float>((index / columns) * 500);
        if (y >= scene->topLeftPos[1] + scene->size[1] || y + 500 < scene->topLeftPos[1] ||
                ExtendedBackgroundEligible[index]) continue;
        ExtendedBackgroundEligible[index] = 1;
    }
    RecountMapTextureProfile();
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
}

static void MarkBackgroundView(CBackground *background, CCamera *camera, float margin, bool visible) {
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    const int rows = (background->mapSize[1] / 500 + (background->mapSize[1] % 500 != 0));
    if (columns <= 0 || rows <= 0) return;
    const auto mark = [visible](int index) {
        if (!ExtendedBackgroundEligible[index]) return;
        BackgroundActive[index] = 1;
        if (visible && !BackgroundVisible[index]) {
            BackgroundVisible[index] = 1;
            VisibleBackgroundTiles.push_back(index);
        }
    };
    if (!camera) {
        for (int index = 0; index < background->mapCount; ++index) mark(index);
        return;
    }
    if (!std::isfinite(camera->scale) || camera->scale <= 0.0f) return;
    const float halfWidth = camera->screenHalfSize[0] / camera->scale + margin;
    const float halfHeight = camera->screenHalfSize[1] / camera->scale + margin;
    const int firstRow = std::max(0, static_cast<int>(std::ceil((camera->centerPos[1] - halfHeight) / 500)) - 1);
    const int lastRow = std::min(rows - 1, static_cast<int>(std::floor((camera->centerPos[1] + halfHeight) / 500)));
    const bool wrap = WorldWrap::IsValid(camera->mapSize[0]);
    const float center = WorldWrap::Coordinate(camera->centerPos[0], camera->topLeftPos[0], camera->mapSize[0]);
    for (int copy = wrap ? -1 : 0; copy <= (wrap ? 1 : 0); ++copy) {
        const float x = center + copy * camera->mapSize[0];
        const int firstColumn = std::max(0, static_cast<int>(std::ceil((x - halfWidth) / 500)) - 1);
        const int lastColumn = std::min(columns - 1, static_cast<int>(std::floor((x + halfWidth) / 500)));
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
    BackgroundDesiredEdge = 4096;
    const auto bytesAtEdge = [](int i, int edge) {
        const std::uint64_t size = std::min(BackgroundNativeEdges[i], edge);
        return size * size * 4;
    };
    const auto visibleDemand = [&]() {
        std::uint64_t bytes = 0;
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
            if (desired > BackgroundTextureBytes(i)) missingBytes += desired - BackgroundTextureBytes(i);
        }
    }
    while (loadedBytes + missingBytes > policy.backgroundBudgetBytes) {
        int candidate = -1;
        for (int i = 0; i < background->mapCount; ++i) {
            if (!ExtendedBackgroundImage[i] || !BackgroundPreviewImages[i]) continue;
            if (BackgroundVisible[i] && BackgroundDetailEdges[i] <= BackgroundDesiredEdge) continue;
            if (candidate < 0 || BackgroundVisible[candidate] > BackgroundVisible[i] ||
                (BackgroundVisible[candidate] == BackgroundVisible[i] &&
                 ExtendedBackgroundLastUsed[i] < ExtendedBackgroundLastUsed[candidate])) candidate = i;
        }
        if (candidate < 0) break;
        loadedBytes -= std::min(loadedBytes, BackgroundTextureBytes(candidate));
        ReleaseExtendedBackgroundTile(candidate);
        if (BackgroundVisible[candidate] && BackgroundDesiredEdge > BackgroundPreviewEdge)
            missingBytes += bytesAtEdge(candidate, BackgroundDesiredEdge);
    }
    UpdateMapResidentBytes();
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    const float mapWidth = static_cast<float>(background->mapSize[0]);
    const auto distance = [columns, mapWidth, camera](int index) {
        float dx = std::fabs((index % columns) * 500.0f + 250.0f - PrefetchX);
        if (camera && WorldWrap::IsValid(camera->mapSize[0]) && mapWidth > 0) {
            dx = std::fmod(dx, mapWidth); dx = std::min(dx, mapWidth - dx);
        }
        const float dy = (index / columns) * 500.0f + 250.0f - PrefetchY;
        return dx * dx + dy * dy;
    };
    std::sort(VisibleBackgroundTiles.begin(), VisibleBackgroundTiles.end(), [&](int a, int b) { return distance(a) < distance(b); });
    for (int i : VisibleBackgroundTiles) {
        if (LoadExtendedBackgroundTile(i)) {

            UpdateMapResidentBytes();
        }
        if (MapWebpBusy()) break;
    }
    if (!PreparingMapView && !trimRequested && !pressure && missingBytes == 0 && BackgroundLoadsRemaining > 0 && !MapWebpBusy()) {
        int next = -1;
        float nearest = std::numeric_limits<float>::max();
        for (int i = 0; i < background->mapCount; ++i) {
            if (!BackgroundActive[i] || BackgroundVisible[i] ||
                (ExtendedBackgroundImage[i] && (BackgroundDetailEdges[i] == 0 || BackgroundDetailEdges[i] >= BackgroundDesiredEdge)))
                continue;
            const std::uint64_t incoming = bytesAtEdge(i, BackgroundDesiredEdge);
            if (loadedBytes - std::min(loadedBytes, BackgroundTextureBytes(i)) + incoming > policy.backgroundBudgetBytes)
                continue;
            const float d = distance(i);
            if (d < nearest) { nearest = d; next = i; }
        }
        if (next >= 0) LoadExtendedBackgroundTile(next);
    }
    BackgroundPrepareFrame = ExtendedBackgroundFrame;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"static bool LoadAreaAtlas(CScene *scene, int atlasIndex) {
    StreamedAreaAtlas &atlas = StreamedAreaAtlases[atlasIndex];
    if (atlas.preview) return true;
    if (atlas.resource != nullptr) return true;
    if (atlas.loadAttempted && StreamedAreaFrame - atlas.lastLoadAttempt < 120) return false;
    atlas.loadAttempted = true;
    atlas.lastLoadAttempt = StreamedAreaFrame;
    MAP_TIMING_SCOPE("atlas-decode-upload");
    if (!atlas.textureName.empty()) {
        const bool loaded = PrepareAreaAtlasPreview(scene, atlas, AreaPreviewEdge);
        if (loaded) return true;
        if (atlas.standaloneMask) {
            WriteNativeLog("MapStreaming", "standalone mask decode failed: %s", atlas.textureName.c_str());
            return false;
        }
    }
    ecTextureRes *resource = new ecTextureRes();
    if (!resource->LoadRes(atlas.fileName.c_str(), false)) {
        delete resource;
        return false;
    }
    atlas.resource = resource;
    atlas.estimatedBytes = EstimateResourceBytes(resource);
    char imageName[32];
    for (int areaId : atlas.areaIds) {
        snprintf(imageName, sizeof(imageName), "%04d.png", areaId);
        ecImageAttr *attribute = resource->GetImage(imageName);
        if (attribute != nullptr && scene->zoneImage[areaId] == nullptr) {
            scene->zoneImage[areaId] = new ecImage(attribute);
            scene->zoneImage[areaId]->SetColor(0xFFFFFFFF, -1);
        }
    }
    return true;
}

static void PrepareMapPreviews(CScene *scene, bool preparing) {
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(preparing ? 8 : 3);
    int remaining = 64;
    bool changed = false;
    const auto canLoad = [&]() {
        return remaining > 0 && !HighDefinitionLoadFailed && std::chrono::steady_clock::now() < deadline;
    };
    // The initial view must not wait for thousands of offscreen source images.
    // Keep completed previews resident and fill the overview only after visible
    // detail is ready, without competing with camera movement or async uploads.
    for (bool visible : {true, false}) {
        if (!visible && (preparing || MapOverviewReady || !HighDefinitionViewReady ||
                IsMapCameraInteracting() || MapWebpBusy() || PendingMapUpload.Busy() ||
                HighDefinitionMemoryPressure.load(std::memory_order_relaxed))) break;
        for (size_t i = 0; i < ExtendedBackgroundEligible.size() && canLoad(); ++i) {
            if (!ExtendedBackgroundEligible[i] || static_cast<bool>(BackgroundVisible[i]) != visible ||
                BackgroundPreviewImages[i] || ExtendedBackgroundImage[i]) continue;
            --remaining;
            ecTexture *texture = LoadMapTilePreview(ExtendedBackgroundMapId, static_cast<int>(i) + 1,
                BackgroundPreviewEdge, &BackgroundNativeEdges[i], &BackgroundMinimumDecodeBytes[i]);
            if (texture) {
                BackgroundPreviewTextures[i] = texture;
                BackgroundPreviewImages[i] = new ecImage(texture, 0, 0, BackgroundPreviewEdge, BackgroundPreviewEdge);
            } else {
                BackgroundLoadsRemaining = 1;
                if (!LoadExtendedBackgroundTile(static_cast<int>(i))) HighDefinitionLoadFailed = true;
            }
            if (!HighDefinitionLoadFailed) { changed = true; if (visible) ++MapTextureProgress; }
        }
        for (size_t i = 0; i < StreamedAreaAtlases.size() && canLoad(); ++i) {
            auto &atlas = StreamedAreaAtlases[i];
            if (static_cast<bool>(StreamedAreaRequired[i]) != visible || atlas.preview || atlas.resource ||
                (!visible && atlas.textureName.empty())) continue;
            --remaining;
            if (!LoadAreaAtlas(scene, static_cast<int>(i))) HighDefinitionLoadFailed = true;
            else { changed = true; if (visible) ++MapTextureProgress; }
        }
    }
    if (changed) RecountMapTextureProfile();
    MapOverviewReady = !HighDefinitionLoadFailed;
    MapVisiblePreviewsReady = !HighDefinitionLoadFailed;
    for (size_t i = 0; i < ExtendedBackgroundEligible.size(); ++i) {
        if (!ExtendedBackgroundEligible[i] || BackgroundPreviewImages[i] || ExtendedBackgroundImage[i]) continue;
        MapOverviewReady = false;
        if (BackgroundVisible[i]) MapVisiblePreviewsReady = false;
    }
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (atlas.preview || atlas.resource) continue;
        if (!atlas.textureName.empty()) MapOverviewReady = false;
        if (StreamedAreaRequired[i]) MapVisiblePreviewsReady = false;
    }
}
"############], after: r############"static bool LoadAreaAtlas(CScene *scene, int atlasIndex) {
    StreamedAreaAtlas &atlas = StreamedAreaAtlases[atlasIndex];
    if (atlas.preview) return true;
    if (atlas.resource != nullptr) return true;
    if (atlas.loadAttempted && StreamedAreaFrame - atlas.lastLoadAttempt < 120) return false;
    atlas.loadAttempted = true;
    atlas.lastLoadAttempt = StreamedAreaFrame;
    MAP_TIMING_SCOPE("atlas-decode-upload");
    if (!atlas.textureName.empty()) {
        const bool loaded = PrepareAreaAtlasPreview(scene, atlas, AreaPreviewEdge);
        if (loaded) return true;
        if (atlas.standaloneMask) {
            WriteNativeLog("MapStreaming", "standalone mask decode failed: %s", atlas.textureName.c_str());
            return false;
        }
    }
    ecTextureRes *resource = new ecTextureRes();
    if (!resource->LoadRes(atlas.fileName.c_str(), false)) {
        delete resource;
        return false;
    }
    atlas.resource = resource;
    atlas.estimatedBytes = EstimateResourceBytes(resource);
    char imageName[32];
    for (int areaId : atlas.areaIds) {
        snprintf(imageName, sizeof(imageName), "%04d.png", areaId);
        ecImageAttr *attribute = resource->GetImage(imageName);
        if (attribute != nullptr && scene->zoneImage[areaId] == nullptr) {
            scene->zoneImage[areaId] = new ecImage(attribute);
            scene->zoneImage[areaId]->SetColor(0xFFFFFFFF, -1);
        }
    }
    return true;
}

static void PrepareMapPreviews(CScene *scene, bool preparing) {
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(preparing ? 8 : 3);
    int remaining = 64;
    bool changed = false;
    const auto canLoad = [&]() {
        return remaining > 0 && !HighDefinitionLoadFailed && std::chrono::steady_clock::now() < deadline;
    };
    // Complete world coverage before entry, while visible detail gets the first
    // decode slots. Do not overlap synchronous preview decoding with that work.
    for (bool visible : {true, false}) {
        if (!visible && (MapOverviewReady || !MapVisiblePreviewsReady ||
                MapWebpBusy() || PendingMapUpload.Busy() ||
                (!preparing && (!HighDefinitionViewReady || IsMapCameraInteracting() ||
                    HighDefinitionMemoryPressure.load(std::memory_order_relaxed))))) break;
        for (size_t i = 0; i < ExtendedBackgroundEligible.size() && canLoad(); ++i) {
            if (!ExtendedBackgroundEligible[i] || static_cast<bool>(BackgroundVisible[i]) != visible ||
                BackgroundPreviewImages[i] || ExtendedBackgroundImage[i]) continue;
            --remaining;
            ecTexture *texture = LoadMapTilePreview(ExtendedBackgroundMapId, static_cast<int>(i) + 1,
                BackgroundPreviewEdge, &BackgroundNativeEdges[i], &BackgroundMinimumDecodeBytes[i]);
            if (texture) {
                BackgroundPreviewTextures[i] = texture;
                BackgroundPreviewImages[i] = new ecImage(texture, 0, 0, BackgroundPreviewEdge, BackgroundPreviewEdge);
            } else {
                BackgroundLoadsRemaining = 1;
                if (!LoadExtendedBackgroundTile(static_cast<int>(i))) HighDefinitionLoadFailed = true;
            }
            if (!HighDefinitionLoadFailed) { changed = true; ++MapTextureProgress; }
        }
        for (size_t i = 0; i < StreamedAreaAtlases.size() && canLoad(); ++i) {
            auto &atlas = StreamedAreaAtlases[i];
            if (static_cast<bool>(StreamedAreaRequired[i]) != visible || atlas.preview || atlas.resource ||
                (!visible && atlas.textureName.empty())) continue;
            --remaining;
            if (!LoadAreaAtlas(scene, static_cast<int>(i))) HighDefinitionLoadFailed = true;
            else { changed = true; ++MapTextureProgress; }
        }
    }
    if (changed) RecountMapTextureProfile();
    MapOverviewReady = !HighDefinitionLoadFailed;
    MapVisiblePreviewsReady = !HighDefinitionLoadFailed;
    for (size_t i = 0; i < ExtendedBackgroundEligible.size(); ++i) {
        if (!ExtendedBackgroundEligible[i] || BackgroundPreviewImages[i] || ExtendedBackgroundImage[i]) continue;
        MapOverviewReady = false;
        if (BackgroundVisible[i]) MapVisiblePreviewsReady = false;
    }
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (atlas.preview || atlas.resource) continue;
        if (!atlas.textureName.empty()) MapOverviewReady = false;
        if (StreamedAreaRequired[i]) MapVisiblePreviewsReady = false;
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"static void PrepareAreaDetailEdges(CScene *scene, bool highDefinition, std::uint64_t budget) {
    std::uint64_t projectedBytes = 0;
    const ecGraphics *graphics = ecGraphics::Instance();
    const float pixelsPerUnit = std::max(graphics->layoutToScreenMultiplier[0], graphics->layoutToScreenMultiplier[1])
        * (g_contenscalefactor == 1.0f ? 2.0f : 1.0f);
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (!atlas.preview) continue;
        int edge = highDefinition ? atlas.maximumEdge : atlas.previewEdge;
        if (!highDefinition && (StreamedAreaRequired[i] || StreamedAreaPreload[i])) {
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
    if (!MapWebpBusy()) MapDecodeReservation = 0;
    HighDefinitionLoadFailed = false;
    const bool highDefinition = IsMapHighDefinitionEnabled();
    static float previousX = 0, previousY = 0, previousScale = 0;
    const float x = scene->camera.centerPos[0], y = scene->camera.centerPos[1];
    float dx = StreamedAreaFrame ? x - previousX : 0;
    const float width = scene->camera.mapSize[0];
    if (WorldWrap::IsValid(width)) dx = ::remainderf(dx, width);
    const float dy = StreamedAreaFrame ? y - previousY : 0;
    if (StreamedAreaFrame && ((std::fabs(dx) + std::fabs(dy)) * scene->camera.scale > 0.25f ||
            std::fabs(scene->camera.scale - previousScale) > scene->camera.scale * 0.001f))
        CameraInteractionUntil = std::chrono::steady_clock::now() + std::chrono::milliseconds(120);
    PrefetchX = x + std::max(-1500.0f, std::min(1500.0f, dx * 24));
    PrefetchY = y + std::max(-1500.0f, std::min(1500.0f, dy * 24));
    previousX = x; previousY = y; previousScale = scene->camera.scale;
    ++StreamedAreaFrame;
    ++ExtendedBackgroundFrame;
    RefreshAreaRequirements(scene, highDefinition);
    PrepareMapPreviews(scene, preparing);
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
    if (PendingMapUpload.Busy() && (!usefulRequest(UploadKey, UploadEdge)
            || (UploadKey >= 0 && UploadAreaStyleSignature != StreamedAreaAtlases[UploadKey].styleSignature))) {
        PendingMapUpload.Reset();
        clearAttempt(UploadKey);
    }
    UpdateMapResidentBytes();
    const std::uint64_t budget = HighDefinitionBudget();
    if (PendingMapUpload.Busy() && PendingMapUpload.CpuBytes() * 2 + MapDecodeReservation > budget) {
        clearAttempt(UploadKey);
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

            if (!HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) HighDefinitionLoadFailed = true;
            WriteNativeLog("MapStreaming", "Decode failed key=%d edge=%d", completedKey, completedEdge);
        } else {
            const std::uint64_t incoming = decoded.pixels.size() * 2;
            if (incoming <= budget) TrimMapResidencyToBudget(scene, budget - incoming);
            if (incoming > budget || MapResidentBytes.load(std::memory_order_relaxed) > budget - incoming) {
                clearAttempt(completedKey);
            } else {
                UploadKey = completedKey; UploadEdge = completedEdge; UploadBytes = decoded.pixels.size();
                if (completedKey >= 0) {
                    ApplyClosedAreaMaterial(scene, StreamedAreaAtlases[completedKey], decoded);
                    UploadAreaStyleSignature = ClosedAreaSignature(scene, StreamedAreaAtlases[completedKey]);
                    UploadAreaFrames = decoded.frames.empty() ? StreamedAreaAtlases[completedKey].frames : decoded.frames;
                }
                PendingMapUpload.Begin(std::move(decoded));
            }
        }
        decoded = DecodedMapTexture{};
        UpdateMapWorkingBytes();
    }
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
                const int i = -UploadKey - 1;
                ReleaseExtendedBackgroundTile(i);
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
        UpdateMapResidentBytes();
    }

    auto &required = StreamedAreaRequired;
    PrepareAreaAtlasCache(scene, required, policy.areaAtlasBudgetBytes, trimRequested);
    std::uint64_t detailBytes = 0, missingAreaBytes = 0;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (required[i]) atlas.lastUsed = StreamedAreaFrame;
        if (atlas.detail && trimRequested && !required[i]) ReleaseAreaDetail(scene, atlas);
        detailBytes += atlas.detailBytes + (atlas.resource ? atlas.estimatedBytes : 0);
        const std::uint64_t wanted = AreaBytesAtEdge(atlas, atlas.desiredEdge);
        if (required[i] && wanted > atlas.detailBytes) missingAreaBytes += wanted - atlas.detailBytes;
    }
    while (detailBytes + missingAreaBytes > policy.areaAtlasBudgetBytes) {
        int candidate = -1;
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (!atlas.detail || (required[i] && atlas.detailEdge <= atlas.desiredEdge)) continue;
            if (candidate < 0 || required[candidate] > required[i] ||
                (required[candidate] == required[i] && atlas.lastUsed < StreamedAreaAtlases[candidate].lastUsed))
                candidate = static_cast<int>(i);
        }
        if (candidate < 0) break;
        auto &atlas = StreamedAreaAtlases[candidate];
        detailBytes -= std::min(detailBytes, atlas.detailBytes);
        if (required[candidate]) missingAreaBytes += std::min(atlas.detailBytes, AreaBytesAtEdge(atlas, atlas.desiredEdge));
        ReleaseAreaDetail(scene, atlas);
    }
    UpdateMapResidentBytes();
    const auto distance = [scene](const StreamedAreaAtlas &atlas) {
        float dx = std::fabs(atlas.centerX - PrefetchX);
        const float width = scene->camera.mapSize[0];
        if (WorldWrap::IsValid(width)) { dx = std::fmod(dx, width); dx = std::min(dx, width - dx); }
        const float dy = atlas.centerY - PrefetchY;
        return dx * dx + dy * dy;
    };
    const auto chooseAtlas = [&](bool visible) {
        int next = -1;
        float nearest = std::numeric_limits<float>::max();
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (static_cast<bool>(required[i]) != visible || (!visible && !StreamedAreaPreload[i]) ||
                !atlas.preview || atlas.desiredEdge <= atlas.previewEdge || atlas.detailEdge >= atlas.desiredEdge ||
                (atlas.lastLoadAttempt && StreamedAreaFrame - atlas.lastLoadAttempt < 120)) continue;
            const std::uint64_t incoming = AreaBytesAtEdge(atlas, atlas.desiredEdge);
            if (detailBytes - std::min(detailBytes, atlas.detailBytes) + incoming > policy.areaAtlasBudgetBytes) continue;
            const float d = distance(atlas);
            if (d < nearest) { nearest = d; next = static_cast<int>(i); }
        }
        return next;
    };
    const auto queueAtlas = [&](int index) {
        if (index < 0) return;
        auto &atlas = StreamedAreaAtlases[index];
        const auto workingBytes = std::max({AreaBytesAtEdge(atlas, atlas.desiredEdge),
                                           AreaDecodeBytesAtEdge(atlas, atlas.desiredEdge), atlas.minimumDecodeBytes});
        if (QueueStreamedWebp(atlas.textureName.c_str(), atlas.desiredEdge, index, workingBytes, false, atlas.coverage))
            atlas.lastLoadAttempt = StreamedAreaFrame;
    };

    if (MapVisiblePreviewsReady && !MapWebpBusy() && (missingAreaBytes == 0 || StreamedAreaFrame % 2 == 0)) queueAtlas(chooseAtlas(true));
    BackgroundLoadsRemaining = MapVisiblePreviewsReady ? 1 : 0;
    if (scene->background) PrepareBackground(scene->background, &scene->camera);
    if (MapVisiblePreviewsReady && !MapWebpBusy()) queueAtlas(chooseAtlas(true));
    bool missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if (BackgroundDesiredEdge > BackgroundPreviewEdge && (!ExtendedBackgroundImage[i] ||
                (BackgroundDetailEdges[i] != 0 && BackgroundDetailEdges[i] < BackgroundDesiredEdge))) missingBackground = true;
    if (MapVisiblePreviewsReady && !PreparingMapView && !MapWebpBusy() && !pressure && !trimRequested && missingAreaBytes == 0 && !missingBackground)
        queueAtlas(chooseAtlas(false));

    UpdateMapResidentBytes();
    working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if ((!ExtendedBackgroundImage[i] && (!BackgroundPreviewImages[i] || BackgroundDesiredEdge > BackgroundPreviewEdge))
                || (BackgroundDetailEdges[i] != 0
                && BackgroundDetailEdges[i] < BackgroundDesiredEdge)) missingBackground = true;
    const auto &camera = scene->camera;
    HighDefinitionViewReady = MapVisiblePreviewsReady && !missingBackground && !HighDefinitionLoadFailed &&
        std::isfinite(camera.scale) && camera.scale > 0 &&
        std::isfinite(camera.centerPos[0]) && std::isfinite(camera.centerPos[1]) &&
        camera.screenHalfSize[0] > 0 && camera.screenHalfSize[1] > 0 && (!preparing || !camera.isMoving);
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (required[i] && (atlas.preview ? atlas.desiredEdge > atlas.previewEdge && atlas.detailEdge < atlas.desiredEdge : !atlas.resource))
            HighDefinitionViewReady = false;
    }
    for (int id : VisibleAreaIds)
        if (StreamedAreaAtlasById[id] >= 0 && !scene->zoneImage[id]) HighDefinitionViewReady = false;
}
"############], after: r############"static void PrepareAreaDetailEdges(CScene *scene, bool highDefinition, std::uint64_t budget) {
    std::uint64_t projectedBytes = 0;
    const ecGraphics *graphics = ecGraphics::Instance();
    const float pixelsPerUnit = std::max(graphics->layoutToScreenMultiplier[0], graphics->layoutToScreenMultiplier[1])
        * (g_contenscalefactor == 1.0f ? 2.0f : 1.0f);
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (!atlas.preview) continue;
        int edge = highDefinition || StreamedAreaRequired[i] ? atlas.maximumEdge : atlas.previewEdge;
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
    if (!MapWebpBusy()) MapDecodeReservation = 0;
    HighDefinitionLoadFailed = false;
    const bool highDefinition = IsMapHighDefinitionEnabled();
    static float previousX = 0, previousY = 0, previousScale = 0;
    const float x = scene->camera.centerPos[0], y = scene->camera.centerPos[1];
    float dx = StreamedAreaFrame ? x - previousX : 0;
    const float width = scene->camera.mapSize[0];
    if (WorldWrap::IsValid(width)) dx = ::remainderf(dx, width);
    const float dy = StreamedAreaFrame ? y - previousY : 0;
    if (StreamedAreaFrame && ((std::fabs(dx) + std::fabs(dy)) * scene->camera.scale > 0.25f ||
            std::fabs(scene->camera.scale - previousScale) > scene->camera.scale * 0.001f))
        CameraInteractionUntil = std::chrono::steady_clock::now() + std::chrono::milliseconds(120);
    PrefetchX = x + std::max(-1500.0f, std::min(1500.0f, dx * 24));
    PrefetchY = y + std::max(-1500.0f, std::min(1500.0f, dy * 24));
    previousX = x; previousY = y; previousScale = scene->camera.scale;
    ++StreamedAreaFrame;
    ++ExtendedBackgroundFrame;
    RefreshAreaRequirements(scene, highDefinition);
    PrepareMapPreviews(scene, preparing);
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
    if (PendingMapUpload.Busy() && (!usefulRequest(UploadKey, UploadEdge)
            || (UploadKey >= 0 && UploadAreaStyleSignature != StreamedAreaAtlases[UploadKey].styleSignature))) {
        PendingMapUpload.Reset();
        clearAttempt(UploadKey);
    }
    UpdateMapResidentBytes();
    const std::uint64_t budget = HighDefinitionBudget();
    if (PendingMapUpload.Busy() && PendingMapUpload.CpuBytes() * 2 + MapDecodeReservation > budget) {
        clearAttempt(UploadKey);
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

            if (!HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) HighDefinitionLoadFailed = true;
            WriteNativeLog("MapStreaming", "Decode failed key=%d edge=%d", completedKey, completedEdge);
        } else {
            const std::uint64_t incoming = decoded.pixels.size() * 2;
            if (incoming <= budget) TrimMapResidencyToBudget(scene, budget - incoming);
            if (incoming > budget || MapResidentBytes.load(std::memory_order_relaxed) > budget - incoming) {
                clearAttempt(completedKey);
            } else {
                UploadKey = completedKey; UploadEdge = completedEdge; UploadBytes = decoded.pixels.size();
                if (completedKey >= 0) {
                    ApplyClosedAreaMaterial(scene, StreamedAreaAtlases[completedKey], decoded);
                    UploadAreaStyleSignature = ClosedAreaSignature(scene, StreamedAreaAtlases[completedKey]);
                    UploadAreaFrames = decoded.frames.empty() ? StreamedAreaAtlases[completedKey].frames : decoded.frames;
                }
                PendingMapUpload.Begin(std::move(decoded));
            }
        }
        decoded = DecodedMapTexture{};
        UpdateMapWorkingBytes();
    }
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
                const int i = -UploadKey - 1;
                ReleaseExtendedBackgroundTile(i);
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
        UpdateMapResidentBytes();
    }

    auto &required = StreamedAreaRequired;
    PrepareAreaAtlasCache(scene, required, policy.areaAtlasBudgetBytes, trimRequested);
    std::uint64_t detailBytes = 0, missingAreaBytes = 0;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (required[i]) atlas.lastUsed = StreamedAreaFrame;
        if (atlas.detail && trimRequested && !required[i]) ReleaseAreaDetail(scene, atlas);
        detailBytes += atlas.detailBytes + (atlas.resource ? atlas.estimatedBytes : 0);
        const std::uint64_t wanted = AreaBytesAtEdge(atlas, atlas.desiredEdge);
        if (required[i] && wanted > atlas.detailBytes) missingAreaBytes += wanted - atlas.detailBytes;
    }
    while (detailBytes + missingAreaBytes > policy.areaAtlasBudgetBytes) {
        int candidate = -1;
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (!atlas.detail || (required[i] && atlas.detailEdge <= atlas.desiredEdge)) continue;
            if (candidate < 0 || required[candidate] > required[i] ||
                (required[candidate] == required[i] && atlas.lastUsed < StreamedAreaAtlases[candidate].lastUsed))
                candidate = static_cast<int>(i);
        }
        if (candidate < 0) break;
        auto &atlas = StreamedAreaAtlases[candidate];
        detailBytes -= std::min(detailBytes, atlas.detailBytes);
        if (required[candidate]) missingAreaBytes += std::min(atlas.detailBytes, AreaBytesAtEdge(atlas, atlas.desiredEdge));
        ReleaseAreaDetail(scene, atlas);
    }
    UpdateMapResidentBytes();
    const auto distance = [scene](const StreamedAreaAtlas &atlas) {
        float dx = std::fabs(atlas.centerX - PrefetchX);
        const float width = scene->camera.mapSize[0];
        if (WorldWrap::IsValid(width)) { dx = std::fmod(dx, width); dx = std::min(dx, width - dx); }
        const float dy = atlas.centerY - PrefetchY;
        return dx * dx + dy * dy;
    };
    const auto chooseAtlas = [&](bool visible) {
        int next = -1;
        float nearest = std::numeric_limits<float>::max();
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (static_cast<bool>(required[i]) != visible || (!visible && !StreamedAreaPreload[i]) ||
                !atlas.preview || atlas.desiredEdge <= atlas.previewEdge || atlas.detailEdge >= atlas.desiredEdge ||
                (atlas.lastLoadAttempt && StreamedAreaFrame - atlas.lastLoadAttempt < 120)) continue;
            const std::uint64_t incoming = AreaBytesAtEdge(atlas, atlas.desiredEdge);
            if (detailBytes - std::min(detailBytes, atlas.detailBytes) + incoming > policy.areaAtlasBudgetBytes) continue;
            const float d = distance(atlas);
            if (d < nearest) { nearest = d; next = static_cast<int>(i); }
        }
        return next;
    };
    const auto queueAtlas = [&](int index) {
        if (index < 0) return;
        auto &atlas = StreamedAreaAtlases[index];
        const auto workingBytes = std::max({AreaBytesAtEdge(atlas, atlas.desiredEdge),
                                           AreaDecodeBytesAtEdge(atlas, atlas.desiredEdge), atlas.minimumDecodeBytes});
        if (QueueStreamedWebp(atlas.textureName.c_str(), atlas.desiredEdge, index, workingBytes, false, atlas.coverage))
            atlas.lastLoadAttempt = StreamedAreaFrame;
    };

    if (MapVisiblePreviewsReady && !MapWebpBusy() && (missingAreaBytes == 0 || StreamedAreaFrame % 2 == 0)) queueAtlas(chooseAtlas(true));
    BackgroundLoadsRemaining = MapVisiblePreviewsReady ? 1 : 0;
    if (scene->background) PrepareBackground(scene->background, &scene->camera);
    if (MapVisiblePreviewsReady && !MapWebpBusy()) queueAtlas(chooseAtlas(true));
    bool missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if (BackgroundDesiredEdge > BackgroundPreviewEdge && (!ExtendedBackgroundImage[i] ||
                (BackgroundDetailEdges[i] != 0 && BackgroundDetailEdges[i] < BackgroundDesiredEdge))) missingBackground = true;
    if (MapVisiblePreviewsReady && !PreparingMapView && !MapWebpBusy() && !pressure && !trimRequested && missingAreaBytes == 0 && !missingBackground)
        queueAtlas(chooseAtlas(false));

    UpdateMapResidentBytes();
    working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if ((!ExtendedBackgroundImage[i] && (!BackgroundPreviewImages[i] || BackgroundDesiredEdge > BackgroundPreviewEdge))
                || (BackgroundDetailEdges[i] != 0
                && BackgroundDetailEdges[i] < BackgroundDesiredEdge)) missingBackground = true;
    const auto &camera = scene->camera;
    HighDefinitionViewReady = MapVisiblePreviewsReady && !missingBackground && !HighDefinitionLoadFailed &&
        std::isfinite(camera.scale) && camera.scale > 0 &&
        std::isfinite(camera.centerPos[0]) && std::isfinite(camera.centerPos[1]) &&
        camera.screenHalfSize[0] > 0 && camera.screenHalfSize[1] > 0 && (!preparing || !camera.isMoving);
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (required[i] && (atlas.preview ? atlas.desiredEdge > atlas.previewEdge && atlas.detailEdge < atlas.desiredEdge : !atlas.resource))
            HighDefinitionViewReady = false;
    }
    for (int id : VisibleAreaIds)
        if (StreamedAreaAtlasById[id] >= 0 && !scene->zoneImage[id]) HighDefinitionViewReady = false;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"MapPreparationStatus PrepareMapViewStep(CScene *scene) {
    if (!scene || scene != StreamedAreaScene) return MapPreparationStatus::Failed;
    scene->camera.Upate(1.0f / 60.0f);
    ScopedEffectiveCameraScale effective(scene->camera);
    PreparingMapView = true;
    UpdateVisibleAreaImages(scene, true);
    PreparingMapView = false;
    if (HighDefinitionLoadFailed) return MapPreparationStatus::Failed;
    if (HighDefinitionViewReady) {
        WriteNativeLog("MapStreaming", "initial view ready background=%zu atlases=%zu totalAtlases=%zu overviewReady=%d",
            VisibleBackgroundTiles.size(), static_cast<size_t>(std::count(StreamedAreaRequired.begin(), StreamedAreaRequired.end(), 1)),
            StreamedAreaAtlases.size(), MapOverviewReady);
        return MapPreparationStatus::Ready;
    }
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
    result->width = scene->areaMark.size[0]; result->height = scene->areaMark.size[1];
    if (!scene->areaMark.mark || result->width <= 0 || result->height <= 0) return {};
    result->land.resize(scene->areaCount);
    for (int id = 0; id < scene->areaCount; ++id)
        result->land[id] = scene->areaData[id].Type != TERRAIN_TYPE::WATER_SEA;
    char fileName[32];
    snprintf(fileName, sizeof(fileName), "areatax%d.xml", mapId);
    TiXmlDocument document(GetPath(fileName, nullptr));
    if (document.LoadFile(TIXML_ENCODING_UNKNOWN)) {
        const auto root = document.FirstChildElement("areas");
        for (auto area = root ? root->FirstChildElement("area") : nullptr; area; area = area->NextSiblingElement("area")) {
            int id = -1;
            const char *terrain = area->Attribute("visualTerrain");
            if (!terrain || area->QueryIntAttribute("id", &id) != TIXML_SUCCESS || id < 0 || id >= scene->areaCount) continue;
            if (std::strcmp(terrain, "land") == 0) result->land[id] = 1;
            else if (std::strcmp(terrain, "sea") == 0) result->land[id] = 0;
            else { result->land[id] = 0; WriteNativeLog("MapCoverage", "invalid visual terrain area=%d; keeping native alpha", id); }
        }
    }
    const int width = result->width, height = result->height;
    auto &distance = result->clearance;
    distance.resize(static_cast<size_t>(width) * height);
    for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
        const size_t index = static_cast<size_t>(y) * width + x;
        const int id = scene->areaMark.mark[index];
        distance[index] = id >= 0 && id < scene->areaCount && result->land[id]
            ? static_cast<unsigned char>(std::min({255, x+1, y+1, width-x, height-y})) : 0;
    }
    const auto relax = [&](int x, int y, int nx, int ny) {
        if (nx < 0 || ny < 0 || nx >= width || ny >= height) return;
        auto &value = distance[static_cast<size_t>(y) * width + x];
        value = static_cast<unsigned char>(std::min<int>(value, 1 + distance[static_cast<size_t>(ny) * width + nx]));
    };
    for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
        relax(x,y,x-1,y); relax(x,y,x-1,y-1); relax(x,y,x,y-1); relax(x,y,x+1,y-1);
    }
    for (int y = height-1; y >= 0; --y) for (int x = width-1; x >= 0; --x) {
        relax(x,y,x+1,y); relax(x,y,x+1,y+1); relax(x,y,x,y+1); relax(x,y,x-1,y+1);
    }
    for (unsigned char value : distance) result->signature = (result->signature ^ value) * 1099511628211ULL;
    for (unsigned char value : result->land) result->signature = (result->signature ^ value) * 1099511628211ULL;
    WriteNativeLog("MapCoverage", "interior alpha v1 map=%d grid=%dx%d bytes=%zu", mapId, width, height, distance.size());
    return result;
}

void CScene::InitAreaImage(int MapID) {
    ResetFogOfWarCache();
    ReleaseStreamedAreaImages(StreamedAreaScene);
    ResetMapRenderView();
    AreaSpatialIndex.Build(this);
    StreamedAreaScene = this;
    StreamedAreaFrame = 0;
    const int areaCount = static_cast<int>(this->areaList.size());
    MapInterior = PrepareMapInteriorCoverage(this, MapID);
    CameraInteractionUntil = {};
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    StreamedAreaAtlasById.assign(areaCount, -1);
    StreamedAreaScaleById.assign(areaCount, 1.0f);
    this->zoneImage = new ecImage *[areaCount];
    for (int areaId = 0; areaId < areaCount; areaId++) this->zoneImage[areaId] = nullptr;

    const int mapWidth = static_cast<int>(this->areaMark.size[0] * 8.0f);
    const int mapHeight = static_cast<int>(this->areaMark.size[1] * 8.0f);
    const int zoneCount = ((mapWidth - 1) / 1000 + 1) * ((mapHeight - 1) / 1000 + 1);
    char fileName[32];
    int indexedCount = 0;
    for (int zone = 1; zone <= zoneCount; zone++) {
        if (g_contenscalefactor == 1.0f) {
            snprintf(fileName, sizeof(fileName), "m%d_zone%d.xml", MapID, zone);
            if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
        } else {
            for (int part = 1; part <= 2; part++) {
                snprintf(fileName, sizeof(fileName), "m%d_zone%d_%d.xml", MapID, zone, part);
                if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
            }
        }
    }
    const int standaloneCount = IndexStandaloneAreaMasks(this, MapID, areaCount);
    WriteNativeLog("MapStreaming", "indexed map=%d atlases=%d standaloneMasks=%d", MapID, indexedCount, standaloneCount);
    printf("indexed num zone atlas = %d\n", indexedCount);
    int previewEdge = 128;
    while (previewEdge > 16 && StreamedAreaAtlases.size() * previewEdge * previewEdge * 4 > 12 * 1024 * 1024) previewEdge /= 2;
    AreaPreviewEdge = previewEdge;
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "deferred area previews atlases=%d edge=%d", indexedCount, previewEdge);
    int closedCount = 0;
    for (const CArea *area : this->areaList)
        if (area && !area->info.enable && !area->info.sea) ++closedCount;
    WriteNativeLog("ClosedLand", "Native material ready map=%d closedLand=%d source=%dx%d",
                   MapID, closedCount, ClosedLandMaterialSource().width, ClosedLandMaterialSource().height);
}
"############], after: r############"MapPreparationStatus PrepareMapViewStep(CScene *scene) {
    if (!scene || scene != StreamedAreaScene) return MapPreparationStatus::Failed;
    scene->camera.Upate(1.0f / 60.0f);
    ScopedEffectiveCameraScale effective(scene->camera);
    PreparingMapView = true;
    UpdateVisibleAreaImages(scene, true);
    PreparingMapView = false;
    if (HighDefinitionLoadFailed) return MapPreparationStatus::Failed;
    if (MapOverviewReady && HighDefinitionViewReady) {
        WriteNativeLog("MapStreaming", "complete overview and initial detail ready background=%zu atlases=%zu totalAtlases=%zu overviewReady=%d",
            VisibleBackgroundTiles.size(), static_cast<size_t>(std::count(StreamedAreaRequired.begin(), StreamedAreaRequired.end(), 1)),
            StreamedAreaAtlases.size(), MapOverviewReady);
        return MapPreparationStatus::Ready;
    }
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
    result->width = scene->areaMark.size[0]; result->height = scene->areaMark.size[1];
    if (!scene->areaMark.mark || result->width <= 0 || result->height <= 0) return {};
    result->land.resize(scene->areaCount);
    for (int id = 0; id < scene->areaCount; ++id)
        result->land[id] = scene->areaData[id].Type != TERRAIN_TYPE::WATER_SEA;
    char fileName[32];
    snprintf(fileName, sizeof(fileName), "areatax%d.xml", mapId);
    TiXmlDocument document(GetPath(fileName, nullptr));
    if (document.LoadFile(TIXML_ENCODING_UNKNOWN)) {
        const auto root = document.FirstChildElement("areas");
        for (auto area = root ? root->FirstChildElement("area") : nullptr; area; area = area->NextSiblingElement("area")) {
            int id = -1;
            const char *terrain = area->Attribute("visualTerrain");
            if (!terrain || area->QueryIntAttribute("id", &id) != TIXML_SUCCESS || id < 0 || id >= scene->areaCount) continue;
            if (std::strcmp(terrain, "land") == 0) result->land[id] = 1;
            else if (std::strcmp(terrain, "sea") == 0) result->land[id] = 0;
            else { result->land[id] = 0; WriteNativeLog("MapCoverage", "invalid visual terrain area=%d; keeping native alpha", id); }
        }
    }
    const int width = result->width, height = result->height;
    auto &distance = result->clearance;
    distance.resize(static_cast<size_t>(width) * height);
    for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
        const size_t index = static_cast<size_t>(y) * width + x;
        const int id = scene->areaMark.mark[index];
        distance[index] = id >= 0 && id < scene->areaCount && result->land[id]
            ? static_cast<unsigned char>(std::min({255, x+1, y+1, width-x, height-y})) : 0;
    }
    const auto relax = [&](int x, int y, int nx, int ny) {
        if (nx < 0 || ny < 0 || nx >= width || ny >= height) return;
        auto &value = distance[static_cast<size_t>(y) * width + x];
        value = static_cast<unsigned char>(std::min<int>(value, 1 + distance[static_cast<size_t>(ny) * width + nx]));
    };
    for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
        relax(x,y,x-1,y); relax(x,y,x-1,y-1); relax(x,y,x,y-1); relax(x,y,x+1,y-1);
    }
    for (int y = height-1; y >= 0; --y) for (int x = width-1; x >= 0; --x) {
        relax(x,y,x+1,y); relax(x,y,x+1,y+1); relax(x,y,x,y+1); relax(x,y,x-1,y+1);
    }
    for (unsigned char value : distance) result->signature = (result->signature ^ value) * 1099511628211ULL;
    for (unsigned char value : result->land) result->signature = (result->signature ^ value) * 1099511628211ULL;
    WriteNativeLog("MapCoverage", "interior alpha v1 map=%d grid=%dx%d bytes=%zu", mapId, width, height, distance.size());
    return result;
}

void CScene::InitAreaImage(int MapID) {
    ResetFogOfWarCache();
    ReleaseStreamedAreaImages(StreamedAreaScene);
    ResetMapRenderView();
    AreaSpatialIndex.Build(this);
    StreamedAreaScene = this;
    StreamedAreaFrame = 0;
    const int areaCount = static_cast<int>(this->areaList.size());
    MapInterior = PrepareMapInteriorCoverage(this, MapID);
    CameraInteractionUntil = {};
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    StreamedAreaAtlasById.assign(areaCount, -1);
    StreamedAreaScaleById.assign(areaCount, 1.0f);
    this->zoneImage = new ecImage *[areaCount];
    for (int areaId = 0; areaId < areaCount; areaId++) this->zoneImage[areaId] = nullptr;

    const int mapWidth = static_cast<int>(this->areaMark.size[0] * 8.0f);
    const int mapHeight = static_cast<int>(this->areaMark.size[1] * 8.0f);
    const int zoneCount = ((mapWidth - 1) / 1000 + 1) * ((mapHeight - 1) / 1000 + 1);
    char fileName[32];
    int indexedCount = 0;
    for (int zone = 1; zone <= zoneCount; zone++) {
        if (g_contenscalefactor == 1.0f) {
            snprintf(fileName, sizeof(fileName), "m%d_zone%d.xml", MapID, zone);
            if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
        } else {
            for (int part = 1; part <= 2; part++) {
                snprintf(fileName, sizeof(fileName), "m%d_zone%d_%d.xml", MapID, zone, part);
                if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
            }
        }
    }
    const int standaloneCount = IndexStandaloneAreaMasks(this, MapID, areaCount);
    WriteNativeLog("MapStreaming", "indexed map=%d atlases=%d standaloneMasks=%d", MapID, indexedCount, standaloneCount);
    printf("indexed num zone atlas = %d\n", indexedCount);
    int previewEdge = 128;
    while (previewEdge > 16 && StreamedAreaAtlases.size() * previewEdge * previewEdge * 4 > 12 * 1024 * 1024) previewEdge /= 2;
    AreaPreviewEdge = previewEdge;
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "deferred area previews atlases=%d edge=%d", indexedCount, previewEdge);
    int closedCount = 0;
    for (const CArea *area : this->areaList)
        if (area && !area->info.enable && !area->info.sea) ++closedCount;
    WriteNativeLog("ClosedLand", "Native material ready map=%d closedLand=%d source=%dx%d",
                   MapID, closedCount, ClosedLandMaterialSource().width, ClosedLandMaterialSource().height);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"namespace {
const std::uint64_t DiskBudget = 64ULL * 1024 * 1024;
const std::size_t EntryLimit = 4 * 1024 * 1024;
"############], after: r############"namespace {
const std::uint64_t DiskBudget = 256ULL * 1024 * 1024;
const std::size_t EntryLimit = 4 * 1024 * 1024;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"std::mutex cacheMutex;
std::string directory, apkIdentity;
std::map<std::string, Entry> entries;
std::set<std::pair<std::uint64_t, std::string>> ages;
std::uint64_t diskBytes = 0, accessCounter = 0, hits = 0, misses = 0;
bool indexed = false, writeFailureReported = false;

std::uint64_t Hash(const void *data, std::size_t count, std::uint64_t value = 1469598103934665603ULL) {
    const auto *bytes = static_cast<const unsigned char *>(data);
    for (std::size_t i = 0; i < count; ++i) value = (value ^ bytes[i]) * 1099511628211ULL;
    return value;
}

template<class T> void Append(std::vector<unsigned char> &bytes, const T &value) {
    const auto *begin = reinterpret_cast<const unsigned char *>(&value);
    bytes.insert(bytes.end(), begin, begin + sizeof(value));
}

template<class T> bool Read(const std::vector<unsigned char> &bytes, std::size_t &offset, T &value) {
    if (offset > bytes.size() || sizeof(value) > bytes.size() - offset) return false;
    std::memcpy(&value, bytes.data() + offset, sizeof(value));
    offset += sizeof(value);
    return true;
}

void AppendFrame(std::vector<unsigned char> &bytes, const MapAtlasFrame &frame) {
    Append(bytes, static_cast<std::int32_t>(frame.areaId));
    for (float value : {frame.rect.x, frame.rect.y, frame.rect.w, frame.rect.h, frame.rect.refx, frame.rect.refy})
        Append(bytes, value);
}

bool CacheName(const std::string &name) {
    return name.size() == 20 && name.compare(16, 4, ".bin") == 0 &&
        std::all_of(name.begin(), name.begin() + 16, [](char c) { return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'); });
}

bool RemoveEntry(std::map<std::string, Entry>::iterator entry) {
    if (::unlink((directory + "/" + entry->first).c_str()) != 0 && errno != ENOENT) return false;
    diskBytes -= entry->second.bytes;
    ages.erase({entry->second.used, entry->first});
    entries.erase(entry);
    return true;
}

bool MakeRoom(std::uint64_t incoming) {
    while (!entries.empty() && (diskBytes + incoming > DiskBudget || entries.size() >= FileLimit)) {
        const auto oldest = entries.find(ages.begin()->second);
        if (!RemoveEntry(oldest)) return false;
    }
    return diskBytes + incoming <= DiskBudget;
}

bool EnsureDirectory() {
    if (directory.empty()) return false;
    if (indexed) return true;
    if (::mkdir(directory.c_str(), 0700) != 0 && errno != EEXIST) return false;
    DIR *dir = ::opendir(directory.c_str());
    if (!dir) return false;
    while (dirent *entry = ::readdir(dir)) {
        const std::string name(entry->d_name);
        if (!CacheName(name)) continue;
        struct stat status{};
        if (::stat((directory + "/" + name).c_str(), &status) != 0 || !S_ISREG(status.st_mode)) continue;
        const auto used = static_cast<std::uint64_t>(std::max<time_t>(0, status.st_mtime));
        entries[name] = {static_cast<std::uint64_t>(status.st_size), used};
        ages.emplace(used, name);
        diskBytes += status.st_size;
        accessCounter = std::max(accessCounter, used);
    }
    ::closedir(dir);
    indexed = true;
    return MakeRoom(0);
}
"############], after: r############"std::mutex cacheMutex;
std::string directory;
std::map<std::string, Entry> entries;
std::set<std::pair<std::uint64_t, std::string>> ages;
std::uint64_t diskBytes = 0, accessCounter = 0, hits = 0, misses = 0;
bool indexed = false, writeFailureReported = false;

std::uint64_t Hash(const void *data, std::size_t count, std::uint64_t value = 1469598103934665603ULL) {
    const auto *bytes = static_cast<const unsigned char *>(data);
    for (std::size_t i = 0; i < count; ++i) value = (value ^ bytes[i]) * 1099511628211ULL;
    return value;
}

template<class T> void Append(std::vector<unsigned char> &bytes, const T &value) {
    const auto *begin = reinterpret_cast<const unsigned char *>(&value);
    bytes.insert(bytes.end(), begin, begin + sizeof(value));
}

template<class T> bool Read(const std::vector<unsigned char> &bytes, std::size_t &offset, T &value) {
    if (offset > bytes.size() || sizeof(value) > bytes.size() - offset) return false;
    std::memcpy(&value, bytes.data() + offset, sizeof(value));
    offset += sizeof(value);
    return true;
}

void AppendFrame(std::vector<unsigned char> &bytes, const MapAtlasFrame &frame) {
    Append(bytes, static_cast<std::int32_t>(frame.areaId));
    for (float value : {frame.rect.x, frame.rect.y, frame.rect.w, frame.rect.h, frame.rect.refx, frame.rect.refy})
        Append(bytes, value);
}

bool CacheName(const std::string &name) {
    return name.size() == 20 && name.compare(16, 4, ".bin") == 0 &&
        std::all_of(name.begin(), name.begin() + 16, [](char c) { return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'); });
}

bool RemoveEntry(std::map<std::string, Entry>::iterator entry) {
    if (::unlink((directory + "/" + entry->first).c_str()) != 0 && errno != ENOENT) return false;
    diskBytes -= entry->second.bytes;
    ages.erase({entry->second.used, entry->first});
    entries.erase(entry);
    return true;
}

bool MakeRoom(std::uint64_t incoming) {
    while (!entries.empty() && (diskBytes + incoming > DiskBudget || entries.size() >= FileLimit)) {
        const auto oldest = entries.find(ages.begin()->second);
        if (!RemoveEntry(oldest)) return false;
    }
    return diskBytes + incoming <= DiskBudget;
}

bool EnsureDirectory() {
    if (directory.empty()) return false;
    if (indexed) return true;
    if (::mkdir(directory.c_str(), 0700) != 0 && errno != EEXIST) return false;
    DIR *dir = ::opendir(directory.c_str());
    if (!dir) return false;
    while (dirent *entry = ::readdir(dir)) {
        const std::string name(entry->d_name);
        if (!CacheName(name)) continue;
        struct stat status{};
        if (::stat((directory + "/" + name).c_str(), &status) != 0 || !S_ISREG(status.st_mode)) continue;
        const auto used = static_cast<std::uint64_t>(std::max<time_t>(0, status.st_mtime));
        entries[name] = {static_cast<std::uint64_t>(status.st_size), used};
        ages.emplace(used, name);
        diskBytes += status.st_size;
        accessCounter = std::max(accessCounter, used);
    }
    ::closedir(dir);
    indexed = true;
    return MakeRoom(0);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"std::string MapPreviewCacheKey(const std::vector<unsigned char> &source, int density, int edge,
                               bool cropBackground, const MapAtlasCoverage *coverage) {
    std::vector<unsigned char> bytes;
    {
        std::lock_guard<std::mutex> lock(cacheMutex);
        Append(bytes, Hash(apkIdentity.data(), apkIdentity.size()));
    }
    Append(bytes, Hash(source.data(), source.size()));
    Append(bytes, static_cast<std::uint64_t>(source.size()));
    Append(bytes, static_cast<std::int32_t>(density));
    Append(bytes, static_cast<std::int32_t>(edge));
    Append(bytes, static_cast<std::uint32_t>(cropBackground));
    Append(bytes, static_cast<std::uint32_t>(coverage ? coverage->maximumTextureEdge : 0));
    if (coverage) {
        Append(bytes, static_cast<std::uint32_t>(1));
        Append(bytes, coverage->interior ? coverage->interior->signature : std::uint64_t(0));
        Append(bytes, coverage->interior ? coverage->interior->width : 0);
        Append(bytes, coverage->interior ? coverage->interior->height : 0);
    }
    if (coverage) for (const auto &frame : coverage->frames) {
        AppendFrame(bytes, frame.frame);
        for (double value : {frame.worldX, frame.worldY, frame.worldWidth, frame.worldHeight, frame.worldScale}) Append(bytes, value);
    }
    char key[21];
    ::snprintf(key, sizeof(key), "%016llx.bin", static_cast<unsigned long long>(Hash(bytes.data(), bytes.size())));
    return key;
}
"############], after: r############"std::string MapPreviewCacheKey(const std::vector<unsigned char> &source, int density, int edge,
                               bool cropBackground, const MapAtlasCoverage *coverage) {
    std::vector<unsigned char> bytes;
    // Source bytes and the complete layout already identify the result. APK
    // timestamps change on every update and needlessly invalidate every tile.
    Append(bytes, static_cast<std::uint32_t>(2));
    Append(bytes, Hash(source.data(), source.size()));
    Append(bytes, static_cast<std::uint64_t>(source.size()));
    Append(bytes, static_cast<std::int32_t>(density));
    Append(bytes, static_cast<std::int32_t>(edge));
    Append(bytes, static_cast<std::uint32_t>(cropBackground));
    Append(bytes, static_cast<std::uint32_t>(coverage ? coverage->maximumTextureEdge : 0));
    if (coverage) {
        Append(bytes, static_cast<std::uint32_t>(1));
        Append(bytes, coverage->interior ? coverage->interior->signature : std::uint64_t(0));
        Append(bytes, coverage->interior ? coverage->interior->width : 0);
        Append(bytes, coverage->interior ? coverage->interior->height : 0);
    }
    if (coverage) for (const auto &frame : coverage->frames) {
        AppendFrame(bytes, frame.frame);
        for (double value : {frame.worldX, frame.worldY, frame.worldWidth, frame.worldHeight, frame.worldScale}) Append(bytes, value);
    }
    char key[21];
    ::snprintf(key, sizeof(key), "%016llx.bin", static_cast<unsigned long long>(Hash(bytes.data(), bytes.size())));
    return key;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"void ConfigureMapPreviewCache(const char *path, const char *identity) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    const std::string next = path && *path ? std::string(path) + "/map-previews-v1" : std::string();
    apkIdentity = identity ? identity : "";
    if (next == directory) return;
    directory = next;
    entries.clear();
    ages.clear();
    diskBytes = accessCounter = hits = misses = 0;
    indexed = writeFailureReported = false;
}

bool ReadMapPreviewCache(const std::string &key, DecodedMapTexture &decoded) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    ++misses;
    if (!EnsureDirectory()) return false;
    const auto entry = entries.find(key);
    if (entry == entries.end()) return false;
    if (entry->second.bytes < 56 || entry->second.bytes > EntryLimit) { RemoveEntry(entry); return false; }
    std::vector<unsigned char> bytes(static_cast<std::size_t>(entry->second.bytes));
    FILE *file = std::fopen((directory + "/" + key).c_str(), "rb");
    if (!file) { RemoveEntry(entry); return false; }
    const bool read = std::fread(bytes.data(), 1, bytes.size(), file) == bytes.size() && std::fgetc(file) == EOF;
    std::fclose(file);
    std::uint64_t checksum = 0;
    std::size_t offset = bytes.size() - sizeof(checksum);
    Read(bytes, offset, checksum);
    if (!read || checksum != Hash(bytes.data(), bytes.size() - sizeof(checksum))) { RemoveEntry(entry); return false; }
    bytes.resize(bytes.size() - sizeof(checksum));
    offset = 0;
    std::uint32_t header[10];
    for (auto &value : header) if (!Read(bytes, offset, value)) return false;
    if (header[0] != 0x3150434d || !header[1] || !header[2] || header[1] > 4096 || header[2] > 4096 ||
        !header[3] || !header[4] || header[3] > 1048576 || header[4] > 1048576 ||
        (header[5] != 1 && header[5] != 2) || !header[6] || !header[7] || header[6] > 4096 || header[7] > 4096 ||
        header[8] > 65536 || header[9] != static_cast<std::uint64_t>(header[1]) * header[2] * 4 ||
        bytes.size() != 48ULL + header[8] * 28ULL + header[9]) { RemoveEntry(entry); return false; }
    DecodedMapTexture result;
    result.width = header[1]; result.height = header[2];
    result.sourceWidth = header[3]; result.sourceHeight = header[4]; result.density = header[5];
    result.originalWidth = header[6]; result.originalHeight = header[7];
    Read(bytes, offset, result.minimumDecodeBytes);
    result.frames.resize(header[8]);
    for (auto &frame : result.frames) {
        std::int32_t id;
        Read(bytes, offset, id); frame.areaId = id;
        for (float *value : {&frame.rect.x, &frame.rect.y, &frame.rect.w, &frame.rect.h, &frame.rect.refx, &frame.rect.refy}) {
            Read(bytes, offset, *value);
            if (!std::isfinite(*value)) { RemoveEntry(entry); return false; }
        }
        const auto &r = frame.rect;
        if (id < 0 || r.x < 0 || r.y < 0 || r.w <= 0 || r.h <= 0 ||
            (r.x + r.w) * result.density > result.sourceWidth ||
            (r.y + r.h) * result.density > result.sourceHeight) { RemoveEntry(entry); return false; }
    }
    result.pixels.assign(bytes.begin() + offset, bytes.end());
    decoded = std::move(result);
    ages.erase({entry->second.used, key});
    entry->second.used = ++accessCounter;
    ages.emplace(entry->second.used, key);
    ++hits; --misses;
    return true;
}

void WriteMapPreviewCache(const std::string &key, const DecodedMapTexture &decoded) {
    if (decoded.pixels.empty() || 56ULL + decoded.frames.size() * 28ULL + decoded.pixels.size() > EntryLimit) return;
    std::lock_guard<std::mutex> lock(cacheMutex);
    if (!EnsureDirectory()) return;
    if (entries.count(key)) return;
    std::vector<unsigned char> bytes;
    const std::uint32_t header[] = {0x3150434d, static_cast<std::uint32_t>(decoded.width), static_cast<std::uint32_t>(decoded.height),
        static_cast<std::uint32_t>(decoded.sourceWidth), static_cast<std::uint32_t>(decoded.sourceHeight),
        static_cast<std::uint32_t>(decoded.density), static_cast<std::uint32_t>(decoded.originalWidth),
        static_cast<std::uint32_t>(decoded.originalHeight), static_cast<std::uint32_t>(decoded.frames.size()),
        static_cast<std::uint32_t>(decoded.pixels.size())};
    for (auto value : header) Append(bytes, value);
    Append(bytes, decoded.minimumDecodeBytes);
    for (const auto &frame : decoded.frames) AppendFrame(bytes, frame);
    bytes.insert(bytes.end(), decoded.pixels.begin(), decoded.pixels.end());
    Append(bytes, Hash(bytes.data(), bytes.size()));
    if (!MakeRoom(bytes.size())) return;
    const std::string path = directory + "/" + key, temporary = directory + "/pending.tmp";
    FILE *file = std::fopen(temporary.c_str(), "wb");
    bool saved = false;
    if (file) {
        saved = std::fwrite(bytes.data(), 1, bytes.size(), file) == bytes.size();
        if (std::fclose(file) != 0) saved = false;
        if (saved) saved = std::rename(temporary.c_str(), path.c_str()) == 0;
    }
    if (saved) {
        entries[key] = {bytes.size(), ++accessCounter};
        ages.emplace(accessCounter, key);
        diskBytes += bytes.size();
    }
    else {
        ::unlink(temporary.c_str());
        if (!writeFailureReported) WriteNativeLog("MapPreviewCache", "cache write unavailable; using decoded source");
        writeFailureReported = true;
    }
}
"############], after: r############"void ConfigureMapPreviewCache(const char *path, const char *identity) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    const std::string next = path && *path ? std::string(path) + "/map-previews-v1" : std::string();
    (void)identity; // Retain the existing JNI/API contract for historical callers.
    if (next == directory) return;
    directory = next;
    entries.clear();
    ages.clear();
    diskBytes = accessCounter = hits = misses = 0;
    indexed = writeFailureReported = false;
}

bool ReadMapPreviewCache(const std::string &key, DecodedMapTexture &decoded) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    ++misses;
    if (!EnsureDirectory()) return false;
    const auto entry = entries.find(key);
    if (entry == entries.end()) return false;
    if (entry->second.bytes < 56 || entry->second.bytes > EntryLimit) { RemoveEntry(entry); return false; }
    std::vector<unsigned char> bytes(static_cast<std::size_t>(entry->second.bytes));
    FILE *file = std::fopen((directory + "/" + key).c_str(), "rb");
    if (!file) { RemoveEntry(entry); return false; }
    const bool read = std::fread(bytes.data(), 1, bytes.size(), file) == bytes.size() && std::fgetc(file) == EOF;
    std::fclose(file);
    std::uint64_t checksum = 0;
    std::size_t offset = bytes.size() - sizeof(checksum);
    Read(bytes, offset, checksum);
    if (!read || checksum != Hash(bytes.data(), bytes.size() - sizeof(checksum))) { RemoveEntry(entry); return false; }
    bytes.resize(bytes.size() - sizeof(checksum));
    offset = 0;
    std::uint32_t header[10];
    for (auto &value : header) if (!Read(bytes, offset, value)) return false;
    if (header[0] != 0x3150434d || !header[1] || !header[2] || header[1] > 4096 || header[2] > 4096 ||
        !header[3] || !header[4] || header[3] > 1048576 || header[4] > 1048576 ||
        (header[5] != 1 && header[5] != 2) || !header[6] || !header[7] || header[6] > 4096 || header[7] > 4096 ||
        header[8] > 65536 || header[9] != static_cast<std::uint64_t>(header[1]) * header[2] * 4 ||
        bytes.size() != 48ULL + header[8] * 28ULL + header[9]) { RemoveEntry(entry); return false; }
    DecodedMapTexture result;
    result.width = header[1]; result.height = header[2];
    result.sourceWidth = header[3]; result.sourceHeight = header[4]; result.density = header[5];
    result.originalWidth = header[6]; result.originalHeight = header[7];
    Read(bytes, offset, result.minimumDecodeBytes);
    result.frames.resize(header[8]);
    for (auto &frame : result.frames) {
        std::int32_t id;
        Read(bytes, offset, id); frame.areaId = id;
        for (float *value : {&frame.rect.x, &frame.rect.y, &frame.rect.w, &frame.rect.h, &frame.rect.refx, &frame.rect.refy}) {
            Read(bytes, offset, *value);
            if (!std::isfinite(*value)) { RemoveEntry(entry); return false; }
        }
        const auto &r = frame.rect;
        if (id < 0 || r.x < 0 || r.y < 0 || r.w <= 0 || r.h <= 0 ||
            (r.x + r.w) * result.density > result.sourceWidth ||
            (r.y + r.h) * result.density > result.sourceHeight) { RemoveEntry(entry); return false; }
    }
    result.pixels.assign(bytes.begin() + offset, bytes.end());
    decoded = std::move(result);
    ages.erase({entry->second.used, key});
    entry->second.used = ++accessCounter;
    ages.emplace(entry->second.used, key);
    ++hits; --misses;
    return true;
}

void WriteMapPreviewCache(const std::string &key, const DecodedMapTexture &decoded) {
    if (decoded.pixels.empty() || 56ULL + decoded.frames.size() * 28ULL + decoded.pixels.size() > EntryLimit) return;
    std::lock_guard<std::mutex> lock(cacheMutex);
    if (!EnsureDirectory()) return;
    if (entries.count(key)) return;
    std::vector<unsigned char> bytes;
    const std::uint32_t header[] = {0x3150434d, static_cast<std::uint32_t>(decoded.width), static_cast<std::uint32_t>(decoded.height),
        static_cast<std::uint32_t>(decoded.sourceWidth), static_cast<std::uint32_t>(decoded.sourceHeight),
        static_cast<std::uint32_t>(decoded.density), static_cast<std::uint32_t>(decoded.originalWidth),
        static_cast<std::uint32_t>(decoded.originalHeight), static_cast<std::uint32_t>(decoded.frames.size()),
        static_cast<std::uint32_t>(decoded.pixels.size())};
    for (auto value : header) Append(bytes, value);
    Append(bytes, decoded.minimumDecodeBytes);
    for (const auto &frame : decoded.frames) AppendFrame(bytes, frame);
    bytes.insert(bytes.end(), decoded.pixels.begin(), decoded.pixels.end());
    Append(bytes, Hash(bytes.data(), bytes.size()));
    if (!MakeRoom(bytes.size())) return;
    const std::string path = directory + "/" + key, temporary = directory + "/pending.tmp";
    FILE *file = std::fopen(temporary.c_str(), "wb");
    bool saved = false;
    if (file) {
        saved = std::fwrite(bytes.data(), 1, bytes.size(), file) == bytes.size();
        if (std::fclose(file) != 0) saved = false;
        if (saved) saved = std::rename(temporary.c_str(), path.c_str()) == 0;
    }
    if (saved) {
        entries[key] = {bytes.size(), ++accessCounter};
        ages.emplace(accessCounter, key);
        diskBytes += bytes.size();
    }
    else {
        ::unlink(temporary.c_str());
        if (!writeFailureReported) WriteNativeLog("MapPreviewCache", "cache write unavailable; using decoded source");
        writeFailureReported = true;
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapTextureDecode.cpp", before: &[r############"ecTexture *AllocateMapTexture(const DecodedMapTexture &decoded, const unsigned char *pixels) {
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
    texture->xC = 1.0f;
    texture->handle = handle;
    return texture;
}

ecTexture *UploadMapTexture(const DecodedMapTexture &decoded) {
    return AllocateMapTexture(decoded, decoded.pixels.data());
}
"############], after: r############"ecTexture *AllocateMapTexture(const DecodedMapTexture &decoded, const unsigned char *pixels) {
    if (decoded.pixels.empty()) return nullptr;
    TextureUploadScope upload;
    if (!ClearPrecedingTextureErrors()) return nullptr;
    GLuint handle = 0;
    glGenTextures(1, &handle);
    if (!handle) { ReportMapTextureError("create", glGetError()); return nullptr; }
    glBindTexture(GL_TEXTURE_2D, handle);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    // These are displayed colors/alpha, not the integer area-ID hit map.
    // Each area already has isolated, extruded gutters for linear sampling.
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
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
    texture->xC = 1.0f;
    texture->handle = handle;
    return texture;
}

ecTexture *UploadMapTexture(const DecodedMapTexture &decoded) {
    return AllocateMapTexture(decoded, decoded.pixels.data());
}
"############ },
];
