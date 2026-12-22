use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r#####"        code/ai/CActionAI.cpp
        code/ai/AIStrategy.cpp
        code/ai/AIPlans.cpp
        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
"#####],
        after: r#####"        code/ai/CActionAI.cpp
        code/ai/AIStrategy.cpp
        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    return result;
}
int Round() { return g_GameManager.currentTurnNumMinusOne; }
int Importance(CCountry *country, CArea *area) {
    return objectiveValues[area->id];
}
"#####],
        after: r#####"    return result;
}
int Round() { return g_GameManager.currentTurnNumMinusOne; }
bool OffensiveObjective(CCountry *country, CArea *area) {
    return IsEnemy(country, area) || (area->armyCount == 0 && area->country != country &&
        !IsFriendly(country, area) && CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
}
int Importance(CCountry *country, CArea *area) {
    return objectiveValues[area->id];
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"            }
        } else {
            for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i)
                mark(g_Scene.GetAdjacentAreaID(current, i), ability->canOccupy);
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
"#####],
        after: r#####"            }
        } else {
            for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i)
                mark(g_Scene.GetAdjacentAreaID(current, i), ability->canOccupy && ability->stackSplashFalloff <= 0 &&
                    position->info.sea == g_Scene.GetAdjacentArea(current, i)->info.sea);
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        return !target || !target->info.enable || plan.expires < Round() ||
               (plan.kind == 0 ? target->country != country : !IsEnemy(country, target));
    }), plans.end());
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
"#####],
        after: r#####"    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        return !target || !target->info.enable || plan.expires < Round() ||
               (plan.kind == 0 ? target->country != country : !OffensiveObjective(country, target));
    }), plans.end());
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"        const Threat &threat = threats[id];
        const int importance = Importance(country, area);
        if (threat.possible <= 0 || importance < 80) continue;
        int required = std::min(threat.possible, std::max(threat.strongest, AddPower(threat.likely, threat.likely)));
        required = AddPower(required, required / 4);
        if (threat.capture) required = std::max(100, required);
        defenseNeeds[id] = std::max(0, required - AreaStrength(area));
        defenseRequirements[id] = required;
        defensePriorities[id] = std::min(1600, importance + std::min(600, defenseNeeds[id] * 2));
        auto found = std::find_if(plans.begin(), plans.end(), [&](const Objective &p) { return p.area == id && p.kind == 0; });
        if (found == plans.end()) plans.push_back({id, 0, Round(), Round() + 2, required});
        else { found->expires = Round() + 2; found->required = required; }
"#####],
        after: r#####"        const Threat &threat = threats[id];
        const int importance = Importance(country, area);
        if (threat.possible <= 0 || importance < 80) continue;
        int required = ExpectedEnemyPower(country, id);
        if (!threat.capture) required /= 2;
        defenseNeeds[id] = std::max(0, required - AreaStrength(area));
        defenseRequirements[id] = required;
        defensePriorities[id] = std::min(800LL, importance * static_cast<long long>(defenseNeeds[id]) /
                std::max(1, required) + std::min(150, defenseNeeds[id] / 2));
        auto found = std::find_if(plans.begin(), plans.end(), [&](const Objective &p) { return p.area == id && p.kind == 0; });
        if (found == plans.end()) plans.push_back({id, 0, Round(), Round() + 2, required});
        else { found->expires = Round() + 2; found->required = required; }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    for (const auto &plan : plans) {
        if (plan.kind != 0 || threats[plan.area].possible > 0) continue;
        CArea *area = g_Scene.GetArea(plan.area);
        const int reserve = plan.required / 3;
        defenseRequirements[plan.area] = reserve;
        defenseNeeds[plan.area] = std::max(0, reserve - AreaStrength(area));
        defensePriorities[plan.area] = std::min(500, Importance(country, area));
    }
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
        const auto live = liveArmies.find(it->first);
"#####],
        after: r#####"    for (const auto &plan : plans) {
        if (plan.kind != 0 || threats[plan.area].possible > 0) continue;
        CArea *area = g_Scene.GetArea(plan.area);
        const int reserve = area->info.areaType == CAPITAL ? std::min(60, plan.required / 5) : 0;
        defenseRequirements[plan.area] = reserve;
        defenseNeeds[plan.area] = std::max(0, reserve - AreaStrength(area));
        defensePriorities[plan.area] = 0;
    }
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
        const auto live = liveArmies.find(it->first);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"            armyAreas[army] == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, armyAreas[army]) ||
            (target->country == army->country && !target->CanContainArmy(army)) ||
            (target->country != army->country && !IsEnemy(army->country, target))) {
            it = armyPlans.erase(it); continue;
        }
        if (army->country == country && target->country == country) {
"#####],
        after: r#####"            armyAreas[army] == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, armyAreas[army]) ||
            (target->country == army->country && !target->CanContainArmy(army)) ||
            (target->country != army->country && !OffensiveObjective(army->country, target))) {
            it = armyPlans.erase(it); continue;
        }
        if (army->country == country && target->country == country) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"int ForecastPower(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
