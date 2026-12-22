use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.h",
        before: &[r#####"#pragma once

struct CScene;
struct CArea;
struct CArmy;
struct ecImage;

class ScopedMapArmyPresentation {
    float previous;
public:
    ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y);
    ~ScopedMapArmyPresentation();
    ScopedMapArmyPresentation(const ScopedMapArmyPresentation &) = delete;
    ScopedMapArmyPresentation &operator=(const ScopedMapArmyPresentation &) = delete;
};
float GetMapArmyScaleAdjustment();

class ScopedMapConstructionArea {
    CArea *previous;
public:
    explicit ScopedMapConstructionArea(CArea *area);
    ~ScopedMapConstructionArea();
    ScopedMapConstructionArea(const ScopedMapConstructionArea &) = delete;
    ScopedMapConstructionArea &operator=(const ScopedMapConstructionArea &) = delete;
};
void RenderContainedMapConstruction(ecImage *image, float x, float y, float scale);

bool PlaceMapArmyBase(CArea *area, int armyCount, float &x, float &y);
bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale);

void PrepareMapFlagRegions(CScene *scene);
void ReleaseMapFlagRegions();
void BeginMapFlagFrame(CScene *scene);
void RenderMapFlagAtSafeAnchor(CScene *scene, CArea *area);
"#####],
        after: r#####"#pragma once

struct CScene;
struct CArea;
struct CArmy;
struct ecImage;

class ScopedMapArmyPresentation {
    float previous;
public:
    ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y);
    ~ScopedMapArmyPresentation();
    ScopedMapArmyPresentation(const ScopedMapArmyPresentation &) = delete;
    ScopedMapArmyPresentation &operator=(const ScopedMapArmyPresentation &) = delete;
};
float GetMapArmyScaleAdjustment();

class ScopedMapConstructionArea {
    CArea *previous;
public:
    explicit ScopedMapConstructionArea(CArea *area);
    ~ScopedMapConstructionArea();
    ScopedMapConstructionArea(const ScopedMapConstructionArea &) = delete;
    ScopedMapConstructionArea &operator=(const ScopedMapConstructionArea &) = delete;
};
void RenderContainedMapConstruction(ecImage *image, float x, float y, float scale);

bool PlaceMapArmyBase(CArea *area, int armyCount, float &x, float &y);
bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale);
bool PlaceMapResourceBuilding(CArea *area, const char *id, int index, int count, float width, float height, float &x, float &y, float &scale);

void PrepareMapFlagRegions(CScene *scene);
void ReleaseMapFlagRegions();
void BeginMapFlagFrame(CScene *scene);
void RenderMapFlagAtSafeAnchor(CScene *scene, CArea *area);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"#include "NativeLog.h"
#include <algorithm>
#include <array>
#include <cmath>
#include <limits>
#include <new>
#include <vector>

