use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r#####"        code/ToolBox.cpp
        code/ai/CActionAI.cpp
        code/ai/AIStrategy.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
        code/ai/CActionAssistTools.cpp
"#####],
        after: r#####"        code/ToolBox.cpp
        code/ai/CActionAI.cpp
        code/ai/AIStrategy.cpp
        code/ai/AIPlans.cpp
        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
        code/ai/CActionAssistTools.cpp
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "easytech.h"
#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../UnitMaintenance.h"
"#####],
        after: r#####"#include "easytech.h"
#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../UnitMaintenance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    BattleEstimate estimate;
};
std::map<CArmy *, std::vector<std::pair<int, int>>> g_tacticalAttacks;
std::map<std::pair<CCountry *, int>, int> g_incomingPower;
std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;

"#####],
        after: r#####"    BattleEstimate estimate;
};
std::map<CArmy *, std::vector<std::pair<int, int>>> g_tacticalAttacks;
std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

int IncomingPower(CCountry *country, CArea *target) {
    const auto key = std::make_pair(country, target->id);
    auto found = g_incomingPower.find(key);
    if (found != g_incomingPower.end()) return found->second;
    std::map<int, std::vector<int>> sources;
    for (int neighbor : GetIncomingAdjacentAreaIDs(&g_Scene, target->id)) {
        CArea *via = g_Scene.GetArea(neighbor);
        if (via == nullptr || !via->info.enable) continue;
        if (IsIncomingEnemy(country, via)) sources[neighbor] = {-1};
        if (via->armyCount != 0) continue;
        for (int from : GetIncomingAdjacentAreaIDs(&g_Scene, neighbor)) {
            CArea *enemy = g_Scene.GetArea(from);
            if (!IsIncomingEnemy(country, enemy) || !enemy->info.enable ||
                !CanCountryOccupyTerritory(enemy->country, via->country, true)) continue;
            auto &routes = sources[from];
            if (routes.empty() || routes.front() != -1) routes.push_back(neighbor);
        }
    }
    int power = 0;
    for (const auto &entry : sources) {
        CArea *enemy = g_Scene.GetArea(entry.first);
        for (int i = 0; i < enemy->armyCount; ++i) {
            CArmy *army = enemy->GetArmy(i);
            if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0 || army->IsTransport()) continue;
            int cost = INT_MAX;
            for (int viaId : entry.second) {
                if (viaId == -1) { cost = 0; break; }
                CArea *via = g_Scene.GetArea(viaId);
                const bool sailor = army->basicAbilities->CanSailWithoutTransport();
                if (!sailor && (via->info.sea != target->info.sea || army->IsNavy() != target->info.sea)) continue;
                cost = std::min(cost, GetArmyTransitionMovementCost(army, enemy->id, viaId) +
                    GetArmyTransitionMovementCost(army, viaId, target->id));
            }
            if (cost > army->basicAbilities->movement) continue;
            power += ArmyPower(army) * (cost > 0 ? 3 : 4) / 4;
        }
    }
    g_incomingPower.emplace(key, power);
    return power;
}

int RestValue(CArea *area, CArmy *army, int remainingMovement) {
"#####],
        after: r#####"}

int IncomingPower(CCountry *country, CArea *target) {
    return ForecastPower(country, target->id);
}

int RestValue(CArea *area, CArmy *army, int remainingMovement) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, IncomingPower(source->country, target) - survivingPower);
        score -= std::min(1000, exposed);
        if (position == source) score -= DepartureRisk(source, army) / 2;
    }
    return score;
}
"#####],
        after: r#####"                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, IncomingPower(source->country, target) - survivingPower);
        score -= std::min(1000, exposed);
        if (position == source) score -= DepartureRisk(source, army);
    }
    return score;
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

int DepartureRisk(CArea *source, CArmy *army) {
    const int threat = IncomingPower(source->country, source);
    if (threat <= 0) return 0;
    const int remaining = AreaPower(source, army);
    const int before = remaining + ArmyPower(army);
"#####],
        after: r#####"}

int DepartureRisk(CArea *source, CArmy *army) {
    const int required = RequiredDefense(source->country, source->id);
    const int threat = required > 0 ? required : IncomingPower(source->country, source);
    if (threat <= 0) return 0;
    const int remaining = AreaPower(source, army);
    const int before = remaining + ArmyPower(army);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        if (rear != nullptr && rear->country == source->country && rear->armyCount == 0)
            importance = std::max(importance, std::min(600, AreaObjectiveValue(source->country, rear)));
    }
    return std::min(1400, addedGap * 2 + (remaining == 0 ? 200 + importance : 0));
}

int HoldValue(CArea *area, CArmy *army) {
"#####],
        after: r#####"        if (rear != nullptr && rear->country == source->country && rear->armyCount == 0)
            importance = std::max(importance, std::min(600, AreaObjectiveValue(source->country, rear)));
    }
    return std::min(2400, addedGap * 3 + (remaining == 0 ? 400 + importance * 2 : 0));
}

int HoldValue(CArea *area, CArmy *army) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    int score = -30 - movementCost * 20 - DepartureRisk(source, army);
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += AreaObjectiveValue(country, target) + (IsEnemy(country, target) ? 35 : 10);
    if (target->country == country && threat > defenders)
        score += std::min(650, std::min(ownPower, threat - defenders) * 2) +
                 std::min(300, AreaObjectiveValue(country, target) / 2);
    score -= std::min(1000, std::max(0, threat - defenders - ownPower));
    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