int DefenseNeed(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseNeeds.size()) ? defenseNeeds[area] : 0;
}
"#####],
        after: r#####"int ForecastPower(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int uncertainty = area->info.areaType == CAPITAL ? threat.strongest / 3 : threat.strongest / 10;
    return std::min(threat.possible, AddPower(threat.likely, uncertainty));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    if (country != planningCountry || !area || area->country != country || !threats[area->id].capture) return 0;
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 80 + objectiveValues[area->id];
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = g_Scene.GetAdjacentArea(area->id, i);
        if (rear && rear->country == country && rear->armyCount == 0)
            value = std::max(value, 80 + objectiveValues[rear->id] * 2 / 3);
    }
    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
}
int DefenseNeed(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseNeeds.size()) ? defenseNeeds[area] : 0;
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
    return country == planningCountry && std::any_of(defenseNeeds.begin(), defenseNeeds.end(), [](int v) { return v > 0; });
}
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army) {
    const char *identity = GetArmyInstanceId(army);
"#####],
        after: r#####"    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
    if (country != planningCountry) return false;
    for (int id : country->areaIdList)
        if (objectiveValues[id] >= 500 && threats[id].capture && defenseNeeds[id] > 0 &&
            defenseNeeds[id] * 2 >= defenseRequirements[id]) return true;
    return false;
}
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army) {
    const char *identity = GetArmyInstanceId(army);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    const int available = DefenseNeed(country, area->id) - pledgedPower[area->id] + (continuing ? ArmyPower(army) : 0);
    if (area->country == country && area->CanContainArmy(army) && available > 0)
        return 600 + DefensePriority(country, area->id) + std::min(600, std::min(ArmyPower(army), available) * 2) + (continuing ? 300 : 0);
    if (continuing && IsEnemy(country, area)) return 400;
    auto found = campaignPlans.find(country->id);
    if (found != campaignPlans.end()) for (const auto &plan : found->second)
        if (plan.kind == 1 && plan.area == area->id && IsEnemy(country, area)) return 220;
    return 0;
}
void NoteRouteCandidate(CArmy *army, int step, int target) { routeCandidates[army] = {step, target}; }
"#####],
        after: r#####"    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    const int available = DefenseNeed(country, area->id) - pledgedPower[area->id] + (continuing ? ArmyPower(army) : 0);
    if (area->country == country && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
                std::max(1, available) + (continuing ? 80 : 0);
    if (continuing && OffensiveObjective(country, area)) return 140;
    auto found = campaignPlans.find(country->id);
    if (found != campaignPlans.end()) for (const auto &plan : found->second)
        if (plan.kind == 1 && plan.area == area->id && OffensiveObjective(country, area)) return 80;
    return 0;
}
void NoteRouteCandidate(CArmy *army, int step, int target) { routeCandidates[army] = {step, target}; }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != step || !planningCountry) return;
    CArea *target = g_Scene.GetArea(route->second.second);
    if (!target || (target->country != planningCountry && !IsEnemy(planningCountry, target))) return;
    std::string identity;
    if (const char *existing = GetArmyInstanceId(army)) identity = existing;
    else {
"#####],
        after: r#####"    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != step || !planningCountry) return;
    CArea *target = g_Scene.GetArea(route->second.second);
    if (!target || (target->country != planningCountry && !OffensiveObjective(planningCountry, target))) return;
    AssignArmyObjective(army, target->id, 4);
}
void AssignArmyObjective(CArmy *army, int targetId, int horizon) {
    CArea *target = g_Scene.GetArea(targetId);
    if (!planningCountry || !target || !army || army->country != planningCountry) return;
    std::string identity;
    if (const char *existing = GetArmyInstanceId(army)) identity = existing;
    else {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    if (liveArmies[identity] != army) return;
    auto &order = armyPlans[identity];
    if (order.target != target->id) order.created = Round();
    order.country = planningCountry->id; order.target = target->id; order.expires = Round() + 4;
    if (target->country == planningCountry) return;
    auto &plans = campaignPlans[planningCountry->id];
    for (const auto &plan : plans) if (plan.kind == 1 && plan.area == target->id) return;
    plans.push_back({target->id, 1, Round(), Round() + 4});
}
int StrategicMoveValue(CArmy *army, int target) {
    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != target) return 0;
    return DefensePriority(planningCountry, route->second.second) > 0 ? 600 : 0;
}
}
"#####],
        after: r#####"    if (liveArmies[identity] != army) return;
    auto &order = armyPlans[identity];
    if (order.target != target->id) order.created = Round();
    order.country = planningCountry->id; order.target = target->id; order.expires = Round() + horizon;
    if (target->country == planningCountry) return;
    auto &plans = campaignPlans[planningCountry->id];
    for (const auto &plan : plans) if (plan.kind == 1 && plan.area == target->id) return;
    plans.push_back({target->id, 1, Round(), Round() + horizon});
}
int StrategicMoveValue(CArmy *army, int target) {
    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != target) return 0;
    return std::min(180, DefensePriority(planningCountry, route->second.second) / 3);
}
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.h",
        before: &[r#####"void ResetCampaignPlans();
void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
int DefenseNeed(CCountry *country, int area);
int RequiredDefense(CCountry *country, int area);
bool HasDefenseEmergency(CCountry *country);
"#####],
        after: r#####"void ResetCampaignPlans();
void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
int ExpectedEnemyPower(CCountry *country, int area);
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower);
int NextTurnMovement(CArmy *army, CArea *area);
void AssignArmyObjective(CArmy *army, int target, int horizon);
int DefenseNeed(CCountry *country, int area);
int RequiredDefense(CCountry *country, int area);
bool HasDefenseEmergency(CCountry *country);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../UnitMaintenance.h"
"#####],
        after: r#####"#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../UnitMaintenance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || !area->info.enable) continue;
        result.strategic = result.strategic || AIStrategy::IsEnemy(country, area);
        if (!result.attackable && area->armyCount > 0)
            result.attackable = CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(area),
                                                        IsDiplomacyAiControlled(country));
"#####],
        after: r#####"    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || !area->info.enable) continue;
        result.strategic = result.strategic || AIStrategy::IsEnemy(country, area) ||
            (area->armyCount == 0 && area->country != country && !AIStrategy::IsFriendly(country, area) &&
             CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
        if (!result.attackable && area->armyCount > 0)
            result.attackable = CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(area),
                                                        IsDiplomacyAiControlled(country));
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"            std::max(1, army->GetMaxStrength())));
}

int MeanDamage(CArmy *army, int extra, int defence, int targetDice, float multiplier) {
    const double minimum = std::max(0, army->basicAbilities->minAttack);
    const double maximum = std::max(minimum, static_cast<double>(army->basicAbilities->maxAttack));
    const double raw = ((minimum + maximum) * 0.5 + extra) * army->GetNumDices() -
                       static_cast<double>(defence) * targetDice;
    return static_cast<int>(std::max(1.0, std::min(1000000.0, raw * multiplier)));
}

BattleEstimate EstimateBattle(CArea *source, CArmy *army, CArea *target, CArea *position = nullptr) {
    BattleEstimate result;
    if (position == nullptr) position = source;
    CArmy *defender = target->GetArmy(0);
    if (defender == nullptr || defender->basicAbilities == nullptr) return result;
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
"#####],
        after: r#####"            std::max(1, army->GetMaxStrength())));
}

int MeanDamage(CArmy *army, int extra, int defence, int targetDice, float multiplier, int hp = -1) {
    const double minimum = std::max(0, army->basicAbilities->minAttack);
    const double maximum = std::max(minimum, static_cast<double>(army->basicAbilities->maxAttack));
    const double raw = ((minimum + maximum) * 0.5 + extra) * army->GetNumDices(hp < 0 ? army->hp : hp) -
                       static_cast<double>(defence) * targetDice;
    return static_cast<int>(std::max(1.0, std::min(1000000.0, raw * multiplier)));
}

BattleEstimate EstimateBattle(CArea *source, CArmy *army, CArea *target, CArea *position = nullptr,
                              CArmy *defender = nullptr, int attackerHp = -1, int defenderHp = -1) {
    BattleEstimate result;
    if (position == nullptr) position = source;
    if (!defender) defender = target->GetArmy(0);
    if (defender == nullptr || defender->basicAbilities == nullptr) return result;
    if (attackerHp < 0) attackerHp = army->hp;
    if (defenderHp < 0) defenderHp = defender->hp;
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        int attack, defence, counterAttack, counterDefence;
        float rate, counterRate;
        std::tie(attack, defence, rate) = fight.GetAttackDmgParameters(army, defender, source, target);
        std::tie(counterAttack, counterDefence, counterRate) = fight.GetCounterDmgParameters(army, defender, source, target);
        attack += GetAreaAttackBonus(position) - GetAreaAttackBonus(source);
        defence += GetAreaDefenseBonus(position) - GetAreaDefenseBonus(source);
        result.damage = MeanDamage(army, attack, counterDefence, defender->GetNumDices(), rate);
        fight.CheckCounter(army, defender, target);
        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            result.counter = MeanDamage(defender, counterAttack, defence, army->GetNumDices(), counterRate);
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defender->hp &&
                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender))
                result.counter = std::min(1000000, result.counter * 2);
        }
