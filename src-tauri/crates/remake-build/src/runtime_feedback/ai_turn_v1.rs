use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/AreaMovementCost.h",
        before: &[r#####"#pragma once
#include <vector>

int GetAreaEntryMovementCost(int areaId);
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId);
int GetAreaPathMovementCost(const std::vector<int>& path);
struct CArea;
"#####],
        after: r#####"#pragma once
#include <vector>
#include <utility>

int GetAreaEntryMovementCost(int areaId);
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId);
int GetAreaPathMovementCost(const std::vector<int>& path);
struct CArea;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AreaMovementCost.h",
        before: &[r#####"bool HasAreaDefenseBonus(const CArea *area);

int GetAreaOccupiedUnitCount(const CArea *area);
bool AreaHasUnitSpace(const CArea *area, int incomingCount = 1);
std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex);
"#####],
        after: r#####"bool HasAreaDefenseBonus(const CArea *area);

int GetAreaOccupiedUnitCount(const CArea *area);
bool AreaHasUnitSpace(const CArea *area, int incomingCount = 1);
std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex);
std::vector<std::pair<int, int>> GetAreaReachableMoves(int startAreaId, int armyIndex);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r#####"    ~PlanningScope();
    PlanningScope(const PlanningScope &) = delete;
    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);

bool IsRemote(const CArmy *army);
bool IsAirCombat(const CArmy *army);
bool IsFighter(const CArmy *army);
bool IsAttackAircraft(const CArmy *army);
"#####],
        after: r#####"    ~PlanningScope();
    PlanningScope(const PlanningScope &) = delete;
    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);
bool HasStrategicTargets(CCountry *country);

bool IsRemote(const CArmy *army);
bool IsAirCombat(const CArmy *army);
bool IsFighter(const CArmy *army);
bool IsAttackAircraft(const CArmy *army);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "../UnitMaintenance.h"
#include "../GameplayRules.h"
#include "../AreaMovementCost.h"
#include "../MedalRules.h"
#include "../ConquestScenarioEvents.h"
#include <map>

#include <algorithm>
#include <cctype>
#include <climits>
"#####],
        after: r#####"#include "../UnitMaintenance.h"
#include "../GameplayRules.h"
#include "../AreaMovementCost.h"
#include "../MedalRules.h"
#include "../ConquestScenarioEvents.h"
#include "../MapPerformance.h"
#include <map>

#include <algorithm>
#include <cctype>
#include <climits>
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"
using AttackCandidateKey = std::tuple<int, int, int>;
std::set<AttackCandidateKey> g_attackCandidateMarks;
int g_planningDepth = 0;
std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;

int PlanningMaintenanceCost(CCountry *country, bool industry) {
    if (g_planningDepth == 0) return GetCountryUnitMaintenanceCost(country, industry);
    const auto key = std::make_pair(country, industry);
    auto found = g_planningMaintenance.find(key);
"#####],
        after: r#####"
using AttackCandidateKey = std::tuple<int, int, int>;
std::set<AttackCandidateKey> g_attackCandidateMarks;
int g_planningDepth = 0;
std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
std::map<std::pair<CCountry *, bool>, int> g_planningIncome;
std::map<CCountry *, bool> g_planningHoard;

struct PlanningTargets {
    bool strategic = false;
    bool attackable = false;
};
std::map<CCountry *, PlanningTargets> g_planningTargets;

PlanningTargets GetPlanningTargets(CCountry *country) {
    if (g_planningDepth > 0) {
        auto found = g_planningTargets.find(country);
        if (found != g_planningTargets.end()) return found->second;
    }
    PlanningTargets result;
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || !area->info.enable) continue;
        result.strategic = result.strategic || AIStrategy::IsEnemy(country, area);
        if (!result.attackable && area->armyCount > 0)
            result.attackable = CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(area),
                                                        IsDiplomacyAiControlled(country));
        if (result.strategic && result.attackable) break;
    }
    if (g_planningDepth > 0) g_planningTargets.emplace(country, result);
    return result;
}

int PlanningIncome(CCountry *country, bool industry) {
    const auto key = std::make_pair(country, industry);
    if (g_planningDepth > 0) {
        auto found = g_planningIncome.find(key);
        if (found != g_planningIncome.end()) return found->second;
    }
    const int value = industry ? country->GetIndustrys() : country->GetTaxes();
    if (g_planningDepth > 0) g_planningIncome.emplace(key, value);
    return value;
}

int PlanningMaintenanceCost(CCountry *country, bool industry) {
    if (g_planningDepth == 0) return GetCountryUnitMaintenanceCost(country, industry);
    const auto key = std::make_pair(country, industry);
    auto found = g_planningMaintenance.find(key);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"
}

