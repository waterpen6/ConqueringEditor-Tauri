use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r#####"        code/ToolBox.cpp
        code/ai/CActionAI.cpp
        code/ai/AIStrategy.cpp
        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIGoals.cpp
"#####],
        after: r#####"        code/ToolBox.cpp
        code/ai/CActionAI.cpp
        code/ai/AIStrategy.cpp
        code/ai/AIPlanningCache.cpp
        code/ai/AICombatOdds.cpp
        code/ai/AICardPlanning.cpp
        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIGoals.cpp
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r#####"int DepartureRisk(CArea *source, CArmy *army);
int ArmyPower(CArmy *army);
int FiringPositionValue(CArea *source, CArea *position, int armyIndex);
struct CombatForecast { int damage = 0, counter = 0; };
CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp);
std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position);
bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target);
}
"#####],
        after: r#####"int DepartureRisk(CArea *source, CArmy *army);
int ArmyPower(CArmy *army);
int FiringPositionValue(CArea *source, CArea *position, int armyIndex);
struct CombatForecast {
    int damage = 0, counter = 0, safeDamage = 0, counterRisk = 0;
    double killChance = 0, deathChance = 0;
};
CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp,
                              int extraAttack = 0, int extraDefense = 0);
std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position);
bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "easytech.h"
#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIRangedSafety.h"
#include "AIPlans.h"
#include "AIGoals.h"
"#####],
        after: r#####"#include "easytech.h"
#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIPlanningCache.h"
#include "AICombatOdds.h"
#include "AIRangedSafety.h"
#include "AIPlans.h"
#include "AIGoals.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "../ConquestScenarioEvents.h"
#include "../MapPerformance.h"
#include <map>

#include <algorithm>
#include <cctype>
"#####],
        after: r#####"#include "../ConquestScenarioEvents.h"
#include "../MapPerformance.h"
#include <map>
#include <list>

#include <algorithm>
#include <cctype>
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
        mutableArmy->IsTransport()) return false;
    return army->basicAbilities->id == ROCKET ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET ||
           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE ||
           army->basicAbilities->UsesCombatRadius();
"#####],
        after: r#####"    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
        mutableArmy->IsTransport()) return false;
    return army->basicAbilities->id == ROCKET ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ARTILLERY ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET ||
           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE ||
           army->basicAbilities->UsesCombatRadius();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"
namespace AIStrategy {
namespace {
struct BattleEstimate {
    int damage = 0;
    int counter = 0;
    int gain = 0;
    int loss = 0;
};
"#####],
        after: r#####"
namespace AIStrategy {
namespace {
struct BattleEstimate : CombatForecast {
    int gain = 0;
    int loss = 0;
};
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"std::map<CArmy *, std::vector<std::pair<int, int>>> g_tacticalAttacks;
std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
"#####],
        after: r#####"std::map<CArmy *, std::vector<std::pair<int, int>>> g_tacticalAttacks;
std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;
using BattleKey = std::tuple<CArea *, CArmy *, CArea *, CArea *, CArmy *, int, int, int, int>;
struct CachedBattle {
    PlanningDependency dependency;
    BattleEstimate value;
    std::list<BattleKey>::iterator age;
};
std::map<BattleKey, CachedBattle> battleCache;
std::list<BattleKey> battleAges;
std::uint64_t battleEpoch = 0;

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (!GetPlanningTargets(attacker).attackable) return candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) candidates = g_tacticalEnemies;
    else if (graphRange) candidates = CActionAssist::Instance()->getSpecialRangeNeighbourIds(
            position->id, std::max(1, army->basicAbilities->minRange), army->basicAbilities->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
"#####],
        after: r#####"    if (!GetPlanningTargets(attacker).attackable) return candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(attacker);
        if (radius <= 0 && army->basicAbilities->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = attacker->AirstrikeRadius();
        candidates = PlanningRadiusAreas(position->id, radius);
    }
    else if (graphRange) candidates = CActionAssist::Instance()->getSpecialRangeNeighbourIds(
            position->id, std::max(1, army->basicAbilities->minRange), army->basicAbilities->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"            std::max(1, army->GetMaxStrength())));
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
"#####],
        after: r#####"            std::max(1, army->GetMaxStrength())));
}

DamageOdds ArmyDamage(CArmy *army, int extra, int defence, int targetDice, float multiplier, int hp, int targetHp) {
    return PredictDiceDamage(army->basicAbilities->minAttack, army->basicAbilities->maxAttack,
        army->GetNumDices(hp), extra, defence, targetDice, multiplier, targetHp);
}

BattleEstimate EstimateBattle(CArea *source, CArmy *army, CArea *target, CArea *position = nullptr,
                              CArmy *defender = nullptr, int attackerHp = -1, int defenderHp = -1,
                              int extraAttack = 0, int extraDefense = 0) {
    BattleEstimate result;
    if (position == nullptr) position = source;
    if (!defender) defender = target->GetArmy(0);
    if (defender == nullptr || defender->basicAbilities == nullptr) return result;
    if (attackerHp < 0) attackerHp = army->hp;
    if (defenderHp < 0) defenderHp = defender->hp;
    if (battleEpoch != PlanningEpoch()) { battleCache.clear(); battleAges.clear(); battleEpoch = PlanningEpoch(); }
    const BattleKey key{source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense};
    auto found = battleCache.find(key);
    if (found == battleCache.end()) {
        if (battleCache.size() >= 8192) { battleCache.erase(battleAges.front()); battleAges.pop_front(); }
        found = battleCache.emplace(std::piecewise_construct, std::forward_as_tuple(key), std::tuple<>()).first;
        battleAges.push_back(key); found->second.age = --battleAges.end();
    } else battleAges.splice(battleAges.end(), battleAges, found->second.age);
    // LLM observations do not open a local planning epoch; always read their live state.
    if (g_planningDepth > 0 && found->second.dependency.Valid()) return found->second.value;
    PlanningReadScope scope(found->second.dependency);
    PlanningArea(source->id); PlanningArea(position->id); PlanningArea(target->id);
    if (army->basicAbilities->mobileRetreat || defender->basicAbilities->mobileRetreat) {
        for (int id : {position->id, target->id}) for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n)
            WatchPlanningMovement(g_Scene.GetAdjacentAreaID(id, n));
    }
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"                owner->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const double minimum = std::max(0, (air != nullptr ? air->minAttack : 0) + bonus);
        const double maximum = std::max(minimum, static_cast<double>((air != nullptr ? air->maxAttack : 0) + bonus));
        const double mean = (minimum + maximum) * 0.5;
        result.damage = static_cast<int>(mean * (target->installationType == ANTIAIRCRAFT ? 1.5 :
                target->installationType == RADAR ? 2.5 : 5.0));
        result.damage = static_cast<int>(result.damage *
            GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target));
    } else {
        int attack, defence, counterAttack, counterDefence;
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
    }
    result.gain = DamageValue(defender, result.damage);
"#####],
        after: r#####"                owner->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const double minimum = std::max(0, (air != nullptr ? air->minAttack : 0) + bonus);
        const double maximum = std::max(minimum, static_cast<double>((air != nullptr ? air->maxAttack : 0) + bonus));
        const auto odds = PredictDiceDamage(static_cast<int>(minimum), static_cast<int>(maximum), 1, 0, 0, 0,
            target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
            defenderHp, false, GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target));
        result.damage = odds.mean; result.safeDamage = odds.safe; result.killChance = odds.lethalLower;
    } else {
        int attack, defence, counterAttack, counterDefence;
        float rate, counterRate;
        std::tie(attack, defence, rate) = fight.GetAttackDmgParameters(army, defender, source, target);
        std::tie(counterAttack, counterDefence, counterRate) = fight.GetCounterDmgParameters(army, defender, position, target);
        attack += GetAreaAttackBonus(position) - GetAreaAttackBonus(source) + extraAttack;
        defence += GetAreaDefenseBonus(position) - GetAreaDefenseBonus(source) + extraDefense;
        const auto attackOdds = ArmyDamage(army, attack, counterDefence, defender->GetNumDices(defenderHp), rate, attackerHp, defenderHp);
        result.damage = attackOdds.mean; result.safeDamage = attackOdds.safe; result.killChance = attackOdds.lethalLower;
        fight.CheckCounter(army, defender, target);
        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            const auto counterOdds = ArmyDamage(defender, counterAttack, defence, army->GetNumDices(attackerHp), counterRate, defenderHp, attackerHp);
            result.counter = counterOdds.mean; result.counterRisk = counterOdds.upper; result.deathChance = counterOdds.lethalUpper;
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defenderHp &&
                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender)) {
                const auto second = ArmyDamage(defender, counterAttack, defence,
                    army->GetNumDices(std::max(1, attackerHp - result.counter)), counterRate,
                    std::max(1, defenderHp - result.damage), std::max(1, attackerHp - result.counter));
                result.counter = static_cast<int>(std::min(1000000LL, result.counter + static_cast<long long>(second.mean)));
                result.counterRisk = static_cast<int>(std::min(1000000LL, result.counterRisk + static_cast<long long>(second.upper)));
                result.deathChance = std::min(1.0, result.deathChance + second.lethalUpper);
            }
        }
    }
    result.gain = DamageValue(defender, result.damage);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        const int splash = static_cast<int>(std::min(1000000LL,
                (static_cast<long long>(result.damage) * ability->adjacentSplashPercent + 99) / 100));
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(target->id); ++i) {
            CArea *area = g_Scene.GetAdjacentArea(target->id, i);
            if (area == nullptr || !area->info.enable || area == position || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                if (area == source && area->GetArmy(j) == army) continue;
"#####],
        after: r#####"        const int splash = static_cast<int>(std::min(1000000LL,
                (static_cast<long long>(result.damage) * ability->adjacentSplashPercent + 99) / 100));
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(target->id); ++i) {
            CArea *area = PlanningArea(g_Scene.GetAdjacentAreaID(target->id, i));
            if (area == nullptr || !area->info.enable || area == position || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                if (area == source && area->GetArmy(j) == army) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"            }
        }
    }
    return result;
}

"#####],
        after: r#####"            }
        }
    }
    found->second.value = result;
    return result;
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    CArmy *defender = target->GetArmy(0);
    ArmyDef *ability = army->basicAbilities;
    int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
    const bool kill = forecast.damage >= defender->hp;
    const bool survives = forecast.counter < army->hp;
    if (kill) score += 240 + VictoryAttackValue(defender);
    if (!survives) score -= 300 + UnitStrategicValue(army) + VictoryArmyValue(army) * 2;
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    if (IsRemote(army)) {
        CArmy *removed = target->armyCount == 1 && CanGuaranteeKill(army, position, defender, target) ? defender : nullptr;
"#####],
        after: r#####"    CArmy *defender = target->GetArmy(0);
    ArmyDef *ability = army->basicAbilities;
    int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
    const bool kill = forecast.killChance >= 0.90;
    const bool survives = forecast.deathChance <= 0.10;
    score += static_cast<int>((240 + VictoryAttackValue(defender)) * forecast.killChance);
    score -= static_cast<int>((300 + UnitStrategicValue(army) + VictoryArmyValue(army) * 2) * forecast.deathChance);
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    if (IsRemote(army)) {
        CArmy *removed = target->armyCount == 1 && CanGuaranteeKill(army, position, defender, target) ? defender : nullptr;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp) {
    const auto estimate = EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp);
    CombatForecast result;
    result.damage = estimate.damage; result.counter = estimate.counter;
    return result;
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
"#####],
        after: r#####"}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
    const auto ability = army->basicAbilities;
    if (ability->UsesCombatRadius()) targets = g_tacticalEnemies;
    else if (ability->targetingMode == ARMY_TARGET_RANGE)
        targets = CActionAssist::Instance()->getSpecialRangeNeighbourIds(position->id,
                std::max(1, ability->minRange), ability->maxRange);
"#####],
        after: r#####"std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
    const auto ability = army->basicAbilities;
    if (ability->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(country);
        if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
        targets = PlanningRadiusAreas(position->id, radius);
    }
    else if (ability->targetingMode == ARMY_TARGET_RANGE)
        targets = CActionAssist::Instance()->getSpecialRangeNeighbourIds(position->id,
                std::max(1, ability->minRange), ability->maxRange);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    float radius = army->GetCombatRadius(country);
    if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        CArea *target = g_Scene.GetArea(id);
        if (!target || !target->info.enable || target->armyCount <= 0 ||
            !CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(target), IsDiplomacyAiControlled(country))) return true;
        if (!ability->UsesCombatRadius()) return false;
"#####],
        after: r#####"    float radius = army->GetCombatRadius(country);
    if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        CArea *target = PlanningArea(id);
        if (!target || !target->info.enable || target->armyCount <= 0 ||
            !CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(target), IsDiplomacyAiControlled(country))) return true;
        if (!ability->UsesCombatRadius()) return false;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"