"#####],
        after: r#####"        int attack, defence, counterAttack, counterDefence;
        float rate, counterRate;
        std::tie(attack, defence, rate) = fight.GetAttackDmgParameters(army, defender, source, target);
        std::tie(counterAttack, counterDefence, counterRate) = fight.GetCounterDmgParameters(army, defender, position, target);
        attack += GetAreaAttackBonus(position) - GetAreaAttackBonus(source);
        defence += GetAreaDefenseBonus(position) - GetAreaDefenseBonus(source);
        result.damage = MeanDamage(army, attack, counterDefence, defender->GetNumDices(defenderHp), rate, attackerHp);
        fight.CheckCounter(army, defender, target);
        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            result.counter = MeanDamage(defender, counterAttack, defence, army->GetNumDices(attackerHp), counterRate, defenderHp);
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defenderHp &&
                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender))
                result.counter = std::min(1000000, result.counter * 2);
        }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

int IncomingPower(CCountry *country, CArea *target) {
    return ForecastPower(country, target->id);
}

int RestValue(CArea *area, CArmy *army, int remainingMovement) {
"#####],
        after: r#####"}

int IncomingPower(CCountry *country, CArea *target) {
    return ExpectedEnemyPower(country, target->id);
}

int RestValue(CArea *area, CArmy *army, int remainingMovement) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    return static_cast<int>(std::min(1000000LL, army->hp + attack + std::max(0, army->level) * 15LL));
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
    int value = std::min(1200, std::max(0, CActionAssist::Instance()->calcAreaValue(area)) * 2);
"#####],
        after: r#####"    return static_cast<int>(std::min(1000000LL, army->hp + attack + std::max(0, army->level) * 15LL));
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp) {
    const auto estimate = EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp);
    CombatForecast result;
    result.damage = estimate.damage; result.counter = estimate.counter;
    return result;
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
    if (position == target || !target->info.enable) return false;
    const auto ability = army->basicAbilities;
    if (ability->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(country);
        if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
        const float distance = g_Scene.GetTwoAreasDistance(position->id, target->id);
        return distance > 0 && distance < radius;
    }
    if (ability->targetingMode == ARMY_TARGET_RANGE) {
        const auto range = CActionAssist::Instance()->getSpecialRangeNeighbourIds(position->id,
                std::max(1, ability->minRange), ability->maxRange);
        return std::find(range.begin(), range.end(), target->id) != range.end();
    }
    return g_Scene.CheckAdjacent(position->id, target->id);
}

std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
    const auto ability = army->basicAbilities;
    if (ability->UsesCombatRadius()) targets = g_tacticalEnemies;
    else if (ability->targetingMode == ARMY_TARGET_RANGE)
        targets = CActionAssist::Instance()->getSpecialRangeNeighbourIds(position->id,
                std::max(1, ability->minRange), ability->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        targets.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    float radius = army->GetCombatRadius(country);
    if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        CArea *target = g_Scene.GetArea(id);
        if (!target || !target->info.enable || target->armyCount <= 0 ||
            !CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(target), IsDiplomacyAiControlled(country))) return true;
        if (!ability->UsesCombatRadius()) return false;
        const float distance = g_Scene.GetTwoAreasDistance(position->id, id);
        return distance <= 0 || distance >= radius;
    }), targets.end());
    return targets;
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
    int value = std::min(1200, std::max(0, CActionAssist::Instance()->calcAreaValue(area)) * 2);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

int DepartureRisk(CArea *source, CArmy *army) {
    const int required = RequiredDefense(source->country, source->id);
    const int threat = required > 0 ? required : IncomingPower(source->country, source);
    if (threat <= 0) return 0;
    const int remaining = AreaPower(source, army);
    const int before = remaining + ArmyPower(army);
    const int addedGap = std::max(0, threat - remaining) - std::max(0, threat - before);
    int importance = std::min(500, AreaObjectiveValue(source->country, source));
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(source->id); ++i) {
        CArea *rear = g_Scene.GetAdjacentArea(source->id, i);
        if (rear != nullptr && rear->country == source->country && rear->armyCount == 0)
            importance = std::max(importance, std::min(600, AreaObjectiveValue(source->country, rear)));
    }
    return std::min(2400, addedGap * 3 + (remaining == 0 ? 400 + importance * 2 : 0));
}

int HoldValue(CArea *area, CArmy *army) {
"#####],
        after: r#####"}

int DepartureRisk(CArea *source, CArmy *army) {
    const int remaining = AreaPower(source, army);
    return std::max(0, DefenseLossValue(source->country, source, remaining) -
            DefenseLossValue(source->country, source, remaining + ArmyPower(army)));
}

int HoldValue(CArea *area, CArmy *army) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    const int threat = IncomingPower(country, target);
    int score = -30 - movementCost * 20 - DepartureRisk(source, army);
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += AreaObjectiveValue(country, target) + (IsEnemy(country, target) ? 35 : 10);
    const int need = DefenseNeed(country, target->id);
    if (target->country == country && need > 0)
        score += std::min(1200, std::min(ownPower, need) * 3) + DefensePriority(country, target->id);
    score -= std::min(1000, std::max(0, threat - defenders - ownPower));
    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
"#####],
        after: r#####"    const int threat = IncomingPower(country, target);
    int score = -30 - movementCost * 20 - DepartureRisk(source, army);
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += 120 + AreaObjectiveValue(country, target) +
                std::min(500LL, (std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL) * 3);
    const int need = DefenseNeed(country, target->id);
    if (target->country == country && need > 0)
        score += std::max(0, DefenseLossValue(country, target, defenders) - DefenseLossValue(country, target, defenders + ownPower));
    score -= static_cast<int>(std::min(700LL, UnitStrategicValue(army) * 2LL *
            std::max(0, threat - defenders - ownPower) / std::max(1, threat)));
    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        if (area != nullptr && area->info.enable && area->armyCount > 0 && IsEnemy(country, area))
            g_tacticalEnemies.push_back(id);
    }
    std::vector<PlannedAttack> attacks;
    std::map<int, long long> focusedDamage;
    std::map<int, int> safePreparation;
"#####],
        after: r#####"        if (area != nullptr && area->info.enable && area->armyCount > 0 && IsEnemy(country, area))
            g_tacticalEnemies.push_back(id);
    }
    BeginOperations(country);
    std::vector<PlannedAttack> attacks;
    std::map<int, long long> focusedDamage;
    std::map<int, int> safePreparation;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        else if (forecast.damage < defender->hp && safePreparation[attack.target->id] > 1)
            score -= std::min(180, forecast.loss * 2);
        score -= HoldValue(attack.source, attack.army);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
    }
}
"#####],
        after: r#####"        else if (forecast.damage < defender->hp && safePreparation[attack.target->id] > 1)
            score -= std::min(180, forecast.loss * 2);
        score -= HoldValue(attack.source, attack.army);
        score += OperationAttackValue(attack.army, attack.target->id);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
    }
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r#####"int DepartureRisk(CArea *source, CArmy *army);
int ArmyPower(CArmy *army);
int FiringPositionValue(CArea *source, CArea *position, int armyIndex);
}

