use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/CMakeLists.txt", before: &[r########"        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
"########], after: r########"        code/ai/AIPlanSave.cpp
        code/ai/AICampaign.cpp
        code/ai/AICampaignGoals.cpp
        code/ai/AICampaignSave.cpp
        code/ai/CActionAssistUnits.cpp
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"#include "AICardPlanning.h"
#include "AIPlanningCache.h"
"########], after: r########"#include "AICardPlanning.h"
#include "AICampaign.h"
#include "AIPlanningCache.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"    }
    return CanAffordCardWithReserve(country, &price, emergency);
}
"########], after: r########"    }
    return CanAffordCardWithReserve(country, &price, emergency) &&
        (emergency || CampaignBudgetAllows(country, &price, area));
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = OffensiveRecruitmentNeed(country, area->id);
    const bool protection = HasThreatenedRemote(country, area);
"########], after: r########"    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = std::max(OffensiveRecruitmentNeed(country, area->id), CampaignRecruitmentNeed(country, area->id));
    const bool protection = HasThreatenedRemote(country, area);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"
bool ChooseEconomicAction(CCountry *country, ActionNode &action) {
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
"########], after: r########"
bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"        if (!card || !country->CanBuyCard(card)) continue;
        if (id == RESEARCH_CARD && card->type == STRATEGY_TYPE_CARD) {
            if (!HasDefenseEmergency(country) && CanAffordCardWithReserve(country, card, false)) {
                const int value = 500 / std::max(1, country->tech) - Cost(country, card, -1) / 3;
                if (value > best) { best = value; SetCard(action, card, -1); }
"########], after: r########"        if (!card || !country->CanBuyCard(card)) continue;
        if (campaignOnly && card->type != ARMY_TYPE_CARD && card->type != NAVY_TYPE_CARD) continue;
        if (id == RESEARCH_CARD && card->type == STRATEGY_TYPE_CARD) {
            if (!HasDefenseEmergency(country) && CanAffordCardWithReserve(country, card, false)) {
                const int value = CampaignBudgetAllows(country, card, -1) ?
                    500 / std::max(1, country->tech) - Cost(country, card, -1) / 3 + CampaignCardValue(country, nullptr, card) : 0;
                if (value > best) { best = value; SetCard(action, card, -1); }
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"            if (!area || !area->info.enable || area->country != country) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD || id == COMMANDER_CARD || id == CARRIER_CARD)) {
"########], after: r########"            if (!area || !area->info.enable || area->country != country) continue;
            if (campaignOnly && !CampaignPriorityPurchase(country, card, areaId)) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD || id == COMMANDER_CARD || id == CARRIER_CARD)) {
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"                value = UnitStrategicValue(area->GetArmy(0)) / 2 - Cost(country, card, areaId);
            if (value > best) { best = value; SetCard(action, card, areaId); }
"########], after: r########"                value = UnitStrategicValue(area->GetArmy(0)) / 2 - Cost(country, card, areaId);
            value += CampaignCardValue(country, area, card);
            if (value > best) { best = value; SetCard(action, card, areaId); }
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.h", before: &[r########"bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
bool ChooseEconomicAction(CCountry *country, ActionNode &action);
}
"########], after: r########"bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly = false);
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"#include "AIOperations.h"
#include "AIPlans.h"
"########], after: r########"#include "AIOperations.h"
#include "AICampaign.h"
#include "AIPlans.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) || (result.defense && unit.army->HasCard(COMMANDER)) ||
            (!result.defense && !unit.army->basicAbilities->canOccupy);
"########], after: r########"    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) || !CampaignAllows(unit.army, target->id) || (result.defense && unit.army->HasCard(COMMANDER)) ||
            (!result.defense && !unit.army->basicAbilities->canOccupy);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) != 0;
    }), candidates.end());
"########], after: r########"    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) != 0 || !CampaignAllows(unit.army, target->id);
    }), candidates.end());
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"int AssignedActionCost(CArmy *army, int destination) {
    const auto found = orders.find(army);