namespace {
CArea *constructionArea = nullptr;
float armyScaleAdjustment = 1;
"#####],
        after: r#####"#include "NativeLog.h"
#include "GameplayRulesInternal.h"
#include <algorithm>
#include <array>
#include <cmath>
#include <limits>
#include <new>
#include <vector>

namespace {
CArea *constructionArea = nullptr;
bool layoutPrepared = false;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"std::vector<std::vector<Cache>> buildingPlacements;
"#####],
        after: r#####"std::vector<std::vector<Cache>> buildingPlacements;
std::vector<Placement> constructionAnchors, installationAnchors;
std::vector<std::map<std::string, Placement>> resourceAnchors;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"std::vector<Rect> obstacles;
"#####],
        after: r#####"std::vector<Rect> obstacles;
std::vector<MapAreaSpatialIndex::Entry> armyReservations;
MapAreaSpatialIndex armyReservationIndex;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"void PrepareFixedFlagPlacements(CScene *scene);"#####],
        after: r#####"void PrepareFixedFlagPlacements(CScene *scene);
void CollectArmyObstacles(CArea *area, std::vector<Rect> &result);
void CollectNearbyArmyObstacles(CArea *area, float width, float height, std::vector<Rect> &result);"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"void ReleaseMapFlagRegions() {
    ResetArmyStackPresentation();
    regionScene = nullptr;
    areaRegions.clear(); placements.clear(); armyPlacements.clear(); buildingPlacements.clear();
    queryIds.clear(); obstacles.clear(); frameAvailable = false;
}

void PrepareMapFlagRegions(CScene *scene) {
    ReleaseMapFlagRegions();
    if (!scene || !scene->areaMark.mark || scene->areaCount <= 0) return;
    const int columns = scene->areaMark.size[0], rows = scene->areaMark.size[1];
    if (columns <= 0 || rows <= 0) return;
    try {
        areaRegions.resize(scene->areaCount); placements.resize(scene->areaCount); armyPlacements.resize(scene->areaCount); buildingPlacements.resize(scene->areaCount);
        queryIds.reserve(scene->areaCount); obstacles.reserve(32);
        std::vector<int> heights(columns, 0), stackX(columns), stackH(columns);
        std::vector<Rect> narrowFallback(scene->areaCount, Rect{});
        for (int y = 0; y < rows; ++y) {
            const auto *row = scene->areaMark.mark + static_cast<std::size_t>(y) * columns;
            for (int x = 0; x < columns; ++x)
                heights[x] = row[x] < 0 ? 0 : y > 0 && row[x - columns] == row[x] ? heights[x] + 1 : 1;
            for (int left = 0; left < columns;) {
                const int id = row[left];
                int right = left + 1;
                while (right < columns && row[right] == id) ++right;
                if (id >= 0 && id < scene->areaCount) {
                    if (narrowFallback[id].w == 0) narrowFallback[id] = {left * 8.0f + 2, y * 8.0f + 2, 4, 4};
                    int count = 0;
                    for (int x = left; x <= right; ++x) {
                        const int height = x < right ? heights[x] : 0;
                        int start = x;
                        while (count && stackH[count - 1] > height) {
                            --count; start = stackX[count];
                            KeepRegion(areaRegions[id], {start * 8.0f + EDGE_MARGIN,
                                (y + 1 - stackH[count]) * 8.0f + EDGE_MARGIN,
                                (x - start) * 8.0f - EDGE_MARGIN * 2, stackH[count] * 8.0f - EDGE_MARGIN * 2});
                        }
                        if (height > 0 && (!count || stackH[count - 1] < height)) {
                            stackX[count] = start; stackH[count] = height; ++count;
                        }
                    }
                }
                left = right;
            }
        }
        regionScene = scene;
        for (int id = 0; id < scene->areaCount; ++id)
            if (areaRegions[id].empty() && narrowFallback[id].w > 0) areaRegions[id].push_back(narrowFallback[id]);
        frameAvailable = true;
        PrepareFixedFlagPlacements(scene);
        for (auto &caches : buildingPlacements) caches.clear();
        int usable = 0;
        for (const auto &regions : areaRegions) if (!regions.empty()) ++usable;
        WriteNativeLog("MapFlags", "interior regions prepared areas=%d/%d margin=8 maxRegions=32", usable, scene->areaCount);
    } catch (const std::bad_alloc &) {
        ReleaseMapFlagRegions();
        WriteNativeLog("MapFlags", "interior allocation failed; unsafe flags will not be drawn");
    }
}

"#####],
        after: r#####"void ReleaseMapFlagRegions() {
    ResetArmyStackPresentation();
    regionScene = nullptr;
    areaRegions.clear(); placements.clear(); armyPlacements.clear(); buildingPlacements.clear();
    constructionAnchors.clear(); installationAnchors.clear(); resourceAnchors.clear(); layoutPrepared = false;
    queryIds.clear(); obstacles.clear(); frameAvailable = false;
}

void PrepareMapFlagRegions(CScene *scene) {
    ReleaseMapFlagRegions();
    if (!scene || !scene->areaMark.mark || scene->areaCount <= 0) return;
    const int columns = scene->areaMark.size[0], rows = scene->areaMark.size[1];
    if (columns <= 0 || rows <= 0) return;
    try {
        areaRegions.resize(scene->areaCount); placements.resize(scene->areaCount); armyPlacements.resize(scene->areaCount); buildingPlacements.resize(scene->areaCount);
        constructionAnchors.resize(scene->areaCount); installationAnchors.resize(scene->areaCount); resourceAnchors.resize(scene->areaCount);
        queryIds.reserve(scene->areaCount); obstacles.reserve(32);
        std::vector<int> heights(columns, 0), stackX(columns), stackH(columns);
        std::vector<Rect> narrowFallback(scene->areaCount, Rect{});
        for (int y = 0; y < rows; ++y) {
            const auto *row = scene->areaMark.mark + static_cast<std::size_t>(y) * columns;
            for (int x = 0; x < columns; ++x)
                heights[x] = row[x] < 0 ? 0 : y > 0 && row[x - columns] == row[x] ? heights[x] + 1 : 1;
            for (int left = 0; left < columns;) {
                const int id = row[left];
                int right = left + 1;
                while (right < columns && row[right] == id) ++right;
                if (id >= 0 && id < scene->areaCount) {
                    if (narrowFallback[id].w == 0) narrowFallback[id] = {left * 8.0f + 2, y * 8.0f + 2, 4, 4};
                    int count = 0;
                    for (int x = left; x <= right; ++x) {
                        const int height = x < right ? heights[x] : 0;
                        int start = x;
                        while (count && stackH[count - 1] > height) {
                            --count; start = stackX[count];
                            KeepRegion(areaRegions[id], {start * 8.0f + EDGE_MARGIN,
                                (y + 1 - stackH[count]) * 8.0f + EDGE_MARGIN,
                                (x - start) * 8.0f - EDGE_MARGIN * 2, stackH[count] * 8.0f - EDGE_MARGIN * 2});
                        }
                        if (height > 0 && (!count || stackH[count - 1] < height)) {
                            stackX[count] = start; stackH[count] = height; ++count;
                        }
                    }
                }
                left = right;
            }
        }
        regionScene = scene;
        for (int id = 0; id < scene->areaCount; ++id)
            if (areaRegions[id].empty() && narrowFallback[id].w > 0) areaRegions[id].push_back(narrowFallback[id]);
        frameAvailable = true;
        int usable = 0;
        for (const auto &regions : areaRegions) if (!regions.empty()) ++usable;
        WriteNativeLog("MapFlags", "interior regions prepared areas=%d/%d margin=8 maxRegions=32", usable, scene->areaCount);
    } catch (const std::bad_alloc &) {
        ReleaseMapFlagRegions();
        WriteNativeLog("MapFlags", "interior allocation failed; unsafe flags will not be drawn");
    }
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"void BeginMapFlagFrame(CScene *scene) {
    frameAvailable = scene == regionScene;
}

bool PlaceMapArmyBase(CArea *area, int count, float &, float &) {
    return area && count >= 1 && count <= 4;
}

float GetMapArmyScaleAdjustment() { return armyScaleAdjustment; }

ScopedMapArmyPresentation::ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y)
    : previous(armyScaleAdjustment) {
    armyScaleAdjustment = 1;
    if (!area || !army || !army->country || !frameAvailable || count < 1 || count > 4 ||
        area->id < 0 || area->id >= static_cast<int>(areaRegions.size())) return;
    const ecImage *base = g_GameRes.imageUnitbaseGrey[count - 1];
    const ecImage *model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
    if (!base || !model) return;
    const float desired = GetMapArmyRenderScale();
    const float offsets[] = {10, 13, 15, 17};
    const Rect baseBounds = SpriteBounds(0, 0, ImageSprite(base), desired, desired);
    const Rect modelBounds = SpriteBounds(0, -offsets[count - 1] * desired, ImageSprite(model), army->direction * desired, desired);
    const float left = std::min(baseBounds.x, modelBounds.x);
    const float top = std::min(baseBounds.y, modelBounds.y);
    const float right = std::max(baseBounds.x + baseBounds.w, modelBounds.x + modelBounds.w);
    const float bottom = std::max(baseBounds.y + baseBounds.h, modelBounds.y + modelBounds.h);
    float best = 0;
    for (const auto &region : areaRegions[area->id]) {
        if (x < region.x || x > region.x + region.w || y < region.y || y > region.y + region.h) continue;
        float fit = 1;
        if (left < 0) fit = std::min(fit, (x - region.x) / -left);
        if (top < 0) fit = std::min(fit, (y - region.y) / -top);
        if (right > 0) fit = std::min(fit, (region.x + region.w - x) / right);
        if (bottom > 0) fit = std::min(fit, (region.y + region.h - y) / bottom);
        best = std::max(best, fit);
    }
    if (best > 0) armyScaleAdjustment = best;
}

