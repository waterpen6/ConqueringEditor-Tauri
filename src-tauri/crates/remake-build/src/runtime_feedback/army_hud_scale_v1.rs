use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/InterfaceScreenConfig.cpp",
        before: &[],
        after: r####"InterfaceArtworkScope::~InterfaceArtworkScope() {
    std::copy(previous, previous + 6, artworkMatrix);
    artworkMatrixActive = wasActive;
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"#include "AllianceIdentity.h"
#include "ArmyCountryResources.h"
#include "MapObjectAnchors.h"
#include "easytech.h"
#include <cstring>
#include "ToolBox.h""####],
        after: r####"#include "AllianceIdentity.h"
#include "ArmyCountryResources.h"
#include "MapObjectAnchors.h"
#include "InterfaceArtwork.h"
#include "easytech.h"
#include <cstring>
#include "ToolBox.h""####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"void CGameRes::RenderArmyInfo(int armyCount, float x, float y, int hp, int maxHp, int movement,
                              int cards, int level) {
    float tmp[4] = {10.0f, 13.0f, 15.0f, 17.0f};
    y -= tmp[armyCount - 1] * GetMapArmyRenderScale();
    this->imageHpbar->Render(x - 30.0f, y - 12.0f);
    this->imageHpbarFill->SetColor(HpColor(hp, maxHp), -1);
    this->imageHpbarFill->RenderEx(x - 11.0f, y - 4.0f, 0.0, GetSafeHpFillScale(hp, maxHp),"####],
        after: r####"void CGameRes::RenderArmyInfo(int armyCount, float x, float y, int hp, int maxHp, int movement,
                              int cards, int level) {
    float tmp[4] = {10.0f, 13.0f, 15.0f, 17.0f};
    const float scale = GetMapArmyRenderScale();
    const InterfaceArtworkScope transform({x, y, 1, 1}, {x, y, scale, scale});
    y -= tmp[armyCount - 1];
    this->imageHpbar->Render(x - 30.0f, y - 12.0f);
    this->imageHpbarFill->SetColor(HpColor(hp, maxHp), -1);
    this->imageHpbarFill->RenderEx(x - 11.0f, y - 4.0f, 0.0, GetSafeHpFillScale(hp, maxHp),"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r####"#include "../ConquestScenarioEvents.h"
#include "../../simulation/SimulationRuntime.h"
#include "../MapObjectAnchors.h"
#include "../ArmyStackPresentation.h"
#include "../MapPerformance.h"
#include "../CommanderPortraits.h""####],
        after: r####"#include "../ConquestScenarioEvents.h"
#include "../../simulation/SimulationRuntime.h"
#include "../MapObjectAnchors.h"
#include "../InterfaceArtwork.h"
#include "../ArmyStackPresentation.h"
#include "../MapPerformance.h"
#include "../CommanderPortraits.h""####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r####"    g_GameRes.RenderArmyInfo(armyCount, x, y, army->hp, army->GetMaxStrength(), army->GetVisibleMovement(),
                             army->cards, commander ? 0 : army->level);
    if (commander) {
        const float stackOffsets[] = {10.0f, 13.0f, 15.0f, 17.0f};
        const float medalY = y - stackOffsets[armyCount - 1] * (GetMapArmyRenderScale() - 1.0f);
        if (army->country->ai) {
            g_GameRes.RenderAICommanderMedal(armyCount, x, medalY,
                    army->country->name, army->country->alliance);
        } else {
            g_GameRes.RenderCommanderMedal(armyCount, x, medalY,
                    army->country->GetCommanderLevel());
        }
    }"####],
        after: r####"    g_GameRes.RenderArmyInfo(armyCount, x, y, army->hp, army->GetMaxStrength(), army->GetVisibleMovement(),
                             army->cards, commander ? 0 : army->level);
    if (commander) {
        const float scale = GetMapArmyRenderScale();
        const InterfaceArtworkScope transform({x, y, 1, 1}, {x, y, scale, scale});
        if (army->country->ai) {
            g_GameRes.RenderAICommanderMedal(armyCount, x, y,
                    army->country->name, army->country->alliance);
        } else {
            g_GameRes.RenderCommanderMedal(armyCount, x, y,
                    army->country->GetCommanderLevel());
        }
    }"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
    if (base) result.push_back(SpriteBounds(x, y, ImageSprite(base), scale, scale));
    if (model) result.push_back(SpriteBounds(x, y-offsets[count-1]*scale, ImageSprite(model), army->direction*scale, scale));
    result.push_back({x-30, y-offsets[count-1]*scale-12, 64, 24});
}

