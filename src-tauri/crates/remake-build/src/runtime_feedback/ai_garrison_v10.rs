use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"            if (!area || !area->info.enable || area->country != country) continue;
            if (campaignOnly && !CampaignPriorityPurchase(country, card, areaId)) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD || id == COMMANDER_CARD || id == CARRIER_CARD)) {
"########], after: r########"            if (!area || !area->info.enable || area->country != country) continue;
            if (campaignOnly && !CampaignPriorityPurchase(country, card, areaId) && DefenseNeed(country,areaId)<=0) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD || id == COMMANDER_CARD || id == CARRIER_CARD)) {
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r########"            value += CampaignCardValue(country, area, card);
            if (value > best) { best = value; SetCard(action, card, areaId); }
"########], after: r########"            value += CampaignCardValue(country, area, card);
            if(campaignOnly&&DefenseNeed(country,areaId)>0&&area->armyCount==0)value+=1200+DefensePriority(country,areaId);
            if (value > best) { best = value; SetCard(action, card, areaId); }
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"#include "AIOperations.h"
#include "AICampaign.h"
"########], after: r########"#include "AIOperations.h"
#include "AIGarrisonAllocation.h"
#include "AICampaign.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"std::map<CArmy *, Order> orders;
std::map<int, int> recruitment;
"########], after: r########"std::map<CArmy *, Order> orders;
std::map<CArmy *, Order> garrisons;
std::map<int, int> recruitment;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport() ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachEpoch = PlanningEpoch(); }
"########], after: r########"    CArmy *army = source->GetArmy(index);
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
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"    MAP_TIMING_SCOPE("ai-operations");
    planningCountry = country; orders.clear(); recruitment.clear(); opportunities.clear(); firstStrikes.clear();
    std::map<int, std::vector<Participant>> targets;
