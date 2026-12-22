use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r####"
#endif
"####],
        after: r####"
#include <utility>
#include <vector>

namespace AIStrategy {
void BeginActionPlanning(CCountry *country);
const std::vector<std::pair<int, int>> &AttackOptions(CArmy *army);
int HoldValue(CArea *area, CArmy *army);
int AreaObjectiveValue(CCountry *country, CArea *area);
int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost);
int DepartureRisk(CArea *source, CArmy *army);
int ArmyPower(CArmy *army);
int FiringPositionValue(CArea *source, CArea *position, int armyIndex);
}

#endif
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r####"#include "../UnitMaintenance.h""####],
        after: r####"#include "../UnitMaintenance.h"
#include "../GameplayRules.h"
#include "../AreaMovementCost.h"
#include "../MedalRules.h"
#include "../ConquestScenarioEvents.h"
#include <map>"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r####"superiorAreas * 2 >= threatenedAreas"####],
        after: r####"superiorAreas * 2 < threatenedAreas"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r####"bool IsMarkedAttackCandidate(int areaId, int targetAreaId, int armyIndex) {
    return g_attackCandidateMarks.find(
            std::make_tuple(areaId, targetAreaId, armyIndex)) != g_attackCandidateMarks.end();
}

}
"####],
        after: r####"bool IsMarkedAttackCandidate(int areaId, int targetAreaId, int armyIndex) {
    return g_attackCandidateMarks.find(
            std::make_tuple(areaId, targetAreaId, armyIndex)) != g_attackCandidateMarks.end();
}

}

namespace AIStrategy {
namespace {
struct BattleEstimate {
    int damage = 0;
    int counter = 0;
    int gain = 0;
    int loss = 0;
};
struct PlannedAttack {
    CArea *source;
    CArea *target;
    CArmy *army;
    BattleEstimate estimate;
};
std::map<CArmy *, std::vector<std::pair<int, int>>> g_tacticalAttacks;
std::map<std::pair<CCountry *, int>, int> g_incomingPower;
std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
    std::vector<int> candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) candidates = g_tacticalEnemies;
    else if (graphRange) candidates = CActionAssist::Instance()->getSpecialRangeNeighbourIds(
            position->id, std::max(1, army->basicAbilities->minRange), army->basicAbilities->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        candidates.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](int id) {
        return graphRange ? !CActionAssist::Instance()->aiCheckAttackable(position->id, id, index, source->id) :
                !g_Scene.CheckAttackableFrom(source->id, position->id, id, index);
    }), candidates.end());
    return candidates;
}

int DamageValue(CArmy *army, int damage) {
    if (army == nullptr || army->hp <= 0) return 0;
    return static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(army->hp, damage)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
}

int MeanDamage(CArmy *army, int extra, int defence, int targetDice, float multiplier) {
    const double minimum = std::max(0, army->basicAbilities->minAttack);
    const double maximum = std::max(minimum, static_cast<double>(army->basicAbilities->maxAttack));
    const double raw = ((minimum + maximum) * 0.5 + extra) * army->GetNumDices() -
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
        CCountry *owner = source->country;
        ArmyDef *air = CObjectDef::Instance()->GetArmyDef(AIRSTRIKE_ARMY, owner->name);
        const int bonus = GetMedalLevelRule(AIR_FORCE_MEDAL,
                owner->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const double minimum = std::max(0, (air != nullptr ? air->minAttack : 0) + bonus);
        const double maximum = std::max(minimum, static_cast<double>((air != nullptr ? air->maxAttack : 0) + bonus));
        const double mean = (minimum + maximum) * 0.5;
        result.damage = static_cast<int>(mean * (target->installationType == ANTIAIRCRAFT ? 1.5 :
                target->installationType == RADAR ? 2.5 : 5.0));
    } else {
        int attack, defence, counterAttack, counterDefence;
        float rate, counterRate;
        std::tie(attack, defence, rate) = fight.GetAttackDmgParameters(army, defender, source, target);
        std::tie(counterAttack, counterDefence, counterRate) = fight.GetCounterDmgParameters(army, defender, source, target);
        result.damage = MeanDamage(army, attack, counterDefence, defender->GetNumDices(), rate);
        fight.CheckCounter(army, defender, target);
        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            result.counter = MeanDamage(defender, counterAttack, defence, army->GetNumDices(), counterRate);
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defender->hp)
                result.counter = std::min(1000000, result.counter * 2);
        }
    }
    result.gain = DamageValue(defender, result.damage);
    result.loss = DamageValue(army, result.counter);
    if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0.0f) {
        for (int i = 1; i < target->armyCount; ++i) {
            const float rate = std::max(0.0f, 1.0f - i / ability->stackSplashFalloff);
            result.gain += DamageValue(target->GetArmy(i), static_cast<int>(result.damage * rate));
        }
    }
    if (ability->adjacentSplashPercent > 0) {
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
    }
    return result;
}

int AreaPower(CArea *area, CArmy *excluded = nullptr) {
    int value = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (army != excluded) value += ArmyPower(army);
    }
    return value;
}

int IncomingPower(CCountry *country, CArea *target) {
    const auto key = std::make_pair(country, target->id);
    auto found = g_incomingPower.find(key);
    if (found != g_incomingPower.end()) return found->second;
    std::map<int, int> sources;
    for (int neighbor : GetIncomingAdjacentAreaIDs(&g_Scene, target->id)) {
        CArea *via = g_Scene.GetArea(neighbor);
        if (via == nullptr || !via->info.enable) continue;
        if (IsIncomingEnemy(country, via)) sources[neighbor] = 0;
        if (via->armyCount != 0 || via->info.sea != target->info.sea) continue;
        for (int from : GetIncomingAdjacentAreaIDs(&g_Scene, neighbor)) {
            CArea *enemy = g_Scene.GetArea(from);
            if (!IsIncomingEnemy(country, enemy) || !enemy->info.enable ||
                !CanCountryOccupyTerritory(enemy->country, via->country, true)) continue;
            const int cost = GetAreaTransitionMovementCost(from, neighbor) +
                             GetAreaTransitionMovementCost(neighbor, target->id);
            auto old = sources.find(from);
            if (old == sources.end() || cost < old->second) sources[from] = cost;
        }
    }
    int power = 0;
    for (const auto &entry : sources) {
        CArea *enemy = g_Scene.GetArea(entry.first);
        for (int i = 0; i < enemy->armyCount; ++i) {
            CArmy *army = enemy->GetArmy(i);
            if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0 || army->IsTransport()) continue;
            if (entry.second > army->basicAbilities->movement) continue;
            if (entry.second > 0 && (army->IsNavy() != target->info.sea)) continue;
            power += ArmyPower(army) * (entry.second > 0 ? 3 : 4) / 4;
        }
    }
    g_incomingPower.emplace(key, power);
    return power;
}
}

int ArmyPower(CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    const long long attack = static_cast<long long>(std::max(0, army->basicAbilities->maxAttack)) *
                             army->GetNumDices() * 4;
    return static_cast<int>(std::min(1000000LL, army->hp + attack + std::max(0, army->level) * 15LL));
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
    int value = std::min(1200, std::max(0, CActionAssist::Instance()->calcAreaValue(area)) * 2);
    int approach = 0;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    return value + approach;
}

int DepartureRisk(CArea *source, CArmy *army) {
    const int threat = IncomingPower(source->country, source);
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
    return std::min(1400, addedGap * 2 + (remaining == 0 ? 200 + importance : 0));
}

int HoldValue(CArea *area, CArmy *army) {
    const int maxHp = std::max(1, army->GetMaxStrength());
    const int recovery = static_cast<int>(std::max(0LL, 100LL - army->hp * 100LL / maxHp));
    return recovery > 25 ? recovery * (IsHighValue(army) ? 4 : 2) +
            (area->GetCityLevel() > 0 ? 60 : 0) : 0;
}

int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    CCountry *country = source->country;
    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    int score = -30 - movementCost * 20 - DepartureRisk(source, army);
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += AreaObjectiveValue(country, target) + (IsEnemy(country, target) ? 35 : 10);
    if (target->country == country && threat > defenders)
        score += std::min(650, std::min(ownPower, threat - defenders) * 2) +
                 std::min(300, AreaObjectiveValue(country, target) / 2);
    score -= std::min(1000, std::max(0, threat - defenders - ownPower));
    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        if (sourceDanger > 0 && threat <= defenders) score += std::min(800, sourceDanger * 2);
    }
    if (IsLowHealth(army, 0.35f) && target->country == country && threat <= defenders) {
        const int sourceThreat = IncomingPower(country, source);
        if (sourceThreat > 0) score += 400 + std::min(400, sourceThreat);
        if (target->GetCityLevel() > source->GetCityLevel()) score += 140;
    }
    return score - HoldValue(source, army);
}