#endif
"#####],
        after: r#####"int DepartureRisk(CArea *source, CArmy *army);
int ArmyPower(CArmy *army);
int FiringPositionValue(CArea *source, CArea *position, int armyIndex);
struct CombatForecast { int damage = 0, counter = 0; };
CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp);
std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position);
bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target);
}

#endif
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
"#####],
        after: r#####"#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);

        if (HasMobilizableRemoteProtector(curCountry) || AIStrategy::HasDefenseEmergency(curCountry)) {
            this->moveAndAttack();
            if (this->action) return &(CActionAssist::Instance()->actionNode);
        }

        bool cardAction = false;
        if (NeedsRemoteProtector(curCountry) || AIStrategy::HasDefenseEmergency(curCountry)) {

            cardAction = CActionAssist::Instance()->purChaseDraftCard(false);
            if (!cardAction) {

                this->moveAndAttack();
                if (this->action) return &(CActionAssist::Instance()->actionNode);
            }
        }
        if (g_NationInfo.canUseCard[SUPPLY_LINE_CARD]) {
            if (!cardAction) cardAction = CActionAssist::Instance()->purChaseSpecialCard();
        }
"#####],
        after: r#####"        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);

        this->moveAndAttack();
        const ActionNode deferred = CActionAssist::Instance()->actionNode;
        const bool resting = this->action && deferred.actionType == ActionNode::MOVE_NODE &&
                             deferred.startAreaId == deferred.targetAreaId;
        if (this->action && !resting) return &(CActionAssist::Instance()->actionNode);
        this->action = false;
        this->setActionNodeClear();

        bool cardAction = CActionAssist::Instance()->purChaseDraftCard(false);
        if (!cardAction) cardAction = CActionAssist::Instance()->purChaseDraftCard(true);
        if (g_NationInfo.canUseCard[SUPPLY_LINE_CARD]) {
            if (!cardAction) cardAction = CActionAssist::Instance()->purChaseSpecialCard();
        }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        }
        if (cardAction) this->action = true;

        this->moveAndAttack();
        if ( this->action )
            return &(CActionAssist::Instance()->actionNode);
        return nullptr;
"#####],
        after: r#####"        }
        if (cardAction) this->action = true;

        if (!this->action && resting) {
            CActionAssist::Instance()->actionNode = deferred;
            this->action = true;
        }
        if ( this->action )
            return &(CActionAssist::Instance()->actionNode);
        return nullptr;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        assist->actionNode = bestAction;
        if (bestAction.actionType == ActionNode::MOVE_NODE)
            AIStrategy::CommitStrategicMove(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex), bestAction.targetAreaId);
        this->action = true;
        return;
    }
"#####],
        after: r#####"        assist->actionNode = bestAction;
        if (bestAction.actionType == ActionNode::MOVE_NODE)
            AIStrategy::CommitStrategicMove(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex), bestAction.targetAreaId);
        AIStrategy::CommitOperationAction(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex),
                bestAction.targetAreaId, bestAction.actionType == ActionNode::ATTACK_NODE);
        this->action = true;
        return;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"#include "../CardAvailability.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include <algorithm>

