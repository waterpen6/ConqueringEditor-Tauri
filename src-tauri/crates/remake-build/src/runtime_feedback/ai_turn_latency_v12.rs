use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"#include "../GameplayRulesInternal.h"
#include "../NativeLog.h"
#include "../NativeAdjacency.h"
#include <algorithm>
#include <climits>
#include <queue>
#include <set>
#include <sstream>
#include <tuple>

namespace AIStrategy {
LongCampaigns longCampaigns;
"############], after: r############"#include "../GameplayRulesInternal.h"
#include "../NativeLog.h"
#include "../NativeAdjacency.h"
#include "../MapPerformance.h"
#include <algorithm>
#include <climits>
#include <queue>
#include <set>
#include <sstream>
#include <tuple>
#include <unordered_map>

namespace AIStrategy {
LongCampaigns longCampaigns;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"    bool active = false;
    std::uint64_t used = 0, mobilizeRevision = 0;
    PlanningDependency dependency;
    std::map<int,RoadNode> nodes,estimates;
};
std::map<CArmy *, Road> roads;
CCountry *owner = nullptr;
"############], after: r############"    bool active = false;
    std::uint64_t used = 0, mobilizeRevision = 0;
    PlanningDependency dependency;
    std::vector<std::pair<int,RoadNode>> nodes;
    std::unordered_map<int,RoadNode> estimates;
};
std::map<CArmy *, Road> roads;
CCountry *owner = nullptr;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"    if (road.source == source && road.budget==budget && road.movement==army->movement &&
        road.active==army->active && road.dependency.Valid()) return road;
    PlanningReadScope read(road.dependency);
    WatchPlanningGoals();WatchPlanningBudget();
    road.source = source; road.budget=budget; road.nodes.clear(); road.estimates.clear();
    road.movement=army->movement;road.active=army->active;
    road.mobilizeRevision=0;
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    PlanningArea(source);
    const auto ability = army->basicAbilities;
    using Node = std::tuple<int,int,int>;
    std::priority_queue<Node,std::vector<Node>,std::greater<Node>> queue;
    road.nodes[source].time = army->active && army->movement > 0 ? 0 : 100;
    road.nodes[source].cost=0;
    queue.emplace(0,road.nodes[source].time,source);
    // A long campaign tracks its objective for many turns, but expands only
    // twice this unit's maximum movement, measured with real directional costs.
    while (!queue.empty()) {
        int spent,time,current;std::tie(spent,time,current)=queue.top();queue.pop();
        if (road.nodes[current].time != time||road.nodes[current].cost!=spent) continue;
        if(spent>=budget)continue;
        CArea *from = PlanningArea(current);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
"############], after: r############"    if (road.source == source && road.budget==budget && road.movement==army->movement &&
        road.active==army->active && road.dependency.Valid()) return road;
    PlanningReadScope read(road.dependency);
    WatchPlanningRules();
    road.source = source; road.budget=budget; road.nodes.clear(); road.estimates.clear();
    road.movement=army->movement;road.active=army->active;
    road.mobilizeRevision=0;
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    PlanningArea(source);
    const auto ability = army->basicAbilities;
    static thread_local std::vector<RoadNode> nodes;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    nodes.resize(g_Scene.GetNumAreas()); visited.resize(nodes.size(),0);
    if (++generation == 0) { std::fill(visited.begin(),visited.end(),0); generation=1; }
    std::vector<int> reached{source};
    visited[source]=generation; nodes[source]=RoadNode{};
    using Node = std::tuple<int,int,int>;
    std::priority_queue<Node,std::vector<Node>,std::greater<Node>> queue;
    nodes[source].time = army->active && army->movement > 0 ? 0 : 100;
    nodes[source].cost=0;
    queue.emplace(0,nodes[source].time,source);
    // A long campaign tracks its objective for many turns, but expands only
    // twice this unit's maximum movement, measured with real directional costs.
    while (!queue.empty()) {
        int spent,time,current;std::tie(spent,time,current)=queue.top();queue.pop();
        if (nodes[current].time != time||nodes[current].cost!=spent) continue;
        if(spent>=budget)continue;
        CArea *from = PlanningArea(current);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = road.nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                if (!CanCountryInitiateAttack(owner,to->country,IsDiplomacyAiControlled(owner))) continue;
                const int fighting = std::max(1,(Strength(to)+ArmyPower(army)-1)/std::max(1,ArmyPower(army)));
                elapsed += fighting*100;
                if (barrier < 0) barrier = next;
            }
            const auto known=road.nodes.find(next);
            if (elapsed > Horizon*100 || (known!=road.nodes.end()&&
                (known->second.cost<spent+cost||(known->second.cost==spent+cost&&known->second.time<=elapsed))))continue;
            road.nodes[next].time=elapsed; road.nodes[next].step=current==source?next:road.nodes[current].step;
            road.nodes[next].cost=spent+cost;road.nodes[next].barrier=barrier;queue.emplace(spent+cost,elapsed,next);
        }
    }
    return road;
}
RoadNode RouteTo(CArmy *army,int target) {
    auto &road=Routes(army);
    auto reached=road.nodes.find(target);
    if(reached!=road.nodes.end())return reached->second;
    auto cached=road.estimates.find(target);
    if(cached!=road.estimates.end())return cached->second;
    RoadNode best;
"############], after: r############"            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                if (!CanCountryInitiateAttack(owner,to->country,IsDiplomacyAiControlled(owner))) continue;
                const int fighting = std::max(1,(Strength(to)+ArmyPower(army)-1)/std::max(1,ArmyPower(army)));
                elapsed += fighting*100;
                if (barrier < 0) barrier = next;
            }
            if (elapsed > Horizon*100 || (visited[next]==generation&&
                (nodes[next].cost<spent+cost||(nodes[next].cost==spent+cost&&nodes[next].time<=elapsed))))continue;
            if (visited[next]!=generation) { visited[next]=generation; reached.push_back(next); }
            nodes[next].time=elapsed; nodes[next].step=current==source?next:nodes[current].step;
            nodes[next].cost=spent+cost;nodes[next].barrier=barrier;queue.emplace(spent+cost,elapsed,next);
        }
    }
    std::sort(reached.begin(),reached.end());
    for (int id : reached) road.nodes.emplace_back(id,nodes[id]);
    return road;
}
RoadNode RouteTo(CArmy *army,int target) {
    auto &road=Routes(army);
    auto reached=std::lower_bound(road.nodes.begin(),road.nodes.end(),target,
        [](const std::pair<int,RoadNode> &node,int id){return node.first<id;});
    if(reached!=road.nodes.end()&&reached->first==target)return reached->second;
    auto cached=road.estimates.find(target);
    if(cached!=road.estimates.end())return cached->second;
    RoadNode best;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"}
void CampaignActionSettled(CCountry *country) { if (country==owner) settled=true; }
void BeginCampaign(CCountry *country) {
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { roads.clear();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
"############], after: r############"}
void CampaignActionSettled(CCountry *country) { if (country==owner) settled=true; }
void BeginCampaign(CCountry *country) {
    MAP_TIMING_SCOPE("ai-campaign");
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { roads.clear();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"#include <set>
#include <tuple>
#include <vector>

namespace AIStrategy {
namespace {
"############], after: r############"#include <set>
#include <tuple>
#include <vector>
#include <unordered_map>

namespace AIStrategy {
namespace {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"std::map<int, CArmy *> firstStrikes;
struct Approaches {
    PlanningDependency dependency;
    std::map<int, Participant> attacks, deployments;
    std::uint64_t used = 0;
};
std::map<CArmy *, Approaches> approachCache;
std::uint64_t approachEpoch = 0, approachClock = 0;

int Strength(CArea *area) {
    int result = 0;
"############], after: r############"std::map<int, CArmy *> firstStrikes;
struct Approaches {
    PlanningDependency dependency;
    PlanningDependency routeDependency;
    struct Position { int phase, id, remaining, step, staging; };
    std::vector<Position> route;
    std::unordered_map<int, Participant> attacks, deployments;
    std::uint64_t used = 0;
};
std::map<CArmy *, Approaches> approachCache;
std::uint64_t approachEpoch = 0, approachClock = 0;
size_t approachRouteCells = 0;

int Strength(CArea *area) {
    int result = 0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) return;
    if (IsConquestScenarioArmyMovementBlocked(army, source->id)) {
        if (RequiredDefense(source->country, source->id)>0) {
            Participant unit; unit.source=source; unit.army=army; unit.index=index;
            unit.position=unit.staging=source->id;
            deployments[source->id].push_back(unit);
        }
        return;
    }
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachEpoch = PlanningEpoch(); }
    if (!approachCache.count(army) && approachCache.size() >= 512) {
        auto oldest = std::min_element(approachCache.begin(), approachCache.end(),
            [](const std::pair<CArmy *const, Approaches> &a, const std::pair<CArmy *const, Approaches> &b) { return a.second.used < b.second.used; });
        approachCache.erase(oldest);
    }
    auto &cached = approachCache[army]; cached.used = ++approachClock;
    if (cached.dependency.Valid()) {
"############], after: r############"    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) return;
    if (IsConquestScenarioArmyMovementBlocked(army, source->id)) {
        if (InitialRequiredDefense(source->country, source->id)>0) {
            Participant unit; unit.source=source; unit.army=army; unit.index=index;
            unit.position=unit.staging=source->id;
            deployments[source->id].push_back(unit);
        }
        return;
    }
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachRouteCells=0; approachEpoch = PlanningEpoch(); }
    if (!approachCache.count(army) && approachCache.size() >= 512) {
        auto oldest = std::min_element(approachCache.begin(), approachCache.end(),
            [](const std::pair<CArmy *const, Approaches> &a, const std::pair<CArmy *const, Approaches> &b) { return a.second.used < b.second.used; });
        approachRouteCells-=oldest->second.route.size();approachCache.erase(oldest);
    }
    auto &cached = approachCache[army]; cached.used = ++approachClock;
    if (cached.dependency.Valid()) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"        return;
    }
    PlanningReadScope scope(cached.dependency);
    PlanningArea(source->id); WatchPlanningGoals(); WatchPlanningBudget();
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, steps, staging;
    static thread_local std::vector<unsigned int> seen;
"############], after: r############"        return;
    }
    PlanningReadScope scope(cached.dependency);
    MAP_TIMING_SCOPE("ai-approaches");
    PlanningArea(source->id); WatchPlanningRules();
    if(!cached.routeDependency.Valid()) {
    PlanningReadScope routeRead(cached.routeDependency);
    PlanningArea(source->id);WatchPlanningRules();
    approachRouteCells-=cached.route.size();cached.route.clear();
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, steps, staging;
    static thread_local std::vector<unsigned int> seen;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"    const int initial = army->active ? std::max(0, army->movement) : 0;
    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    pending.emplace(0, -initial, source->id);
    std::map<int, Participant> best;
    std::map<int, Participant> bestDeployment;
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
"############], after: r############"    const int initial = army->active ? std::max(0, army->movement) : 0;
    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    pending.emplace(0, -initial, source->id);
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"        const int round=std::min(phase,1);
        const int key = phase * count + id, left = -negative;
        if (left != remaining[key]) continue;
        CArea *position = PlanningArea(id);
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
            if (found != best.end() && (found->second.round < round ||
                (found->second.round == round && found->second.remaining * 80 -
                 ExpectedEnemyPower(source->country, found->second.position) >= left * 80 - safety))) continue;
            Participant unit;
            unit.source = source; unit.army = army; unit.index = index; unit.position = id;
            unit.staging = round == 0 ? id : staging[key];
            unit.step = steps[key]; unit.round = round; unit.remaining = left;
            best[target] = unit;
        }
        if (round == 0) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
"############], after: r############"        const int round=std::min(phase,1);
        const int key = phase * count + id, left = -negative;
        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);WatchPlanningMovement(id);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        cached.route.push_back({phase,id,left,steps[key],staging[key]});
        if (round == 0) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"            offer(phase, next, budget - GetArmyTransitionMovementCost(army, id, next),
                  round==0&&steps[key]<0?next:steps[key], staging[key]);
        }
    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
    for (const auto &entry : bestDeployment) deployments[entry.first].push_back(entry.second);
"############], after: r############"            offer(phase, next, budget - GetArmyTransitionMovementCost(army, id, next),
                  round==0&&steps[key]<0?next:steps[key], staging[key]);
        }
    }
    approachRouteCells+=cached.route.size();
    }
    // Threats and defensive assignments can change without changing movement.
    // Replay every reachable state in the original queue order before scoring.
    std::unordered_map<int, Participant> best, bestDeployment;
    for(const auto &node:cached.route) {
        const int id=node.id,left=node.remaining,round=std::min(node.phase,1);
        CArea *position=PlanningArea(id);
        const bool defensive = position->country == source->country && InitialRequiredDefense(source->country, id) > 0;
        const bool expansion = position->armyCount == 0 && position->country != source->country &&
            !IsFriendly(source->country, position) && army->basicAbilities->canOccupy &&
            CanCountryOccupyTerritory(source->country, position->country, IsDiplomacyAiControlled(source->country));
        if ((defensive && round < DefenseDeadline(source->country, id)) || expansion) {
            const auto found = bestDeployment.find(id);
            if (found == bestDeployment.end() || found->second.round > round ||
                (found->second.round == round && found->second.remaining < left)) {
                Participant unit; unit.source = source; unit.army = army; unit.index = index;
                unit.position = id; unit.staging = round ? node.staging : id; unit.step = node.step;
                unit.round = round; unit.remaining = left; bestDeployment[id] = unit;
            }
        }
        if (left > 0) for (int target : PlanningAttackTargets(source->country, army, position)) {
            auto found = best.find(target);
            const int safety = ExpectedEnemyPower(source->country, id);
            if (found != best.end() && (found->second.round < round ||
                (found->second.round == round && found->second.remaining * 80 -
                 ExpectedEnemyPower(source->country, found->second.position) >= left * 80 - safety))) continue;
            Participant unit;
            unit.source = source; unit.army = army; unit.index = index; unit.position = id;
            unit.staging = round == 0 ? id : node.staging;
            unit.step = node.step; unit.round = round; unit.remaining = left;
            best[target] = unit;
        }
    }
    if(approachRouteCells>262144) {
        approachRouteCells-=cached.route.size();cached.route.clear();cached.routeDependency.Clear();
    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
    for (const auto &entry : bestDeployment) deployments[entry.first].push_back(entry.second);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
    Operation result; result.target = target->id;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        const auto guard=garrisons.find(unit.army);
"############], after: r############"}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
    MAP_TIMING_SCOPE("ai-coalition");
    Operation result; result.target = target->id;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        const auto guard=garrisons.find(unit.army);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"                while (movement > 0 && defended[j] > 0) {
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
"############], after: r############"                while (movement > 0 && defended[j] > 0) {
                    int chosen = -1, danger = 0;
                    CombatForecast response;
                    std::set<int> screenedStages;
                    for (size_t i = 0; i < candidates.size(); ++i) {
                        const auto &unit = candidates[i];
                        if (hp[i] <= 0 || withdrawn[i]) continue;
                        if (!screenedStages.insert(unit.staging).second) continue;
                        CArea *stage = g_Scene.GetArea(unit.staging);
                        if (!PlanningAttackReach(target->country, defender, target, stage)) continue;
                        const auto hit = ForecastCombat(target, target, defender, stage, unit.army, defended[j], hp[i]);
                        const int value = LossValue(unit.army, std::min(hp[i], hit.damage)) - LossValue(defender, hit.counter);
                        if (value > danger) { chosen = static_cast<int>(i); danger = value; response = hit; }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"}

void AddFrontlineRecruitment(CCountry *country) {
    int budgets[2]{};
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
"############], after: r############"}

void AddFrontlineRecruitment(CCountry *country) {
    MAP_TIMING_SCOPE("ai-front-recruitment");
    int budgets[2]{};
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"        for (int i = 0; i < source->armyCount; ++i) FindApproaches(source, i, targets, deployments);
    }
    std::vector<Operation> ranked;
    std::set<CArmy *> allocated;
    // Price the attacks before reserving guards, so a useful assault unit is not
    // treated as free merely because defense happens to run first.
    for(const auto &entry:targets) {
        const auto operation=Evaluate(g_Scene.GetArea(entry.first),entry.second,allocated);
        for(const auto &unit:operation.units)opportunities[unit.army]=std::max(opportunities[unit.army],operation.value);
    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0;
"############], after: r############"        for (int i = 0; i < source->armyCount; ++i) FindApproaches(source, i, targets, deployments);
    }
    std::vector<Operation> ranked;
    std::map<int,Operation> initialAttacks;
    std::set<CArmy *> allocated;
    // Price the attacks before reserving guards, so a useful assault unit is not
    // treated as free merely because defense happens to run first.
    for(const auto &entry:targets) {
        auto operation=Evaluate(g_Scene.GetArea(entry.first),entry.second,allocated);
        for(const auto &unit:operation.units)opportunities[unit.army]=std::max(opportunities[unit.army],operation.value);
        initialAttacks.emplace(entry.first,std::move(operation));
    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"    }
    for (const auto &entry : targets) {
        CArea *target = g_Scene.GetArea(entry.first);
        auto operation = Evaluate(target, entry.second, allocated);
        if (operation.value > 0) ranked.push_back(std::move(operation));
        else {
            int force = 0; for (const auto &unit : entry.second) force += ArmyPower(unit.army);
"############], after: r############"    }
    for (const auto &entry : targets) {
        CArea *target = g_Scene.GetArea(entry.first);
        auto operation = sites.empty() ? std::move(initialAttacks.at(entry.first)) : Evaluate(target, entry.second, allocated);
        if (operation.value > 0) ranked.push_back(std::move(operation));
        else {
            int force = 0; for (const auto &unit : entry.second) force += ArmyPower(unit.army);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"    for (const auto &rank : ranked) {
        for (const auto &unit : rank.units)
            opportunities[unit.army] = std::max(opportunities[unit.army], rank.value);
        const auto operation = rank.deployment
            ? EvaluateDeployment(g_Scene.GetArea(rank.target), deployments[rank.target], allocated)
            : Evaluate(g_Scene.GetArea(rank.target), targets[rank.target], allocated);
        if (operation.value <= 0) continue;
        for (const auto &unit : operation.units) {
            Order order; order.target = operation.target; order.step = unit.step;
"############], after: r############"    for (const auto &rank : ranked) {
        for (const auto &unit : rank.units)
            opportunities[unit.army] = std::max(opportunities[unit.army], rank.value);
        const auto &candidates = rank.deployment ? deployments[rank.target] : targets[rank.target];
        const bool changed = std::any_of(candidates.begin(),candidates.end(),[&](const Participant &unit){return allocated.count(unit.army)!=0;});
        const auto operation = !changed ? rank : rank.deployment
            ? EvaluateDeployment(g_Scene.GetArea(rank.target), candidates, allocated)
            : Evaluate(g_Scene.GetArea(rank.target), candidates, allocated);
        if (operation.value <= 0) continue;
        for (const auto &unit : operation.units) {
            Order order; order.target = operation.target; order.step = unit.step;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"#include "../MapPerformance.h"
#include "../MapAreaSpatialIndex.h"
#include <algorithm>
#include <limits>
#include <tuple>
#include <list>
#include <queue>
#include <functional>

namespace AIStrategy {
namespace {
"############], after: r############"#include "../MapPerformance.h"
#include "../MapAreaSpatialIndex.h"
#include <algorithm>
#include <array>
#include <limits>
#include <tuple>
#include <list>
#include <queue>
#include <functional>
#include <unordered_map>

namespace AIStrategy {
namespace {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    int count = -1, round = -1, diplomacy = -1;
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
"############], after: r############"    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    CCountry *country = nullptr;
    std::vector<std::vector<std::pair<PlanningDependency *,std::size_t>>> observers;
    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
    std::vector<std::pair<CCountry *,std::array<int,9>>> countryRules;
    std::set<int> pending;
    std::vector<int> changed;
    std::map<CArmy *, int> armies;
    std::vector<std::vector<CArmy *>> stationed;
    MapAreaSpatialIndex spatial;
    bool spatialReady = false;
    std::map<std::pair<int,float>,std::vector<int>> radiusAreas;
    std::map<std::tuple<int,int,int>,std::vector<int>> graphRanges;
    size_t radiusCells = 0, rangeCells = 0;
};
State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"}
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

"############], after: r############"}
}

size_t PlanningKeySlot(int key) {
    return key >= 0 ? static_cast<size_t>(key)*2 : static_cast<size_t>(-static_cast<std::int64_t>(key))*2-1;
}
void WatchPlanningKey(int key) {
    if (!reading) return;
    auto &state = Cache();
    const size_t slot = PlanningKeySlot(key);
    if (state.lastRead.size() <= slot) state.lastRead.resize(slot+1,0);
    if (state.lastRead[slot] == reading->readId) return;
    state.lastRead[slot] = reading->readId;
    if (state.observers.size() <= slot) state.observers.resize(slot+1);
    auto &observers=state.observers[slot];
    auto &dependency=reading->dependency;
    // A nested reader can overwrite lastRead. Keep just one reverse link in
    // that case; ordinary repeated reads stop at the stamp check above.
    for(const auto &observer:observers)if(observer.first==&dependency)return;
    observers.emplace_back(&dependency,dependency.keys.size());
    dependency.keys.emplace_back(key,observers.size()-1);
}
void PlanningDependency::Invalidate() {
    if (!valid) return;
    valid = false;
    for (auto parent : parents) parent->Invalidate();
}
void PlanningDependency::AttachToReader() const {
    if (!reading || &reading->dependency == this) return;
    auto child = const_cast<PlanningDependency *>(this);
    auto parent = &reading->dependency;
    // Keep one edge per cached result instead of copying its entire read set
    // into every caller. A changed leaf still invalidates all transitive callers.
    if (parent->children.insert(child).second) child->parents.insert(parent);
    if (!valid || epoch != Cache().epoch) parent->Invalidate();
}
void InvalidatePlanningKey(int key) {
    auto &observers = Cache().observers;
    const size_t slot = PlanningKeySlot(key);
    if (slot < observers.size()) for (const auto &observer : observers[slot]) observer.first->Invalidate();
}
PlanningDependency::~PlanningDependency() { Clear(); }
void PlanningDependency::Clear() {
    Invalidate();
    for (auto parent : parents) parent->children.erase(this);
    for (auto child : children) child->parents.erase(this);
    parents.clear(); children.clear();
    auto &observers = Cache().observers;
    for (const auto &key : keys) {
        const size_t slot = PlanningKeySlot(key.first);
        if (slot >= observers.size()) continue;
        auto &row=observers[slot];
        // A full epoch reset may have discarded and repopulated this row.
        if(key.second>=row.size()||row[key.second].first!=this)continue;
        const auto moved=row.back();
        row[key.second]=moved;
        moved.first->keys[moved.second].second=key.second;
        row.pop_back();
    }
    keys.clear(); valid = false;
}
bool PlanningDependency::Valid() const {
    if (!valid || epoch != Cache().epoch) return false;
    AttachToReader();
    return true;
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value) : dependency(value), previous(reading) {
    auto &state = Cache();
    readId = ++state.readClock;
    if (!readId) { std::fill(state.lastRead.begin(),state.lastRead.end(),0); readId=++state.readClock; }
    dependency.Clear(); dependency.epoch = Cache().epoch; dependency.valid = true;
    dependency.AttachToReader(); reading = this;
}
PlanningReadScope::~PlanningReadScope() { reading = previous; }

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningGoalsChanged() { InvalidatePlanningKey(-1); }
int PlanningArmyArea(CArmy *army) {
    auto found = Cache().armies.find(army);
    return found == Cache().armies.end() ? -1 : found->second;
"############], after: r############"    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningRulesChanged() { InvalidatePlanningKey(-3); }
void WatchPlanningRules() { WatchPlanningKey(-3); }
void WatchPlanningObjective(int area) { if (area >= 0) WatchPlanningKey(-4 - area * 3); }
void PlanningObjectiveChanged(int area) { if (area >= 0) InvalidatePlanningKey(-4 - area * 3); }
void WatchPlanningDefense(int area) { if (area >= 0) WatchPlanningKey(-5 - area * 3); }
void PlanningDefenseChanged(int area) { if (area >= 0) InvalidatePlanningKey(-5 - area * 3); }
void WatchPlanningInitialDefense(int area) { if (area >= 0) WatchPlanningKey(-6 - area * 3); }
void PlanningInitialDefenseChanged(int area) { if (area >= 0) InvalidatePlanningKey(-6 - area * 3); }
void PlanningTerritoryChanged() { InvalidatePlanningKey(-1); }
void PlanningGoalsChanged() { PlanningTerritoryChanged(); PlanningRulesChanged(); }
int PlanningArmyArea(CArmy *army) {
    auto found = Cache().armies.find(army);
    return found == Cache().armies.end() ? -1 : found->second;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningGoalsChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) state.armies[army] = area;
    PlanningAreaChanged(area);
"############], after: r############"    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningTerritoryChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) state.armies[army] = area;
    PlanningAreaChanged(area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    if (route != routes.end()) {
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
"############], after: r############"    if (route != routes.end()) {
        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
    }
    PlanningTerritoryChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; state.reindex = true; state.spatialReady = false;
    state.radiusAreas.clear(); state.graphRanges.clear(); state.radiusCells=state.rangeCells=0;
    state.observers.clear(); state.pending.clear(); state.changed.clear();
    reachCache.clear(); reachCells = 0;
    ClearRoutes();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
    if (state.country != country || state.round != round) {
        ++state.epoch;
        reachCache.clear(); reachCells = 0;
"############], after: r############"    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
    // National abilities can change after combat or cards. Compare the actual
    // inputs instead of discarding every unit's routes after every such action.
    std::vector<std::pair<CCountry *,std::array<int,9>>> rules;
    rules.reserve(g_GameManager.allCountry.size());
    for (CCountry *owner : g_GameManager.allCountry) {
        std::array<int,9> values{{owner->GetCommanderLevel(),owner->tech,owner->commanderAlive}};
        for (int medal=0;medal<6;++medal) values[medal+3]=owner->GetWarMedalLevel(static_cast<WARMEDAL_ID>(medal));
        rules.emplace_back(owner,values);
    }
    if (rules != state.countryRules) { InvalidatePlanningState(); state.countryRules=std::move(rules); }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        reachCache.clear(); reachCells = 0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    auto &state = Cache();
    CArea *source = g_Scene.GetArea(position);
    if (!source || radius <= 0) return {};
    const float width = g_Scene.camera.mapSize[0];
    if (!state.spatialReady) {
        std::vector<MapAreaSpatialIndex::Entry> points;
"############], after: r############"    auto &state = Cache();
    CArea *source = g_Scene.GetArea(position);
    if (!source || radius <= 0) return {};
    const auto key=std::make_pair(position,radius);
    const auto cached=state.radiusAreas.find(key);
    if(cached!=state.radiusAreas.end())return cached->second;
    const float width = g_Scene.camera.mapSize[0];
    if (!state.spatialReady) {
        std::vector<MapAreaSpatialIndex::Entry> points;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"        const float distance = g_Scene.GetTwoAreasDistance(position, id);
        return distance <= 0 || distance >= radius;
    }), result.end());
    return result;
}

"############], after: r############"        const float distance = g_Scene.GetTwoAreasDistance(position, id);
        return distance <= 0 || distance >= radius;
    }), result.end());
    if(result.size()<=262144) {
        while(!state.radiusAreas.empty()&&(state.radiusAreas.size()>=4096||state.radiusCells+result.size()>262144)) {
            state.radiusCells-=state.radiusAreas.begin()->second.size();state.radiusAreas.erase(state.radiusAreas.begin());
        }
        state.radiusCells+=result.size();state.radiusAreas.emplace(key,result);
    }
    return result;
}

std::vector<int> PlanningGraphRange(int position,int lowest,int highest) {
    auto &state=Cache();
    const auto key=std::make_tuple(position,lowest,highest);
    const auto cached=state.graphRanges.find(key);
    if(cached!=state.graphRanges.end())return cached->second;
    auto result=CActionAssist::Instance()->getSpecialRangeNeighbourIds(position,lowest,highest);
    if(result.size()<=262144) {
        while(!state.graphRanges.empty()&&(state.graphRanges.size()>=4096||state.rangeCells+result.size()>262144)) {
            state.rangeCells-=state.graphRanges.begin()->second.size();state.graphRanges.erase(state.graphRanges.begin());
        }
        state.rangeCells+=result.size();state.graphRanges.emplace(key,result);
    }
    return result;
}

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"#include <cstdint>
#include <map>
#include <set>
#include <utility>
#include <vector>

"############], after: r############"#include <cstdint>
#include <map>
#include <set>
#include <unordered_set>
#include <utility>
#include <vector>

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::set<int> keys;
    std::uint64_t epoch = 0;
    bool valid = false;
};
"############], after: r############"    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::vector<std::pair<int,std::size_t>> keys;
    std::unordered_set<PlanningDependency *> parents, children;
    void Invalidate();
    void AttachToReader() const;
    std::uint64_t epoch = 0;
    bool valid = false;
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
private:
    friend void WatchPlanningKey(int);
    PlanningDependency &dependency;
    PlanningReadScope *previous;
};

void BeginPlanningState(CCountry *country);
"############], after: r############"    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
private:
    friend void WatchPlanningKey(int);
    friend class PlanningDependency;
    PlanningDependency &dependency;
    PlanningReadScope *previous;
    std::uint64_t readId;
};

void BeginPlanningState(CCountry *country);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"void PlanningArmyPlaced(CArmy *army, int area);
void PlanningArmyRemoved(CArmy *army);
void PlanningGoalsChanged();
void WatchPlanningMovement(int area);
void WatchPlanningThreat(int area);
void PlanningThreatChanged(int area);
"############], after: r############"void PlanningArmyPlaced(CArmy *army, int area);
void PlanningArmyRemoved(CArmy *army);
void PlanningGoalsChanged();
void PlanningTerritoryChanged();
void PlanningRulesChanged();
void WatchPlanningRules();
void WatchPlanningObjective(int area);
void PlanningObjectiveChanged(int area);
void WatchPlanningDefense(int area);
void PlanningDefenseChanged(int area);
void WatchPlanningInitialDefense(int area);
void PlanningInitialDefenseChanged(int area);
void WatchPlanningMovement(int area);
void WatchPlanningThreat(int area);
void PlanningThreatChanged(int area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"const std::vector<int> &PlanningChangedAreas();
const std::map<CArmy *, int> &PlanningArmies();
std::vector<int> PlanningRadiusAreas(int position, float radius);
const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex);
struct RouteNode { int area, cost, first; };
const std::vector<RouteNode> &PlanningRoutes(int area, int armyIndex);
"############], after: r############"const std::vector<int> &PlanningChangedAreas();
const std::map<CArmy *, int> &PlanningArmies();
std::vector<int> PlanningRadiusAreas(int position, float radius);
std::vector<int> PlanningGraphRange(int position, int lowest, int highest);
const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex);
struct RouteNode { int area, cost, first; };
const std::vector<RouteNode> &PlanningRoutes(int area, int armyIndex);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"#include <queue>
#include <set>
#include <tuple>

namespace AIStrategy {
CampaignPlans campaignPlans;
"############], after: r############"#include <queue>
#include <set>
#include <tuple>
#include <unordered_map>

namespace AIStrategy {
CampaignPlans campaignPlans;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"};
CCountry *planningCountry = nullptr;
std::vector<Threat> threats;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, defenseDeadlines, objectiveValues;
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::map<std::string, CArmy *> liveArmies;
std::map<CArmy *, int> armyAreas;
"############], after: r############"};
CCountry *planningCountry = nullptr;
std::vector<Threat> threats;
using ContactState = std::tuple<CArmy *,int,int,int,int,bool,bool>;
std::vector<std::vector<ContactState>> threatContacts;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, defenseDeadlines, objectiveValues;
std::vector<int> initialDefenseRequirements, initialDefenseDeadlines;
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::map<std::string, CArmy *> liveArmies;
std::map<CArmy *, int> armyAreas;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"unsigned int nextIdentity = 0;
struct ReachForecast {
    PlanningDependency dependency;
    std::map<int, bool> targets;
    struct Contact { int position, movement, hp; bool occupy, moveOnly; };
    std::map<int, Contact> contacts;
    int source = -1, budget = -1;
};
struct Contribution { int key, power, likely; bool capture; };
"############], after: r############"unsigned int nextIdentity = 0;
struct ReachForecast {
    PlanningDependency dependency;
    std::vector<ContactState> seeds;
    std::vector<std::pair<int, bool>> targets;
    struct Contact { int position, movement, hp; bool occupy, moveOnly; };
    std::vector<std::pair<int, Contact>> contacts;
    const Contact *FindContact(int key) const {
        const auto found=std::lower_bound(contacts.begin(),contacts.end(),key,
            [](const std::pair<int,Contact> &entry,int id){return entry.first<id;});
        return found!=contacts.end()&&found->first==key?&found->second:nullptr;
    }
    void SetContact(int key,Contact contact) {
        const auto found=std::lower_bound(contacts.begin(),contacts.end(),key,
            [](const std::pair<int,Contact> &entry,int id){return entry.first<id;});
        if(found!=contacts.end()&&found->first==key)found->second=contact;
        else contacts.insert(found,{key,contact});
    }
    int source = -1, budget = -1;
};
struct Contribution { int key, power, likely; bool capture; };
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    std::vector<Contribution> contributions;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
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
"############], after: r############"    std::vector<Contribution> contributions;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *, ReachForecast *> activeReaches;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::vector<std::vector<CArmy *>> forecastOwners;
std::set<int> changedThreats;
std::uint64_t forecastEpoch = 0;
unsigned int victoryRevision = 0;

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

void RemoveForecast(CArmy *army, ArmyForecast &forecast) {
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,std::less<CArmy *>());
        if(owner!=owners.end()&&*owner==army)owners.erase(owner);
        changedThreats.insert(part.key % g_Scene.GetNumAreas());
    }
    forecast.contributions.clear();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"        !IsFriendly(country, area) && CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
}
int Importance(CCountry *country, CArea *area) {
    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
"############], after: r############"        !IsFriendly(country, area) && CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
}
int Importance(CCountry *country, CArea *area) {
    WatchPlanningObjective(area->id);
    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    const int count = g_Scene.GetNumAreas();
    auto &projection = armyForecasts[army];
    if (projection.dependency.Valid()) return;
    RemoveForecast(army, projection);
    PlanningReadScope projectRead(projection.dependency);
    PlanningArea(source->id);
    WatchPlanningGoals(); WatchPlanningBudget();
    auto &reach = reachForecasts[army];
    if (reach.source != source->id || reach.budget != budget || !reach.dependency.Valid()) {
    PlanningReadScope reachRead(reach.dependency);
    PlanningArea(source->id);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    static thread_local std::vector<int> remaining, health, attackDistance;
    static thread_local std::vector<unsigned int> visited, affected, ranged;
    static thread_local unsigned int generation = 0, rangeGeneration = 0;
    remaining.resize(count * 4); health.resize(count * 4); attackDistance.resize(count);
    visited.resize(count * 4, 0); affected.resize(count * 2, 0); ranged.resize(count, 0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0); generation = 1;
"############], after: r############"    const int count = g_Scene.GetNumAreas();
    auto &projection = armyForecasts[army];
    if (projection.dependency.Valid()) return;
    MAP_TIMING_SCOPE("ai-enemy-projection");
    RemoveForecast(army, projection);
    PlanningReadScope projectRead(projection.dependency);
    PlanningArea(source->id);
    WatchPlanningRules();
    auto &reach = ReachFor(army);
    activeReaches[army]=&reach;
    std::vector<ContactState> seedsState;
    const auto seeds=breachSeeds.find(army);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second)
        seedsState.emplace_back(seed.army,seed.source->id,seed.position->id,seed.movement,seed.hp,seed.occupy,seed.moveOnly);
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    PlanningReadScope reachRead(reach.dependency);
    PlanningArea(source->id);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    static thread_local std::vector<int> remaining, health, targetIndex;
    static thread_local std::vector<unsigned int> visited, affected;
    static thread_local unsigned int generation = 0;
    remaining.resize(count * 4); health.resize(count * 4);
    visited.resize(count * 4, 0); affected.resize(count * 2, 0);
    targetIndex.resize(count*2);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0); generation = 1;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
        }
        reach.targets[key] = reach.targets[key] || capture;
    };
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    const auto seeds=breachSeeds.find(army);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
"############], after: r############"        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
            targetIndex[key]=static_cast<int>(reach.targets.size());
            reach.targets.emplace_back(key,capture);
        } else {
            reach.targets[targetIndex[key]].second |= capture;
        }
    };
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyTerritory(owner,target->country,IsDiplomacyAiControlled(owner));
        };
        if(!army->IsTransport())for(int targetId:PlanningAttackRange(owner,army,position)) {
            CArea *target=PlanningArea(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=reach.contacts.find(key);
            if(old==reach.contacts.end()||old->second.moveOnly||old->second.movement<left||
                (old->second.movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->second.position))))
                reach.contacts[key]={current,left,projectedHp,occupy,false};
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && canOccupyVacated(target) && position->info.sea==target->info.sea &&
"############], after: r############"                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyTerritory(owner,target->country,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()?std::vector<int>{}:PlanningAttackRange(owner,army,position);
        for(int targetId:attackRange) {
            CArea *target=PlanningArea(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=reach.FindContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                reach.SetContact(key,{current,left,projectedHp,occupy,false});
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && canOccupyVacated(target) && position->info.sea==target->info.sea &&
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(owner)))
                mark(targetId,true);
        }
        if (ability->UsesCombatRadius() || army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (!army->IsTransport() || (current == source->id && army->hp > army->GetMaxStrength() / 2)) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    WatchPlanningMovement(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    if (army->IsTransport()) {
                        // Reserve against landing after the last defender leaves, not only after it has left.
                        if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                            GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                            { mark(id, true); reach.contacts[horizon*count+id]={current,left,projectedHp,true,true}; }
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
            for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
                const int next = g_Scene.GetAdjacentAreaID(current, i);
                mark(next, false);
            }
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
"############], after: r############"                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(owner)))
                mark(targetId,true);
        }
        if (army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (current == source->id && army->hp > army->GetMaxStrength() / 2) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    WatchPlanningMovement(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    // Reserve against landing after the last defender leaves, not only after it has left.
                    if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                        GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                        { mark(id, true); reach.SetContact(horizon*count+id,{current,left,projectedHp,true,true}); }
                }
            }
        } else {
            for(int target:attackRange)mark(target,false);
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                if(!reach.contacts.count(key))reach.contacts[key]={current,entryBudget,projectedHp,true,true};
            }
            if (!CanPlanMoveTo(current, next, index, source->id)) continue;
            int available = left;
