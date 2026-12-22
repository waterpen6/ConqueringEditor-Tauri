use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r#####"        code/ai/AIStrategy.cpp
        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
"#####],
        after: r#####"        code/ai/AIStrategy.cpp
        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIGoals.cpp
        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIOperations.h"
#include "AIPlans.h"
#include "AIStrategy.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIOperations.h"
#include "AIPlans.h"
#include "AIGoals.h"
#include "AIStrategy.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"};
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
"#####],
        after: r#####"};
struct Operation {
    int target = -1, turns = 0, value = 0;
    bool defense = false, deployment = false;
    std::vector<Participant> units;
};
struct Order {
    int target = -1, step = -1, bonus = 0, turns = 0;
    bool defense = false;
};
CCountry *planningCountry = nullptr;
std::map<CArmy *, Order> orders;
std::map<int, int> recruitment;
std::map<CArmy *, int> opportunities;

int Strength(CArea *area) {
    int result = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"}
int LossValue(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
            static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}

int Recovery(CArmy *army) {
"#####],
        after: r#####"}
int LossValue(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
            static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength()))) +
            (damage >= army->hp ? VictoryArmyValue(army) : 0);
}

int Recovery(CArmy *army) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"    return std::max(0, budget - std::max(1, ability->attackCost));
}

void FindApproaches(CArea *source, int index, std::map<int, std::vector<Participant>> &targets) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport() ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
"#####],
        after: r#####"    return std::max(0, budget - std::max(1, ability->attackCost));
}