"#####],
        after: r#####"#include "../CardAvailability.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include <algorithm>

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"    if (curCountry == nullptr) return false;
    int globalBenefit = -1;
    int selectedAreaId = -1;
    bool hasRemoteProtectionEmergency = false;
    if (!navy) {
        for (int areaId: curCountry->areaIdList) {
            if (NeedsProtectorAtArea(curCountry, g_Scene.GetArea(areaId))) {
                hasRemoteProtectionEmergency = true;
                break;
            }
        }
    }
    for (int areaId: curCountry->areaIdList){
        CArea* curArea = g_Scene.GetArea(areaId);
        if (curArea == nullptr) continue;
"#####],
        after: r#####"    if (curCountry == nullptr) return false;
    int globalBenefit = -1;
    int selectedAreaId = -1;
    for (int areaId: curCountry->areaIdList){
        CArea* curArea = g_Scene.GetArea(areaId);
        if (curArea == nullptr) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"            }
        }

        int areaValue = this->calcAreaValue(curArea);

        int enemyThreatenVal = this->getNeighbor(areaId, 2010, 1, 1);
        int importance = areaValue + 2 * enemyThreatenVal;
        const bool strategicEmergency = AIStrategy::DefenseNeed(curCountry, areaId) > 0;
        importance += AIStrategy::DefensePriority(curCountry, areaId);
        int curAreaArmyHp = CActionAssist::calcAreaArmyHp(curArea, false);
        if (curAreaArmyHp < 0) curAreaArmyHp = 0;
        bool remoteProtectionEmergency = !navy && NeedsProtectorAtArea(curCountry, curArea);
        if (hasRemoteProtectionEmergency && !remoteProtectionEmergency && !strategicEmergency) continue;
        switch (curArea->info.areaType) {
            case CAPITAL:
                importance += 160;
                break;
            case LARGE_CITY:
                importance += 100;
                break;
            case NORMAL_CITY:
                importance += 60;
                break;
            case PORT:
                importance += navy ? 120 : 40;
                break;
            default:
                break;
        }
        importance += curArea->GetCityLevel() * 20 + curArea->GetIndustryLevel() * 30;
        if (enemyThreatenVal > 0) importance += 80;
        if (remoteProtectionEmergency) {

            importance = std::max(importance, curAreaArmyHp + 600);
        }

        if (!remoteProtectionEmergency && curAreaArmyHp >= importance){

            continue;
        }

        int random = GetAIRand() % 100;
        if (!remoteProtectionEmergency && !strategicEmergency) {
            if ((float) curAreaArmyHp >= 0.75 * (float) importance){

                if (random <= 80) continue;
            } else if ((float) curAreaArmyHp >= 0.50 * (float) importance){
                if (random <= 50) continue;
            } else if ((float) curAreaArmyHp >= 0.25 * (float) importance){
                if (random <= 20) continue;
            }
        }

        bool basicConstructionCheck = false;
        std::vector<CARD_ID> cardList = AllCardTab[navy ? 1 : 0];
"#####],
        after: r#####"            }
        }

        const int defenseNeed = AIStrategy::DefenseNeed(curCountry, areaId);
        const int offensiveNeed = AIStrategy::OffensiveRecruitmentNeed(curCountry, areaId);
        int importance = defenseNeed + offensiveNeed;
        bool remoteProtectionEmergency = !navy && NeedsProtectorAtArea(curCountry, curArea);
        if (remoteProtectionEmergency) {
            importance = std::max(importance, 180);
        }
        if (importance <= 0) continue;

        bool basicConstructionCheck = false;
        std::vector<CARD_ID> cardList = AllCardTab[navy ? 1 : 0];
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"            }
        }
        if (basicConstructionCheck){
            int curDiff = importance - curAreaArmyHp;
            if (remoteProtectionEmergency) curDiff += 100000;
            if (strategicEmergency) curDiff += 100000 + AIStrategy::DefensePriority(curCountry, areaId);
            if (globalBenefit < curDiff){

                globalBenefit = curDiff;
"#####],
        after: r#####"            }
        }
        if (basicConstructionCheck){
            int curDiff = importance + AIStrategy::DefensePriority(curCountry, areaId);
            if (remoteProtectionEmergency) curDiff += 180;
            if (globalBenefit < curDiff){

                globalBenefit = curDiff;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"    }
    for (CARD_ID cardId: rankedCards) {
        CardDef* selectedCard = CObjectDef::Instance()->GetCardDef(cardId, curCountry);
        if (this->isBuyCard(selectedCard)) return cardId;
    }
    return INVALID_CARD;
"#####],
        after: r#####"    }
    for (CARD_ID cardId: rankedCards) {
        CardDef* selectedCard = CObjectDef::Instance()->GetCardDef(cardId, curCountry);
        if (AIStrategy::OffensiveRecruitmentNeed(curCountry, targetAreaId) > 0 &&
            AIStrategy::CanAffordCardWithReserve(curCountry, selectedCard, false)) return cardId;
        if (this->isBuyCard(selectedCard)) return cardId;
    }
    return INVALID_CARD;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../MapPerformance.h"
#include <queue>
#include <functional>
#include <algorithm>
"#####],
        after: r#####"#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../MapPerformance.h"
#include "../DiplomacySystem.h"
#include <queue>
#include <functional>
#include <algorithm>
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"                bestValue = value; bestCost = cost; bestStep = firstStep[current]; bestTarget = current;
            }
        }
        if (current != AreaID && AIStrategy::IsEnemy(start->country, area)) {
            if (firstStep[current] == current && area->armyCount > 0) continue;
            const int objective = AIStrategy::AreaObjectiveValue(start->country, area);
            int value = objective + (area->armyCount > 0 ? 260 : 20) +
                AIStrategy::StrategicRouteValue(start->country, area, army);
            if (army->IsNavy() && !area->info.sea && area->armyCount == 0 && area->info.areaType != PORT) value = 0;
            value = value * 12 / (cost + 6);
            if (value > bestValue || (value == bestValue && cost < bestCost)) {
"#####],
        after: r#####"                bestValue = value; bestCost = cost; bestStep = firstStep[current]; bestTarget = current;
            }
        }
        const bool expansion = area->armyCount == 0 && area->country != start->country &&
            !AIStrategy::IsFriendly(start->country, area) && army->basicAbilities->canOccupy &&
            CanCountryOccupyTerritory(start->country, area->country, IsDiplomacyAiControlled(start->country));
        if (current != AreaID && (AIStrategy::IsEnemy(start->country, area) || expansion)) {
            if (firstStep[current] == current && area->armyCount > 0) continue;
            const int objective = AIStrategy::AreaObjectiveValue(start->country, area);
            int value = objective + (area->armyCount > 0 ? 260 : 20) +
                AIStrategy::StrategicRouteValue(start->country, area, army);
            if (area->armyCount == 0) value += 120 + static_cast<int>(std::min(500LL,
                    (std::max(0, area->GetRealTax()) * 2LL + std::max(0, area->GetIndustry()) * 3LL) * 3));
            else {
                int enemyPower = 0;
                for (int i = 0; i < area->armyCount; ++i) enemyPower += AIStrategy::ArmyPower(area->GetArmy(i));
                const int ownPower = AIStrategy::ArmyPower(army);
                value = static_cast<int>(value * static_cast<long long>(ownPower) / std::max(1, ownPower + enemyPower));
            }
            if (army->IsNavy() && !area->info.sea && area->armyCount == 0 && area->info.areaType != PORT) value = 0;
            value = value * 12 / (cost + 6);
            if (value > bestValue || (value == bestValue && cost < bestCost)) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"        return;
    }
    if (mode == 0x2000) {
        const auto reachable = GetAreaReachableMoves(areaId, armyIndex);
        for (const auto &move : reachable) {
            const int id = move.first, cost = move.second;
"#####],
        after: r#####"        return;
    }
    if (mode == 0x2000) {
        int operationStep = -1, operationValue = 0;
        if (AIStrategy::OperationMove(army, operationStep, operationValue) &&
            g_Scene.CheckMoveable(areaId, operationStep, armyIndex)) {
            const int cost = GetArmyTransitionMovementCost(army, areaId, operationStep);
            add(operationStep, AIStrategy::MoveValue(source, g_Scene.GetArea(operationStep), army, cost) + operationValue, false);
        }
        const auto reachable = GetAreaReachableMoves(areaId, armyIndex);
        for (const auto &move : reachable) {
            const int id = move.first, cost = move.second;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"        return;
    }
    if (mode == 0x4000) {
        for (const auto &node : this->actionToNextAreaTargetIdList)
            if (node.actionToNextAreaArmyIndex == armyIndex && node.targetValue >= 200 &&
                !AIStrategy::HasDefenseEmergency(country)) return;
        if (AIStrategy::HoldValue(source, army) >= 250 || AIStrategy::DepartureRisk(source, army) >= 600) return;
        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
        CArea *target = g_Scene.GetArea(next);
"#####],
        after: r#####"        return;
    }
    if (mode == 0x4000) {
        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
        CArea *target = g_Scene.GetArea(next);
"#####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r#####"            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "regions覆盖全图，battlefield只是重点战场摘要，legal样例不是全部合法行动。ownUnitCount和activeUnitCount是本国部队总数及仍激活数量，queryResult默认给出本国地块第一页。必须关注所有部队，不能用摘要省略代替全军决策。" +
            "每次部署先预判可见敌军下个回合恢复行动力后的可达位置和移动后攻击范围：按有向links逐边累加entry费用，应用crossCountry、海陆运输、射程与外交限制，不能只看相邻地块。区分可能到达与最可能进攻，优先分析首都、城市、工业、资源产地和通往这些地点的防线缺口；同一敌军不能同时计作向多个方向投入的完整兵力。hidden区域保持未知，不虚构敌人或断言安全。" +
            "先给受威胁的重要据点分配足够守军和机动增援，再安排进攻；检查每次调走部队或攻击后占领是否暴露原驻地和后方。援军按到达所需回合分批安排，计入在途部队，避免所有部队追同一个目标。危急点优先使用能够及时抵达的现有兵力，征兵同时核对出兵地点、费用、容量与形成战力的时间；守军不足时明确取舍与撤退接应。" +
            "在memory中保存滚动2至4回合的具体计划：目标地点及用途、优先级、需要与已投入的兵力、增援来源及预计到达回合、进攻集结和后备队、触发改计划的条件。每轮对照真实战报记录已完成和仍未完成的阶段，未完成目标持续执行；失守、敌军转向、外交变化、路线失效或兵力损失时及时重算，不能机械重放旧动作。用国家和目标地点保存计划，部队uid只使用本轮战报中的身份。memory会随存档恢复，旧存档没有计划时从当前局面建立。" +
            "可用最多16个{\"type\":\"objective\",\"target\":地块号}记录战略目标，包含需要守住的己方重要据点；objective不触发任何行动，本地也不会据此自动调兵。你须为实际执行选择具体部队及指令。" +
            "分页查询同样放入actions：{\"type\":\"owned\",\"after\":上页nextAfter}枚举全部本国地块；{\"type\":\"inspect\",\"target\":地块号}查看可见地块；{\"type\":\"units|links\",\"target\":地块号,\"after\":上页nextAfter}读取全部叠兵或连接；{\"type\":\"legal\",\"from\":部队地块,\"unit\":部队uid,\"after\":上页nextAfter}枚举该部队全部合法移动和攻击目标。首次after=-1，nextAfter=-1表示分页结束，不要在末页之后重新从头循环。查询不推进回合，结果在下次queryResult中；查询必须是本批最后一条指令。" +
"#####],
        after: r#####"            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "regions覆盖全图，battlefield只是重点战场摘要，legal样例不是全部合法行动。ownUnitCount和activeUnitCount是本国部队总数及仍激活数量，queryResult默认给出本国地块第一页。必须关注所有部队，不能用摘要省略代替全军决策。" +
            "每次部署先预判可见敌军下个回合恢复行动力后的可达位置和移动后攻击范围：按有向links逐边累加entry费用，应用crossCountry、海陆运输、射程与外交限制，不能只看相邻地块。区分可能到达与最可能进攻，优先分析首都、城市、工业、资源产地和通往这些地点的防线缺口；同一敌军不能同时计作向多个方向投入的完整兵力。hidden区域保持未知，不虚构敌人或断言安全。" +
            "同时比较必要防守、主动扩张和集中突破的净收益，不等所有方向驻满兵才进攻。按敌军可能实际投入的兵力和重要据点失守代价保留必要守军，其余部队主动争夺空地、收入、工业、资源与生产设施。检查调走部队或攻击后占领是否暴露原驻地和后方，并把牵制、消灭敌军后降低的威胁计入判断。" +
            "逐个检查薄弱敌军和有价值地块能否本回合集火夺取，或本回合集结削弱、下回合突破。考虑全部叠兵、先用支援火力再占领、真实行动费用、反击、敌军中间回合的恢复反扑与可能增援，不能只比较单支部队，也不能预设敌军不行动。为可获利目标落实具体部队和先后行动；强攻得不偿失时换薄弱方向。" +
            "增援按到达回合分批安排并计入在途部队，避免多个目标重复占用同一兵力。征兵服务于明确的防守或突击缺口，优先能及时形成战力的地点和兵种，核对费用、容量与生产时间；不因地块富裕无限屯兵。有可执行的获利扩张、突破或必要机动时，不让无关采购、全军hold或end抢先结束行动。" +
            "在memory中保存滚动2至4回合的具体计划：目标地点及用途、优先级、需要与已投入的兵力、增援来源及预计到达回合、进攻集结和后备队、触发改计划的条件。每轮对照真实战报记录已完成和仍未完成的阶段，未完成目标持续执行；失守、敌军转向、外交变化、路线失效或兵力损失时及时重算，不能机械重放旧动作。用国家和目标地点保存计划，部队uid只使用本轮战报中的身份。memory会随存档恢复，旧存档没有计划时从当前局面建立。" +
            "可用最多16个{\"type\":\"objective\",\"target\":地块号}记录战略目标，包含需要守住的己方重要据点；objective不触发任何行动，本地也不会据此自动调兵。你须为实际执行选择具体部队及指令。" +
            "分页查询同样放入actions：{\"type\":\"owned\",\"after\":上页nextAfter}枚举全部本国地块；{\"type\":\"inspect\",\"target\":地块号}查看可见地块；{\"type\":\"units|links\",\"target\":地块号,\"after\":上页nextAfter}读取全部叠兵或连接；{\"type\":\"legal\",\"from\":部队地块,\"unit\":部队uid,\"after\":上页nextAfter}枚举该部队全部合法移动和攻击目标。首次after=-1，nextAfter=-1表示分页结束，不要在末页之后重新从头循环。查询不推进回合，结果在下次queryResult中；查询必须是本批最后一条指令。" +
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.h",
        before: &[],
        after: r#####"#pragma once
struct CArmy;
struct CCountry;
namespace AIStrategy {
void BeginOperations(CCountry *country);
int OperationAttackValue(CArmy *army, int target);
bool OperationMove(CArmy *army, int &target, int &value);
void CommitOperationAction(CArmy *army, int target, bool attack);
int OffensiveRecruitmentNeed(CCountry *country, int area);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "AIOperations.h"
#include "AIPlans.h"
#include "AIStrategy.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../ConquestScenarioEvents.h"
#include "../MapPerformance.h"
#include "../DiplomacySystem.h"
#include "../NativeAdjacency.h"
#include <algorithm>
#include <functional>
#include <map>
#include <queue>
#include <set>
#include <tuple>
#include <vector>

namespace AIStrategy {
namespace {
struct Participant {
    CArea *source = nullptr;
    CArmy *army = nullptr;
    int index = 0, position = -1, staging = -1, step = -1, round = 0, remaining = 0;
};
struct Operation {
    int target = -1, turns = 0, value = 0;
    std::vector<Participant> units;
};
struct Order {
    int target = -1, step = -1, bonus = 0, turns = 0;
};
CCountry *planningCountry = nullptr;
std::map<CArmy *, Order> orders;
std::map<int, int> recruitment;

int Strength(CArea *area) {
    int result = 0;
    for (int i = 0; i < area->armyCount; ++i) result += ArmyPower(area->GetArmy(i));
    return result;
}
bool CanCapture(const Participant &unit, CArea *target) {
    ArmyDef *ability = unit.army->basicAbilities;
    CArea *position = g_Scene.GetArea(unit.position);
    return ability->canOccupy && !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
           position->info.sea == target->info.sea;
}
int LossValue(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
            static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}

int Recovery(CArmy *army) {
    int value = std::max(0, GetArmyAbility(army->level)->turnRecovery);
    if (army->HasCard(COMMANDER) && army->country)
        value = std::max(value, GetCommanderAbility(army->country->GetCommanderLevel())->armyAbility.turnRecovery);
    return value;
}

int AfterAttack(CArmy *army, CArea *target, int budget, bool killed, bool defendersRemain) {
    const auto ability = army->basicAbilities;
    if (target->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement) return 0;
    if (killed && defendersRemain && ability->retainMovementOnKill) return budget;
    return std::max(0, budget - std::max(1, ability->attackCost));
}

void FindApproaches(CArea *source, int index, std::map<int, std::vector<Participant>> &targets) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport() ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, steps, staging;
    static thread_local std::vector<unsigned int> seen;
    static thread_local unsigned int generation = 0;
    remaining.resize(count * 2); steps.resize(count * 2); staging.resize(count * 2); seen.resize(count * 2, 0);
    if (++generation == 0) { std::fill(seen.begin(), seen.end(), 0); generation = 1; }
    using Node = std::tuple<int, int, int>;
    std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
    const int initial = army->active ? std::max(0, army->movement) : 0;
    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    pending.emplace(0, -initial, source->id);
    std::map<int, Participant> best;
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
        remaining[key] = left; steps[key] = step; staging[key] = stage; seen[key] = generation;
        pending.emplace(round, -left, next);
    };
    while (!pending.empty()) {
        int round, negative, id; std::tie(round, negative, id) = pending.top(); pending.pop();
        const int key = round * count + id, left = -negative;
        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        if (left > 0) for (int target : PlanningAttackTargets(source->country, army, position)) {
            auto found = best.find(target);
            const int safety = ExpectedEnemyPower(source->country, id);
            if (found != best.end() && (found->second.round < round ||
                (found->second.round == round && found->second.remaining * 80 -
                 ExpectedEnemyPower(source->country, found->second.position) >= left * 80 - safety))) continue;
            Participant unit;
            unit.source = source; unit.army = army; unit.index = index; unit.position = id;
            unit.staging = round == 0 ? id : staging[key];
            unit.step = steps[key]; unit.round = round; unit.remaining = left;
            best[target] = unit;
        }
        if (round == 0) offer(1, id, NextTurnMovement(army, position), steps[key], id);
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(id); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(id, i);
            if (!CanPlanMoveTo(id, next, index, source->id)) continue;
            CArea *destination = g_Scene.GetArea(next);
            int budget = left;
            if (!position->info.sea && destination->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport())
                budget = std::min(budget, NextTurnMovement(army, destination));
            offer(round, next, budget - GetArmyTransitionMovementCost(army, id, next),
                  steps[key] < 0 ? next : steps[key], staging[key]);
        }
    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
    Operation result; result.target = target->id;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) != 0;
    }), candidates.end());
    if (candidates.empty()) return result;
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        if (a.round != b.round) return a.round < b.round;
        const auto x = ForecastCombat(a.source, g_Scene.GetArea(a.position), a.army, target, target->GetArmy(0), a.army->hp, target->GetArmy(0)->hp);
        const auto y = ForecastCombat(b.source, g_Scene.GetArea(b.position), b.army, target, target->GetArmy(0), b.army->hp, target->GetArmy(0)->hp);
        const int xv = x.damage * 100 / std::max(1, x.counter + 10), yv = y.damage * 100 / std::max(1, y.counter + 10);
        if (xv != yv) return xv > yv;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
    std::map<int, int> arriving;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        if (unit.position == unit.source->id) return false;
        const int free = GetAreaUnitCapacity(unit.position) - GetAreaOccupiedUnitCount(g_Scene.GetArea(unit.position));
        if (arriving[unit.position] >= free) return true;
        ++arriving[unit.position]; return false;
    }), candidates.end());
    std::vector<int> hp, budgets, defended;
    std::vector<bool> used(candidates.size(), false), withdrawn(candidates.size(), false);
    for (const auto &unit : candidates) hp.push_back(unit.army->hp);
    for (int i = 0; i < target->armyCount; ++i) defended.push_back(target->GetArmy(i)->hp);
    int front = 0, loss = 0, capturer = -1;
    for (int round = 0; round < 2; ++round) {
        budgets.assign(candidates.size(), 0);
        for (size_t i = 0; i < candidates.size(); ++i) {
            const auto &unit = candidates[i];
            if (unit.round > round || hp[i] <= 0 || withdrawn[i]) continue;
            if (round == 1) hp[i] = std::min(unit.army->GetMaxStrength(), hp[i] + Recovery(unit.army));
            budgets[i] = unit.round == round ? unit.remaining : NextTurnMovement(unit.army, g_Scene.GetArea(unit.position));
            while (budgets[i] > 0 && hp[i] > 0 && front < static_cast<int>(defended.size())) {
                CArmy *defender = target->GetArmy(front);
                const auto forecast = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, defender, hp[i], defended[front]);
                if (forecast.damage <= 0) break;
                used[i] = true;
                loss += LossValue(unit.army, std::min(hp[i], forecast.counter));
                hp[i] = std::max(0, hp[i] - forecast.counter);
                ArmyDef *ability = unit.army->basicAbilities;
                if (ability->stackSplashFalloff > 0 && !ability->UsesAirstrikeAttack()) {
                    for (int j = front + 1; j < static_cast<int>(defended.size()); ++j) {
                        const float falloff = std::max(0.0f, 1.0f - (j - front) / ability->stackSplashFalloff);
                        const float water = GetArmyWaterAttackMultiplier(ability, target->GetArmy(j)->basicAbilities, target) /
                                GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                        defended[j] = std::max(0, defended[j] - static_cast<int>(forecast.damage * falloff * water));
                    }
                }
                defended[front] = std::max(0, defended[front] - forecast.damage);
                const bool killed = defended[front] == 0;
                while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
                budgets[i] = AfterAttack(unit.army, target, budgets[i], killed, front < static_cast<int>(defended.size()));
                if (hp[i] > 0 && front == static_cast<int>(defended.size()) && CanCapture(unit, target)) capturer = static_cast<int>(i);
                if (ability->mobileRetreat) { withdrawn[i] = true; break; }
            }
        }
        if (front == static_cast<int>(defended.size())) {
            if (capturer < 0) for (size_t i = 0; i < candidates.size(); ++i) {
                const auto &unit = candidates[i];
                if (hp[i] > 0 && !withdrawn[i] && CanCapture(unit, target) && g_Scene.CheckAdjacent(unit.position, target->id) &&
                    budgets[i] >= GetArmyTransitionMovementCost(unit.army, unit.position, target->id)) {
                    capturer = static_cast<int>(i); used[i] = true; break;
                }
            }
            if (capturer >= 0) { result.turns = round + 1; break; }
        }
        if (round == 0) {
            // The defending side gets a real turn between our two waves.
            for (int j = front; j < static_cast<int>(defended.size()); ++j) {
                if (defended[j] <= 0) continue;
                CArmy *defender = target->GetArmy(j);
                defended[j] = std::min(defender->GetMaxStrength(), defended[j] + Recovery(defender));
                if (IsConquestScenarioArmyMovementBlocked(defender, target->id) || defender->IsTransport()) continue;
                int movement = NextTurnMovement(defender, target);
                while (movement > 0 && defended[j] > 0) {
                    int chosen = -1, danger = 0;
                    CombatForecast response;
                    for (size_t i = 0; i < candidates.size(); ++i) {
                        const auto &unit = candidates[i];
                        if (hp[i] <= 0 || withdrawn[i]) continue;
                        CArea *stage = g_Scene.GetArea(unit.staging);
                        if (!PlanningAttackReach(target->country, defender, target, stage)) continue;
                        // Do not pretend a protected rear stack can be attacked directly.
                        bool protectedUnit = false;
                        for (size_t k = 0; k < i; ++k)
                            if (hp[k] > 0 && !withdrawn[k] && candidates[k].staging == unit.staging) protectedUnit = true;
                        if (protectedUnit) continue;
                        const auto hit = ForecastCombat(target, target, defender, stage, unit.army, defended[j], hp[i]);
                        const int value = LossValue(unit.army, std::min(hp[i], hit.damage)) - LossValue(defender, hit.counter);
                        if (value > danger) { chosen = static_cast<int>(i); danger = value; response = hit; }
                    }
                    if (chosen < 0) break;
                    loss += LossValue(candidates[chosen].army, std::min(hp[chosen], response.damage));
                    hp[chosen] = std::max(0, hp[chosen] - response.damage);
                    defended[j] = std::max(0, defended[j] - response.counter);
                    movement = AfterAttack(defender, g_Scene.GetArea(candidates[chosen].staging), movement, hp[chosen] == 0, false);
                    if (defender->basicAbilities->mobileRetreat) break;
                }
            }
            while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
        }
    }
    if (result.turns == 0) return result;
    int defeatedValue = 0;
    for (int i = 0; i < target->armyCount; ++i) defeatedValue += UnitStrategicValue(target->GetArmy(i));
    std::map<int, int> leaving, positionPower;
    for (size_t i = 0; i < candidates.size(); ++i) if (used[i]) {
        const auto &unit = candidates[i]; result.units.push_back(unit);
        if (unit.position != unit.source->id || static_cast<int>(i) == capturer) leaving[unit.source->id] += ArmyPower(unit.army);
        positionPower[static_cast<int>(i) == capturer ? target->id : unit.position] +=
            static_cast<int>(ArmyPower(unit.army) * static_cast<long long>(hp[i]) / std::max(1, unit.army->hp));
    }
    int risk = 0;
    for (const auto &entry : leaving) {
        CArea *source = g_Scene.GetArea(entry.first);
        risk += std::max(0, DefenseLossValue(planningCountry, source, std::max(0, Strength(source) - entry.second)) -
                           DefenseLossValue(planningCountry, source, Strength(source)));
    }
    for (const auto &entry : positionPower) {
        const int pressure = ExpectedEnemyPower(planningCountry, entry.first);
        risk += std::min(500, std::max(0, pressure - entry.second) / 2);
    }
    const long long income = std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL;
    const long long benefit = 160 + AreaObjectiveValue(planningCountry, target) + std::min(500LL, income * 3) + defeatedValue * 2LL;
    result.value = static_cast<int>(std::max(0LL, std::min(1800LL, (benefit - loss * 3LL - risk) / result.turns)));
    return result;
}
}