"############], after: r############"                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                if(!reach.FindContact(key))reach.SetContact(key,{current,entryBudget,projectedHp,true,true});
            }
            if (!CanPlanMoveTo(current, next, index, source->id)) continue;
            int available = left;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    }
    }
    long long totalWeight[2]{};
    std::map<int, int> targetWeights;
    for (const auto &entry : reach.targets) {
        const int key = entry.first;
        const int id = key % count;
"############], after: r############"    }
    }
    long long totalWeight[2]{};
    std::unordered_map<int, int> targetWeights;
    for (const auto &entry : reach.targets) {
        const int key = entry.first;
        const int id = key % count;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"            int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            if (area->armyCount > 0) {
                CArmy *defender = area->GetArmy(0);
                const auto contact = reach.contacts.find(key);
                CArea *position = contact == reach.contacts.end() ? source : g_Scene.GetArea(contact->second.position);
                const auto battle = ForecastCombat(source, position, army, area, defender, army->hp, defender->hp);
                const long long gain = UnitStrategicValue(defender) * static_cast<long long>(std::min(defender->hp, battle.damage)) / std::max(1, defender->GetMaxStrength());
                const long long loss = UnitStrategicValue(army) * static_cast<long long>(std::min(army->hp, battle.counter)) / std::max(1, army->GetMaxStrength());
"############], after: r############"            int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            if (area->armyCount > 0) {
                CArmy *defender = area->GetArmy(0);
                const auto contact = reach.FindContact(key);
                CArea *position = !contact ? source : g_Scene.GetArea(contact->position);
                const auto battle = ForecastCombat(source, position, army, area, defender, army->hp, defender->hp);
                const long long gain = UnitStrategicValue(defender) * static_cast<long long>(std::min(defender->hp, battle.damage)) / std::max(1, defender->GetMaxStrength());
                const long long loss = UnitStrategicValue(army) * static_cast<long long>(std::min(army->hp, battle.counter)) / std::max(1, army->GetMaxStrength());
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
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
"############], after: r############"            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
        }
        projection.contributions.push_back({key, power, likely, entry.second});
        auto &owners=forecastOwners[key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,std::less<CArmy *>());
        if(owner==owners.end()||*owner!=army)owners.insert(owner,army);
        changedThreats.insert(id);
        if (round == 0) enemyReach[army].push_back(id);
    }
    std::sort(projection.contributions.begin(),projection.contributions.end(),
        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
    const auto reached=enemyReach.find(army);
    if(reached!=enemyReach.end())std::sort(reached->second.begin(),reached->second.end());
}