void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    rangedSafety.Reset(country);
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (area != nullptr && area->info.enable && area->armyCount > 0 && IsEnemy(country, area))
            g_tacticalEnemies.push_back(id);
"#####],
        after: r#####"
void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    rangedSafety.Reset(country, {}, true);
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    std::set<int> occupied;
    for (const auto &entry : PlanningArmies()) occupied.insert(entry.second);
    for (int id : occupied) {
        CArea *area = g_Scene.GetArea(id);
        if (area != nullptr && area->info.enable && area->armyCount > 0 && IsEnemy(country, area))
            g_tacticalEnemies.push_back(id);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.h",
        before: &[r#####"void ResetCampaignPlans();
void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
int ExpectedEnemyPower(CCountry *country, int area);
int FutureEnemyPower(CCountry *country, int area);
int DefenseDeadline(CCountry *country, int area);
"#####],
        after: r#####"void ResetCampaignPlans();
void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
struct ThreatContact { CArea *source; CArea *position; CArmy *army; int movement; };
std::vector<ThreatContact> EnemyContacts(int area);
int ExpectedEnemyPower(CCountry *country, int area);
int FutureEnemyPower(CCountry *country, int area);
int DefenseDeadline(CCountry *country, int area);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIPlans.h"
#include "AIStrategy.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include "../MapPerformance.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIPlans.h"
#include "AIPlanningCache.h"
#include "AIStrategy.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include "../MapPerformance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"std::map<CArmy *, std::vector<int>> enemyReach;
std::map<int, int> captureRelief;
unsigned int nextIdentity = 0;

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
"#####],
        after: r#####"std::map<CArmy *, std::vector<int>> enemyReach;
std::map<int, int> captureRelief;
unsigned int nextIdentity = 0;
struct ReachForecast {
    PlanningDependency dependency;
    std::map<int, bool> targets;
    std::map<int, std::pair<int, int>> contacts;
    int source = -1, budget = -1;
};
struct Contribution { int key, power, likely; bool capture; };
struct ArmyForecast {
    PlanningDependency dependency;
    std::vector<Contribution> contributions;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::vector<std::set<CArmy *>> forecastOwners;
std::set<int> changedThreats;
std::uint64_t forecastEpoch = 0;
unsigned int victoryRevision = 0;

void RemoveForecast(CArmy *army, ArmyForecast &forecast) {
    for (const auto &part : forecast.contributions) {
        forecastOwners[part.key].erase(army);
        changedThreats.insert(part.key % g_Scene.GetNumAreas());
    }
    forecast.contributions.clear();
    enemyReach.erase(army);
}

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    const int budget = TurnMovement(army, source);
    if (budget <= 0) return;
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, attackDistance;
    static thread_local std::vector<unsigned int> visited, affected, ranged;
    static thread_local unsigned int generation = 0, rangeGeneration = 0;
"#####],
        after: r#####"    const int budget = TurnMovement(army, source);
    if (budget <= 0) return;
    const int count = g_Scene.GetNumAreas();
    auto &projection = armyForecasts[army];
    if (projection.dependency.Valid()) return;
    RemoveForecast(army, projection);
    PlanningReadScope projectRead(projection.dependency);
    PlanningArea(source->id);
    WatchPlanningGoals(); WatchPlanningBudget();
    auto &reach = reachForecasts[army];
    if (reach.source != source->id || reach.budget != budget || !reach.dependency.Valid()) {
    PlanningReadScope reachRead(reach.dependency);
    WatchPlanningMovement(source->id);
    // Transport landing is only legal above half strength.
    if (army->IsTransport()) PlanningArea(source->id);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    static thread_local std::vector<int> remaining, attackDistance;
    static thread_local std::vector<unsigned int> visited, affected, ranged;
    static thread_local unsigned int generation = 0, rangeGeneration = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0); generation = 1;
    }
    std::vector<int> targets;
    int horizon = 0;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        if (!target || !target->info.enable || id == source->id) return;
        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation; targets.push_back(key);
            if (horizon == 0) { areaThreatArmies[id].push_back(army); enemyReach[army].push_back(id); }
        }
        if (horizon == 0) { threats[id].capture |= capture; }
        else threats[id].nextCapture |= capture;
    };
    std::priority_queue<std::tuple<int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
"#####],
        after: r#####"        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0); generation = 1;
    }
    int horizon = 0;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        WatchPlanningMovement(id);
        if (!target || !target->info.enable || id == source->id) return;
        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
        }
        reach.targets[key] = reach.targets[key] || capture;
    };
    std::priority_queue<std::tuple<int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (!army->IsTransport() || (current == source->id && army->hp > army->GetMaxStrength() / 2)) {
                for (int id = 0; id < count; ++id) {
                    CArea *target = g_Scene.GetArea(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
"#####],
        after: r#####"            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (!army->IsTransport() || (current == source->id && army->hp > army->GetMaxStrength() / 2)) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    WatchPlanningMovement(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"                }
            }
        } else {
            for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i)
                mark(g_Scene.GetAdjacentAreaID(current, i), ability->canOccupy && ability->stackSplashFalloff <= 0 &&
                    position->info.sea == g_Scene.GetAdjacentArea(current, i)->info.sea);
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
"#####],
        after: r#####"                }
            }
        } else {
            for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
                const int next = g_Scene.GetAdjacentAreaID(current, i);
                mark(next, ability->canOccupy && ability->stackSplashFalloff <= 0 &&
                    position->info.sea == g_Scene.GetAdjacentArea(current, i)->info.sea);
                if (horizon == 0 && !army->IsAirForce()) {
                    const auto old = reach.contacts.find(next);
                    if (old == reach.contacts.end() || old->second.second < left ||
                        (old->second.second == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(g_Scene.GetArea(old->second.first))))
                        reach.contacts[next] = {current, left};
                }
            }
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"            visited[key] = generation; remaining[key] = nextLeft; pending.emplace(-horizon, nextLeft, next);
        }
    }
    long long totalWeight[2]{};
    for (int key : targets) {
        const int id = key % count;
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country) totalWeight[key / count] += 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
    }
    const int power = ArmyPower(army);
    for (int key : targets) {
        const int id = key % count, round = key / count;
        Threat &threat = threats[id];
        int &possible = round ? threat.nextPossible : threat.possible;
        int &strongest = round ? threat.nextStrongest : threat.strongest;
        int &likely = round ? threat.nextLikely : threat.likely;
        possible = AddPower(possible, power);
        strongest = std::max(strongest, power);
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight[round] > 0) {
            const int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            likely = AddPower(likely, static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]));
        }
    }
}
}

void ResetCampaignPlans() {
    campaignPlans.clear(); planningCountry = nullptr;
    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear();
    areaThreatArmies.clear();
    enemyReach.clear(); captureRelief.clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    planningCountry = country; routeCandidates.clear();
    liveArmies.clear(); armyAreas.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    areaThreatArmies.assign(count, std::vector<CArmy *>{});
    enemyReach.clear(); captureRelief.clear();
    threats.assign(count, Threat{}); defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
    defenseRequirements.assign(count, 0);
    pledgedPower.assign(count, 0);
    objectiveValues.assign(count, 0);
    for (int id = 0; id < count; ++id)
        objectiveValues[id] = AreaObjectiveValue(country, g_Scene.GetArea(id));
    for (int id = 0; id < count; ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->armyCount == 0) continue;
        for (int index = 0; index < area->armyCount; ++index) {
            CArmy *army = area->GetArmy(index);
            if (!army || army->hp <= 0) continue;
            armyAreas[army] = id;
            if (const char *identity = GetArmyInstanceId(army)) {
                auto inserted = liveArmies.emplace(identity, army);
                if (!inserted.second) inserted.first->second = nullptr;
            }
            ForecastArmy(country, area, index);
        }
    }
    for (auto it = campaignPlans.begin(); it != campaignPlans.end();) {
        CCountry *owner = g_GameManager.FindCountry(it->first.c_str());
"#####],
        after: r#####"            visited[key] = generation; remaining[key] = nextLeft; pending.emplace(-horizon, nextLeft, next);
        }
    }
    }
    long long totalWeight[2]{};
    std::map<int, int> targetWeights;
    for (const auto &entry : reach.targets) {
        const int key = entry.first;
        const int id = key % count;
        CArea *area = PlanningArea(id);
        if (area->country == country) {
            int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            if (area->armyCount > 0) {
                CArmy *defender = area->GetArmy(0);
                const auto contact = reach.contacts.find(id);
                CArea *position = contact == reach.contacts.end() ? source : g_Scene.GetArea(contact->second.first);
                const auto battle = ForecastCombat(source, position, army, area, defender, army->hp, defender->hp);
                const long long gain = UnitStrategicValue(defender) * static_cast<long long>(std::min(defender->hp, battle.damage)) / std::max(1, defender->GetMaxStrength());
                const long long loss = UnitStrategicValue(army) * static_cast<long long>(std::min(army->hp, battle.counter)) / std::max(1, army->GetMaxStrength());
                weight += static_cast<int>(std::max(-60LL, std::min(1200LL, (gain - loss) * 3))) + static_cast<int>(battle.killChance * UnitStrategicValue(defender));
            }
            targetWeights[key] = std::max(20, weight); totalWeight[key / count] += targetWeights[key];
        }
    }
    const int power = ArmyPower(army);
    for (const auto &entry : reach.targets) {
        const int key = entry.first;
        const int id = key % count, round = key / count;
        int likely = 0;
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight[round] > 0) {
            const int weight = targetWeights[key];
            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
        }
        projection.contributions.push_back({key, power, likely, entry.second});
        forecastOwners[key].insert(army); changedThreats.insert(id);
        if (round == 0) enemyReach[army].push_back(id);
    }
}

void UpdateThreats(int count) {
    for (int id : changedThreats) {
        PlanningThreatChanged(id);
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            for (CArmy *army : forecastOwners[key]) {
                const auto &parts = armyForecasts.find(army)->second.contributions;
                const auto part = std::lower_bound(parts.begin(), parts.end(), key,
                    [](const Contribution &item, int value) { return item.key < value; });
                if (part == parts.end() || part->key != key) continue;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part->power);
                strongest = std::max(strongest, part->power);
                likely = AddPower(likely, part->likely); capture |= part->capture;
                if (round == 0) areaThreatArmies[id].push_back(army);
            }
        }
    }
    changedThreats.clear();
}
}

