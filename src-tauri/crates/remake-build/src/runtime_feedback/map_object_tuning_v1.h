#pragma once
#include "easytech.h"
#include "InterfaceArtwork.h"
#include "NativeLog.h"
#include <cmath>
#include <cstring>
#include <map>
#include <string>

struct MapObjectTuningTransform {
    float x, y, scaleX, scaleY, originX, originY;
    MapObjectTuningTransform(float px = 0, float py = 0, float sx = 1, float sy = 1, float ox = 0, float oy = 0)
        : x(px), y(py), scaleX(sx), scaleY(sy), originX(ox), originY(oy) {}
};
struct MapObjectTuningState {
    int mapId = 0;
    std::map<std::string, MapObjectTuningTransform> placements;
    std::map<const ecImage *, std::string> imageNames;
    CArea *armyArea = nullptr;
    ecImage *armyImage = nullptr;
    float armyOriginX = 0, armyOriginY = 0;
    bool uiArmy = false;
};
inline MapObjectTuningState &MapObjectTuning() { static MapObjectTuningState value; return value; }
inline void LoadMapObjectTuning(TiXmlElement *root) {
    auto &state = MapObjectTuning();
    state.placements.clear(); state.imageNames.clear(); state.armyArea = nullptr; state.armyImage = nullptr;
    if (!root) return;
    for (auto node = root->FirstChildElement("placement"); node; node = node->NextSiblingElement("placement")) {
        const char *key = node->Attribute("key"), *version = node->Attribute("version");
        double x, y, sx, sy;
        if (!key || !version || strcmp(version, "1") || node->QueryDoubleAttribute("x", &x) != TIXML_SUCCESS
            || node->QueryDoubleAttribute("y", &y) != TIXML_SUCCESS || node->QueryDoubleAttribute("scaleX", &sx) != TIXML_SUCCESS
            || node->QueryDoubleAttribute("scaleY", &sy) != TIXML_SUCCESS || !std::isfinite(x) || !std::isfinite(y)
            || !std::isfinite(sx) || !std::isfinite(sy) || std::abs(x) > 10000000 || std::abs(y) > 10000000
            || sx < 0.01 || sx > 100 || sy < 0.01 || sy > 100 || state.placements.count(key)) {
            WriteNativeLog("MapObjectTuning", "invalid placement: %s", key ? key : "missing key");
            continue;
        }
        double ox = 0, oy = 0;
        if (node->Attribute("originX") || node->Attribute("originY")) {
            if (node->QueryDoubleAttribute("originX", &ox) != TIXML_SUCCESS || node->QueryDoubleAttribute("originY", &oy) != TIXML_SUCCESS
                || !std::isfinite(ox) || !std::isfinite(oy) || std::abs(ox) > 10000000 || std::abs(oy) > 10000000) {
                WriteNativeLog("MapObjectTuning", "invalid placement origin: %s", key); continue;
            }
        }
        state.placements.emplace(key, MapObjectTuningTransform{static_cast<float>(x), static_cast<float>(y), static_cast<float>(sx), static_cast<float>(sy), static_cast<float>(ox), static_cast<float>(oy)});
    }
}
inline std::string MapObjectTuningImageName(const ecImage *image) {
    if (!image) return {};
    auto &cache = MapObjectTuning().imageNames;
    const auto found = cache.find(image);
    if (found != cache.end()) return found->second;
    for (const auto &entry : g_GameRes.textureResArmy.image) {
        const auto attr = entry.second;
        const auto &rect = image->textureRect;
        if (attr && attr->texture == image->texture && attr->x == rect.x && attr->y == rect.y
            && attr->w == rect.w && attr->h == rect.h && attr->refx == rect.refx && attr->refy == rect.refy) {
            cache.emplace(image, entry.first); return entry.first;
        }
    }
    cache.emplace(image, std::string{}); return {};
}
inline const MapObjectTuningTransform *FindMapObjectTuningName(CArea *area, const char *kind, const std::string &name) {
    const auto &state = MapObjectTuning();
    if (!area || state.placements.empty()) return nullptr;
    char prefix[64];
    snprintf(prefix, sizeof(prefix), "area:%d:%d:", state.mapId, area->id);
    const std::string key = std::string(prefix) + kind;
    if (!strcmp(kind, "model") || !strcmp(kind, "health") || !strcmp(kind, "construction") || !strcmp(kind, "installation")) {
        const auto specific = state.placements.find(std::string(key) + "@" + name);
        if (specific != state.placements.end()) return &specific->second;
    }
    auto found = state.placements.find(key);
    if (found != state.placements.end()) return &found->second;
    found = state.placements.find("type:" + name + ":" + kind);
    return found == state.placements.end() ? nullptr : &found->second;
}
inline const MapObjectTuningTransform *FindMapObjectTuning(CArea *area, const char *kind, const ecImage *image) {
    return FindMapObjectTuningName(area, kind, !strcmp(kind, "base") ? std::string("unitbase_gray_1.png") : MapObjectTuningImageName(image));
}
class ScopedMapObjectTuningArmy {
    CArea *previousArea;
    ecImage *previousImage;
    float previousX, previousY;
    bool previousUI;
public:
    ScopedMapObjectTuningArmy(CArea *area, float originX, float originY, bool ui = false) {
        auto &state = MapObjectTuning();
        previousArea = state.armyArea; previousImage = state.armyImage;
        previousX = state.armyOriginX; previousY = state.armyOriginY;
        previousUI = state.uiArmy; state.uiArmy = ui;
        state.armyArea = area; state.armyImage = nullptr; state.armyOriginX = originX; state.armyOriginY = originY;
    }
    ~ScopedMapObjectTuningArmy() {
        auto &state = MapObjectTuning(); state.armyArea = previousArea; state.armyImage = previousImage;
        state.armyOriginX = previousX; state.armyOriginY = previousY;
        state.uiArmy = previousUI;
    }
};
inline GUIRect MapObjectTuningUIRect(const char *kind, const ecImage *image, float x, float y) {
    const auto &state = MapObjectTuning();
    const auto value = state.uiArmy ? FindMapObjectTuning(state.armyArea, kind, image) : nullptr;
    return value ? GUIRect{x + value->x - value->originX, y + value->y - value->originY, value->scaleX, value->scaleY}
                 : GUIRect{x, y, 1, 1};
}
inline GUIRect MapObjectTuningArmyRect(const char *kind, const ecImage *image, float x, float y, float sx, float sy) {
    const auto &state = MapObjectTuning();
    const auto value = FindMapObjectTuning(state.armyArea, kind, image);
    if (!value) return {x, y, sx, sy};
    return {state.armyArea->info.armyPos[0] + value->x + x - state.armyOriginX,
        state.armyArea->info.armyPos[1] + value->y + y - state.armyOriginY, sx * value->scaleX, sy * value->scaleY};
}
inline void RenderTunedMapArmyImage(ecImage *image, const char *kind, float x, float y, float ox, float oy, float sx, float sy) {
    if (!image) return;
    const auto rect = MapObjectTuningArmyRect(kind, MapObjectTuning().armyImage, x, y, sx, sy);
    const auto value = FindMapObjectTuning(MapObjectTuning().armyArea, kind, MapObjectTuning().armyImage);
    image->RenderEx(rect.x + ox * (value ? value->scaleX : 1), rect.y + oy * (value ? value->scaleY : 1), 0, rect.w, rect.h);
}
inline bool RenderTunedMapConstruction(CArea *area, ecImage *image, const char *kind, float scale) {
    const auto value = FindMapObjectTuning(area, kind, image);
    if (!value) return false;
    const auto anchor = !strcmp(kind, "installation") ? area->info.installationPos : area->info.constructionPos;
    image->RenderEx(anchor[0] + value->x, anchor[1] + value->y, 0, scale * value->scaleX, scale * value->scaleY);
    return true;
}
