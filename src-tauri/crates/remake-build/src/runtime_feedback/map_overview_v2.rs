use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"static bool PreparingMapView = false;
static std::uint64_t MapTextureProgress = 0, PreparationProgress = 0;
"############], after: r############"static bool PreparingMapView = false;
static bool MapOverviewReady = false;
static std::uint64_t MapTextureProgress = 0, PreparationProgress = 0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"static bool LoadExtendedBackgroundTile(int index) {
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
    if (!BackgroundPreviewImages[index]) {
        // Initial previews use the same per-frame budget as detail requests.
        // Loading every tile here during Init blocks Android lifecycle events.
        ecTexture *preview = LoadMapTilePreview(ExtendedBackgroundMapId, index + 1, BackgroundPreviewEdge,
            &BackgroundNativeEdges[index], &BackgroundMinimumDecodeBytes[index]);
        if (preview) {
            BackgroundPreviewTextures[index] = preview;
            BackgroundPreviewImages[index] = new ecImage(preview, 0, 0, BackgroundPreviewEdge, BackgroundPreviewEdge);
            ++MapTextureProgress;
            RecountMapTextureProfile();
        }
    }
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
"############], after: r############"static bool LoadExtendedBackgroundTile(int index) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"void CBackground::Init(int MapID, int TotalX, int TotalY, int TotalW, int TotalH, float EnableX,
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
"############], after: r############"void CBackground::Init(int MapID, int TotalX, int TotalY, int TotalW, int TotalH, float EnableX,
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

static void RefreshClosedAreaPreviews(CScene *scene) {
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
    // Keep a complete low-resolution layer; only detail residency follows the camera.
    for (bool visible : {true, false}) {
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
    for (size_t i = 0; i < ExtendedBackgroundEligible.size(); ++i)
        if (ExtendedBackgroundEligible[i] && !BackgroundPreviewImages[i] && !ExtendedBackgroundImage[i]) MapOverviewReady = false;
    for (const auto &atlas : StreamedAreaAtlases)
        if (!atlas.textureName.empty() && !atlas.preview && !atlas.resource) MapOverviewReady = false;
}

static void RefreshClosedAreaPreviews(CScene *scene) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"    StreamedAreaScene = nullptr;
    StreamedAreaFrame = 0;
"############], after: r############"    StreamedAreaScene = nullptr;
    MapOverviewReady = false;
    StreamedAreaFrame = 0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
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

    if (!MapWebpBusy() && (missingAreaBytes == 0 || StreamedAreaFrame % 2 == 0)) queueAtlas(chooseAtlas(true));
    BackgroundLoadsRemaining = 1;
    if (scene->background) PrepareBackground(scene->background, &scene->camera);
    if (!MapWebpBusy()) queueAtlas(chooseAtlas(true));
    bool missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if (BackgroundDesiredEdge > BackgroundPreviewEdge && (!ExtendedBackgroundImage[i] ||
                (BackgroundDetailEdges[i] != 0 && BackgroundDetailEdges[i] < BackgroundDesiredEdge))) missingBackground = true;
    if (!PreparingMapView && !MapWebpBusy() && !pressure && !trimRequested && missingAreaBytes == 0 && !missingBackground)
        queueAtlas(chooseAtlas(false));

    int previewsRemaining = 1;
    bool previewAdded = false;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (trimRequested && !required[i]) UnloadAreaAtlas(scene, static_cast<int>(i));
        if (required[i] && !atlas.preview && !atlas.resource) {
            if (previewsRemaining-- <= 0) continue;
            if (!LoadAreaAtlas(scene, static_cast<int>(i))) HighDefinitionLoadFailed = true;
            else { previewAdded = true; ++MapTextureProgress; }
        }
    }
    if (previewAdded) {
        RecountMapTextureProfile();
        PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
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
            HighDefinitionViewReady = false;
    }
}
"############], after: r############"void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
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

    if (MapOverviewReady && !MapWebpBusy() && (missingAreaBytes == 0 || StreamedAreaFrame % 2 == 0)) queueAtlas(chooseAtlas(true));
    BackgroundLoadsRemaining = MapOverviewReady ? 1 : 0;
    if (scene->background) PrepareBackground(scene->background, &scene->camera);
    if (MapOverviewReady && !MapWebpBusy()) queueAtlas(chooseAtlas(true));
    bool missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if (BackgroundDesiredEdge > BackgroundPreviewEdge && (!ExtendedBackgroundImage[i] ||
                (BackgroundDetailEdges[i] != 0 && BackgroundDetailEdges[i] < BackgroundDesiredEdge))) missingBackground = true;
    if (MapOverviewReady && !PreparingMapView && !MapWebpBusy() && !pressure && !trimRequested && missingAreaBytes == 0 && !missingBackground)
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
    HighDefinitionViewReady = MapOverviewReady && !missingBackground && !HighDefinitionLoadFailed &&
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
    ScopedEffectiveCameraScale effective(scene->camera);
    PreparingMapView = true;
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
    SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r############"#include "MapPreviewCache.h"