ScopedMapArmyPresentation::~ScopedMapArmyPresentation() { armyScaleAdjustment = previous; }

"#####],
        after: r#####"void BeginMapFlagFrame(CScene *scene) {
    frameAvailable = scene == regionScene;
    if (frameAvailable && scene && !layoutPrepared) {
        PrepareFixedFlagPlacements(scene);
        layoutPrepared = true;
    }
}

bool PlaceMapArmyBase(CArea *area, int count, float &x, float &y) {
    if (!area || count < 1 || count > 4) return false;
    if (!frameAvailable || area->id < 0 || area->id >= static_cast<int>(areaRegions.size())) return true;
    const auto image = g_GameRes.imageUnitbaseGrey[count - 1];
    if (!image) return true;
    const float scale = GetMapArmyRenderScale();
    const Sprite sprite = ImageSprite(image);
    auto &cache = armyPlacements[area->id];
    const float deltaX = x - area->info.armyPos[0], deltaY = y - area->info.armyPos[1];
    if (layoutPrepared && cache.valid && cache.placement.visible) {
        x = cache.placement.x + deltaX; y = cache.placement.y + deltaY; return true;
    }
    x = area->info.armyPos[0]; y = area->info.armyPos[1];
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.desiredScale != scale ||
        cache.sprite.w != sprite.w || cache.sprite.h != sprite.h || cache.sprite.refX != sprite.refX || cache.sprite.refY != sprite.refY) {
        const Rect bounds = SpriteBounds(0, 0, sprite, scale, scale);
        Placement best;
        float bestOverflow = std::numeric_limits<float>::max(), bestDistance = bestOverflow;
        for (const auto &r : areaRegions[area->id]) {
            const float left = r.x - bounds.x, right = r.x + r.w - bounds.x - bounds.w;
            const float top = r.y - bounds.y, bottom = r.y + r.h - bounds.y - bounds.h;
            const float px = std::max(r.x, std::min(r.x + r.w, right >= left ? std::max(left, std::min(x, right)) : x));
            const float py = std::max(r.y, std::min(r.y + r.h, bottom >= top ? std::max(top, std::min(y, bottom)) : y));
            const float overflow = bounds.w * bounds.h - std::min(bounds.w, r.w) * std::min(bounds.h, r.h);
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (!best.visible || overflow < bestOverflow || (overflow == bestOverflow && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = scale; best.visible = true;
                bestOverflow = overflow; bestDistance = distance;
            }
        }
        cache.valid = true; cache.preferredX = x; cache.preferredY = y;
        cache.desiredScale = scale; cache.sprite = sprite; cache.placement = best;
    }
    if (cache.placement.visible) { x = cache.placement.x; y = cache.placement.y; }
    x += deltaX; y += deltaY;
    return true;
}

float GetMapArmyScaleAdjustment() { return 1; }

ScopedMapArmyPresentation::ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y)
    : previous(1) {}

ScopedMapArmyPresentation::~ScopedMapArmyPresentation() {}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"void RenderContainedMapConstruction(ecImage *image, float x, float y, float scale) {
    if (!image) return;
    const auto &sprite = image->textureRect;
    float centerX = x + (sprite.w / 2 - sprite.refx) * scale;
    float centerY = y + (sprite.h / 2 - sprite.refy) * scale;
    float fit = 1;
    if (PlaceMapBuildingGrid(constructionArea, 0, 1, sprite.w * scale, sprite.h * scale, centerX, centerY, fit)) {
        scale *= fit;
        x = centerX + (sprite.refx - sprite.w / 2) * scale;
        y = centerY + (sprite.refy - sprite.h / 2) * scale;
    }
    image->RenderEx(x, y, 0, scale, scale);
}

