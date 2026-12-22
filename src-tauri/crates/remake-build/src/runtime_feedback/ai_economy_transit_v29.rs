use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area) {
            return supports(area)&&(area->country==owner||
                (area->armyCount==0&&(area->info.sea||
                 (ability->canOccupy&&!IsFriendly(owner,area)&&
                  CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner))))));
"######],
        after: r######"        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area) {
            return supports(area)&&(area->country==owner||
                (!area->info.sea&&AreDiplomaticAllies(owner,area->country)&&IsFriendly(owner,area))||
                (area->armyCount==0&&(area->info.sea||
                 (ability->canOccupy&&!IsFriendly(owner,area)&&
                  CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner))))));
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(transit(area))seed(id,bias,enemy);
            };
            if(radiusAttack) {
"######],
        after: r######"            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(area->country!=owner&&AreDiplomaticAllies(owner,area->country)&&
                   !CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner)))return;
                if(transit(area))seed(id,bias,enemy);
            };
            if(radiusAttack) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"            const FrontLabel label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            if(!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
"######],
        after: r######"            const FrontLabel label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            CArea *position=g_Scene.GetArea(id);
            const bool alliedTransit=!position->info.sea&&position->country!=owner&&
                AreDiplomaticAllies(owner,position->country)&&IsFriendly(owner,position);
            if(!alliedTransit&&!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false) {
    if (!target || target->armyCount == 0 || !Ready(country, card, target->id, -1, false, purchaseReady)) return 0;
    int value = 0;
    if (card->id == NUCLEAR_BOMB_CARD) {
"######],
        after: r######"    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false, bool immediateAssault = false) {
    if (!target || target->armyCount == 0 || !Ready(country, card, target->id, -1, false, purchaseReady)) return 0;
    int value = 0;
    if (card->id == NUCLEAR_BOMB_CARD) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"        ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(bomber ? BOMBER_ARMY : AIRSTRIKE_ARMY, country->name);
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
"######],
        after: r######"        ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(bomber ? BOMBER_ARMY : AIRSTRIKE_ARMY, country->name);
        if (!ability) return 0;
        const int extra = GetMedalLevelRule(AIR_FORCE_MEDAL, country->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        for (int i = 0; i < (bomber ? target->armyCount : 1); ++i) {
            CArmy *victim = target->GetArmy(i);
            const float falloff = bomber ? std::max(0.0f, 1.0f - i / 5.0f) : 1.0f;
            // Paid air cards use AirStrikes/ApplyResult damage, not unit matchup or water modifiers.
            const auto hit = PredictDiceDamage(ability->minAttack + extra, ability->maxAttack + extra, 1, 0, 0, 0,
                target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
                victim->hp, false, falloff);
            int recovery=GetArmyAbility(victim->level)->turnRecovery;
            if(victim->HasCard(COMMANDER)&&victim->country)
                recovery=std::max(recovery,GetCommanderAbility(victim->country->GetCommanderLevel())->armyAbility.turnRecovery);
            const int damage=static_cast<int>(hit.mean-(immediateAssault?0:std::max(0,recovery)*(1-hit.lethalLower)));
            value += DamageWorth(victim,std::max(0,damage));
            value += static_cast<int>((UnitStrategicValue(victim)/3+VictoryAttackValue(victim))*hit.lethalLower);
        }
    }
    // A card is spent once; troops and infrastructure keep contributing next turn.
    return value - Cost(country, card, target->id) * 2;
}

int RecruitmentValue(CCountry *country, CArea *area, CardDef *card) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"    }
    for (CARD_ID id : {AIR_STRIKE_CARD, BOMBER_CARD, NUCLEAR_BOMB_CARD}) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        int value = AirValue(country, target, card);
        if (before.killChance >= 0.90 && before.deathChance <= 0.05 && target->armyCount == 1) value -= 400;
        if (value > best) { best = value; SetCard(action, card, target->id); }
    }
    return best > 40;