"########], after: r########"int AssignedActionCost(CArmy *army, int destination) {
    int step=-1, value=0;
    if (CampaignMove(army, step, value) && destination != step && !CampaignAllows(army, destination)) return 500;
    const auto found = orders.find(army);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"#include "AIPlans.h"
#include "AIPlanningCache.h"
"########], after: r########"#include "AIPlans.h"
#include "AICampaign.h"
#include "AIPlanningCache.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"void ResetCampaignPlans() {
    ResetPlanningState();
"########], after: r########"void ResetCampaignPlans() {
    ResetLongCampaigns();
    ResetPlanningState();
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r########"#include "AIStrategy.h"
#include "AIPlanningCache.h"
"########], after: r########"#include "AIStrategy.h"
#include "AICampaign.h"
#include "AIPlanningCache.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r########"        score += OperationAttackValue(attack.army, attack.target->id);
        score = ConstrainAttackValue(attack.source, attack.army, attack.target, forecast, score);
"########], after: r########"        score += OperationAttackValue(attack.army, attack.target->id);
        score += CampaignTargetBonus(attack.army, attack.target->id);
        score = ConstrainAttackValue(attack.source, attack.army, attack.target, forecast, score);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r########"#include "AIPlans.h"
#include "AIOperations.h"
"########], after: r########"#include "AIPlans.h"
#include "AICampaign.h"
#include "AIOperations.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r########"        AIStrategy::BeginStrategicPlanning(curCountry);

"########], after: r########"        AIStrategy::BeginStrategicPlanning(curCountry);
        AIStrategy::BeginCampaign(curCountry);
        if (AIStrategy::ChooseEconomicAction(curCountry, CActionAssist::Instance()->actionNode, true)) {
            this->action = true;
            return &(CActionAssist::Instance()->actionNode);
        }

"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp", before: &[r########"#include "AIPlans.h"
#include "AIOperations.h"
"########], after: r########"#include "AIPlans.h"
#include "AICampaign.h"
#include "AIOperations.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp", before: &[r########"    if (mode == 0x2000) {
        int operationStep = -1, operationValue = 0;
"########], after: r########"    if (mode == 0x2000) {
        int campaignStep = -1, campaignValue = 0;
        if (AIStrategy::CampaignMove(army, campaignStep, campaignValue) &&
            g_Scene.CheckMoveable(areaId, campaignStep, armyIndex)) {
            const int cost = GetArmyTransitionMovementCost(army, areaId, campaignStep);
            add(campaignStep, AIStrategy::MoveValue(source, g_Scene.GetArea(campaignStep), army, cost) + campaignValue, false);
        }
        int operationStep = -1, operationValue = 0;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r########"#include "../ai/AIPlans.h"
#include "../ai/AIPlanningCache.h"
"########], after: r########"#include "../ai/AIPlans.h"
#include "../ai/AICampaign.h"
#include "../ai/AIPlanningCache.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r########"        g_aiTurnWatchdog.pending = false;
        const bool modelAction = LlmActionFinished(madeProgress);
"########], after: r########"        g_aiTurnWatchdog.pending = false;
        AIStrategy::CampaignActionSettled(Country);
        const bool modelAction = LlmActionFinished(madeProgress);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r########"#include "../ai/AIPlans.h"
#include "../MapSaveVersion.h"
"########], after: r########"#include "../ai/AIPlans.h"
#include "../ai/AICampaign.h"
#include "../MapSaveVersion.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r########"        written = WriteDiplomacySaveExtension(pEcFile) && written;
        written = AIStrategy::WriteCampaignPlans(pEcFile) && written;
"########], after: r########"        written = WriteDiplomacySaveExtension(pEcFile) && written;
        written = AIStrategy::WriteLongCampaigns(pEcFile) && written;
        written = AIStrategy::WriteCampaignPlans(pEcFile) && written;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r########"            written = verified.Open(temporaryPath, "rb");
            if (written) { written = ValidateGameplaySave(&verified) && AIStrategy::ValidateCampaignPlans(&verified); verified.Close(); }
        }
"########], after: r########"            written = verified.Open(temporaryPath, "rb");
            if (written) { written = ValidateGameplaySave(&verified) && AIStrategy::ValidateCampaignPlans(&verified) && AIStrategy::ValidateLongCampaigns(&verified); verified.Close(); }
        }
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r########"        AIStrategy::ArmyPlans restoredOrders;
        bool readable = GameSave::ReadCore(*pEcFile, core, error) && StageGameplaySave(pEcFile);
        if (readable && !AIStrategy::ReadCampaignPlans(pEcFile, core, restoredPlans, &restoredOrders)) {
            readable = false;
"########], after: r########"        AIStrategy::ArmyPlans restoredOrders;
        AIStrategy::LongCampaigns restoredCampaigns;
        bool readable = GameSave::ReadCore(*pEcFile, core, error) && StageGameplaySave(pEcFile);
        if (readable && (!AIStrategy::ReadCampaignPlans(pEcFile, core, restoredPlans, &restoredOrders) ||
                         !AIStrategy::ReadLongCampaigns(pEcFile, core, restoredCampaigns))) {
            readable = false;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r########"        AIStrategy::armyPlans = std::move(restoredOrders);
        this->isPause = Header.isPause;
"########], after: r########"        AIStrategy::armyPlans = std::move(restoredOrders);
        AIStrategy::longCampaigns = std::move(restoredCampaigns);
        this->isPause = Header.isPause;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r########"    }
    if (ifOk && !AIStrategy::ReadCampaignPlans(&tmp_file, core, savedPlans)) {
        ifOk = false;
"########], after: r########"    }
    if (ifOk && (!AIStrategy::ReadCampaignPlans(&tmp_file, core, savedPlans) || !AIStrategy::ValidateLongCampaigns(&tmp_file))) {
        ifOk = false;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r########"        && ValidateGameplaySave(&file);
    if (valid && !AIStrategy::ReadCampaignPlans(&file, core, savedPlans)) {
        valid = false;
"########], after: r########"        && ValidateGameplaySave(&file);
    if (valid && (!AIStrategy::ReadCampaignPlans(&file, core, savedPlans) || !AIStrategy::ValidateLongCampaigns(&file))) {
        valid = false;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.h", before: &[], after: r########"#pragma once
#include <map>
#include <string>
#include <vector>

struct CCountry;
struct CArmy;
struct CArea;
struct CardDef;
struct ecFile;
namespace GameSave { struct Core; }

namespace AIStrategy {
enum class CampaignPhase { Approach, Assemble, Breakthrough, Exploit, Hold, Complete };
enum class CampaignRole { Capture, Fire, Screen };
struct CampaignGoal {
    std::string id, enemy;
    std::vector<int> areas, holdAreas;
    std::vector<std::string> armies;
    std::map<std::string, int> resources;
    int earliest = 0, deadline = 0;
    bool hold = false, deny = false;
};
struct CampaignAssignment {
    int target = -1, arrival = 0;
    CampaignRole role = CampaignRole::Capture;
};
struct CampaignState {
    std::string goal, enemy, extensions;
    CampaignPhase phase = CampaignPhase::Approach;
    int started = 0, reviewed = -1, lastProgress = 0, due = 0, eta = 0;
    int target = -1, stalls = 0, repairs = 0, completed = 0;
    int destination = -1;
    int avoidTarget = -1, avoidUntil = 0;
    int observedRemaining = -1, observedDistance = -1, observedEnemy = -1, observedReady = 0;
    int observedResources = -1;
    int required = 0, assigned = 0, production = -1, reserveMoney = 0, reserveIndustry = 0;
    std::vector<int> objectives;
    std::map<std::string, CampaignAssignment> assignments;
};
using LongCampaigns = std::map<std::string, CampaignState>;
extern LongCampaigns longCampaigns;
std::vector<CampaignGoal> CollectCampaignGoals(CCountry *country);
std::vector<int> CampaignGoalTargets(CCountry *country, const CampaignGoal &goal);
bool CampaignGoalDone(CCountry *country, const CampaignGoal &goal);
void BeginCampaign(CCountry *country);
void ResetLongCampaigns();
void CampaignActionSettled(CCountry *country);
bool CampaignAllows(CArmy *army, int target);
int CampaignTargetBonus(CArmy *army, int target);
bool CampaignMove(CArmy *army, int &target, int &bonus);
int CampaignRecruitmentNeed(CCountry *country, int area);
int CampaignCardValue(CCountry *country, CArea *area, CardDef *card);
bool CampaignBudgetAllows(CCountry *country, CardDef *card, int area);
bool CampaignPriorityPurchase(CCountry *country, CardDef *card, int area);
bool WriteLongCampaigns(ecFile *file);
bool ReadLongCampaigns(ecFile *file, const GameSave::Core &core, LongCampaigns &plans);
bool ValidateLongCampaigns(ecFile *file);
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[], after: r########"#include "easytech.h"
#include "AICampaign.h"
#include "AIPlans.h"
#include "AIPlanningCache.h"
#include "AIStrategy.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
#include "../GameplayRulesInternal.h"
#include "../NativeLog.h"
#include "../NativeAdjacency.h"
#include <algorithm>
#include <climits>
#include <queue>
#include <set>
#include <sstream>

namespace AIStrategy {
LongCampaigns longCampaigns;
namespace {
constexpr int Unreachable = 1000000, Horizon = 16, MaxPlanners = 48;
struct RoadNode { int time = Unreachable, step = -1, barrier = -1; };
struct Road { int source = -1; std::vector<RoadNode> nodes; };
std::map<CArmy *, Road> roads;
CCountry *owner = nullptr;
std::uint64_t roadEpoch = 0;
bool settled = true;
CampaignGoal activeGoal;
int Round() { return g_GameManager.currentTurnNumMinusOne + 1; }
int Strength(CArea *area) { int n = 0; if (area) for (int i=0;i<area->armyCount;++i) n = std::min(10000000, n + ArmyPower(area->GetArmy(i))); return n; }
std::string Identity(CArmy *army) {
    if (const char *id = GetArmyInstanceId(army)) return id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const char *id = GetArmyInstanceId(army); return id ? id : "";
}
bool Hostile(CCountry *country, CArea *area) {
    return area && area->country && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country));
}
const Road &Routes(CArmy *army) {
    const int source = PlanningArmyArea(army);
    auto &road = roads[army];
    // Strategic travel estimates live for one country turn; execution always rechecks the current edge.
    // Rebuilding every army's whole corridor after one casualty would defeat the tactical delta cache.
    if (road.source == source && !road.nodes.empty()) return road;
    road.source = source; road.nodes.assign(g_Scene.GetNumAreas(), RoadNode{});
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    const auto ability = army->basicAbilities;
    using Node = std::pair<int,int>;
    std::priority_queue<Node,std::vector<Node>,std::greater<Node>> queue;
    road.nodes[source].time = army->active && army->movement > 0 ? 0 : 100;
    queue.emplace(road.nodes[source].time, source);
    // Long routes estimate future breaches; only the first step is ever executable.
    while (!queue.empty()) {
        const auto item = queue.top(); queue.pop();
        int current = item.second, time = item.first;
        if (road.nodes[current].time != time) continue;
        CArea *from = g_Scene.GetArea(current);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int i=0;i<g_Scene.GetNumAdjacentAreas(current);++i) {
            int next = g_Scene.GetAdjacentAreaID(current,i);
            CArea *to = g_Scene.GetArea(next);
            if (!to || !to->info.enable || !to->country) continue;
            if (to->country != owner && !Hostile(owner,to)) continue;
            if (army->IsNavy() && !to->info.sea) continue;
            if (!army->IsNavy() && to->info.sea && !army->HasCard(CARRIER) && !army->IsTransport() && !ability->CanSailWithoutTransport()) continue;
            int speed = NextTurnMovement(army,from);
            if (!from->info.sea && to->info.sea) speed = std::min(speed,NextTurnMovement(army,to));
            const int cost = GetArmyTransitionMovementCost(army,current,next);
            if (speed <= 0 || cost <= 0 || cost > speed) continue;
            int available = (100-time%100)*speed/100;
            if (current == source && time == 0) available = std::min(available,army->movement);
            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = road.nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                if (!CanCountryInitiateAttack(owner,to->country,IsDiplomacyAiControlled(owner))) continue;
                const int fighting = std::max(1,(Strength(to)+ArmyPower(army)-1)/std::max(1,ArmyPower(army)));
                elapsed += fighting*100;
                if (barrier < 0) barrier = next;
            }
            if (elapsed > Horizon*100 || elapsed >= road.nodes[next].time) continue;
            road.nodes[next].time=elapsed; road.nodes[next].step=current==source?next:road.nodes[current].step;
            road.nodes[next].barrier=barrier; queue.emplace(elapsed,next);
        }
    }
    return road;
}
struct Choice { CampaignGoal goal; std::vector<int> targets; int time=Unreachable,target=-1; };
Choice Evaluate(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    Choice result; result.goal=goal; result.targets=CampaignGoalTargets(country,goal);
    if (CampaignGoalDone(country,goal)) return result;
    long long sequential=0; int first=Unreachable,slowest=0;
    for (int target:result.targets) {
        auto current=longCampaigns.find(country->id);
        if(current!=longCampaigns.end()&&current->second.avoidTarget==target&&Round()<current->second.avoidUntil){slowest=Unreachable;continue;}
        int arrival=Unreachable;
        for (CArmy *unit:units) if (unit->basicAbilities->canOccupy || !goal.armies.empty() ||
            (!goal.enemy.empty() && g_GameManager.FindCountry(goal.enemy.c_str())->defeatType==ARMY))
            arrival=std::min(arrival,Routes(unit).nodes[target].time);
        if (arrival==Unreachable) { slowest=Unreachable; continue; }
        sequential+=arrival; slowest=std::max(slowest,arrival);
        if (arrival<first) { first=arrival;result.target=target; }
    }
    // Parallel targets share a finite army: never price every target as a free independent attack.
    result.time = result.targets.empty()?0:first==Unreachable?Unreachable:slowest==Unreachable?Horizon*150:
        std::max(slowest,static_cast<int>(std::min<long long>(Unreachable,sequential/std::max(1,std::min(3,static_cast<int>(units.size())/4)))));
    for (const auto &resource:goal.resources) {
        int missing=std::max(0,resource.second-GameplayResourceStock(country,resource.first));
        int income=GameplayCountryIncome(country,resource.first);
        if (missing && income<=0) { result.time=std::max(result.time,1200); }
        else if (missing) result.time=std::max(result.time,static_cast<int>(std::min(1000000LL,(missing+static_cast<long long>(income)-1)/income*100)));
    }
    result.time=std::max(result.time,std::max(0,goal.earliest-Gameplay::runtime.completedRounds)*100);
    if (goal.deadline && Round()+(result.time+99)/100>goal.deadline) result.time=Unreachable;
    return result;
}
void Log(const CampaignState &plan,const char *event) {
    WriteNativeLog("AICampaign","country=%s event=%s goal=%s phase=%d target=%d round=%d eta=%d assigned=%d required=%d completed=%d stalls=%d",
        owner->id,event,plan.goal.c_str(),static_cast<int>(plan.phase),plan.target,Round(),plan.eta,plan.assigned,plan.required,plan.completed,plan.stalls);
}
}

void ResetLongCampaigns() { longCampaigns.clear(); roads.clear(); owner=nullptr;roadEpoch=0;settled=true; }
void CampaignActionSettled(CCountry *country) { if (country==owner) settled=true; }
void BeginCampaign(CCountry *country) {
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { roads.clear();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if (!settled && !newRound) return;
    settled=false;
    if(newRound&&plan.stalls>=3) {
        plan.avoidTarget=plan.target;plan.avoidUntil=Round()+2;plan.target=-1;plan.assignments.clear();plan.stalls=0;
        Log(plan,"blocked_target");
    }
    std::map<std::string,CArmy *> live;
    std::vector<CArmy *> units;
    for (const auto &entry:PlanningArmies()) {
        CArmy *army=entry.first; CArea *area=g_Scene.GetArea(entry.second);
        if (!army || army->country!=country || !area || area->country!=country || army->hp<=0 || !army->basicAbilities) continue;
        const char *id=GetArmyInstanceId(army); if(id) {auto inserted=live.emplace(id,army);if(!inserted.second)inserted.first->second=nullptr;}
        if (IsConquestScenarioArmyMovementBlocked(army,area->id) || IsLowHealth(army,0.25f)) continue;
        const int remaining=Strength(area)-ArmyPower(army);
        if (RequiredDefense(country,area->id)>remaining && !army->HasCard(COMMANDER)) continue;
        units.push_back(army);
    }
    units.erase(std::remove_if(units.begin(),units.end(),[&](CArmy *army){const char *id=GetArmyInstanceId(army);return id&&live[id]!=army;}),units.end());
    std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){
        const char *x=GetArmyInstanceId(a),*y=GetArmyInstanceId(b);
        const bool committedA=x&&plan.assignments.count(x),committedB=y&&plan.assignments.count(y);
        if(committedA!=committedB)return committedA;
        if(ArmyPower(a)!=ArmyPower(b))return ArmyPower(a)>ArmyPower(b);
        const int aa=PlanningArmyArea(a),bb=PlanningArmyArea(b);
        return aa!=bb?aa<bb:g_Scene.GetArea(aa)->GetArmyIdx(a)<g_Scene.GetArea(bb)->GetArmyIdx(b);
    });
    if(units.size()>MaxPlanners)units.resize(MaxPlanners);
    for(auto it=roads.begin();it!=roads.end();) {
        if(std::find(units.begin(),units.end(),it->first)==units.end())it=roads.erase(it);else ++it;
    }
    auto goals=CollectCampaignGoals(country);
    auto existing=std::find_if(goals.begin(),goals.end(),[&](const CampaignGoal &g){return g.id==plan.goal;});
    bool invalid=existing==goals.end() || (existing!=goals.end()&&CampaignGoalDone(country,*existing));
    if(existing!=goals.end()&&CampaignGoalDone(country,*existing)&&plan.phase!=CampaignPhase::Complete){plan.phase=CampaignPhase::Complete;Log(plan,"goal_completed");}
    Choice chosen;
    if(!invalid)chosen=Evaluate(country,*existing,units);
    if(newRound||invalid||plan.stalls>=2) {
        Choice best=chosen;
        for(const auto &goal:goals) { auto candidate=Evaluate(country,goal,units); if(candidate.time<best.time)best=std::move(candidate); }
        // Switching must pay for another concentration of forces; tactical opportunities cannot steal the army.
        if(invalid||chosen.time==Unreachable||best.time+200<chosen.time||plan.stalls>=3)chosen=std::move(best);
    }
    if(chosen.time==Unreachable) {
        // Out-of-horizon targets are not declared impossible; ordinary legal local actions remain available.
        plan.assignments.clear();plan.reserveMoney=plan.reserveIndustry=0;plan.production=-1;plan.reviewed=Round();activeGoal=CampaignGoal{};return;
    }
    if(plan.goal!=chosen.goal.id) {
        const std::string extensions=plan.extensions;
        plan=CampaignState{};plan.extensions=extensions;plan.goal=chosen.goal.id;plan.enemy=chosen.goal.enemy;
        plan.started=plan.lastProgress=Round();plan.eta=Round()+(chosen.time+99)/100;plan.due=Round()+std::min(Horizon,(chosen.time+99)/100)+2;Log(plan,"selected");
    }
    activeGoal=chosen.goal;
    int finalTarget=chosen.target;
    // Continue a still-needed endpoint unless it is no longer reachable by any usable participant.
    if(std::find(chosen.targets.begin(),chosen.targets.end(),plan.destination)!=chosen.targets.end()) {
        for(CArmy *army:units)if(Routes(army).nodes[plan.destination].time<Unreachable){finalTarget=plan.destination;break;}
    }
    plan.destination=finalTarget;
    int target=finalTarget,bestRoad=Unreachable;
    for(CArmy *army:units) if(finalTarget>=0) {
        const auto &route=Routes(army).nodes[finalTarget];
        if(route.time<bestRoad){bestRoad=route.time;target=route.barrier>=0?route.barrier:finalTarget;}
    }
    const bool newTarget=target!=plan.target;
    if(newTarget) {
        if(plan.target>=0) { CArea *old=g_Scene.GetArea(plan.target); if(old&&old->country==country)++plan.completed; }
        plan.target=target;plan.assignments.clear();plan.observedDistance=plan.observedEnemy=-1;plan.observedReady=0;
        plan.lastProgress=Round();plan.due=Round()+std::max(2,std::min(Horizon,(bestRoad+99)/100))+2;plan.stalls=0;
        Log(plan,"stage_target");
    }
    plan.objectives=chosen.targets;
    CArea *objective=target>=0?g_Scene.GetArea(target):nullptr;
    plan.required=objective?std::max(120,Strength(objective)*5/4+FutureEnemyPower(country,target)/3):0;
    plan.assigned=0;
    std::map<int,int> departing;
    for(auto it=plan.assignments.begin();it!=plan.assignments.end();) {
        auto found=live.find(it->first);
        if(found==live.end()||it->second.target!=target||std::find(units.begin(),units.end(),found->second)==units.end()||
            Routes(found->second).nodes[target].time==Unreachable){it=plan.assignments.erase(it);continue;}
        CArmy *army=found->second;int source=PlanningArmyArea(army),power=ArmyPower(army);
        if(Strength(g_Scene.GetArea(source))-departing[source]-power<RequiredDefense(country,source)) {it=plan.assignments.erase(it);continue;}
        departing[source]+=power;plan.assigned+=power;++it;
    }
    if(objective) {
        std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){return Routes(a).nodes[target].time<Routes(b).nodes[target].time;});
        bool capturer=false;
        for(const auto &a:plan.assignments)if(live.count(a.first)&&live[a.first]->basicAbilities->canOccupy)capturer=true;
        for(CArmy *army:units) {
            const auto &route=Routes(army).nodes[target];
            if(route.time==Unreachable)continue;
            const std::string id=Identity(army);if(id.empty()||plan.assignments.count(id))continue;
            if(plan.assigned>=plan.required && (capturer||!army->basicAbilities->canOccupy))continue;
            const int source=PlanningArmyArea(army),power=ArmyPower(army);
            if(Strength(g_Scene.GetArea(source))-departing[source]-power<RequiredDefense(country,source))continue;
            CampaignAssignment order;order.target=target;order.arrival=Round()+(route.time+99)/100;
            order.role=IsRemote(army)?CampaignRole::Fire:army->basicAbilities->canOccupy?CampaignRole::Capture:CampaignRole::Screen;
            plan.assignments[id]=order;live[id]=army;plan.assigned+=power;departing[source]+=power;
            capturer|=army->basicAbilities->canOccupy;
        }
    }
    int distance=0,ready=0;
    for(const auto &a:plan.assignments) {
        CArmy *army=live[a.first];const auto &route=Routes(army).nodes[target];distance+=route.time;
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army));
        if(objective&&(PlanningAttackReach(country,army,source,objective)||g_Scene.CheckAdjacent(source->id,target)))ready+=ArmyPower(army);
    }
    const int enemy=Strength(objective);
    const int remaining=static_cast<int>(chosen.targets.size());
    int resources=0;
    for(const auto &resource:activeGoal.resources)resources=static_cast<int>(std::min(100000000LL,resources+static_cast<long long>(std::max(0,resource.second-GameplayResourceStock(country,resource.first)))));
    const bool progress=(plan.observedRemaining>=0&&remaining<plan.observedRemaining)||
        (plan.observedDistance>=0&&distance<plan.observedDistance)||
        (plan.observedEnemy>=0&&enemy<plan.observedEnemy)||ready>plan.observedReady||
        (plan.observedResources>=0&&resources<plan.observedResources)||
        (newRound&&target<0&&activeGoal.earliest>Gameplay::runtime.completedRounds);
    if(progress){plan.lastProgress=Round();plan.stalls=0;}
    else if(newRound&&Round()>plan.due&&Round()>plan.lastProgress+1)++plan.stalls;
    plan.observedRemaining=remaining;plan.observedDistance=distance;plan.observedEnemy=enemy;plan.observedReady=ready;
    plan.observedResources=resources;
    CampaignPhase phase=target<0?CampaignPhase::Hold:ready>=plan.required?CampaignPhase::Breakthrough:
        ready>0?CampaignPhase::Assemble:plan.completed>0?CampaignPhase::Exploit:CampaignPhase::Approach;
    if(phase!=plan.phase){plan.phase=phase;Log(plan,"phase");}
    if(plan.stalls==2&&newRound){plan.assignments.clear();++plan.repairs;roads.clear();Log(plan,"repair");}
    plan.production=-1;plan.reserveMoney=plan.reserveIndustry=0;
    int supplyDistance=Unreachable;
    std::map<int,int> supplyRoutes;
    if(objective&&plan.assigned<plan.required) {
        using Node=std::pair<int,int>;std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        pending.emplace(0,target);supplyRoutes[target]=0;
        while(!pending.empty()) {
            const auto node=pending.top();pending.pop();if(supplyRoutes[node.second]!=node.first)continue;
            for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                CArea *area=g_Scene.GetArea(next);if(!area||!area->info.enable||area->country!=country||area->info.sea!=objective->info.sea)continue;
                int cost=node.first+GetAreaTransitionMovementCost(next,node.second);
                auto old=supplyRoutes.find(next);if(cost>Horizon*99||(old!=supplyRoutes.end()&&old->second<=cost))continue;
                supplyRoutes[next]=cost;pending.emplace(cost,next);
            }
        }
    }
    if(plan.assigned<plan.required)for(int id:country->areaIdList){
        CArea *area=g_Scene.GetArea(id);if(!area||!area->info.enable)continue;
        auto supply=supplyRoutes.find(id);if(supply==supplyRoutes.end())continue;
        for(CARD_ID cardId:CObjectDef::Instance()->GetCardIdsForCountry(country->name)){
            CardDef *card=CObjectDef::Instance()->GetCardDef(cardId,country);
            if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD)||!country->CheckCardTargetArea(card,id))continue;
            ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
            if(!ability||ability->movement<=0)continue;
            int distanceToFront=100+(supply->second+ability->movement-1)/ability->movement*100;
            if(distanceToFront<supplyDistance){supplyDistance=distanceToFront;plan.production=id;plan.reserveMoney=country->GetCardPrice(card);plan.reserveIndustry=country->GetCardIndustry(card);}
        }
    }
    plan.eta=Round()+(chosen.time+99)/100;plan.reviewed=Round();
    if(newRound)Log(plan,"review");
}