"########], after: r########"    MAP_TIMING_SCOPE("ai-operations");
    planningCountry = country; orders.clear(); garrisons.clear(); recruitment.clear(); opportunities.clear(); firstStrikes.clear();
    std::map<int, std::vector<Participant>> targets;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"    std::set<CArmy *> allocated;
    for (const auto &entry : deployments) {
        const auto operation = EvaluateDeployment(g_Scene.GetArea(entry.first), entry.second, allocated);
"########], after: r########"    std::set<CArmy *> allocated;
    std::vector<GarrisonShare> sites;
    std::vector<GarrisonUnit> units;
    std::vector<CArmy *> identities;
    std::vector<GarrisonEdge> edges;
    std::map<CArmy *,int> unitIndices;
    std::map<std::pair<int,int>,Participant> approaches;
    for(const auto &entry:deployments) {
        CArea *area=g_Scene.GetArea(entry.first);
        if(!area||area->country!=country||RequiredDefense(country,area->id)<=0)continue;
        int site=static_cast<int>(sites.size());
        GarrisonShare share(area->id,RequiredDefense(country,area->id),std::max(80,GarrisonSiteValue(country,area))+DefensePriority(country,area->id));
        share.quota=share.need;
        share.freeSlots=std::max(0,GetAreaUnitCapacity(area->id)-GetAreaOccupiedUnitCount(area));
        sites.push_back(share);
        for(const auto &candidate:entry.second) {
            CArmy *army=candidate.army;
            if(army->HasCard(COMMANDER)||IsRemote(army)||army->IsTransport())continue;
            const bool stationed=candidate.source->id==area->id;
            if(!stationed&&(!AreaHasUnitSpace(area)||candidate.round>=DefenseDeadline(country,area->id)))continue;
            auto inserted=unitIndices.emplace(army,static_cast<int>(units.size()));
            const int unit=inserted.first->second;
            if(inserted.second){units.push_back({ArmyPower(army),candidate.source->id});identities.push_back(army);}
            const int cost=stationed?0:60+candidate.round*150+(IsHighValue(army)?120:0);
            edges.push_back({unit,site,cost});approaches[{unit,site}]=candidate;
        }
    }
    const auto assignments=AssignGarrisonUnits(sites,units,edges);
    for(size_t i=0;i<assignments.size();++i)if(assignments[i]>=0) {
        const int site=assignments[i];const auto &unit=approaches.at({static_cast<int>(i),site});
        Order order;order.target=sites[site].id;order.step=unit.step;order.turns=unit.round+1;order.defense=true;
        order.bonus=std::min(12000,2000+sites[site].weight);
        garrisons[unit.army]=order;orders[unit.army]=order;allocated.insert(unit.army);
    }
    for (const auto &entry : deployments) {
        if(g_Scene.GetArea(entry.first)->country==country)continue;
        const auto operation = EvaluateDeployment(g_Scene.GetArea(entry.first), entry.second, allocated);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r########"}
int OperationAttackValue(CArmy *army, int target) {
"########], after: r########"}
bool GarrisonReserved(CArmy *army) { return garrisons.count(army)!=0; }
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
bool ChooseGarrisonMove(CCountry *country,int &source,int &index,int &target) {
    int best=0;
    for(const auto &entry:garrisons) {
        CArmy *army=entry.first;const auto &order=entry.second;
        const int from=PlanningArmyArea(army);if(from<0||order.step<0||!army->active||army->movement<=0)continue;
        CArea *area=g_Scene.GetArea(from),*next=g_Scene.GetArea(order.step);
        if(!area||area->country!=country||!next)continue;
        const int slot=area->GetArmyIdx(army);if(!g_Scene.CheckMoveable(from,order.step,slot))continue;
        const int value=ConstrainMoveValue(area,next,army,order.bonus);
        if(value>best){best=value;source=from;index=slot;target=order.step;}
    }
    return best>0;
}
int OperationAttackValue(CArmy *army, int target) {
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.h", before: &[r########"void BeginOperations(CCountry *country);
int OperationAttackValue(CArmy *army, int target);
"########], after: r########"void BeginOperations(CCountry *country);
bool GarrisonReserved(CArmy *army);
bool GarrisonTransfer(CArmy *army, int target);
bool ChooseGarrisonMove(CCountry *country, int &source, int &index, int &target);
int OperationAttackValue(CArmy *army, int target);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"#include "AIPlans.h"
#include "AICampaign.h"
"########], after: r########"#include "AIPlans.h"
#include "AIGarrisonAllocation.h"
#include "AICampaign.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"    for (int id : PlanningChangedAreas()) PlanningThreatChanged(id);
    for (int id : country->areaIdList) {
"########], after: r########"    for (int id : PlanningChangedAreas()) PlanningThreatChanged(id);
    const auto previousRequirements=defenseRequirements;
    for (int id : country->areaIdList) {
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"        return !target || !target->info.enable || plan.expires < Round() ||
               (plan.kind == 0 ? target->country != country || !threats[plan.area].capture : !OffensiveObjective(country, target));
    }), plans.end());
    for (int id : country->areaIdList) {
"########], after: r########"        return !target || !target->info.enable || plan.expires < Round() ||
               (plan.kind == 0 ? target->country != country : !OffensiveObjective(country, target));
    }), plans.end());
    std::vector<int> guardPowers;
    int availablePower=0;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);if(!area||area->country!=country||!area->info.enable)continue;
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||army->hp<=0||army->HasCard(COMMANDER)||IsRemote(army)||army->IsTransport())continue;
            const int power=ArmyPower(army);guardPowers.push_back(power);availablePower=AddPower(availablePower,power);
        }
    }
    std::sort(guardPowers.begin(),guardPowers.end());
    const int ordinary=guardPowers.empty()?120:std::max(1,guardPowers[guardPowers.size()/3]);
    std::vector<GarrisonShare> shares;
    int quietDemand=0,urgentDemand=0;
    for (int id : country->areaIdList) {
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"        const int importance = Importance(country, area);
        if (!threat.capture || importance < 80) continue;
        const int required = ExpectedEnemyPower(country, id);
        defenseNeeds[id] = std::max(0, required - AreaStrength(area));
"########], after: r########"        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        if (!valuable && (!threat.capture || importance < 80)) continue;
        const int floor=valuable?ordinary:0;
        const int required=std::max(floor,threat.capture?ExpectedEnemyPower(country,id):
            threat.nextCapture?std::min(FutureEnemyPower(country,id),ordinary*2):0);
        if(threat.capture)urgentDemand=AddPower(urgentDemand,required);else quietDemand=AddPower(quietDemand,required);
        const int weight=std::max(80,GarrisonSiteValue(country,area))+std::min(2000,importance)+(threat.capture?1200:threat.nextCapture?500:0);
        shares.emplace_back(id,required,weight);
    }
    // Keep mobile offensive forces where possible; existing ordinary units provide the guard pool.
    // A unit is indivisible: the operation allocator will cover sites first, then fill these shares.
    const int budget=std::min(availablePower,AddPower(urgentDemand,std::min(quietDemand,std::max(ordinary,availablePower/2))));
    ApportionGarrisons(shares,budget);
    for(const auto &share:shares) {
        const int id=share.id;
        CArea *area=g_Scene.GetArea(id);
        // A positive demand remains recruitable even when there are no ordinary units at all.
        const int required=availablePower>0?share.quota:std::min(ordinary,share.need);
        const int importance=std::max(Importance(country,area),GarrisonSiteValue(country,area));
        defenseNeeds[id] = std::max(0, required - AreaStrength(area));
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"    }
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
"########], after: r########"    }
    for(int id:country->areaIdList)if(previousRequirements[id]!=defenseRequirements[id])PlanningThreatChanged(id);
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return threats[id].capture ? 1 : threats[id].nextCapture ? 2 : 0;
}
"########], after: r########"    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return threats[id].capture ? 1 : threats[id].nextCapture ? 2 : defenseRequirements[id]>0?16:0;
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    if (country != planningCountry || !area || area->country != country || !threats[area->id].capture) return 0;
    const int required = defenseRequirements[area->id];
