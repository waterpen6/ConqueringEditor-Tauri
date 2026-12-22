use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || (!to->country && !to->info.sea)) continue;
            if (to->country != owner && !Hostile(owner,to) && !(to->info.sea && to->armyCount==0)) continue;
            if (army->IsNavy() && !to->info.sea) continue;
            if (!army->IsNavy() && to->info.sea && !army->HasCard(CARRIER) && !army->IsTransport() && !ability->CanSailWithoutTransport()) continue;
            int speed = NextTurnMovement(army,from);
"######],
        after: r######"        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || (!to->country && !to->info.sea)) continue;
            if (to->country != owner && !Hostile(owner,to) && !(to->info.sea && to->armyCount==0)&&
                !CanStageOnAlliedArea(g_Scene.GetArea(source),to,army)) continue;
            if (army->IsNavy() && !to->info.sea) continue;
            if (!army->IsNavy() && to->info.sea && !army->HasCard(CARRIER) && !army->IsTransport() && !ability->CanSailWithoutTransport()) continue;
            int speed = NextTurnMovement(army,from);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(area->country!=owner&&AreDiplomaticAllies(owner,area->country)&&
                   !CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner)))return;
                if(transit(area))seed(id,bias,enemy);
            };
            if(radiusAttack) {
"######],
        after: r######"            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(area->country!=owner&&AreDiplomaticAllies(owner,area->country)&&
                   (area->armyCount>0||(!ability->canOccupy&&
                    !CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner)))))return;
                if(transit(area))seed(id,bias,enemy);
            };
            if(radiusAttack) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,objective->id)) {
        CArea *stage=PlanningArea(id);
        if(!stage||!stage->info.enable||stage==source||
           (stage->country!=owner&&(!Hostile(owner,stage)||stage->armyCount>0))||
           !stage->CanContainArmy(army)||!PlanningAttackReach(owner,army,stage,objective))continue;
        candidates.emplace_back(g_Scene.GetTwoAreasDistance(source->id,id),id);
    }
"######],
        after: r######"    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,objective->id)) {
        CArea *stage=PlanningArea(id);
        if(!stage||!stage->info.enable||stage==source||
           (stage->country!=owner&&(!Hostile(owner,stage)||stage->armyCount>0)&&!CanStageOnAlliedArea(source,stage,army))||
           !stage->CanContainArmy(army)||!PlanningAttackReach(owner,army,stage,objective))continue;
        candidates.emplace_back(g_Scene.GetTwoAreasDistance(source->id,id),id);
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r######"    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);
bool HasStrategicTargets(CCountry *country);

bool IsRemote(const CArmy *army);
"######],
        after: r######"    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);
bool CanStageOnAlliedArea(CArea *source, CArea *target, CArmy *army);
bool HasStrategicTargets(CCountry *country);

bool IsRemote(const CArmy *army);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"#include "../LlmCommander.h"
#include "../ConquestScenarioEvents.h"
#include <algorithm>
#include <vector>