namespace AIStrategy {
PlanningScope::PlanningScope() {
    if (g_planningDepth++ == 0) g_planningMaintenance.clear();
}

PlanningScope::~PlanningScope() {
    if (--g_planningDepth == 0) g_planningMaintenance.clear();
}

bool IsRemote(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
"#####],
        after: r#####"
}

namespace AIStrategy {
PlanningScope::PlanningScope() {
    if (g_planningDepth++ == 0) {
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
    }
}

PlanningScope::~PlanningScope() {
    if (--g_planningDepth == 0) {
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
    }
}

bool HasStrategicTargets(CCountry *country) {
    const PlanningTargets targets = GetPlanningTargets(country);
    return targets.strategic || targets.attackable;
}

bool IsRemote(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

static bool IsEmergencyResourceState(CCountry *country) {
    if (country == nullptr) return false;

    long long moneyNet = static_cast<long long>(country->GetTaxes()) -
                         PlanningMaintenanceCost(country, false);
    long long industryNet = static_cast<long long>(country->GetIndustrys()) -
                             PlanningMaintenanceCost(country, true);
    return moneyNet < 0 || industryNet < 0;
}

static bool ShouldHoardForAmbush(CCountry *country) {
    if (country == nullptr) return false;
    int threatenedAreas = 0;
    int superiorAreas = 0;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->armyCount <= 0) continue;
"#####],
        after: r#####"}

static bool IsEmergencyResourceState(CCountry *country) {
    if (country == nullptr) return false;

    long long moneyNet = static_cast<long long>(PlanningIncome(country, false)) -
                         PlanningMaintenanceCost(country, false);
    long long industryNet = static_cast<long long>(PlanningIncome(country, true)) -
                             PlanningMaintenanceCost(country, true);
    return moneyNet < 0 || industryNet < 0;
}

static bool ShouldHoardForAmbush(CCountry *country) {
    if (country == nullptr) return false;
    if (g_planningDepth > 0) {
        auto found = g_planningHoard.find(country);
        if (found != g_planningHoard.end()) return found->second;
    }
    int threatenedAreas = 0;
    int superiorAreas = 0;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->armyCount <= 0) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        if (static_cast<long long>(ownHp) * 2 >= static_cast<long long>(enemyHp) * 3) {
            superiorAreas++;
        }
    }

    return threatenedAreas > 0 && superiorAreas * 2 < threatenedAreas &&
           !IsEmergencyResourceState(country);
}

bool CanAffordCardWithReserve(CCountry *country, CardDef *card, bool emergency) {
    if (country == nullptr || card == nullptr) return false;
    int price = std::max(0, country->GetCardPrice(card));
"#####],
        after: r#####"        if (static_cast<long long>(ownHp) * 2 >= static_cast<long long>(enemyHp) * 3) {
            superiorAreas++;
        }
    }

    const bool result = threatenedAreas > 0 && superiorAreas * 2 < threatenedAreas &&
                        !IsEmergencyResourceState(country);
    if (g_planningDepth > 0) g_planningHoard.emplace(country, result);
    return result;
}

bool CanAffordCardWithReserve(CCountry *country, CardDef *card, bool emergency) {
    if (country == nullptr || card == nullptr) return false;
    int price = std::max(0, country->GetCardPrice(card));
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"                industryUpkeep = static_cast<int>(std::min<long long>(
                        INT_MAX, static_cast<long long>(industryUpkeep) + projected));
            }
        }
    }
    int moneyIncome = std::max(0, country->GetTaxes());
    int industryIncome = std::max(0, country->GetIndustrys());
    int moneyDeficit = std::max(0, moneyUpkeep - moneyIncome);
    int industryDeficit = std::max(0, industryUpkeep - industryIncome);
    int moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(moneyDeficit) * (emergency ? 1 : 2)));
    int industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
"#####],
        after: r#####"                industryUpkeep = static_cast<int>(std::min<long long>(
                        INT_MAX, static_cast<long long>(industryUpkeep) + projected));
            }
        }
    }
    int moneyIncome = std::max(0, PlanningIncome(country, false));
    int industryIncome = std::max(0, PlanningIncome(country, true));
    int moneyDeficit = std::max(0, moneyUpkeep - moneyIncome);
    int industryDeficit = std::max(0, industryUpkeep - industryIncome);
    int moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(moneyDeficit) * (emergency ? 1 : 2)));
    int industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"std::map<std::pair<CArmy *, int>, int> g_firingPositions;

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
    std::vector<int> candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) candidates = g_tacticalEnemies;
    else if (graphRange) candidates = CActionAssist::Instance()->getSpecialRangeNeighbourIds(
            position->id, std::max(1, army->basicAbilities->minRange), army->basicAbilities->maxRange);
"#####],
        after: r#####"std::map<std::pair<CArmy *, int>, int> g_firingPositions;

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
    std::vector<int> candidates;
    CCountry *attacker = army->country != nullptr ? army->country : source->country;
    if (!GetPlanningTargets(attacker).attackable) return candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) candidates = g_tacticalEnemies;
    else if (graphRange) candidates = CActionAssist::Instance()->getSpecialRangeNeighbourIds(
            position->id, std::max(1, army->basicAbilities->minRange), army->basicAbilities->maxRange);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    const double raw = ((minimum + maximum) * 0.5 + extra) * army->GetNumDices() -
                       static_cast<double>(defence) * targetDice;
    return static_cast<int>(std::max(1.0, std::min(1000000.0, raw * multiplier)));
}