"#####],
        after: r#####"void RenderContainedMapConstruction(ecImage *image, float x, float y, float scale) {
    if (!image) return;
    if (layoutPrepared && constructionArea && constructionArea->id >= 0
        && constructionArea->id < static_cast<int>(constructionAnchors.size())) {
        bool installation = false;
        for (int i = 0; i < 4; ++i) if (g_GameRes.imageBuildmarkInstalltion[i] == image) installation = true;
        const auto &p = installation ? installationAnchors[constructionArea->id] : constructionAnchors[constructionArea->id];
        if (p.visible) { x = p.x; y = p.y; }
        image->RenderEx(x, y, 0, scale, scale);
        return;
    }
    const auto &sprite = image->textureRect;
    float centerX = x + (sprite.w / 2 - sprite.refx) * scale;
    float centerY = y + (sprite.h / 2 - sprite.refy) * scale;
    float fit = 1;
    if (PlaceMapBuildingGrid(constructionArea, 0, 1, sprite.w * scale, sprite.h * scale, centerX, centerY, fit)) {
        scale *= fit;
        x = centerX + (sprite.refx - sprite.w / 2) * scale;
        y = centerY + (sprite.refy - sprite.h / 2) * scale;
    }
    image->RenderEx(x, y, 0, scale, scale);
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r#####"bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale) {
    if (!area || !frameAvailable || area->id < 0 || area->id >= static_cast<int>(areaRegions.size())
        || count < 1 || count > 64 || index < 0 || index >= count || !(width > 0 && height > 0)) return false;
    const int columns = std::min(4, static_cast<int>(std::ceil(std::sqrt(static_cast<float>(count)))));
    const int rows = (count + columns - 1) / columns;
    const float gridWidth = columns * width + (columns - 1) * 2, gridHeight = rows * height + (rows - 1) * 2;
    auto &caches = buildingPlacements[area->id];
    auto cached = std::find_if(caches.begin(), caches.end(), [&](const Cache &entry) {
        return entry.preferredX == x && entry.preferredY == y &&
               entry.sprite.w == gridWidth && entry.sprite.h == gridHeight;
    });
    if (cached == caches.end()) {
        if (caches.size() == 8) caches.erase(caches.begin());
        caches.emplace_back();
        cached = caches.end() - 1;
    }
    auto &cache = *cached;
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.sprite.w != gridWidth || cache.sprite.h != gridHeight) {
        Placement best; float bestDistance = std::numeric_limits<float>::max();
        std::vector<Rect> blocked;
        const float armyScale = GetMapArmyRenderScale();
        for (int stack = 1; stack <= 4; ++stack) {
            float armyX = area->info.armyPos[0], armyY = area->info.armyPos[1];
            if (PlaceMapArmyBase(area, stack, armyX, armyY))
                blocked.push_back(Inflate({armyX - 60 * armyScale, armyY - 100 * armyScale,
                                          120 * armyScale, 132 * armyScale}, ARMY_GAP));
        }
        const auto &flag = placements[area->id];
        if (flag.visible)
            blocked.push_back(Inflate({flag.x - FLAG_WIDTH * flag.scale / 2,
                                      flag.y - FLAG_HEIGHT * flag.scale,
                                      FLAG_WIDTH * flag.scale, FLAG_HEIGHT * flag.scale}, ARMY_GAP));
        auto consider = [&](const Rect &region) {
            const float fit = 1.0f;
            if (region.w < gridWidth || region.h < gridHeight) return;
            const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
            const float px = std::max(region.x + halfWidth, std::min(x, region.x + region.w - halfWidth));
            const float py = std::max(region.y + halfHeight, std::min(y, region.y + region.h - halfHeight));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (!best.visible || fit > best.scale || (fit == best.scale && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = fit; best.visible = true; bestDistance = distance;
            }
        };
        for (const auto &region : areaRegions[area->id]) {
            RectList free;
            free.Add(region);
            for (const auto &block : blocked) {
                RectList next;
                for (int i = 0; i < free.count; ++i) {
                    const auto &r = free.values[i];
                    if (!Intersects(r, block)) { next.Add(r); continue; }
                    const float left = std::max(r.x, block.x), right = std::min(r.x + r.w, block.x + block.w);
                    const float top = std::max(r.y, block.y), bottom = std::min(r.y + r.h, block.y + block.h);
                    next.Add({r.x, r.y, left - r.x, r.h});
                    next.Add({right, r.y, r.x + r.w - right, r.h});
                    next.Add({r.x, r.y, r.w, top - r.y});
                    next.Add({r.x, bottom, r.w, r.y + r.h - bottom});
                }
                free = next;
            }
            for (int i = 0; i < free.count; ++i) consider(free.values[i]);
        }
        if (!best.visible) {
            float bestOverlap = std::numeric_limits<float>::max();
            float bestOverflow = std::numeric_limits<float>::max();
            for (const auto &region : areaRegions[area->id]) {
                const float fit = 1.0f;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
                const float insetX = std::min(halfWidth, region.w / 2);
                const float insetY = std::min(halfHeight, region.h / 2);
                const auto clampX = [&](float value) { return std::max(region.x + insetX, std::min(value, region.x + region.w - insetX)); };
                const auto clampY = [&](float value) { return std::max(region.y + insetY, std::min(value, region.y + region.h - insetY)); };
                std::vector<float> xs{clampX(x)}, ys{clampY(y)};
                for (const auto &block : blocked) {
                    xs.push_back(clampX(block.x - halfWidth)); xs.push_back(clampX(block.x + block.w + halfWidth));
                    ys.push_back(clampY(block.y - halfHeight)); ys.push_back(clampY(block.y + block.h + halfHeight));
                }
                for (float px : xs) for (float py : ys) {
                    const Rect bounds{px - halfWidth, py - halfHeight, halfWidth * 2, halfHeight * 2};
                    float overlap = 0;
                    for (const auto &block : blocked)
                        overlap += std::max(0.0f, std::min(bounds.x + bounds.w, block.x + block.w) - std::max(bounds.x, block.x))
                                 * std::max(0.0f, std::min(bounds.y + bounds.h, block.y + block.h) - std::max(bounds.y, block.y));
                    const float coveredWidth = std::min(bounds.w, region.w);
                    const float coveredHeight = std::min(bounds.h, region.h);
                    const float overflow = bounds.w * bounds.h - coveredWidth * coveredHeight;
                    const float distance = (px-x)*(px-x)+(py-y)*(py-y);
                    if (!best.visible || overflow < bestOverflow || (overflow == bestOverflow &&
                        (overlap < bestOverlap || (overlap == bestOverlap && distance < bestDistance)))) {
                        best.x = px; best.y = py; best.scale = fit; best.visible = true;
                        bestDistance = distance; bestOverflow = overflow; bestOverlap = overlap;
                    }
                }
            }
        }
        cache.valid = true; cache.preferredX = x; cache.preferredY = y; cache.sprite.w = gridWidth; cache.sprite.h = gridHeight; cache.placement = best;
    }
    const auto &best = cache.placement; if (!best.visible) return false;
    scale = best.scale;
    x = best.x + (-gridWidth / 2 + width / 2 + index % columns * (width + 2)) * scale;
    y = best.y + (-gridHeight / 2 + height / 2 + index / columns * (height + 2)) * scale;
    if (count > 1) {
        float nearestDistance = std::numeric_limits<float>::max(), nearestX = x, nearestY = y;
        for (const auto &region : areaRegions[area->id]) {
            const float px = std::max(region.x, std::min(x, region.x + region.w));
            const float py = std::max(region.y, std::min(y, region.y + region.h));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (distance < nearestDistance) {
                nearestDistance = distance; nearestX = px; nearestY = py;
            }
        }
        x = nearestX; y = nearestY;
    }
    return true;
}