"########], after: r########"int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    if (country != planningCountry || !area || area->country != country) return 0;
    const int required = defenseRequirements[area->id];
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseRequirements.size()) ? defenseRequirements[area] : 0;
}
"########], after: r########"    return country == planningCountry && area >= 0 && area < static_cast<int>(defenseRequirements.size()) ? defenseRequirements[area] : 0;
}
int GarrisonSiteValue(CCountry *country, CArea *area) {
    if(!country||!area||!area->info.enable||area->country!=country)return 0;
    const int economic=EconomicAreaValue(area->id),victory=VictoryAreaValue(area);
    if(area->info.areaType==NORMAL&&area->info.constructionType==NO_CONSTRUCTION&&
        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
    return static_cast<int>(std::min(8000LL,160+std::max(0,area->GetRealTax())*12LL+
        std::max(0,area->GetIndustry())*20LL+economic+victory));
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.h", before: &[r########"int RequiredDefense(CCountry *country, int area);
bool HasDefenseEmergency(CCountry *country);
"########], after: r########"int RequiredDefense(CCountry *country, int area);
int GarrisonSiteValue(CCountry *country, CArea *area);
bool HasDefenseEmergency(CCountry *country);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r########"    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const int power = AreaPower(source), unitPower = ArmyPower(army);
"########], after: r########"    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const bool mayAdvance=target->armyCount==1&&forecast.killChance>0&&army->basicAbilities->canOccupy&&
        !army->basicAbilities->UsesAirstrikeAttack()&&army->basicAbilities->stackSplashFalloff<=0&&
        source->info.sea==target->info.sea;
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id))return 0;
    const int power = AreaPower(source), unitPower = ArmyPower(army);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r########"    if (value <= 0) return value;
    const int immediate = target->country == source->country ?
"########], after: r########"    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    const int immediate = target->country == source->country ?
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r########"        DefenseLossValue(source->country, source, AreaPower(source)));
    if (AreaObjectiveValue(source->country, source) >= 500 && uncovered > immediate)
        return std::min(value, 0);
"########], after: r########"        DefenseLossValue(source->country, source, AreaPower(source)));
    if (!GarrisonTransfer(army,target->id) && AreaObjectiveValue(source->country, source) >= 500 && uncovered > immediate)
        return std::min(value, 0);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r########"#include "../MapPerformance.h"

"########], after: r########"#include "../MapPerformance.h"
#include "../../simulation/SimulationRuntime.h"

"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r########"            return &(CActionAssist::Instance()->actionNode);
        return nullptr;
"########], after: r########"            return &(CActionAssist::Instance()->actionNode);
        SimulationAuditLocalTurn(curCountry);
        return nullptr;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r########"    CActionAssist *assist = CActionAssist::Instance();
    std::vector<std::pair<int, int>> areas;
