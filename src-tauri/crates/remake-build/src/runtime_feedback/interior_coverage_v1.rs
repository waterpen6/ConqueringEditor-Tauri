use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapTextureDecode.h",
        before: &[r####"    double worldX, worldY, worldWidth, worldHeight, worldScale;
};
struct MapAtlasCoverage {
    std::vector<MapAtlasSourceFrame> frames;
    int maximumTextureEdge = 2048;
};
"####],
        after: r####"    double worldX, worldY, worldWidth, worldHeight, worldScale;
};
struct MapInteriorCoverage {
    int width = 0, height = 0;
    std::vector<unsigned char> clearance;
    std::vector<unsigned char> land;
    std::uint64_t signature = 1469598103934665603ULL;
};
struct MapAtlasCoverage {
    std::vector<MapAtlasSourceFrame> frames;
    std::shared_ptr<const MapInteriorCoverage> interior;
    int maximumTextureEdge = 2048;
};
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapAtlasCoverage.h",
        before: &[r####"            propagate(x, y, x + 1, y); propagate(x, y, x, y + 1);
        }
    }
    decoded = std::move(result);
"####],
        after: r####"            propagate(x, y, x + 1, y); propagate(x, y, x, y + 1);
        }
        if (coverage.interior && source.frame.areaId >= 0
            && source.frame.areaId < static_cast<int>(coverage.interior->land.size())
            && coverage.interior->land[source.frame.areaId]) {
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
            }
        }
    }
    decoded = std::move(result);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"static std::uint64_t MapDecodeReservation = 0;
static std::uint64_t MapPreviewBytes = 0;
static std::uint64_t NativeAreaBytes = 0, NativeBackgroundBytes = 0, LargestMapTextureBytes = 0;
static bool HighDefinitionViewReady = false;
"####],
        after: r####"static std::uint64_t MapDecodeReservation = 0;
static std::uint64_t MapPreviewBytes = 0;
static std::shared_ptr<const MapInteriorCoverage> MapInterior;
static std::uint64_t NativeAreaBytes = 0, NativeBackgroundBytes = 0, LargestMapTextureBytes = 0;
static bool HighDefinitionViewReady = false;
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"    DecodedMapTexture decoded;
    auto coverage = std::make_shared<MapAtlasCoverage>();
    GLint maximumTextureEdge = 2048;
    glGetIntegerv(GL_MAX_TEXTURE_SIZE, &maximumTextureEdge);
"####],
        after: r####"    DecodedMapTexture decoded;
    auto coverage = std::make_shared<MapAtlasCoverage>();
    coverage->interior = MapInterior;
    GLint maximumTextureEdge = 2048;
    glGetIntegerv(GL_MAX_TEXTURE_SIZE, &maximumTextureEdge);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"    StreamedAreaAtlasById.clear();
    StreamedAreaScaleById.clear();
    StreamedAreaScene = nullptr;
    StreamedAreaFrame = 0;
"####],
        after: r####"    StreamedAreaAtlasById.clear();
    StreamedAreaScaleById.clear();
    MapInterior.reset();
    StreamedAreaScene = nullptr;
    StreamedAreaFrame = 0;
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"static void RecountMapTextureProfile() {
    MapPreviewBytes = NativeAreaBytes = NativeBackgroundBytes = LargestMapTextureBytes = 0;
    MapPreviewBytes += ClosedLandMaterialSource().pixels.size();
    for (const auto &level : ClosedLandMaterialLevels()) MapPreviewBytes += level.pixels.size();
"####],
        after: r####"static void RecountMapTextureProfile() {
    MapPreviewBytes = NativeAreaBytes = NativeBackgroundBytes = LargestMapTextureBytes = 0;
    if (MapInterior) MapPreviewBytes += MapInterior->clearance.size() + MapInterior->land.size();
    MapPreviewBytes += ClosedLandMaterialSource().pixels.size();
    for (const auto &level : ClosedLandMaterialLevels()) MapPreviewBytes += level.pixels.size();
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"}

void CScene::InitAreaImage(int MapID) {
    ResetFogOfWarCache();
"####],
        after: r####"}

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
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"    StreamedAreaFrame = 0;
    const int areaCount = static_cast<int>(this->areaList.size());
    CameraInteractionUntil = {};
    HighDefinitionViewReady = false;
"####],
        after: r####"    StreamedAreaFrame = 0;
    const int areaCount = static_cast<int>(this->areaList.size());
    MapInterior = PrepareMapInteriorCoverage(this, MapID);
    CameraInteractionUntil = {};
    HighDefinitionViewReady = false;
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapPreviewCache.cpp",
        before: &[r####"    Append(bytes, static_cast<std::uint32_t>(cropBackground));
    Append(bytes, static_cast<std::uint32_t>(coverage ? coverage->maximumTextureEdge : 0));
    if (coverage) for (const auto &frame : coverage->frames) {
        AppendFrame(bytes, frame.frame);
"####],
        after: r####"    Append(bytes, static_cast<std::uint32_t>(cropBackground));
    Append(bytes, static_cast<std::uint32_t>(coverage ? coverage->maximumTextureEdge : 0));
    if (coverage) {
        Append(bytes, static_cast<std::uint32_t>(1));
        Append(bytes, coverage->interior ? coverage->interior->signature : std::uint64_t(0));
        Append(bytes, coverage->interior ? coverage->interior->width : 0);
        Append(bytes, coverage->interior ? coverage->interior->height : 0);
    }
    if (coverage) for (const auto &frame : coverage->frames) {
        AppendFrame(bytes, frame.frame);
"####,
    },
];