"#####],
        after: r#####"    int score = -30 - movementCost * 20 - DepartureRisk(source, army);
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += AreaObjectiveValue(country, target) + (IsEnemy(country, target) ? 35 : 10);
    const int need = DefenseNeed(country, target->id);
    if (target->country == country && need > 0)
        score += std::min(1200, std::min(ownPower, need) * 3) + DefensePriority(country, target->id);
    score -= std::min(1000, std::max(0, threat - defenders - ownPower));
    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    g_tacticalAttacks.clear();
    g_incomingPower.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
"#####],
        after: r#####"void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"#include "../CardAvailability.h"
#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
"#####],
        after: r#####"#include "../CardAvailability.h"
#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        this->getAiPercent(countryIndex);

        this->analyseCompositePower();

        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);

        if (HasMobilizableRemoteProtector(curCountry)) {
            this->moveAndAttack();
            if (this->action) return &(CActionAssist::Instance()->actionNode);
        }

        bool cardAction = false;
        if (NeedsRemoteProtector(curCountry)) {

            cardAction = CActionAssist::Instance()->purChaseDraftCard(false);
            if (!cardAction) {
"#####],
        after: r#####"        this->getAiPercent(countryIndex);

        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);

        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);

        if (HasMobilizableRemoteProtector(curCountry) || AIStrategy::HasDefenseEmergency(curCountry)) {
            this->moveAndAttack();
            if (this->action) return &(CActionAssist::Instance()->actionNode);
        }

        bool cardAction = false;
        if (NeedsRemoteProtector(curCountry) || AIStrategy::HasDefenseEmergency(curCountry)) {

            cardAction = CActionAssist::Instance()->purChaseDraftCard(false);
            if (!cardAction) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        return a.first > b.first;
    });
    int restArea = -1, restArmy = -1;
    for (const auto &entry : areas) {
        CArea *area = g_Scene.GetArea(entry.second);
        AIStrategy::ClearAttackCandidateMarks();
"#####],
        after: r#####"        return a.first > b.first;
    });
    int restArea = -1, restArmy = -1;
    int bestValue = 0;
    ActionNode bestAction{};
    for (const auto &entry : areas) {
        CArea *area = g_Scene.GetArea(entry.second);
        AIStrategy::ClearAttackCandidateMarks();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"            if (restArea < 0) { restArea = area->id; restArmy = first; }
            continue;
        }
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = AIStrategy::IsMarkedAttackCandidate(area->id,
                best.actionToNextAreaTargetId, best.actionToNextAreaArmyIndex)
"#####],
        after: r#####"            if (restArea < 0) { restArea = area->id; restArmy = first; }
            continue;
        }
        if (best.targetValue <= bestValue) continue;
        bestValue = best.targetValue;
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = AIStrategy::IsMarkedAttackCandidate(area->id,
                best.actionToNextAreaTargetId, best.actionToNextAreaArmyIndex)
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        assist->actionNode.targetAreaId = best.actionToNextAreaTargetId;
        assist->actionNode.armyIndex = best.actionToNextAreaArmyIndex;
        assist->actionNode.x1888 = 0;
        this->action = true;
        return;
    }
"#####],
        after: r#####"        assist->actionNode.targetAreaId = best.actionToNextAreaTargetId;
        assist->actionNode.armyIndex = best.actionToNextAreaArmyIndex;
        assist->actionNode.x1888 = 0;
        bestAction = assist->actionNode;
    }
    if (bestValue > 0) {
        assist->actionNode = bestAction;
        if (bestAction.actionType == ActionNode::MOVE_NODE)
            AIStrategy::CommitStrategicMove(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex), bestAction.targetAreaId);
        this->action = true;
        return;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"#include "easytech.h"
#include "../CardAvailability.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include <algorithm>

"#####],
        after: r#####"#include "easytech.h"