BattleEstimate EstimateBattle(CArea *source, CArmy *army, CArea *target) {
    BattleEstimate result;
    CArmy *defender = target->GetArmy(0);
    if (defender == nullptr || defender->basicAbilities == nullptr) return result;
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
"#####],
        after: r#####"    const double raw = ((minimum + maximum) * 0.5 + extra) * army->GetNumDices() -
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    } else {
        int attack, defence, counterAttack, counterDefence;
        float rate, counterRate;
        std::tie(attack, defence, rate) = fight.GetAttackDmgParameters(army, defender, source, target);
        std::tie(counterAttack, counterDefence, counterRate) = fight.GetCounterDmgParameters(army, defender, source, target);
        result.damage = MeanDamage(army, attack, counterDefence, defender->GetNumDices(), rate);
        fight.CheckCounter(army, defender, target);
        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            result.counter = MeanDamage(defender, counterAttack, defence, army->GetNumDices(), counterRate);
            if (target->installationType == FORT && ability->fortSecondAttack &&
"#####],
        after: r#####"    } else {
        int attack, defence, counterAttack, counterDefence;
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (ability->adjacentSplashPercent > 0) {
        const int splash = static_cast<int>(std::min(1000000LL,
                (static_cast<long long>(result.damage) * ability->adjacentSplashPercent + 99) / 100));
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(target->id); ++i) {
            CArea *area = g_Scene.GetAdjacentArea(target->id, i);
            if (area == nullptr || !area->info.enable || area == source || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                const int value = DamageValue(area->GetArmy(j), splash);
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
        }
"#####],
        after: r#####"    if (ability->adjacentSplashPercent > 0) {
        const int splash = static_cast<int>(std::min(1000000LL,
                (static_cast<long long>(result.damage) * ability->adjacentSplashPercent + 99) / 100));
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(target->id); ++i) {
            CArea *area = g_Scene.GetAdjacentArea(target->id, i);
            if (area == nullptr || !area->info.enable || area == position || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                if (area == source && area->GetArmy(j) == army) continue;
                const int value = DamageValue(area->GetArmy(j), splash);
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
        }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    }
    return score - HoldValue(source, army);
}

void BeginActionPlanning(CCountry *country) {
    g_tacticalAttacks.clear();
    g_incomingPower.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
"#####],
        after: r#####"    }
    return score - HoldValue(source, army);
}

void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    g_tacticalAttacks.clear();
    g_incomingPower.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    int current = 0;
    for (const auto &attack : AttackOptions(army)) current = std::max(current, attack.second);
    int best = 0;
    for (int targetId : LegalAttackTargets(source, position, armyIndex)) {
        CArea *target = g_Scene.GetArea(targetId);
        BattleEstimate forecast = EstimateBattle(source, army, target);
        const int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
        best = std::max(best, score);
    }
    const int value = std::min(480, std::max(0, best - current) * 2 / 3);
    g_firingPositions.emplace(key, value);
    return value;
"#####],
        after: r#####"    int current = 0;
    for (const auto &attack : AttackOptions(army)) current = std::max(current, attack.second);
    int best = 0;
    for (int targetId : LegalAttackTargets(source, position, armyIndex)) {
        CArea *target = g_Scene.GetArea(targetId);
        BattleEstimate forecast = EstimateBattle(source, army, target, position);
        int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
        if (forecast.counter >= army->hp) score -= 300 + UnitStrategicValue(army);
        const int ownPower = ArmyPower(army);
        const int survivingPower = static_cast<int>(static_cast<long long>(ownPower) *
                std::max(0, army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposedPower = IncomingPower(source->country, position) - AreaPower(position, army);
        const int addedExposure = std::max(0, exposedPower - survivingPower) -
                                  std::max(0, exposedPower - ownPower);
        score -= std::min(1000, addedExposure);
        best = std::max(best, score);
    }
    const int value = std::min(480, std::max(0, best - current) * 2 / 3);
    g_firingPositions.emplace(key, value);
    return value;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"            }
        }
        return;
    }
    if (mode == 0x2000) {
        const std::vector<int> costs = GetAreaMovementDistances(areaId, armyIndex);
        for (int id = 0; id < static_cast<int>(costs.size()); ++id) {
            if (costs[id] <= 0) continue;
            CArea *target = g_Scene.GetArea(id);
            int score = AIStrategy::MoveValue(source, target, army, costs[id]);
            if (army->movement > costs[id])
                score += AIStrategy::FiringPositionValue(source, target, armyIndex);
            add(id, score, false);
        }
        return;
    }
"#####],
        after: r#####"            }
        }
        return;
    }
    if (mode == 0x2000) {
        const auto reachable = GetAreaReachableMoves(areaId, armyIndex);
        for (const auto &move : reachable) {
            const int id = move.first, cost = move.second;
            CArea *target = g_Scene.GetArea(id);
            int score = AIStrategy::MoveValue(source, target, army, cost);
            if (army->movement > cost)
                score += AIStrategy::FiringPositionValue(source, target, armyIndex);
            add(id, score, false);
        }
        return;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include <queue>
#include <functional>
#include <algorithm>
#include <cstring>
#include <vector>

int CActionAssist::searchNodeByID(int AreaID, int ArmyIndex) {
    const int count = g_Scene.GetNumAreas();
    if (AreaID < 0 || AreaID >= count) return -1;
    CArea *start = g_Scene.GetArea(AreaID);
    CArmy *army = start != nullptr ? start->GetArmy(ArmyIndex) : nullptr;
    if (army == nullptr || army->basicAbilities == nullptr || !start->info.enable) return -1;
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    static thread_local std::vector<int> costs, firstStep;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
"#####],
        after: r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../MapPerformance.h"
#include <queue>
#include <functional>
#include <algorithm>
#include <cstring>
#include <vector>

int CActionAssist::searchNodeByID(int AreaID, int ArmyIndex) {
    MAP_TIMING_SCOPE("ai-route");
    const int count = g_Scene.GetNumAreas();
    if (AreaID < 0 || AreaID >= count) return -1;
    CArea *start = g_Scene.GetArea(AreaID);
    CArmy *army = start != nullptr ? start->GetArmy(ArmyIndex) : nullptr;
    if (army == nullptr || army->basicAbilities == nullptr || !start->info.enable) return -1;
    this->targetNodeType = 0;
    if (!AIStrategy::HasStrategicTargets(start->country)) return -1;
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    static thread_local std::vector<int> costs, firstStep;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"    costs[AreaID] = 0;
    visited[AreaID] = generation;
    firstStep[AreaID] = -1;
    pending.push({0, AreaID});
    int bestStep = -1, bestValue = 0, bestCost = INT_MAX, firstGoalCost = -1;
    int expanded = 0;
    while (!pending.empty() && expanded < 4096) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        if (firstGoalCost >= 0 && cost > firstGoalCost + 20) break;
        ++expanded;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr || !area->info.enable) continue;
        if (current != AreaID && area->armyCount == 0 && AIStrategy::IsRemote(army)) {
            const int firing = AIStrategy::FiringPositionValue(start, area, ArmyIndex);
            const int value = firing * 12 / (cost + 6);
"#####],
        after: r#####"    costs[AreaID] = 0;
    visited[AreaID] = generation;
    firstStep[AreaID] = -1;
    pending.push({0, AreaID});
    int bestStep = -1, bestValue = 0, bestCost = INT_MAX, firstGoalCost = -1;
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        if (firstGoalCost >= 0 && cost > firstGoalCost + 20) break;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr || !area->info.enable) continue;
        if (current != AreaID && area->armyCount == 0 && AIStrategy::IsRemote(army)) {
            const int firing = AIStrategy::FiringPositionValue(start, area, ArmyIndex);
            const int value = firing * 12 / (cost + 6);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"#include "../CardAvailability.h"
#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"

namespace {

bool HasAdjacentThreatenedRemote(const CCountry *country, int areaId) {
    if (country == nullptr || areaId < 0 || areaId >= g_Scene.GetNumAreas()) return false;
"#####],
        after: r#####"#include "../CardAvailability.h"
#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"

namespace {

bool HasAdjacentThreatenedRemote(const CCountry *country, int areaId) {
    if (country == nullptr || areaId < 0 || areaId >= g_Scene.GetNumAreas()) return false;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        g_NationInfo.canUseCard[cardId] = this->detectCards(CObjectDef::TurnIntToRealCardId(cardId));
    }
}

struct ActionNode *CActionAI::setCpuDriverbyId(int countryIndex, int CGameManagerx38) {
    DiplomacyQueryScope diplomacyQueries;
    AIStrategy::PlanningScope planningQueries;

    this->action = false;
    CActionAssist::Instance()->actionToNextAreaTargetIdList.clear();
"#####],
        after: r#####"        g_NationInfo.canUseCard[cardId] = this->detectCards(CObjectDef::TurnIntToRealCardId(cardId));
    }
}

struct ActionNode *CActionAI::setCpuDriverbyId(int countryIndex, int CGameManagerx38) {
    MAP_TIMING_SCOPE("ai-plan");
    DiplomacyQueryScope diplomacyQueries;
    AIStrategy::PlanningScope planningQueries;

    this->action = false;
    CActionAssist::Instance()->actionToNextAreaTargetIdList.clear();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameState.cpp",
        before: &[r#####"    g_chainMenuPauseShown = pauseShown;
    SetChainActionMenuVisible(!pauseShown);
}

static bool ShouldContinueSkipFrame() {
    return g_GameManager.SkipMode && (!g_GameManager.DisplayAreaChange || g_autoPlayDelegated);
}

static void ClearPendingMoveAttack() {
    g_pendingMoveAttack = false;
    g_pendingMoveAttackStartAreaId = -1;
"#####],
        after: r#####"    g_chainMenuPauseShown = pauseShown;
    SetChainActionMenuVisible(!pauseShown);
}

static bool ShouldContinueSkipFrame() {
    CCountry *country = g_GameManager.GetCurCountry();
    return g_GameManager.SkipMode && (!g_GameManager.DisplayAreaChange || g_autoPlayDelegated
                                     || (country != nullptr && country->ai));
}

static void ClearPendingMoveAttack() {
    g_pendingMoveAttack = false;
    g_pendingMoveAttackStartAreaId = -1;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameState.cpp",
        before: &[r#####"        }
        this->buyingCard = false;
    }
    TryRunPendingMoveAttack();
    int skipFrameSteps = 0;
    do {

        if ((this->guiPauseBox->flags & (GUIElement::SHOWN))
            || (this->guiOptions && (this->guiOptions->flags & (GUIElement::SHOWN)))
            || (this->guiSave && (this->guiSave->flags & (GUIElement::SHOWN)))
"#####],
        after: r#####"        }
        this->buyingCard = false;
    }
    TryRunPendingMoveAttack();
    int skipFrameSteps = 0;
    const auto skipDeadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(12);
    do {

        if ((this->guiPauseBox->flags & (GUIElement::SHOWN))
            || (this->guiOptions && (this->guiOptions->flags & (GUIElement::SHOWN)))
            || (this->guiSave && (this->guiSave->flags & (GUIElement::SHOWN)))
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameState.cpp",
        before: &[r#####"                g_GameManager.GameUpdate(time);
            }
            if (HasPendingConquestScenarioDecision() || HasPendingBeforeTurnNotices()) break;
        }
        skipFrameSteps++;
    } while (skipFrameSteps < kMaxSkipFrameSteps && ShouldContinueSkipFrame());
    g_GameManager.AutoSaveCurrentGame();
    g_GameManager.DisplayAreaChange = false;
    ApplyMainHudVisibility(this);
}

"#####],
        after: r#####"                g_GameManager.GameUpdate(time);
            }
            if (HasPendingConquestScenarioDecision() || HasPendingBeforeTurnNotices()) break;
        }
        skipFrameSteps++;
    } while (skipFrameSteps < kMaxSkipFrameSteps && ShouldContinueSkipFrame()
             && std::chrono::steady_clock::now() < skipDeadline);
    g_GameManager.AutoSaveCurrentGame();
    g_GameManager.DisplayAreaChange = false;
    ApplyMainHudVisibility(this);
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r#####"        g_GameManager.RequestAutoSave();
    }
    switch ( this->action.actionType )
    {
        case CountryAction::MOVE_ACTION:
            if (SimulationIsActive() || this->IsLocalPlayer())
                return this->DoAction();
            g_Scene.MoveCameraBetweenArea(this->action.startAreaId, this->action.targetAreaId);
            break;
        case CountryAction::ATTACK_ACTION:
            g_Scene.fightFlashAreaId[0] = this->action.startAreaId;
            g_Scene.fightFlashAreaId[1] = this->action.targetAreaId;
            if (SimulationIsActive() || this->IsLocalPlayer())
                return this->DoAction();
            g_Scene.MoveCameraBetweenArea(this->action.startAreaId, this->action.targetAreaId);
            break;
        case CountryAction::INACTIVATE_ACTION:
            if (g_Scene.GetArea(this->action.targetAreaId) != nullptr) {
                g_Scene.GetArea(this->action.targetAreaId)->SetArmyActive(this->action.armyIndex, false);
            }
            return this->FinishAction();
        case CountryAction::MOVE_FRONT_ACTION:
        case CountryAction::CARD_ACTION:
            if (SimulationIsActive() || this->IsLocalPlayer()
                || (this->action.actionType == CountryAction::CARD_ACTION && this->action.cardId == RESEARCH_CARD))
                return this->DoAction();
            g_Scene.MoveCameraToArea(this->action.targetAreaId);
            break;
        case CountryAction::CAMERA_ACTION:
"#####],
        after: r#####"        g_GameManager.RequestAutoSave();
    }
    switch ( this->action.actionType )
    {
        case CountryAction::MOVE_ACTION:
            if (SimulationIsActive() || g_GameManager.SkipMode || this->IsLocalPlayer())
                return this->DoAction();
            g_Scene.MoveCameraBetweenArea(this->action.startAreaId, this->action.targetAreaId);
            break;
        case CountryAction::ATTACK_ACTION:
            g_Scene.fightFlashAreaId[0] = this->action.startAreaId;
            g_Scene.fightFlashAreaId[1] = this->action.targetAreaId;
            if (SimulationIsActive() || g_GameManager.SkipMode || this->IsLocalPlayer())
                return this->DoAction();
            g_Scene.MoveCameraBetweenArea(this->action.startAreaId, this->action.targetAreaId);
            break;
        case CountryAction::INACTIVATE_ACTION:
            if (g_Scene.GetArea(this->action.targetAreaId) != nullptr) {
                g_Scene.GetArea(this->action.targetAreaId)->SetArmyActive(this->action.armyIndex, false);
            }
            return this->FinishAction();
        case CountryAction::MOVE_FRONT_ACTION:
        case CountryAction::CARD_ACTION:
            if (SimulationIsActive() || g_GameManager.SkipMode || this->IsLocalPlayer()
                || (this->action.actionType == CountryAction::CARD_ACTION && this->action.cardId == RESEARCH_CARD))
                return this->DoAction();
            g_Scene.MoveCameraToArea(this->action.targetAreaId);
            break;
        case CountryAction::CAMERA_ACTION:
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"        return false;
    return CActionAssist::Instance()->aiCheckMoveable(currentArea->id, nextArea->id, armyIndex,
                                                      startAreaId);
}

static std::vector<int> GetMoveDistancesFrom(CScene *scene, int startAreaId, int armyIndex,
                                              std::vector<int> *previous = nullptr) {
    std::vector<int> distances;
    if (scene == nullptr) return distances;
    const int areaCount = scene->GetNumAreas();
    if (startAreaId < 0 || startAreaId >= areaCount) return distances;
    CArea *startArea = scene->GetArea(startAreaId);
    if (startArea == nullptr || !startArea->info.enable || armyIndex < 0 || startArea->armyCount <= armyIndex)
        return distances;
    CArmy *army = startArea->GetArmy(armyIndex);
    if (army == nullptr || army->movement <= 0) return distances;
    distances.assign(areaCount, -1);
    if (previous != nullptr) previous->assign(areaCount, -1);
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    distances[startAreaId] = 0;
    pending.push({0, startAreaId});
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != distances[current] || cost >= army->movement) continue;
        CArea *currentArea = scene->GetArea(current);
        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            const int entryCost = GetAreaTransitionMovementCost(current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (distances[next] >= 0 && distances[next] <= nextCost) continue;
            CArea *nextArea = scene->GetArea(next);
            if (!CanMoveFromPathNode(startArea, currentArea, nextArea, army, armyIndex, startAreaId)) continue;
            distances[next] = nextCost;
            if (previous != nullptr) (*previous)[next] = current;
            if (CanContinueMoveThrough(startArea, nextArea, army)) pending.push({nextCost, next});
        }
    }
    return distances;
}