void BeginActionPlanning(CCountry *country) {
    g_tacticalAttacks.clear();
    g_incomingPower.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (area != nullptr && area->info.enable && area->armyCount > 0 && IsEnemy(country, area))
            g_tacticalEnemies.push_back(id);
    }
    std::vector<PlannedAttack> attacks;
    std::map<int, long long> focusedDamage;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (source == nullptr || source->country != country || !source->info.enable) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (army == nullptr || !army->active || army->movement <= 0 ||
                army->basicAbilities == nullptr || army->IsTransport()) continue;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            for (int targetId : LegalAttackTargets(source, source, index)) {
                CArea *target = g_Scene.GetArea(targetId);
                BattleEstimate estimate = EstimateBattle(source, army, target);
                if (estimate.damage <= 0) continue;
                attacks.push_back({source, target, army, estimate});
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    focusedDamage[targetId] += estimate.damage;
            }
        }
    }
    for (const auto &attack : attacks) {
        CArmy *defender = attack.target->GetArmy(0);
        const auto &forecast = attack.estimate;
        int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
        const bool kill = forecast.damage >= defender->hp;
        if (kill) score += 240;
        if (forecast.counter >= attack.army->hp) score -= 300 + UnitStrategicValue(attack.army);
        if (forecast.counter == 0 && forecast.damage > 1) score += 120;
        if (focusedDamage[attack.target->id] >= defender->hp && forecast.damage > 1) score += 180;
        score += std::min(400, AreaObjectiveValue(country, attack.target) *
                         std::min(defender->hp, forecast.damage) / std::max(1, defender->hp));
        if (kill && attack.target->armyCount == 1 && attack.army->basicAbilities->canOccupy &&
            !attack.army->basicAbilities->UsesAirstrikeAttack() &&
            attack.army->basicAbilities->stackSplashFalloff <= 0 &&
            attack.source->info.sea == attack.target->info.sea)
            score -= DepartureRisk(attack.source, attack.army) / 2;
        score -= HoldValue(attack.source, attack.army);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
    }
}

const std::vector<std::pair<int, int>> &AttackOptions(CArmy *army) {
    static const std::vector<std::pair<int, int>> empty;
    auto found = g_tacticalAttacks.find(army);
    return found == g_tacticalAttacks.end() ? empty : found->second;
}

int FiringPositionValue(CArea *source, CArea *position, int armyIndex) {
    CArmy *army = source->GetArmy(armyIndex);
    if (army == nullptr || army->IsTransport()) return 0;
    const auto key = std::make_pair(army, position->id);
    auto found = g_firingPositions.find(key);
    if (found != g_firingPositions.end()) return found->second;
    int current = 0;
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
}
}
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r####"int CActionAssist::searchNodeByID(int AreaID, int ArmyIndex) {
    const int count = g_Scene.GetNumAreas();
    if (AreaID < 0 || AreaID >= count) return -1;
    CArea *startArea = g_Scene.GetArea(AreaID);
    CArmy *army = startArea != nullptr ? startArea->GetArmy(ArmyIndex) : nullptr;
    if (army == nullptr || army->basicAbilities == nullptr || !startArea->info.enable) return -1;
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    std::vector<int> costs(count, -1), firstStep(count, -1);
    costs[AreaID] = 0;
    pending.push({0, AreaID});
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr) continue;
        if (current != AreaID && this->getAlliance(AreaID, current, ENEMY)) {
            if (army->IsNavy()) {
                if (!area->info.sea) {
                    this->targetNodeType = area->armyCount > 0 ? 3 : 1;
                    return firstStep[current];
                }
                if (area->info.areaType == AREA_TYPE::PORT) {
                    this->targetNodeType = 2;
                    return firstStep[current];
                }
            } else if (!area->info.sea) {
                this->targetNodeType = this->calcAreaValue(area) > 80 ? 3 : area->armyCount > 0 ? 2 : 1;
                return firstStep[current];
            }
        }

        if (current != AreaID && area->armyCount > 0 && area->country != startArea->country) continue;
        for (int index = 0; index < g_Scene.GetNumAdjacentAreas(current); ++index) {
            const int next = g_Scene.GetAdjacentAreaID(current, index);
            if (next < 0 || next >= count) continue;
            const bool canMove = current == AreaID
                ? this->aiCheckMoveable(current, next, ArmyIndex, AreaID)
                : AIStrategy::CanPlanMoveTo(current, next, ArmyIndex, AreaID);
            const bool canAttack = !canMove && this->aiCheckAttackable(current, next, ArmyIndex, AreaID);
            if (!canMove && !canAttack) continue;
            const int nextCost = cost + (canMove ? GetAreaTransitionMovementCost(current, next) : 1);
            if (costs[next] >= 0 && costs[next] <= nextCost) continue;
            costs[next] = nextCost;
            firstStep[next] = current == AreaID ? next : firstStep[current];
            pending.push({nextCost, next});
        }
    }
    return -1;
}

"####,
            r####"int CActionAssist::searchNodeByID(int AreaID, int ArmyIndex) {
    const int count = g_Scene.GetNumAreas();
    if (AreaID < 0 || AreaID >= count) return -1;
    CArea *startArea = g_Scene.GetArea(AreaID);
    CArmy *army = startArea != nullptr ? startArea->GetArmy(ArmyIndex) : nullptr;
    if (army == nullptr || army->basicAbilities == nullptr || !startArea->info.enable) return -1;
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
    firstStep[AreaID] = -1;
    visited[AreaID] = generation;
    pending.push({0, AreaID});
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr) continue;
        if (current != AreaID && this->getAlliance(AreaID, current, ENEMY)) {
            if (army->IsNavy()) {
                if (!area->info.sea) {
                    this->targetNodeType = area->armyCount > 0 ? 3 : 1;
                    return firstStep[current];
                }
                if (area->info.areaType == AREA_TYPE::PORT) {
                    this->targetNodeType = 2;
                    return firstStep[current];
                }
            } else if (!area->info.sea) {
                this->targetNodeType = this->calcAreaValue(area) > 80 ? 3 : area->armyCount > 0 ? 2 : 1;
                return firstStep[current];
            }
        }

        if (current != AreaID && area->armyCount > 0 && area->country != startArea->country) continue;
        for (int index = 0; index < g_Scene.GetNumAdjacentAreas(current); ++index) {
            const int next = g_Scene.GetAdjacentAreaID(current, index);
            if (next < 0 || next >= count) continue;
            const bool canMove = current == AreaID
                ? this->aiCheckMoveable(current, next, ArmyIndex, AreaID)
                : AIStrategy::CanPlanMoveTo(current, next, ArmyIndex, AreaID);
            const bool canAttack = !canMove && this->aiCheckAttackable(current, next, ArmyIndex, AreaID);
            if (!canMove && !canAttack) continue;
            const int nextCost = cost + (canMove ? GetAreaTransitionMovementCost(current, next) : 1);
            if (visited[next] == generation && costs[next] <= nextCost) continue;
            visited[next] = generation;
            costs[next] = nextCost;
            firstStep[next] = current == AreaID ? next : firstStep[current];
            pending.push({nextCost, next});
        }
    }
    return -1;
}

"####],
        after: r####"int CActionAssist::searchNodeByID(int AreaID, int ArmyIndex) {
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
            if (value > bestValue) {
                bestValue = value;
                bestCost = cost;
                bestStep = firstStep[current];
                if (firstGoalCost < 0) firstGoalCost = cost;
            }
        }
        if (current != AreaID && AIStrategy::IsEnemy(start->country, area)) {
            if (firstStep[current] == current && area->armyCount > 0) continue;
            const int objective = AIStrategy::AreaObjectiveValue(start->country, area);
            int value = objective + (area->armyCount > 0 ? 260 : 20);
            if (army->IsNavy() && !area->info.sea && area->armyCount == 0 && area->info.areaType != PORT) value = 0;
            if (value > 20 && firstGoalCost < 0) firstGoalCost = cost;
            value = value * 12 / (cost + 6);
            if (value > bestValue || (value == bestValue && cost < bestCost)) {
                bestValue = value;
                bestCost = cost;
                bestStep = firstStep[current];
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
            const int nextCost = cost + (canMove ? GetAreaTransitionMovementCost(current, next) : 1);
            if (visited[next] == generation && costs[next] <= nextCost) continue;
            visited[next] = generation;
            costs[next] = nextCost;
            firstStep[next] = current == AreaID ? next : firstStep[current];
            pending.push({nextCost, next});
        }
    }
    this->targetNodeType = std::min(9, bestValue / 60);
    return bestStep;
}