void UpdateThreats(int count) {
    for (int id : changedThreats) {
        const Threat previous = threats[id];
        bool contactsChanged = false;
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            std::vector<ContactState> contacts;
            for (CArmy *army : forecastOwners[key]) {
                const auto &reach = *activeReaches.at(army);
                {
                    const auto entry = reach.FindContact(key);
                    if (entry) {
                        const auto &c = *entry;
                        contacts.emplace_back(army,reach.source,c.position,c.movement,c.hp,c.occupy,c.moveOnly);
                    } else contacts.emplace_back(army,reach.source,-1,0,0,false,false);
                }
                const auto &parts = armyForecasts.find(army)->second.contributions;
                const auto part = std::lower_bound(parts.begin(), parts.end(), key,
                    [](const Contribution &item, int value) { return item.key < value; });
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"                likely = AddPower(likely, part->likely); capture |= part->capture;
                if (round == 0) areaThreatArmies[id].push_back(army);
            }
        }
    }
    changedThreats.clear();
}
"############], after: r############"                likely = AddPower(likely, part->likely); capture |= part->capture;
                if (round == 0) areaThreatArmies[id].push_back(army);
            }
            contactsChanged |= threatContacts[key] != contacts;
            threatContacts[key] = std::move(contacts);
        }
        const auto &next = threats[id];
        // Rebuilt contributions can describe exactly the same threat. Keep all
        // movement, health, occupation and ordering inputs in this comparison.
        if (contactsChanged ||
            std::tie(previous.possible,previous.likely,previous.strongest,previous.nextPossible,previous.nextLikely,previous.nextStrongest,previous.capture,previous.nextCapture) !=
            std::tie(next.possible,next.likely,next.strongest,next.nextPossible,next.nextLikely,next.nextStrongest,next.capture,next.nextCapture))
            PlanningThreatChanged(id);
    }
    changedThreats.clear();
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"
namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
std::map<DefenseKey,DefenseForecast> defenseForecastCache;

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
"############], after: r############"
namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"
DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
                               int removedSource, std::vector<ThreatContact> *breakthrough=nullptr) {
    // Move-in inserts at the front. Later arrivals precede survivors from the
    // earlier wave, while stationary units retain their actual stack order.
    std::reverse(guards.begin(),guards.end());
"############], after: r############"
DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
                               int removedSource, std::vector<ThreatContact> *breakthrough=nullptr) {
    MAP_TIMING_SCOPE("ai-defense-assault");
    PlanningArea(area->id);
    for (const auto &guard : guards) PlanningArea(PlanningArmyArea(guard.army));
    // Move-in inserts at the front. Later arrivals precede survivors from the
    // earlier wave, while stationary units retain their actual stack order.
    std::reverse(guards.begin(),guards.end());
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"        std::vector<CArmy *> order;
        for(const auto &contact:contacts) {
            if(contact.source->id==removedSource)continue;
            auto found=attackers.find(contact.army);
            if(found==attackers.end()) {
                Attacker state(contact);
"############], after: r############"        std::vector<CArmy *> order;
        for(const auto &contact:contacts) {
            if(contact.source->id==removedSource)continue;
            PlanningArea(contact.source->id);
            PlanningArea(contact.position->id);
            auto found=attackers.find(contact.army);
            if(found==attackers.end()) {
                Attacker state(contact);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    std::vector<std::tuple<CArmy *,int,int>> roster;
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,roster};
    const auto found=defenseForecastCache.find(key);
    if(found!=defenseForecastCache.end())return found->second;
    const auto forecast=ForecastAssault(area,guards,turns,removedSource);
    if(defenseForecastCache.size()<4096)defenseForecastCache.emplace(std::move(key),forecast);
    return forecast;
}

bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
"############], after: r############"    std::vector<std::tuple<CArmy *,int,int>> roster;
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,roster};
    auto found=defenseForecastCache.find(key);
    if(found==defenseForecastCache.end()) {
        if(defenseForecastCache.size()>=4096)defenseForecastCache.erase(defenseForecastCache.begin());
        found=defenseForecastCache.emplace(std::piecewise_construct,std::forward_as_tuple(std::move(key)),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();
    cached.value=ForecastAssault(area,guards,turns,removedSource);
    return cached.value;
}

bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    int power=0;for(const auto &guard:guards)power=AddPower(power,ArmyPower(guard.army));
    const auto remaining=AssessDefense(area,guards,DefenseDeadline(area->country,area->id));
    if(remaining.danger>0) {
"############], after: r############"}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    const auto before = std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]);
    int power=0;for(const auto &guard:guards)power=AddPower(power,ArmyPower(guard.army));
    const auto remaining=AssessDefense(area,guards,DefenseDeadline(area->country,area->id));
    if(remaining.danger>0) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
}

