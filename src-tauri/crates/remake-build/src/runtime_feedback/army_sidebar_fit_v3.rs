use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/SelectArmy.cpp",
        before: &[r######"    const ScopedMapObjectTuningArmy tuning(selector ? g_Scene.GetArea(selector->areaId) : nullptr, 0, 0, true);
    g_GameRes.RenderUIArmyByDef(this->army->country->name, rect.x + rect.w * 0.5f,
"######],
        after: r######"    const ScopedMapObjectTuningArmy tuning(selector ? g_Scene.GetArea(selector->areaId) : nullptr, 0, 0, true);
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
"######,
    },
];