"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r####"int CActionAI::setArmyAction(struct CArea *inArea) {
    if (inArea == nullptr) return -1;
    int areaId = inArea->id;
    int inArmyCount = inArea->armyCount;
    int selectedArmyIdx = -1;
    int selectedPriority = INT_MIN;
    for (int i = 0; i< inArmyCount; i++){
        CArmy* army = inArea->GetArmy(i);
        if (army != nullptr && army->active) {
            int priority = ArmyActionPriority(this->currentCountry, areaId, army);
            if (priority > selectedPriority) {
                selectedPriority = priority;
                selectedArmyIdx = i;
            }
        }
    }
    if (selectedArmyIdx != -1 ) {
        CActionAssist* actionAssist = CActionAssist::Instance();

        actionAssist->actionToNextArea(0x1000, areaId, selectedArmyIdx, 1);

        actionAssist->actionToNextArea(0x2000, areaId, selectedArmyIdx, 1);

        actionAssist->actionToNextArea(0x3000, areaId, selectedArmyIdx, 1);

        actionAssist->actionToNextArea(0x4000, areaId, selectedArmyIdx, 1);
    }
    return selectedArmyIdx;
}

"####],
        after: r####"int CActionAI::setArmyAction(struct CArea *inArea) {
    if (inArea == nullptr) return -1;
    int first = -1;
    CActionAssist *assist = CActionAssist::Instance();
    for (int index = 0; index < inArea->armyCount; ++index) {
        CArmy *army = inArea->GetArmy(index);
        if (army == nullptr || !army->active) continue;
        if (first < 0) first = index;
        assist->actionToNextArea(0x1000, inArea->id, index, 1);
        assist->actionToNextArea(0x3000, inArea->id, index, 1);
        assist->actionToNextArea(0x2000, inArea->id, index, 1);
        assist->actionToNextArea(0x4000, inArea->id, index, 1);
    }
    return first;
}

"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r####"void CActionAI::moveAndAttack() {
    if (this->action)return;
    CCountry* curCountry = this->currentCountry;
    if (curCountry == nullptr) return;
    std::vector<std::pair<int, int>> orderedAreas;
    orderedAreas.reserve(curCountry->areaIdList.size());
    for (int areaId: curCountry->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || !area->IsActive() || area->armyCount <= 0) continue;
        int areaPriority = INT_MIN;
        for (int armyIndex = 0; armyIndex < area->armyCount; armyIndex++) {
            areaPriority = std::max(areaPriority, ArmyActionPriority(
                    curCountry, areaId, area->GetArmy(armyIndex)));
        }
        if (areaPriority != INT_MIN) orderedAreas.emplace_back(areaPriority, areaId);
    }
    std::stable_sort(orderedAreas.begin(), orderedAreas.end(),
                     [](const std::pair<int, int> &left, const std::pair<int, int> &right) {
                         return left.first > right.first;
                     });

    for (const std::pair<int, int> &orderedArea: orderedAreas){
        int areaId = orderedArea.second;

        AIStrategy::ClearAttackCandidateMarks();
        CActionAssist::Instance()->actionToNextAreaTargetIdList.clear();
        CArea* area = g_Scene.GetArea(areaId);
        if (area == nullptr) continue;
        if (area->IsActive() && area->armyCount > 0 ){

            int activeArmyIdx = this->setArmyAction(area);
            if (activeArmyIdx != -1 ) {
                CActionAssist* actionAssist = CActionAssist::Instance();
                if ( !actionAssist->actionToNextAreaTargetIdList.empty()){

                    unsigned int maxValueNodeId = this->getMaxId();
                    CArea* maxValArea = g_Scene.GetArea(
                            actionAssist->actionToNextAreaTargetIdList[maxValueNodeId].actionToNextAreaTargetId);
                    if (maxValArea == nullptr) {
                        actionAssist->actionNode.cardId = INVALID_CARD;
                        actionAssist->actionNode.actionType = ActionNode::MOVE_NODE;
                        actionAssist->actionNode.armyIndex = activeArmyIdx;
                        actionAssist->actionNode.startAreaId = area->id;
                        actionAssist->actionNode.targetAreaId = area->id;
                        actionAssist->actionNode.x1888 = 0;
                        this->action = true;
                        return;
                    }
                    bool forcedAttack = AIStrategy::IsMarkedAttackCandidate(
                            area->id, maxValArea->id, activeArmyIdx);
                    bool friendlyTarget = maxValArea->armyCount <= 0 ||
                                          AIStrategy::IsFriendly(curCountry, maxValArea);
                    if (forcedAttack || !friendlyTarget) {

                        actionAssist->actionNode.actionType = ActionNode::ATTACK_NODE;
                    } else {

                        actionAssist->actionNode.actionType = ActionNode::MOVE_NODE;
                    }
                    actionAssist->actionNode.startAreaId = area->id;
                    actionAssist->actionNode.targetAreaId = maxValArea->id;
                    actionAssist->actionNode.x1888 = 0;
                    actionAssist->actionNode.armyIndex = activeArmyIdx;
                }
                else
                {

                    actionAssist->actionNode.cardId = INVALID_CARD;
                    actionAssist->actionNode.actionType = ActionNode::MOVE_NODE;
                    actionAssist->actionNode.armyIndex = activeArmyIdx;
                    actionAssist->actionNode.startAreaId = area->id;
                    actionAssist->actionNode.targetAreaId = area->id;
                    actionAssist->actionNode.x1888 = 0;
                }
                this->action = true;
                return;
            }
        }
    }
}"####],
        after: r####"void CActionAI::moveAndAttack() {
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    AIStrategy::BeginActionPlanning(country);
    CActionAssist *assist = CActionAssist::Instance();
    std::vector<std::pair<int, int>> areas;
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || area->country != country || !area->info.enable || !area->IsActive()) continue;
        int priority = INT_MIN;
        for (int i = 0; i < area->armyCount; ++i) {
            CArmy *army = area->GetArmy(i);
            if (army == nullptr || !army->active) continue;
            int value = std::max(0, ArmyActionPriority(country, id, army) / 100);
            for (const auto &attack : AIStrategy::AttackOptions(army)) value = std::max(value, attack.second);
            priority = std::max(priority, value);
        }
        if (priority != INT_MIN) areas.emplace_back(priority, id);
    }
    std::stable_sort(areas.begin(), areas.end(), [](const std::pair<int, int> &a, const std::pair<int, int> &b) {
        return a.first > b.first;
    });
    int restArea = -1, restArmy = -1;
    for (const auto &entry : areas) {
        CArea *area = g_Scene.GetArea(entry.second);
        AIStrategy::ClearAttackCandidateMarks();
        assist->actionToNextAreaTargetIdList.clear();
        const int first = this->setArmyAction(area);
        if (first < 0 || assist->actionToNextAreaTargetIdList.empty()) continue;
        const auto &best = assist->actionToNextAreaTargetIdList[this->getMaxId()];
        if (best.targetValue <= 0) {
            if (restArea < 0) { restArea = area->id; restArmy = first; }
            continue;
        }
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = AIStrategy::IsMarkedAttackCandidate(area->id,
                best.actionToNextAreaTargetId, best.actionToNextAreaArmyIndex)
                ? ActionNode::ATTACK_NODE : ActionNode::MOVE_NODE;
        assist->actionNode.startAreaId = area->id;
        assist->actionNode.targetAreaId = best.actionToNextAreaTargetId;
        assist->actionNode.armyIndex = best.actionToNextAreaArmyIndex;
        assist->actionNode.x1888 = 0;
        this->action = true;
        return;
    }
    if (restArea >= 0) {
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = ActionNode::MOVE_NODE;
        assist->actionNode.startAreaId = restArea;
        assist->actionNode.targetAreaId = restArea;
        assist->actionNode.armyIndex = restArmy;
        assist->actionNode.x1888 = 0;
        this->action = true;
    }
}

"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r####"#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include <algorithm>
#include <vector>

namespace {

bool HasAdjacentEnemy(const CCountry *country, int areaId) {
    return AIStrategy::CountAdjacentEnemyAreas(country, areaId) > 0;
}

int CountInfantry(const CArea *area) {
    if (area == nullptr) return 0;
    int count = 0;
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = const_cast<CArea *>(area)->GetArmy(index);
        if (army != nullptr && army->hp > 0 && AIStrategy::IsInfantry(army)) count++;
    }
    return count;
}

int CountCountryArmyType(const CCountry *country, ARMY_TYPE type) {
    if (country == nullptr) return 0;
    int count = 0;
    for (int areaId = 0; areaId < g_Scene.GetNumAreas(); areaId++) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr) continue;
        for (int index = 0; index < area->armyCount; index++) {
            CArmy *army = area->GetArmy(index);
            CCountry *owner = army != nullptr && army->country != nullptr
                              ? army->country : area->country;
            if (army != nullptr && army->basicAbilities != nullptr &&
                owner == country && army->hp > 0 && army->basicAbilities->id == type) {
                count++;
            }
        }
    }
    return count;
}