namespace {
bool HasAvailableDraft(CCountry *country, CArea *area, bool navy) {
    for (CARD_ID id : AllCardTab[navy ? 1 : 0]) {
        if (!g_NationInfo.canUseCard[id]) continue;
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (card && country->CheckCardTargetArea(card, area->id)) return true;
    }
    return false;
}

void AddFrontlineRecruitment(CCountry *country) {
    // Route unmet frontier demand back to a usable production point, including empty cities.
    for (int id : country->areaIdList) {
        CArea *front = g_Scene.GetArea(id);
        if (!front || !front->info.enable || front->country != country) continue;
        int demand = 0;
        for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n) {
            CArea *target = g_Scene.GetAdjacentArea(id, n);
            if (!target || !target->info.enable || target->info.sea != front->info.sea) continue;
            if (IsEnemy(country, target) || (target->armyCount == 0 && target->country != country &&
                !IsFriendly(country, target) && CanCountryOccupyTerritory(country, target->country, IsDiplomacyAiControlled(country))))
                demand = std::max(demand, std::min(600, Strength(target) * 5 / 4 + 120));
        }
        if (demand == 0) continue;
        int available = std::max(0, Strength(front) - RequiredDefense(country, id));
        for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) {
            CArea *area = g_Scene.GetArea(incoming);
            if (area && area->info.enable && area->country == country && area->info.sea == front->info.sea)
                available += std::max(0, Strength(area) - RequiredDefense(country, incoming));
        }
        demand = std::max(0, demand - available);
        if (demand == 0) continue;
        std::map<int, int> distance;
        using Node = std::pair<int, int>;
        std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
        distance[id] = 0; pending.emplace(0, id);
        while (!pending.empty()) {
            const auto node = pending.top(); pending.pop();
            if (distance[node.second] != node.first) continue;
            CArea *area = g_Scene.GetArea(node.second);
            const int reserve = node.second == id ? 0 : std::max(0, Strength(area) - RequiredDefense(country, area->id));
            if (reserve >= demand) break;
            if (HasAvailableDraft(country, area, front->info.sea)) {
                recruitment[area->id] = std::max(recruitment[area->id], demand - reserve);
                break;
            }
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, area->id)) {
                CArea *next = g_Scene.GetArea(incoming);
                if (!next || !next->info.enable || next->country != country || next->info.sea != front->info.sea) continue;
                const int cost = node.first + GetAreaTransitionMovementCost(incoming, area->id);
                auto known = distance.find(incoming);
                if (known != distance.end() && known->second <= cost) continue;
                distance[incoming] = cost; pending.emplace(cost, incoming);
            }
        }
    }
}
}

