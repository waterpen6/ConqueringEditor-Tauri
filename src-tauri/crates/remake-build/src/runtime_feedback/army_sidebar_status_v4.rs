use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectTuning.h",
        before: &[r######"        : x(px), y(py), scaleX(sx), scaleY(sy), originX(ox), originY(oy) {}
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
"######],
        after: r######"        : x(px), y(py), scaleX(sx), scaleY(sy), originX(ox), originY(oy) {}
};
struct MapObjectTuningState {
    int mapId = 0;
    std::map<std::string, MapObjectTuningTransform> placements;
    std::map<const ecImage *, std::string> imageNames;
    CArea *armyArea = nullptr;
    ecImage *armyImage = nullptr;
    float armyOriginX = 0, armyOriginY = 0;
    bool uiArmy = false;
    bool uiArmyPreview = false;
    GUIRect uiArmyModelRect{}, uiArmyHealthRect{};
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectTuning.h",
        before: &[r######"    return found == state.placements.end() ? nullptr : &found->second;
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
"######],
        after: r######"    return found == state.placements.end() ? nullptr : &found->second;
}
inline const MapObjectTuningTransform *FindMapObjectTuning(CArea *area, const char *kind, const ecImage *image) {
    return FindMapObjectTuningName(area, kind, !strcmp(kind, "base") ? std::string("unitbase_gray_1.png") : MapObjectTuningImageName(image));
}
class ScopedMapObjectTuningArmy {
    CArea *previousArea;
    ecImage *previousImage;
    float previousX, previousY;
    bool previousUI;
    bool previousPreview;
    GUIRect previousModelRect, previousHealthRect;
public:
    ScopedMapObjectTuningArmy(CArea *area, float originX, float originY, bool ui = false) {
        auto &state = MapObjectTuning();
        previousArea = state.armyArea; previousImage = state.armyImage;
        previousX = state.armyOriginX; previousY = state.armyOriginY;
        previousUI = state.uiArmy; state.uiArmy = ui;
        previousPreview = state.uiArmyPreview; state.uiArmyPreview = false;
        previousModelRect = state.uiArmyModelRect; previousHealthRect = state.uiArmyHealthRect;
        state.armyArea = area; state.armyImage = nullptr; state.armyOriginX = originX; state.armyOriginY = originY;
    }
    ~ScopedMapObjectTuningArmy() {
        auto &state = MapObjectTuning(); state.armyArea = previousArea; state.armyImage = previousImage;
        state.armyOriginX = previousX; state.armyOriginY = previousY;
        state.uiArmy = previousUI;
        state.uiArmyPreview = previousPreview;
        state.uiArmyModelRect = previousModelRect; state.uiArmyHealthRect = previousHealthRect;
    }
};
inline GUIRect MapObjectTuningUIRect(const char *kind, const ecImage *image, float x, float y) {
    const auto &state = MapObjectTuning();
    if (state.uiArmy && state.uiArmyPreview) {
        const auto &rect = !strcmp(kind, "model") ? state.uiArmyModelRect : state.uiArmyHealthRect;
        return {x + rect.x, y + rect.y, rect.w, rect.h};
    }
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/SelectArmy.cpp",
        before: &[r######"}

void GUIArmyItem::OnRender() {
    GUIRect rect;
    this->GetAbsRect(rect);
    if (this->army == nullptr || this->army->country == nullptr ||
        this->army->basicAbilities == nullptr)
        return;
    const auto selector = static_cast<GUISelArmy *>(this->parent);
    const ScopedMapObjectTuningArmy tuning(selector ? g_Scene.GetArea(selector->areaId) : nullptr, 0, 0, true);
    const float x = rect.x + rect.w * 0.5f, y = rect.y + rect.h;
    const auto image = g_GameRes.GetArmyImageByDef(this->army->country->name, this->army->basicAbilities, false);
    const auto health = MapObjectTuningUIRect("health", image, 0, 0);
    float left = health.x - 30 * health.w, right = health.x + 40 * health.w;
    float top = health.y - (this->army->cards ? 65 : 16) * health.h, bottom = health.y + 8 * health.h;
    if (image) {
        const auto model = MapObjectTuningUIRect("model", image, 0, 0);
        const auto &frame = image->textureRect;
        left = std::min(left, model.x - frame.w * 0.5f * model.w);
        right = std::max(right, model.x + frame.w * 0.5f * model.w);
        top = std::min(top, model.y - (frame.h + 12) * model.h);
        bottom = std::max(bottom, model.y - 12 * model.h);
    }
    const float fit = std::min({1.0f, std::max(1.0f, rect.w - 4) / (right - left),
        std::max(1.0f, rect.h - 4) / (bottom - top)});
    const InterfaceArtworkScope preview({x, y, 1, 1},
        {x - (left + right) * 0.5f * fit, y - 2 - bottom * fit, fit, fit});
    g_GameRes.RenderUIArmyByDef(this->army->country->name, rect.x + rect.w * 0.5f,
                                rect.y + rect.h, this->army->basicAbilities, false,
                                this->army->hp, this->army->GetMaxStrength(), this->army->GetVisibleMovement(),
                                this->army->cards, (this->army->cards & (1 << ARMY_CARD::COMMANDER))
                                                   ? this->army->country->GetCommanderLevel()
                                                   : this->army->level);
}
"######],
        after: r######"}

void GUIArmyItem::OnRender() {
    GUIRect rect;
    this->GetAbsRect(rect);
    if (this->army == nullptr || this->army->country == nullptr ||
        this->army->basicAbilities == nullptr)
        return;
    const auto selector = static_cast<GUISelArmy *>(this->parent);
    const ScopedMapObjectTuningArmy tuning(selector ? g_Scene.GetArea(selector->areaId) : nullptr, 0, 0, true);
    const auto image = g_GameRes.GetArmyImageByDef(this->army->country->name, this->army->basicAbilities, false);
    const auto health = MapObjectTuningUIRect("health", image, 0, 0);
    const auto model = MapObjectTuningUIRect("model", image, 0, 0);
    const float healthFit = std::min({1.0f, std::max(1.0f, rect.w - 4) / (70 * health.w),
        std::max(1.0f, rect.h - 4) / (73 * health.h)});
    const float healthHeight = 20 * health.h * healthFit;
    const float fit = image ? std::min({1.0f,
        std::max(1.0f, rect.w - 4) / (image->textureRect.w * model.w),
        std::max(1.0f, rect.h - 4 - healthHeight) / (image->textureRect.h * model.h)}) : 1.0f;
    auto &preview = MapObjectTuning();
    preview.uiArmyModelRect = {model.x * fit,
        -2 - healthHeight + (model.y + 12 * model.h) * fit, model.w * fit, model.h * fit};
    preview.uiArmyHealthRect = {(health.x - 5 * health.w) * healthFit,
        -2 + (health.y - 8 * health.h) * healthFit, health.w * healthFit, health.h * healthFit};
    preview.uiArmyPreview = true;
    g_GameRes.RenderUIArmyByDef(this->army->country->name, rect.x + rect.w * 0.5f,
                                rect.y + rect.h, this->army->basicAbilities, false,
                                this->army->hp, this->army->GetMaxStrength(), this->army->GetVisibleMovement(),
                                this->army->cards, (this->army->cards & (1 << ARMY_CARD::COMMANDER))
                                                   ? this->army->country->GetCommanderLevel()
                                                   : this->army->level);
}
"######,
    },
];