bool IsRemoteDestinationSafe(const CCountry *country, int areaId) {
    return AIStrategy::AdjacentEnemyHp(country, areaId) == 0;
}

}

CActionAssist *CActionAssist::Instance() {
    if (_ZN13CActionAssist9_instanceE == nullptr) {
        static CActionAssist S_ActionAssist;
        _ZN13CActionAssist9_instanceE = &S_ActionAssist;
    }
    return _ZN13CActionAssist9_instanceE;
}

CActionAssist::CActionAssist() {
    this->searchNodeVisited.clear();
    this->searchQueue.clear();
    this->actionToNextAreaTargetIdList.clear();
}

CActionAssist::~CActionAssist() {
    std::vector<bool>().swap(this->searchNodeVisited);
    std::vector<SearchNode>().swap(this->searchQueue);
    std::vector<NODE>().swap(this->actionToNextAreaTargetIdList);
}

int CActionAssist::calcAreaValue(CArea *area) {
    if (area == nullptr)
        return -1;
    const int TypeAdd[] = {0, 250, 80, 150, 80};
    const int InstalltionAdd[] = {0, 20, 15, 10};
    return (area->GetRealTax() * 2 + area->GetIndustry() * 3 +
            ((area->info.areaType < 5) ? TypeAdd[area->info.areaType] : 0) +
            ((area->installationType < 4) ? InstalltionAdd[area->installationType] : 0));
}

int CActionAssist::calcAreaArmyHp(CArea *area, bool TopOnly) {
    if (area == nullptr)
        return -1;
    return area->calcAreaArmyHp(TopOnly);
}

bool CActionAssist::aiCheckAttackable(int StartAreaID, int TargetAreaID, int ArmyIndex,
                                      int ArmyAreaID) {
    CArea *ArmyArea = g_Scene.GetArea(ArmyAreaID);
    CArea *TargetArea = g_Scene.GetArea(TargetAreaID);
    if (ArmyArea == nullptr || TargetArea == nullptr || ArmyIndex < 0 ||
        !ArmyArea->info.enable || !TargetArea->info.enable) {
        return false;
    }

    if (ArmyArea->armyCount <= ArmyIndex)
        return false;
    if (TargetArea->armyCount <= 0)
        return false;
    CArmy *Army = ArmyArea->GetArmy(ArmyIndex);
    if (Army == nullptr || Army->basicAbilities == nullptr) {
        return false;
    }
    CCountry *attacker = Army->country != nullptr ? Army->country : ArmyArea->country;
    CCountry *target = ResolveDiplomaticAreaTarget(TargetArea);
    if (!CanCountryInitiateAttack(attacker, target,
                                  IsDiplomacyAiControlled(attacker))) {
        return false;
    }

    if (!Army->active || Army->movement <= 0) {
        return false;
    }
    if ((ArmyArea->country != nullptr && ArmyArea->country->ai) ||
        (attacker != nullptr && attacker->ai)) {
        CArmy *targetArmy = TargetArea->GetArmy(0);

        if (AIStrategy::IsLandCombat(Army) && targetArmy != nullptr &&
            targetArmy->IsNavy() &&
            !AIStrategy::IsLowHealth(targetArmy, 0.25f)) {
            return false;
        }

        if (AIStrategy::IsRemote(Army) && g_Scene.CheckAdjacent(ArmyAreaID, TargetAreaID)) {
            return false;
        }
    }

    return Army->movement > 0;
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    if (!g_Scene.CheckAdjacent(StartAreaID, TargetAreaID)) return false;
    CArea *armyArea = g_Scene.GetArea(ArmyAreaID);
    CArea *targetArea = g_Scene.GetArea(TargetAreaID);
    if (armyArea == nullptr || targetArea == nullptr || ArmyIndex < 0 || armyArea->country == nullptr ||
        !armyArea->info.enable || !targetArea->info.enable) {
        return false;
    }

    if (armyArea->armyCount <= ArmyIndex)
        return false;
    CArmy *Army = armyArea->GetArmy(ArmyIndex);
    if (Army == nullptr || Army->basicAbilities == nullptr) {
        return false;
    }
    CCountry *attacker = Army->country != nullptr ? Army->country : armyArea->country;
    CCountry *targetOccupant = ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    if (IsDiplomacyEnabled()) {
        if (targetArea->country != nullptr && targetArea->country != attacker &&
            !CanCountryOccupyTerritory(attacker, targetArea->country,
                                       IsDiplomacyAiControlled(attacker))) {
            return false;
        }
    } else if (armyArea->country->ai && CActionAssist::Instance()->getAlliance(ArmyAreaID, TargetAreaID, ALLY) &&
               !CActionAssist::Instance()->getAlliance(ArmyAreaID, TargetAreaID, SELF) && !targetArea->info.sea) {
        return false;
    }
    int budget = futureTurn ? Army->basicAbilities->movement : Army->movement;
    CArea *pathArea = g_Scene.GetArea(StartAreaID);
    if (futureTurn && pathArea != nullptr && pathArea->info.sea && !Army->IsNavy()) budget = std::min(1, budget);
    if (budget < GetAreaTransitionMovementCost(StartAreaID, TargetAreaID))
        return false;

    if ((armyArea->country->ai || (attacker != nullptr && attacker->ai)) &&
        Army->IsTransport() && targetArea->country != attacker) {
        return false;
    }
    if ((armyArea->country->ai || (attacker != nullptr && attacker->ai)) &&
        AIStrategy::IsRemote(Army) &&
        (AIStrategy::IsEnemy(attacker, targetArea) ||
         AIStrategy::IsFrontline(attacker, targetArea->id))) {

        return false;
    }

    return targetArea->CanContainArmy(Army);
}

bool CActionAssist::aiCheckMoveable(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, false);
}

bool AIStrategy::CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, true);
}

