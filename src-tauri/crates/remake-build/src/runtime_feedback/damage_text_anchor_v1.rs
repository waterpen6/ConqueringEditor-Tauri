use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/MapObjectAnchors.h", before: &[], after: "    ScopedMapArmyPresentation(CArea *area, CArmy *army, int count, float x, float y);" },
    SourcePatch { path: "app/src/main/cpp/code/ArmyStackPresentation.h", before: &[], after: "void OffsetArmyStackPresentation(CArea *area, CArmy *army, float &x, float &y);" },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"#include "../../simulation/SimulationRuntime.h"

"####],
        after: r####"#include "../../simulation/SimulationRuntime.h"
#include "../MapObjectAnchors.h"
#include "../ArmyStackPresentation.h"
#include <algorithm>

struct BattleTextAnchor {
    float left, right, top;
};

static BattleTextAnchor CaptureBattleTextAnchor(CArea *area) {
    if (SimulationIsActive() || area == nullptr) return {};
    CArmy *army = area->GetArmy(0);
    const int count = std::max(1, std::min(4, area->armyCount));
    float x = area->info.armyPos[0], y = area->info.armyPos[1];
    const ScopedMapArmyPresentation presentation(area, army, count, x, y);
    PlaceMapArmyBase(area, count, x, y);
    if (army != nullptr) OffsetArmyStackPresentation(area, army, x, y);
    const float scale = GetMapArmyRenderScale();
    const float offsets[] = {10, 13, 15, 17};
    const float modelY = y - offsets[count - 1] * scale;
    BattleTextAnchor anchor{x - 30 * scale, x + 34 * scale, modelY - 12 * scale};
    if (army != nullptr && army->country != nullptr && army->basicAbilities != nullptr) {
        const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
        if (model != nullptr) {
            const auto &rect = model->textureRect;
            const float x0 = x - rect.refx * army->direction * scale;
            const float x1 = x + (rect.w - rect.refx) * army->direction * scale;
            anchor.left = std::min(anchor.left, std::min(x0, x1));
            anchor.right = std::max(anchor.right, std::max(x0, x1));
            anchor.top = std::min(anchor.top, modelY - rect.refy * scale);
        }
    }
    return anchor;
}

static void AddBattleDamageText(const BattleTextAnchor &anchor, int damage, bool left) {
    char text[12];
    snprintf(text, sizeof(text), "-%d", damage);
    ecText measure;
    measure.Init(&g_FightTextMgr.font);
    measure.SetText(text);
    const float halfWidth = measure.GetStringWidth(0, true) * 0.5f;
    const float x = left ? anchor.left - halfWidth - 3.0f : anchor.right + halfWidth + 3.0f;
    g_FightTextMgr.AddText(x, anchor.top - measure.GetHeight() - 3.0f, text, 0xFF0000FF);
}

static void RenderBattleAttackResults(const CFight &fight, CArea *startArea, CArea *targetArea,
        const BattleTextAnchor &startAnchor, const BattleTextAnchor &targetAnchor);

"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"    CArea* targetArea = g_Scene.GetArea(this->targetAreaId);
    if ( !targetArea || !targetArea->info.enable) {
        WriteNativeLog("Fight", "ApplyResult blocked missing target=%d", this->targetAreaId);
        return;
    }
"####],
        after: r####"    CArea* targetArea = g_Scene.GetArea(this->targetAreaId);
    if ( !targetArea || !targetArea->info.enable) {
        WriteNativeLog("Fight", "ApplyResult blocked missing target=%d", this->targetAreaId);
        return;
    }
    const BattleTextAnchor targetTextAnchor = CaptureBattleTextAnchor(targetArea);
    BattleTextAnchor startTextAnchor{};
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"        startArmyId = startArmy->basicAbilities->id;
"####],
        after: r####"        startArmyId = startArmy->basicAbilities->id;
        startTextAnchor = CaptureBattleTextAnchor(startArea);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"            ArmyDef *startAbility = startArmy->basicAbilities;
"####],
        after: r####"            ArmyDef *startAbility = startArmy->basicAbilities;
            startTextAnchor = CaptureBattleTextAnchor(startArea);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"
            this->RenderAttackResults(startArea, targetArea);
"####],
        after: r####"
            RenderBattleAttackResults(*this, startArea, targetArea, startTextAnchor, targetTextAnchor);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"
    this->RenderAttackResults(startArea, targetArea);