#include "LlmCommander.h"
"############], after: r############"#include "MapPreviewCache.h"
#include "FogOfWar.h"
#include "LlmCommander.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r############"bool CLoadState::OnEvent(const struct Event &event) {
    if ( event.type !=Event::GUI )
        return false;
    if (event.info.gui.type == Event::Info::GUIInfo::FADE_IN ) {
        if (preparingMap || preparingCommander || this->gameInited) return true;
        if (!mapVersionReady) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName, "invalid map version");
            return true;
        }
        const char *scenarioFailure = nullptr;
        const char *conquestPlayer = !SimulationIsActive()
                && g_GameManager.gameMode == CGameManager::CONQUEST
                ? g_GameManager.conquestPlayerCountryId : nullptr;
        if (g_GameManager.isNewGame && (!IsScenarioReadyToStart(
                SimulationScenarioPath(g_GameManager.battleFileName),
                !SimulationIsActive() && g_GameManager.gameMode == CGameManager::CAMPAIGN,
                &scenarioFailure, conquestPlayer)
                || !PrepareScenarioMapVersion(SimulationScenarioPath(g_GameManager.battleFileName)))) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName,
                                   scenarioFailure != nullptr ? scenarioFailure : "invalid map version");
            return true;
        }
        if (!g_GameManager.isNewGame && !IsGameSaveReadable(g_GameManager.loadFileName)) {
            CStateManager::Instance()->SetCurState(MENU);
            return true;
        }
        CGameState* pCGameState = (CGameState*)CStateManager::Instance()->GetStatePtr(GAME);

        pCGameState->InitGame();

        PrepareMapFlagRegions(&g_Scene);
        preparingMap = !SimulationIsActive();
        this->waitedAfterGameInited = 0;
        this->gameInited = !preparingMap;
        return true;
    } else if ( event.info.gui.type== Event::Info::GUIInfo::FADE_OUT){
        if (preparingMap || !this->gameInited) return true;
        CStateManager::Instance()->SetCurState(GAME);

        return true;

    }
    return false;
}
"############], after: r############"bool CLoadState::OnEvent(const struct Event &event) {
    if ( event.type !=Event::GUI )
        return false;
    if (event.info.gui.type == Event::Info::GUIInfo::FADE_IN ) {
        if (preparingMap || preparingCommander || this->gameInited) return true;
        if (!mapVersionReady) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName, "invalid map version");
            return true;
        }
        const char *scenarioFailure = nullptr;
        const char *conquestPlayer = !SimulationIsActive()
                && g_GameManager.gameMode == CGameManager::CONQUEST
                ? g_GameManager.conquestPlayerCountryId : nullptr;
        if (g_GameManager.isNewGame && (!IsScenarioReadyToStart(
                SimulationScenarioPath(g_GameManager.battleFileName),
                !SimulationIsActive() && g_GameManager.gameMode == CGameManager::CAMPAIGN,
                &scenarioFailure, conquestPlayer)
                || !PrepareScenarioMapVersion(SimulationScenarioPath(g_GameManager.battleFileName)))) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName,
                                   scenarioFailure != nullptr ? scenarioFailure : "invalid map version");
            return true;
        }
        if (!g_GameManager.isNewGame && !IsGameSaveReadable(g_GameManager.loadFileName)) {
            CStateManager::Instance()->SetCurState(MENU);
            return true;
        }
        CGameState* pCGameState = (CGameState*)CStateManager::Instance()->GetStatePtr(GAME);

        pCGameState->InitGame();

        if (!SimulationIsActive() && g_GameManager.isNewGame &&
            g_GameManager.gameMode != CGameManager::MULTIPLAYER &&
            g_GameManager.gameMode != CGameManager::TUTORIAL) {
            CCountry *country = g_GameManager.GetCurCountry();
            if (country && !country->ai) {
                const int areaId = country->GetHighestValueArea();
                if (areaId >= 0 && !IsAreaFogged(BuildFogOfWarFrame(&g_Scene), areaId))
                    g_Scene.MoveCameraToArea(areaId);
            }
        }
        PrepareMapFlagRegions(&g_Scene);
        preparingMap = !SimulationIsActive();
        this->waitedAfterGameInited = 0;
        this->gameInited = !preparingMap;
        return true;
    } else if ( event.info.gui.type== Event::Info::GUIInfo::FADE_OUT){
        if (preparingMap || !this->gameInited) return true;
        CStateManager::Instance()->SetCurState(GAME);

        return true;

    }
    return false;
}
"############ },
];