namespace {
void PrepareFixedFlagPlacements(CScene *scene) {
    const Sprite sprite{FLAG_WIDTH, FLAG_HEIGHT, FLAG_WIDTH * 0.5f, FLAG_HEIGHT};
    const float scale = GetMapFlagRenderScale();
    const Rect footprint = SpriteBounds(0, 0, sprite, scale, scale);
    std::vector<MapAreaSpatialIndex::Entry> reservations;
    reservations.reserve(scene->areaCount * 6);
    const auto reserve = [&](const Rect &r) {
        reservations.push_back({{r.x, r.y, r.x + r.w, r.y + r.h}, static_cast<int>(reservations.size())});
    };
    const float armyScale = GetMapArmyRenderScale();
    const float buildingScale = std::max(GetMapBuildingRenderScale(), GetMapConstructionRenderScale());
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
        if (!area) continue;
        for (int count = 1; count <= 4; ++count) {
            float x = area->info.armyPos[0], y = area->info.armyPos[1];
            if (PlaceMapArmyBase(area, count, x, y))
                reserve({x - 60 * armyScale, y - 100 * armyScale, 120 * armyScale, 132 * armyScale});
        }
        float x = area->info.constructionPos[0], y = area->info.constructionPos[1], fit = 1;
        const float width = 120 * buildingScale, height = 100 * buildingScale;
        if (PlaceMapBuildingGrid(area, 0, 1, width, height, x, y, fit))
            reserve({x - width * fit / 2, y - height * fit / 2, width * fit, height * fit});
        reserve({area->info.installationPos[0] - 48 * buildingScale,
                 area->info.installationPos[1] - 64 * buildingScale, 96 * buildingScale, 80 * buildingScale});
    }
    MapAreaSpatialIndex index;
    index.BuildEntries(reservations);
    for (int areaId = 0; areaId < scene->areaCount; ++areaId) {
        CArea *area = scene->GetArea(areaId);
        const auto &regions = areaRegions[areaId];
        if (!area || regions.empty()) continue;
        MapAreaSpatialIndex::Bounds envelope{regions[0].x, regions[0].y, regions[0].x + regions[0].w, regions[0].y + regions[0].h};
        for (const auto &r : regions) {
            envelope.left = std::min(envelope.left, r.x); envelope.top = std::min(envelope.top, r.y);
            envelope.right = std::max(envelope.right, r.x + r.w); envelope.bottom = std::max(envelope.bottom, r.y + r.h);
        }
        envelope.left += footprint.x - ARMY_GAP; envelope.top += footprint.y - ARMY_GAP;
        envelope.right += footprint.x + footprint.w + ARMY_GAP; envelope.bottom += footprint.y + footprint.h + ARMY_GAP;
        obstacles.clear();
        const float mapWidth = scene->camera.mapSize[0];
        const int copies = WorldWrap::IsValid(mapWidth) ? 1 : 0;
        for (int copy = -copies; copy <= copies; ++copy) {
            const float offset = copy * mapWidth;
            queryIds.clear();
            index.Query({envelope.left + offset, envelope.top, envelope.right + offset, envelope.bottom}, queryIds);
            for (int id : queryIds) {
                const auto &b = reservations[id].bounds;
                const Rect r{b.left - offset, b.top, b.right - b.left, b.bottom - b.top};
                for (const auto &region : regions) {
                    const Rect possible{region.x + footprint.x, region.y + footprint.y,
                                        region.w + footprint.w, region.h + footprint.h};
                    if (Intersects(Inflate(possible, ARMY_GAP), r)) { obstacles.push_back(r); break; }
                }
            }
        }
        std::sort(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            if (a.x != b.x) return a.x < b.x;
            if (a.y != b.y) return a.y < b.y;
            if (a.w != b.w) return a.w < b.w;
            return a.h < b.h;
        });
        obstacles.erase(std::unique(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            return a.x == b.x && a.y == b.y && a.w == b.w && a.h == b.h;
        }), obstacles.end());
        placements[areaId] = PlaceFlag(regions, sprite, area->info.constructionPos[0], area->info.constructionPos[1], scale);
    }
    obstacles.clear();
    queryIds.clear();
}
}
"#####],
        after: r#####"bool PlaceMapBuildingGrid(CArea *area, int index, int count, float width, float height, float &x, float &y, float &scale) {
    if (!area || !frameAvailable || area->id < 0 || area->id >= static_cast<int>(areaRegions.size())
        || count < 1 || count > 64 || index < 0 || index >= count || !(width > 0 && height > 0)) return false;
    const int columns = std::min(4, static_cast<int>(std::ceil(std::sqrt(static_cast<float>(count)))));
    const int rows = (count + columns - 1) / columns;
    const float gridWidth = columns * width + (columns - 1) * 2, gridHeight = rows * height + (rows - 1) * 2;
    auto &caches = buildingPlacements[area->id];
    auto cached = std::find_if(caches.begin(), caches.end(), [&](const Cache &entry) {
        return entry.preferredX == x && entry.preferredY == y &&
               entry.sprite.w == gridWidth && entry.sprite.h == gridHeight;
    });
    if (cached == caches.end()) {
        if (caches.size() == 8) caches.erase(caches.begin());
        caches.emplace_back();
        cached = caches.end() - 1;
    }
    auto &cache = *cached;
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.sprite.w != gridWidth || cache.sprite.h != gridHeight) {
        Placement best; float bestDistance = std::numeric_limits<float>::max();
        std::vector<Rect> blocked;
        CollectNearbyArmyObstacles(area, gridWidth, gridHeight, blocked);
        for (const auto &other : caches) if (&other != &cache && other.valid && other.placement.visible)
            blocked.push_back({other.placement.x - other.sprite.w / 2, other.placement.y - other.sprite.h / 2,
                               other.sprite.w, other.sprite.h});
        for (auto &r : blocked) r = Inflate(r, ARMY_GAP);
        auto consider = [&](const Rect &region) {
            const float fit = 1.0f;
            if (region.w < gridWidth || region.h < gridHeight) return;
            const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
            const float px = std::max(region.x + halfWidth, std::min(x, region.x + region.w - halfWidth));
            const float py = std::max(region.y + halfHeight, std::min(y, region.y + region.h - halfHeight));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (!best.visible || fit > best.scale || (fit == best.scale && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = fit; best.visible = true; bestDistance = distance;
            }
        };
        for (const auto &region : areaRegions[area->id]) {
            RectList free;
            free.Add(region);
            for (const auto &block : blocked) {
                RectList next;
                for (int i = 0; i < free.count; ++i) {
                    const auto &r = free.values[i];
                    if (!Intersects(r, block)) { next.Add(r); continue; }
                    const float left = std::max(r.x, block.x), right = std::min(r.x + r.w, block.x + block.w);
                    const float top = std::max(r.y, block.y), bottom = std::min(r.y + r.h, block.y + block.h);
                    next.Add({r.x, r.y, left - r.x, r.h});
                    next.Add({right, r.y, r.x + r.w - right, r.h});
                    next.Add({r.x, r.y, r.w, top - r.y});
                    next.Add({r.x, bottom, r.w, r.y + r.h - bottom});
                }
                free = next;
            }
            for (int i = 0; i < free.count; ++i) consider(free.values[i]);
        }
        if (!best.visible) {
            float bestOverlap = std::numeric_limits<float>::max();
            float bestOverflow = std::numeric_limits<float>::max();
            for (const auto &region : areaRegions[area->id]) {
                const float fit = 1.0f;
                const float halfWidth = gridWidth * fit / 2, halfHeight = gridHeight * fit / 2;
                const float insetX = 0;
                const float insetY = 0;
                const auto clampX = [&](float value) { return std::max(region.x + insetX, std::min(value, region.x + region.w - insetX)); };
                const auto clampY = [&](float value) { return std::max(region.y + insetY, std::min(value, region.y + region.h - insetY)); };
                std::vector<float> xs{clampX(x), region.x, region.x + region.w}, ys{clampY(y), region.y, region.y + region.h};
                for (const auto &block : blocked) {
                    xs.push_back(clampX(block.x - halfWidth)); xs.push_back(clampX(block.x + block.w + halfWidth));
                    ys.push_back(clampY(block.y - halfHeight)); ys.push_back(clampY(block.y + block.h + halfHeight));
                }
                for (float px : xs) for (float py : ys) {
                    const Rect bounds{px - halfWidth, py - halfHeight, halfWidth * 2, halfHeight * 2};
                    float overlap = 0;
                    for (const auto &block : blocked)
                        overlap += std::max(0.0f, std::min(bounds.x + bounds.w, block.x + block.w) - std::max(bounds.x, block.x))
                                 * std::max(0.0f, std::min(bounds.y + bounds.h, block.y + block.h) - std::max(bounds.y, block.y));
                    const float coveredWidth = std::max(0.0f, std::min(bounds.x + bounds.w, region.x + region.w) - std::max(bounds.x, region.x));
                    const float coveredHeight = std::max(0.0f, std::min(bounds.y + bounds.h, region.y + region.h) - std::max(bounds.y, region.y));
                    const float overflow = bounds.w * bounds.h - coveredWidth * coveredHeight;
                    const float distance = (px-x)*(px-x)+(py-y)*(py-y);
                    if (!best.visible || overlap < bestOverlap || (overlap == bestOverlap &&
                        (overflow < bestOverflow || (overflow == bestOverflow && distance < bestDistance)))) {
                        best.x = px; best.y = py; best.scale = fit; best.visible = true;
                        bestDistance = distance; bestOverflow = overflow; bestOverlap = overlap;
                    }
                }
            }
        }
        cache.valid = true; cache.preferredX = x; cache.preferredY = y; cache.sprite.w = gridWidth; cache.sprite.h = gridHeight; cache.placement = best;
    }
    const auto &best = cache.placement; if (!best.visible) return false;
    scale = best.scale;
    x = best.x + (-gridWidth / 2 + width / 2 + index % columns * (width + 2)) * scale;
    y = best.y + (-gridHeight / 2 + height / 2 + index / columns * (height + 2)) * scale;
    if (count > 1) {
        float nearestDistance = std::numeric_limits<float>::max(), nearestX = x, nearestY = y;
        for (const auto &region : areaRegions[area->id]) {
            const float px = std::max(region.x, std::min(x, region.x + region.w));
            const float py = std::max(region.y, std::min(y, region.y + region.h));
            const float distance = (px-x)*(px-x)+(py-y)*(py-y);
            if (distance < nearestDistance) {
                nearestDistance = distance; nearestX = px; nearestY = py;
            }
        }
        x = nearestX; y = nearestY;
    }
    return true;
}