#include "../CardAvailability.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include <algorithm>

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"
        int enemyThreatenVal = this->getNeighbor(areaId, 2010, 1, 1);
        int importance = areaValue + 2 * enemyThreatenVal;
        int curAreaArmyHp = CActionAssist::calcAreaArmyHp(curArea, false);
        if (curAreaArmyHp < 0) curAreaArmyHp = 0;
        bool remoteProtectionEmergency = !navy && NeedsProtectorAtArea(curCountry, curArea);
        if (hasRemoteProtectionEmergency && !remoteProtectionEmergency) continue;
        switch (curArea->info.areaType) {
            case CAPITAL:
                importance += 160;
"#####],
        after: r#####"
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"        }

        int random = GetAIRand() % 100;
        if (!remoteProtectionEmergency) {
            if ((float) curAreaArmyHp >= 0.75 * (float) importance){

                if (random <= 80) continue;
"#####],
        after: r#####"        }

        int random = GetAIRand() % 100;
        if (!remoteProtectionEmergency && !strategicEmergency) {
            if ((float) curAreaArmyHp >= 0.75 * (float) importance){

                if (random <= 80) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"        if (basicConstructionCheck){
            int curDiff = importance - curAreaArmyHp;
            if (remoteProtectionEmergency) curDiff += 100000;
            if (globalBenefit < curDiff){

                globalBenefit = curDiff;
"#####],
        after: r#####"        if (basicConstructionCheck){
            int curDiff = importance - curAreaArmyHp;
            if (remoteProtectionEmergency) curDiff += 100000;
            if (strategicEmergency) curDiff += 100000 + AIStrategy::DefensePriority(curCountry, areaId);
            if (globalBenefit < curDiff){

                globalBenefit = curDiff;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"
    bool emergency = card->id == SUPPLY_LINE_CARD || card->id == DEFEND_ART_CARD ||
                     (IsLandDraftCard(country, card) &&
                      (HasThreatenedRemoteArea(country) || HasOutmatchedFrontline(country)));
    if (!AIStrategy::CanAffordCardWithReserve(country, card, emergency)) return false;

    if (card->id == SUPPLY_LINE_CARD || card->id == DEFEND_ART_CARD ||
        card->id == COMMANDER_CARD) {
        return true;
    }
"#####],
        after: r#####"
    bool emergency = card->id == SUPPLY_LINE_CARD || card->id == DEFEND_ART_CARD ||
                     (IsLandDraftCard(country, card) &&
                      (HasThreatenedRemoteArea(country) || HasOutmatchedFrontline(country) ||
                       AIStrategy::HasDefenseEmergency(country)));
    if (!AIStrategy::CanAffordCardWithReserve(country, card, emergency)) return false;

    if (emergency || card->id == SUPPLY_LINE_CARD || card->id == DEFEND_ART_CARD ||
        card->id == COMMANDER_CARD) {
        return true;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../MapPerformance.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../MapPerformance.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"    CArmy *army = start != nullptr ? start->GetArmy(ArmyIndex) : nullptr;
    if (army == nullptr || army->basicAbilities == nullptr || !start->info.enable) return -1;
    this->targetNodeType = 0;
    if (!AIStrategy::HasStrategicTargets(start->country)) return -1;
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    static thread_local std::vector<int> costs, firstStep;
"#####],
        after: r#####"    CArmy *army = start != nullptr ? start->GetArmy(ArmyIndex) : nullptr;
    if (army == nullptr || army->basicAbilities == nullptr || !start->info.enable) return -1;
    this->targetNodeType = 0;
    if (!AIStrategy::HasStrategicTargets(start->country) && !AIStrategy::HasDefenseEmergency(start->country)) return -1;
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    static thread_local std::vector<int> costs, firstStep;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"    visited[AreaID] = generation;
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
"#####],
        after: r#####"    visited[AreaID] = generation;
    firstStep[AreaID] = -1;
    pending.push({0, AreaID});
    int bestStep = -1, bestValue = 0, bestCost = INT_MAX, bestTarget = -1;
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        if (bestValue > 3100 * 12 / (cost + 6)) break;
        CArea *area = g_Scene.GetArea(current);
        if (area == nullptr || !area->info.enable) continue;
        if (current != AreaID && area->armyCount == 0 && AIStrategy::IsRemote(army)) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"                bestValue = value;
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
"#####],
        after: r#####"                bestValue = value;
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
        if (current != AreaID && AIStrategy::IsEnemy(start->country, area)) {
            if (firstStep[current] == current && area->armyCount > 0) continue;
            const int objective = AIStrategy::AreaObjectiveValue(start->country, area);
            int value = objective + (area->armyCount > 0 ? 260 : 20) +
                AIStrategy::StrategicRouteValue(start->country, area, army);
            if (army->IsNavy() && !area->info.sea && area->armyCount == 0 && area->info.areaType != PORT) value = 0;
            value = value * 12 / (cost + 6);
            if (value > bestValue || (value == bestValue && cost < bestCost)) {
                bestValue = value;
                bestCost = cost;
                bestStep = firstStep[current];
                bestTarget = current;
            }
        }
        if (current != AreaID && area->armyCount > 0 && area->country != start->country) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"        }
    }
    this->targetNodeType = std::min(9, bestValue / 60);
    return bestStep;
}

"#####],
        after: r#####"        }
    }
    this->targetNodeType = std::min(9, bestValue / 60);
    AIStrategy::NoteRouteCandidate(army, bestStep, bestTarget);
    return bestStep;
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"    }
    if (mode == 0x4000) {
        for (const auto &node : this->actionToNextAreaTargetIdList)
            if (node.actionToNextAreaArmyIndex == armyIndex && node.targetValue >= 200) return;
        if (AIStrategy::HoldValue(source, army) >= 250 || AIStrategy::DepartureRisk(source, army) >= 600) return;
        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
"#####],
        after: r#####"    }
    if (mode == 0x4000) {
        for (const auto &node : this->actionToNextAreaTargetIdList)
            if (node.actionToNextAreaArmyIndex == armyIndex && node.targetValue >= 200 &&
                !AIStrategy::HasDefenseEmergency(country)) return;
        if (AIStrategy::HoldValue(source, army) >= 250 || AIStrategy::DepartureRisk(source, army) >= 600) return;
        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"        const int cost = GetArmyTransitionMovementCost(army, areaId, next);
        int value = AIStrategy::MoveValue(source, target, army, cost);
        value += 80 + std::min(360, this->targetNodeType * 40);
        add(next, value, false);
    }
}
"#####],
        after: r#####"        const int cost = GetArmyTransitionMovementCost(army, areaId, next);
        int value = AIStrategy::MoveValue(source, target, army, cost);
        value += 80 + std::min(360, this->targetNodeType * 40);
        value += AIStrategy::StrategicMoveValue(army, next);
        add(next, value, false);
    }
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"#include <algorithm>
#include "easytech.h"
#include "../CountryDisplayName.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include <algorithm>
#include "easytech.h"
#include "../CountryDisplayName.h"
#include "../ai/AIPlans.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r#####"void CGameManager::ClearBattle() {
"#####],
        after: r#####"void CGameManager::ClearBattle() {
    AIStrategy::ResetCampaignPlans();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r#####"#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
#include "../GameSaveValidation.h"
#include "../MapSaveVersion.h"
#include <cstdio>
#include <cstdint>
"#####],
        after: r#####"#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
#include "../GameSaveValidation.h"
#include "../ai/AIPlans.h"
#include "../MapSaveVersion.h"
#include <cstdio>
#include <cstdint>
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r#####"        written = WriteConquestScenarioEventsExtension(pEcFile) && written;
        written = WriteArmyInstanceOverridesExtension(pEcFile) && written;
        written = WriteDiplomacySaveExtension(pEcFile) && written;
        written = WriteGameplaySave(pEcFile) && written;
        written = WriteMapVersionSaveFooter(pEcFile, this->mapId) && written;
        written = FlushDocumentSave(pEcFile) && written;
        pEcFile->Close();
        if (written && HasLlmSaveState()) {
            ecFile verified;
            written = verified.Open(temporaryPath, "rb");
            if (written) { written = ValidateGameplaySave(&verified); verified.Close(); }
        }
        bool committed = written && std::rename(temporaryPath, finalPath) == 0;
        if (committed) {
"#####],
        after: r#####"        written = WriteConquestScenarioEventsExtension(pEcFile) && written;
        written = WriteArmyInstanceOverridesExtension(pEcFile) && written;
        written = WriteDiplomacySaveExtension(pEcFile) && written;
        written = AIStrategy::WriteCampaignPlans(pEcFile) && written;
        written = WriteGameplaySave(pEcFile) && written;
        written = WriteMapVersionSaveFooter(pEcFile, this->mapId) && written;
        written = FlushDocumentSave(pEcFile) && written;
        pEcFile->Close();
        if (written) {
            ecFile verified;
            written = verified.Open(temporaryPath, "rb");
            if (written) { written = ValidateGameplaySave(&verified) && AIStrategy::ValidateCampaignPlans(&verified); verified.Close(); }
        }
        bool committed = written && std::rename(temporaryPath, finalPath) == 0;
        if (committed) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r#####"
        GameSave::Core core;
        const char *error = nullptr;
        if (!GameSave::ReadCore(*pEcFile, core, error) || !StageGameplaySave(pEcFile)) {
            WriteNativeLog("SaveGame", "load rejected file=%s reason=%s", FileName, error);
            pEcFile->Close();
            delete pEcFile;
"#####],
        after: r#####"
        GameSave::Core core;
        const char *error = nullptr;
        AIStrategy::CampaignPlans restoredPlans;
        AIStrategy::ArmyPlans restoredOrders;
        bool readable = GameSave::ReadCore(*pEcFile, core, error) && StageGameplaySave(pEcFile);
        if (readable && !AIStrategy::ReadCampaignPlans(pEcFile, core, restoredPlans, &restoredOrders)) {
            readable = false;
            error = "SAVE_AI_PLAN_INVALID";
        }
        if (!readable) {
            WriteNativeLog("SaveGame", "load rejected file=%s reason=%s", FileName, error);
            pEcFile->Close();
            delete pEcFile;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r#####"        this->victoryTurn = Header.victoryTurn;
        this->greatVictoryTurn = Header.greatVictoryTurn;
        this->randSeed = Header.randSeed;
        this->isPause = Header.isPause;
        g_Scene.camera.SetPos(Header.xCamera, Header.yCamera, false);
        g_Scene.camera.scale = Header.scaleCamera;
"#####],
        after: r#####"        this->victoryTurn = Header.victoryTurn;
        this->greatVictoryTurn = Header.greatVictoryTurn;
        this->randSeed = Header.randSeed;
        AIStrategy::campaignPlans = std::move(restoredPlans);
        AIStrategy::armyPlans = std::move(restoredOrders);
        this->isPause = Header.isPause;
        g_Scene.camera.SetPos(Header.xCamera, Header.yCamera, false);
        g_Scene.camera.scale = Header.scaleCamera;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r#####"    GameSave::Core core;
    const char *error = nullptr;
    ifOk = GameSave::ReadCore(tmp_file, core, error);
    if (ifOk && (!ValidateMapVersionSaveFooter(&tmp_file, core.header.mapId) || !ValidateGameplaySave(&tmp_file))) {
        ifOk = false;
        error = "SAVE_MAP_VERSION_INVALID";
    }

    static_assert(offsetof(SaveHeader, randSeed) == 0xBCu, "original save header ABI changed");
"#####],
        after: r#####"    GameSave::Core core;
    const char *error = nullptr;
    ifOk = GameSave::ReadCore(tmp_file, core, error);
    AIStrategy::CampaignPlans savedPlans;
    if (ifOk && (!ValidateMapVersionSaveFooter(&tmp_file, core.header.mapId) || !ValidateGameplaySave(&tmp_file))) {
        ifOk = false;
        error = "SAVE_MAP_VERSION_INVALID";
    }
    if (ifOk && !AIStrategy::ReadCampaignPlans(&tmp_file, core, savedPlans)) {
        ifOk = false;
        error = "SAVE_AI_PLAN_INVALID";
    }

    static_assert(offsetof(SaveHeader, randSeed) == 0xBCu, "original save header ABI changed");
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r#####"    if (!file.Open(GetDocumentPath(fileName), "rb")) return false;
    GameSave::Core core;
    const char *error = nullptr;
    const bool valid = GameSave::ReadCore(file, core, error)
        && ValidateMapVersionSaveFooter(&file, core.header.mapId)
        && ValidateGameplaySave(&file);
    file.Close();
    if (!valid) WriteNativeLog("SaveGame", "load preflight rejected file=%s reason=%s", fileName,
                              error != nullptr ? error : "SAVE_MAP_VERSION_INVALID");
"#####],
        after: r#####"    if (!file.Open(GetDocumentPath(fileName), "rb")) return false;
    GameSave::Core core;
    const char *error = nullptr;
    AIStrategy::CampaignPlans savedPlans;
    bool valid = GameSave::ReadCore(file, core, error)
        && ValidateMapVersionSaveFooter(&file, core.header.mapId)
        && ValidateGameplaySave(&file);
    if (valid && !AIStrategy::ReadCampaignPlans(&file, core, savedPlans)) {
        valid = false;
        error = "SAVE_AI_PLAN_INVALID";
    }
    file.Close();
    if (!valid) WriteNativeLog("SaveGame", "load preflight rejected file=%s reason=%s", fileName,
                              error != nullptr ? error : "SAVE_MAP_VERSION_INVALID");
"#####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r#####"            "先阅读mechanics、各国defeat和playerObjectives，辨明盟友与战争状态，制定获胜路径；保护决定本国存亡的首都/核心/领土/部队。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "regions覆盖全图，battlefield只是重点战场摘要，legal样例不是全部合法行动。ownUnitCount和activeUnitCount是本国部队总数及仍激活数量，queryResult默认给出本国地块第一页。必须关注所有部队，不能用摘要省略代替全军决策。" +
            "可用最多16个{\"type\":\"objective\",\"target\":地块号}记录战略目标，但objective不触发任何行动，本地也不会据此自动调兵。你须为实际执行选择具体部队及指令。" +
            "分页查询同样放入actions：{\"type\":\"owned\",\"after\":上页nextAfter}枚举全部本国地块；{\"type\":\"inspect\",\"target\":地块号}查看可见地块；{\"type\":\"units|links\",\"target\":地块号,\"after\":上页nextAfter}读取全部叠兵或连接；{\"type\":\"legal\",\"from\":部队地块,\"unit\":部队uid,\"after\":上页nextAfter}枚举该部队全部合法移动和攻击目标。首次after=-1，nextAfter=-1表示分页结束，不要在末页之后重新从头循环。查询不推进回合，结果在下次queryResult中；查询必须是本批最后一条指令。" +
            "行动格式：{\"type\":\"move|attack|front|hold\",\"from\":来源地块,\"target\":目标地块,\"unit\":部队uid}；" +
            "{\"type\":\"card\",\"card\":卡号,\"target\":地块号,\"unit\":仅单位卡需要的uid}；{\"type\":\"end\"}。" +
"#####],
        after: r#####"            "先阅读mechanics、各国defeat和playerObjectives，辨明盟友与战争状态，制定获胜路径；保护决定本国存亡的首都/核心/领土/部队。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "regions覆盖全图，battlefield只是重点战场摘要，legal样例不是全部合法行动。ownUnitCount和activeUnitCount是本国部队总数及仍激活数量，queryResult默认给出本国地块第一页。必须关注所有部队，不能用摘要省略代替全军决策。" +
            "每次部署先预判可见敌军下个回合恢复行动力后的可达位置和移动后攻击范围：按有向links逐边累加entry费用，应用crossCountry、海陆运输、射程与外交限制，不能只看相邻地块。区分可能到达与最可能进攻，优先分析首都、城市、工业、资源产地和通往这些地点的防线缺口；同一敌军不能同时计作向多个方向投入的完整兵力。hidden区域保持未知，不虚构敌人或断言安全。" +
            "先给受威胁的重要据点分配足够守军和机动增援，再安排进攻；检查每次调走部队或攻击后占领是否暴露原驻地和后方。援军按到达所需回合分批安排，计入在途部队，避免所有部队追同一个目标。危急点优先使用能够及时抵达的现有兵力，征兵同时核对出兵地点、费用、容量与形成战力的时间；守军不足时明确取舍与撤退接应。" +
            "在memory中保存滚动2至4回合的具体计划：目标地点及用途、优先级、需要与已投入的兵力、增援来源及预计到达回合、进攻集结和后备队、触发改计划的条件。每轮对照真实战报记录已完成和仍未完成的阶段，未完成目标持续执行；失守、敌军转向、外交变化、路线失效或兵力损失时及时重算，不能机械重放旧动作。用国家和目标地点保存计划，部队uid只使用本轮战报中的身份。memory会随存档恢复，旧存档没有计划时从当前局面建立。" +
            "可用最多16个{\"type\":\"objective\",\"target\":地块号}记录战略目标，包含需要守住的己方重要据点；objective不触发任何行动，本地也不会据此自动调兵。你须为实际执行选择具体部队及指令。" +
            "分页查询同样放入actions：{\"type\":\"owned\",\"after\":上页nextAfter}枚举全部本国地块；{\"type\":\"inspect\",\"target\":地块号}查看可见地块；{\"type\":\"units|links\",\"target\":地块号,\"after\":上页nextAfter}读取全部叠兵或连接；{\"type\":\"legal\",\"from\":部队地块,\"unit\":部队uid,\"after\":上页nextAfter}枚举该部队全部合法移动和攻击目标。首次after=-1，nextAfter=-1表示分页结束，不要在末页之后重新从头循环。查询不推进回合，结果在下次queryResult中；查询必须是本批最后一条指令。" +
            "行动格式：{\"type\":\"move|attack|front|hold\",\"from\":来源地块,\"target\":目标地块,\"unit\":部队uid}；" +
            "{\"type\":\"card\",\"card\":卡号,\"target\":地块号,\"unit\":仅单位卡需要的uid}；{\"type\":\"end\"}。" +
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.h",
        before: &[],
        after: r#####"#pragma once

#include <map>
#include <string>
#include <vector>

struct CArmy;
struct CArea;
struct CCountry;
struct ecFile;
namespace GameSave { struct Core; }

namespace AIStrategy {
struct Objective {
    Objective() = default;
    Objective(int area, int kind, int created, int expires, int required = 0)
        : area(area), kind(kind), created(created), expires(expires), required(required) {}
    int area = -1;
    int kind = 0;
    int created = 0;
    int expires = 0;
    int required = 0;
};
using CampaignPlans = std::map<std::string, std::vector<Objective>>;
struct ArmyPlan {
    std::string country;
    int target = -1, created = 0, expires = 0;
};
using ArmyPlans = std::map<std::string, ArmyPlan>;
extern CampaignPlans campaignPlans;
extern ArmyPlans armyPlans;
void ResetCampaignPlans();
void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
int DefenseNeed(CCountry *country, int area);
int RequiredDefense(CCountry *country, int area);
bool HasDefenseEmergency(CCountry *country);
int DefensePriority(CCountry *country, int area);
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army);
void NoteRouteCandidate(CArmy *army, int step, int target);
void CommitStrategicMove(CArmy *army, int step);
int StrategicMoveValue(CArmy *army, int target);
bool WriteCampaignPlans(ecFile *file);
bool ReadCampaignPlans(ecFile *file, const GameSave::Core &core, CampaignPlans &plans, ArmyPlans *orders = nullptr);
bool ValidateCampaignPlans(ecFile *file);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "AIPlans.h"
#include "AIStrategy.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include "../MapPerformance.h"
#include <algorithm>
#include <climits>
#include <cstdio>
#include <functional>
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
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::map<std::string, CArmy *> liveArmies;
std::map<CArmy *, int> armyAreas;
std::vector<int> pledgedPower;
unsigned int nextIdentity = 0;

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
    int result = 0;
    if (area) for (int i = 0; i < area->armyCount; ++i) result = AddPower(result, ArmyPower(area->GetArmy(i)));
    return result;
}
int Round() { return g_GameManager.currentTurnNumMinusOne; }
int Importance(CCountry *country, CArea *area) {
    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
    CCountry *owner = army->country ? army->country : source->country;
    if (!owner || !CanCountryInitiateAttack(owner, country, IsDiplomacyAiControlled(owner))) return;
    const int budget = TurnMovement(army, source);
    if (budget <= 0) return;
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, attackDistance;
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
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (!army->IsTransport() || (current == source->id && army->hp > army->GetMaxStrength() / 2)) {
                for (int id = 0; id < count; ++id) {
                    CArea *target = g_Scene.GetArea(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    if (army->IsTransport()) {
                        if (!target->info.sea && target->armyCount == 0 && !target->armyDrafting &&
                            AreaHasUnitSpace(target) && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                            mark(id, true);
                    } else mark(id, false);
                }
            }
        } else if (ability->targetingMode == ARMY_TARGET_RANGE) {
            if (++rangeGeneration == 0) { std::fill(ranged.begin(), ranged.end(), 0); rangeGeneration = 1; }
            std::vector<int> queue{current}; ranged[current] = rangeGeneration; attackDistance[current] = 0;
            for (size_t head = 0; head < queue.size(); ++head) {
                const int from = queue[head], distance = attackDistance[from];
                if (distance >= std::max(1, ability->minRange)) mark(from, false);
                if (distance >= ability->maxRange) continue;
                for (int i = 0; i < g_Scene.GetNumAdjacentAreas(from); ++i) {
                    int next = g_Scene.GetAdjacentAreaID(from, i);
                    if (next < 0 || next >= count || ranged[next] == rangeGeneration) continue;
                    ranged[next] = rangeGeneration; attackDistance[next] = distance + 1; queue.push_back(next);
                }
            }
        } else {
            for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i)
                mark(g_Scene.GetAdjacentAreaID(current, i), ability->canOccupy);
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
            if (!CanPlanMoveTo(current, next, index, source->id)) continue;
            CArea *target = g_Scene.GetArea(next);
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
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
}

void ResetCampaignPlans() {
    campaignPlans.clear(); planningCountry = nullptr;
    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    planningCountry = country; routeCandidates.clear();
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
        if (!owner || owner->defeated) it = campaignPlans.erase(it); else ++it;
    }
    auto &plans = campaignPlans[country->id];
    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        return !target || !target->info.enable || plan.expires < Round() ||
               (plan.kind == 0 ? target->country != country : !IsEnemy(country, target));
    }), plans.end());
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) continue;
        const Threat &threat = threats[id];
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
    }
    for (const auto &plan : plans) {
        if (plan.kind != 0 || threats[plan.area].possible > 0) continue;
        CArea *area = g_Scene.GetArea(plan.area);
        const int reserve = plan.required / 3;
        defenseRequirements[plan.area] = reserve;
        defenseNeeds[plan.area] = std::max(0, reserve - AreaStrength(area));
        defensePriorities[plan.area] = std::min(500, Importance(country, area));
    }
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
        const auto live = liveArmies.find(it->first);
        CArmy *army = live == liveArmies.end() ? nullptr : live->second;
        CArea *target = g_Scene.GetArea(it->second.target);
        if (!army || !army->country || it->second.country != army->country->id ||
            !target || !target->info.enable || it->second.expires < Round() ||
            armyAreas[army] == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, armyAreas[army]) ||
            (target->country == army->country && !target->CanContainArmy(army)) ||
            (target->country != army->country && !IsEnemy(army->country, target))) {
            it = armyPlans.erase(it); continue;
        }
        if (army->country == country && target->country == country) {
            if (pledgedPower[target->id] >= defenseNeeds[target->id]) { it = armyPlans.erase(it); continue; }
            pledgedPower[target->id] = AddPower(pledgedPower[target->id], ArmyPower(army));
        }
        ++it;
    }
}