std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex) {
    return GetMoveDistancesFrom(&g_Scene, startAreaId, armyIndex);
}

int GetAreaPathMovementCost(const std::vector<int>& path) {
    if (path.empty()) return -1;
    int total = 0;
"#####],
        after: r#####"        return false;
    return CActionAssist::Instance()->aiCheckMoveable(currentArea->id, nextArea->id, armyIndex,
                                                      startAreaId);
}

struct MoveSearchWorkspace {
    std::vector<int> distances, previous, reached;
    std::vector<unsigned int> visited;
    unsigned int generation = 0;
    int areaCount = 0;

    int Distance(int id) const {
        return id >= 0 && id < areaCount && visited[id] == generation ? distances[id] : -1;
    }
};

static const MoveSearchWorkspace &SearchMoveDistances(CScene *scene, int startAreaId, int armyIndex) {
    static thread_local MoveSearchWorkspace search;
    search.areaCount = 0;
    search.reached.clear();
    if (scene == nullptr) return search;
    const int areaCount = scene->GetNumAreas();
    if (startAreaId < 0 || startAreaId >= areaCount) return search;
    CArea *startArea = scene->GetArea(startAreaId);
    if (startArea == nullptr || !startArea->info.enable || armyIndex < 0 || startArea->armyCount <= armyIndex)
        return search;
    CArmy *army = startArea->GetArmy(armyIndex);
    if (army == nullptr || army->movement <= 0) return search;
    search.areaCount = areaCount;
    search.distances.resize(areaCount);
    search.previous.resize(areaCount);
    search.visited.resize(areaCount, 0);
    if (++search.generation == 0) {
        std::fill(search.visited.begin(), search.visited.end(), 0);
        search.generation = 1;
    }
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    search.distances[startAreaId] = 0;
    search.previous[startAreaId] = -1;
    search.visited[startAreaId] = search.generation;
    search.reached.push_back(startAreaId);
    pending.push({0, startAreaId});
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != search.Distance(current) || cost >= army->movement) continue;
        CArea *currentArea = scene->GetArea(current);
        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            const int entryCost = GetAreaTransitionMovementCost(current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (search.Distance(next) >= 0 && search.Distance(next) <= nextCost) continue;
            CArea *nextArea = scene->GetArea(next);
            if (!CanMoveFromPathNode(startArea, currentArea, nextArea, army, armyIndex, startAreaId)) continue;
            if (search.visited[next] != search.generation) search.reached.push_back(next);
            search.visited[next] = search.generation;
            search.distances[next] = nextCost;
            search.previous[next] = current;
            if (CanContinueMoveThrough(startArea, nextArea, army)) pending.push({nextCost, next});
        }
    }
    return search;
}