bool CampaignAllows(CArmy *army,int target) {
    if(!owner||army->country!=owner)return true;
    auto p=longCampaigns.find(owner->id);if(p==longCampaigns.end())return true;
    const char *id=GetArmyInstanceId(army);auto order=id?p->second.assignments.find(id):p->second.assignments.end();
    if(order==p->second.assignments.end())return true;
    if(target==order->second.target)return true;
    // Emergency self-preservation remains available through the tactical layer.
    CArea *area=g_Scene.GetArea(target);
    return area&&area->country==owner&&DefenseNeed(owner,target)>0;
}
int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(owner->id);if(p==longCampaigns.end())return 0;
    const char *id=GetArmyInstanceId(army);auto a=id?p->second.assignments.find(id):p->second.assignments.end();
    if(a==p->second.assignments.end()||a->second.target!=target)return 0;
    CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(target);
    if(!source||!objective)return 0;
    if(objective->armyCount>0) {
        CArmy *defender=objective->GetArmy(0);
        const auto hit=ForecastCombat(source,source,army,objective,defender,army->hp,defender->hp);
        if(hit.deathChance>0.10)return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counterRisk>0&&hit.killChance<0.90)return 0;
    }
    return a->second.role==CampaignRole::Fire?1500:1200;
}
bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner)return false;
    auto p=longCampaigns.find(owner->id);if(p==longCampaigns.end())return false;
    const char *id=GetArmyInstanceId(army);auto a=id?p->second.assignments.find(id):p->second.assignments.end();
    if(a==p->second.assignments.end())return false;
    if(a->second.role==CampaignRole::Fire) {
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(a->second.target);
        if(source&&objective&&objective->armyCount>0&&PlanningAttackReach(owner,army,source,objective))return false;
    }
    const auto &route=Routes(army).nodes[a->second.target];target=route.step;
    bonus=1000;return target>=0;
}
int CampaignRecruitmentNeed(CCountry *country,int area) {
    auto p=longCampaigns.find(country->id);return p!=longCampaigns.end()&&p->second.production==area?std::max(0,p->second.required-p->second.assigned):0;
}
int CampaignCardValue(CCountry *country,CArea *area,CardDef *card) {
    auto p=longCampaigns.find(country->id);if(p==longCampaigns.end()||owner!=country)return 0;
    if((card->type==ARMY_TYPE_CARD||card->type==NAVY_TYPE_CARD)&&area&&CampaignRecruitmentNeed(country,area->id)>0)return 500;
    const int left=std::max(0,p->second.eta-Round());
    if(area&&IsGameplayBuildingCard(card)) {
        const auto building=Gameplay::BuildingForCard(card);
        if(building&&activeGoal.resources.count(building->resource)&&GameplayResourceStock(country,building->resource)<activeGoal.resources.at(building->resource))return 600;
    }
    if(card->id==RESEARCH_CARD&&activeGoal.resources.count("tech")&&country->tech<activeGoal.resources.at("tech"))return 600;
    if(card->id==RESEARCH_CARD||card->id==CITY_CARD||card->id==INDUSTRY_CARD||IsGameplayBuildingCard(card))return left<=3?-1200:0;
    return 0;
}
bool CampaignPriorityPurchase(CCountry *country,CardDef *card,int area) {
    return card&&(card->type==ARMY_TYPE_CARD||card->type==NAVY_TYPE_CARD)&&CampaignRecruitmentNeed(country,area)>0;
}
bool CampaignBudgetAllows(CCountry *country,CardDef *card,int area) {
    auto p=longCampaigns.find(country->id);if(p==longCampaigns.end()||owner!=country)return true;
    if(CampaignPriorityPurchase(country,card,area)||HasDefenseEmergency(country))return true;
    if(area>=0&&area==p->second.target)return true;
    int money=country->GetCardPrice(card),industry=country->GetCardIndustry(card);
    for(const auto &resource:activeGoal.resources){
        if(resource.first=="money"&&country->money-money<resource.second)return false;
        if(resource.first=="industry"&&country->industry-industry<resource.second)return false;
    }
    return country->money-money>=p->second.reserveMoney&&country->industry-industry>=p->second.reserveIndustry;
}
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaignGoals.cpp", before: &[], after: r########"#include "easytech.h"
#include "AICampaign.h"
#include "AIGoals.h"
#include "AIStrategy.h"
#include "../GameplayRulesInternal.h"
#include "../BattleVictoryConditions.h"
#include "../DiplomacySystem.h"
#include <algorithm>
#include <set>
#include <sstream>