"####],
        after: r####"
    RenderBattleAttackResults(*this, startArea, targetArea, startTextAnchor, targetTextAnchor);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"void CFight::RenderAttackResults(CArea* startArea, CArea* targetArea){
    if (SimulationIsActive()) {
        return;
    }
    if (targetArea == nullptr) {
        return;
    }
    char tmpChar[12];
    const FogOfWarFrame fog = BuildFogOfWarFrame(&g_Scene);
    const bool startVisible = startArea != nullptr && !IsAreaFogged(fog, startArea->id);
    const bool targetVisible = !IsAreaFogged(fog, targetArea->id);
    if ( this->secondAttackIndex == 1 ){
        if ( startVisible && this->startArmyReceiveDamageFirst > 0 ){
            FireBattleEffect("effect_exp.xml", startArea);
            snprintf(tmpChar, sizeof(tmpChar), "-%d", this->startArmyReceiveDamageFirst);
            g_FightTextMgr.AddText((float)startArea->info.armyPos[0], (float)startArea->info.armyPos[1] - 30.0f, tmpChar, 0xFF0000FF);
        }
        if ( targetVisible && this->targetArmyReceiveDamageFirst > 0 ) {
            FireBattleEffect("effect_exp.xml", targetArea);
            snprintf(tmpChar, sizeof(tmpChar), "-%d", this->targetArmyReceiveDamageFirst);
            g_FightTextMgr.AddText((float)targetArea->info.armyPos[0], (float)targetArea->info.armyPos[1] - 30.0f, tmpChar, 0xFF0000FF);
        }
    }
    if ( !this->startArmySecondAttack && !this->targetArmySecondAttack ){
        if ( startVisible && this->startArmyReceiveDamage > 0 ){
            FireBattleEffect("effect_exp.xml", startArea);
            snprintf(tmpChar, sizeof(tmpChar), "-%d", this->startArmyReceiveDamage);
            g_FightTextMgr.AddText((float)startArea->info.armyPos[0], (float)startArea->info.armyPos[1] - 30.0f + (float )this->secondAttackIndex * 18.0f, tmpChar, 0xFF0000FF);

        }
        if ( targetVisible && this->targetArmyReceiveDamage > 0 ){
            FireBattleEffect("effect_exp.xml", targetArea);
            snprintf(tmpChar, sizeof(tmpChar), "-%d", this->targetArmyReceiveDamage);
            g_FightTextMgr.AddText((float)targetArea->info.armyPos[0], (float)targetArea->info.armyPos[1] - 30.0f + (float )this->secondAttackIndex * 18.0f, tmpChar, 0xFF0000FF);
        }
        if ( targetVisible && this->airStrikeType == 3 ){

            FireBattleEffect("effect_nuclearbomb.xml", targetArea);
        }
        if (startVisible || targetVisible) PlayGameSE(EXP_WAV);
    }
}

"####],
        after: r####"void CFight::RenderAttackResults(CArea* startArea, CArea* targetArea){
    RenderBattleAttackResults(*this, startArea, targetArea,
            CaptureBattleTextAnchor(startArea), CaptureBattleTextAnchor(targetArea));
}

static void RenderBattleAttackResults(const CFight &fight, CArea *startArea, CArea *targetArea,
        const BattleTextAnchor &startAnchor, const BattleTextAnchor &targetAnchor) {
    if (SimulationIsActive()) {
        return;
    }
    if (targetArea == nullptr) {
        return;
    }
    const FogOfWarFrame fog = BuildFogOfWarFrame(&g_Scene);
    const bool startVisible = startArea != nullptr && !IsAreaFogged(fog, startArea->id);
    const bool targetVisible = !IsAreaFogged(fog, targetArea->id);
    if ( fight.secondAttackIndex == 1 ){
        if ( startVisible && fight.startArmyReceiveDamageFirst > 0 ){
            FireBattleEffect("effect_exp.xml", startArea);
            AddBattleDamageText(startAnchor, fight.startArmyReceiveDamageFirst, true);
        }
        if ( targetVisible && fight.targetArmyReceiveDamageFirst > 0 ) {
            FireBattleEffect("effect_exp.xml", targetArea);
            AddBattleDamageText(targetAnchor, fight.targetArmyReceiveDamageFirst, true);
        }
    }
    if ( !fight.startArmySecondAttack && !fight.targetArmySecondAttack ){
        if ( startVisible && fight.startArmyReceiveDamage > 0 ){
            FireBattleEffect("effect_exp.xml", startArea);
            AddBattleDamageText(startAnchor, fight.startArmyReceiveDamage, false);

        }
        if ( targetVisible && fight.targetArmyReceiveDamage > 0 ){
            FireBattleEffect("effect_exp.xml", targetArea);
            AddBattleDamageText(targetAnchor, fight.targetArmyReceiveDamage, false);
        }
        if ( targetVisible && fight.airStrikeType == 3 ){

            FireBattleEffect("effect_nuclearbomb.xml", targetArea);
        }
        if (startVisible || targetVisible) PlayGameSE(EXP_WAV);
    }
}

"####,
    },
];