static std::vector<int> GetMoveDistancesFrom(CScene *scene, int startAreaId, int armyIndex) {
    const auto &search = SearchMoveDistances(scene, startAreaId, armyIndex);
    std::vector<int> distances(search.areaCount, -1);
    for (int id : search.reached) distances[id] = search.distances[id];
    return distances;
}

std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex) {
    return GetMoveDistancesFrom(&g_Scene, startAreaId, armyIndex);
}

std::vector<std::pair<int, int>> GetAreaReachableMoves(int startAreaId, int armyIndex) {
    const auto &search = SearchMoveDistances(&g_Scene, startAreaId, armyIndex);
    std::vector<std::pair<int, int>> moves;
    moves.reserve(search.reached.size());
    for (int id : search.reached) {
        if (search.distances[id] > 0) moves.emplace_back(id, search.distances[id]);
    }
    std::sort(moves.begin(), moves.end());
    return moves;
}

int GetAreaPathMovementCost(const std::vector<int>& path) {
    if (path.empty()) return -1;
    int total = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"    return this->GetMoveDistance(StartAreaID, TargetAreaID, ArmyIndex) > 0;
}

int CScene::GetMoveDistance(int startAreaId, int targetAreaId, int armyIndex) {
    if (startAreaId == targetAreaId) return 0;
    const std::vector<int> costs = GetMoveDistancesFrom(this, startAreaId, armyIndex);
    return targetAreaId >= 0 && targetAreaId < static_cast<int>(costs.size()) ? costs[targetAreaId] : -1;
}