void FindApproaches(CArea *source, int index, std::map<int, std::vector<Participant>> &targets,
                    std::map<int, std::vector<Participant>> &deployments) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport() ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    pending.emplace(0, -initial, source->id);
    std::map<int, Participant> best;
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
"#####],
        after: r#####"    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    pending.emplace(0, -initial, source->id);
    std::map<int, Participant> best;
    std::map<int, Participant> bestDeployment;
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        if (left > 0) for (int target : PlanningAttackTargets(source->country, army, position)) {
            auto found = best.find(target);
            const int safety = ExpectedEnemyPower(source->country, id);
"#####],
        after: r#####"        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        const bool defensive = position->country == source->country && RequiredDefense(source->country, id) > 0;
        const bool expansion = position->armyCount == 0 && position->country != source->country &&
            !IsFriendly(source->country, position) && army->basicAbilities->canOccupy &&
            CanCountryOccupyTerritory(source->country, position->country, IsDiplomacyAiControlled(source->country));
        if ((defensive && round < DefenseDeadline(source->country, id)) || expansion) {
            const auto found = bestDeployment.find(id);
            if (found == bestDeployment.end() || found->second.round > round ||
                (found->second.round == round && found->second.remaining < left)) {
                Participant unit; unit.source = source; unit.army = army; unit.index = index;
                unit.position = id; unit.staging = round ? staging[key] : id; unit.step = steps[key];
                unit.round = round; unit.remaining = left; bestDeployment[id] = unit;
            }
        }
        if (left > 0) for (int target : PlanningAttackTargets(source->country, army, position)) {
            auto found = best.find(target);
            const int safety = ExpectedEnemyPower(source->country, id);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"        }
    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
"#####],
        after: r#####"        }
    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
    for (const auto &entry : bestDeployment) deployments[entry.first].push_back(entry.second);
}

Operation EvaluateDeployment(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
    Operation result; result.target = target->id; result.deployment = true;
    result.defense = target->country == planningCountry;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) || (!result.defense && !unit.army->basicAbilities->canOccupy);
    }), candidates.end());
    auto cost = [&](const Participant &unit) {
        const int mobility = (IsHighValue(unit.army) ? 180 + NextTurnMovement(unit.army, unit.source) * 35 : 0) +
            (IsRemote(unit.army) ? 160 : 0);
        const int departure = unit.source == target ? 0 : DepartureRisk(unit.source, unit.army);
        return (50 + mobility + unit.round * 100 + departure + (unit.source == target ? 0 : 60)) *
            100LL / std::max(1, ArmyPower(unit.army));
    };
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        const auto x = cost(a), y = cost(b);
        if (x != y) return x < y;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
    const int required = result.defense ? RequiredDefense(planningCountry, target->id) :
        std::max(1, FutureEnemyPower(planningCountry, target->id));
    int power = 0, arriving = 0, expense = 0;
    const int free = GetAreaUnitCapacity(target->id) - GetAreaOccupiedUnitCount(target);
    for (const auto &unit : candidates) {
        if (unit.source != target && arriving >= free) continue;
        result.units.push_back(unit); power += ArmyPower(unit.army);
        result.turns = std::max(result.turns, unit.round + 1);
        if (unit.source != target) { ++arriving; expense += DepartureRisk(unit.source, unit.army) + unit.round * 80; }
        if (!result.defense || power >= required) break;
    }
    if (result.units.empty()) return result;
    const int value = AreaObjectiveValue(planningCountry, target);
    if (result.defense) {
        result.value = std::max(0, DefenseLossValue(planningCountry, target, 0) -
            DefenseLossValue(planningCountry, target, power) - expense);
    } else {
        const int exposed = std::max(0, required - power);
        result.value = std::max(0, (160 + value - expense -
            static_cast<int>((value + UnitStrategicValue(result.units[0].army)) *
                static_cast<long long>(exposed) / std::max(1, required))) / result.turns);
    }
    return result;
}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"    }
    if (result.turns == 0) return result;
    int defeatedValue = 0;
    for (int i = 0; i < target->armyCount; ++i) defeatedValue += UnitStrategicValue(target->GetArmy(i));
    std::map<int, int> leaving, positionPower;
    for (size_t i = 0; i < candidates.size(); ++i) if (used[i]) {
        const auto &unit = candidates[i]; result.units.push_back(unit);
"#####],
        after: r#####"    }
    if (result.turns == 0) return result;
    int defeatedValue = 0;
    int victory = 0;
    for (int i = 0; i < target->armyCount; ++i) {
        defeatedValue += UnitStrategicValue(target->GetArmy(i));
        victory += VictoryAttackValue(target->GetArmy(i));
    }
    std::map<int, int> leaving, positionPower;
    for (size_t i = 0; i < candidates.size(); ++i) if (used[i]) {
        const auto &unit = candidates[i]; result.units.push_back(unit);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"    int risk = 0;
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
"#####],
        after: r#####"    int risk = 0;
    for (const auto &entry : leaving) {
        CArea *source = g_Scene.GetArea(entry.first);
        const int before = ExpectedEnemyPower(planningCountry, source->id);
        const int after = EnemyPowerAfterCapture(planningCountry, source->id, target->id);
        const int exposure = std::max(0, DefenseLossValue(planningCountry, source, std::max(0, Strength(source) - entry.second)) -
                           DefenseLossValue(planningCountry, source, Strength(source)));
        risk += before > 0 ? static_cast<int>(exposure * static_cast<long long>(after) / before) : exposure;
    }
    for (const auto &entry : positionPower) {
        const int pressure = EnemyPowerAfterCapture(planningCountry, entry.first, target->id);
        const int exposed = std::max(0, pressure - entry.second);
        risk += static_cast<int>((AreaObjectiveValue(planningCountry, g_Scene.GetArea(entry.first)) + 300) *
            static_cast<long long>(exposed) / std::max(1, pressure));
    }
    const long long income = std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL;
    const long long benefit = 160 + AreaObjectiveValue(planningCountry, target) + std::min(500LL, income * 3) + defeatedValue * 2LL + victory +
        CapturedThreatRelief(planningCountry, target->id);
    result.value = static_cast<int>(std::max(0LL, std::min(12000LL, (benefit - loss * 3LL - risk) / result.turns)));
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
"#####],
        after: r#####"
void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    planningCountry = country; orders.clear(); recruitment.clear(); opportunities.clear();
    std::map<int, std::vector<Participant>> targets;
    std::map<int, std::vector<Participant>> deployments;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (!source || !source->info.enable || source->country != country) continue;
        for (int i = 0; i < source->armyCount; ++i) FindApproaches(source, i, targets, deployments);
    }
    std::vector<Operation> ranked;
    std::set<CArmy *> allocated;
    for (const auto &entry : deployments) {
        const auto operation = EvaluateDeployment(g_Scene.GetArea(entry.first), entry.second, allocated);
        if (operation.value > 0) ranked.push_back(operation);
    }
    for (const auto &entry : targets) {
        CArea *target = g_Scene.GetArea(entry.first);
        auto operation = Evaluate(target, entry.second, allocated);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"        return a.value != b.value ? a.value > b.value : a.target < b.target;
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
"#####],
        after: r#####"        return a.value != b.value ? a.value > b.value : a.target < b.target;
    });
    for (const auto &rank : ranked) {
        for (const auto &unit : rank.units)
            opportunities[unit.army] = std::max(opportunities[unit.army], rank.value);
        const auto operation = rank.deployment
            ? EvaluateDeployment(g_Scene.GetArea(rank.target), deployments[rank.target], allocated)
            : Evaluate(g_Scene.GetArea(rank.target), targets[rank.target], allocated);
        if (operation.value <= 0) continue;
        for (const auto &unit : operation.units) {
            Order order; order.target = operation.target; order.step = unit.step;
            order.bonus = std::min(10000, operation.value); order.turns = operation.turns; order.defense = operation.defense;
            orders[unit.army] = order; allocated.insert(unit.army);
            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
    AddFrontlineRecruitment(country);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r#####"int OperationAttackValue(CArmy *army, int target) {
    auto found = orders.find(army);
    return found != orders.end() && found->second.target == target ? found->second.bonus : 0;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    auto found = orders.find(army);
"#####],
        after: r#####"int OperationAttackValue(CArmy *army, int target) {
    auto found = orders.find(army);
    return found != orders.end() && found->second.target == target ? found->second.bonus : 0;
}
int AssignedActionCost(CArmy *army, int destination) {
    const auto found = orders.find(army);
    if (found == orders.end() || destination == found->second.step || destination == found->second.target) return 0;
    return found->second.defense ? found->second.bonus : found->second.bonus / 3;
}
int UnitBattleOpportunity(CArmy *army) {
    const auto found = opportunities.find(army);
    return found == opportunities.end() ? 0 : found->second;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    auto found = orders.find(army);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.h",
        before: &[r#####"namespace AIStrategy {
void BeginOperations(CCountry *country);
int OperationAttackValue(CArmy *army, int target);
bool OperationMove(CArmy *army, int &target, int &value);
void CommitOperationAction(CArmy *army, int target, bool attack);
int OffensiveRecruitmentNeed(CCountry *country, int area);
"#####],
        after: r#####"namespace AIStrategy {
void BeginOperations(CCountry *country);
int OperationAttackValue(CArmy *army, int target);
int AssignedActionCost(CArmy *army, int destination);
int UnitBattleOpportunity(CArmy *army);
bool OperationMove(CArmy *army, int &target, int &value);
void CommitOperationAction(CArmy *army, int target, bool attack);
int OffensiveRecruitmentNeed(CCountry *country, int area);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIPlans.h"
#include "AIStrategy.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIPlans.h"
#include "AIStrategy.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"#include <functional>
#include <queue>
#include <set>

namespace AIStrategy {
CampaignPlans campaignPlans;
ArmyPlans armyPlans;
namespace {
struct Threat { int possible = 0, likely = 0, strongest = 0; bool capture = false; };
CCountry *planningCountry = nullptr;
std::vector<Threat> threats;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, objectiveValues;
"#####],
        after: r#####"#include <functional>
#include <queue>
#include <set>
#include <tuple>

namespace AIStrategy {
CampaignPlans campaignPlans;
ArmyPlans armyPlans;
namespace {
struct Threat {
    int possible = 0, likely = 0, strongest = 0;
    int nextPossible = 0, nextLikely = 0, nextStrongest = 0;
    bool capture = false, nextCapture = false;
};
CCountry *planningCountry = nullptr;
std::vector<Threat> threats;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, objectiveValues;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"std::map<std::string, CArmy *> liveArmies;
std::map<CArmy *, int> armyAreas;
std::vector<int> pledgedPower;
unsigned int nextIdentity = 0;

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
"#####],
        after: r#####"std::map<std::string, CArmy *> liveArmies;
std::map<CArmy *, int> armyAreas;
std::vector<int> pledgedPower;
std::vector<std::vector<CArmy *>> areaThreatArmies;
std::map<CArmy *, std::vector<int>> enemyReach;
std::map<int, int> captureRelief;
unsigned int nextIdentity = 0;

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    static thread_local std::vector<int> remaining, attackDistance;
    static thread_local std::vector<unsigned int> visited, affected, ranged;
    static thread_local unsigned int generation = 0, rangeGeneration = 0;
    remaining.resize(count); attackDistance.resize(count);
    visited.resize(count, 0); affected.resize(count, 0); ranged.resize(count, 0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0); generation = 1;
    }
    std::vector<int> targets;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        if (!target || !target->info.enable || id == source->id) return;
        if (affected[id] != generation) { affected[id] = generation; targets.push_back(id); }
        threats[id].capture |= capture;
    };
    std::priority_queue<std::pair<int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
    pending.push({budget, source->id});
    while (!pending.empty()) {
        const int left = pending.top().first, current = pending.top().second; pending.pop();
        if (left != remaining[current]) continue;
        CArea *position = g_Scene.GetArea(current);
        if (current != source->id) mark(current, army->basicAbilities->canOccupy);
        if (left <= 0 || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        ArmyDef *ability = army->basicAbilities;
        if (ability->UsesCombatRadius() || army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
"#####],
        after: r#####"    static thread_local std::vector<int> remaining, attackDistance;
    static thread_local std::vector<unsigned int> visited, affected, ranged;
    static thread_local unsigned int generation = 0, rangeGeneration = 0;
    remaining.resize(count * 2); attackDistance.resize(count);
    visited.resize(count * 2, 0); affected.resize(count * 2, 0); ranged.resize(count, 0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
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
    pending.emplace(0, budget, source->id);
    while (!pending.empty()) {
        int negative, left, current; std::tie(negative, left, current) = pending.top(); pending.pop();
        horizon = -negative;
        if (left != remaining[horizon * count + current]) continue;
        CArea *position = g_Scene.GetArea(current);
        if (current != source->id) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0) {
            const int key = count + current, restored = TurnMovement(army, position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored; pending.emplace(-1, restored, current);
            }
        }
        if (left <= 0) continue;
        ArmyDef *ability = army->basicAbilities;
        if (ability->UsesCombatRadius() || army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
            const int nextLeft = available - GetArmyTransitionMovementCost(army, current, next);
            if (nextLeft < 0 || (visited[next] == generation && remaining[next] >= nextLeft)) continue;
            visited[next] = generation; remaining[next] = nextLeft; pending.push({nextLeft, next});
        }
    }
    long long totalWeight = 0;
    for (int id : targets) {
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country) totalWeight += 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
    }
    const int power = ArmyPower(army);
    for (int id : targets) {
        Threat &threat = threats[id];
        threat.possible = AddPower(threat.possible, power);
        threat.strongest = std::max(threat.strongest, power);
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight > 0) {
            const int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            threat.likely = AddPower(threat.likely, static_cast<int>(power * static_cast<long long>(weight) / totalWeight));
        }
    }
}
"#####],
        after: r#####"            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
            const int nextLeft = available - GetArmyTransitionMovementCost(army, current, next);
            const int key = horizon * count + next;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; pending.emplace(-horizon, nextLeft, next);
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear();
}

void BeginStrategicPlanning(CCountry *country) {
"#####],
        after: r#####"    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear();
    areaThreatArmies.clear();
    enemyReach.clear(); captureRelief.clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    planningCountry = country; routeCandidates.clear();
    liveArmies.clear(); armyAreas.clear();
    const int count = g_Scene.GetNumAreas();
    threats.assign(count, Threat{}); defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
    defenseRequirements.assign(count, 0);
    pledgedPower.assign(count, 0);
    objectiveValues.assign(count, 0);
    for (int id = 0; id < count; ++id)
        objectiveValues[id] = std::min(1200, AreaObjectiveValue(country, g_Scene.GetArea(id)));
    for (int id = 0; id < count; ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->armyCount == 0) continue;
"#####],
        after: r#####"    planningCountry = country; routeCandidates.clear();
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"        if (!area || !area->info.enable || area->country != country) continue;
        const Threat &threat = threats[id];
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
    }
    for (const auto &plan : plans) {
        if (plan.kind != 0 || threats[plan.area].possible > 0) continue;
        CArea *area = g_Scene.GetArea(plan.area);
        const int reserve = area->info.areaType == CAPITAL ? std::min(60, plan.required / 5) : 0;
        defenseRequirements[plan.area] = reserve;
"#####],
        after: r#####"        if (!area || !area->info.enable || area->country != country) continue;
        const Threat &threat = threats[id];
        const int importance = Importance(country, area);
        if (threat.nextPossible <= 0 || importance < 80) continue;
        int required = threat.capture ? ExpectedEnemyPower(country, id) : FutureEnemyPower(country, id);
        if (!threat.capture && !threat.nextCapture) required /= 2;
        defenseNeeds[id] = std::max(0, required - AreaStrength(area));
        defenseRequirements[id] = required;
        defensePriorities[id] = std::min(8000LL, importance * static_cast<long long>(defenseNeeds[id]) /
                std::max(1, required) + std::min(150, defenseNeeds[id] / 2));
        auto found = std::find_if(plans.begin(), plans.end(), [&](const Objective &p) { return p.area == id && p.kind == 0; });
        if (found == plans.end()) plans.push_back({id, 0, Round(), Round() + 2, required});
        else { found->expires = Round() + 2; found->required = required; }
    }
    for (const auto &plan : plans) {
        if (plan.kind != 0 || threats[plan.area].nextPossible > 0) continue;
        CArea *area = g_Scene.GetArea(plan.area);
        const int reserve = area->info.areaType == CAPITAL ? std::min(60, plan.required / 5) : 0;
        defenseRequirements[plan.area] = reserve;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    CArea *area = g_Scene.GetArea(id);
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
"#####],
        after: r#####"    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int importance = objectiveValues[id];
    const int concentration = importance >= 2000 ? 100 : importance >= 500 ? 70 : 35;
    return std::min(threat.possible, std::max(threat.likely,
        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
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
int EnemyPowerAfterCapture(CCountry *country, int id, int captured) {
    CArea *target = g_Scene.GetArea(captured);
    if (!target || country != planningCountry || id < 0 || id >= static_cast<int>(areaThreatArmies.size()))
        return ExpectedEnemyPower(country, id);
    int possible = 0, strongest = 0;
    for (CArmy *army : areaThreatArmies[id]) {
        bool removed = false;
        for (int i = 0; i < target->armyCount; ++i) removed |= target->GetArmy(i) == army;
        if (removed) continue;
        const int power = ArmyPower(army);
        possible = AddPower(possible, power); strongest = std::max(strongest, power);
    }
    const int concentration = g_Scene.GetArea(id)->country != country ? 33 :
        objectiveValues[id] >= 2000 ? 100 : objectiveValues[id] >= 500 ? 70 : 35;
    return strongest + (possible - strongest) * concentration / 100;
}
int CapturedThreatRelief(CCountry *country, int captured) {
    if (country != planningCountry) return 0;
    const auto cached = captureRelief.find(captured);
    if (cached != captureRelief.end()) return cached->second;
    CArea *target = g_Scene.GetArea(captured);
    if (!target) return 0;
    std::set<int> relieved;
    for (int i = 0; i < target->armyCount; ++i) {
        const auto reach = enemyReach.find(target->GetArmy(i));
        if (reach != enemyReach.end()) relieved.insert(reach->second.begin(), reach->second.end());
    }
    int strongest = 0; long long combined = 0;
    for (int id : relieved) {
        CArea *area = g_Scene.GetArea(id);
        if (area->country != country || !threats[id].capture) continue;
        const int before = ExpectedEnemyPower(country, id), after = EnemyPowerAfterCapture(country, id, captured);
        const int saved = static_cast<int>((120 + objectiveValues[id] * 2LL) * std::max(0, before - after) / std::max(1, before));
        strongest = std::max(strongest, saved); combined += saved;
    }
    return captureRelief[captured] = static_cast<int>(std::min(12000LL, strongest + (combined - strongest) / 4));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    if (country != planningCountry || !area || area->country != country ||
        (!threats[area->id].capture && !threats[area->id].nextCapture)) return 0;
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = g_Scene.GetAdjacentArea(area->id, i);
        if (rear && rear->country == country && rear->armyCount == 0)
            value = std::max(value, 80 + objectiveValues[rear->id] * 2 / 3);
    }
    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required /
        (threats[area->id].capture ? 1 : 2));
}
int DefenseNeed(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseNeeds.size()) ? defenseNeeds[area] : 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"    const char *identity = GetArmyInstanceId(army);
    auto order = identity ? armyPlans.find(identity) : armyPlans.end();
    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    const int available = DefenseNeed(country, area->id) - pledgedPower[area->id] + (continuing ? ArmyPower(army) : 0);
    if (area->country == country && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
                std::max(1, available) + (continuing ? 80 : 0);
"#####],
        after: r#####"    const char *identity = GetArmyInstanceId(army);
    auto order = identity ? armyPlans.find(identity) : armyPlans.end();
    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    const int available = DefenseNeed(country, area->id);
    if (area->country == country && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
                std::max(1, available) + (continuing ? 80 : 0);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r#####"int StrategicMoveValue(CArmy *army, int target) {
    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != target) return 0;
    return std::min(180, DefensePriority(planningCountry, route->second.second) / 3);
}
}
"#####],
        after: r#####"int StrategicMoveValue(CArmy *army, int target) {
    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != target) return 0;
    CArea *goal = g_Scene.GetArea(route->second.second);
    if (!goal) return 0;
    if (goal->country == planningCountry) return std::min(5000, DefensePriority(planningCountry, goal->id));
    const int mobilize = IsHighValue(army) && !IsLowHealth(army, 0.35f) ? std::min(500, ArmyPower(army) / 2) : 0;
    return std::min(4000, AreaObjectiveValue(planningCountry, goal) / 2 + mobilize);
}
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.h",
        before: &[r#####"void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
int ExpectedEnemyPower(CCountry *country, int area);
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower);
int NextTurnMovement(CArmy *army, CArea *area);
void AssignArmyObjective(CArmy *army, int target, int horizon);
"#####],
        after: r#####"void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
int ExpectedEnemyPower(CCountry *country, int area);
int FutureEnemyPower(CCountry *country, int area);
int DefenseDeadline(CCountry *country, int area);
int EnemyPowerAfterCapture(CCountry *country, int area, int captured);
int CapturedThreatRelief(CCountry *country, int captured);
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower);
int NextTurnMovement(CArmy *army, CArea *area);
void AssignArmyObjective(CArmy *army, int target, int horizon);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIGoals.h"
#include "AIOperations.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"bool IsHighValue(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    CArmy *mutableArmy = const_cast<CArmy *>(army);

    if (mutableArmy->IsTransport()) return false;
    switch (army->basicAbilities->id) {
"#####],
        after: r#####"bool IsHighValue(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy->HasCard(COMMANDER)) return true;

    if (mutableArmy->IsTransport()) return false;
    switch (army->basicAbilities->id) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    const int benefit = static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(missing, recovery)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
    return std::min(500, benefit * (IsHighValue(army) ? 5 : 3));
}

int SafeRestValue(CArea *area, CArmy *army, int remainingMovement, int power) {
"#####],
        after: r#####"    const int benefit = static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(missing, recovery)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
    const int hpPercent = army->hp * 100 / std::max(1, army->GetMaxStrength());
    return std::min(500, benefit * (hpPercent < 35 ? 4 : hpPercent < 60 ? 2 : 1));
}

int SafeRestValue(CArea *area, CArmy *army, int remainingMovement, int power) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
    const bool kill = forecast.damage >= defender->hp;
    const bool survives = forecast.counter < army->hp;
    if (kill) score += 240;
    if (!survives) score -= 300 + UnitStrategicValue(army);
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    score += std::min(400, AreaObjectiveValue(source->country, target) *
                     std::min(defender->hp, forecast.damage) / std::max(1, defender->hp));
    if (kill && survives && ability->retainMovementOnKill && target->armyCount > 1 &&
        ability->stackSplashFalloff <= 0 &&
"#####],
        after: r#####"    int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
    const bool kill = forecast.damage >= defender->hp;
    const bool survives = forecast.counter < army->hp;
    if (kill) score += 240 + VictoryAttackValue(defender);
    if (!survives) score -= 300 + UnitStrategicValue(army) + VictoryArmyValue(army) * 2;
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    if (position == source && forecast.counter > 0) {
        const int stationed = AreaPower(source);
        const int lostPower = static_cast<int>(ArmyPower(army) *
            static_cast<long long>(std::min(army->hp, forecast.counter)) / std::max(1, army->hp));
        int damageRisk = std::max(0, DefenseLossValue(source->country, source, stationed - lostPower) -
            DefenseLossValue(source->country, source, stationed));
        if (kill && target->armyCount == 1 && ExpectedEnemyPower(source->country, source->id) > 0) damageRisk = static_cast<int>(damageRisk *
            static_cast<long long>(EnemyPowerAfterCapture(source->country, source->id, target->id)) /
            std::max(1, ExpectedEnemyPower(source->country, source->id)));
        score -= damageRisk;
    }
    score += std::min(800, AreaObjectiveValue(source->country, target) *
                     std::min(defender->hp, forecast.damage) / std::max(1, defender->hp));
    if (kill && survives && ability->retainMovementOnKill && target->armyCount > 1 &&
        ability->stackSplashFalloff <= 0 &&
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        position->info.sea == target->info.sea) {
        const int survivingPower = static_cast<int>(static_cast<long long>(ArmyPower(army)) *
                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, IncomingPower(source->country, target) - survivingPower);
        score -= std::min(1000, exposed);
        if (position == source) score -= DepartureRisk(source, army);
    }
    return score;
}
"#####],
        after: r#####"        position->info.sea == target->info.sea) {
        const int survivingPower = static_cast<int>(static_cast<long long>(ArmyPower(army)) *
                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, EnemyPowerAfterCapture(source->country, target->id, target->id) - survivingPower);
        score += AreaObjectiveValue(source->country, target) + CapturedThreatRelief(source->country, target->id);
        score -= static_cast<int>((AreaObjectiveValue(source->country, target) + UnitStrategicValue(army)) *
            static_cast<long long>(exposed) / std::max(1, exposed + survivingPower));
        if (position == source) {
            const int oldThreat = ExpectedEnemyPower(source->country, source->id);
            const int newThreat = EnemyPowerAfterCapture(source->country, source->id, target->id);
            const int exposure = DepartureRisk(source, army) + AssignedActionCost(army, target->id);
            score -= oldThreat > 0 ? static_cast<int>(exposure * static_cast<long long>(newThreat) / oldThreat) : exposure;
        }
    }
    return score;
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"int ArmyPower(CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    const long long attack = static_cast<long long>(std::max(0, army->basicAbilities->maxAttack)) *
                             army->GetNumDices() * 4;
    return static_cast<int>(std::min(1000000LL, army->hp + attack + std::max(0, army->level) * 15LL));
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
"#####],
        after: r#####"int ArmyPower(CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    const auto ability = army->basicAbilities;
    int attackBonus = GetArmyAbility(army->level)->attack + GetArmyEventAttackBonus(army);
    int defenseBonus = GetArmyAbility(army->level)->defence + GetArmyEventDefenceBonus(army);
    if (army->HasCard(COMMANDER) && army->country) {
        const auto commander = GetCommanderAbility(army->country->GetCommanderLevel());
        attackBonus += std::max(0, commander->armyAbility.attack - GetArmyAbility(army->level)->attack);
        defenseBonus += std::max(0, commander->armyAbility.defence - GetArmyAbility(army->level)->defence);
    }
    if (army->HasCard(ASSAULT)) ++attackBonus;
    if (army->HasCard(DEFENCE)) ++defenseBonus;
    const double fire = std::max(0.0, (ability->minAttack + ability->maxAttack) * 0.5 + attackBonus) *
        army->GetNumDices() * std::max(0.0f, ability->attackMultiplier);
    const double endurance = (army->hp + std::max(0, defenseBonus) * army->GetNumDices() * 3) /
        std::max(0.1f, ability->receivedDamageMultiplier);
    return static_cast<int>(std::min(1000000.0, endurance + fire *
        (ability->retainMovementOnKill ? 5 : 4)));
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    return value + approach;
}