void ResetCampaignPlans() {
"############], after: r############"        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); defenseForecastCache.clear();
    areaThreatArmies.clear();
    enemyReach.clear(); captureRelief.clear();
    reachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    ResetVictoryPriorities();
}

"############], after: r############"    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); defenseForecastCache.clear();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    activeReaches.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    ResetVictoryPriorities();
}

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; routeCandidates.clear();
    defenseForecastCache.clear();
    for(const auto &entry:breachSeeds) {
        reachForecasts[entry.first].dependency.Clear();armyForecasts[entry.first].dependency.Clear();
    }
    breachSeeds.clear();
    liveArmies.clear(); armyAreas.clear();
"############], after: r############"    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; routeCandidates.clear();
    for(const auto &entry:breachSeeds) {
        armyForecasts[entry.first].dependency.Clear();
    }
    breachSeeds.clear();
    liveArmies.clear(); armyAreas.clear();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        reachForecasts.clear(); armyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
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
"############], after: r############"    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        activeReaches.clear(); reachForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
    }
    captureRelief.clear();
    if (fresh || victoryRevision != VictoryPriorityRevision()) {
        victoryRevision = VictoryPriorityRevision();
        for (int id = 0; id < count; ++id) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
        }
    } else {
        std::set<int> values;
        for (int id : PlanningChangedAreas()) {
            values.insert(id);
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) values.insert(incoming);
        }
        for (int id : values) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
        }
    }
    for (auto it = armyForecasts.begin(); it != armyForecasts.end();) {
        const auto live = PlanningArmies().find(it->first);
        if (live == PlanningArmies().end() || !IsIncomingEnemy(country, g_Scene.GetArea(live->second))) {
            RemoveForecast(it->first, it->second); activeReaches.erase(it->first); reachForecasts.erase(it->first); breachReachForecasts.erase(it->first); it = armyForecasts.erase(it);
        } else ++it;
    }
    for (const auto &entry : PlanningArmies()) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    }
    for(const auto &entry:breachSeeds) {
        auto source=g_Scene.GetArea(PlanningArmyArea(entry.first));
        reachForecasts[entry.first].dependency.Clear();armyForecasts[entry.first].dependency.Clear();
        ForecastArmy(country,source,source->GetArmyIdx(entry.first));
    }
    UpdateThreats(count);
    for (int id : PlanningChangedAreas()) PlanningThreatChanged(id);
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = defenseDeadlines[id] = pledgedPower[id] = 0;
    }
