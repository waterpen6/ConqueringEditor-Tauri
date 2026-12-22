use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r######"#include "MapObjectAnchors.h"
#include "InterfaceArtwork.h"
#include "easytech.h"
#include <cstring>
#include "ToolBox.h"
#include <cmath>
"######],
        after: r######"#include "MapObjectAnchors.h"
#include "InterfaceArtwork.h"
#include "easytech.h"
#include "MapObjectTuning.h"
#include <cstring>
#include "ToolBox.h"
#include <cmath>
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r######"}

void LoadMapObjectScaleConfig() {
    g_mapArmyRenderScale = MAP_OBJECT_SCALE_DEFAULT;
    g_mapBuildingRenderScale = MAP_OBJECT_SCALE_DEFAULT;
    g_mapConstructionRenderScale = MAP_OBJECT_SCALE_DEFAULT;
"######],
        after: r######"}

void LoadMapObjectScaleConfig() {
    LoadMapObjectTuning(nullptr);
    g_mapArmyRenderScale = MAP_OBJECT_SCALE_DEFAULT;
    g_mapBuildingRenderScale = MAP_OBJECT_SCALE_DEFAULT;
    g_mapConstructionRenderScale = MAP_OBJECT_SCALE_DEFAULT;
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r######"        return;
    }
    const char *flagVisibility = root->Attribute("flagsOnlyWithArmies");
    g_mapFlagsOnlyWithArmies = flagVisibility && (!strcmp(flagVisibility, "true") || !strcmp(flagVisibility, "1"));
    float army = MAP_OBJECT_SCALE_DEFAULT;
    float building = MAP_OBJECT_SCALE_DEFAULT;
"######],
        after: r######"        return;
    }
    const char *flagVisibility = root->Attribute("flagsOnlyWithArmies");
    LoadMapObjectTuning(root);
    g_mapFlagsOnlyWithArmies = flagVisibility && (!strcmp(flagVisibility, "true") || !strcmp(flagVisibility, "1"));
    float army = MAP_OBJECT_SCALE_DEFAULT;
    float building = MAP_OBJECT_SCALE_DEFAULT;
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r######"                              int cards, int level) {
    float tmp[4] = {10.0f, 13.0f, 15.0f, 17.0f};
    const float scale = GetMapArmyRenderScale();
    const InterfaceArtworkScope transform({x, y, 1, 1}, {x, y, scale, scale});
    y -= tmp[armyCount - 1];
    this->imageHpbar->Render(x - 30.0f, y - 12.0f);
    this->imageHpbarFill->SetColor(HpColor(hp, maxHp), -1);