bool PlaceMapResourceBuilding(CArea *area, const char *id, int index, int count, float width, float height, float &x, float &y, float &scale) {
    if (!area || !id || area->id < 0 || area->id >= static_cast<int>(resourceAnchors.size())) return false;
    auto &anchors = resourceAnchors[area->id];
    const auto found = anchors.find(id);
    if (found != anchors.end()) {
        x = found->second.x; y = found->second.y; scale = 1; return true;
    }
    if (!PlaceMapBuildingGrid(area, index, count, width, height, x, y, scale)) return false;
    Placement placement; placement.x = x; placement.y = y; placement.scale = 1; placement.visible = true;
    anchors.emplace(id, placement);
    return true;
}

namespace {
void CollectNearbyArmyObstacles(CArea *area, float width, float height, std::vector<Rect> &result) {
    std::vector<int> ids;
    for (const auto &r : areaRegions[area->id]) {
        armyReservationIndex.Query({r.x-width, r.y-height, r.x+r.w+width, r.y+r.h+height}, ids);
    }
    std::sort(ids.begin(), ids.end());
    ids.erase(std::unique(ids.begin(), ids.end()), ids.end());
    for (int id : ids) {
        const auto &b = armyReservations[id].bounds;
        result.push_back({b.left, b.top, b.right-b.left, b.bottom-b.top});
    }
}

void CollectArmyObstacles(CArea *area, std::vector<Rect> &result) {
    if (!area || !area->info.enable || area->armyCount <= 0) return;
    const int count = std::min(4, area->armyCount);
    const auto army = area->GetArmy(0);
    if (!army || !army->country) return;
    float x = area->info.armyPos[0], y = area->info.armyPos[1];
    PlaceMapArmyBase(area, count, x, y);
    const float scale = GetMapArmyRenderScale();
    const float offsets[] = {10, 13, 15, 17};
    const auto base = g_GameRes.imageUnitbaseGrey[count-1];
    const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
    if (base) result.push_back(SpriteBounds(x, y, ImageSprite(base), scale, scale));
    if (model) result.push_back(SpriteBounds(x, y-offsets[count-1]*scale, ImageSprite(model), army->direction*scale, scale));
    result.push_back({x-30, y-offsets[count-1]*scale-12, 64, 24});
}

void PrepareFixedFlagPlacements(CScene *scene) {
    const Sprite sprite{FLAG_WIDTH, FLAG_HEIGHT, FLAG_WIDTH * 0.5f, FLAG_HEIGHT};
    const float scale = GetMapFlagRenderScale();
    const Rect footprint = SpriteBounds(0, 0, sprite, scale, scale);
    std::vector<MapAreaSpatialIndex::Entry> reservations;
    reservations.reserve(scene->areaCount * 6);
    const auto reserve = [&](const Rect &r) {
        reservations.push_back({{r.x, r.y, r.x + r.w, r.y + r.h}, static_cast<int>(reservations.size())});
    };
    for (int id = 0; id < scene->areaCount; ++id) {
        const auto area = scene->GetArea(id);
        if (area) {
            float x = area->info.armyPos[0], y = area->info.armyPos[1];
            PlaceMapArmyBase(area, std::max(1, std::min(4, area->armyCount)), x, y);
        }
        std::vector<Rect> bounds;
        CollectArmyObstacles(scene->GetArea(id), bounds);
        for (const auto &r : bounds) reserve(r);
    }
    armyReservations = reservations;
    armyReservationIndex.BuildEntries(armyReservations);
    for (int id = 0; id < scene->areaCount; ++id) {
        CArea *area = scene->GetArea(id);
        if (!area || !area->info.enable) continue;
        const auto reserveImage = [&](ecImage *image, float x, float y, float scale, int item, int count,
                                      Placement *anchor, const char *resource) {
            if (!image) return;
            const auto s = ImageSprite(image);
            x += (s.w / 2 - s.refX) * scale; y += (s.h / 2 - s.refY) * scale;
            float fit = 1;
            const bool placed = resource
                ? PlaceMapResourceBuilding(area, resource, item, count, s.w * scale, s.h * scale, x, y, fit)
                : PlaceMapBuildingGrid(area, item, count, s.w * scale, s.h * scale, x, y, fit);
            if (placed) {
                reserve({x - s.w * scale / 2, y - s.h * scale / 2, s.w * scale, s.h * scale});
                if (anchor) { anchor->x = x + (s.refX - s.w / 2)*scale; anchor->y = y + (s.refY - s.h / 2)*scale;
                    anchor->scale = scale; anchor->visible = true; }
            }
        };
        const float x = area->info.constructionPos[0], y = area->info.constructionPos[1];
        const float constructionScale = GetMapConstructionRenderScale();
        const auto found = Gameplay::runtime.buildings.find(id);
        int resourceCount = 0;
        if (Gameplay::runtime.initialized && found != Gameplay::runtime.buildings.end()) {
            for (const auto &b : Gameplay::config.buildings) if (found->second.count(b.id) && Gameplay::ResourceEnabled(b.resource)) ++resourceCount;
            int item = 0;
            for (const auto &b : Gameplay::config.buildings) {
                const auto level = found->second.find(b.id);
                if (level == found->second.end() || !Gameplay::ResourceEnabled(b.resource)) continue;
                reserveImage(g_GameRes.imageBuildmarkCity[std::min(4, std::max(1, level->second))-1], x, y, constructionScale, item++, resourceCount, nullptr, b.id.c_str());
            }
        }
        if (resourceCount == 0) {
            ecImage *image = nullptr;
            const int level = area->info.constructionLevel;
            if (area->info.constructionType == CITY && level >= 1 && level <= 4) image = g_GameRes.imageBuildmarkCity[level-1];
            else if (area->info.constructionType == INDUSTRY && level >= 1 && level <= 3) image = g_GameRes.imageBuildmarkFactory[level-1];
            else if (area->info.constructionType == AIRPORT) image = g_GameRes.imageBuildmarkAirport;
            if (image) reserveImage(image, x, y, constructionScale, 0, 1, &constructionAnchors[id], nullptr);
            else if (area->info.areaType == PORT) reserveImage(g_GameRes.imageBuildmarkPort, x, y, GetMapBuildingRenderScale(), 0, 1, &constructionAnchors[id], nullptr);
        }
        if (area->installationType > 0 && area->installationType <= 4)
            reserveImage(g_GameRes.imageBuildmarkInstalltion[area->installationType-1], area->info.installationPos[0],
                         area->info.installationPos[1], GetMapBuildingRenderScale(), 0, 1, &installationAnchors[id], nullptr);
    }
    MapAreaSpatialIndex index;
    index.BuildEntries(reservations);
    for (int areaId = 0; areaId < scene->areaCount; ++areaId) {
        CArea *area = scene->GetArea(areaId);
        const auto &regions = areaRegions[areaId];
        if (!area || regions.empty()) continue;
        MapAreaSpatialIndex::Bounds envelope{regions[0].x, regions[0].y, regions[0].x + regions[0].w, regions[0].y + regions[0].h};
        for (const auto &r : regions) {
            envelope.left = std::min(envelope.left, r.x); envelope.top = std::min(envelope.top, r.y);
            envelope.right = std::max(envelope.right, r.x + r.w); envelope.bottom = std::max(envelope.bottom, r.y + r.h);
        }
        envelope.left += footprint.x - ARMY_GAP; envelope.top += footprint.y - ARMY_GAP;
        envelope.right += footprint.x + footprint.w + ARMY_GAP; envelope.bottom += footprint.y + footprint.h + ARMY_GAP;
        obstacles.clear();
        const float mapWidth = scene->camera.mapSize[0];
        const int copies = WorldWrap::IsValid(mapWidth) ? 1 : 0;
        for (int copy = -copies; copy <= copies; ++copy) {
            const float offset = copy * mapWidth;
            queryIds.clear();
            index.Query({envelope.left + offset, envelope.top, envelope.right + offset, envelope.bottom}, queryIds);
            for (int id : queryIds) {
                const auto &b = reservations[id].bounds;
                const Rect r{b.left - offset, b.top, b.right - b.left, b.bottom - b.top};
                for (const auto &region : regions) {
                    const Rect possible{region.x + footprint.x, region.y + footprint.y,
                                        region.w + footprint.w, region.h + footprint.h};
                    if (Intersects(Inflate(possible, ARMY_GAP), r)) { obstacles.push_back(r); break; }
                }
            }
        }
        std::sort(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            if (a.x != b.x) return a.x < b.x;
            if (a.y != b.y) return a.y < b.y;
            if (a.w != b.w) return a.w < b.w;
            return a.h < b.h;
        });
        obstacles.erase(std::unique(obstacles.begin(), obstacles.end(), [](const Rect &a, const Rect &b) {
            return a.x == b.x && a.y == b.y && a.w == b.w && a.h == b.h;
        }), obstacles.end());
        placements[areaId] = PlaceFlag(regions, sprite, area->info.constructionPos[0], area->info.constructionPos[1], scale);
    }
    obstacles.clear();
    queryIds.clear();
}
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r#####"float GetMapArmyRenderScale() {
    return g_mapArmyRenderScale * GetMapArmyScaleAdjustment();
}
"#####],
        after: r#####"float GetMapArmyRenderScale() {
    return g_mapArmyRenderScale;
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"    RenderMapAnnotations(this);

    for (CArea *RenderArea : visibleRenderAreas) {
        const bool isVisible = this->camera.IsRectInCamera(
                this->areaData[RenderArea->id].AreaPos[0], this->areaData[RenderArea->id].AreaPos[1],
                this->areaData[RenderArea->id].AreaSize[0], this->areaData[RenderArea->id].AreaSize[1]);
        if (isVisible) {
            ScopedMapConstructionArea constructionArea(RenderArea);
            RenderArea->RenderBuilding();
            if (!IsAreaFogged(fogOfWar, RenderArea->id)) {
                ScopedMapFlagRenderSuppression suppressNativeFlag;
                RenderArea->Render();
                DrawGameplayAreaBuildings(RenderArea->id, RenderArea->info.constructionPos[0], RenderArea->info.constructionPos[1]);
            }
        }
        if (isVisible && !IsAreaFogged(fogOfWar, RenderArea->id) && RenderArea->targetType == 1) {

            g_GameRes.imageArrowshadow->RenderEx(RenderArea->info.armyPos[0] - this->verticalArrowTimer * 0.5,
                                                 RenderArea->info.armyPos[1] + this->verticalArrowTimer * 0.5,
                                                 0.0, g_contenscalefactor, 0.0);
            g_GameRes.imageArrowGreen->Render(RenderArea->info.armyPos[0],
                                              RenderArea->info.armyPos[1] + this->verticalArrowTimer);
        } else if (isVisible && !IsAreaFogged(fogOfWar, RenderArea->id) && RenderArea->targetType == 2) {

            g_GameRes.imageArrowshadow->RenderEx(RenderArea->info.armyPos[0] - this->verticalArrowTimer * 0.5,
                                                 RenderArea->info.armyPos[1] + this->verticalArrowTimer * 0.5,
                                                 0.0, g_contenscalefactor, 0.0);
            g_GameRes.imageArrowYellow->Render(RenderArea->info.armyPos[0],
                                               RenderArea->info.armyPos[1] + this->verticalArrowTimer);
        }
    }

    for (CArea *area : visibleRenderAreas) {
        if (!IsAreaFogged(fogOfWar, area->id) && this->camera.IsRectInCamera(
            this->areaData[area->id].AreaPos[0], this->areaData[area->id].AreaPos[1],
            this->areaData[area->id].AreaSize[0], this->areaData[area->id].AreaSize[1])) RenderMapFlagAtSafeAnchor(this, area);
    }