"############], after: r############"    }
    for(const auto &entry:breachSeeds) {
        auto source=g_Scene.GetArea(PlanningArmyArea(entry.first));
        armyForecasts[entry.first].dependency.Clear();
        ForecastArmy(country,source,source->GetArmyIdx(entry.first));
    }
    UpdateThreats(count);
    for (int id : PlanningChangedAreas()) PlanningThreatChanged(id);
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
    const auto previousNeeds=defenseNeeds, previousPriorities=defensePriorities;
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = defenseDeadlines[id] = pledgedPower[id] = 0;
    }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"                static_cast<long long>(danger.danger)/1024));
        plans.push_back({id, 0, Round(), Round() + 1, required});
    }
    for(int id:country->areaIdList)if(previousRequirements[id]!=defenseRequirements[id]||previousDeadlines[id]!=defenseDeadlines[id])PlanningThreatChanged(id);
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
        const auto live = liveArmies.find(it->first);
        CArmy *army = live == liveArmies.end() ? nullptr : live->second;
"############], after: r############"                static_cast<long long>(danger.danger)/1024));
        plans.push_back({id, 0, Round(), Round() + 1, required});
    }
    for(int id:country->areaIdList) {
        if(previousRequirements[id]!=defenseRequirements[id]||previousDeadlines[id]!=defenseDeadlines[id]||
           previousNeeds[id]!=defenseNeeds[id]||previousPriorities[id]!=defensePriorities[id])PlanningDefenseChanged(id);
        // Reach planning reads the requirement before allocation. Compare like
        // phases, rather than invalidating it when the previous roster is reset.
        if(initialDefenseRequirements[id]!=defenseRequirements[id]||initialDefenseDeadlines[id]!=defenseDeadlines[id])
            PlanningInitialDefenseChanged(id);
        initialDefenseRequirements[id]=defenseRequirements[id];initialDefenseDeadlines[id]=defenseDeadlines[id];
    }
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
        const auto live = liveArmies.find(it->first);
        CArmy *army = live == liveArmies.end() ? nullptr : live->second;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    const int count=static_cast<int>(areaThreatArmies.size());
    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (CArmy *army : forecastOwners[horizon*count+area]) {
        const auto found = reachForecasts.find(army);
        if (found == reachForecasts.end()) continue;
        const auto contact = found->second.contacts.find(horizon*count+area);
        if (contact != found->second.contacts.end()) result.push_back({g_Scene.GetArea(found->second.source),
            g_Scene.GetArea(contact->second.position), army, contact->second.movement,
            contact->second.hp,contact->second.occupy,contact->second.moveOnly});
    }
    return result;
}
"############], after: r############"    const int count=static_cast<int>(areaThreatArmies.size());
    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (CArmy *army : forecastOwners[horizon*count+area]) {
        const auto &reach=*activeReaches.at(army);
        const auto contact = reach.FindContact(horizon*count+area);
        if (contact) result.push_back({g_Scene.GetArea(reach.source),
            g_Scene.GetArea(contact->position), army, contact->movement,
            contact->hp,contact->occupy,contact->moveOnly});
    }
    return result;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningThreat(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
"############], after: r############"        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
}
int DefenseNeed(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseNeeds.size()) ? defenseNeeds[area] : 0;
}
int RequiredDefense(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseRequirements.size()) ? defenseRequirements[area] : 0;
}
int GarrisonSiteValue(CCountry *country, CArea *area) {
    if(!country||!area||!area->info.enable||area->country!=country)return 0;
"############], after: r############"    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
}
int DefenseNeed(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseNeeds.size()) ? defenseNeeds[area] : 0;
}
int RequiredDefense(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseRequirements.size()) ? defenseRequirements[area] : 0;
}
int InitialRequiredDefense(CCountry *country, int area) {
    WatchPlanningInitialDefense(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(initialDefenseRequirements.size()) ? initialDefenseRequirements[area] : 0;
}
int GarrisonSiteValue(CCountry *country, CArea *area) {
    if(!country||!area||!area->info.enable||area->country!=country)return 0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+economic+victory));
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
"############], after: r############"        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+economic+victory));
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.h", before: &[r############"void AssignArmyObjective(CArmy *army, int target, int horizon);
int DefenseNeed(CCountry *country, int area);
int RequiredDefense(CCountry *country, int area);
int GarrisonSiteValue(CCountry *country, CArea *area);
bool HasDefenseEmergency(CCountry *country);
int DefensePriority(CCountry *country, int area);
"############], after: r############"void AssignArmyObjective(CArmy *army, int target, int horizon);
int DefenseNeed(CCountry *country, int area);
int RequiredDefense(CCountry *country, int area);
int InitialRequiredDefense(CCountry *country, int area);
int GarrisonSiteValue(CCountry *country, CArea *area);
bool HasDefenseEmergency(CCountry *country);
int DefensePriority(CCountry *country, int area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"#include <map>
#include <set>
#include <string>
#include <tuple>
#include <vector>

namespace {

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
"############], after: r############"#include <map>
#include <set>
#include <string>
#include <tuple>
#include <vector>
#include <unordered_map>

namespace {

using AttackCandidateKey = std::tuple<int, int, int>;
std::set<AttackCandidateKey> g_attackCandidateMarks;
int g_planningDepth = 0;
std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
std::map<std::pair<CCountry *, bool>, int> g_planningIncome;
std::map<CCountry *, bool> g_planningHoard;
std::unordered_map<const CArmy *, int> g_planningArmyPower, g_planningUnitValue;
std::map<std::tuple<CCountry *, CArea *, unsigned int>, int> g_planningAreaValue;

struct PlanningTargets {
    bool strategic = false;
    bool attackable = false;
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"    if (g_planningDepth++ == 0) {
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
"############], after: r############"    if (g_planningDepth++ == 0) {
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningArmyPower.clear(); g_planningUnitValue.clear(); g_planningAreaValue.clear();
    }
}

PlanningScope::~PlanningScope() {
    if (--g_planningDepth == 0) {
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningArmyPower.clear(); g_planningUnitValue.clear(); g_planningAreaValue.clear();
    }
}

bool HasStrategicTargets(CCountry *country) {
    const PlanningTargets targets = GetPlanningTargets(country);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"    return false;
}

int UnitStrategicValue(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return 0;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    long long value = static_cast<long long>(mutableArmy->GetMaxStrength()) +
                      static_cast<long long>(army->basicAbilities->maxAttack) * 12 +
                      static_cast<long long>(army->basicAbilities->movement) * 10 +
                      static_cast<long long>(army->level) * 55;
    if (mutableArmy->IsNavy()) value += 80;
    if (IsAirCombat(army)) value += 120;
    if (mutableArmy->HasCard(COMMANDER)) value += 180;
    if (mutableArmy->HasCard(ASSAULT) || mutableArmy->HasCard(DEFENCE)) value += 25;
    return static_cast<int>(std::max(0LL, std::min<long long>(INT_MAX, value)));
}

static bool IsEmergencyResourceState(CCountry *country) {
    if (country == nullptr) return false;

"############], after: r############"    return false;
}

int UnitStrategicValue(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return 0;
    if (g_planningDepth > 0) {
        const auto cached = g_planningUnitValue.find(army);
        if (cached != g_planningUnitValue.end()) return cached->second;
    }
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    long long value = static_cast<long long>(mutableArmy->GetMaxStrength()) +
                      static_cast<long long>(army->basicAbilities->maxAttack) * 12 +
                      static_cast<long long>(army->basicAbilities->movement) * 10 +
                      static_cast<long long>(army->level) * 55;
    if (mutableArmy->IsNavy()) value += 80;
    if (IsAirCombat(army)) value += 120;
    if (mutableArmy->HasCard(COMMANDER)) value += 180;
    if (mutableArmy->HasCard(ASSAULT) || mutableArmy->HasCard(DEFENCE)) value += 25;
    const int result = static_cast<int>(std::max(0LL, std::min<long long>(INT_MAX, value)));
    if (g_planningDepth > 0) g_planningUnitValue.emplace(army, result);
    return result;
}

static bool IsEmergencyResourceState(CCountry *country) {
    if (country == nullptr) return false;

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"    if (army->basicAbilities->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(attacker);
        if (radius <= 0 && army->basicAbilities->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = attacker->AirstrikeRadius();
        candidates = PlanningRadiusAreas(position->id, radius);
    }
    else if (graphRange) candidates = CActionAssist::Instance()->getSpecialRangeNeighbourIds(
            position->id, std::max(1, army->basicAbilities->minRange), army->basicAbilities->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        candidates.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](int id) {
        return graphRange ? !CActionAssist::Instance()->aiCheckAttackable(position->id, id, index, source->id) :
"############], after: r############"    if (army->basicAbilities->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(attacker);
        if (radius <= 0 && army->basicAbilities->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = attacker->AirstrikeRadius();
        candidates = PlanningRadiusAreas(position->id, radius);
    }
    else if (graphRange) candidates = PlanningGraphRange(
            position->id, std::max(1, army->basicAbilities->minRange), army->basicAbilities->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        candidates.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](int id) {
        return graphRange ? !CActionAssist::Instance()->aiCheckAttackable(position->id, id, index, source->id) :
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"}

int ArmyPower(CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    const auto ability = army->basicAbilities;
    int attackBonus = GetArmyAbility(army->level)->attack + GetArmyEventAttackBonus(army);
    int defenseBonus = GetArmyAbility(army->level)->defence + GetArmyEventDefenceBonus(army);
    if (army->HasCard(COMMANDER) && army->country) {
        const auto commander = GetCommanderAbility(army->country->GetCommanderLevel());
"############], after: r############"}

int ArmyPower(CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    if (g_planningDepth > 0) {
        const auto cached = g_planningArmyPower.find(army);
        if (cached != g_planningArmyPower.end()) return cached->second;
    }
    const auto ability = army->basicAbilities;
    int attackBonus = GetArmyAbility(army->level)->attack + GetArmyEventAttackBonus(army);
    int defenseBonus = GetArmyAbility(army->level)->defence + GetArmyEventDefenceBonus(army);
    if (army->HasCard(COMMANDER) && army->country) {
        const auto commander = GetCommanderAbility(army->country->GetCommanderLevel());
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"    if (army->HasCard(DEFENCE)) ++defenseBonus;
    const double fire = std::max(0.0, (ability->minAttack + ability->maxAttack) * 0.5 + attackBonus) *
        army->GetNumDices() * std::max(0.0f, ability->attackMultiplier);
    const double endurance = (army->hp + std::max(0, defenseBonus) * army->GetNumDices() * 3) /
        std::max(0.1f, ability->receivedDamageMultiplier);
    return static_cast<int>(std::min(1000000.0, endurance + fire *
        (ability->retainMovementOnKill ? 5 : 4)));
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
"############], after: r############"    if (army->HasCard(DEFENCE)) ++defenseBonus;
    const double fire = std::max(0.0, (ability->minAttack + ability->maxAttack) * 0.5 + attackBonus) *
        army->GetNumDices() * std::max(0.0f, ability->attackMultiplier);
    const double endurance = (army->hp + std::max(0, defenseBonus) * army->GetNumDices() * 3) /
        std::max(0.1f, ability->receivedDamageMultiplier);
    const int result = static_cast<int>(std::min(1000000.0, endurance + fire *
        (ability->retainMovementOnKill ? 5 : 4)));
    if (g_planningDepth > 0) g_planningArmyPower.emplace(army, result);
    return result;
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"        if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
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

std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position) {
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
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        targets.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    float radius = army->GetCombatRadius(country);
    if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        CArea *target = PlanningArea(id);
        if (!target || !target->info.enable || target==position) return true;
        if (!ability->UsesCombatRadius()) return false;
        const float distance = g_Scene.GetTwoAreasDistance(position->id, id);
        return distance <= 0 || distance >= radius;
    }), targets.end());
    return targets;
}
"############], after: r############"        if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
        const float distance = g_Scene.GetTwoAreasDistance(position->id, target->id);
        return distance > 0 && distance < radius;
    }
    if (ability->targetingMode == ARMY_TARGET_RANGE) {
        const auto range = PlanningGraphRange(position->id,
                std::max(1, ability->minRange), ability->maxRange);
        return std::find(range.begin(), range.end(), target->id) != range.end();
    }
    return g_Scene.CheckAdjacent(position->id, target->id);
}

std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
    const auto ability = army->basicAbilities;
    const bool usesRadius=ability->UsesCombatRadius();
    float radius=0;
    if (usesRadius) {
        radius = army->GetCombatRadius(country);
        if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
        targets = PlanningRadiusAreas(position->id, radius);
    }
    else if (ability->targetingMode == ARMY_TARGET_RANGE)
        targets = PlanningGraphRange(position->id,
                std::max(1, ability->minRange), ability->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        targets.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        CArea *target = PlanningArea(id);
        if (!target || !target->info.enable || target==position) return true;
        if (!usesRadius) return false;
        const float distance = g_Scene.GetTwoAreasDistance(position->id, id);
        return distance <= 0 || distance >= radius;
    }), targets.end());
    return targets;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"    return targets;
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
    // Price the same income horizon when taking a site as when retaining it.
    // A low ceiling here used to make an ordinary town rival a major income hub.
    const long long value=std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL;
    int approach = 0;
"############], after: r############"    return targets;
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
    const auto key = std::make_tuple(country, area, VictoryPriorityRevision());
    if (g_planningDepth > 0) {
        const auto cached = g_planningAreaValue.find(key);
        if (cached != g_planningAreaValue.end()) return cached->second;
    }
    // Price the same income horizon when taking a site as when retaining it.
    // A low ceiling here used to make an ordinary town rival a major income hub.
    const long long value=std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL;
    int approach = 0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    return static_cast<int>(std::min(8000LL,value+approach+EconomicAreaValue(area->id)+VictoryAreaValue(area)));
}

int DepartureRisk(CArea *source, CArmy *army) {
    const int captureRisk=DefenseDamageRisk(source,army,0);
    // Screens may reinforce a necessary guard, but cannot create another
"############], after: r############"        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    const int result = static_cast<int>(std::min(8000LL,value+approach+EconomicAreaValue(area->id)+VictoryAreaValue(area)));
    if (g_planningDepth > 0) g_planningAreaValue.emplace(key, result);
    return result;
}

int DepartureRisk(CArea *source, CArmy *army) {
    const int captureRisk=DefenseDamageRisk(source,army,0);
    // Screens may reinforce a necessary guard, but cannot create another
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp", before: &[r############"
void CCountry::postCardUsage(CardDef *cardDef) {
    if (!CanAffordGameplayCard(this, cardDef)) return;
    AIStrategy::PlanningGoalsChanged();
    ChargeGameplayCard(this, cardDef);

    this->money -= this->GetCardPrice(cardDef);
"############], after: r############"
void CCountry::postCardUsage(CardDef *cardDef) {
    if (!CanAffordGameplayCard(this, cardDef)) return;
    AIStrategy::PlanningTerritoryChanged();
    ChargeGameplayCard(this, cardDef);

    this->money -= this->GetCardPrice(cardDef);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"            CActionAI::Instance()->InitAI();
        } else {
            if (this->guiaiProgress != nullptr) this->guiaiProgress->Show();
            g_GameManager.EndTurn();
            CActionAI::Instance()->InitAI();
            this->UpdateAIProgress();
"############], after: r############"            CActionAI::Instance()->InitAI();
        } else {
            if (this->guiaiProgress != nullptr) this->guiaiProgress->Show();
            g_GameManager.SkipMode = true;
            g_GameManager.EndTurn();
            CActionAI::Instance()->InitAI();
            this->UpdateAIProgress();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"    long long dispatchedActions = 0;
    long long maxActions = 0;
    long long moves = 0, attacks = 0, cards = 0, rests = 0, formations = 0;
    std::chrono::steady_clock::time_point started;
    bool pending = false;
    CountryAction pendingAction{};
"############], after: r############"    long long dispatchedActions = 0;
    long long maxActions = 0;
    long long moves = 0, attacks = 0, cards = 0, rests = 0, formations = 0;
    double planningMs = 0;
    std::uint64_t actionDigest = 1469598103934665603ULL;
    std::chrono::steady_clock::time_point started;
    bool pending = false;
    CountryAction pendingAction{};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"        round = currentRound;
        dispatchedActions = 0;
        moves = attacks = cards = rests = formations = 0;
        started = std::chrono::steady_clock::now();
        long long calculated = 256;
        if (currentCountry != nullptr) {
"############], after: r############"        round = currentRound;
        dispatchedActions = 0;
        moves = attacks = cards = rests = formations = 0;
        planningMs = 0; actionDigest = 1469598103934665603ULL;
        started = std::chrono::steady_clock::now();
        long long calculated = 256;
        if (currentCountry != nullptr) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"void MixAiState(std::uint64_t &hash, std::uint64_t value) {
    hash ^= value;
    hash *= 1099511628211ULL;
}

template <typename T>
"############], after: r############"void MixAiState(std::uint64_t &hash, std::uint64_t value) {
    hash ^= value;
    hash *= 1099511628211ULL;
}

std::uint64_t CaptureAiBoardState() {
    std::uint64_t hash=1469598103934665603ULL;
    auto countryId=[&](CCountry *country){
        if(country)for(const char *p=country->id;*p;++p)MixAiState(hash,static_cast<unsigned char>(*p));
        MixAiState(hash,0);
    };
    for(CCountry *country:g_GameManager.allCountry) {
        countryId(country);
        for(int value:{country->money,country->industry,country->tech,static_cast<int>(country->defeated),country->commanderTurn,static_cast<int>(country->commanderAlive)})MixAiState(hash,value);
    }
    for(int id=0;id<g_Scene.GetNumAreas();++id) {
        CArea *area=g_Scene.GetArea(id);if(!area)continue;
        MixAiState(hash,id);countryId(area->country);
        for(int value:{static_cast<int>(area->info.enable),static_cast<int>(area->installationType),static_cast<int>(area->info.constructionType),static_cast<int>(area->info.constructionLevel),area->armyCount})MixAiState(hash,value);
        for(int i=0;i<area->armyCount;++i) {
            CArmy *army=area->GetArmy(i);countryId(army->country);
            for(int value:{static_cast<int>(army->basicAbilities->id),army->hp,army->maxHp,army->movement,static_cast<int>(army->cards),static_cast<int>(army->level),static_cast<int>(army->exp),static_cast<int>(army->morale),static_cast<int>(army->active)})MixAiState(hash,value);
        }
    }
    return hash;
}

template <typename T>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"        const double elapsedMs = std::chrono::duration<double, std::milli>(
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
"############], after: r############"        const double elapsedMs = std::chrono::duration<double, std::milli>(
                std::chrono::steady_clock::now() - g_aiTurnWatchdog.started).count();
        WriteNativeLog("AI", "turn summary country=%s round=%d elapsedMs=%.2f dispatched=%lld "
                       "moves=%lld attacks=%lld cards=%lld rests=%lld formations=%lld planningMs=%.2f actionDigest=%llu stateDigest=%llu",
                       g_aiTurnWatchdog.country->id, g_aiTurnWatchdog.round, elapsedMs,
                       g_aiTurnWatchdog.dispatchedActions, g_aiTurnWatchdog.moves,
                       g_aiTurnWatchdog.attacks, g_aiTurnWatchdog.cards,
                       g_aiTurnWatchdog.rests, g_aiTurnWatchdog.formations,
                       g_aiTurnWatchdog.planningMs, static_cast<unsigned long long>(g_aiTurnWatchdog.actionDigest),
                       static_cast<unsigned long long>(CaptureAiBoardState()));
    }
    g_aiTurnWatchdog.Clear();
    if (FinishAutoPlayDelegationIfActive()) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"    if (modelResult == LlmTurnResult::End) { FinishCurrentAiTurn(this); return; }
    if (modelResult == LlmTurnResult::Builtin) {
    if (IsLlmCountryEnabled(Country)) { PauseLlmTurn("unexpected_local_dispatch"); return; }
    ActionNode *actionNode = CActionAI::Instance()->setCpuDriverbyId(this->currentCountryIndex,
                                                                     this->x38);

    if (actionNode == nullptr) {
        WriteNativeLog("Turn", "next end country=%s idx=%d reason=no_action round=%d",
"############], after: r############"    if (modelResult == LlmTurnResult::End) { FinishCurrentAiTurn(this); return; }
    if (modelResult == LlmTurnResult::Builtin) {
    if (IsLlmCountryEnabled(Country)) { PauseLlmTurn("unexpected_local_dispatch"); return; }
    const auto planningStarted = std::chrono::steady_clock::now();
    ActionNode *actionNode = CActionAI::Instance()->setCpuDriverbyId(this->currentCountryIndex,
                                                                     this->x38);
    g_aiTurnWatchdog.planningMs += std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-planningStarted).count();

    if (actionNode == nullptr) {
        WriteNativeLog("Turn", "next end country=%s idx=%d reason=no_action round=%d",
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"    }
    }
    g_aiTurnWatchdog.pendingAction = Action;
    g_aiTurnWatchdog.stateBeforeAction = CaptureAiActionState(Country, Action);
    g_aiTurnWatchdog.pending = true;
    g_aiTurnWatchdog.dispatchedActions++;
"############], after: r############"    }
    }
    g_aiTurnWatchdog.pendingAction = Action;
    for (int value : {static_cast<int>(Action.actionType),static_cast<int>(Action.cardId),Action.startAreaId,Action.targetAreaId,Action.armyIndex})
        MixAiState(g_aiTurnWatchdog.actionDigest,static_cast<std::uint64_t>(static_cast<std::int64_t>(value)));
    g_aiTurnWatchdog.stateBeforeAction = CaptureAiActionState(Country, Action);
    g_aiTurnWatchdog.pending = true;
    g_aiTurnWatchdog.dispatchedActions++;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Signals.cpp", before: &[r############"void NotifyConquestScenarioTerritoryChanged(int areaId, CCountry *previousCountry,
                                            CCountry *currentCountry) {
    AIStrategy::PlanningAreaChanged(areaId);
    AIStrategy::PlanningGoalsChanged();
    QueueConfiguredEventSignal("territoryChanged", currentCountry, areaId, previousCountry,
                               currentCountry, nullptr, nullptr, nullptr);
}
"############], after: r############"void NotifyConquestScenarioTerritoryChanged(int areaId, CCountry *previousCountry,
                                            CCountry *currentCountry) {
    AIStrategy::PlanningAreaChanged(areaId);
    AIStrategy::PlanningTerritoryChanged();
    QueueConfiguredEventSignal("territoryChanged", currentCountry, areaId, previousCountry,
                               currentCountry, nullptr, nullptr, nullptr);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Signals.cpp", before: &[r############"
void NotifyConquestScenarioConstructionChanged(int areaId) {
    AIStrategy::PlanningAreaChanged(areaId);
    AIStrategy::PlanningGoalsChanged();
    CArea *area = g_Scene.GetArea(areaId);
    QueueConfiguredEventSignal("constructionChanged", area != nullptr ? area->country : nullptr,
                               areaId, nullptr, nullptr, nullptr, nullptr, nullptr);
"############], after: r############"
void NotifyConquestScenarioConstructionChanged(int areaId) {
    AIStrategy::PlanningAreaChanged(areaId);
    AIStrategy::PlanningTerritoryChanged();
    CArea *area = g_Scene.GetArea(areaId);
    QueueConfiguredEventSignal("constructionChanged", area != nullptr ? area->country : nullptr,
                               areaId, nullptr, nullptr, nullptr, nullptr, nullptr);
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmResponsesSession.java", before: &[r############"        return event;
    }
    private JSONObject exchange(JSONObject request, long deadline) throws Exception {
        responseEvents=new LlmResponseEvents();
        request.put("type", "response.create").put("store", false);
        if (!socket.send(request.toString())) throw new java.io.IOException("WebSocket send failed");
        JSONObject event = (JSONObject) next(deadline);
        String type = event.optString("type");
        if (!type.equals("response.completed")) {
"############], after: r############"        return event;
    }
    private JSONObject exchange(JSONObject request, long deadline) throws Exception {
        request.put("type", "response.create").put("store", false);
        return exchange(request.toString(),deadline);
    }
    private JSONObject exchange(String payload, long deadline) throws Exception {
        responseEvents=new LlmResponseEvents();
        if (!socket.send(payload)) throw new java.io.IOException("WebSocket send failed");
        JSONObject event = (JSONObject) next(deadline);
        String type = event.optString("type");
        if (!type.equals("response.completed")) {
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmResponsesSession.java", before: &[r############"            if(!previous.isEmpty())request.put("previous_response_id",previous);
            if(commit&&generate)request.put("max_output_tokens",8192).put("text",new JSONObject().put("format",new JSONObject().put("type","json_object")));
            else request.put("generate",false);
            int bytes=request.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8).length;
            if(bytes>256*1024)throw new LlmConnection.Problem("战报分片超过请求上限。");
            sentBytes+=bytes;response=exchange(request,deadline);
        }
        lastState=new JSONObject(state.toString());if(generate)++acceptedResponses;contextBytes+=sentBytes;
        android.util.Log.i("LlmTransport","transport=websocket country="+state.optString("country")+" round="+state.optInt("round")
"############], after: r############"            if(!previous.isEmpty())request.put("previous_response_id",previous);
            if(commit&&generate)request.put("max_output_tokens",8192).put("text",new JSONObject().put("format",new JSONObject().put("type","json_object")));
            else request.put("generate",false);
            request.put("type","response.create").put("store",false);
            String payload=request.toString();
            int bytes=payload.getBytes(java.nio.charset.StandardCharsets.UTF_8).length;
            if(bytes>256*1024)throw new LlmConnection.Problem("战报分片超过请求上限。");
            sentBytes+=bytes;response=exchange(payload,deadline);
        }
        lastState=new JSONObject(state.toString());if(generate)++acceptedResponses;contextBytes+=sentBytes;
        android.util.Log.i("LlmTransport","transport=websocket country="+state.optString("country")+" round="+state.optInt("round")
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmWireState.java", before: &[r############"        ArrayList<String> keys=new ArrayList<>();for(Iterator<String> it=object.keys();it.hasNext();)keys.add(it.next());Collections.sort(keys);return keys;
    }
    static String canonical(Object value) throws Exception {
        if(value instanceof JSONObject){
            StringBuilder out=new StringBuilder("{");boolean comma=false;JSONObject object=(JSONObject)value;
            for(String key:keys(object)){if(comma)out.append(',');comma=true;out.append(JSONObject.quote(key)).append(':').append(canonical(object.get(key)));}
            return out.append('}').toString();
        }
        if(value instanceof JSONArray){
            StringBuilder out=new StringBuilder("[");JSONArray list=(JSONArray)value;
            for(int i=0;i<list.length();++i){if(i>0)out.append(',');out.append(canonical(list.get(i)));}return out.append(']').toString();
        }
        return value==null||value==JSONObject.NULL?"null":value instanceof String?JSONObject.quote((String)value):String.valueOf(value);
    }
    static String digest(Object value) throws Exception {
        byte[] hash=MessageDigest.getInstance("SHA-256").digest(canonical(value).getBytes(StandardCharsets.UTF_8));
"############], after: r############"        ArrayList<String> keys=new ArrayList<>();for(Iterator<String> it=object.keys();it.hasNext();)keys.add(it.next());Collections.sort(keys);return keys;
    }
    static String canonical(Object value) throws Exception {
        StringBuilder out=new StringBuilder();
        appendCanonical(out,value);
        return out.toString();
    }
    private static void appendCanonical(StringBuilder out,Object value) throws Exception {
        if(value instanceof JSONObject){
            out.append('{');boolean comma=false;JSONObject object=(JSONObject)value;
            for(String key:keys(object)){if(comma)out.append(',');comma=true;out.append(JSONObject.quote(key)).append(':');appendCanonical(out,object.get(key));}
            out.append('}');
            return;
        }
        if(value instanceof JSONArray){
            out.append('[');JSONArray list=(JSONArray)value;
            for(int i=0;i<list.length();++i){if(i>0)out.append(',');appendCanonical(out,list.get(i));}
            out.append(']');
            return;
        }
        out.append(value==null||value==JSONObject.NULL?"null":value instanceof String?JSONObject.quote((String)value):String.valueOf(value));
    }
    private static boolean sameValue(Object before,Object after) throws Exception {
        if(before==after)return true;
        if(before instanceof JSONObject&&after instanceof JSONObject){
            JSONObject a=(JSONObject)before,b=(JSONObject)after;
            if(a.length()!=b.length())return false;
            for(Iterator<String> it=a.keys();it.hasNext();){String key=it.next();if(!b.has(key)||!sameValue(a.get(key),b.get(key)))return false;}
            return true;
        }
        if(before instanceof JSONArray&&after instanceof JSONArray){
            JSONArray a=(JSONArray)before,b=(JSONArray)after;
            if(a.length()!=b.length())return false;
            for(int i=0;i<a.length();++i)if(!sameValue(a.get(i),b.get(i)))return false;
            return true;
        }
        // Keep the existing canonical distinction between e.g. integer 1 and double 1.0.
        return canonical(before).equals(canonical(after));
    }
    static String digest(Object value) throws Exception {
        byte[] hash=MessageDigest.getInstance("SHA-256").digest(canonical(value).getBytes(StandardCharsets.UTF_8));
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmWireState.java", before: &[r############"                }
                else changes(old.get(key),next.get(key),location,operations);
            }
        }else if(!canonical(before).equals(canonical(after)))operations.put(new JSONObject().put("op","set").put("path",path).put("value",after));
    }
    private static JSONArray child(JSONArray path,String key) throws Exception {JSONArray result=new JSONArray(path.toString());return result.put(key);}
    static JSONObject update(JSONObject before,JSONObject state,long revision) throws Exception {
"############], after: r############"                }
                else changes(old.get(key),next.get(key),location,operations);
            }
        }else if(!sameValue(before,after))operations.put(new JSONObject().put("op","set").put("path",path).put("value",after));
    }
    private static JSONArray child(JSONArray path,String key) throws Exception {JSONArray result=new JSONArray(path.toString());return result.put(key);}
    static JSONObject update(JSONObject before,JSONObject state,long revision) throws Exception {
"############ },
];