int DepartureRisk(CArea *source, CArmy *army) {
"#####],
        after: r#####"        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    return std::min(8000, value + approach + EconomicAreaValue(area->id) + VictoryAreaValue(area));
}

int DepartureRisk(CArea *source, CArmy *army) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (target->country == country && threat <= defenders + ownPower) {
        score += SafeRestValue(target, army, army->movement - movementCost, defenders + ownPower);
    }
    return score - HoldValue(source, army);
}

void BeginActionPlanning(CCountry *country) {
"#####],
        after: r#####"    if (target->country == country && threat <= defenders + ownPower) {
        score += SafeRestValue(target, army, army->movement - movementCost, defenders + ownPower);
    }
    return score - HoldValue(source, army) - AssignedActionCost(army, target->id);
}

void BeginActionPlanning(CCountry *country) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"                int missingHp = std::max(0, army->GetMaxStrength() - army->hp);
                int benefit = unitValue + army->level * 100 + missingHp * 2 + 180;

                if (AIStrategy::IsHighValue(army)) benefit += 5000;
                if (army->level >= 3) benefit += 3000;
                if (AIStrategy::IsLowHealth(army, 0.5f)) benefit += 420 + missingHp * 2;
                if (card != nullptr &&
                    AIStrategy::CanAffordCardWithReserve(curCountry, card, false) &&
"#####],
        after: r#####"                int missingHp = std::max(0, army->GetMaxStrength() - army->hp);
                int benefit = unitValue + army->level * 100 + missingHp * 2 + 180;

                const int opportunity = AIStrategy::UnitBattleOpportunity(army);
                benefit += std::min(4000, opportunity);
                if (AIStrategy::IsHighValue(army)) benefit += 240;
                if (army->level >= 3) benefit += 180;
                if (!AIStrategy::IsFrontline(curCountry, areaId) && opportunity == 0) benefit /= 3;
                if (AIStrategy::IsLowHealth(army, 0.5f)) benefit += 420 + missingHp * 2;
                if (card != nullptr &&
                    AIStrategy::CanAffordCardWithReserve(curCountry, card, false) &&
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        if (bestValue > 3100 * 12 / (cost + 6)) break;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr || !area->info.enable) continue;
        if (current != AreaID && area->armyCount == 0 && AIStrategy::IsRemote(army)) {
"#####],
        after: r#####"        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        if (bestValue > 12000 * 12 / (cost + 6)) break;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr || !area->info.enable) continue;
        if (current != AreaID && area->armyCount == 0 && AIStrategy::IsRemote(army)) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/BattleVictoryConditions.cpp",
        before: &[r#####"    ValidateRuntimeObjective(g_currentConfig.greatVictory, loadedGame, "greatVictory");
}

bool IsBattleVictoryConditionMet(CGameManager *manager, bool greatVictory) {
    if (manager == nullptr) return false;
    if (!g_currentConfig.active
"#####],
        after: r#####"    ValidateRuntimeObjective(g_currentConfig.greatVictory, loadedGame, "greatVictory");
}

void CollectBattleAiObjectives(std::vector<int> &areas, std::vector<std::string> &armies) {
    if (g_GameManager.gameMode != CGameManager::CAMPAIGN || !g_currentConfig.active ||
        g_currentConfig.series != g_GameManager.campaignSeriesId || g_currentConfig.level != g_GameManager.campaignLevelId) return;
    const auto &goal = g_currentConfig.victory;
    if (!goal.valid) return;
    if (goal.kind == VictoryConditionKind::OccupyArea) areas.push_back(goal.areaId);
    if (goal.kind == VictoryConditionKind::DefeatArmy) armies.push_back(goal.armyInstanceId);
}

bool IsBattleVictoryConditionMet(CGameManager *manager, bool greatVictory) {
    if (manager == nullptr) return false;
    if (!g_currentConfig.active
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/BattleVictoryConditions.h",
        before: &[r#####"#define REMAKE_BATTLE_VICTORY_CONDITIONS_H

#include <cstddef>

struct CGameManager;
struct CCountry;

CCountry *BattleObjectivePlayer(CGameManager *manager);
void InitializeBattleVictoryConditions(CGameManager *manager, bool loadedGame);
bool IsBattleVictoryConditionMet(CGameManager *manager, bool greatVictory);
void FormatBattleVictoryConditionDescription(
"#####],
        after: r#####"#define REMAKE_BATTLE_VICTORY_CONDITIONS_H

#include <cstddef>
#include <string>
#include <vector>

struct CGameManager;
struct CCountry;

CCountry *BattleObjectivePlayer(CGameManager *manager);
void CollectBattleAiObjectives(std::vector<int> &areas, std::vector<std::string> &armies);
void InitializeBattleVictoryConditions(CGameManager *manager, bool loadedGame);
bool IsBattleVictoryConditionMet(CGameManager *manager, bool greatVictory);
void FormatBattleVictoryConditionDescription(
"#####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r#####"            "你独立决定本国每支部队的全部主动行动。本地仅校验规则与执行，不会代你选择目标、寻求战术、招募或补充任何行动。每回合可连续多次请求，每批执行后重新提供真实战况和feedback，由你继续决策。第一次回复制定本回合战略及人物发言；lastCommand.round等于round且已有发言时，保留原发言，只返回更新的memory和actions，其余文字留空，避免每批重复长篇叙述。战报是权威状态，memory仅供参考；hidden地区军力未知。" +
            "planningAhead为true表示正在为本国即将到来的回合提前规划，国家行动顺序不会改变。此时本国部队的movement、active为null，待正式回合按兵种、运输与事件规则刷新，不能误判全军无法行动；legalDeferred表示合法动作样例要等回合开始才能确定，不代表没有行动。经济与卡牌数据是结算前现值，收入、维护、研究、冷却和事件仍按原顺序发生，不预支尚未收到的收入。以战略目标和有把握的关键部署为主；不要因未刷新而hold全军或end。轮到本国后系统会核对战况并实时验证每条命令，重大变化时重新规划。" +
            "resumingSavedBattle为true时是在继续存档中的同一场战争；结合memory、lastCommand的原计划、情绪、战略目标和已执行进度延续指挥。lastCommand可能属于当前尚未结束的回合，仅安排当前仍可行动的部队，不重放已经执行的招募、调动或攻击；旧uid与旧敌情不得替代本次战报。没有历史记忆的旧存档直接根据当前战况续战，不编造过去。" +
            "先阅读mechanics、各国defeat和playerObjectives，辨明盟友与战争状态，制定获胜路径；保护决定本国存亡的首都/核心/领土/部队。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "regions覆盖全图，battlefield只是重点战场摘要，legal样例不是全部合法行动。ownUnitCount和activeUnitCount是本国部队总数及仍激活数量，queryResult默认给出本国地块第一页。必须关注所有部队，不能用摘要省略代替全军决策。" +
            "每次部署先预判可见敌军下个回合恢复行动力后的可达位置和移动后攻击范围：按有向links逐边累加entry费用，应用crossCountry、海陆运输、射程与外交限制，不能只看相邻地块。区分可能到达与最可能进攻，优先分析首都、城市、工业、资源产地和通往这些地点的防线缺口；同一敌军不能同时计作向多个方向投入的完整兵力。hidden区域保持未知，不虚构敌人或断言安全。" +
"#####],
        after: r#####"            "你独立决定本国每支部队的全部主动行动。本地仅校验规则与执行，不会代你选择目标、寻求战术、招募或补充任何行动。每回合可连续多次请求，每批执行后重新提供真实战况和feedback，由你继续决策。第一次回复制定本回合战略及人物发言；lastCommand.round等于round且已有发言时，保留原发言，只返回更新的memory和actions，其余文字留空，避免每批重复长篇叙述。战报是权威状态，memory仅供参考；hidden地区军力未知。" +
            "planningAhead为true表示正在为本国即将到来的回合提前规划，国家行动顺序不会改变。此时本国部队的movement、active为null，待正式回合按兵种、运输与事件规则刷新，不能误判全军无法行动；legalDeferred表示合法动作样例要等回合开始才能确定，不代表没有行动。经济与卡牌数据是结算前现值，收入、维护、研究、冷却和事件仍按原顺序发生，不预支尚未收到的收入。以战略目标和有把握的关键部署为主；不要因未刷新而hold全军或end。轮到本国后系统会核对战况并实时验证每条命令，重大变化时重新规划。" +
            "resumingSavedBattle为true时是在继续存档中的同一场战争；结合memory、lastCommand的原计划、情绪、战略目标和已执行进度延续指挥。lastCommand可能属于当前尚未结束的回合，仅安排当前仍可行动的部队，不重放已经执行的招募、调动或攻击；旧uid与旧敌情不得替代本次战报。没有历史记忆的旧存档直接根据当前战况续战，不编造过去。" +
            "先阅读mechanics、各国defeat和playerObjectives，辨明盟友与战争状态，以赢得实际对局为第一准则。按各国真实败亡条件计算最后核心、最后陆地或最后部队的重要性；明确己方必须保住与敌方可被终结的目标，不把所有首都当成同一种胜败规则，也不能替敌方完成其专属目标。" +
            "每轮为关键地块列出敌军最早到达回合、可投入兵力、现有守军、能及时抵达的增援和缺口；两回合以后才到的部队不能冒充当前守军。同一支部队只承担当前能兼容的任务。攻下高收入、工业、资源或胜利目标后立即安排接防；出兵之前确认守军替换已到位，或消灭来敌后确实解除威胁。" +
            "指挥官与高级单位是机动主力，不能因为珍贵就长期留在大后方、满血待命或守低威胁地点。比较其突破、集火、救援、反击与驻防贡献；普通部队足以守住时轮换主力，只有主力能挽救关键点时果断救援。依据实际攻击加成、射程、剩余战力和恢复收益决定整补，禁止为补少量血量放弃决定性机会，也不作必败冲锋。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "regions覆盖全图，battlefield只是重点战场摘要，legal样例不是全部合法行动。ownUnitCount和activeUnitCount是本国部队总数及仍激活数量，queryResult默认给出本国地块第一页。必须关注所有部队，不能用摘要省略代替全军决策。" +
            "每次部署先预判可见敌军下个回合恢复行动力后的可达位置和移动后攻击范围：按有向links逐边累加entry费用，应用crossCountry、海陆运输、射程与外交限制，不能只看相邻地块。区分可能到达与最可能进攻，优先分析首都、城市、工业、资源产地和通往这些地点的防线缺口；同一敌军不能同时计作向多个方向投入的完整兵力。hidden区域保持未知，不虚构敌人或断言安全。" +
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.h",
        before: &[],
        after: r#####"#pragma once
struct CCountry;
struct CArea;
struct CArmy;
namespace AIStrategy {
void RefreshVictoryPriorities(CCountry *country);
void ResetVictoryPriorities();
int VictoryAreaValue(CArea *area);
int VictoryArmyValue(CArmy *army);
int VictoryAttackValue(CArmy *army);
int EconomicAreaValue(int area);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "AIGoals.h"
#include "../GameplayRulesInternal.h"
#include "../BattleVictoryConditions.h"
#include "../DiplomacySystem.h"
#include <algorithm>
#include <map>
#include <vector>

namespace AIStrategy {
namespace {
std::vector<int> areaValues, economicValues;
std::map<CArmy *, int> armyValues;
std::map<CArmy *, int> attackValues;
void ArmyGoal(CCountry *country, CCountry *player, CArmy *army, int value) {
    armyValues[army] = std::max(armyValues[army], value);
    // An opponent must not complete the player's eliminate-unit objective for them.
    if (country != player && !AreDiplomaticAllies(country, player) && army->country != country &&
        !AreDiplomaticAllies(country, army->country)) attackValues[army] = -value;
}
bool Core(CCountry *country, CArea *area) {
    if (area->info.sea) return false;
    if (country->defeatType == LEGACY_CORE) return area->info.areaType != NORMAL;
    if (country->defeatType == CAPITALLOST)
        return area->info.areaType != NORMAL && area->info.areaType != NORMAL_CITY && area->info.areaType != LARGE_CITY;
    if (country->defeatType == CORE)
        return area->info.areaType == CAPITAL || area->info.areaType == NORMAL_CITY || area->info.areaType == LARGE_CITY;
    return country->defeatType != ARMY;
}
void AddArea(int id, int value) {
    if (id >= 0 && id < static_cast<int>(areaValues.size())) areaValues[id] = std::max(areaValues[id], value);
}
}
void ResetVictoryPriorities() { areaValues.clear(); economicValues.clear(); armyValues.clear(); attackValues.clear(); }
void RefreshVictoryPriorities(CCountry *country) {
    areaValues.assign(g_Scene.GetNumAreas(), 0); economicValues.assign(areaValues.size(), 0); armyValues.clear(); attackValues.clear();
    std::map<std::string, CArmy *> identities;
    for (CCountry *owner : g_GameManager.allCountry) {
        if (!owner || owner->defeated) continue;
        std::vector<CArea *> cores;
        std::vector<CArmy *> armies;
        for (int id : owner->areaIdList) {
            CArea *area = g_Scene.GetArea(id);
            if (!area || !area->info.enable || area->country != owner) continue;
            if (Core(owner, area)) cores.push_back(area);
            for (int i = 0; i < area->armyCount; ++i) {
                CArmy *army = area->GetArmy(i);
                if (!army || army->hp <= 0) continue;
                armies.push_back(army);
                if (const char *id = GetArmyInstanceId(army)) identities[id] = army;
            }
        }
        for (CArea *area : cores) AddArea(area->id, cores.size() == 1 ? 6000 :
            owner->defeatType == CORE || owner->defeatType == CAPITALLOST || owner->defeatType == LEGACY_CORE
                ? 1200 + 2400 / static_cast<int>(cores.size()) : 0);
        if (owner->defeatType == ARMY) for (CArmy *army : armies)
            armyValues[army] = armies.size() == 1 ? 6000 : 1200 / static_cast<int>(armies.size());
    }
    const auto scenario = Gameplay::CurrentScenario();
    if (scenario && Gameplay::runtime.initialized && Gameplay::runtime.valid) {
        for (const auto &resource : Gameplay::config.resources) {
            if (!Gameplay::ResourceEnabled(resource.id)) continue;
            const int stock = GameplayResourceStock(country, resource.id);
            const int income = GameplayCountryIncome(country, resource.id);
            const int scarcity = stock < std::max(10, income * 2) ? 80 : 35;
            for (int id = 0; id < g_Scene.GetNumAreas(); ++id)
                economicValues[id] += static_cast<int>(std::min(1200LL,
                    std::max(0, GameplayAreaIncome(id, resource.id)) * static_cast<long long>(scarcity)));
        }
        CCountry *player = GameplayObjectivePlayer(&g_GameManager);
        if (player && (player == country || AreDiplomaticAllies(player, country) ||
            CanCountryInitiateAttack(country, player, IsDiplomacyAiControlled(country)))) {
            for (const auto &condition : scenario->victory.conditions) {
                if (!scenario->victory.active) break;
                const auto state = Gameplay::runtime.goals.find("victory:" + condition.id);
                if (state == Gameplay::runtime.goals.end() || state->second.failed) continue;
                if (condition.kind != "holdAreas" && condition.turns > 0 &&
                    g_GameManager.currentTurnNumMinusOne + 1 > condition.turns) continue;
                for (int id : state->second.areas)
                    AddArea(id, condition.kind == "holdAreas" ? 6000 : 2400 + 1800 / std::max(1, static_cast<int>(state->second.areas.size())));
                for (const auto &id : condition.armies) {
                    const auto found = identities.find(id);
                    if (found != identities.end()) ArmyGoal(country, player, found->second, 5000);
                }
                if (condition.kind == "resources" && player == country) for (const auto &goal : condition.resources) {
                    const int missing = std::max(0, goal.second - GameplayResourceStock(country, goal.first));
                    if (!missing) continue;
                    for (int id = 0; id < g_Scene.GetNumAreas(); ++id)
                        economicValues[id] += static_cast<int>(std::min(1600LL,
                            std::min(missing, std::max(0, GameplayAreaIncome(id, goal.first)) * 3) * 1600LL / missing));
                }
            }
        }
    }
    if (!HasGameplayVictoryRules()) {
        std::vector<int> areas; std::vector<std::string> armies;
        CollectBattleAiObjectives(areas, armies);
        CCountry *player = BattleObjectivePlayer(&g_GameManager);
        if (player && (player == country || AreDiplomaticAllies(player, country) ||
            CanCountryInitiateAttack(country, player, IsDiplomacyAiControlled(country)))) {
            for (int id : areas) AddArea(id, 6000);
            for (const auto &id : armies) {
                const auto found = identities.find(id);
                if (found != identities.end()) ArmyGoal(country, player, found->second, 6000);
            }
        }
    }
}
int VictoryAreaValue(CArea *area) { return area && area->id >= 0 && area->id < static_cast<int>(areaValues.size()) ? areaValues[area->id] : 0; }
int VictoryArmyValue(CArmy *army) { const auto found = armyValues.find(army); return found == armyValues.end() ? 0 : found->second; }
int VictoryAttackValue(CArmy *army) { const auto found = attackValues.find(army); return found == attackValues.end() ? VictoryArmyValue(army) : found->second; }
int EconomicAreaValue(int id) { return id >= 0 && id < static_cast<int>(economicValues.size()) ? std::min(2000, economicValues[id]) : 0; }
}
"#####,
    },
];
