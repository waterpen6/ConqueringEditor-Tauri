use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"#include <algorithm>

struct BattleTextAnchor {
    float left, right, top;
};

static BattleTextAnchor CaptureBattleTextAnchor(CArea *area) {
"#####],
        after: r#####"#include <algorithm>

struct BattleTextAnchor {
    float x, y;
};

static BattleTextAnchor CaptureBattleTextAnchor(CArea *area) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"    const float scale = GetMapArmyRenderScale();
    const float offsets[] = {10, 13, 15, 17};
    const float modelY = y - offsets[count - 1] * scale;
    BattleTextAnchor anchor{x, x, modelY};
    if (army != nullptr && army->country != nullptr && army->basicAbilities != nullptr) {
        const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
        if (model != nullptr) {
            const auto &rect = model->textureRect;
            const float x0 = x - rect.refx * army->direction * scale;
            const float x1 = x + (rect.w - rect.refx) * army->direction * scale;
            anchor.left = std::min(x0, x1);
            anchor.right = std::max(x0, x1);
            anchor.top = modelY - rect.refy * scale;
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
    const float x = left ? anchor.left - halfWidth : anchor.right + halfWidth;
    g_FightTextMgr.AddText(x, anchor.top - measure.GetHeight() * 0.5f, text, 0xFF0000FF);
}

static void RenderBattleAttackResults(const CFight &fight, CArea *startArea, CArea *targetArea,
"#####],
        after: r#####"    const float scale = GetMapArmyRenderScale();
    const float offsets[] = {10, 13, 15, 17};
    const float modelY = y - offsets[count - 1] * scale;
    BattleTextAnchor anchor{x, modelY};
    if (army != nullptr && army->country != nullptr && army->basicAbilities != nullptr) {
        const auto model = g_GameRes.GetArmyImageByDef(army->country->name, army->basicAbilities, area->info.sea);
        if (model != nullptr) {
            const auto &rect = model->textureRect;
            anchor.x = x + (rect.w * 0.5f - rect.refx) * army->direction * scale;
            anchor.y = modelY + (rect.h * 0.5f - rect.refy) * scale;
        }
    }
    return anchor;
}

static void AddBattleDamageText(const BattleTextAnchor &anchor, int damage, float row) {
    char text[12];
    snprintf(text, sizeof(text), "-%d", damage);
    ecText measure;
    measure.Init(&g_FightTextMgr.font);
    measure.SetText(text);
    g_FightTextMgr.AddText(anchor.x, anchor.y + (row - 0.5f) * measure.GetHeight(), text, 0xFF0000FF);
}

static void RenderBattleAttackResults(const CFight &fight, CArea *startArea, CArea *targetArea,
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"    const FogOfWarFrame fog = BuildFogOfWarFrame(&g_Scene);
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

"#####],
        after: r#####"    const FogOfWarFrame fog = BuildFogOfWarFrame(&g_Scene);
    const bool startVisible = startArea != nullptr && !IsAreaFogged(fog, startArea->id);
    const bool targetVisible = !IsAreaFogged(fog, targetArea->id);
    const bool showCurrent = !fight.startArmySecondAttack && !fight.targetArmySecondAttack;
    if ( fight.secondAttackIndex == 1 ){
        if ( startVisible && fight.startArmyReceiveDamageFirst > 0 ){
            FireBattleEffect("effect_exp.xml", startArea);
            AddBattleDamageText(startAnchor, fight.startArmyReceiveDamageFirst,
                    showCurrent && fight.startArmyReceiveDamage > 0 ? -0.5f : 0.0f);
        }
        if ( targetVisible && fight.targetArmyReceiveDamageFirst > 0 ) {
            FireBattleEffect("effect_exp.xml", targetArea);
            AddBattleDamageText(targetAnchor, fight.targetArmyReceiveDamageFirst,
                    showCurrent && fight.targetArmyReceiveDamage > 0 ? -0.5f : 0.0f);
        }
    }
    if (showCurrent) {
        if ( startVisible && fight.startArmyReceiveDamage > 0 ){
            FireBattleEffect("effect_exp.xml", startArea);
            AddBattleDamageText(startAnchor, fight.startArmyReceiveDamage,
                    fight.secondAttackIndex == 1 && fight.startArmyReceiveDamageFirst > 0 ? 0.5f : 0.0f);

        }
        if ( targetVisible && fight.targetArmyReceiveDamage > 0 ){
            FireBattleEffect("effect_exp.xml", targetArea);
            AddBattleDamageText(targetAnchor, fight.targetArmyReceiveDamage,
                    fight.secondAttackIndex == 1 && fight.targetArmyReceiveDamageFirst > 0 ? 0.5f : 0.0f);
        }
        if ( targetVisible && fight.airStrikeType == 3 ){

"#####,
    },
];