"########], after: r########"    CActionAssist *assist = CActionAssist::Instance();
    int guardSource=-1,guardIndex=-1,guardTarget=-1;
    if(AIStrategy::ChooseGarrisonMove(country,guardSource,guardIndex,guardTarget)) {
        assist->actionNode.cardId=INVALID_CARD;
        assist->actionNode.actionType=ActionNode::MOVE_NODE;
        assist->actionNode.startAreaId=guardSource;
        assist->actionNode.targetAreaId=guardTarget;
        assist->actionNode.armyIndex=guardIndex;
        assist->actionNode.x1888=0;this->action=true;return;
    }
    std::vector<std::pair<int, int>> areas;
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/AndroidSimulationBridge.cpp", before: &[r########"#include "../code/UnitMaintenance.h"
#include "easytech.h"
"########], after: r########"#include "../code/UnitMaintenance.h"
#include "../code/ai/AIPlans.h"
#include "../code/ai/AIOperations.h"
#include "../code/ai/AIStrategy.h"
#include "easytech.h"
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/AndroidSimulationBridge.cpp", before: &[r########"
int RunSimulation() {
"########], after: r########"
void AuditGarrison(CCountry *country, int round) {
    if (!country) return;
    std::ostringstream rows; rows << '['; bool comma=false;
    for (int id : country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);if(!area||!area->info.enable||area->country!=country)continue;
        if(comma)rows<<',';comma=true;
        int power=0,ordinary=0,ready=0;
        for(int i=0;i<area->armyCount;++i){CArmy *army=area->GetArmy(i);if(!army||army->hp<=0)continue;
            power+=AIStrategy::ArmyPower(army);
            if(!army->HasCard(COMMANDER)&&!AIStrategy::IsRemote(army)&&!army->IsTransport())++ordinary;
            if(army->active&&army->movement>0)++ready;
        }
        rows << '[' << id << ',' << int(area->info.areaType) << ',' << int(area->info.constructionType)
             << ',' << area->GetRealTax() << ',' << area->GetIndustry() << ',' << area->armyCount
             << ',' << power << ',' << ordinary << ',' << ready
             << ',' << AIStrategy::RequiredDefense(country,id) << ',' << AIStrategy::DefenseNeed(country,id) << ']';
        WriteNativeLog("GarrisonSite","country=%s round=%d area=%d type=%d construction=%d tax=%d industry=%d units=%d power=%d ordinary=%d ready=%d required=%d need=%d",
            country->id,round,id,int(area->info.areaType),int(area->info.constructionType),area->GetRealTax(),area->GetIndustry(),area->armyCount,power,ordinary,ready,
            AIStrategy::RequiredDefense(country,id),AIStrategy::DefenseNeed(country,id));
    }
    rows << ']';
    WriteNativeLog("GarrisonAudit","country=%s round=%d sites=%s",country->id,round,rows.str().c_str());
}

int RunSimulation() {
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/AndroidSimulationBridge.cpp", before: &[r########"        for (int step = 0; step < maxStepsPerRound; ++step) {
            ecEffectManager::Instance()->Update(4.0f);
"########], after: r########"        for (int step = 0; step < maxStepsPerRound; ++step) {
            CCountry *auditCountry=g_GameManager.GetCurCountry();
            ecEffectManager::Instance()->Update(4.0f);
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/AndroidSimulationBridge.cpp", before: &[r########"            }
            g_GameManager.DisplayAreaChange = false;
"########], after: r########"            }
            if(auditCountry!=g_GameManager.GetCurCountry())AuditGarrison(auditCountry,round);
            g_GameManager.DisplayAreaChange = false;
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/AndroidSimulationBridge.cpp", before: &[r########"    return g_run.active;
}
"########], after: r########"    return g_run.active;
}

void SimulationAuditLocalTurn(CCountry *country) {
    if(!g_run.active||!country)return;
    for(int id:country->areaIdList) {
        CArea *target=g_Scene.GetArea(id);
        if(!target||target->country!=country||target->armyCount||AIStrategy::GarrisonSiteValue(country,target)<=0)continue;
        int ready=0,legal=0,unreserved=0,transfer=0,draft=0;
        for(int source:country->areaIdList) {
            CArea *area=g_Scene.GetArea(source);if(!area||area->country!=country)continue;
            for(int index=0;index<area->armyCount;++index) {
                CArmy *army=area->GetArmy(index);
                if(!army||!army->active||army->movement<=0||army->HasCard(COMMANDER)||AIStrategy::IsRemote(army)||army->IsTransport())continue;
                ++ready;
                if(!g_Scene.CheckMoveable(source,id,index))continue;
                ++legal;
                if(!AIStrategy::GarrisonReserved(army))++unreserved;
                if(AIStrategy::GarrisonTransfer(army,id))++transfer;
            }
        }
        for(CARD_ID cardId:AllCardTab[target->info.sea?1:0]) {
            if(!g_NationInfo.canUseCard[cardId])continue;
            CardDef *card=CObjectDef::Instance()->GetCardDef(cardId,country);
            if(card&&country->CanBuyCard(card)&&country->CheckCardTargetArea(card,id))++draft;
        }
        WriteNativeLog("GarrisonGap","country=%s round=%d area=%d required=%d ready=%d legal=%d unreserved=%d transfer=%d draft=%d money=%d industry=%d",
            country->id,CurrentRound(),id,AIStrategy::RequiredDefense(country,id),ready,legal,unreserved,transfer,draft,country->money,country->industry);
    }
}
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/SimulationRuntime.h", before: &[r########"bool SimulationIsActive();
int SimulationResolveSeed(int fallbackSeed);
"########], after: r########"bool SimulationIsActive();
void SimulationAuditLocalTurn(CCountry *country);
int SimulationResolveSeed(int fallbackSeed);
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/SimulationRuntime.h", before: &[r########"inline bool SimulationIsActive() { return false; }
inline int SimulationResolveSeed(int fallbackSeed) { return fallbackSeed; }
"########], after: r########"inline bool SimulationIsActive() { return false; }
inline void SimulationAuditLocalTurn(CCountry *) {}
inline int SimulationResolveSeed(int fallbackSeed) { return fallbackSeed; }
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIGarrisonAllocation.h", before: &[], after: r########"#pragma once
#include <algorithm>
#include <vector>
#include <cstdint>
#include <limits>