"#####],
        after: r#####"    RenderMapAnnotations(this);

    for (CArea *area : visibleRenderAreas) {
        if (!IsAreaFogged(fogOfWar, area->id) && this->camera.IsRectInCamera(
            this->areaData[area->id].AreaPos[0], this->areaData[area->id].AreaPos[1],
            this->areaData[area->id].AreaSize[0], this->areaData[area->id].AreaSize[1])) RenderMapFlagAtSafeAnchor(this, area);
    }

    for (CArea *RenderArea : visibleRenderAreas) {
        const bool isVisible = this->camera.IsRectInCamera(
                this->areaData[RenderArea->id].AreaPos[0], this->areaData[RenderArea->id].AreaPos[1],
                this->areaData[RenderArea->id].AreaSize[0], this->areaData[RenderArea->id].AreaSize[1]);
        if (isVisible) {
            ScopedMapConstructionArea constructionArea(RenderArea);
            RenderArea->RenderBuilding();
            if (!IsAreaFogged(fogOfWar, RenderArea->id)) {
                ScopedMapFlagRenderSuppression suppressNativeFlag;
                RenderArea->Render();
                DrawGameplayAreaBuildings(RenderArea->id, RenderArea->info.constructionPos[0], RenderArea->info.constructionPos[1]);
            }
        }
        if (isVisible && !IsAreaFogged(fogOfWar, RenderArea->id) && RenderArea->targetType == 1) {

            g_GameRes.imageArrowshadow->RenderEx(RenderArea->info.armyPos[0] - this->verticalArrowTimer * 0.5,
                                                 RenderArea->info.armyPos[1] + this->verticalArrowTimer * 0.5,
                                                 0.0, g_contenscalefactor, 0.0);
            g_GameRes.imageArrowGreen->Render(RenderArea->info.armyPos[0],
                                              RenderArea->info.armyPos[1] + this->verticalArrowTimer);
        } else if (isVisible && !IsAreaFogged(fogOfWar, RenderArea->id) && RenderArea->targetType == 2) {

            g_GameRes.imageArrowshadow->RenderEx(RenderArea->info.armyPos[0] - this->verticalArrowTimer * 0.5,
                                                 RenderArea->info.armyPos[1] + this->verticalArrowTimer * 0.5,
                                                 0.0, g_contenscalefactor, 0.0);
            g_GameRes.imageArrowYellow->Render(RenderArea->info.armyPos[0],
                                               RenderArea->info.armyPos[1] + this->verticalArrowTimer);
        }
    }

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GameplayHud.cpp",
        before: &[r#####"        float scale=1;if(!PlaceMapBuildingGrid(mapArea,index++,count,baseWidth,baseHeight,px,py,scale))continue;
"#####],
        after: r#####"        float scale=1;if(!PlaceMapResourceBuilding(mapArea,b.id.c_str(),index++,count,baseWidth,baseHeight,px,py,scale))continue;
"#####,
    },
];