"######],
        after: r######"    }
    for (CARD_ID id : {AIR_STRIKE_CARD, BOMBER_CARD, NUCLEAR_BOMB_CARD}) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (before.killChance >= 0.90 && before.deathChance <= 0.05 && target->armyCount == 1) continue;
        int value = AirValue(country, target, card, false, true);
        if (value > best) { best = value; SetCard(action, card, target->id); }
    }
    return best > 40;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);WatchPlanningTransit(id, source->country);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        cached.route.push_back({phase,id,left,steps[key],staging[key],3});
        if (round == 0) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
            // but must not erase a route that needs no deployment this turn.
"######],
        after: r######"        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);WatchPlanningTransit(id, source->country);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        const bool canStop=id==source->id||movement.CanStopAt(id);
        if(canStop)cached.route.push_back({phase,id,left,steps[key],staging[key],3});
        if (round == 0&&canStop) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
            // but must not erase a route that needs no deployment this turn.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"            // Sea transitions can only reduce this upper bound. A route already
            // reaching this state with at least as much movement wins every tie.
            if(seen[nextState]==generation&&remaining[nextState]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(id,next,entryCost)) continue;
            CArea *destination = g_Scene.GetArea(next);
            int budget = left;
            if (!position->info.sea && destination->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport())
                budget = std::min(budget, NextTurnMovement(army, destination));
            offer(phase, next, budget - entryCost,
                  round==0&&steps[key]<0?next:steps[key], staging[key]);
        }
    }
    CompactApproachRoute(cached.route,count);
"######],
        after: r######"            // Sea transitions can only reduce this upper bound. A route already
            // reaching this state with at least as much movement wins every tie.
            if(seen[nextState]==generation&&remaining[nextState]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(id,next,entryCost,true)) continue;
            CArea *destination = g_Scene.GetArea(next);
            int budget = left;
            if (!position->info.sea && destination->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport())
                budget = std::min(budget, NextTurnMovement(army, destination));
            offer(phase, next, budget - entryCost,
                  round==0&&(steps[key]<0||!movement.CanStopAt(steps[key]))?next:steps[key], staging[key]);
        }
    }
    CompactApproachRoute(cached.route,count);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    using Node = std::pair<int, int>;
    std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
    costs[sourceId] = 0; first[sourceId] = -1; visited[sourceId] = generation; pending.emplace(0, sourceId);
    while (!pending.empty()) {
        const auto node = pending.top(); pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        CArea *area = g_Scene.GetArea(current); WatchPlanningMovement(current);
        if (!area || !area->info.enable) continue;
        cached.nodes.push_back({current, cost, first[current]});
        if(cost>=budget)continue;
        if (current != sourceId && area->armyCount > 0 && area->country != source->country) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            WatchPlanningMovement(next);
            if (next < 0 || next >= count) continue;
            const bool move = current == sourceId ? CActionAssist::Instance()->aiCheckMoveable(current, next, armyIndex, sourceId) :
                CanPlanMoveTo(current, next, armyIndex, sourceId);
            const bool attack = !move && g_Scene.CheckAttackableFrom(sourceId, current, next, armyIndex);
            if (!move && !attack) continue;
            const int total = cost + (move ? GetArmyTransitionMovementCost(army, current, next) : 1);
            if(total>budget)continue;
            if (visited[next] == generation && costs[next] <= total) continue;
            visited[next] = generation; costs[next] = total; first[next] = current == sourceId ? next : first[current];
            pending.emplace(total, next);
        }
    }