namespace AIStrategy {
struct GarrisonShare {
    GarrisonShare(int id, int need, int weight) : id(id), need(need), weight(weight) {}
    int id, need, weight, quota = 0;
    int freeSlots = std::numeric_limits<int>::max();
};
// Weighted water filling: a shortage reduces every reachable site's allocation instead of
// satisfying the first site completely. Saturated sites release their share to the others.
inline void ApportionGarrisons(std::vector<GarrisonShare> &sites, int budget) {
    for (auto &site : sites) site.quota = 0;
    budget = std::max(0, budget);
    while (budget > 0) {
        std::int64_t total = 0;
        for (const auto &site : sites) if (site.quota < site.need) total += std::max(1, site.weight);
        if (!total) break;
        const int available = budget;
        bool capped = false;
        for (auto &site : sites) if (site.quota < site.need) {
            const auto part = available * static_cast<std::int64_t>(std::max(1,site.weight)) / total;
            if (part >= site.need - site.quota) {
                budget -= site.need - site.quota; site.quota = site.need; capped = true;
            }
        }
        if (capped) continue;
        struct Remainder { size_t index; std::int64_t value; };
        std::vector<Remainder> remaining;
        for (size_t i=0;i<sites.size();++i) {
            auto &site=sites[i]; if(site.quota>=site.need)continue;
            const auto product=available*static_cast<std::int64_t>(std::max(1,site.weight));
            const int share=static_cast<int>(product/total);
            site.quota+=share;budget-=share;remaining.push_back({i,product%total});
        }
        std::sort(remaining.begin(),remaining.end(),[&](const Remainder &a,const Remainder &b){
            return a.value!=b.value?a.value>b.value:sites[a.index].id<sites[b.index].id;
        });
        for(const auto &part:remaining)if(budget>0&&sites[part.index].quota<sites[part.index].need){++sites[part.index].quota;--budget;}
    }
}
struct GarrisonUnit { int power, source; };
struct GarrisonEdge { int unit, site, cost; };
inline std::vector<int> AssignGarrisonUnits(const std::vector<GarrisonShare> &sites,
        const std::vector<GarrisonUnit> &units,const std::vector<GarrisonEdge> &edges) {
    std::vector<std::vector<GarrisonEdge>> candidates(sites.size());
    for(const auto &edge:edges)if(edge.unit>=0&&edge.unit<static_cast<int>(units.size())&&
        edge.site>=0&&edge.site<static_cast<int>(sites.size())&&sites[edge.site].quota>0&&
        (units[edge.unit].source==sites[edge.site].id||sites[edge.site].freeSlots>0))
        candidates[edge.site].push_back(edge);
    for(auto &list:candidates)std::stable_sort(list.begin(),list.end(),[](const GarrisonEdge &a,const GarrisonEdge &b){
        return a.cost!=b.cost?a.cost<b.cost:a.unit<b.unit;
    });
    std::vector<int> order,assignment(units.size(),-1),power(sites.size(),0);
    for(size_t i=0;i<sites.size();++i)if(sites[i].quota>0)order.push_back(static_cast<int>(i));
    std::stable_sort(order.begin(),order.end(),[&](int a,int b){
        return sites[a].weight!=sites[b].weight?sites[a].weight>sites[b].weight:sites[a].id<sites[b].id;
    });
    // Augmenting paths keep a flexible unit from stealing the only defender that can reach another site.
    for(int site:order) {
        std::vector<int> parent(sites.size(),-1),via(sites.size(),-1),queue{site};
        parent[site]=site;bool found=false;
        for(size_t head=0;head<queue.size()&&!found;++head)for(const auto &edge:candidates[queue[head]]) {
            int previous=assignment[edge.unit];
            if(previous<0) {
                int current=queue[head],unit=edge.unit;
                while(true){assignment[unit]=current;if(current==site)break;unit=via[current];current=parent[current];}
                found=true;break;
            }
            if(parent[previous]<0){parent[previous]=queue[head];via[previous]=edge.unit;queue.push_back(previous);}
        }
    }
    std::vector<int> arriving(sites.size(),0);
    for(size_t i=0;i<units.size();++i)if(assignment[i]>=0) {
        power[assignment[i]]+=units[i].power;
        if(units[i].source!=sites[assignment[i]].id)++arriving[assignment[i]];
    }
    while(true) {
        int chosen=-1,unit=-1;std::int64_t best=0;
        for(int site:order)if(power[site]<sites[site].quota)for(const auto &edge:candidates[site]) {
            if(assignment[edge.unit]>=0)continue;
            if(units[edge.unit].source!=sites[site].id&&arriving[site]>=sites[site].freeSlots)continue;
            const auto gain=std::int64_t(sites[site].weight)*std::min(units[edge.unit].power,sites[site].quota-power[site])*1000/
                std::max(1,sites[site].quota)/(100+std::max(0,edge.cost));
            if(gain>best){best=gain;chosen=site;unit=edge.unit;}
        }
        if(unit<0)break;
        assignment[unit]=chosen;power[chosen]+=units[unit].power;
        if(units[unit].source!=sites[chosen].id)++arriving[chosen];
    }
    return assignment;
}
}
"######## },
];