std::vector<int> CScene::GetMovePathAreaIds(int startAreaId, int targetAreaId, int armyIndex) {
    std::vector<int> previous, path;
    const std::vector<int> costs = GetMoveDistancesFrom(this, startAreaId, armyIndex, &previous);
    if (targetAreaId < 0 || targetAreaId >= static_cast<int>(costs.size()) || costs[targetAreaId] < 0) return path;
    for (int id = targetAreaId; id >= 0; id = previous[id]) {
        path.push_back(id);
        if (id == startAreaId) {
            std::reverse(path.begin(), path.end());
            return path;
        }
    }
    return {};
}

std::vector<int> CScene::GetMoveableAreaIds(int startAreaId, int armyIndex) {
    const std::vector<int> costs = GetMoveDistancesFrom(this, startAreaId, armyIndex);
    std::vector<int> areaIds;
    for (int id = 0; id < static_cast<int>(costs.size()); ++id) {
        if (costs[id] > 0) areaIds.push_back(id);
    }
    return areaIds;
}

void CScene::SetAreaCountry(int areaId, struct CCountry *countryIn) {
    CArea *area = this->GetArea(areaId);
"#####],
        after: r#####"    return this->GetMoveDistance(StartAreaID, TargetAreaID, ArmyIndex) > 0;
}