"######],
        after: r######"    using Node = std::pair<int, int>;
    std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
    costs[sourceId] = 0; first[sourceId] = -1; visited[sourceId] = generation; pending.emplace(0, sourceId);
    PlanningMoveContext present(sourceId,armyIndex,false),future(sourceId,armyIndex,true);
    while (!pending.empty()) {
        const auto node = pending.top(); pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != costs[current]) continue;
        CArea *area = g_Scene.GetArea(current); WatchPlanningMovement(current);
        if (!area || !area->info.enable) continue;
        const bool alliedTransit=current!=sourceId&&future.CanTransitThrough(current);
        const bool canStop=current==sourceId||future.CanStopAt(current);
        if(!alliedTransit||canStop)cached.nodes.push_back({current, cost, first[current]});
        if(cost>=budget)continue;
        if (current != sourceId && area->armyCount > 0 && area->country != source->country&&!alliedTransit) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            WatchPlanningMovement(next);
            if (next < 0 || next >= count) continue;
            const bool move = current == sourceId ? present.CanMoveTo(current,next,true) : future.CanMoveTo(current,next,true);
            const bool attack = canStop&&!move && g_Scene.CheckAttackableFrom(sourceId, current, next, armyIndex);
            if (!move && !attack) continue;
            const int total = cost + (move ? GetArmyTransitionMovementCost(army, current, next) : 1);
            if(total>budget)continue;
            if (visited[next] == generation && costs[next] <= total) continue;
            visited[next] = generation; costs[next] = total;
            first[next] = current == sourceId||first[current]<0||!future.CanStopAt(first[current])?next:first[current];
            pending.emplace(total, next);
        }
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"class PlanningMoveContext {
public:
    PlanningMoveContext(int armyArea, int armyIndex, bool futureTurn = true);
    bool CanMoveTo(int from, int target);
    // Reuse the exact cost already read during adjacency expansion. Retain the
    // public adjacency predicate so a customized traversal rule still applies.
    bool CanMoveToAdjacent(int from, int target, int entryCost);
private:
    bool CanEnterAdjacent(int from, int target, int entryCost);
    PlanningReadScope *reader;
    CArea *source;
    CArmy *army = nullptr;
"######],
        after: r######"class PlanningMoveContext {
public:
    PlanningMoveContext(int armyArea, int armyIndex, bool futureTurn = true);
    bool CanMoveTo(int from, int target, bool transit = false);
    // Reuse the exact cost already read during adjacency expansion. Retain the
    // public adjacency predicate so a customized traversal rule still applies.
    bool CanMoveToAdjacent(int from, int target, int entryCost, bool transit = false);
    bool CanStopAt(int target);
    bool CanTransitThrough(int target);
private:
    bool CanEnterAdjacent(int from, int target, int entryCost, bool transit);
    PlanningReadScope *reader;
    CArea *source;
    CArmy *army = nullptr;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        WatchPlanningProjection(current);
        if (current != source->id) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0) {
            const int key = (2 + breached) * count + current, restored = TurnMovement(army, position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
"######],
        after: r######"        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        WatchPlanningProjection(current);
        const bool transitOnly=current!=source->id&&movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
        if (current != source->id&&!transitOnly) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0&&!transitOnly) {
            const int key = (2 + breached) * count + current, restored = TurnMovement(army, position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()?std::vector<int>{}:PlanningAttackRange(owner,army,position);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);WatchPlanningProjection(targetId);
            const int key=horizon*count+targetId;
"######],
        after: r######"                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()||transitOnly?std::vector<int>{}:PlanningAttackRange(owner,army,position);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);WatchPlanningProjection(targetId);
            const int key=horizon*count+targetId;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            // movement route; they are independently used by combat prediction.
            const int key = (horizon * 2 + breached) * count + next;
            if(visited[key]==generation&&remaining[key]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(current,next,entryCost)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
"######],
        after: r######"            // movement route; they are independently used by combat prediction.
            const int key = (horizon * 2 + breached) * count + next;
            if(visited[key]==generation&&remaining[key]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(current,next,entryCost,true)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int next : PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
"######],
        after: r######"            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            PlanningMoveContext movement(id,index,true);
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                const bool transitOnly=current!=id&&position!=vacated&&
                    movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
                for (int next : transitOnly?std::vector<int>{}:PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = CanPlanMoveTo(current, next, index, id);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyArea(owner, target, IsDiplomacyAiControlled(owner)) &&
"######],
        after: r######"                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = movement.CanMoveTo(current,next,true);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyArea(owner, target, IsDiplomacyAiControlled(owner)) &&
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
                }
            }
"######],
        after: r######"                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated || movement.CanTransitThrough(next);
                    if (through) pending.push({available, next});
                }
            }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"#include "AIPlanningCache.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../GameplayRules.h"
#include "../LlmCommander.h"
"######],
        after: r######"#include "AIPlanningCache.h"
#include "../NativeAdjacency.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../DiplomacySystem.h"
#include "../GameplayRules.h"
#include "../LlmCommander.h"
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    ready=true;
}