pub(super) const SIMULATION: &[SourcePatch] = &[
    SourcePatch { path: "app/build.gradle", before: &[r########"    aaptOptions {
        aaptOptions.additionalParameters '--stable-ids', isCoexistBuild() ? 'ids-coexist.txt' : 'ids.txt'
    }
"########], after: r########"    aaptOptions {
        def simulationBuild = gradle.startParameter.taskNames.any { it.toLowerCase().contains('simulation') }
        aaptOptions.additionalParameters '--stable-ids', isCoexistBuild() ? 'ids-coexist.txt' : simulationBuild ? 'app/src/main/cpp/simulation/ids-simulation.txt' : 'ids.txt'
    }
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/ids-simulation.txt", before: &[], after: r########"com.easytech.wc2.simulation:color/colorAccent = 0x7f010001
com.easytech.wc2.simulation:color/colorPrimary = 0x7f010002
com.easytech.wc2.simulation:color/colorPrimaryDark = 0x7f010003
com.easytech.wc2.simulation:color/accent = 0x7f010000
com.easytech.wc2.simulation:color/windowBackground = 0x7f010004
com.easytech.wc2.simulation:dimen/activity_horizontal_margin = 0x7f020000
com.easytech.wc2.simulation:dimen/activity_vertical_margin = 0x7f020001
com.easytech.wc2.simulation:id/activity_wc2 = 0x7f030000
com.easytech.wc2.simulation:id/mainLayout = 0x7f030001
com.easytech.wc2.simulation:id/sample_text = 0x7f030002
com.easytech.wc2.simulation:layout/activity_wc2 = 0x7f040000
com.easytech.wc2.simulation:layout/background = 0x7f040001
com.easytech.wc2.simulation:layout/main = 0x7f040002
com.easytech.wc2.simulation:mipmap/icon = 0x7f050000
com.easytech.wc2.simulation:mipmap/round_icon = 0x7f050001
com.easytech.wc2.simulation:raw/sub = 0x7f060000
com.easytech.wc2.simulation:string/android_version = 0x7f070000
com.easytech.wc2.simulation:string/app_info = 0x7f070001
com.easytech.wc2.simulation:string/app_name = 0x7f070002
com.easytech.wc2.simulation:string/app_name_mail = 0x7f070003
com.easytech.wc2.simulation:string/device_lang = 0x7f070004
com.easytech.wc2.simulation:string/device_model = 0x7f070005
com.easytech.wc2.simulation:string/waiting = 0x7f070006
com.easytech.wc2.simulation:style/AppTheme = 0x7f080000
"######## },
];