Rect UnionBounds(const Rect &a, const Rect &b) {"####],
        after: r####"    const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
    if (base) result.push_back(SpriteBounds(x, y, ImageSprite(base), scale, scale));
    if (model) result.push_back(SpriteBounds(x, y-offsets[count-1]*scale, ImageSprite(model), army->direction*scale, scale));
    result.push_back({x-30*scale, y-(offsets[count-1]+12)*scale, 64*scale, 24*scale});
}

Rect UnionBounds(const Rect &a, const Rect &b) {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"
struct FixedObjectSlot {
    Rect contained, collision; float x, y, overflowWeight; bool keepInside;
    bool preserveHud = false;
    std::vector<Rect> collisionParts;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity(), bool inside = false)
        : contained(a), collision(b), x(px), y(py), overflowWeight(weight), keepInside(inside) {}"####],
        after: r####"
struct FixedObjectSlot {
    Rect contained, collision; float x, y, overflowWeight; bool keepInside;
    std::vector<Rect> collisionParts;
    FixedObjectSlot(Rect a, Rect b, float px, float py, float weight = std::numeric_limits<float>::infinity(), bool inside = false)
        : contained(a), collision(b), x(px), y(py), overflowWeight(weight), keepInside(inside) {}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    std::vector<Rect> parts;
    for (const auto &r : slot.collisionParts.empty() ? std::vector<Rect>{slot.collision} : slot.collisionParts)
        parts.push_back(scaled(r));
    if (slot.preserveHud) parts.push_back({-30, slot.collision.y, 64, 12-slot.collision.y});
    Rect collision = scaled(slot.collision);
    for (const auto &r : parts) collision = UnionBounds(collision, r);
    slot.contained = scaled(b); slot.collision = collision; slot.collisionParts = FixedFootprintParts(parts);"####],
        after: r####"    std::vector<Rect> parts;
    for (const auto &r : slot.collisionParts.empty() ? std::vector<Rect>{slot.collision} : slot.collisionParts)
        parts.push_back(scaled(r));
    Rect collision = scaled(slot.collision);
    for (const auto &r : parts) collision = UnionBounds(collision, r);
    slot.contained = scaled(b); slot.collision = collision; slot.collisionParts = FixedFootprintParts(parts);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"    for (int i = 0; i < 3; ++i) extend(construction, g_GameRes.imageBuildmarkFactory[i], constructionScale);
    extend(construction, g_GameRes.imageBuildmarkAirport, constructionScale);
    extend(construction, g_GameRes.imageBuildmarkPort, buildingScale);
    Rect body = UnionBounds(base, {-30, -17*armyScale-12, 64, 7*armyScale+24});
    std::vector<Rect> bodyParts{base, {-30, -17*armyScale-12, 64, 7*armyScale+24}};
    std::vector<std::string> explicitSprites;
    for (const auto &group : CObjectDef::Instance()->mapArmyDefList) if (group.second)
        for (const auto &entry : group.second->def) if (entry.second && !entry.second->sprite.empty())"####],
        after: r####"    for (int i = 0; i < 3; ++i) extend(construction, g_GameRes.imageBuildmarkFactory[i], constructionScale);
    extend(construction, g_GameRes.imageBuildmarkAirport, constructionScale);
    extend(construction, g_GameRes.imageBuildmarkPort, buildingScale);
    Rect body = UnionBounds(base, {-30*armyScale, -29*armyScale, 64*armyScale, 31*armyScale});
    std::vector<Rect> bodyParts{base, {-30*armyScale, -29*armyScale, 64*armyScale, 31*armyScale}};
    std::vector<std::string> explicitSprites;
    for (const auto &group : CObjectDef::Instance()->mapArmyDefList) if (group.second)
        for (const auto &entry : group.second->def) if (entry.second && !entry.second->sprite.empty())"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r####"            {installation, installation, installationX, installationY},
            {flagBounds, flagBounds, constructionX, constructionY}};
        slots.front().collisionParts = bodyParts;
        slots.front().preserveHud = true;
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
            slots.push_back({resource, resource, constructionX, constructionY});
        const auto &data = scene->areaData[id];"####],
        after: r####"            {installation, installation, installationX, installationY},
            {flagBounds, flagBounds, constructionX, constructionY}};
        slots.front().collisionParts = bodyParts;
        for (std::size_t i = 0; i < resourceIds.size(); ++i)
            slots.push_back({resource, resource, constructionX, constructionY});
        const auto &data = scene->areaData[id];"####,
    },
];