"######],
        after: r######"                              int cards, int level) {
    float tmp[4] = {10.0f, 13.0f, 15.0f, 17.0f};
    const float scale = GetMapArmyRenderScale();
    const InterfaceArtworkScope transform({x, y, 1, 1}, MapObjectTuningArmyRect("health", MapObjectTuning().armyImage, x, y, scale, scale));
    y -= tmp[armyCount - 1];
    this->imageHpbar->Render(x - 30.0f, y - 12.0f);
    this->imageHpbarFill->SetColor(HpColor(hp, maxHp), -1);
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r######"                                 int MaxHP, int Movement, int Cards, int Level) {
    ecImage *ArmyImage = this->GetArmyImageByDef(CountryName, armyDef, sea);
    if (ArmyImage != nullptr) {
        ArmyImage->SetColor(0xFFFFFFFF, -1);
        const auto &frame = ArmyImage->textureRect;
        ArmyImage->RenderEx(x + frame.w * 0.5f - frame.refx,
                           y - 12.0f - frame.h + frame.refy, 0.0f, -1.0f, 1.0f);
    }
    this->imageHpbar->Render(x - 30.0f, y - 12.0f);
    this->imageHpbarFill->SetColor(HpColor(HP, MaxHP), -1);
    this->imageHpbarFill->RenderEx(x - 11.0f, y - 4.0f, 0.0, GetSafeHpFillScale(HP, MaxHP),
"######],
        after: r######"                                 int MaxHP, int Movement, int Cards, int Level) {
    ecImage *ArmyImage = this->GetArmyImageByDef(CountryName, armyDef, sea);
    if (ArmyImage != nullptr) {
        const InterfaceArtworkScope modelTransform({x, y, 1, 1}, MapObjectTuningUIRect("model", ArmyImage, x, y));
        ArmyImage->SetColor(0xFFFFFFFF, -1);
        const auto &frame = ArmyImage->textureRect;
        ArmyImage->RenderEx(x + frame.w * 0.5f - frame.refx,
                           y - 12.0f - frame.h + frame.refy, 0.0f, -1.0f, 1.0f);
    }
    const InterfaceArtworkScope healthTransform({x, y, 1, 1}, MapObjectTuningUIRect("health", ArmyImage, x, y));
    this->imageHpbar->Render(x - 30.0f, y - 12.0f);
    this->imageHpbarFill->SetColor(HpColor(HP, MaxHP), -1);
    this->imageHpbarFill->RenderEx(x - 11.0f, y - 4.0f, 0.0, GetSafeHpFillScale(HP, MaxHP),
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r######"    }
    int armyType = army->id;
    ecImage* army_image = this->GetArmyImageByDef(countryName, army, sea);
    if ( army_image != nullptr){
        float scale = GetMapArmyRenderScale();
        unsigned int allianceColor = GetAllianceColor(alliance);
        this->imageUnitbaseGrey[armyCount - 1]->SetColor(allianceColor, -1);
        this->imageUnitbaseGrey[armyCount - 1]->RenderEx(x, y, 0.0f, scale, scale);
        army_image->SetColor(color, -1);
        army_image->RenderEx(x, y - tmp[armyCount-1] * scale, 0.0f, direction * scale, scale);
        if ( sea && !army->IsNavy() && !army->CanSailWithoutTransport() ){
            if (this->imageMarkCarriersNew.find(armyType) == this->imageMarkCarriersNew.end()){
                armyType = INFANTRY;
            }
            this->imageMarkCarriersColor[3]->SetColor(allianceColor, -1);
            this->imageMarkCarriersColor[3]->RenderEx(x, y - 20.0f * scale, 0.0f, scale, scale);

            this->imageMarkCarriersNew[armyType]->RenderEx(x, y - 20.0f * scale, 0.0f, scale, scale);
        }
    }
}
"######],
        after: r######"    }
    int armyType = army->id;
    ecImage* army_image = this->GetArmyImageByDef(countryName, army, sea);
    MapObjectTuning().armyImage = army_image;
    if ( army_image != nullptr){
        float scale = GetMapArmyRenderScale();
        unsigned int allianceColor = GetAllianceColor(alliance);
        this->imageUnitbaseGrey[armyCount - 1]->SetColor(allianceColor, -1);
        RenderTunedMapArmyImage(this->imageUnitbaseGrey[armyCount - 1], "base", x, y, 0, 0, scale, scale);
        army_image->SetColor(color, -1);
        RenderTunedMapArmyImage(army_image, "model", x, y, 0, -tmp[armyCount-1] * scale, direction * scale, scale);
        if ( sea && !army->IsNavy() && !army->CanSailWithoutTransport() ){
            if (this->imageMarkCarriersNew.find(armyType) == this->imageMarkCarriersNew.end()){
                armyType = INFANTRY;
            }
            this->imageMarkCarriersColor[3]->SetColor(allianceColor, -1);
            RenderTunedMapArmyImage(this->imageMarkCarriersColor[3], "model", x, y, 0, -20.0f * scale, scale, scale);

            RenderTunedMapArmyImage(this->imageMarkCarriersNew[armyType], "model", x, y, 0, -20.0f * scale, scale, scale);
        }
    }
}
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r######"#include "MapObjectAnchors.h"
#include "ArmyStackPresentation.h"
#include "easytech.h"
#include "easytech/WorldWrap.h"
"######],
        after: r######"#include "MapObjectAnchors.h"
