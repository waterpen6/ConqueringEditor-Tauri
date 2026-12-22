use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.h",
        before: &[r####"struct ecImage;"####],
        after: r####"struct CArmy;
struct ecImage;

class ScopedMapArmyPresentation {
    float previous;
public:
    ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y);
    ~ScopedMapArmyPresentation();
    ScopedMapArmyPresentation(const ScopedMapArmyPresentation &) = delete;
    ScopedMapArmyPresentation &operator=(const ScopedMapArmyPresentation &) = delete;
};
float GetMapArmyScaleAdjustment();"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"CArea *constructionArea = nullptr;"####],
        after: r####"CArea *constructionArea = nullptr;
float armyScaleAdjustment = 1;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"bool PlaceMapArmyBase(CArea *area, int count, float &x, float &y) {
    if (!area || !frameAvailable || count < 1 || count > 4 || area->id < 0 ||
        area->id >= static_cast<int>(areaRegions.size())) return false;
    const ecImage *base = g_GameRes.imageUnitbaseGrey[count - 1];
    if (!base) return false;
    const Sprite sprite = ImageSprite(base);
    const float desiredScale = GetMapArmyRenderScale();
    if (!(sprite.w > 0 && sprite.h > 0 && desiredScale > 0)) return false;
    auto &cache = armyPlacements[area->id];
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.desiredScale != desiredScale ||
        cache.sprite.w != sprite.w || cache.sprite.h != sprite.h ||
        cache.sprite.refX != sprite.refX || cache.sprite.refY != sprite.refY) {
        Placement best;
        float bestDistance = std::numeric_limits<float>::max();
        float bestOverflow = std::numeric_limits<float>::max();
        const Rect bounds = SpriteBounds(0, 0, sprite, desiredScale, desiredScale);

        for (const auto &region : areaRegions[area->id]) {
            const float left = region.x - bounds.x, top = region.y - bounds.y;
            const float right = region.x + region.w - bounds.x - bounds.w;
            const float bottom = region.y + region.h - bounds.y - bounds.h;
            const float px = right >= left ? std::max(left, std::min(x, right)) : (left + right) * 0.5f;
            const float py = bottom >= top ? std::max(top, std::min(y, bottom)) : (top + bottom) * 0.5f;
            const float overflow = bounds.w * bounds.h - std::min(bounds.w, region.w) * std::min(bounds.h, region.h);
            const float distance = (px - x) * (px - x) + (py - y) * (py - y);
            if (!best.visible || overflow < bestOverflow || (overflow == bestOverflow && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = desiredScale; best.visible = true;
                bestOverflow = overflow;
                bestDistance = distance;
            }
        }
        cache.valid = true; cache.sprite = sprite; cache.desiredScale = desiredScale;
        cache.preferredX = x; cache.preferredY = y; cache.placement = best;
    }
    if (!cache.placement.visible) return false;
    x = cache.placement.x; y = cache.placement.y;
    return true;
}"####,
r####"bool PlaceMapArmyBase(CArea *area, int count, float &x, float &y) {
    if (!area || !frameAvailable || count < 1 || count > 4 || area->id < 0 ||
        area->id >= static_cast<int>(areaRegions.size())) return false;
    const ecImage *base = g_GameRes.imageUnitbaseGrey[count - 1];
    if (!base) return false;
    const Sprite sprite = ImageSprite(base);
    const float desiredScale = GetMapArmyRenderScale();
    if (!(sprite.w > 0 && sprite.h > 0 && desiredScale > 0)) return false;
    auto &cache = armyPlacements[area->id];
    if (!cache.valid || cache.preferredX != x || cache.preferredY != y || cache.desiredScale != desiredScale ||
        cache.sprite.w != sprite.w || cache.sprite.h != sprite.h ||
        cache.sprite.refX != sprite.refX || cache.sprite.refY != sprite.refY) {
        Placement best;
        float bestDistance = std::numeric_limits<float>::max();
        float bestOverflow = std::numeric_limits<float>::max();
        const Rect bounds = SpriteBounds(0, 0, sprite, desiredScale, desiredScale);

        for (const auto &region : areaRegions[area->id]) {
            const float left = region.x - bounds.x, top = region.y - bounds.y;
            const float right = region.x + region.w - bounds.x - bounds.w;
            const float bottom = region.y + region.h - bounds.y - bounds.h;
            const float px = std::max(region.x, std::min(region.x + region.w,
                right >= left ? std::max(left, std::min(x, right)) : x));
            const float py = std::max(region.y, std::min(region.y + region.h,
                bottom >= top ? std::max(top, std::min(y, bottom)) : y));
            const float overflow = bounds.w * bounds.h - std::min(bounds.w, region.w) * std::min(bounds.h, region.h);
            const float distance = (px - x) * (px - x) + (py - y) * (py - y);
            if (!best.visible || overflow < bestOverflow || (overflow == bestOverflow && distance < bestDistance)) {
                best.x = px; best.y = py; best.scale = desiredScale; best.visible = true;
                bestOverflow = overflow;
                bestDistance = distance;
            }
        }
        cache.valid = true; cache.sprite = sprite; cache.desiredScale = desiredScale;
        cache.preferredX = x; cache.preferredY = y; cache.placement = best;
    }
    if (!cache.placement.visible) return false;
    x = cache.placement.x; y = cache.placement.y;
    return true;
}"####],
        after: r####"bool PlaceMapArmyBase(CArea *area, int count, float &, float &) {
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

ScopedMapArmyPresentation::~ScopedMapArmyPresentation() { armyScaleAdjustment = previous; }"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"    return g_mapArmyRenderScale;"####],
        after: r####"    return g_mapArmyRenderScale * GetMapArmyScaleAdjustment();"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r####"    if (!PlaceMapArmyBase(this, armyCount, x, y)) return;"####],
        after: r####"    const ScopedMapArmyPresentation presentation(this, army, armyCount, x, y);
    if (!PlaceMapArmyBase(this, armyCount, x, y)) return;"####,
    },
];