bool AIStrategy::PlanningMoveContext::CanMoveTo(int from,int target) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,GetArmyTransitionMovementCost(army,from,target));
}

bool AIStrategy::PlanningMoveContext::CanMoveToAdjacent(int from,int target,int entryCost) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,entryCost);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost) {
    if(reader)reader->WatchTransit(target,source->country);
    CArea *targetArea=g_Scene.GetArea(target);
    if(!targetArea||!targetArea->info.enable)return false;
    if(reader) {
        reader->WatchTransit(from,attacker);
        if(attacker!=source->country)reader->WatchTransit(target,attacker);
    }
    CCountry *targetOccupant=ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
"######],
        after: r######"    ready=true;
}

bool AIStrategy::PlanningMoveContext::CanMoveTo(int from,int target,bool transit) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,GetArmyTransitionMovementCost(army,from,target),transit);
}

bool AIStrategy::PlanningMoveContext::CanMoveToAdjacent(int from,int target,int entryCost,bool transit) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,entryCost,transit);
}

bool AIStrategy::PlanningMoveContext::CanTransitThrough(int target) {
    if(!ready||!aiControlled)return false;
    if(reader)reader->WatchTransit(target,attacker);
    CArea *area=g_Scene.GetArea(target);
    // Borrow allied land without stopping, merging stacks or changing its owner.
    return area&&area->info.enable&&!area->info.sea&&area->country!=attacker&&
        AreDiplomaticAllies(attacker,area->country)&&
        (area->armyCount==0||AreDiplomaticAllies(attacker,ResolveDiplomaticAreaTarget(area)))&&
        !IsConquestScenarioArmyMovementBlocked(army,target)&&AreaSupportsArmyKind(area,army);
}

bool AIStrategy::PlanningMoveContext::CanStopAt(int target) {
    if(!ready)return false;
    if(reader)reader->WatchTransit(target,source->country);
    CArea *targetArea=g_Scene.GetArea(target);
    if(!targetArea||!targetArea->info.enable)return false;
    if(reader&&attacker!=source->country)reader->WatchTransit(target,attacker);
    CCountry *targetOccupant=ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea) {
        return false;
    }
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
"######],
        after: r######"               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea) {
        return false;
    }
    if(aiTransport&&!targetArea->info.sea&&targetArea->country!=attacker)return false;
    return future?PlanningCanContainArmy(targetArea,army):targetArea->CanContainArmy(army);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost,bool transit) {
    if(reader)reader->WatchTransit(from,attacker);
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"        }
        available=seaBudget;
    }
    if(available<entryCost)return false;
    if(aiTransport&&!targetArea->info.sea&&targetArea->country!=attacker)return false;
    return future?PlanningCanContainArmy(targetArea,army):targetArea->CanContainArmy(army);
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
"######],
        after: r######"        }
        available=seaBudget;
    }
    if(entryCost<=0||available<entryCost)return false;
    return CanStopAt(target)||(transit&&CanTransitThrough(target));
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"                if (pathArea == nullptr || !pathArea->info.enable || pathArea->armyCount > 0 || !pathArea->CanContainArmy(pArmy))
                    continue;
                if (pathArea->country == movingCountry)
                    continue;
                pathCaptureAreas.push_back(pathArea);
            }
"######],
        after: r######"                if (pathArea == nullptr || !pathArea->info.enable || pathArea->armyCount > 0 || !pathArea->CanContainArmy(pArmy))
                    continue;
                if (pathArea->country == movingCountry)
                    continue;
                if (IsDiplomacyAiControlled(movingCountry) && AreDiplomaticAllies(movingCountry, pathArea->country))
                    continue;
                pathCaptureAreas.push_back(pathArea);
            }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r######"    if (currentArea->id != startAreaId && nextArea->info.sea && !army->IsNavy() &&
        !(army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport()))
        return false;
    return movement.CanMoveTo(currentArea->id, nextArea->id);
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

"######],
        after: r######"    if (currentArea->id != startAreaId && nextArea->info.sea && !army->IsNavy() &&
        !(army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport()))
        return false;
    return movement.CanMoveTo(currentArea->id, nextArea->id, true);
}