void CActionAssist::actionToNextArea(int mode, int areaId, int armyIndex, int) {

    CArea *areaIn = g_Scene.GetArea(areaId);
    if (areaIn == nullptr || armyIndex < 0 || armyIndex >= areaIn->armyCount) {
        return;
    }
    CArmy *armyIn = areaIn->GetArmy(armyIndex);
    if (armyIn == nullptr || armyIn->basicAbilities == nullptr) {
        return;
    }
    int armyCountHere = areaIn->armyCount;
    int areaInValue = this->calcAreaValue(areaIn);
    int areaInArmyHp = CActionAssist::calcAreaArmyHp(areaIn, false);
    if (areaInArmyHp < 0) areaInArmyHp = 0;
    int neighboursEnemyHealthSum = this->getNeighbor(areaId, 2010, 1, 1);
    bool ifAreaInSea = areaIn->info.sea;
    int armyMaxHp = armyIn->GetMaxStrength();
    float armyHpRate = armyMaxHp > 0 ? (float)armyIn->hp / (float)armyMaxHp : 0.0f;
    this->targetNode.actionToNextAreaArmyIndex = armyIndex;
    CCountry *countryIn = armyIn->country != nullptr ? armyIn->country : areaIn->country;
    bool recoveringHighValue = AIStrategy::IsHighValue(armyIn) && armyHpRate < 0.75f &&
                               !AIStrategy::IsFrontline(countryIn, areaId);
    bool exposedRemote = AIStrategy::IsRemote(armyIn) &&
                         AIStrategy::AdjacentEnemyHp(countryIn, areaId) > 0;

    switch (mode) {
        case 0x1000: {

            this->targetNode.targetValue = 0;
            this->targetNode.actionToNextAreaTargetId = areaId;

            int areaValueArmyCountDiff = areaInValue / 100 - armyCountHere;

            if (areaValueArmyCountDiff < 0) {

                this->targetNode.targetValue = areaInValue / (1 - areaValueArmyCountDiff);
            } else {

                this->targetNode.targetValue = (areaValueArmyCountDiff + 1) * areaInValue;
            }

            if (neighboursEnemyHealthSum == 0) {

                this->targetNode.targetValue /= (2 * armyCountHere + 1);
            } else if (neighboursEnemyHealthSum > areaInArmyHp) {

                this->targetNode.targetValue *= 2;
            }
            if (armyHpRate < 0.75f) {
                int restBenefit = (int)((1.0f - armyHpRate) * 140.0f);
                if (areaIn->GetCityLevel() > 0 || areaIn->info.areaType == PORT) {
                    restBenefit += 60;
                }
                if (neighboursEnemyHealthSum > 0) {
                    restBenefit += 40;
                }
                this->targetNode.targetValue += restBenefit;
            }
            if (armyIn->HasCard(COMMANDER) &&
                !AIStrategy::IsFrontline(countryIn, areaId)) {
                this->targetNode.targetValue -= 800;
            }
            if (recoveringHighValue) this->targetNode.targetValue += 1200;
            this->targetNode.targetIsPlayer = countryIn != nullptr && !countryIn->ai;
            this->actionToNextAreaTargetIdList.push_back(this->targetNode);
            break;
        }
        case 0x2000: {

            const std::vector<int> moveCosts = GetAreaMovementDistances(areaId, armyIndex);
            for (int i = 0; i < static_cast<int>(moveCosts.size()); ++i) {
                this->targetNode.targetValue = 0;
                if (i < 0) continue;

                const int movementCost = moveCosts[i];

                if (movementCost <= 0) continue;
                if (recoveringHighValue) continue;

                if (countryIn != nullptr && countryIn->ai && armyIn->movement - movementCost < 1 &&
                    !exposedRemote &&
                    (AIStrategy::IsLowHealth(armyIn, 0.25f) ||
                     (AIStrategy::IsHighValue(armyIn) &&
                      AIStrategy::IsLowHealth(armyIn, 0.35f)))) {
                    continue;
                }

                CArea *targetArea = g_Scene.GetArea(i);
                if (targetArea == nullptr)continue;

                this->targetNode.actionToNextAreaTargetId = i;
                int targetAreaValue = this->calcAreaValue(targetArea);
                bool targetIsSelf = targetArea->country == countryIn;
                bool targetIsEnemy = AIStrategy::IsEnemy(countryIn, targetArea);
                bool targetIsFriendly = AIStrategy::IsFriendly(countryIn, targetArea);
                if (targetIsSelf) {

                    if (!targetArea->armyCount && areaIn->armyCount > 1) {

                        this->targetNode.targetValue += targetAreaValue / 2;
                    }
                } else if (targetIsEnemy) {

                    if (neighboursEnemyHealthSum) {

                        this->targetNode.targetValue += (areaInArmyHp +
                                                         armyCountHere * targetAreaValue
                                                         - neighboursEnemyHealthSum + 80);
                    } else {

                        this->targetNode.targetValue += (targetAreaValue +
                                                         armyCountHere * targetAreaValue
                                                         + 80);
                    }
                    if ((!targetArea->info.sea) && ifAreaInSea) {

                        this->targetNode.targetValue += 80;
                    }
                } else if (!targetIsFriendly) {

                    if (neighboursEnemyHealthSum) {
                        this->targetNode.targetValue += (areaInArmyHp +
                                                         armyCountHere *
                                                         targetAreaValue
                                                         - neighboursEnemyHealthSum +
                                                         60);
                    } else {
                        this->targetNode.targetValue += (targetAreaValue +
                                                         armyCountHere *
                                                         targetAreaValue + 60);
                    }
                    if ((!targetArea->info.sea) && ifAreaInSea) {
                        this->targetNode.targetValue += 80;
                    }
                }

                bool targetFrontline = HasAdjacentEnemy(countryIn, targetArea->id);
                int targetEnemyHp = AIStrategy::EnemySupportHp(countryIn, targetArea->id, 1);

                if (AIStrategy::IsRemote(armyIn)) {
                    if (countryIn != nullptr && countryIn->ai &&
                        (targetIsEnemy || targetFrontline)) {

                        continue;
                    }
                    if (targetFrontline || targetIsEnemy) {
                        this->targetNode.targetValue -= 2200;
                    } else if (targetIsSelf && IsRemoteDestinationSafe(countryIn, targetArea->id)) {
                        this->targetNode.targetValue += exposedRemote ? 100000 : 220;
                    }
                }

                if (targetIsSelf && !AIStrategy::IsRemote(armyIn) &&
                    AIStrategy::IsLandCombat(armyIn) &&
                    AIStrategy::HasThreatenedRemote(countryIn, targetArea)) {
                    bool woundedCore = AIStrategy::IsHighValue(armyIn) &&
                                       AIStrategy::IsLowHealth(armyIn, 0.35f);
                    bool mustKeepMovement = armyIn->movement - movementCost < 1 &&
                                            AIStrategy::IsLowHealth(armyIn, 0.25f);
                    if (!woundedCore && !mustKeepMovement) {
                        this->targetNode.targetValue += 100000;
                    }
                }

                if (AIStrategy::IsHighValue(armyIn) && AIStrategy::IsLowHealth(armyIn, 0.35f)) {
                    if (targetIsSelf && !targetFrontline) {
                        this->targetNode.targetValue += 1800 + (int)((1.0f - armyHpRate) * 500.0f);
                    } else {
                        this->targetNode.targetValue -= 1600;
                    }
                }

                if (AIStrategy::IsLowHealth(armyIn, 0.25f)) {
                    if (targetIsSelf && !targetFrontline) {
                        this->targetNode.targetValue += 900;
                    } else if (targetIsEnemy) {
                        this->targetNode.targetValue -= 700;
                    }
                }

                if (AIStrategy::IsLowValue(armyIn) && armyHpRate >= 0.5f && targetIsEnemy &&
                    targetArea->armyCount == 0) {

                    if (targetEnemyHp > static_cast<long long>(areaInArmyHp) * 3 / 2) {
                        continue;
                    }
                    this->targetNode.targetValue += 600 + targetAreaValue * 2;
                    if (targetEnemyHp > areaInArmyHp) this->targetNode.targetValue -= 500;
                }

                if (armyIn->basicAbilities->movement >= 3 && targetIsEnemy) {
                    this->targetNode.targetValue += 220 + targetAreaValue * 2;
                    if (targetArea->armyCount == 0) this->targetNode.targetValue += 180;
                }

                if (armyIn->HasCard(COMMANDER)) {
                    if (targetFrontline) this->targetNode.targetValue += 500;
                    if (targetIsSelf && !targetFrontline && !HasAdjacentEnemy(countryIn, areaId)) {
                        this->targetNode.targetValue -= 350;
                    }
                }

                if (armyIn->IsTransport() && !targetArea->info.sea && targetArea->armyCount == 0) {
                    int friendlySupport = AIStrategy::FriendlyLandSupportHp(countryIn, targetArea->id, 2);
                    int enemyDefense = AIStrategy::EnemySupportHp(countryIn, targetArea->id, 1);
                    if (!AIStrategy::HasSufficientAirborneSupport(
                            friendlySupport, enemyDefense)) {
                        this->targetNode.targetValue -= 1400;
                    } else {
                        this->targetNode.targetValue += std::min(300, friendlySupport / 4);
                    }
                }

                if (neighboursEnemyHealthSum > areaInArmyHp) {
                    if (targetIsSelf && targetAreaValue >= areaInValue) {
                        this->targetNode.targetValue += 420;
                    } else if (targetIsEnemy) {
                        this->targetNode.targetValue -= 420;
                    }
                } else if (neighboursEnemyHealthSum > 0 && targetIsEnemy && targetAreaValue >= areaInValue) {
                    this->targetNode.targetValue += 360 + armyCountHere * 70;
                }

                float coefficient = armyHpRate;
                if (coefficient >= 0.5){
                    coefficient = 1.0;
                } else if (coefficient < 0.25f) {
                    coefficient = 0.25f;
                }

                this->targetNode.targetIsPlayer = targetArea->country != nullptr && !targetArea->country->ai;

                if (this->targetNode.targetIsPlayer) {
                    this->targetNode.targetValue += 40;
                }
                this->targetNode.targetValue = (int)(this->targetNode.targetValue * coefficient);

                this->targetNode.targetValue -= (movementCost - 1) * 25;
                this->actionToNextAreaTargetIdList.push_back(this->targetNode);
            }
            break;
        }
        case 0x3000: {
            std::vector<int> attackCandidates;
            if (armyIn->basicAbilities->UsesCombatRadius() ||
                armyIn->basicAbilities->targetingMode == ARMY_TARGET_RANGE) {
                int areaCount = g_Scene.GetNumAreas();
                attackCandidates.reserve(areaCount);
                for (int targetId = 0; targetId < areaCount; targetId++) {
                    if (targetId != areaId) attackCandidates.push_back(targetId);
                }
            } else {
                this->getNeighbor(areaId, 2100, 0, 1);
                for (int candidateId: this->getNeighbourId) {
                    if (candidateId >= 0) attackCandidates.push_back(candidateId);
                }
            }
            for (int i: attackCandidates) {
                this->targetNode.targetValue = 0;
                if (i < 0) continue;
                if (!g_Scene.CheckAttackable(areaId, i, armyIndex)) continue;
                this->targetNode.actionToNextAreaTargetId = i;
                CArea* targetArea = g_Scene.GetArea(i);
                if (targetArea == nullptr) continue;
                if (armyIn->IsTransport()) {
                    if (countryIn != nullptr && countryIn->ai && !targetArea->info.sea &&
                        targetArea->armyCount == 0) {
                        int friendlySupport = AIStrategy::FriendlyLandSupportHp(countryIn, i, 2);
                        int enemyDefense = AIStrategy::EnemySupportHp(countryIn, i, 1);
                        if (!AIStrategy::HasSufficientAirborneSupport(
                                friendlySupport, enemyDefense)) continue;
                    }
                    int value = this->calcAreaValue(targetArea) + 80;
                    if (targetArea->country == nullptr) {
                        value += 60;
                    } else if (targetArea->country == countryIn) {
                        value /= 2;
                    } else if (this->getAlliance(areaId, i, ENEMY)) {
                        value += 180;
                    } else {
                        value += 80;
                    }
                    this->targetNode.targetIsPlayer = targetArea->country != nullptr &&
                                                      !targetArea->country->ai;
                    if (this->targetNode.targetIsPlayer) value += 40;
                    this->targetNode.targetValue = (int)(value * std::max(0.25f, armyHpRate));
                    AIStrategy::MarkAttackCandidate(areaId, i, armyIndex);
                    this->actionToNextAreaTargetIdList.push_back(this->targetNode);
                    continue;
                }
                if (targetArea->armyCount > 0) {

                    if (AIStrategy::IsFriendly(countryIn, targetArea)) continue;
                    CArmy* targetArmy = targetArea->GetArmy(0);
                    if (targetArmy == nullptr || targetArmy->basicAbilities == nullptr) continue;

                    if (countryIn != nullptr && countryIn->ai) {
                        bool targetIsEnemy = AIStrategy::IsEnemy(countryIn, targetArea);
                        int targetMaxHp = targetArmy->GetMaxStrength();
                        float targetHpRate = targetMaxHp > 0
                                ? static_cast<float>(targetArmy->hp) / targetMaxHp : 0.0f;
                        bool canGuaranteeKill = AIStrategy::CanGuaranteeKill(
                                armyIn, areaIn, targetArmy, targetArea);
                        bool woundedKillOpportunity = canGuaranteeKill && targetHpRate <= 0.40f;
                        int attackCost = std::max(0, armyIn->basicAbilities->attackCost);
                        bool killRetainsMovement = armyIn->basicAbilities->retainMovementOnKill;

                        bool preserveMovement = recoveringHighValue ||
                                                 AIStrategy::IsLowHealth(armyIn, 0.25f) ||
                                                 (AIStrategy::IsHighValue(armyIn) &&
                                                  AIStrategy::IsLowHealth(armyIn, 0.35f));
                        if (preserveMovement && armyIn->movement - attackCost < 1 &&
                            !(woundedKillOpportunity && killRetainsMovement)) continue;
                        if (AIStrategy::IsHighValue(armyIn) &&
                            AIStrategy::IsLowHealth(armyIn, 0.35f) && !woundedKillOpportunity) {
                            continue;
                        }
                        if (AIStrategy::IsLowHealth(armyIn, 0.25f) && !woundedKillOpportunity) {
                            continue;
                        }
                        if (recoveringHighValue && !woundedKillOpportunity) continue;

                        long long targetAreaHp = std::max(0, CActionAssist::calcAreaArmyHp(targetArea, false));
                        long long targetAreaMaxHp = 0;
                        long long targetStackValue = 0;
                        for (int targetIndex = 0; targetIndex < targetArea->armyCount; targetIndex++) {
                            CArmy *targetUnit = targetArea->GetArmy(targetIndex);
                            if (targetUnit != nullptr) {
                                targetAreaMaxHp += std::max(0, targetUnit->GetMaxStrength());
                                targetStackValue += AIStrategy::UnitStrategicValue(targetUnit);
                            }
                        }
                        float targetAreaHpRate = targetAreaMaxHp > 0
                                ? static_cast<float>(targetAreaHp) /
                                  static_cast<float>(targetAreaMaxHp) : 0.0f;

                        long long localForce = 0;
                        int localUnitCount = 0;
                        int localFriendlyAreaCount = 0;
                        for (int localId : GetIncomingAdjacentAreaIDs(&g_Scene, i)) {
                            CArea *localArea = g_Scene.GetArea(localId);
                            if (localArea == nullptr ||
                                !AIStrategy::IsFriendly(countryIn, localArea)) {
                                continue;
                            }
                            localFriendlyAreaCount++;
                            localForce += std::max(0, localArea->calcAreaArmyHp(false));
                            localUnitCount += localArea->armyCount;
                        }
                        bool canSurround = targetArea->armyCount >= 2 && targetAreaHp > 0 &&
                                           localFriendlyAreaCount >= 2 &&
                                           localForce >= targetAreaHp * 2LL &&
                                           localUnitCount >= localFriendlyAreaCount * 2;
                        if (targetIsEnemy && targetAreaHpRate > 0.40f && canSurround) {
                            continue;
                        }

                        int enemyInfantryCount = CountInfantry(targetArea);
                        if ((armyIn->basicAbilities->id == PANZER ||
                             AIStrategy::IsMachineGun(armyIn)) &&
                            AIStrategy::IsInfantry(targetArmy)) {
                            this->targetNode.targetValue += 150 + enemyInfantryCount * 55;
                        }

                        if ((armyIn->basicAbilities->id == PANZER ||
                             AIStrategy::IsMachineGun(armyIn)) && enemyInfantryCount >= 2 &&
                            AIStrategy::EnemySupportHp(countryIn, areaId, 1) > areaInArmyHp) {
                            this->targetNode.targetValue -= 420;
                        }

                        bool targetEntrenched = targetArea->installationType == ENTRENCHMENT;
                        bool tankAttacker = armyIn->basicAbilities->id == TANK ||
                                            armyIn->basicAbilities->id == HEAVY_TANK;
                        if (tankAttacker) {
                            if (targetEntrenched) this->targetNode.targetValue += 240;
                            if (canGuaranteeKill) this->targetNode.targetValue += 320;
                            bool strongTarget = targetArmy->basicAbilities->id == TANK ||
                                                targetArmy->basicAbilities->id == HEAVY_TANK ||
                                                AIStrategy::UnitStrategicValue(targetArmy) >
                                                AIStrategy::UnitStrategicValue(armyIn);
                            int ownTankCount = CountCountryArmyType(countryIn, TANK) +
                                               CountCountryArmyType(countryIn, HEAVY_TANK);
                            int commanderLevel = countryIn->GetCommanderLevel();
                            bool eliteTank = armyIn->level >= 3 ||
                                             (armyIn->HasCard(COMMANDER) && commanderLevel >= 10);
                            bool breakthroughContext = ownTankCount >= 3 || strongTarget;
                            if (eliteTank && breakthroughContext) {
                                this->targetNode.targetValue += 280;
                            } else if (strongTarget && !canGuaranteeKill) {
                                this->targetNode.targetValue -= 180;
                            }
                        }

                        if (armyIn->basicAbilities->id == ELITE_INFANTRY && targetEntrenched) {
                            this->targetNode.targetValue += 240;
                            if (targetHpRate <= 0.40f) this->targetNode.targetValue += 180;
                        }

                        if (AIStrategy::IsAirCombat(armyIn)) {
                            bool targetAir = AIStrategy::IsAirCombat(targetArmy);
                            if (targetAir) {

                                this->targetNode.targetValue += 420 +
                                        AIStrategy::UnitStrategicValue(targetArmy) / 5;
                                if (AIStrategy::IsAttackAircraft(armyIn) &&
                                    AIStrategy::IsFighter(targetArmy)) {
                                    int ownAirCount =
                                            AIStrategy::CountCountryAirSuperiorityUnits(countryIn);
                                    if (targetHpRate <= 0.50f || ownAirCount >= 3) {
                                        this->targetNode.targetValue += 180;
                                    } else {
                                        this->targetNode.targetValue -= 520;
                                    }
                                }
                            } else {
                                this->targetNode.targetValue += 50;
                                if (AIStrategy::IsFighter(armyIn)) {
                                    this->targetNode.targetValue -= 120;
                                }
                            }
                            if (targetArea->installationType == ANTIAIRCRAFT) {
                                this->targetNode.targetValue -= 1000;
                            } else if (targetArea->installationType == RADAR) {
                                this->targetNode.targetValue -= 240;
                            }
                            if (AIStrategy::IsBomber(armyIn)) {
                                this->targetNode.targetValue += static_cast<int>(
                                        std::min(600LL, targetStackValue / 6));
                                if (targetArea->armyCount >= 2) {
                                    this->targetNode.targetValue += 300 +
                                            targetArea->armyCount * 60;
                                } else {
                                    this->targetNode.targetValue -= 60;
                                }
                            }
                        }

                        bool bomberCarrier = armyIn->basicAbilities->id == AIRCRAFT_CARRIER ||
                                (armyIn->IsNavy() &&
                                 armyIn->basicAbilities->UsesAirstrikeAttack());
                        if (bomberCarrier) {
                            this->targetNode.targetValue += static_cast<int>(
                                    std::min(600LL, targetStackValue / 6));
                            if (targetArea->armyCount >= 2) {
                                this->targetNode.targetValue += 300 +
                                        targetArea->armyCount * 60;
                            } else {
                                this->targetNode.targetValue -= 60;
                            }
                            if (targetArea->installationType == RADAR) {
                                this->targetNode.targetValue -= 240;
                            } else if (targetArea->installationType == ANTIAIRCRAFT) {
                                this->targetNode.targetValue -= 1000;
                            }
                        }

                        if (armyIn->basicAbilities->id == DESTROYER &&
                            AIStrategy::IsSubmarine(targetArmy)) {
                            this->targetNode.targetValue += 430;
                        }
                        if (AIStrategy::IsSubmarine(armyIn) &&
                            !targetArmy->IsTransport() && !AIStrategy::IsSubmarine(targetArmy)) {
                            this->targetNode.targetValue += 360;
                        }

                        if (AIStrategy::IsLandCombat(armyIn) && targetArmy->IsNavy() &&
                            !AIStrategy::IsLowHealth(targetArmy, 0.25f)) {
                            continue;
                        }
                    }

                    int extraBenefit = 0;
                    int armyCountCoe = 0;
                    if (this->getAlliance(areaId, i, ENEMY)) {
                        if (neighboursEnemyHealthSum > areaInArmyHp) {

                            armyCountCoe = armyCountHere - 1;
                            extraBenefit = 120;

                        } else if (neighboursEnemyHealthSum < areaInArmyHp) {
                            armyCountCoe = armyCountHere;
                            extraBenefit = 120;
                        }
                    } else {
                        if (this->getAlliance(areaId, i, NOT_ALLY)) {
                            if (neighboursEnemyHealthSum > areaInArmyHp) {
                                armyCountCoe = armyCountHere - 1;
                                extraBenefit = 40;
                            } else if (neighboursEnemyHealthSum <
                                       areaInArmyHp) {
                                armyCountCoe = armyCountHere;
                                extraBenefit = 40;
                            }
                        }
                    }

                    this->targetNode.targetValue += this->calcAreaValue(targetArea) +
                            (armyIn->hp - targetArmy->hp) *
                            armyCountCoe + extraBenefit;
                    int targetMaxHp = targetArmy->GetMaxStrength();
                    if (targetArmy->hp <= armyIn->hp / 2) {
                        this->targetNode.targetValue += 90;
                    }
                    if (targetMaxHp > 0 && targetArmy->hp * 100 <= targetMaxHp * 35) {
                        this->targetNode.targetValue += 70;
                    }

                    switch (armyIn->basicAbilities->id) {
                        case ARTILLERY:

                            if (targetArmy->basicAbilities->id <= PANZER ||
                                (targetArmy->basicAbilities->id >= ROCKET
                                 && targetArmy->basicAbilities->id <= TANK) &&
                                targetArea->installationType != FORT) {

                                this->targetNode.targetValue += 200;

                            }
                            break;
                        case PANZER:

                            if (AIStrategy::IsInfantry(targetArmy)) {
                                this->targetNode.targetValue += 120;
                            }
                            break;
                        case ROCKET:

                            if (targetArmy->basicAbilities->id != ROCKET) {
                                this->targetNode.targetValue += 300;
                            }
                            break;
                        case AIRCRAFT_CARRIER:

                            if (targetArea->installationType == ANTIAIRCRAFT ||
                                targetArea->installationType == RADAR) {
                                this->targetNode.targetValue += 10;
                            } else {
                                this->targetNode.targetValue += 300;
                            }
                            break;
                        default:

                            if (targetArmy->basicAbilities->id == ROCKET) {
                                this->targetNode.targetValue += 300;
                            }
                            break;
                    }

                    if (areaIn->info.sea && armyIn->IsNavy() &&
                        !targetArea->info.sea) {

                        if (targetArea->installationType == FORT) {
                            this->targetNode.targetValue -= 90;
                        } else {
                            this->targetNode.targetValue += 50;
                        }

                    }

                    if (armyIn->HasCard(ASSAULT))
                        this->targetNode.targetValue += 20;
                    if (targetArmy->HasCard(DEFENCE))
                        this->targetNode.targetValue -= 20;
                    if (armyIn->HasCard(COMMANDER))
                        this->targetNode.targetValue += 30;

                    if (targetArmy->HasCard(CARRIER))
                        this->targetNode.targetValue += 5;

                    this->targetNode.targetIsPlayer = targetArea->country != nullptr
                            && !targetArea->country->ai;
                    if (this->targetNode.targetIsPlayer) {

                        this->targetNode.targetValue += 40;
                    }
                    if (armyHpRate < 0.4f && targetArmy->basicAbilities->id != ROCKET &&
                        armyIn->basicAbilities->id != ROCKET &&
                        armyIn->basicAbilities->id != AIRCRAFT_CARRIER) {
                        this->targetNode.targetValue -= 120;
                    }
                    this->targetNode.targetValue = (int)(this->targetNode.targetValue * armyHpRate);
                    AIStrategy::MarkAttackCandidate(areaId, i, armyIndex);
                    this->actionToNextAreaTargetIdList.push_back(this->targetNode);
                }
            }

            break;
        }
        case 0x4000:{

            if (countryIn == nullptr) break;
            if (recoveringHighValue) break;
            if (areaInValue > 300 && armyCountHere == 1 &&
                !armyIn->HasCard(COMMANDER)) break;

            this->targetNode.targetValue = (5 * countryIn->tech + 30) * armyCountHere;

            if (armyIn->hp > 119) this->targetNode.targetValue += 40;

            if (armyIn->IsFullHealth()) {
                this->targetNode.targetValue += 20;
            }

            if (armyIn->IsNavy() || armyIn->HasCard(CARRIER)) {
                this->targetNode.targetValue += 40;
            }

            if (armyIn->HasCard(ASSAULT))
                this->targetNode.targetValue += 20;
            if (armyIn->HasCard(COMMANDER))
                this->targetNode.targetValue += 640;
            this->targetNode.targetValue += 20 * armyIn->level;

            if (neighboursEnemyHealthSum) {
                if (areaInArmyHp < neighboursEnemyHealthSum)
                    this->targetNode.targetValue /= 2;
            } else {
                this->targetNode.targetValue *= 2;
            }

            this->targetNode.targetValue = (int)(this->targetNode.targetValue * armyHpRate);
            this->targetNode.targetValue -= 100;

            if (this->targetNode.targetValue > 0) {

                int firstNeighbourToFoundTarget = this->searchNodeByID(areaId, armyIndex);
                if (firstNeighbourToFoundTarget != -1 &&
                    g_Scene.CheckMoveable(areaId, firstNeighbourToFoundTarget, armyIndex)) {
                    this->targetNode.targetValue += 10 * this->targetNodeType + 10;
                    this->targetNode.actionToNextAreaTargetId = firstNeighbourToFoundTarget;
                    CArea* targetArea = g_Scene.GetArea(firstNeighbourToFoundTarget);
                    this->targetNode.targetIsPlayer =
                            targetArea->country != nullptr && !targetArea->country->ai;
                    return this->actionToNextAreaTargetIdList.push_back(this->targetNode);
                }
            }
            break;
        }
        default:
            break;
    }
}