int ForecastPower(CCountry *country, int area) {
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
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
    return country == planningCountry && std::any_of(defenseNeeds.begin(), defenseNeeds.end(), [](int v) { return v > 0; });
}
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army) {
    const char *identity = GetArmyInstanceId(army);
    auto order = identity ? armyPlans.find(identity) : armyPlans.end();
    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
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
void CommitStrategicMove(CArmy *army, int step) {
    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != step || !planningCountry) return;
    CArea *target = g_Scene.GetArea(route->second.second);
    if (!target || (target->country != planningCountry && !IsEnemy(planningCountry, target))) return;
    std::string identity;
    if (const char *existing = GetArmyInstanceId(army)) identity = existing;
    else {
        do {
            char generated[65]{};
            ::snprintf(generated, sizeof(generated), "ai:%s:%d:%u", planningCountry->id, Round(), ++nextIdentity);
            identity = generated;
        }
        while (liveArmies.count(identity) || armyPlans.count(identity));
        SetArmyInstanceId(army, identity.c_str());
        liveArmies[identity] = army;
    }
    if (liveArmies[identity] != army) return;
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanSave.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "AIPlans.h"
#include "../GameSaveValidation.h"
#include "../NativeLog.h"
#include <climits>
#include <cstring>
#include <set>
#include <cstdint>

namespace AIStrategy {
namespace {
const char Magic[8] = {'W','C','2','A','I','P','L','1'};
const size_t MaximumBytes = 16 * 1024 * 1024;
unsigned int U32(const unsigned char *p) {
    return static_cast<unsigned int>(p[0]) | (static_cast<unsigned int>(p[1]) << 8) |
           (static_cast<unsigned int>(p[2]) << 16) | (static_cast<unsigned int>(p[3]) << 24);
}
void Put(std::vector<unsigned char> &data, unsigned int value) {
    for (int i = 0; i < 4; ++i) data.push_back(static_cast<unsigned char>(value >> (8 * i)));
}
void Text(std::vector<unsigned char> &data, const std::string &value) {
    Put(data, value.size()); data.insert(data.end(), value.begin(), value.end());
}
unsigned int Sum(const std::vector<unsigned char> &data) {
    unsigned int hash = 2166136261u;
    for (auto byte : data) hash = (hash ^ byte) * 16777619u;
    return hash;
}
struct Reader {
    explicit Reader(const std::vector<unsigned char> &bytes) : data(bytes) {}
    const std::vector<unsigned char> &data;
    size_t offset = 0;
    bool Number(int &value, int maximum = INT_MAX) {
        if (data.size() - offset < 4) return false;
        const unsigned int number = U32(data.data() + offset); offset += 4;
        if (number > static_cast<unsigned int>(maximum)) return false;
        value = number; return true;
    }
    bool String(std::string &value, int maximum) {
        int size = 0;
        if (!Number(size, maximum) || static_cast<size_t>(size) > data.size() - offset) return false;
        value.assign(reinterpret_cast<const char *>(data.data() + offset), size); offset += size;
        return value.find('\0') == std::string::npos;
    }
};
bool Invalid() { WriteNativeLog("SaveGame", "AI campaign plan extension invalid; save retained"); return false; }
}

bool WriteCampaignPlans(ecFile *file) {
    if (campaignPlans.empty()) return true;
    CampaignPlans activePlans;
    for (const auto &entry : campaignPlans) {
        CCountry *country = g_GameManager.FindCountry(entry.first.c_str());
        if (!country || country->defeated) continue;
        for (const auto &plan : entry.second) {
            CArea *target = g_Scene.GetArea(plan.area);
            if (!target || !target->info.enable || !target->country || plan.expires < g_GameManager.currentTurnNumMinusOne) continue;
            activePlans[entry.first].push_back(plan);
        }
    }
    std::vector<unsigned char> data;
    Put(data, 1); Put(data, g_GameManager.mapId); Put(data, g_GameManager.currentTurnNumMinusOne);
    Text(data, g_GameManager.battleFileName);
    Put(data, activePlans.size());
    for (const auto &entry : activePlans) {
        Text(data, entry.first); Put(data, entry.second.size());
        for (const auto &plan : entry.second) {
            Put(data, plan.area); Put(data, plan.kind); Put(data, plan.created); Put(data, plan.expires);
            Put(data, plan.required);
        }
    }
    struct SavedOrder { std::string identity; ArmyPlan plan; int source, index; };
    std::vector<SavedOrder> orders;
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *source = g_Scene.GetArea(id);
        if (!source || !source->info.enable || !source->country) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            const char *identity = army ? GetArmyInstanceId(army) : nullptr;
            auto found = identity ? armyPlans.find(identity) : armyPlans.end();
            if (found == armyPlans.end() || army->hp <= 0 || found->second.country != source->country->id ||
                found->second.expires < g_GameManager.currentTurnNumMinusOne) continue;
            CArea *target = g_Scene.GetArea(found->second.target);
            if (!target || !target->info.enable || !target->country) continue;
            orders.push_back({identity, found->second, id, index});
        }
    }
    Put(data, orders.size());
    for (const auto &order : orders) {
        Text(data, order.identity); Text(data, order.plan.country);
        Put(data, order.source); Put(data, order.index); Put(data, order.plan.target);
        Put(data, order.plan.created); Put(data, order.plan.expires);
    }
    if (data.size() > MaximumBytes) return Invalid();
    std::vector<unsigned char> footer;
    Put(footer, data.size()); Put(footer, Sum(data)); footer.insert(footer.end(), Magic, Magic + 8);
    return file && file->Write(data.data(), data.size()) && file->Write(footer.data(), footer.size());
}