int CScene::GetMoveDistance(int startAreaId, int targetAreaId, int armyIndex) {
    if (startAreaId == targetAreaId) return 0;
    return SearchMoveDistances(this, startAreaId, armyIndex).Distance(targetAreaId);
}

std::vector<int> CScene::GetMovePathAreaIds(int startAreaId, int targetAreaId, int armyIndex) {
    std::vector<int> path;
    const auto &search = SearchMoveDistances(this, startAreaId, armyIndex);
    if (search.Distance(targetAreaId) < 0) return path;
    for (int id = targetAreaId; id >= 0; id = search.previous[id]) {
        path.push_back(id);
        if (id == startAreaId) {
            std::reverse(path.begin(), path.end());
            return path;
        }
    }
    return {};
}

std::vector<int> CScene::GetMoveableAreaIds(int startAreaId, int armyIndex) {
    const auto &search = SearchMoveDistances(this, startAreaId, armyIndex);
    std::vector<int> areaIds;
    for (int id : search.reached)
        if (search.distances[id] > 0) areaIds.push_back(id);
    std::sort(areaIds.begin(), areaIds.end());
    return areaIds;
}

void CScene::SetAreaCountry(int areaId, struct CCountry *countryIn) {
    CArea *area = this->GetArea(areaId);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <cstdint>
#include "easytech.h"
#include "../CountryDisplayName.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <cstdint>
#include <chrono>
#include <algorithm>
#include "easytech.h"
#include "../CountryDisplayName.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"
struct AiTurnWatchdog {
    CCountry *country = nullptr;
    int countryIndex = -1;
    int round = -1;
    int dispatchedActions = 0;
    int maxActions = 0;
    bool pending = false;
    CountryAction pendingAction{};
    std::uint64_t stateBeforeAction = 0;

    bool Matches(CCountry *currentCountry, int currentCountryIndex, int currentRound) const {
"#####],
        after: r#####"
struct AiTurnWatchdog {
    CCountry *country = nullptr;
    int countryIndex = -1;
    int round = -1;
    long long dispatchedActions = 0;
    long long maxActions = 0;
    long long moves = 0, attacks = 0, cards = 0, rests = 0, formations = 0;
    std::chrono::steady_clock::time_point started;
    bool pending = false;
    CountryAction pendingAction{};
    std::uint64_t stateBeforeAction = 0;

    bool Matches(CCountry *currentCountry, int currentCountryIndex, int currentRound) const {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"    void Reset(CCountry *currentCountry, int currentCountryIndex, int currentRound) {
        country = currentCountry;
        countryIndex = currentCountryIndex;
        round = currentRound;
        dispatchedActions = 0;
        long long calculated = 256;
        if (currentCountry != nullptr) {
            calculated += static_cast<long long>(currentCountry->GetArmyCount()) * 24;
            calculated += static_cast<long long>(currentCountry->GetAreaCount()) * 8;
        }
        if (calculated < 512) calculated = 512;
        if (calculated > 8192) calculated = 8192;
        maxActions = static_cast<int>(calculated);
        pending = false;
        pendingAction = CountryAction{};
        stateBeforeAction = 0;
    }

"#####],
        after: r#####"    void Reset(CCountry *currentCountry, int currentCountryIndex, int currentRound) {
        country = currentCountry;
        countryIndex = currentCountryIndex;
        round = currentRound;
        dispatchedActions = 0;
        moves = attacks = cards = rests = formations = 0;
        started = std::chrono::steady_clock::now();
        long long calculated = 256;
        if (currentCountry != nullptr) {
            calculated += static_cast<long long>(currentCountry->GetArmyCount()) * 24;
            calculated += static_cast<long long>(currentCountry->GetAreaCount()) * 8;
            for (int id : currentCountry->areaIdList) {
                CArea *area = g_Scene.GetArea(id);
                if (area == nullptr) continue;
                for (int index = 0; index < area->armyCount; ++index) {
                    CArmy *army = area->GetArmy(index);
                    if (army != nullptr) calculated += std::max(0, army->movement - 16);
                }
            }
        }
        if (calculated < 512) calculated = 512;
        maxActions = calculated;
        pending = false;
        pendingAction = CountryAction{};
        stateBeforeAction = 0;
    }

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"    country->Action(skip);
    return true;
}

void FinishCurrentAiTurn(CGameManager *manager) {
    g_aiTurnWatchdog.Clear();
    if (FinishAutoPlayDelegationIfActive()) {
        return;
    }
    manager->EndTurn();
"#####],
        after: r#####"    country->Action(skip);
    return true;
}

void FinishCurrentAiTurn(CGameManager *manager) {
    if (g_aiTurnWatchdog.country != nullptr) {
        const double elapsedMs = std::chrono::duration<double, std::milli>(
                std::chrono::steady_clock::now() - g_aiTurnWatchdog.started).count();
        WriteNativeLog("AI", "turn summary country=%s round=%d elapsedMs=%.2f dispatched=%lld "
                       "moves=%lld attacks=%lld cards=%lld rests=%lld formations=%lld",
                       g_aiTurnWatchdog.country->id, g_aiTurnWatchdog.round, elapsedMs,
                       g_aiTurnWatchdog.dispatchedActions, g_aiTurnWatchdog.moves,
                       g_aiTurnWatchdog.attacks, g_aiTurnWatchdog.cards,
                       g_aiTurnWatchdog.rests, g_aiTurnWatchdog.formations);
    }
    g_aiTurnWatchdog.Clear();
    if (FinishAutoPlayDelegationIfActive()) {
        return;
    }
    manager->EndTurn();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"            return;
        }
    }

    if (g_aiTurnWatchdog.dispatchedActions >= g_aiTurnWatchdog.maxActions) {
        WriteNativeLog("AI", "action budget exceeded country=%s idx=%d actions=%d limit=%d round=%d",
                       Country->id, this->currentCountryIndex,
                       g_aiTurnWatchdog.dispatchedActions,
                       g_aiTurnWatchdog.maxActions, round);
        FinishCurrentAiTurn(this);
        return;
"#####],
        after: r#####"            return;
        }
    }

    if (g_aiTurnWatchdog.dispatchedActions >= g_aiTurnWatchdog.maxActions) {
        WriteNativeLog("AI", "action budget exceeded country=%s idx=%d actions=%lld limit=%lld round=%d",
                       Country->id, this->currentCountryIndex,
                       g_aiTurnWatchdog.dispatchedActions,
                       g_aiTurnWatchdog.maxActions, round);
        FinishCurrentAiTurn(this);
        return;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"    }
    g_aiTurnWatchdog.pendingAction = Action;
    g_aiTurnWatchdog.stateBeforeAction = CaptureAiActionState(Country, Action);
    g_aiTurnWatchdog.pending = true;
    g_aiTurnWatchdog.dispatchedActions++;
    Country->Action(Action);
}