void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    planningCountry = country; orders.clear(); recruitment.clear();
    std::map<int, std::vector<Participant>> targets;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (!source || !source->info.enable || source->country != country) continue;
        for (int i = 0; i < source->armyCount; ++i) FindApproaches(source, i, targets);
    }
    std::vector<Operation> ranked;
    std::set<CArmy *> allocated;
    for (const auto &entry : targets) {
        CArea *target = g_Scene.GetArea(entry.first);
        auto operation = Evaluate(target, entry.second, allocated);
        if (operation.value > 0) ranked.push_back(std::move(operation));
        else {
            int force = 0; for (const auto &unit : entry.second) force += ArmyPower(unit.army);
            const int need = std::min(600, std::max(0, Strength(target) * 5 / 4 - force));
            for (const auto &unit : entry.second)
                recruitment[unit.source->id] = std::max(recruitment[unit.source->id], need);
        }
    }
    std::stable_sort(ranked.begin(), ranked.end(), [](const Operation &a, const Operation &b) {
        return a.value != b.value ? a.value > b.value : a.target < b.target;
    });
    for (const auto &rank : ranked) {
        const auto operation = Evaluate(g_Scene.GetArea(rank.target), targets[rank.target], allocated);
        if (operation.value <= 0) continue;
        for (const auto &unit : operation.units) {
            Order order; order.target = operation.target; order.step = unit.step;
            order.bonus = std::min(900, operation.value); order.turns = operation.turns;
            orders[unit.army] = order; allocated.insert(unit.army);
        }
    }
    AddFrontlineRecruitment(country);
}
int OperationAttackValue(CArmy *army, int target) {
    auto found = orders.find(army);
    return found != orders.end() && found->second.target == target ? found->second.bonus : 0;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    auto found = orders.find(army);
    if (found == orders.end() || found->second.step < 0) return false;
    target = found->second.step; value = found->second.bonus; return true;
}
void CommitOperationAction(CArmy *army, int target, bool attack) {
    auto found = orders.find(army);
    if (found == orders.end() || target != (attack ? found->second.target : found->second.step)) return;
    AssignArmyObjective(army, found->second.target, 2);
}
int OffensiveRecruitmentNeed(CCountry *country, int area) {
    auto found = recruitment.find(area);
    return country == planningCountry && found != recruitment.end() ? found->second : 0;
}
}
"#####,
    },
];