bool CActionAssist::getAlliance(int areaId1, int areaId2, int allianceType) {
    CArea *area1 = g_Scene.GetArea(areaId1);
    CArea *area2 = g_Scene.GetArea(areaId2);
    if (area1 == nullptr || area2 == nullptr) return false;
    CCountry* area1Country = area1->country;
    CCountry* area2Country = area2->country;
    switch (allianceType) {
        case ALLY:
            return AreDiplomaticAllies(area1Country, area2Country);
        case NOT_ALLY:
            return area1Country == nullptr || area2Country == nullptr ||
                   !AreDiplomaticAllies(area1Country, area2Country);
        case ENEMY:
            if (!IsDiplomacyEnabled()) {
                int firstAlliance = area1Country == nullptr
                                    ? NO_BELONGING : area1Country->alliance;
                int secondAlliance = area2Country == nullptr
                                     ? NO_BELONGING : area2Country->alliance;
                return (firstAlliance != secondAlliance || firstAlliance == NO_BELONGING) &&
                       secondAlliance != NEUTRAL && secondAlliance != NO_BELONGING;
            }
            return CanCountryInitiateAttack(area1Country, area2Country, true);
        case SELF:

            if (area1Country == area2Country) {
                return area1Country != nullptr;
            }
            return false;
        default:
            return false;
    }
}
"####],
        after: r####"#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../GameplayRules.h"