void CGameManager::setGameGivenResult(bool ifWin) {
    this->result = true;
"#####],
        after: r#####"    }
    g_aiTurnWatchdog.pendingAction = Action;
    g_aiTurnWatchdog.stateBeforeAction = CaptureAiActionState(Country, Action);
    g_aiTurnWatchdog.pending = true;
    g_aiTurnWatchdog.dispatchedActions++;
    switch (Action.actionType) {
        case CountryAction::MOVE_ACTION: ++g_aiTurnWatchdog.moves; break;
        case CountryAction::ATTACK_ACTION: ++g_aiTurnWatchdog.attacks; break;
        case CountryAction::CARD_ACTION: ++g_aiTurnWatchdog.cards; break;
        case CountryAction::INACTIVATE_ACTION: ++g_aiTurnWatchdog.rests; break;
        case CountryAction::MOVE_FRONT_ACTION: ++g_aiTurnWatchdog.formations; break;
        default: break;
    }
    Country->Action(Action);
}

void CGameManager::setGameGivenResult(bool ifWin) {
    this->result = true;
"#####,
    },
];

pub(super) fn contains_predecessor(path: &str, source: &str, expected: &str) -> bool {
    let mut previous = source.to_owned();
    for patch in PATCHES.iter().rev().filter(|patch| patch.path == path) {
        if previous.matches(patch.after).count() == 1 {
            previous = previous.replacen(patch.after, patch.before[0], 1);
        }
    }
    previous != source && previous.contains(expected)
}