#include "MapObjectTuning.h"
#include "ArmyStackPresentation.h"
#include "easytech.h"
#include "easytech/WorldWrap.h"
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.cpp",
        before: &[r######"
void RenderContainedMapConstruction(ecImage *image, float x, float y, float scale) {
    if (!image) return;
    if (layoutPrepared && constructionArea && constructionArea->id >= 0
        && constructionArea->id < static_cast<int>(constructionAnchors.size())) {
        bool installation = false;
"######],
        after: r######"
void RenderContainedMapConstruction(ecImage *image, float x, float y, float scale) {
    if (!image) return;
    bool tunedInstallation = false;
    for (int i = 0; i < 4; ++i) if (g_GameRes.imageBuildmarkInstalltion[i] == image) tunedInstallation = true;
    if (RenderTunedMapConstruction(constructionArea, image, tunedInstallation ? "installation" : "construction", scale)) return;
    if (layoutPrepared && constructionArea && constructionArea->id >= 0
        && constructionArea->id < static_cast<int>(constructionAnchors.size())) {
        bool installation = false;
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r######"#include "NativeLog.h"
#include "SignedTaxIncome.h"
#include "MapObjectAnchors.h"
#include "AreaMovementCost.h"

float g_contenscalefactor = 2.0;
"######],
        after: r######"#include "NativeLog.h"
#include "SignedTaxIncome.h"
#include "MapObjectAnchors.h"
#include "MapObjectTuning.h"
#include "AreaMovementCost.h"

float g_contenscalefactor = 2.0;
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r######"}

void CScene::LoadAreaTax(int MapID) {
    TiXmlDocument* Xml;
    char TaxFileName[16];
    ScenarioAreaBaseIndustry.assign(this->areaCount, 0);
"######],
        after: r######"}

void CScene::LoadAreaTax(int MapID) {
    MapObjectTuning().mapId = MapID;
    TiXmlDocument* Xml;
    char TaxFileName[16];
    ScenarioAreaBaseIndustry.assign(this->areaCount, 0);
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"#include "../ConquestScenarioEvents.h"
#include "../../simulation/SimulationRuntime.h"
#include "../MapObjectAnchors.h"
#include "../InterfaceArtwork.h"
#include "../ArmyStackPresentation.h"
#include "../MapPerformance.h"
"######],
        after: r######"#include "../ConquestScenarioEvents.h"
#include "../../simulation/SimulationRuntime.h"
#include "../MapObjectAnchors.h"
#include "../MapObjectTuning.h"
#include "../InterfaceArtwork.h"
#include "../ArmyStackPresentation.h"
#include "../MapPerformance.h"
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"        return;
    }
    const ScopedMapArmyPresentation presentation(this, army, armyCount, x, y);
    if (!PlaceMapArmyBase(this, armyCount, x, y)) return;
    OffsetArmyStackPresentation(this, army, x, y);
    bool eventHighlighted = IsConquestScenarioAreaHighlighted(this->id) || IsConquestScenarioArmyHighlighted(army);
    if (!eventHighlighted) {
"######],
        after: r######"        return;
    }
    const ScopedMapArmyPresentation presentation(this, army, armyCount, x, y);
    const float tuningMotionX = x - this->info.armyPos[0], tuningMotionY = y - this->info.armyPos[1];
    if (!PlaceMapArmyBase(this, armyCount, x, y)) return;
    const ScopedMapObjectTuningArmy tuning(this, x - tuningMotionX, y - tuningMotionY);
    OffsetArmyStackPresentation(this, army, x, y);
    bool eventHighlighted = IsConquestScenarioAreaHighlighted(this->id) || IsConquestScenarioArmyHighlighted(army);
    if (!eventHighlighted) {
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"                             army->cards, commander ? 0 : army->level);
    if (commander) {
        const float scale = GetMapArmyRenderScale();
        const InterfaceArtworkScope transform({x, y, 1, 1}, {x, y, scale, scale});
        if (army->country->ai) {
            g_GameRes.RenderAICommanderMedal(armyCount, x, y,
                    army->country->name, army->country->alliance);
"######],
        after: r######"                             army->cards, commander ? 0 : army->level);
    if (commander) {
        const float scale = GetMapArmyRenderScale();
        const InterfaceArtworkScope transform({x, y, 1, 1}, MapObjectTuningArmyRect("health", MapObjectTuning().armyImage, x, y, scale, scale));
        if (army->country->ai) {
            g_GameRes.RenderAICommanderMedal(armyCount, x, y,
                    army->country->name, army->country->alliance);
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"                    army->country->GetCommanderLevel());
        }
    }
    RenderArmyDisplayName(army, x, y);
    DrawArmyCommanderPortrait(army, x, y, GetMapArmyRenderScale(), imageColor);
    if (eventHighlighted) {
"######],
        after: r######"                    army->country->GetCommanderLevel());
        }
    }
    const float attachmentScale = GetMapArmyRenderScale();
    const InterfaceArtworkScope attachedModelTransform({x, y, attachmentScale, attachmentScale},
        MapObjectTuningArmyRect("model", MapObjectTuning().armyImage, x, y, attachmentScale, attachmentScale));
    RenderArmyDisplayName(army, x, y);
    DrawArmyCommanderPortrait(army, x, y, GetMapArmyRenderScale(), imageColor);
    if (eventHighlighted) {
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r######"#include "../MapObjectAnchors.h"
#include "../ArmyStackPresentation.h"
#include <algorithm>

struct BattleTextAnchor {
    float x, y;
"######],
        after: r######"#include "../MapObjectAnchors.h"
#include "../ArmyStackPresentation.h"
#include <algorithm>
#include "../MapObjectTuning.h"

struct BattleTextAnchor {
    float x, y;
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r######"    float x = area->info.armyPos[0], y = area->info.armyPos[1];
    const ScopedMapArmyPresentation presentation(area, army, count, x, y);
    PlaceMapArmyBase(area, count, x, y);
    if (army != nullptr) OffsetArmyStackPresentation(area, army, x, y);
    const float scale = GetMapArmyRenderScale();
    const float offsets[] = {10, 13, 15, 17};
"######],
        after: r######"    float x = area->info.armyPos[0], y = area->info.armyPos[1];
    const ScopedMapArmyPresentation presentation(area, army, count, x, y);
    PlaceMapArmyBase(area, count, x, y);
    const ScopedMapObjectTuningArmy tuning(area, x, y);
    if (army != nullptr) OffsetArmyStackPresentation(area, army, x, y);
    const float scale = GetMapArmyRenderScale();
    const float offsets[] = {10, 13, 15, 17};
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r######"        const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
        if (model != nullptr) {
            const auto &rect = model->textureRect;
            anchor.x = x + (rect.w * 0.5f - rect.refx) * army->direction * scale;
            anchor.y = modelY + (rect.h * 0.5f - rect.refy) * scale;
        }
    }
    return anchor;
"######],
        after: r######"        const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
        if (model != nullptr) {
            const auto &rect = model->textureRect;
            const auto tuned = MapObjectTuningArmyRect("model", model, x, y, army->direction * scale, scale);
            anchor.x = tuned.x + (rect.w * 0.5f - rect.refx) * tuned.w;
            anchor.y = tuned.y + (rect.h * 0.5f - rect.refy - offsets[count - 1]) * tuned.h;
        }
    }
    return anchor;
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/SelectArmy.cpp",
        before: &[r######"#include "MainHudConfig.h"
#include "GameplayRules.h"
#include "ArmyStackPresentation.h"
#include <algorithm>
#include <array>
#include <chrono>
"######],
        after: r######"#include "MainHudConfig.h"
#include "GameplayRules.h"
#include "ArmyStackPresentation.h"
#include "MapObjectTuning.h"
#include <algorithm>
#include <array>
#include <chrono>
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/SelectArmy.cpp",
        before: &[r######"    if (this->army == nullptr || this->army->country == nullptr ||
        this->army->basicAbilities == nullptr)
        return;
    g_GameRes.RenderUIArmyByDef(this->army->country->name, rect.x + rect.w * 0.5f,
                                rect.y + rect.h, this->army->basicAbilities, false,
                                this->army->hp, this->army->GetMaxStrength(), this->army->GetVisibleMovement(),
"######],
        after: r######"    if (this->army == nullptr || this->army->country == nullptr ||
        this->army->basicAbilities == nullptr)
        return;
    const auto selector = static_cast<GUISelArmy *>(this->parent);
    const ScopedMapObjectTuningArmy tuning(selector ? g_Scene.GetArea(selector->areaId) : nullptr, 0, 0, true);
    g_GameRes.RenderUIArmyByDef(this->army->country->name, rect.x + rect.w * 0.5f,
                                rect.y + rect.h, this->army->basicAbilities, false,
                                this->army->hp, this->army->GetMaxStrength(), this->army->GetVisibleMovement(),
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/GameplayHud.cpp",
        before: &[r######"#include <sstream>
#include <cmath>
#include "MapObjectAnchors.h"
#include "ConquestTitleTexture.h"
#include "CardUiConfig.h"
#include "MainHudConfig.h"
"######],
        after: r######"#include <sstream>
#include <cmath>
#include "MapObjectAnchors.h"
#include "MapObjectTuning.h"
#include "ConquestTitleTexture.h"
#include "CardUiConfig.h"
#include "MainHudConfig.h"
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/GameplayHud.cpp",
        before: &[r######"        const float baseWidth=(city?city->textureRect.w:40.5f)*constructionScale,baseHeight=(city?city->textureRect.h:45.5f)*constructionScale;
        float px=x+(city?city->textureRect.w/2-city->textureRect.refx:0)*constructionScale;
        float py=y+(city?city->textureRect.h/2-city->textureRect.refy:0)*constructionScale;
        float scale=1;if(!PlaceMapResourceBuilding(mapArea,b.id.c_str(),index++,count,baseWidth,baseHeight,px,py,scale))continue;
        const float width=baseWidth*scale,height=baseHeight*scale;
        const std::string name=Gameplay::BuildingIcon(b,level->second);
        auto icon=buildingIcons.find(name);if(icon==buildingIcons.end())icon=buildingIcons.insert({name,LoadResourceIcon(name)}).first;
        if(icon->second){const auto &crop=iconBounds.at(name);ecImage image(icon->second,crop.x,crop.y,crop.width,crop.height);image.RenderEx(px-width/2,py-height/2,0,width/crop.width,height/crop.height);}
"######],
        after: r######"        const float baseWidth=(city?city->textureRect.w:40.5f)*constructionScale,baseHeight=(city?city->textureRect.h:45.5f)*constructionScale;
        float px=x+(city?city->textureRect.w/2-city->textureRect.refx:0)*constructionScale;
        float py=y+(city?city->textureRect.h/2-city->textureRect.refy:0)*constructionScale;
        const std::string tuningKind="resource-"+b.id;
        const auto tuned=FindMapObjectTuningName(mapArea,tuningKind.c_str(),"resource-"+b.id+".png");
        float scale=1;const int slot=index++;
        if(tuned){px=mapArea->info.constructionPos[0]+tuned->x;py=mapArea->info.constructionPos[1]+tuned->y;}
        else if(!PlaceMapResourceBuilding(mapArea,b.id.c_str(),slot,count,baseWidth,baseHeight,px,py,scale))continue;
        const float width=baseWidth*(tuned?tuned->scaleX:scale),height=baseHeight*(tuned?tuned->scaleY:scale);
        const std::string name=Gameplay::BuildingIcon(b,level->second);
        auto icon=buildingIcons.find(name);if(icon==buildingIcons.end())icon=buildingIcons.insert({name,LoadResourceIcon(name)}).first;
        if(icon->second){const auto &crop=iconBounds.at(name);ecImage image(icon->second,crop.x,crop.y,crop.width,crop.height);image.RenderEx(px-width/2,py-height/2,0,width/crop.width,height/crop.height);}
"######,
    },
    SourcePatch { path: "app/src/main/cpp/code/MapObjectTuning.h", before: &[], after: include_str!("map_object_tuning_v1.h") },
];