bool ReadCampaignPlans(ecFile *file, const GameSave::Core &core, CampaignPlans &plans, ArmyPlans *orders) {
    plans.clear();
    if (orders) orders->clear();
    if (!file) return false;
    const long position = file->GetCurPos();
    struct Restore { ecFile *file; long position; ~Restore() { file->Seek(position, SEEK_SET); } } restore{file, position};
    long end = file->GetSize();
    if (end >= 80) {
        unsigned char map[8]{};
        if (!file->Seek(end - 80, SEEK_SET) || !file->Read(map, 8)) return Invalid();
        if (!std::memcmp(map, "WC2MAPV1", 8)) end -= 80;
    }
    if (end < 16) return true;
    unsigned char footer[16]{};
    if (!file->Seek(end - 16, SEEK_SET) || !file->Read(footer, 16)) return Invalid();
    if (!std::memcmp(footer + 8, "WC2RUL01", 8)) {
        const unsigned int size = U32(footer);
        if (size > static_cast<unsigned long>(end - 16)) return Invalid();
        end -= 16 + size;
        if (end < 16) return true;
        if (!file->Seek(end - 16, SEEK_SET) || !file->Read(footer, 16)) return Invalid();
    }
    if (std::memcmp(footer + 8, Magic, 8)) return true;
    const unsigned int size = U32(footer);
    const uint64_t coreBytes = sizeof(SaveHeader) + core.countries.size() * sizeof(SaveCountryInfo) + core.areas.size() * sizeof(SaveAreaInfo);
    if (!size || size > MaximumBytes || size > static_cast<unsigned long>(end - 16) ||
        static_cast<uint64_t>(end - 16 - size) < coreBytes) return Invalid();
    std::vector<unsigned char> data(size);
    if (!file->Seek(end - 16 - size, SEEK_SET) || !file->Read(data.data(), size) || Sum(data) != U32(footer + 4)) return Invalid();
    Reader reader{data};
    int version, map, round, countries;
    std::string scenario;
    if (!reader.Number(version, 1) || version != 1 || !reader.Number(map) || map != core.header.mapId ||
        !reader.Number(round) || round != core.header.currentTurnNumMinusOne ||
        !reader.String(scenario, 128) || scenario != core.header.battleFileName ||
        !reader.Number(countries, core.countries.size())) return Invalid();
    std::set<std::string> countryIds;
    std::set<int> areaIds;
    std::map<int, const SaveAreaInfo *> savedAreas;
    int armyCount = 0;
    for (const auto &country : core.countries) countryIds.insert(country.id);
    for (const auto &area : core.areas) { areaIds.insert(area.id); savedAreas[area.id] = &area; armyCount += area.armyCount; }
    CampaignPlans restored;
    for (int i = 0; i < countries; ++i) {
        std::string country; int count;
        if (!reader.String(country, 64) || !countryIds.count(country) || restored.count(country) ||
            !reader.Number(count, 65534)) return Invalid();
        auto &objectives = restored[country];
        std::set<std::pair<int, int>> identities;
        for (int j = 0; j < count; ++j) {
            Objective plan;
            if (!reader.Number(plan.area, 32766) || !areaIds.count(plan.area) || !reader.Number(plan.kind, 1) ||
                !reader.Number(plan.created, round) || !reader.Number(plan.expires) || plan.expires < plan.created ||
                static_cast<long long>(plan.expires) > static_cast<long long>(round) + 4 ||
                !reader.Number(plan.required, 10000000) ||
                !identities.insert({plan.area, plan.kind}).second) return Invalid();
            objectives.push_back(plan);
        }
    }
    int orderCount;
    if (!reader.Number(orderCount, armyCount)) return Invalid();
    ArmyPlans restoredOrders;
    std::set<std::pair<int, int>> assignedUnits;
    for (int i = 0; i < orderCount; ++i) {
        std::string identity; ArmyPlan plan; int source, index;
        if (!reader.String(identity, 64) || identity.empty() || !reader.String(plan.country, 64) || !countryIds.count(plan.country) ||
            !reader.Number(source, 32766) || !savedAreas.count(source) ||
            !reader.Number(index, 3) || index >= savedAreas[source]->armyCount ||
            plan.country != core.countries[savedAreas[source]->countryIndex].id ||
            !reader.Number(plan.target, 32766) || !areaIds.count(plan.target) ||
            !reader.Number(plan.created, round) || !reader.Number(plan.expires) || plan.expires < plan.created ||
            static_cast<long long>(plan.expires) > static_cast<long long>(round) + 4 ||
            !assignedUnits.insert({source, index}).second || !restoredOrders.emplace(identity, plan).second) return Invalid();
    }
    if (reader.offset != data.size()) return Invalid();
    plans = std::move(restored); if (orders) *orders = std::move(restoredOrders); return true;
}

bool ValidateCampaignPlans(ecFile *file) {
    if (!file) return false;
    const long position = file->GetCurPos();
    GameSave::Core core; const char *error = nullptr; CampaignPlans plans;
    const bool valid = file->Seek(0, SEEK_SET) && GameSave::ReadCore(*file, core, error) && ReadCampaignPlans(file, core, plans);
    file->Seek(position, SEEK_SET); return valid;
}
}
"#####,
    },
];