struct MoveSearchWorkspace {
    std::vector<int> distances, previous, reached;
    std::vector<unsigned int> visited, destinations;
    unsigned int generation = 0;
    int areaCount = 0;

    int Distance(int id) const {
        return id >= 0 && id < areaCount && visited[id] == generation ? distances[id] : -1;
    }
    int DestinationDistance(int id) const {
        return Distance(id)>=0&&destinations[id]==generation?distances[id]:-1;
    }
};

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r######"    search.distances.resize(areaCount);
    search.previous.resize(areaCount);
    search.visited.resize(areaCount, 0);
    if (++search.generation == 0) {
        std::fill(search.visited.begin(), search.visited.end(), 0);
        search.generation = 1;
    }
    typedef std::pair<int, int> CostNode;
"######],
        after: r######"    search.distances.resize(areaCount);
    search.previous.resize(areaCount);
    search.visited.resize(areaCount, 0);
    search.destinations.resize(areaCount, 0);
    if (++search.generation == 0) {
        std::fill(search.visited.begin(), search.visited.end(), 0);
        std::fill(search.destinations.begin(), search.destinations.end(), 0);
        search.generation = 1;
    }
    typedef std::pair<int, int> CostNode;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r######"    search.distances[startAreaId] = 0;
    search.previous[startAreaId] = -1;
    search.visited[startAreaId] = search.generation;
    search.reached.push_back(startAreaId);
    pending.push({0, startAreaId});
    while (!pending.empty()) {
"######],
        after: r######"    search.distances[startAreaId] = 0;
    search.previous[startAreaId] = -1;
    search.visited[startAreaId] = search.generation;
    search.destinations[startAreaId] = search.generation;
    search.reached.push_back(startAreaId);
    pending.push({0, startAreaId});
    while (!pending.empty()) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r######"        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            const int entryCost = GetArmyTransitionMovementCost(army, current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (search.Distance(next) >= 0 && search.Distance(next) <= nextCost) continue;
            CArea *nextArea = scene->GetArea(next);
            if (!CanMoveFromPathNode(startArea, currentArea, nextArea, army, startAreaId, movement)) continue;
            if (search.visited[next] != search.generation) search.reached.push_back(next);
            search.visited[next] = search.generation;
            search.distances[next] = nextCost;
            search.previous[next] = current;
            if (CanContinueMoveThrough(startArea, nextArea, army)) pending.push({nextCost, next});
        }
    }
    return search;
"######],
        after: r######"        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            AIStrategy::WatchPlanningTransit(next,army->country?army->country:startArea->country);
            const int entryCost = GetArmyTransitionMovementCost(army, current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (search.Distance(next) >= 0 && search.Distance(next) <= nextCost) continue;
            CArea *nextArea = scene->GetArea(next);
            if (!CanMoveFromPathNode(startArea, currentArea, nextArea, army, startAreaId, movement)) continue;
            if (movement.CanStopAt(next)&&search.destinations[next]!=search.generation) {
                search.destinations[next]=search.generation;
                search.reached.push_back(next);
            }
            search.visited[next] = search.generation;
            search.distances[next] = nextCost;
            search.previous[next] = current;
            if (CanContinueMoveThrough(startArea, nextArea, army)||movement.CanTransitThrough(next))
                pending.push({nextCost, next});
        }
    }
    return search;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r######"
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
"######],
        after: r######"
int CScene::GetMoveDistance(int startAreaId, int targetAreaId, int armyIndex) {
    if (startAreaId == targetAreaId) return 0;
    return SearchMoveDistances(this, startAreaId, armyIndex).DestinationDistance(targetAreaId);
}

std::vector<int> CScene::GetMovePathAreaIds(int startAreaId, int targetAreaId, int armyIndex) {
    std::vector<int> path;
    const auto &search = SearchMoveDistances(this, startAreaId, armyIndex);
    if (search.DestinationDistance(targetAreaId) < 0) return path;
    for (int id = targetAreaId; id >= 0; id = search.previous[id]) {
        path.push_back(id);
        if (id == startAreaId) {
"######,
    },
];