#include "../ConquestScenarioEvents.h"
#include <algorithm>
#include <vector>

CActionAssist *CActionAssist::Instance() {
    if (_ZN13CActionAssist9_instanceE == nullptr) {
        static CActionAssist S_ActionAssist;
        _ZN13CActionAssist9_instanceE = &S_ActionAssist;
    }
    return _ZN13CActionAssist9_instanceE;
}

CActionAssist::CActionAssist() {
    this->searchNodeVisited.clear();
    this->searchQueue.clear();
    this->actionToNextAreaTargetIdList.clear();
}

CActionAssist::~CActionAssist() {
    std::vector<bool>().swap(this->searchNodeVisited);
    std::vector<SearchNode>().swap(this->searchQueue);
    std::vector<NODE>().swap(this->actionToNextAreaTargetIdList);
}

int CActionAssist::calcAreaValue(CArea *area) {
    if (area == nullptr)
        return -1;
    const int TypeAdd[] = {0, 250, 80, 150, 80};
    const int InstalltionAdd[] = {0, 20, 15, 10};
    const long long income = std::max(0, area->GetRealTax()) * 2LL + std::max(0, area->GetIndustry()) * 3LL;
    return static_cast<int>(std::min(100000LL, income +
            ((area->info.areaType >= 0 && area->info.areaType < 5) ? TypeAdd[area->info.areaType] : 0) +
            ((area->installationType >= 0 && area->installationType < 4) ? InstalltionAdd[area->installationType] : 0) +
            (HasGameplayAreaBuilding(area->id) ? 100 : 0)));
}

