use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"void RenderMapFlagAtSafeAnchor(CScene *scene, CArea *area) {
    if (!frameAvailable || scene != regionScene || !area || !area->info.enable || !area->country || area->id < 0
        || area->id >= static_cast<int>(placements.size())) return;
    const auto flag = g_GameRes.imageFlag.find(area->country->name);
    if (flag == g_GameRes.imageFlag.end() || !flag->second) return;
    const Sprite source = ImageSprite(flag->second);
    if (!(source.w > 0 && source.h > 0)) return;
    const auto &p = placements[area->id];
    if (p.visible) flag->second->RenderEx(
        p.x + (source.refX * FLAG_WIDTH / source.w - FLAG_WIDTH * 0.5f) * p.scale,
        p.y + (source.refY * FLAG_HEIGHT / source.h - FLAG_HEIGHT) * p.scale, 0,
        p.scale * FLAG_WIDTH / source.w, p.scale * FLAG_HEIGHT / source.h);
}"####],
        after: r####"void RenderMapFlagAtSafeAnchor(CScene *scene, CArea *area) {
    if (!frameAvailable || scene != regionScene || !area || !area->info.enable || !area->country || area->id < 0
        || area->id >= static_cast<int>(placements.size())) return;
    const auto flag = g_GameRes.imageFlag.find(area->country->name);
    if (flag == g_GameRes.imageFlag.end() || !flag->second) return;
    const Sprite source = ImageSprite(flag->second);
    if (!(source.w > 0 && source.h > 0)) return;
    const auto &p = placements[area->id];
    if (p.visible && source.w >= source.h) {
        const float left = p.x - FLAG_WIDTH * 0.5f * p.scale;
        const float top = p.y - FLAG_HEIGHT * p.scale;
        auto native = g_GameRes.imageFlag.find("cn");
        if (native == g_GameRes.imageFlag.end() || !native->second ||
            native->second->textureRect.h <= native->second->textureRect.w) {
            native = std::find_if(g_GameRes.imageFlag.begin(), g_GameRes.imageFlag.end(),
                [](const std::pair<const std::string, ecImage *> &entry) {
                    return entry.second && entry.second->textureRect.h > entry.second->textureRect.w;
                });
        }
        if (native != g_GameRes.imageFlag.end()) {
            const auto &r = native->second->textureRect;
            ecImage pole(native->second->texture, r.x, r.y, r.w * 22.0f / 65.0f, r.h);
            pole.RenderStretch(left, top, left + 11.0f * p.scale, top + FLAG_HEIGHT * p.scale);
            ecImage shadow(native->second->texture, r.x + r.w * 22.0f / 65.0f,
                           r.y + r.h * 50.0f / 115.0f, r.w * 43.0f / 65.0f, r.h * 65.0f / 115.0f);
            shadow.RenderStretch(left + 11.0f * p.scale, top + 25.0f * p.scale,
                                 left + FLAG_WIDTH * p.scale, top + FLAG_HEIGHT * p.scale);
        }
        const float width = 22.0f * p.scale;
        const float height = width * source.h / source.w;
        const float clothX = left + 10.5f * p.scale, clothY = top + 9.0f * p.scale;
        flag->second->RenderStretch(clothX, clothY, clothX + width, clothY + height);
        return;
    }
    if (p.visible) flag->second->RenderEx(
        p.x + (source.refX * FLAG_WIDTH / source.w - FLAG_WIDTH * 0.5f) * p.scale,
        p.y + (source.refY * FLAG_HEIGHT / source.h - FLAG_HEIGHT) * p.scale, 0,
        p.scale * FLAG_WIDTH / source.w, p.scale * FLAG_HEIGHT / source.h);
}"####,
    },
];