void ResetCampaignPlans() {
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear();
    areaThreatArmies.clear();
    enemyReach.clear(); captureRelief.clear();
    reachForecasts.clear(); armyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; routeCandidates.clear();
    liveArmies.clear(); armyAreas.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        reachForecasts.clear(); armyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); pledgedPower.assign(count, 0);
    }
    captureRelief.clear();
    if (fresh || victoryRevision != VictoryPriorityRevision()) {
        victoryRevision = VictoryPriorityRevision();
        for (int id = 0; id < count; ++id) objectiveValues[id] = AreaObjectiveValue(country, g_Scene.GetArea(id));
    } else {
        std::set<int> values;
        for (int id : PlanningChangedAreas()) {
            values.insert(id);
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) values.insert(incoming);
        }
        for (int id : values) objectiveValues[id] = AreaObjectiveValue(country, g_Scene.GetArea(id));
    }
    for (auto it = armyForecasts.begin(); it != armyForecasts.end();) {
        const auto live = PlanningArmies().find(it->first);
        if (live == PlanningArmies().end() || !IsIncomingEnemy(country, g_Scene.GetArea(live->second))) {
            RemoveForecast(it->first, it->second); reachForecasts.erase(it->first); it = armyForecasts.erase(it);
        } else ++it;
    }
    for (const auto &entry : PlanningArmies()) {
        CArmy *army = entry.first; const int id = entry.second;
        CArea *area = g_Scene.GetArea(id);
        armyAreas[army] = id;
        if (const char *identity = GetArmyInstanceId(army)) {
            auto inserted = liveArmies.emplace(identity, army);
            if (!inserted.second) inserted.first->second = nullptr;
        }
        ForecastArmy(country, area, area->GetArmyIdx(army));
    }
    UpdateThreats(count);
    for (int id : PlanningChangedAreas()) PlanningThreatChanged(id);
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = pledgedPower[id] = 0;
    }
    for (auto it = campaignPlans.begin(); it != campaignPlans.end();) {
        CCountry *owner = g_GameManager.FindCountry(it->first.c_str());
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"}

int ForecastPower(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
"#####],
        after: r#####"}

int ForecastPower(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
std::vector<ThreatContact> EnemyContacts(int area) {
    WatchPlanningThreat(area);
    std::vector<ThreatContact> result;
    if (area < 0 || area >= static_cast<int>(areaThreatArmies.size())) return result;
    for (CArmy *army : areaThreatArmies[area]) {
        const auto found = reachForecasts.find(army);
        if (found == reachForecasts.end()) continue;
        const auto contact = found->second.contacts.find(area);
        if (contact != found->second.contacts.end()) result.push_back({g_Scene.GetArea(found->second.source),
            g_Scene.GetArea(contact->second.first), army, contact->second.second});
    }
    return result;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningThreat(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return threats[id].capture ? 1 : threats[id].nextCapture ? 2 : 0;
}
"#####],
        after: r#####"        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
    WatchPlanningThreat(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningThreat(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return threats[id].capture ? 1 : threats[id].nextCapture ? 2 : 0;
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"        (threats[area->id].capture ? 1 : 2));
}
int DefenseNeed(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseNeeds.size()) ? defenseNeeds[area] : 0;
}
int RequiredDefense(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseRequirements.size()) ? defenseRequirements[area] : 0;
}
int DefensePriority(CCountry *country, int area) {
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
"#####],
        after: r#####"        (threats[area->id].capture ? 1 : 2));
}
int DefenseNeed(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseNeeds.size()) ? defenseNeeds[area] : 0;
}
int RequiredDefense(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseRequirements.size()) ? defenseRequirements[area] : 0;
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"#include "AIPlans.h"
#include "AIGoals.h"
#include "AIStrategy.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../ConquestScenarioEvents.h"
"#####],
        after: r#####"#include "AIPlans.h"
#include "AIGoals.h"
#include "AIStrategy.h"
#include "AIPlanningCache.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../ConquestScenarioEvents.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"std::map<CArmy *, Order> orders;
std::map<int, int> recruitment;
std::map<CArmy *, int> opportunities;

int Strength(CArea *area) {
    int result = 0;
"#####],
        after: r#####"std::map<CArmy *, Order> orders;
std::map<int, int> recruitment;
std::map<CArmy *, int> opportunities;
std::map<int, CArmy *> firstStrikes;
struct Approaches {
    PlanningDependency dependency;
    std::map<int, Participant> attacks, deployments;
    std::uint64_t used = 0;
};
std::map<CArmy *, Approaches> approachCache;
std::uint64_t approachEpoch = 0, approachClock = 0;

int Strength(CArea *area) {
    int result = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport() ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, steps, staging;
    static thread_local std::vector<unsigned int> seen;
"#####],
        after: r#####"    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport() ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachEpoch = PlanningEpoch(); }
    if (!approachCache.count(army) && approachCache.size() >= 512) {
        auto oldest = std::min_element(approachCache.begin(), approachCache.end(),
            [](const std::pair<CArmy *const, Approaches> &a, const std::pair<CArmy *const, Approaches> &b) { return a.second.used < b.second.used; });
        approachCache.erase(oldest);
    }
    auto &cached = approachCache[army]; cached.used = ++approachClock;
    if (cached.dependency.Valid()) {
        for (const auto &entry : cached.attacks) { auto unit = entry.second; unit.index = index; targets[entry.first].push_back(unit); }
        for (const auto &entry : cached.deployments) { auto unit = entry.second; unit.index = index; deployments[entry.first].push_back(unit); }
        return;
    }
    PlanningReadScope scope(cached.dependency);
    PlanningArea(source->id); WatchPlanningGoals(); WatchPlanningBudget();
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, steps, staging;
    static thread_local std::vector<unsigned int> seen;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"        int round, negative, id; std::tie(round, negative, id) = pending.top(); pending.pop();
        const int key = round * count + id, left = -negative;
        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        const bool defensive = position->country == source->country && RequiredDefense(source->country, id) > 0;
        const bool expansion = position->armyCount == 0 && position->country != source->country &&
"#####],
        after: r#####"        int round, negative, id; std::tie(round, negative, id) = pending.top(); pending.pop();
        const int key = round * count + id, left = -negative;
        if (left != remaining[key]) continue;
        CArea *position = PlanningArea(id);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        const bool defensive = position->country == source->country && RequiredDefense(source->country, id) > 0;
        const bool expansion = position->armyCount == 0 && position->country != source->country &&
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
    for (const auto &entry : bestDeployment) deployments[entry.first].push_back(entry.second);
}

Operation EvaluateDeployment(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
"#####],
        after: r#####"    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
    for (const auto &entry : bestDeployment) deployments[entry.first].push_back(entry.second);
    if (best.size() + bestDeployment.size() <= 256) {
        cached.attacks = std::move(best); cached.deployments = std::move(bestDeployment);
    } else {
        cached.dependency.Clear(); cached.attacks.clear(); cached.deployments.clear();
    }
}

Operation EvaluateDeployment(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"        return (50 + mobility + unit.round * 100 + departure + (unit.source == target ? 0 : 60)) *
            100LL / std::max(1, ArmyPower(unit.army));
    };
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        const auto x = cost(a), y = cost(b);
        if (x != y) return x < y;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
"#####],
        after: r#####"        return (50 + mobility + unit.round * 100 + departure + (unit.source == target ? 0 : 60)) *
            100LL / std::max(1, ArmyPower(unit.army));
    };
    std::map<CArmy *, long long> costs;
    for (const auto &unit : candidates) costs[unit.army] = cost(unit);
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        const auto x = costs[a.army], y = costs[b.army];
        if (x != y) return x < y;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"        return allocated.count(unit.army) != 0;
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
"#####],
        after: r#####"        return allocated.count(unit.army) != 0;
    }), candidates.end());
    if (candidates.empty()) return result;
    std::map<CArmy *, int> fireOrder;
    for (const auto &unit : candidates) {
        const auto hit = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, target->GetArmy(0), unit.army->hp, target->GetArmy(0)->hp);
        fireOrder[unit.army] = hit.damage * 100 / std::max(1, hit.counter + 10);
    }
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        if (a.round != b.round) return a.round < b.round;
        const int xv = fireOrder[a.army], yv = fireOrder[b.army];
        if (xv != yv) return xv > yv;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"                if (forecast.damage <= 0) break;
                used[i] = true;
                loss += LossValue(unit.army, std::min(hp[i], forecast.counter));
                hp[i] = std::max(0, hp[i] - forecast.counter);
                ArmyDef *ability = unit.army->basicAbilities;
                if (ability->stackSplashFalloff > 0 && !ability->UsesAirstrikeAttack()) {
"#####],
        after: r#####"                if (forecast.damage <= 0) break;
                used[i] = true;
                loss += LossValue(unit.army, std::min(hp[i], forecast.counter));
                loss += static_cast<int>(UnitStrategicValue(unit.army) * forecast.deathChance);
                hp[i] = std::max(0, hp[i] - forecast.counter);
                ArmyDef *ability = unit.army->basicAbilities;
                if (ability->stackSplashFalloff > 0 && !ability->UsesAirstrikeAttack()) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"                        defended[j] = std::max(0, defended[j] - static_cast<int>(forecast.damage * falloff * water));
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
"#####],
        after: r#####"                        defended[j] = std::max(0, defended[j] - static_cast<int>(forecast.damage * falloff * water));
                    }
                }
                const int reliableDamage = forecast.killChance >= 0.90 ? forecast.damage : std::min(forecast.damage, defended[front] - 1);
                defended[front] = std::max(0, defended[front] - reliableDamage);
                const bool killed = defended[front] == 0;
                while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
                budgets[i] = AfterAttack(unit.army, target, budgets[i], killed, front < static_cast<int>(defended.size()));
                if (hp[i] > 0 && front == static_cast<int>(defended.size()) && CanCapture(unit, target)) capturer = static_cast<int>(i);
                if (forecast.counter > 0 && CanArmyRetreatFrom(g_Scene.GetArea(unit.position), unit.army)) { withdrawn[i] = true; break; }
            }
        }
        if (front == static_cast<int>(defended.size())) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"    const long long benefit = 160 + AreaObjectiveValue(planningCountry, target) + std::min(500LL, income * 3) + defeatedValue * 2LL + victory +
        CapturedThreatRelief(planningCountry, target->id);
    result.value = static_cast<int>(std::max(0LL, std::min(12000LL, (benefit - loss * 3LL - risk) / result.turns)));
    return result;
}
}
"#####],
        after: r#####"    const long long benefit = 160 + AreaObjectiveValue(planningCountry, target) + std::min(500LL, income * 3) + defeatedValue * 2LL + victory +
        CapturedThreatRelief(planningCountry, target->id);
    result.value = static_cast<int>(std::max(0LL, std::min(12000LL, (benefit - loss * 3LL - risk) / result.turns)));
    int continuing = 0;
    for (const auto &unit : result.units) {
        const char *identity = GetArmyInstanceId(unit.army);
        const auto plan = identity ? armyPlans.find(identity) : armyPlans.end();
        if (plan != armyPlans.end() && plan->second.target == target->id) ++continuing;
    }
    if (!result.units.empty() && result.value > 0)
        result.value += std::min(180, result.value * continuing / static_cast<int>(result.units.size()) / 8);
    return result;
}
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"
void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    planningCountry = country; orders.clear(); recruitment.clear(); opportunities.clear();
    std::map<int, std::vector<Participant>> targets;
    std::map<int, std::vector<Participant>> deployments;
    for (int id : country->areaIdList) {
"#####],
        after: r#####"
void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    planningCountry = country; orders.clear(); recruitment.clear(); opportunities.clear(); firstStrikes.clear();
    std::map<int, std::vector<Participant>> targets;
    std::map<int, std::vector<Participant>> deployments;
    for (int id : country->areaIdList) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"            Order order; order.target = operation.target; order.step = unit.step;
            order.bonus = std::min(10000, operation.value); order.turns = operation.turns; order.defense = operation.defense;
            orders[unit.army] = order; allocated.insert(unit.army);
            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
"#####],
        after: r#####"            Order order; order.target = operation.target; order.step = unit.step;
            order.bonus = std::min(10000, operation.value); order.turns = operation.turns; order.defense = operation.defense;
            orders[unit.army] = order; allocated.insert(unit.army);
            if (!operation.deployment && !firstStrikes.count(order.target) && unit.round == 0 &&
                unit.position == unit.source->id && unit.army->active && unit.army->movement > 0 &&
                g_Scene.CheckAttackable(unit.source->id, order.target, unit.index)) firstStrikes[order.target] = unit.army;
            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"}
int OperationAttackValue(CArmy *army, int target) {
    auto found = orders.find(army);
    return found != orders.end() && found->second.target == target ? found->second.bonus : 0;
}
int AssignedActionCost(CArmy *army, int destination) {
    const auto found = orders.find(army);
"#####],
        after: r#####"}
int OperationAttackValue(CArmy *army, int target) {
    auto found = orders.find(army);
    if (found == orders.end() || found->second.target != target) return 0;
    const auto first = firstStrikes.find(target);
    return first == firstStrikes.end() || first->second == army ? found->second.bonus : found->second.bonus / 5;
}
int AssignedActionCost(CArmy *army, int destination) {
    const auto found = orders.find(army);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.h",
        before: &[r#####"struct CArmy;
namespace AIStrategy {
void RefreshVictoryPriorities(CCountry *country);
void ResetVictoryPriorities();
bool IsDefeatRelevantArea(CCountry *country, CArea *area);
int VictoryAreaValue(CArea *area);
"#####],
        after: r#####"struct CArmy;
namespace AIStrategy {
void RefreshVictoryPriorities(CCountry *country);
unsigned int VictoryPriorityRevision();
void ResetVictoryPriorities();
bool IsDefeatRelevantArea(CCountry *country, CArea *area);
int VictoryAreaValue(CArea *area);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIGoals.h"
#include "../GameplayRulesInternal.h"
#include "../BattleVictoryConditions.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIGoals.h"
#include "AIPlanningCache.h"
#include "../GameplayRulesInternal.h"
#include "../BattleVictoryConditions.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[r#####"std::vector<int> areaValues, economicValues;
std::map<CArmy *, int> armyValues;
std::map<CArmy *, int> attackValues;
void ArmyGoal(CCountry *country, CCountry *player, CArmy *army, int value) {
    armyValues[army] = std::max(armyValues[army], value);
    // An opponent must not complete the player's eliminate-unit objective for them.
"#####],
        after: r#####"std::vector<int> areaValues, economicValues;
std::map<CArmy *, int> armyValues;
std::map<CArmy *, int> attackValues;
PlanningDependency priorities;
unsigned int priorityRevision = 0;
void ArmyGoal(CCountry *country, CCountry *player, CArmy *army, int value) {
    armyValues[army] = std::max(armyValues[army], value);
    // An opponent must not complete the player's eliminate-unit objective for them.
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[r#####"void ResetVictoryPriorities() { areaValues.clear(); economicValues.clear(); armyValues.clear(); attackValues.clear(); }
void RefreshVictoryPriorities(CCountry *country) {
    areaValues.assign(g_Scene.GetNumAreas(), 0); economicValues.assign(areaValues.size(), 0); armyValues.clear(); attackValues.clear();
    std::map<std::string, CArmy *> identities;
    for (CCountry *owner : g_GameManager.allCountry) {
"#####],
        after: r#####"void ResetVictoryPriorities() { priorities.Clear(); areaValues.clear(); economicValues.clear(); armyValues.clear(); attackValues.clear(); }
unsigned int VictoryPriorityRevision() { return priorityRevision; }
void RefreshVictoryPriorities(CCountry *country) {
    if (priorities.Valid()) return;
    PlanningReadScope scope(priorities);
    WatchPlanningGoals(); WatchPlanningBudget(); ++priorityRevision;
    areaValues.assign(g_Scene.GetNumAreas(), 0); economicValues.assign(areaValues.size(), 0); armyValues.clear(); attackValues.clear();
    std::map<std::string, CArmy *> identities;
    for (CCountry *owner : g_GameManager.allCountry) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.h",
        before: &[r#####"class RangedSafety {
public:
    struct Contact { CArea *source; CArea *position; CArmy *army; int movement; };
    void Reset(CCountry *country, const std::vector<unsigned char> &visible = {});
    const std::vector<Contact> &Contacts(int area, CArmy *departing = nullptr);
    int Damage(CArea *position, CArmy *remote, CArmy *front = nullptr,
               CArmy *departing = nullptr, CArmy *eliminated = nullptr);
"#####],
        after: r#####"class RangedSafety {
public:
    struct Contact { CArea *source; CArea *position; CArmy *army; int movement; };
    void Reset(CCountry *country, const std::vector<unsigned char> &visible = {}, bool reusePlanning = false);
    const std::vector<Contact> &Contacts(int area, CArmy *departing = nullptr);
    int Damage(CArea *position, CArmy *remote, CArmy *front = nullptr,
               CArmy *departing = nullptr, CArmy *eliminated = nullptr);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.h",
        before: &[r#####"    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
    CCountry *country = nullptr;
    bool built = false;
    std::vector<unsigned char> visible;
    std::map<int, std::vector<Contact>> contacts;
    std::map<CArmy *, CArea *> positions;
"#####],
        after: r#####"    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
    CCountry *country = nullptr;
    bool built = false;
    bool reusePlanning = false;
    std::vector<unsigned char> visible;
    std::map<int, std::vector<Contact>> contacts;
    std::map<CArmy *, CArea *> positions;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"#include <queue>

namespace AIStrategy {
void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility) {
    country = owner; visible = visibility; built = false;
    contacts.clear(); damageCache.clear(); positions.clear(); vacatedContacts.clear();
    if (country) for (int id : country->areaIdList) {
"#####],
        after: r#####"#include <queue>

namespace AIStrategy {
void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
    reusePlanning = reuse && visibility.empty();
    country = owner; visible = visibility; built = false;
    contacts.clear(); damageCache.clear(); positions.clear(); vacatedContacts.clear();
    if (country) for (int id : country->areaIdList) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"    if (!country) return;
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    std::vector<int> remaining(count, -1), touched;
    for (int id = 0; id < count; ++id) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
"#####],
        after: r#####"    if (!country) return;
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    static thread_local std::vector<int> remaining;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    remaining.resize(count); visited.resize(count, 0);
    std::vector<int> sources;
    if (vacated) {
        const auto affected = contacts.find(vacated->id);
        if (affected != contacts.end()) for (const auto &entry : affected->second)
            sources.push_back(entry.source->id);
        std::sort(sources.begin(), sources.end());
        sources.erase(std::unique(sources.begin(), sources.end()), sources.end());
    } else {
        for (int id = 0; id < count; ++id) if (known(id)) sources.push_back(id);
    }
    for (int id : sources) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"                IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
            if (budget <= 0) continue;
            for (int previous : touched) remaining[previous] = -1;
            touched.clear(); touched.push_back(id); remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
"#####],
        after: r#####"                IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
            if (budget <= 0) continue;
            if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
            visited[id] = generation; remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || remaining[next] >= available) continue;
                    if (remaining[next] < 0) touched.push_back(next);
                    remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
"#####],
        after: r#####"                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"            }
            for (const auto &entry : best) {
                if (vacated && result.find(entry.first) == result.end()) {
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
"#####],
        after: r#####"            }
            for (const auto &entry : best) {
                if (vacated && result.find(entry.first) == result.end()) {
                    if (reusePlanning && !contacts.count(entry.first)) for (const auto &contact : EnemyContacts(entry.first))
                        contacts[entry.first].push_back({contact.source, contact.position, contact.army, contact.movement});
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    const auto source = positions.find(departing);
    if (source != positions.end() && source->second->id != area && source->second->armyCount == 1 &&
        !source->second->armyDrafting && !source->second->armyMovingIn && !source->second->armyMovingToFront) {
        CArea *vacated = source->second;
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected = vacatedContacts.emplace(vacated->id, decltype(contacts){}).first;
"#####],
        after: r#####"}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        if (!contacts.count(area)) for (const auto &entry : EnemyContacts(area))
            contacts[area].push_back({entry.source, entry.position, entry.army, entry.movement});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    const auto source = positions.find(departing);
    if (source != positions.end() && source->second->id != area && source->second->armyCount == 1 &&
        !source->second->armyDrafting && !source->second->armyMovingIn && !source->second->armyMovingToFront) {
        CArea *vacated = source->second;
        if (reusePlanning && !contacts.count(vacated->id)) for (const auto &entry : EnemyContacts(vacated->id))
            contacts[vacated->id].push_back({entry.source, entry.position, entry.army, entry.movement});
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected = vacatedContacts.emplace(vacated->id, decltype(contacts){}).first;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"    CArmy *moving = position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    auto threats = Contacts(position->id, moving);
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return ForecastCombat(a.source, a.position, a.army, position, remote, a.army->hp, remote->hp).damage >
               ForecastCombat(b.source, b.position, b.army, position, remote, b.army->hp, remote->hp).damage;
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
"#####],
        after: r#####"    CArmy *moving = position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    auto threats = Contacts(position->id, moving);
    std::map<CArmy *, int> damageOrder;
    for (const auto &enemy : threats) damageOrder[enemy.army] =
        ForecastCombat(enemy.source, enemy.position, enemy.army, position, remote, enemy.army->hp, remote->hp).damage;
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return damageOrder[a.army] > damageOrder[b.army];
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r#####"            const auto ability = enemy.army->basicAbilities;
            if (ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i)
                hp[i] -= static_cast<int>(forecast.damage * std::max(0.0f, 1.0f - (i - first) / ability->stackSplashFalloff));
            const bool freeKill = killed && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if (!freeKill) movement -= std::max(1, ability->attackCost);
        }
"#####],
        after: r#####"            const auto ability = enemy.army->basicAbilities;
            if (ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i)
                hp[i] -= static_cast<int>(forecast.damage * std::max(0.0f, 1.0f - (i - first) / ability->stackSplashFalloff));
            const bool freeKill = killed && first + 1 < hp.size() && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if (!freeKill) movement -= std::max(1, ability->attackCost);
        }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
"#####],
        after: r#####"#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "AICardPlanning.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);

        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);

        this->moveAndAttack();
        const ActionNode deferred = CActionAssist::Instance()->actionNode;
        const bool resting = this->action && deferred.actionType == ActionNode::MOVE_NODE &&
"#####],
        after: r#####"        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);

        this->moveAndAttack();
        const ActionNode deferred = CActionAssist::Instance()->actionNode;
        const bool resting = this->action && deferred.actionType == ActionNode::MOVE_NODE &&
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        this->action = false;
        this->setActionNodeClear();

        bool cardAction = CActionAssist::Instance()->purChaseDraftCard(false);
        if (!cardAction) cardAction = CActionAssist::Instance()->purChaseDraftCard(true);
        if (g_NationInfo.canUseCard[SUPPLY_LINE_CARD]) {
            if (!cardAction) cardAction = CActionAssist::Instance()->purChaseSpecialCard();
        }
        if (!cardAction && (g_NationInfo.canUseCard[ASSAULT_ART_CARD] ||
                            g_NationInfo.canUseCard[DEFEND_ART_CARD] ||
                            g_NationInfo.canUseCard[COMMANDER_CARD])) {
            cardAction = CActionAssist::Instance()->purChaseCardsCard();
        }
        if (!cardAction) {

            int choice = GetAIRand() % 100;
            CARD_ID cardId;
            if (choice > 94){
                cardId = LAND_FORT_CARD;
            } else if (choice > 82){
                cardId = AIR_STRIKE_CARD;
            } else if (choice > 75){
                cardId = CITY_CARD;
            } else if (choice > 62){
                cardId = ASSAULT_ART_CARD;
            } else if (choice > 54){
                cardId = SUPPLY_LINE_CARD;
            } else if (choice > 44){
                cardId = DESTROYER_CARD;
            } else {
                cardId = INFANTRY_CARD;
            }
            this->purChaseCard(cardId);
        }
        if (cardAction) this->action = true;

        if (!this->action && resting) {
"#####],
        after: r#####"        this->action = false;
        this->setActionNodeClear();

        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);
        bool cardAction = AIStrategy::ChooseEconomicAction(curCountry, CActionAssist::Instance()->actionNode);
        if (cardAction) this->action = true;

        if (!this->action && resting) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        bestAction = assist->actionNode;
    }
    if (bestValue > 0) {
        assist->actionNode = bestAction;
        if (bestAction.actionType == ActionNode::MOVE_NODE)
            AIStrategy::CommitStrategicMove(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex), bestAction.targetAreaId);
"#####],
        after: r#####"        bestAction = assist->actionNode;
    }
    if (bestValue > 0) {
        if (AIStrategy::PrepareAttack(country, bestAction, assist->actionNode)) {
            this->action = true;
            return;
        }
        assist->actionNode = bestAction;
        if (bestAction.actionType == ActionNode::MOVE_NODE)
            AIStrategy::CommitStrategicMove(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex), bestAction.targetAreaId);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../MapPerformance.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIPlanningCache.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../MapPerformance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"    if (army == nullptr || army->basicAbilities == nullptr || !start->info.enable) return -1;
    this->targetNodeType = 0;
    if (!AIStrategy::HasStrategicTargets(start->country) && !AIStrategy::HasDefenseEmergency(start->country)) return -1;
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    static thread_local std::vector<int> costs, firstStep;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    costs.resize(count);
    firstStep.resize(count);
    visited.resize(count, 0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        generation = 1;
    }
    costs[AreaID] = 0;
    visited[AreaID] = generation;
    firstStep[AreaID] = -1;
    pending.push({0, AreaID});
    int bestStep = -1, bestValue = 0, bestCost = INT_MAX, bestTarget = -1;
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        if (bestValue > 12000 * 12 / (cost + 6)) break;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr || !area->info.enable) continue;
"#####],
        after: r#####"    if (army == nullptr || army->basicAbilities == nullptr || !start->info.enable) return -1;
    this->targetNodeType = 0;
    if (!AIStrategy::HasStrategicTargets(start->country) && !AIStrategy::HasDefenseEmergency(start->country)) return -1;
    int bestStep = -1, bestValue = 0, bestCost = INT_MAX, bestTarget = -1;
    for (const auto &node : AIStrategy::PlanningRoutes(AreaID, ArmyIndex)) {
        const int cost = node.cost, current = node.area, firstStep = node.first;
        if (bestValue > 12000 * 12 / (cost + 6)) break;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr || !area->info.enable) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"            if (value > bestValue) {
                bestValue = value;
                bestCost = cost;
                bestStep = firstStep[current];
                bestTarget = current;
            }
        }
        if (current != AreaID && area->country == start->country) {
            const int value = AIStrategy::StrategicRouteValue(start->country, area, army) * 12 / (cost + 6);
            if (value > bestValue || (value == bestValue && value > 0 && cost < bestCost)) {
                bestValue = value; bestCost = cost; bestStep = firstStep[current]; bestTarget = current;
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
"#####],
        after: r#####"            if (value > bestValue) {
                bestValue = value;
                bestCost = cost;
                bestStep = firstStep;
                bestTarget = current;
            }
        }
        if (current != AreaID && area->country == start->country) {
            const int value = AIStrategy::StrategicRouteValue(start->country, area, army) * 12 / (cost + 6);
            if (value > bestValue || (value == bestValue && value > 0 && cost < bestCost)) {
                bestValue = value; bestCost = cost; bestStep = firstStep; bestTarget = current;
            }
        }
        const bool expansion = area->armyCount == 0 && area->country != start->country &&
            !AIStrategy::IsFriendly(start->country, area) && army->basicAbilities->canOccupy &&
            CanCountryOccupyTerritory(start->country, area->country, IsDiplomacyAiControlled(start->country));
        if (current != AreaID && (AIStrategy::IsEnemy(start->country, area) || expansion)) {
            if (firstStep == current && area->armyCount > 0) continue;
            const int objective = AIStrategy::AreaObjectiveValue(start->country, area);
            int value = objective + (area->armyCount > 0 ? 260 : 20) +
                AIStrategy::StrategicRouteValue(start->country, area, army);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"            if (value > bestValue || (value == bestValue && cost < bestCost)) {
                bestValue = value;
                bestCost = cost;
                bestStep = firstStep[current];
                bestTarget = current;
            }
        }
        if (current != AreaID && area->armyCount > 0 && area->country != start->country) continue;
        for (int index = 0; index < g_Scene.GetNumAdjacentAreas(current); ++index) {
            const int next = g_Scene.GetAdjacentAreaID(current, index);
            if (next < 0 || next >= count) continue;
            const bool canMove = current == AreaID
                ? this->aiCheckMoveable(current, next, ArmyIndex, AreaID)
                : AIStrategy::CanPlanMoveTo(current, next, ArmyIndex, AreaID);
            const bool canAttack = !canMove && g_Scene.CheckAttackableFrom(AreaID, current, next, ArmyIndex);
            if (!canMove && !canAttack) continue;
            const int nextCost = cost + (canMove ? GetArmyTransitionMovementCost(army, current, next) : 1);
            if (visited[next] == generation && costs[next] <= nextCost) continue;
            visited[next] = generation;
            costs[next] = nextCost;
            firstStep[next] = current == AreaID ? next : firstStep[current];
            pending.push({nextCost, next});
        }
    }
    this->targetNodeType = std::min(9, bestValue / 60);
"#####],
        after: r#####"            if (value > bestValue || (value == bestValue && cost < bestCost)) {
                bestValue = value;
                bestCost = cost;
                bestStep = firstStep;
                bestTarget = current;
            }
        }
    }
    this->targetNodeType = std::min(9, bestValue / 60);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "AIPlanningCache.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    if (!g_Scene.CheckAdjacent(StartAreaID, TargetAreaID)) return false;
    CArea *armyArea = g_Scene.GetArea(ArmyAreaID);
    CArea *targetArea = g_Scene.GetArea(TargetAreaID);
"#####],
        after: r#####"}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    AIStrategy::WatchPlanningMovement(StartAreaID);
    AIStrategy::WatchPlanningMovement(TargetAreaID);
    AIStrategy::WatchPlanningMovement(ArmyAreaID);
    if (!g_Scene.CheckAdjacent(StartAreaID, TargetAreaID)) return false;
    CArea *armyArea = g_Scene.GetArea(ArmyAreaID);
    CArea *targetArea = g_Scene.GetArea(TargetAreaID);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"            const int cost = GetArmyTransitionMovementCost(army, areaId, operationStep);
            add(operationStep, AIStrategy::MoveValue(source, g_Scene.GetArea(operationStep), army, cost) + operationValue, false);
        }
        const auto reachable = GetAreaReachableMoves(areaId, armyIndex);
        for (const auto &move : reachable) {
            const int id = move.first, cost = move.second;
            CArea *target = g_Scene.GetArea(id);
"#####],
        after: r#####"            const int cost = GetArmyTransitionMovementCost(army, areaId, operationStep);
            add(operationStep, AIStrategy::MoveValue(source, g_Scene.GetArea(operationStep), army, cost) + operationValue, false);
        }
        const auto &reachable = AIStrategy::PlanningReachableMoves(areaId, armyIndex);
        for (const auto &move : reachable) {
            const int id = move.first, cost = move.second;
            CArea *target = g_Scene.GetArea(id);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"
bool IsRemoteDraft(ArmyDef *armyDef) {
    if (armyDef == nullptr || armyDef->IsTransport()) return false;
    return armyDef->id == ROCKET || armyDef->targetingMode == ARMY_TARGET_RANGE ||
           armyDef->UsesCombatRadius();
}

"#####],
        after: r#####"
bool IsRemoteDraft(ArmyDef *armyDef) {
    if (armyDef == nullptr || armyDef->IsTransport()) return false;
    return armyDef->attackClass == ARMY_ATTACK_ARTILLERY || armyDef->id == ROCKET || armyDef->targetingMode == ARMY_TARGET_RANGE ||
           armyDef->UsesCombatRadius();
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r#####"#include <unordered_set>
#include <utility>
#include "../FixedArmyMaintenance.h"

static std::unordered_set<ArmyDef*> g_instanceArmyDefs;
static std::unordered_map<const CArmy*, unsigned int> g_instanceArmyOverrideMasks;
"#####],
        after: r#####"#include <unordered_set>
#include <utility>
#include "../FixedArmyMaintenance.h"
#include "../ai/AIPlanningCache.h"

static std::unordered_set<ArmyDef*> g_instanceArmyDefs;
static std::unordered_map<const CArmy*, unsigned int> g_instanceArmyOverrideMasks;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r#####"}

void CArmy::AddStrength(int HP) {
    this->hp += HP;

    if ( this->hp >  this->GetMaxStrength()){
        this->hp = this->GetMaxStrength();
    }
}

void CArmy::Breakthrough() {

    this->morale = MORALE_HIGH;

"#####],
        after: r#####"}

void CArmy::AddStrength(int HP) {
    const int before = this->hp;
    this->hp += HP;

    if ( this->hp >  this->GetMaxStrength()){
        this->hp = this->GetMaxStrength();
    }
    if (this->hp != before) AIStrategy::PlanningArmyChanged(this);
}

void CArmy::Breakthrough() {
    AIStrategy::PlanningArmyChanged(this);

    this->morale = MORALE_HIGH;

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r#####"}

bool CArmy::LostStrength(int damage) {
    if (this->hp - damage < 0) {
        this->hp = 0;
    } else {
"#####],
        after: r#####"}

bool CArmy::LostStrength(int damage) {
    if (damage != 0) AIStrategy::PlanningArmyChanged(this);
    if (this->hp - damage < 0) {
        this->hp = 0;
    } else {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r#####"}

void CArmy::AddCard(ARMY_CARD CardID) {
    this->cards |= 1 << CardID;
}

void CArmy::RemoveCard(ARMY_CARD CardID) {
    this->cards &= ~(1 << CardID);
}

"#####],
        after: r#####"}

void CArmy::AddCard(ARMY_CARD CardID) {
    AIStrategy::PlanningAreaChanged(AIStrategy::PlanningArmyArea(this));
    this->cards |= 1 << CardID;
}

void CArmy::RemoveCard(ARMY_CARD CardID) {
    AIStrategy::PlanningAreaChanged(AIStrategy::PlanningArmyArea(this));
    this->cards &= ~(1 << CardID);
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp",
        before: &[r#####"#include "../AreaMovementCost.h"
#include "../MedalRules.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"

static void ApplyArmyUpgrades(CArmy *army, int count) {
"#####],
        after: r#####"#include "../AreaMovementCost.h"
#include "../MedalRules.h"
#include "../ConquestScenarioEvents.h"
#include "../ai/AIPlanningCache.h"
#include "../DiplomacySystem.h"

static void ApplyArmyUpgrades(CArmy *army, int count) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp",
        before: &[r#####"
void CCountry::postCardUsage(CardDef *cardDef) {
    if (!CanAffordGameplayCard(this, cardDef)) return;
    ChargeGameplayCard(this, cardDef);

    this->money -= this->GetCardPrice(cardDef);
"#####],
        after: r#####"
void CCountry::postCardUsage(CardDef *cardDef) {
    if (!CanAffordGameplayCard(this, cardDef)) return;
    AIStrategy::PlanningGoalsChanged();
    ChargeGameplayCard(this, cardDef);

    this->money -= this->GetCardPrice(cardDef);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"#include "easytech.h"
#include "../CountryDisplayName.h"
#include "../ai/AIPlans.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include "easytech.h"
#include "../CountryDisplayName.h"
#include "../ai/AIPlans.h"
#include "../ai/AIPlanningCache.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"        CountryAction stalledAction = g_aiTurnWatchdog.pendingAction;
        std::uint64_t currentState = CaptureAiActionState(Country, stalledAction);
        bool madeProgress = currentState != g_aiTurnWatchdog.stateBeforeAction;
        g_aiTurnWatchdog.pending = false;
        const bool modelAction = LlmActionFinished(madeProgress);
        if (!madeProgress && modelAction) return;
"#####],
        after: r#####"        CountryAction stalledAction = g_aiTurnWatchdog.pendingAction;
        std::uint64_t currentState = CaptureAiActionState(Country, stalledAction);
        bool madeProgress = currentState != g_aiTurnWatchdog.stateBeforeAction;
        const bool moved = stalledAction.actionType == CountryAction::MOVE_ACTION;
        AIStrategy::PlanningAreaChanged(stalledAction.startAreaId, moved);
        AIStrategy::PlanningAreaChanged(stalledAction.targetAreaId, moved);
        g_aiTurnWatchdog.pending = false;
        const bool modelAction = LlmActionFinished(madeProgress);
        if (!madeProgress && modelAction) return;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnBegin.cpp",
        before: &[r#####"
    this->AIAction = false;
    pCountry->TurnBegin();
    if (!IsLlmCountryEnabled(pCountry)) BuyGameplayAiBuilding(pCountry);
    ApplyConquestScenarioTurnEvents(pCountry);
    CheckConquestScenarioStateEvents();
    if (pCountry->ai) {
"#####],
        after: r#####"
    this->AIAction = false;
    pCountry->TurnBegin();
    // Local construction competes with recruitment and combat supplies in the AI budget.
    ApplyConquestScenarioTurnEvents(pCountry);
    CheckConquestScenarioStateEvents();
    if (pCountry->ai) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Signals.cpp",
        before: &[r#####"#include "Runtime.h"
#include "World.h"
#include "../NativeLog.h"
#include <cstring>

namespace conquest_events {
"#####],
        after: r#####"#include "Runtime.h"
#include "World.h"
#include "../NativeLog.h"
#include "../ai/AIPlanningCache.h"
#include <cstring>

namespace conquest_events {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Signals.cpp",
        before: &[r#####"}

void RememberConquestScenarioArmyArea(CArmy *army, int areaId) {
    if (IsScenarioEventsActive() && army != nullptr && areaId >= 0) {
        g_knownArmyAreas[army] = areaId;
    }
}

void NotifyConquestScenarioArmyAdded(CArmy *army, int areaId) {
    if (!IsScenarioEventsActive() || army == nullptr || areaId < 0) return;
    bool firstPlacement = g_knownArmyAreas.find(army) == g_knownArmyAreas.end();
    g_knownArmyAreas[army] = areaId;
"#####],
        after: r#####"}

void RememberConquestScenarioArmyArea(CArmy *army, int areaId) {
    AIStrategy::PlanningAreaChanged(areaId);
    if (IsScenarioEventsActive() && army != nullptr && areaId >= 0) {
        g_knownArmyAreas[army] = areaId;
    }
}

void NotifyConquestScenarioArmyAdded(CArmy *army, int areaId) {
    AIStrategy::PlanningArmyPlaced(army, areaId);
    if (!IsScenarioEventsActive() || army == nullptr || areaId < 0) return;
    bool firstPlacement = g_knownArmyAreas.find(army) == g_knownArmyAreas.end();
    g_knownArmyAreas[army] = areaId;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Signals.cpp",
        before: &[r#####"
void NotifyConquestScenarioTerritoryChanged(int areaId, CCountry *previousCountry,
                                            CCountry *currentCountry) {
    QueueConfiguredEventSignal("territoryChanged", currentCountry, areaId, previousCountry,
                               currentCountry, nullptr, nullptr, nullptr);
}

void NotifyConquestScenarioCountryDefeated(CCountry *country) {
    TrackIncidentDefeats();
    QueueConfiguredEventSignal("countryDefeated", country, -1, nullptr, country,
                               nullptr, nullptr, nullptr);
"#####],
        after: r#####"
void NotifyConquestScenarioTerritoryChanged(int areaId, CCountry *previousCountry,
                                            CCountry *currentCountry) {
    AIStrategy::PlanningAreaChanged(areaId);
    AIStrategy::PlanningGoalsChanged();
    QueueConfiguredEventSignal("territoryChanged", currentCountry, areaId, previousCountry,
                               currentCountry, nullptr, nullptr, nullptr);
}

void NotifyConquestScenarioCountryDefeated(CCountry *country) {
    AIStrategy::PlanningGoalsChanged();
    TrackIncidentDefeats();
    QueueConfiguredEventSignal("countryDefeated", country, -1, nullptr, country,
                               nullptr, nullptr, nullptr);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Signals.cpp",
        before: &[r#####"void NotifyConquestScenarioUnitLifecycle(const char *phase, CArmy *army, int areaId) {
    if (army == nullptr) return;
    const bool removed = phase != nullptr && std::strcmp(phase, "unitRemoved") == 0;
    if (!IsScenarioEventsActive()) {
        if (removed) g_knownArmyAreas.erase(army);
        return;
"#####],
        after: r#####"void NotifyConquestScenarioUnitLifecycle(const char *phase, CArmy *army, int areaId) {
    if (army == nullptr) return;
    const bool removed = phase != nullptr && std::strcmp(phase, "unitRemoved") == 0;
    if (removed) AIStrategy::PlanningArmyRemoved(army);
    if (!IsScenarioEventsActive()) {
        if (removed) g_knownArmyAreas.erase(army);
        return;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Signals.cpp",
        before: &[r#####"}

void NotifyConquestScenarioConstructionChanged(int areaId) {
    CArea *area = g_Scene.GetArea(areaId);
    QueueConfiguredEventSignal("constructionChanged", area != nullptr ? area->country : nullptr,
                               areaId, nullptr, nullptr, nullptr, nullptr, nullptr);
"#####],
        after: r#####"}

void NotifyConquestScenarioConstructionChanged(int areaId) {
    AIStrategy::PlanningAreaChanged(areaId);
    AIStrategy::PlanningGoalsChanged();
    CArea *area = g_Scene.GetArea(areaId);
    QueueConfiguredEventSignal("constructionChanged", area != nullptr ? area->country : nullptr,
                               areaId, nullptr, nullptr, nullptr, nullptr, nullptr);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Signals.cpp",
        before: &[r#####"void ConfiguredEventResolved(const ScenarioEventContext &context,
                                    const ScenarioEventDefinition &eventDef,
                                    const char *choiceId) {
    RecordEventHistory(context, eventDef, choiceId);
    QueueConfiguredEventSignal("eventResolved", context.country, -1, nullptr, nullptr,
                               eventDef.id, choiceId, nullptr);
"#####],
        after: r#####"void ConfiguredEventResolved(const ScenarioEventContext &context,
                                    const ScenarioEventDefinition &eventDef,
                                    const char *choiceId) {
    // Scripted effects can change arbitrary abilities, links or objectives.
    AIStrategy::InvalidatePlanningState();
    RecordEventHistory(context, eventDef, choiceId);
    QueueConfiguredEventSignal("eventResolved", context.country, -1, nullptr, nullptr,
                               eventDef.id, choiceId, nullptr);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[],
        after: r#####"#pragma once
#include <cstdint>
#include <map>
#include <set>
#include <utility>
#include <vector>

struct CArea;
struct CArmy;
struct CCountry;

namespace AIStrategy {
// Dependencies are attached to derived AI data, never to the engine's binary structs.
class PlanningDependency {
public:
    PlanningDependency() = default;
    ~PlanningDependency();
    PlanningDependency(const PlanningDependency &) = delete;
    PlanningDependency &operator=(const PlanningDependency &) = delete;
    bool Valid() const;
    void Clear();
private:
    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::set<int> keys;
    std::uint64_t epoch = 0;
    bool valid = false;
};

class PlanningReadScope {
public:
    explicit PlanningReadScope(PlanningDependency &dependency);
    ~PlanningReadScope();
    PlanningReadScope(const PlanningReadScope &) = delete;
    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
private:
    friend void WatchPlanningKey(int);
    PlanningDependency &dependency;
    PlanningReadScope *previous;
};

void BeginPlanningState(CCountry *country);
void ResetPlanningState();
void InvalidatePlanningState();
void PlanningAreaChanged(int area, bool movement = true);
void PlanningArmyChanged(CArmy *army);
void PlanningArmyPlaced(CArmy *army, int area);
void PlanningArmyRemoved(CArmy *army);
void PlanningGoalsChanged();
void WatchPlanningMovement(int area);
void WatchPlanningThreat(int area);
void PlanningThreatChanged(int area);
void WatchPlanningGoals();
void WatchPlanningBudget();
CArea *PlanningArea(int id);
int PlanningArmyArea(CArmy *army);
std::uint64_t PlanningEpoch();
const std::vector<int> &PlanningChangedAreas();
const std::map<CArmy *, int> &PlanningArmies();
std::vector<int> PlanningRadiusAreas(int position, float radius);
const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex);
struct RouteNode { int area, cost, first; };
const std::vector<RouteNode> &PlanningRoutes(int area, int armyIndex);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "easytech/WorldWrap.h"
#include "AIPlanningCache.h"
#include "AIStrategy.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
#include "../MapAreaSpatialIndex.h"
#include <algorithm>
#include <limits>
#include <tuple>
#include <list>
#include <queue>
#include <functional>

namespace AIStrategy {
namespace {
struct State {
    std::uint64_t epoch = 1, clock = 0;
    bool reindex = true;
    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    CCountry *country = nullptr;
    std::map<int, std::set<PlanningDependency *>> observers;
    std::set<int> pending;
    std::vector<int> changed;
    std::map<CArmy *, int> armies;
    std::vector<std::vector<CArmy *>> stationed;
    MapAreaSpatialIndex spatial;
    bool spatialReady = false;
};
State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = new State();
    return *state;
}
thread_local PlanningReadScope *reading = nullptr;
struct Reach {
    PlanningDependency dependency;
    std::vector<std::pair<int, int>> moves;
    int source = -1, movement = -1;
    std::uint64_t used = 0;
};
std::map<CArmy *, Reach> reachCache;
std::size_t reachCells = 0;
struct Route {
    PlanningDependency dependency;
    std::vector<RouteNode> nodes;
    int source = -1, movement = -1;
    std::list<CArmy *>::iterator age;
};
std::map<CArmy *, Route> routes;
std::list<CArmy *> routeAges;
std::size_t routeCells = 0;
void ClearRoutes() { routes.clear(); routeAges.clear(); routeCells = 0; }

void IndexArea(int id) {
    auto &state = Cache();
    if (id < 0 || id >= state.count) return;
    for (CArmy *army : state.stationed[id]) {
        auto found = state.armies.find(army);
        if (found != state.armies.end() && found->second == id) state.armies.erase(found);
    }
    state.stationed[id].clear();
    CArea *area = g_Scene.GetArea(id);
    if (!area || !area->info.enable) return;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (!army || army->hp <= 0) continue;
        state.armies[army] = id;
        state.stationed[id].push_back(army);
    }
}
}

void WatchPlanningKey(int key) {
    for (auto scope = reading; scope; scope = scope->previous) {
        if (scope->dependency.keys.insert(key).second)
            Cache().observers[key].insert(&scope->dependency);
    }
}
void InvalidatePlanningKey(int key) {
    auto found = Cache().observers.find(key);
    if (found != Cache().observers.end()) for (auto dependency : found->second) dependency->valid = false;
}
PlanningDependency::~PlanningDependency() { Clear(); }
void PlanningDependency::Clear() {
    auto &observers = Cache().observers;
    for (int key : keys) {
        auto found = observers.find(key);
        if (found == observers.end()) continue;
        found->second.erase(this);
        if (found->second.empty()) observers.erase(found);
    }
    keys.clear(); valid = false;
}
bool PlanningDependency::Valid() const {
    if (!valid || epoch != Cache().epoch) return false;
    // A cached child contributes its dependencies to a newly computed parent.
    if (reading) for (int key : keys) WatchPlanningKey(key);
    return true;
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value) : dependency(value), previous(reading) {
    dependency.Clear(); dependency.epoch = Cache().epoch; dependency.valid = true; reading = this;
}
PlanningReadScope::~PlanningReadScope() { reading = previous; }

std::uint64_t PlanningEpoch() { return Cache().epoch; }
void WatchPlanningMovement(int area) { if (area >= 0) WatchPlanningKey(area * 3); }
void WatchPlanningThreat(int area) { if (area >= 0) WatchPlanningKey(area * 3 + 2); }
void PlanningThreatChanged(int area) { if (area >= 0) InvalidatePlanningKey(area * 3 + 2); }
void WatchPlanningGoals() { WatchPlanningKey(-1); }
void WatchPlanningBudget() { WatchPlanningKey(-2); }
CArea *PlanningArea(int id) {
    if (id >= 0) { WatchPlanningKey(id * 3); WatchPlanningKey(id * 3 + 1); }
    return g_Scene.GetArea(id);
}
void PlanningAreaChanged(int area, bool movement) {
    if (area < 0) return;
    auto &state = Cache();
    if (state.reindex) return;
    state.pending.insert(area);
    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningGoalsChanged() { InvalidatePlanningKey(-1); }
int PlanningArmyArea(CArmy *army) {
    auto found = Cache().armies.find(army);
    return found == Cache().armies.end() ? -1 : found->second;
}
void PlanningArmyChanged(CArmy *army) { PlanningAreaChanged(PlanningArmyArea(army), false); }
void PlanningArmyPlaced(CArmy *army, int area) {
    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningGoalsChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) state.armies[army] = area;
    PlanningAreaChanged(area);
}
void PlanningArmyRemoved(CArmy *army) {
    PlanningAreaChanged(PlanningArmyArea(army));
    Cache().armies.erase(army);
    auto reach = reachCache.find(army);
    if (reach != reachCache.end()) { reachCells -= reach->second.moves.size(); reachCache.erase(reach); }
    auto route = routes.find(army);
    if (route != routes.end()) {
        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
    }
    PlanningGoalsChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; state.reindex = true; state.spatialReady = false;
    state.observers.clear(); state.pending.clear(); state.changed.clear();
    reachCache.clear(); reachCells = 0;
    ClearRoutes();
}
void ResetPlanningState() {
    InvalidatePlanningState();
    auto &state = Cache();
    state.country = nullptr; state.count = -1; state.round = -1;
    state.armies.clear(); state.stationed.clear();
}
void BeginPlanningState(CCountry *country) {
    MAP_TIMING_SCOPE("ai-delta");
    auto &state = Cache();
    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
    if (state.country != country || state.round != round) {
        ++state.epoch;
        reachCache.clear(); reachCells = 0;
        ClearRoutes();
    }
    state.country = country; state.round = round; state.diplomacy = diplomacy; state.count = count;
    if (state.reindex) {
        state.armies.clear(); state.stationed.assign(count, {});
        for (int id = 0; id < count; ++id) IndexArea(id);
        state.reindex = false;
    }
    state.changed.assign(state.pending.begin(), state.pending.end());
    for (int id : state.changed) IndexArea(id);
    state.pending.clear();
    if (country && (state.money != country->money || state.industry != country->industry || state.tech != country->tech)) {
        InvalidatePlanningKey(-2);
        if (state.tech != country->tech) { ++state.epoch; reachCache.clear(); reachCells = 0; }
        state.money = country->money; state.industry = country->industry; state.tech = country->tech;
    }
}
const std::vector<int> &PlanningChangedAreas() { return Cache().changed; }
const std::map<CArmy *, int> &PlanningArmies() { return Cache().armies; }

std::vector<int> PlanningRadiusAreas(int position, float radius) {
    auto &state = Cache();
    CArea *source = g_Scene.GetArea(position);
    if (!source || radius <= 0) return {};
    const float width = g_Scene.camera.mapSize[0];
    if (!state.spatialReady) {
        std::vector<MapAreaSpatialIndex::Entry> points;
        points.reserve(g_Scene.GetNumAreas());
        for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
            CArea *area = g_Scene.GetArea(id);
            if (!area) continue;
            const float x = WorldWrap::Coordinate(area->info.armyPos[0], 0, width), y = area->info.armyPos[1];
            points.push_back({{x, y, x, y}, id});
        }
        state.spatial.BuildEntries(points); state.spatialReady = true;
    }
    const float x = WorldWrap::Coordinate(source->info.armyPos[0], 0, width), y = source->info.armyPos[1];
    // Runtime distance truncates squared coordinates to an integer before sqrt.
    const float bounds = radius + 1;
    std::vector<int> result;
    state.spatial.Query({x - bounds, y - bounds, x + bounds, y + bounds}, result);
    if (WorldWrap::IsValid(width)) for (int shift : {-1, 1})
        state.spatial.Query({x + shift * width - bounds, y - bounds, x + shift * width + bounds, y + bounds}, result);
    std::sort(result.begin(), result.end()); result.erase(std::unique(result.begin(), result.end()), result.end());
    result.erase(std::remove_if(result.begin(), result.end(), [&](int id) {
        const float distance = g_Scene.GetTwoAreasDistance(position, id);
        return distance <= 0 || distance >= radius;
    }), result.end());
    return result;
}

const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex) {
    static const std::vector<std::pair<int, int>> empty;
    CArea *source = g_Scene.GetArea(area);
    CArmy *army = source ? source->GetArmy(armyIndex) : nullptr;
    if (!army || !army->active || army->movement <= 0) return empty;
    auto found = reachCache.find(army);
    if (found == reachCache.end()) {
        while (!reachCache.empty() && (reachCache.size() >= 512 || reachCells >= 262144)) {
            auto oldest = std::min_element(reachCache.begin(), reachCache.end(), [](const std::pair<CArmy *const, Reach> &a, const std::pair<CArmy *const, Reach> &b) {
                return a.second.used < b.second.used;
            });
            reachCells -= oldest->second.moves.size(); reachCache.erase(oldest);
        }
        found = reachCache.emplace(std::piecewise_construct, std::forward_as_tuple(army), std::tuple<>()).first;
    }
    Reach &cached = found->second;
    cached.used = ++Cache().clock;
    if (cached.source == area && cached.movement == army->movement && cached.dependency.Valid()) return cached.moves;
    PlanningReadScope scope(cached.dependency);
    PlanningArea(area);
    reachCells -= cached.moves.size();
    cached.moves = GetAreaReachableMoves(area, armyIndex);
    reachCells += cached.moves.size();
    cached.source = area; cached.movement = army->movement;
    return cached.moves;
}

const std::vector<RouteNode> &PlanningRoutes(int sourceId, int armyIndex) {
    static const std::vector<RouteNode> empty;
    CArea *source = g_Scene.GetArea(sourceId);
    CArmy *army = source ? source->GetArmy(armyIndex) : nullptr;
    if (!army || !army->active || army->movement <= 0) return empty;
    auto found = routes.find(army);
    if (found == routes.end()) {
        while (!routeAges.empty() && (routes.size() >= 512 || routeCells >= 262144)) {
            auto old = routes.find(routeAges.front()); routeCells -= old->second.nodes.size();
            routes.erase(old); routeAges.pop_front();
        }
        found = routes.emplace(std::piecewise_construct, std::forward_as_tuple(army), std::tuple<>()).first;
        routeAges.push_back(army); found->second.age = --routeAges.end();
    } else routeAges.splice(routeAges.end(), routeAges, found->second.age);
    auto &cached = found->second;
    if (cached.source == sourceId && cached.movement == army->movement && cached.dependency.Valid()) return cached.nodes;
    PlanningReadScope scope(cached.dependency);
    routeCells -= cached.nodes.size(); cached.nodes.clear(); WatchPlanningMovement(sourceId);
    cached.source = sourceId; cached.movement = army->movement;
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> costs, first;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    costs.resize(count); first.resize(count); visited.resize(count, 0);
    if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
    using Node = std::pair<int, int>;
    std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
    costs[sourceId] = 0; first[sourceId] = -1; visited[sourceId] = generation; pending.emplace(0, sourceId);
    while (!pending.empty()) {
        const auto node = pending.top(); pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        CArea *area = g_Scene.GetArea(current); WatchPlanningMovement(current);
        if (!area || !area->info.enable) continue;
        cached.nodes.push_back({current, cost, first[current]});
        if (current != sourceId && area->armyCount > 0 && area->country != source->country) continue;
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i); WatchPlanningMovement(next);
            if (next < 0 || next >= count) continue;
            const bool move = current == sourceId ? CActionAssist::Instance()->aiCheckMoveable(current, next, armyIndex, sourceId) :
                CanPlanMoveTo(current, next, armyIndex, sourceId);
            const bool attack = !move && g_Scene.CheckAttackableFrom(sourceId, current, next, armyIndex);
            if (!move && !attack) continue;
            const int total = cost + (move ? GetArmyTransitionMovementCost(army, current, next) : 1);
            if (visited[next] == generation && costs[next] <= total) continue;
            visited[next] = generation; costs[next] = total; first[next] = current == sourceId ? next : first[current];
            pending.emplace(total, next);
        }
    }
    routeCells += cached.nodes.size();
    return cached.nodes;
}
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICombatOdds.h",
        before: &[],
        after: r#####"#pragma once
namespace AIStrategy {
struct DamageOdds {
    int mean = 0, minimum = 0, safe = 0, upper = 0;
    double lethalLower = 0, lethalUpper = 0;
};
DamageOdds PredictDiceDamage(int minimum, int maximum, int dice, int extra,
                            int defense, int targetDice, float multiplier, int targetHp,
                            bool minimumOne = true, float postMultiplier = 1.0f);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICombatOdds.cpp",
        before: &[],
        after: r#####"#include "AICombatOdds.h"
#include <algorithm>
#include <cmath>
#include <map>
#include <tuple>
#include <vector>

namespace AIStrategy {
namespace {
struct Distribution { std::vector<double> cumulative; int low = 0, high = 0; unsigned long long used = 0; };
std::map<std::pair<int, int>, Distribution> distributions;
unsigned long long clock = 0;
const Distribution &DiceDistribution(int span, int dice) {
    const auto key = std::make_pair(span, dice);
    auto found = distributions.find(key);
    if (found != distributions.end()) { found->second.used = ++clock; return found->second; }
    if (distributions.size() >= 128) {
        auto oldest = std::min_element(distributions.begin(), distributions.end(),
            [](const std::pair<const std::pair<int, int>, Distribution> &a,
               const std::pair<const std::pair<int, int>, Distribution> &b) { return a.second.used < b.second.used; });
        distributions.erase(oldest);
    }
    std::vector<double> probability(1, 1.0);
    for (int die = 0; die < dice; ++die) {
        std::vector<double> next(probability.size() + span - 1);
        double window = 0;
        for (std::size_t i = 0; i < next.size(); ++i) {
            if (i < probability.size()) window += probability[i];
            if (i >= static_cast<std::size_t>(span) && i - span < probability.size()) window -= probability[i - span];
            next[i] = std::max(0.0, window / span);
        }
        probability.swap(next);
    }
    Distribution result; result.used = ++clock;
    double sum = 0;
    for (double p : probability) { sum += p; result.cumulative.push_back(std::min(1.0, sum)); }
    result.cumulative.back() = 1.0;
    result.low = std::upper_bound(result.cumulative.begin(), result.cumulative.end(), 0.10) - result.cumulative.begin();
    result.high = std::lower_bound(result.cumulative.begin(), result.cumulative.end(), 0.90) - result.cumulative.begin();
    return distributions.emplace(key, std::move(result)).first->second;
}
}

DamageOdds PredictDiceDamage(int minimum, int maximum, int dice, int extra,
                            int defense, int targetDice, float multiplier, int targetHp,
                            bool minimumOne, float postMultiplier) {
    minimum = std::max(0, minimum); maximum = std::max(minimum, maximum);
    dice = std::max(1, std::min(5, dice));
    const long long base = static_cast<long long>(minimum) * dice;
    const long long top = static_cast<long long>(maximum) * dice;
    const long long adjustment = static_cast<long long>(extra) * dice - static_cast<long long>(defense) * targetDice;
    auto damage = [&](double roll) {
        const float scaled = static_cast<float>(roll + adjustment) * multiplier;
        const int primary = static_cast<int>(std::max(minimumOne ? 1.0 : 0.0, std::min(2147483647.0, static_cast<double>(scaled))));
        return static_cast<int>(std::min(2147483647.0, primary * static_cast<double>(postMultiplier)));
    };
    DamageOdds result;
    result.minimum = damage(base);
    result.mean = damage((base + top) * 0.5);
    if (maximum - minimum < 256) {
        const auto &distribution = DiceDistribution(maximum - minimum + 1, dice);
        result.safe = damage(base + distribution.low); result.upper = damage(base + distribution.high);
        long long left = base, right = top + 1;
        while (left < right) {
            const long long middle = left + (right - left) / 2;
            if (damage(middle) >= targetHp) right = middle; else left = middle + 1;
        }
        const double chance = left <= base ? 1.0 : left > top ? 0.0 :
            1.0 - distribution.cumulative[static_cast<std::size_t>(left - base - 1)];
        result.lethalLower = result.lethalUpper = std::max(0.0, std::min(1.0, chance));
    } else {
        // Large MOD dice use bounded work and Cantelli bounds, without sampling game RNG.
        const double span = maximum - minimum + 1.0;
        const double variance = dice * (span * span - 1.0) / 12.0;
        const double mean = (base + top) * 0.5;
        result.safe = damage(std::max<double>(base, mean - 3.0 * std::sqrt(variance)));
        result.upper = damage(std::min<double>(top, mean + 3.0 * std::sqrt(variance)));
        if (result.minimum >= targetHp) result.lethalLower = result.lethalUpper = 1;
        else if (damage(top) < targetHp) result.lethalLower = result.lethalUpper = 0;
        else {
            long long left = base, right = top;
            while (left < right) { const long long mid = left + (right - left) / 2; if (damage(mid) >= targetHp) right = mid; else left = mid + 1; }
            const double delta = mean - left;
            result.lethalLower = delta > 0 ? delta * delta / (variance + delta * delta) : 0;
            result.lethalUpper = delta < 0 ? variance / (variance + delta * delta) : 1;
        }
    }
    return result;
}
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.h",
        before: &[],
        after: r#####"#pragma once
struct CCountry;
struct ActionNode;
namespace AIStrategy {
bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
bool ChooseEconomicAction(CCountry *country, ActionNode &action);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "AICardPlanning.h"
#include "AIPlanningCache.h"
#include "AICombatOdds.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../GameplayRules.h"
#include "../MedalRules.h"
#include "../ArmyTraits.h"
#include "../NativeAdjacency.h"
#include <algorithm>
#include <cmath>
#include <set>

namespace AIStrategy {
namespace {
int Cost(CCountry *country, CardDef *card, int area) {
    int money = country->GetCardPrice(card), industry = country->GetCardIndustry(card);
    if (IsGameplayConstructionCard(card)) {
        money = GameplayConstructionPrice(country, card, area, false);
        industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        money = GameplayBuildingPrice(card, area, false); industry = GameplayBuildingPrice(card, area, true);
    }
    const int industrialWeight = country->industry < country->money / 2 ? 3 : 2;
    return static_cast<int>(std::max(0LL, std::min(1000000LL, money + industry * static_cast<long long>(industrialWeight))));
}
bool Ready(CCountry *country, CardDef *card, int area, int index = -1, bool emergency = false, bool purchaseReady = false) {
    if (!card || (!purchaseReady && !country->CanBuyCard(card))) return false;
    if (index >= 0 ? !country->CheckCardTargetArmy(card, area, index) : !country->CheckCardTargetArea(card, area)) return false;
    CardDef price = *card;
    if (IsGameplayConstructionCard(card)) {
        price.price = GameplayConstructionPrice(country, card, area, false);
        price.industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        price.price = GameplayBuildingPrice(card, area, false); price.industry = GameplayBuildingPrice(card, area, true);
    }
    return CanAffordCardWithReserve(country, &price, emergency);
}
void SetCard(ActionNode &action, CardDef *card, int area, int index = 0) {
    action.actionType = ActionNode::CARD_NODE; action.cardId = card->id;
    action.startAreaId = action.targetAreaId = area; action.armyIndex = index; action.x1888 = 0;
}
int DamageWorth(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false) {
    if (!target || target->armyCount == 0 || !Ready(country, card, target->id, -1, false, purchaseReady)) return 0;
    int value = 0;
    if (card->id == NUCLEAR_BOMB_CARD) {
        for (int i = 0; i < target->armyCount; ++i) value += UnitStrategicValue(target->GetArmy(i)) + VictoryAttackValue(target->GetArmy(i));
        value += CapturedThreatRelief(country, target->id);
        value -= static_cast<int>(std::min(2000LL, (std::max(0, target->GetRealTax()) + 2LL * std::max(0, target->GetIndustry())) * 6));
    } else {
        const bool bomber = card->id == BOMBER_CARD;
        ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(bomber ? BOMBER_ARMY : AIRSTRIKE_ARMY, country->name);
        if (!ability) return 0;
        const int extra = GetMedalLevelRule(AIR_FORCE_MEDAL, country->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const auto hit = PredictDiceDamage(ability->minAttack + extra, ability->maxAttack + extra, 1, 0, 0, 0,
            target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
            target->GetArmy(0)->hp, false);
        for (int i = 0; i < (bomber ? target->armyCount : 1); ++i) {
            CArmy *victim = target->GetArmy(i);
            const float falloff = bomber ? std::max(0.0f, 1.0f - i / 5.0f) : 1.0f;
            const int damage = static_cast<int>(hit.mean * falloff * GetArmyWaterAttackMultiplier(ability, victim->basicAbilities, target));
            value += DamageWorth(victim, damage);
            if (i == 0) value += static_cast<int>(VictoryAttackValue(victim) * hit.lethalLower);
        }
    }
    return value * 3 - Cost(country, card, target->id);
}

int RecruitmentValue(CCountry *country, CArea *area, CardDef *card) {
    ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId, country->name);
    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = OffensiveRecruitmentNeed(country, area->id);
    const bool protection = HasThreatenedRemote(country, area);
    const int need = defense + offense + (protection ? 120 : 0);
    if (need <= 0) return 0;
    const bool support = ability->attackClass == ARMY_ATTACK_ARTILLERY || ability->attackClass == ARMY_ATTACK_ROCKET ||
        ability->targetingMode == ARMY_TARGET_RANGE || ability->UsesCombatRadius();
    double matchup = 1.0; int enemies = 0;
    for (int id : GetIncomingAdjacentAreaIDs(&g_Scene, area->id)) {
        CArea *enemy = g_Scene.GetArea(id);
        if (!IsIncomingEnemy(country, enemy)) continue;
        for (int i = 0; i < enemy->armyCount; ++i) {
            CArmy *opponent = enemy->GetArmy(i);
            if (!opponent || !opponent->basicAbilities) continue;
            matchup += GetArmyMatchupDamageMultiplier(ability, opponent->basicAbilities) /
                std::max(0.1f, GetArmyMatchupDamageMultiplier(opponent->basicAbilities, ability));
            if (!opponent->basicAbilities->CanCounter(ability->attackClass)) matchup += 0.3;
            ++enemies;
        }
    }
    matchup = std::max(0.25, std::min(3.0, matchup / (enemies + 1)));
    const double fire = (ability->minAttack + ability->maxAttack) * 2.5 * ability->attackMultiplier;
    const double power = ability->hp / std::max(0.1f, ability->receivedDamageMultiplier) + fire * 4 * matchup;
    int capturers = 0, screens = 0, guns = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *unit = area->GetArmy(i);
        if (unit->basicAbilities->canOccupy) ++capturers;
        if (IsRemote(unit)) ++guns; else if (!unit->IsTransport()) ++screens;
    }
    int value = static_cast<int>(std::min<double>(need, power) * 900 / (80 + Cost(country, card, area->id)));
    value += DefensePriority(country, area->id) * static_cast<int>(std::min<double>(need, power)) / std::max(1, need);
    if (offense > 0 && capturers == 0) value += ability->canOccupy ? 180 : -180;
    if (protection && screens == 0) value += support || !ability->canOccupy ? -600 : 350;
    if (support && guns >= screens + 1) value -= 250;
    if (offense > defense) value += std::min(120, ability->movement * 30);
    return value;
}
}

bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &action) {
    if (attack.actionType != ActionNode::ATTACK_NODE) return false;
    CArea *source = g_Scene.GetArea(attack.startAreaId), *target = g_Scene.GetArea(attack.targetAreaId);
    CArmy *army = source ? source->GetArmy(attack.armyIndex) : nullptr;
    CArmy *defender = target ? target->GetArmy(0) : nullptr;
    if (!army || !defender || army->IsTransport()) return false;
    const auto before = ForecastCombat(source, source, army, target, defender, army->hp, defender->hp);
    int best = 40;
    CardDef *commander = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, country);
    if (Ready(country, commander, source->id, attack.armyIndex)) {
        const auto current = GetArmyAbility(army->level);
        const auto officer = GetCommanderAbility(country->GetCommanderLevel());
        const int bonus = std::max(0, officer->armyAbility.attack - current->attack) +
            std::max(0, officer->armyAbility.defence - current->defence);
        int value = bonus * army->GetNumDices() * 12 + std::min(army->GetMaxStrength() - army->hp, officer->armyAbility.instantRecovery) * 3;
        value -= Cost(country, commander, source->id);
        if (value > best) { best = value; SetCard(action, commander, source->id, attack.armyIndex); }
    }
    for (CARD_ID id : {ASSAULT_ART_CARD, DEFEND_ART_CARD}) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (!Ready(country, card, source->id, attack.armyIndex, id == DEFEND_ART_CARD)) continue;
        const auto after = ForecastCombat(source, source, army, target, defender, army->hp, defender->hp,
            id == ASSAULT_ART_CARD ? 1 : 0, id == DEFEND_ART_CARD ? 1 : 0);
        int value = (DamageWorth(defender, after.damage) - DamageWorth(defender, before.damage)) * 4 +
            (DamageWorth(army, before.counter) - DamageWorth(army, after.counter)) * 4;
        value += static_cast<int>((after.killChance - before.killChance) * (240 + VictoryAttackValue(defender)));
        value += static_cast<int>((before.deathChance - after.deathChance) * (300 + UnitStrategicValue(army)));
        value -= Cost(country, card, source->id);
        if (value > best) { best = value; SetCard(action, card, source->id, attack.armyIndex); }
    }
    CardDef *supply = CObjectDef::Instance()->GetCardDef(SUPPLY_LINE_CARD, country);
    if ((before.deathChance > 0.10 || IsLowHealth(army, 0.5f)) && Ready(country, supply, source->id, -1, true)) {
        int missing = 0;
        for (int i = 0; i < source->armyCount; ++i) {
            CArmy *unit = source->GetArmy(i);
            missing += UnitStrategicValue(unit) * std::max(0, unit->GetMaxStrength() - unit->hp) / std::max(1, unit->GetMaxStrength());
        }
        const int value = missing * 3 - Cost(country, supply, source->id);
        if (value > best) { best = value; SetCard(action, supply, source->id); }
    }
    for (CARD_ID id : {AIR_STRIKE_CARD, BOMBER_CARD, NUCLEAR_BOMB_CARD}) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        int value = AirValue(country, target, card);
        if (before.killChance >= 0.90 && before.deathChance <= 0.05 && target->armyCount == 1) value -= 400;
        if (value > best) { best = value; SetCard(action, card, target->id); }
    }
    return best > 40;
}

bool ChooseEconomicAction(CCountry *country, ActionNode &action) {
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
    int best = 20;
    for (CARD_ID id : ids) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (!card || !country->CanBuyCard(card)) continue;
        if (id == RESEARCH_CARD && card->type == STRATEGY_TYPE_CARD) {
            if (!HasDefenseEmergency(country) && CanAffordCardWithReserve(country, card, false)) {
                const int value = 500 / std::max(1, country->tech) - Cost(country, card, -1) / 3;
                if (value > best) { best = value; SetCard(action, card, -1); }
            }
            continue;
        }
        if (card->type == AIR_FORCE_TYPE_CARD && (id == AIR_STRIKE_CARD || id == BOMBER_CARD || id == NUCLEAR_BOMB_CARD)) {
            std::set<int> enemies;
            for (const auto &entry : PlanningArmies()) if (IsEnemy(country, g_Scene.GetArea(entry.second))) enemies.insert(entry.second);
            for (int area : enemies) {
                const int value = AirValue(country, g_Scene.GetArea(area), card, true);
                if (value > best) { best = value; SetCard(action, card, area); }
            }
            continue;
        }
        if (id == AIRBORNE_FORCE_CARD && card->type == AIR_FORCE_TYPE_CARD) {
            std::set<int> targets;
            for (int area : country->areaIdList) {
                CArea *airport = g_Scene.GetArea(area);
                if (!airport || airport->info.constructionType != AIRPORT) continue;
                for (int target : PlanningRadiusAreas(area, country->AirstrikeRadius())) targets.insert(target);
            }
            for (int id : targets) {
                CArea *target = g_Scene.GetArea(id);
                if (target->country == country || !Ready(country, card, id, -1, false, true)) continue;
                ArmyDef *infantry = CObjectDef::Instance()->GetArmyDef(INFANTRY, country->name);
                if (!infantry || FutureEnemyPower(country, id) > infantry->hp * 2) continue;
                const int value = AreaObjectiveValue(country, target) - Cost(country, card, id);
                if (value > best) { best = value; SetCard(action, card, id); }
            }
            continue;
        }
        for (int areaId : country->areaIdList) {
            CArea *area = g_Scene.GetArea(areaId);
            if (!area || !area->info.enable || area->country != country) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD || id == COMMANDER_CARD || id == CARRIER_CARD)) {
                for (int index = 0; index < area->armyCount; ++index) {
                    CArmy *army = area->GetArmy(index);
                    if (!Ready(country, card, areaId, index, id == DEFEND_ART_CARD, true)) continue;
                    const int opportunity = UnitBattleOpportunity(army), threat = ExpectedEnemyPower(country, areaId);
                    int value = 0;
                    if (id == COMMANDER_CARD && opportunity > 0) value = std::min(600, opportunity / 3) + UnitStrategicValue(army) / 3;
                    if (id == DEFEND_ART_CARD && threat > 0) value = std::min(240, threat / 3) + army->GetNumDices() * 12;
                    if (id == ASSAULT_ART_CARD && opportunity > 0) value = army->GetNumDices() * 20 + std::min(180, opportunity / 6);
                    if (id == CARRIER_CARD && opportunity == 0 && army->basicAbilities->canOccupy && !army->basicAbilities->CanSailWithoutTransport()) {
                        for (int n = 0; n < g_Scene.GetNumAdjacentAreas(areaId); ++n)
                            if (g_Scene.GetAdjacentArea(areaId, n)->info.sea) value = 90;
                    }
                    value -= Cost(country, card, areaId);
                    if (value > best) { best = value; SetCard(action, card, areaId, index); }
                }
                continue;
            }
            const bool emergency = DefenseNeed(country, areaId) > 0;
            if (!Ready(country, card, areaId, -1, emergency, true)) continue;
            int value = 0;
            if (card->type == ARMY_TYPE_CARD || card->type == NAVY_TYPE_CARD) value = RecruitmentValue(country, area, card);
            else if (IsGameplayBuildingCard(card)) value = 160 + EconomicAreaValue(areaId) / 4 - Cost(country, card, areaId) / 2;
            else if (id == CITY_CARD || id == INDUSTRY_CARD) {
                const bool industry = id == INDUSTRY_CARD;
                const int level = industry ? area->GetIndustryLevel() : area->GetCityLevel();
                const int delta = GameplayConstructionIncome(industry, level + 1) - GameplayConstructionIncome(industry, level);
                value = delta * (industry && country->industry < country->money / 2 ? 18 : 12) - Cost(country, card, areaId);
                if (OffensiveRecruitmentNeed(country, areaId) > 0) value += 120;
            } else if (id == AIRPORT_CARD) {
                for (const auto &entry : PlanningArmies()) {
                    CArea *enemy = g_Scene.GetArea(entry.second);
                    if (IsEnemy(country, enemy) && g_Scene.GetTwoAreasDistance(areaId, enemy->id) < country->AirstrikeRadius()) value += 20;
                }
                value = std::min(250, value) - Cost(country, card, areaId);
            } else if (id >= LAND_FORT_CARD && id <= RADAR_CARD) {
                int direct = 0, artillery = 0, air = 0, rocket = 0;
                for (int enemyId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
                    CArea *enemy = g_Scene.GetArea(enemyId);
                    if (!IsIncomingEnemy(country, enemy)) continue;
                    for (int i = 0; i < enemy->armyCount; ++i) {
                        CArmy *army = enemy->GetArmy(i);
                        if (army->IsAirForce() || army->basicAbilities->UsesAirstrikeAttack()) ++air;
                        else if (army->basicAbilities->attackClass == ARMY_ATTACK_ARTILLERY) ++artillery;
                        else if (army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET) ++rocket;
                        else ++direct;
                    }
                }
                value = area->armyCount == 0 ? 0 : id == ANTIAIRCRAFT_CARD ? air * 150 : id == RADAR_CARD ? rocket * 120 + air * 80 :
                    id == LAND_FORT_CARD ? artillery * 100 + direct * 40 : direct * 70;
                value -= Cost(country, card, areaId);
            } else if (id == SUPPLY_LINE_CARD && ExpectedEnemyPower(country, areaId) > 0) {
                for (int i = 0; i < area->armyCount; ++i) {
                    CArmy *army = area->GetArmy(i);
                    value += UnitStrategicValue(army) * std::max(0, army->GetMaxStrength() - army->hp) / std::max(1, army->GetMaxStrength());
                }
                value = value * 3 - Cost(country, card, areaId);
            } else if (id == ACE_FORCES_CARD && area->armyCount > 0 && UnitBattleOpportunity(area->GetArmy(0)) > 0)
                value = UnitStrategicValue(area->GetArmy(0)) / 2 - Cost(country, card, areaId);
            if (value > best) { best = value; SetCard(action, card, areaId); }
        }
    }
    return best > 20;
}
}
"#####,
    },
];