namespace AIStrategy {
namespace {
int Round() { return g_GameManager.currentTurnNumMinusOne + 1; }
void Merge(CCountry *country, CampaignGoal &goal, const Gameplay::Condition &condition) {
    auto state = Gameplay::runtime.goals.find("victory:" + condition.id);
    if (state != Gameplay::runtime.goals.end()) {
        auto &areas = condition.kind == "holdAreas" ? goal.holdAreas : goal.areas;
        areas.insert(areas.end(), state->second.areas.begin(), state->second.areas.end());
    }
    goal.armies.insert(goal.armies.end(), condition.armies.begin(), condition.armies.end());
    std::string chosen; int best = 1000000;
    for (const auto &resource : condition.resources) {
        int missing = std::max(0, resource.second - GameplayResourceStock(country, resource.first));
        int turns = missing ? (missing + std::max(1, GameplayCountryIncome(country, resource.first)) - 1) / std::max(1, GameplayCountryIncome(country, resource.first)) : 0;
        if (turns < best) { best = turns; chosen = resource.first; }
    }
    for (const auto &resource : condition.resources) if (condition.resourceMatch == "all" || resource.first == chosen)
        goal.resources[resource.first] = std::max(goal.resources[resource.first], resource.second);
    if (condition.kind == "holdAreas") { goal.hold = true; goal.earliest = std::max(goal.earliest, condition.turns); }
    else if (condition.turns > 0) goal.deadline = goal.deadline ? std::min(goal.deadline, condition.turns) : condition.turns;
}
bool Alive(const std::string &id) {
    for (int i = 0; i < g_Scene.GetNumAreas(); ++i) {
        CArea *a = g_Scene.GetArea(i);
        if (!a) continue;
        auto matches = [&](CArmy *army) { const char *key = army ? GetArmyInstanceId(army) : nullptr; return army && army->hp > 0 && key && id == key; };
        if (matches(a->armyDrafting) || matches(a->armyMovingIn) || matches(a->armyMovingToFront)) return true;
        for (int j = 0; j < a->armyCount; ++j) if (matches(a->GetArmy(j))) return true;
    }
    return false;
}
}

std::vector<CampaignGoal> CollectCampaignGoals(CCountry *country) {
    std::vector<CampaignGoal> result;
    CCountry *player = GameplayObjectivePlayer(&g_GameManager);
    const auto scenario = Gameplay::CurrentScenario();
    bool conquestRequired = true;
    if (country == player && scenario && HasGameplayVictoryRules()) {
        const auto &group = scenario->victory;
        conquestRequired = false;
        CampaignGoal combined; combined.id = "scenario:all";
        combined.earliest = group.turnMode == "minimum" ? group.turns : 0;
        combined.deadline = group.turnMode != "minimum" ? group.turns : 0;
        for (const auto &condition : group.conditions) {
            auto state = Gameplay::runtime.goals.find("victory:" + condition.id);
            if (state == Gameplay::runtime.goals.end() || state->second.failed) continue;
            if (condition.kind == "eliminateEnemies") { conquestRequired = true; continue; }
            if (group.mode == "all") { Merge(country, combined, condition); continue; }
            CampaignGoal goal; goal.id = "scenario:" + condition.id;
            goal.earliest = combined.earliest; goal.deadline = combined.deadline;
            Merge(country, goal, condition);
            if (condition.kind == "resources" && condition.resourceMatch != "all") {
                for (const auto &resource : goal.resources) {
                    auto choice = goal; choice.id += ":" + resource.first;
                    choice.resources.clear(); choice.resources.insert(resource); result.push_back(choice);
                }
            } else result.push_back(goal);
        }
        if (group.mode == "all") result.push_back(combined);
    } else if (country == BattleObjectivePlayer(&g_GameManager) && !HasGameplayVictoryRules()) {
        CampaignGoal goal; goal.id = "battle";
        CollectBattleAiObjectives(goal.areas, goal.armies);
        goal.deadline = g_GameManager.victoryTurn;
        if (!goal.areas.empty() || !goal.armies.empty()) { result.push_back(goal); conquestRequired = false; }
    } else if (player && scenario && HasGameplayVictoryRules() && CanCountryInitiateAttack(country, player, IsDiplomacyAiControlled(country))) {
        // Losing a hold target is an immediate failure, even in an any-condition group.
        for (const auto &condition : scenario->victory.conditions) if (condition.kind == "holdAreas") {
            auto state = Gameplay::runtime.goals.find("victory:" + condition.id);
            if (state == Gameplay::runtime.goals.end() || state->second.failed) continue;
            for (int area : state->second.areas) {
                std::ostringstream key; key << "deny:" << condition.id << ':' << area;
                CampaignGoal goal; goal.id = key.str();
                goal.areas.push_back(area); goal.deny = true; result.push_back(goal);
            }
        }
    }
    if (conquestRequired) for (CCountry *enemy : g_GameManager.allCountry) {
        if (!enemy || enemy == country || enemy->defeated || enemy->IsConquested() ||
            !CanCountryInitiateAttack(country, enemy, IsDiplomacyAiControlled(country))) continue;
        CampaignGoal goal; goal.id = std::string("country:") + enemy->id; goal.enemy = enemy->id;
        result.push_back(goal);
    }
    result.erase(std::remove_if(result.begin(), result.end(), [](const CampaignGoal &g) {
        return g.deadline > 0 && Round() > g.deadline;
    }), result.end());
    return result;
}

std::vector<int> CampaignGoalTargets(CCountry *country, const CampaignGoal &goal) {
    std::set<int> ids;
    CCountry *enemy = goal.enemy.empty() ? nullptr : g_GameManager.FindCountry(goal.enemy.c_str());
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable) continue;
        bool wanted = std::find(goal.areas.begin(), goal.areas.end(), id) != goal.areas.end() && area->country != country;
        if (enemy && area->country == enemy) {
            wanted |= enemy->defeatType == ARMY ? area->armyCount > 0 : IsDefeatRelevantArea(enemy, area);
        }
        for (int index = 0; index < area->armyCount; ++index) {
            const char *key = GetArmyInstanceId(area->GetArmy(index));
            if (key && std::find(goal.armies.begin(), goal.armies.end(), key) != goal.armies.end()) wanted = true;
        }
        if (wanted && area->country != country && !IsFriendly(country, area) &&
            CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country))) ids.insert(id);
    }
    return {ids.begin(), ids.end()};
}
bool CampaignGoalDone(CCountry *country, const CampaignGoal &goal) {
    if (!goal.enemy.empty()) {
        CCountry *enemy = g_GameManager.FindCountry(goal.enemy.c_str());
        return !enemy || enemy->defeated || enemy->IsConquested();
    }
    if (goal.earliest > Gameplay::runtime.completedRounds) return false;
    for (int id : goal.areas) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) return false;
    }
    for (int id : goal.holdAreas) { CArea *area = g_Scene.GetArea(id); if (!area || !area->country || (area->country != country && !AreDiplomaticAllies(area->country, country))) return false; }
    for (const auto &id : goal.armies) if (Alive(id)) return false;
    for (const auto &resource : goal.resources) if (GameplayResourceStock(country, resource.first) < resource.second) return false;
    return true;
}
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaignSave.cpp", before: &[], after: r########"#include "easytech.h"
#include "AICampaign.h"
#include "../GameSaveValidation.h"
#include "../GameplayRulesInternal.h"
#include "../NativeLog.h"
#include <algorithm>
#include <cstring>
#include <set>
#include <climits>