CActionAssist *CActionAssist::Instance() {
"######],
        after: r######"#include "../LlmCommander.h"
#include "../ConquestScenarioEvents.h"
#include <algorithm>
#include <limits>
#include <map>
#include <queue>
#include <tuple>
#include <vector>

CActionAssist *CActionAssist::Instance() {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    return Army->movement > 0;
}

AIStrategy::PlanningMoveContext::PlanningMoveContext(int armyArea,int armyIndex,bool futureTurn)
    : reader(CurrentPlanningReader()), source(g_Scene.GetArea(armyArea)), future(futureTurn), sourceId(armyArea) {
    if(reader) {
"######],
        after: r######"    return Army->movement > 0;
}

bool AIStrategy::CanStageOnAlliedArea(CArea *source,CArea *target,CArmy *army) {
    if(!source||!target||!army||!army->basicAbilities||!source->info.enable||source->info.sea||
       !target->info.enable||target->info.sea||!army->basicAbilities->canOccupy||army->IsNavy()||army->IsTransport())return false;
    CCountry *country=army->country?army->country:source->country;
    if(!IsDiplomacyAiControlled(country)||target->country==country||!AreDiplomaticAllies(country,target->country)||
       target->armyCount>0||target->armyDrafting||target->armyMovingIn||target->armyMovingToFront||
       !target->CanContainArmy(army)||IsConquestScenarioArmyMovementBlocked(army,source->id)||
       IsConquestScenarioArmyMovementBlocked(army,target->id))return false;
    const int count=g_Scene.GetNumAreas(),speed=std::max(0,army->basicAbilities->movement);
    if(speed<=0||source->id<0||target->id<0||source->id>=count||target->id>=count)return false;
    struct Flow { PlanningDependency dependency; std::vector<int> distance; };
    using Key=std::tuple<CCountry *,bool,int>;
    static std::map<Key,Flow> flows;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){flows.clear();epoch=PlanningEpoch();}
    const bool crossCountry=army->basicAbilities->crossCountry;
    const Key key(country,crossCountry,speed);
    auto found=flows.find(key);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=8||(flows.size()+1)*static_cast<size_t>(count)>1048576))
            flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    auto &flow=found->second;
    const int far=std::numeric_limits<int>::max()/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();
        flow.distance.assign(count,far);
        std::vector<unsigned char> passable(count,0);
        using Node=std::pair<int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        for(int id=0;id<count;++id) {
            WatchPlanningTransit(id,country);
            CArea *area=g_Scene.GetArea(id);
            if(!area||!area->info.enable||area->info.sea)continue;
            const bool enemy=area->country&&!AreDiplomaticAllies(country,area->country)&&
                CanCountryInitiateAttack(country,area->country,true);
            passable[id]=!area->country||area->country==country||AreDiplomaticAllies(country,area->country)||enemy;
            if(enemy){flow.distance[id]=0;pending.emplace(0,id);}
        }
        while(!pending.empty()) {
            const Node node=pending.top();pending.pop();
            if(flow.distance[node.second]!=node.first)continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                if(!passable[incoming])continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,node.second);
                if(cost<=0||cost>speed||node.first>far-cost)continue;
                const int distance=node.first+cost;
                if(distance>=flow.distance[incoming])continue;
                flow.distance[incoming]=distance;pending.emplace(distance,incoming);
            }
        }
    }
    // Taking allied land must advance toward a reachable enemy, not harvest ally income.
    return flow.distance[target->id]<far&&flow.distance[target->id]<flow.distance[source->id];
}

AIStrategy::PlanningMoveContext::PlanningMoveContext(int armyArea,int armyIndex,bool futureTurn)
    : reader(CurrentPlanningReader()), source(g_Scene.GetArea(armyArea)), future(futureTurn), sourceId(armyArea) {
    if(reader) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    if (diplomacy) {
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled)) {
            return false;
        }
    } else if (source->country->ai && CActionAssist::Instance()->getAlliance(sourceId,target,ALLY) &&
               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea) {
        return false;
    }
    if(aiTransport&&!targetArea->info.sea&&targetArea->country!=attacker)return false;
"######],
        after: r######"    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    const bool alliedStaging=CanStageOnAlliedArea(source,targetArea,army);
    if (diplomacy) {
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled)&&!alliedStaging) {
            return false;
        }
    } else if (source->country->ai && CActionAssist::Instance()->getAlliance(sourceId,target,ALLY) &&
               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea&&!alliedStaging) {
        return false;
    }
    if(aiTransport&&!targetArea->info.sea&&targetArea->country!=attacker)return false;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"

int GetAreaOccupiedUnitCount(const CArea *area) {
    if (area == nullptr) return 0;
"######],
        after: r######"#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../ai/AIStrategy.h"

int GetAreaOccupiedUnitCount(const CArea *area) {
    if (area == nullptr) return 0;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"    }
    int moveCost = GetAreaPathMovementCost(movePath, pArmy);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
        std::vector<CArea *> pathCaptureAreas;
"######],
        after: r######"    }
    int moveCost = GetAreaPathMovementCost(movePath, pArmy);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;
    const bool alliedStaging=AIStrategy::CanStageOnAlliedArea(this,targetArea,pArmy);

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
        std::vector<CArea *> pathCaptureAreas;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"                    owners.push_back(pathArea->country);
                }
            }
            if (!targetArea->info.sea && targetArea->country != nullptr && targetArea->country != movingCountry &&
                std::find(owners.begin(), owners.end(), targetArea->country) == owners.end()) {
                owners.push_back(targetArea->country);
            }
"######],
        after: r######"                    owners.push_back(pathArea->country);
                }
            }
            if (!alliedStaging && !targetArea->info.sea && targetArea->country != nullptr && targetArea->country != movingCountry &&
                std::find(owners.begin(), owners.end(), targetArea->country) == owners.end()) {
                owners.push_back(targetArea->country);
            }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"            CCountry *targetCountry = targetArea->country;
            if (targetCountry != nullptr) {

                if (targetCountry->ai && movingCountry->ai) {
                    willComplain = false;
                } else{

"######],
        after: r######"            CCountry *targetCountry = targetArea->country;
            if (targetCountry != nullptr) {

                if (alliedStaging || (targetCountry->ai && movingCountry->ai)) {
                    willComplain = false;
                } else{

"######,
    },
];