int CActionAssist::calcAreaArmyHp(CArea *area, bool TopOnly) {
    if (area == nullptr)
        return -1;
    return area->calcAreaArmyHp(TopOnly);
}

bool CActionAssist::aiCheckAttackable(int StartAreaID, int TargetAreaID, int ArmyIndex,
                                      int ArmyAreaID) {
    CArea *ArmyArea = g_Scene.GetArea(ArmyAreaID);
    CArea *TargetArea = g_Scene.GetArea(TargetAreaID);
    if (ArmyArea == nullptr || TargetArea == nullptr || ArmyIndex < 0 ||
        !ArmyArea->info.enable || !TargetArea->info.enable) {
        return false;
    }

    if (ArmyArea->armyCount <= ArmyIndex)
        return false;
    if (TargetArea->armyCount <= 0)
        return false;
    CArmy *Army = ArmyArea->GetArmy(ArmyIndex);
    if (Army == nullptr || Army->basicAbilities == nullptr) {
        return false;
    }
    CCountry *attacker = Army->country != nullptr ? Army->country : ArmyArea->country;
    CCountry *target = ResolveDiplomaticAreaTarget(TargetArea);
    if (!CanCountryInitiateAttack(attacker, target,
                                  IsDiplomacyAiControlled(attacker))) {
        return false;
    }

    if (!Army->active || Army->movement <= 0) {
        return false;
    }
    return Army->movement > 0;
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    if (!g_Scene.CheckAdjacent(StartAreaID, TargetAreaID)) return false;
    CArea *armyArea = g_Scene.GetArea(ArmyAreaID);
    CArea *targetArea = g_Scene.GetArea(TargetAreaID);
    if (armyArea == nullptr || targetArea == nullptr || ArmyIndex < 0 || armyArea->country == nullptr ||
        !armyArea->info.enable || !targetArea->info.enable) {
        return false;
    }

    if (armyArea->armyCount <= ArmyIndex)
        return false;
    CArmy *Army = armyArea->GetArmy(ArmyIndex);
    if (Army == nullptr || Army->basicAbilities == nullptr) {
        return false;
    }
    CCountry *attacker = Army->country != nullptr ? Army->country : armyArea->country;
    CCountry *targetOccupant = ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    if (IsDiplomacyEnabled()) {
        if (targetArea->country != nullptr && targetArea->country != attacker &&
            !CanCountryOccupyTerritory(attacker, targetArea->country,
                                       IsDiplomacyAiControlled(attacker))) {
            return false;
        }
    } else if (armyArea->country->ai && CActionAssist::Instance()->getAlliance(ArmyAreaID, TargetAreaID, ALLY) &&
               !CActionAssist::Instance()->getAlliance(ArmyAreaID, TargetAreaID, SELF) && !targetArea->info.sea) {
        return false;
    }
    int budget = futureTurn ? Army->basicAbilities->movement : Army->movement;
    CArea *pathArea = g_Scene.GetArea(StartAreaID);
    if (futureTurn && pathArea != nullptr && pathArea->info.sea && !Army->IsNavy()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                attacker != nullptr ? attacker->name : "others");
        budget = transport != nullptr ? transport->movement : 1;
    }
    if (budget < GetAreaTransitionMovementCost(StartAreaID, TargetAreaID))
        return false;

    if ((armyArea->country->ai || (attacker != nullptr && attacker->ai)) &&
        Army->IsTransport() && targetArea->country != attacker) {
        return false;
    }
    return targetArea->CanContainArmy(Army);
}

bool CActionAssist::aiCheckMoveable(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, false);
}

bool AIStrategy::CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, true);
}

void CActionAssist::actionToNextArea(int mode, int areaId, int armyIndex, int) {
    CArea *source = g_Scene.GetArea(areaId);
    if (source == nullptr || armyIndex < 0 || armyIndex >= source->armyCount) return;
    CArmy *army = source != nullptr ? source->GetArmy(armyIndex) : nullptr;
    if (source == nullptr || source->country == nullptr || army == nullptr ||
        army->basicAbilities == nullptr || !source->info.enable || !army->active) return;
    CCountry *country = source->country;
    auto add = [&](int target, int value, bool attack) {
        this->targetNode.actionToNextAreaArmyIndex = armyIndex;
        this->targetNode.actionToNextAreaTargetId = target;
        this->targetNode.targetValue = value;
        CArea *area = g_Scene.GetArea(target);
        this->targetNode.targetIsPlayer = area != nullptr && area->country != nullptr && !area->country->ai;
        if (attack) AIStrategy::MarkAttackCandidate(areaId, target, armyIndex);
        this->actionToNextAreaTargetIdList.push_back(this->targetNode);
    };
    if (mode == 0x1000) {
        add(areaId, 0, false);
        return;
    }
    if (IsConquestScenarioArmyMovementBlocked(army, areaId)) return;
    if (army->movement <= 0) return;
    if (mode == 0x3000) {
        for (const auto &option : AIStrategy::AttackOptions(army)) add(option.first, option.second, true);
        if (army->IsTransport()) {
            for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
                if (!g_Scene.CheckAttackable(areaId, id, armyIndex)) continue;
                CArea *target = g_Scene.GetArea(id);
                if (!AIStrategy::HasSufficientAirborneSupport(
                        AIStrategy::FriendlyLandSupportHp(country, id, 2),
                        AIStrategy::EnemySupportHp(country, id, 1))) continue;
                add(id, AIStrategy::MoveValue(source, target, army, 1), true);
            }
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
    if (mode == 0x4000) {
        for (const auto &node : this->actionToNextAreaTargetIdList)
            if (node.actionToNextAreaArmyIndex == armyIndex && node.targetValue >= 200) return;
        if (AIStrategy::HoldValue(source, army) >= 250 || AIStrategy::DepartureRisk(source, army) >= 600) return;
        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
        CArea *target = g_Scene.GetArea(next);
        const int cost = GetAreaTransitionMovementCost(areaId, next);
        int value = AIStrategy::MoveValue(source, target, army, cost);
        value += 80 + std::min(360, this->targetNodeType * 40);
        add(next, value, false);
    }
}

bool CActionAssist::getAlliance(int areaId1, int areaId2, int allianceType) {
    CArea *area1 = g_Scene.GetArea(areaId1);
    CArea *area2 = g_Scene.GetArea(areaId2);
    if (area1 == nullptr || area2 == nullptr) return false;
    CCountry* area1Country = area1->country;
    CCountry* area2Country = area2->country;
    switch (allianceType) {
        case ALLY:
            return AreDiplomaticAllies(area1Country, area2Country);
        case NOT_ALLY:
            return area1Country == nullptr || area2Country == nullptr ||
                   !AreDiplomaticAllies(area1Country, area2Country);
        case ENEMY:
            if (!IsDiplomacyEnabled()) {
                int firstAlliance = area1Country == nullptr
                                    ? NO_BELONGING : area1Country->alliance;
                int secondAlliance = area2Country == nullptr
                                     ? NO_BELONGING : area2Country->alliance;
                return (firstAlliance != secondAlliance || firstAlliance == NO_BELONGING) &&
                       secondAlliance != NEUTRAL && secondAlliance != NO_BELONGING;
            }
            return CanCountryInitiateAttack(area1Country, area2Country, true);
        case SELF:

            if (area1Country == area2Country) {
                return area1Country != nullptr;
            }
            return false;
        default:
            return false;
    }
}
"####,
    },
];