namespace AIStrategy {
namespace {
const char Magic[8]={'W','C','2','C','M','P','0','1'};
constexpr unsigned int Limit=4*1024*1024;
unsigned int Number(const unsigned char *p){return unsigned(p[0])|(unsigned(p[1])<<8)|(unsigned(p[2])<<16)|(unsigned(p[3])<<24);}
void Put(unsigned char *p,unsigned int n){for(int i=0;i<4;++i)p[i]=static_cast<unsigned char>(n>>(i*8));}
unsigned int Sum(const std::string &s){unsigned int h=2166136261u;for(unsigned char c:s)h=(h^c)*16777619u;return h;}
bool Integer(TiXmlElement *e,const char *key,int &n,int lo,int hi){
    const char *text=e->Attribute(key);if(!text||!*text)return false;
    bool minus=*text=='-';if(minus)++text;if(!*text)return false;
    long long value=0;for(;*text;++text){if(*text<'0'||*text>'9'||value>2147483647LL)return false;value=value*10+*text-'0';}
    if(minus)value=-value;if(value<lo||value>hi)return false;n=static_cast<int>(value);return true;
}
bool Text(TiXmlElement *e,const char *key,std::string &s,int max,bool empty=false){const char *v=e->Attribute(key);if(!v||(!empty&&!*v)||std::strlen(v)>static_cast<size_t>(max))return false;s=v;return true;}
bool Invalid(){WriteNativeLog("SaveGame","long campaign extension invalid; original retained");return false;}
void Remove(TiXmlElement *e,const char *name){while(auto child=e->FirstChildElement(name))e->RemoveChild(child);}
}

bool WriteLongCampaigns(ecFile *file){
    if(longCampaigns.empty())return true;
    TiXmlDocument doc;auto root=new TiXmlElement("campaigns");doc.LinkEndChild(root);
    root->SetAttribute("version",1);root->SetAttribute("map",g_GameManager.mapId);
    root->SetAttribute("round",g_GameManager.currentTurnNumMinusOne+1);root->SetAttribute("scenario",g_GameManager.battleFileName);
    for(const auto &entry:longCampaigns){
        CCountry *country=g_GameManager.FindCountry(entry.first.c_str());if(!country||country->defeated||entry.second.goal.empty())continue;
        const auto &p=entry.second;
        TiXmlDocument prior;if(!p.extensions.empty())prior.Parse(p.extensions.c_str(),nullptr,TIXML_ENCODING_UTF8);
        auto old=prior.FirstChildElement("country");auto e=old?static_cast<TiXmlElement *>(old->Clone()):new TiXmlElement("country");
        root->LinkEndChild(e);Remove(e,"objective");Remove(e,"assignment");
        e->SetAttribute("id",entry.first.c_str());e->SetAttribute("goal",p.goal.c_str());e->SetAttribute("enemy",p.enemy.c_str());
        e->SetAttribute("phase",static_cast<int>(p.phase));
#define FIELD(name) e->SetAttribute(#name,p.name)
        FIELD(started);FIELD(reviewed);FIELD(lastProgress);FIELD(due);FIELD(eta);FIELD(target);FIELD(stalls);FIELD(repairs);FIELD(completed);
        FIELD(avoidTarget);FIELD(avoidUntil);
        FIELD(destination);
        FIELD(observedRemaining);FIELD(observedDistance);FIELD(observedEnemy);FIELD(observedReady);
        FIELD(observedResources);
        FIELD(required);FIELD(assigned);FIELD(production);FIELD(reserveMoney);FIELD(reserveIndustry);
#undef FIELD
        for(int id:p.objectives){auto a=new TiXmlElement("objective");a->SetAttribute("area",id);e->LinkEndChild(a);}
        std::map<std::string,std::pair<int,int>> live;
        for(int id:country->areaIdList){CArea *area=g_Scene.GetArea(id);if(!area)continue;
            int index=0;
            auto add=[&](CArmy *army){
                if(!army||!army->basicAbilities||index>=AREA_RENDER_ARMY_LIMIT)return;
                const int saved=index++;const char *key=GetArmyInstanceId(army);
                if(key&&army->hp>0)live.emplace(key,std::make_pair(id,saved));
            };
            add(area->armyDrafting);add(area->armyMovingIn);add(area->armyMovingToFront);
            for(CArmy *army:area->army)add(army);
        }
        for(const auto &order:p.assignments){if(!live.count(order.first))continue;
            auto a=new TiXmlElement("assignment");a->SetAttribute("unit",order.first.c_str());a->SetAttribute("target",order.second.target);
            a->SetAttribute("source",live.at(order.first).first);a->SetAttribute("index",live.at(order.first).second);
            a->SetAttribute("arrival",order.second.arrival);a->SetAttribute("role",static_cast<int>(order.second.role));e->LinkEndChild(a);
        }
    }
    const std::string data=Gameplay::XmlString(root,Limit);if(data.empty()||data.size()>Limit)return Invalid();
    unsigned char footer[16]{};Put(footer,data.size());Put(footer+4,Sum(data));std::memcpy(footer+8,Magic,8);
    return file&&file->Write(data.data(),data.size())&&file->Write(footer,16);
}

bool ReadLongCampaigns(ecFile *file,const GameSave::Core &core,LongCampaigns &plans){
    plans.clear();if(!file)return false;
    const long position=file->GetCurPos();struct Restore{ecFile *file;long position;~Restore(){file->Seek(position,SEEK_SET);}} restore{file,position};
    long end=file->GetSize();unsigned char footer[16]{};
    if(end>=80){unsigned char tag[8]{};if(!file->Seek(end-80,SEEK_SET)||!file->Read(tag,8))return Invalid();if(!std::memcmp(tag,"WC2MAPV1",8))end-=80;}
    for(const char *tag:{"WC2RUL01","WC2AIPL1"}){
        if(end<16)return true;if(!file->Seek(end-16,SEEK_SET)||!file->Read(footer,16))return Invalid();
        if(!std::memcmp(footer+8,tag,8)){unsigned int size=Number(footer);if(size>static_cast<unsigned long>(end-16))return Invalid();end-=16+size;}
    }
    if(end<16)return true;if(!file->Seek(end-16,SEEK_SET)||!file->Read(footer,16))return Invalid();
    if(std::memcmp(footer+8,Magic,8))return true;
    unsigned int size=Number(footer);
    const unsigned long long coreBytes=sizeof(SaveHeader)+core.countries.size()*sizeof(SaveCountryInfo)+core.areas.size()*sizeof(SaveAreaInfo);
    if(!size||size>Limit||size>static_cast<unsigned long>(end-16)||static_cast<unsigned long long>(end-16-size)<coreBytes)return Invalid();
    std::string data(size,'\0');if(!file->Seek(end-16-size,SEEK_SET)||!file->Read(&data[0],size)||Sum(data)!=Number(footer+4)||!Gameplay::SafeXml(data))return Invalid();
    TiXmlDocument doc;doc.Parse(data.c_str(),nullptr,TIXML_ENCODING_UTF8);auto root=doc.FirstChildElement("campaigns");
    int version,map,round;std::string scenario;
    if(doc.error||!root||!Integer(root,"version",version,1,1)||!Integer(root,"map",map,1,INT_MAX)||map!=core.header.mapId||
        !Integer(root,"round",round,1,INT_MAX-32)||round!=core.header.currentTurnNumMinusOne+1||!Text(root,"scenario",scenario,128)||scenario!=core.header.battleFileName)return Invalid();
    std::set<std::string> countries,assigned;std::set<int> areas;
    std::map<int,const SaveAreaInfo *> savedAreas;
    std::set<std::pair<int,int>> assignedSlots;
    for(const auto &c:core.countries)countries.insert(c.id);for(const auto &a:core.areas){areas.insert(a.id);savedAreas[a.id]=&a;}
    LongCampaigns restored;
    for(auto e=root->FirstChildElement("country");e;e=e->NextSiblingElement("country")){
        CampaignState p;std::string id;int phase;
        if(!Text(e,"id",id,64)||!countries.count(id)||restored.count(id)||!Text(e,"goal",p.goal,512)||!Text(e,"enemy",p.enemy,64,true)||
            (!p.enemy.empty()&&!countries.count(p.enemy))||!Integer(e,"phase",phase,0,static_cast<int>(CampaignPhase::Complete)))return Invalid();
        p.phase=static_cast<CampaignPhase>(phase);
#define FIELD(name,lo,hi) if(!Integer(e,#name,p.name,lo,hi))return Invalid()
        FIELD(started,0,round);FIELD(reviewed,-1,round);FIELD(lastProgress,0,round);FIELD(due,0,round+32);FIELD(eta,0,INT_MAX);
        FIELD(target,-1,32766);FIELD(stalls,0,1000000);FIELD(repairs,0,1000000);FIELD(completed,0,1000000);
        FIELD(avoidTarget,-1,32766);FIELD(avoidUntil,0,round+32);
        FIELD(destination,-1,32766);
        FIELD(observedRemaining,-1,65534);FIELD(observedDistance,-1,100000000);FIELD(observedEnemy,-1,10000000);FIELD(observedReady,0,100000000);
        FIELD(observedResources,-1,100000000);
        FIELD(required,0,20000000);FIELD(assigned,0,100000000);FIELD(production,-1,32766);FIELD(reserveMoney,0,10000000);FIELD(reserveIndustry,0,10000000);
#undef FIELD
        if((p.target>=0&&!areas.count(p.target))||(p.destination>=0&&!areas.count(p.destination))||
            (p.avoidTarget>=0&&!areas.count(p.avoidTarget))||(p.production>=0&&!areas.count(p.production)))return Invalid();
        std::set<int> unique;
        for(auto a=e->FirstChildElement("objective");a;a=a->NextSiblingElement("objective")){int id;if(!Integer(a,"area",id,0,32766)||!areas.count(id)||!unique.insert(id).second)return Invalid();p.objectives.push_back(id);}
        for(auto a=e->FirstChildElement("assignment");a;a=a->NextSiblingElement("assignment")){
            std::string unit;CampaignAssignment order;int role,source,index;
            if(!Text(a,"unit",unit,64)||!assigned.insert(unit).second||!Integer(a,"target",order.target,0,32766)||!areas.count(order.target)||
                !Integer(a,"arrival",order.arrival,0,round+32)||!Integer(a,"role",role,0,2)||p.assignments.size()>=48)return Invalid();
            if(!Integer(a,"source",source,0,32766)||!savedAreas.count(source)||!Integer(a,"index",index,0,AREA_RENDER_ARMY_LIMIT-1)||
                index>=savedAreas[source]->armyCount||id!=core.countries[savedAreas[source]->countryIndex].id||
                !assignedSlots.emplace(source,index).second)return Invalid();
            order.role=static_cast<CampaignRole>(role);p.assignments.emplace(unit,order);
        }
        p.extensions=Gameplay::XmlString(e,Limit);restored.emplace(id,std::move(p));
    }
    plans=std::move(restored);return true;
}
bool ValidateLongCampaigns(ecFile *file){
    if(!file)return false;const long position=file->GetCurPos();GameSave::Core core;const char *error=nullptr;LongCampaigns plans;
    const bool ok=file->Seek(0,SEEK_SET)&&GameSave::ReadCore(*file,core,error)&&ReadLongCampaigns(file,core,plans);
    file->Seek(position,SEEK_SET);return ok;
}
}
"######## },
];
