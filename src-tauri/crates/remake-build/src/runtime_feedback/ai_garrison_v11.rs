use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"        ArmyDef *ability = army->basicAbilities;
        if(horizon==0&&!army->IsTransport())for(int target:PlanningAttackRange(owner,army,position)){
            WatchPlanningMovement(target);
            const auto old=reach.contacts.find(target);
            if(old==reach.contacts.end()||old->second.second<left||
                (old->second.second==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->second.first))))
                reach.contacts[target]={current,left};
        }
"########], after: r########"        ArmyDef *ability = army->basicAbilities;
        auto canOccupyVacated = [&](CArea *target) {
            return target && target->info.enable && ability->canOccupy &&
                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyTerritory(owner,target->country,IsDiplomacyAiControlled(owner));
        };
        if(!army->IsTransport())for(int targetId:PlanningAttackRange(owner,army,position)) {
            CArea *target=PlanningArea(targetId);
            if(horizon==0) {
                const auto old=reach.contacts.find(targetId);
                if(old==reach.contacts.end()||old->second.second<left||
                    (old->second.second==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->second.first))))
                    reach.contacts[targetId]={current,left};
            }
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && canOccupyVacated(target) && position->info.sea==target->info.sea &&
                !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff<=0 &&
                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(owner)))
                mark(targetId,true);
        }
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"                    if (army->IsTransport()) {
                        if (!target->info.sea && target->armyCount == 0 && !target->armyDrafting &&
                            AreaHasUnitSpace(target) && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                            mark(id, true);
"########], after: r########"                    if (army->IsTransport()) {
                        // Reserve against landing after the last defender leaves, not only after it has left.
                        if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                            GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                            mark(id, true);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"                const int next = g_Scene.GetAdjacentAreaID(current, i);
                mark(next, ability->canOccupy && ability->stackSplashFalloff <= 0 &&
                    position->info.sea == g_Scene.GetAdjacentArea(current, i)->info.sea);
            }
"########], after: r########"                const int next = g_Scene.GetAdjacentAreaID(current, i);
                mark(next, false);
            }
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"            WatchPlanningMovement(next);
            const bool vacantCapture = target && target->info.enable && ability->canOccupy &&
                !army->IsTransport() && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(next) > 0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && left >= GetArmyTransitionMovementCost(army, current, next)) mark(next, true);
            int nextBreached = breached, nextLeft = -1;
"########], after: r########"            WatchPlanningMovement(next);
            const bool vacantCapture = !army->IsTransport() && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                entryBudget=std::min(entryBudget,TurnMovement(army,target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= GetArmyTransitionMovementCost(army, current, next)) mark(next, true);
            int nextBreached = breached, nextLeft = -1;
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"    std::vector<GarrisonShare> shares;
    int quietDemand=0,urgentDemand=0;
    for (int id : country->areaIdList) {
"########], after: r########"    std::vector<GarrisonShare> shares;
    int urgentDemand=0;
    for (int id : country->areaIdList) {
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"        const bool valuable=GarrisonSiteValue(country,area)>0;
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
"########], after: r########"        const bool valuable=GarrisonSiteValue(country,area)>0;
        // A valuable rear area is not a turn-local garrison target by itself. Reserve
        // ordinary troops only when an enemy can actually occupy it this turn.
        if (!threat.capture || (!valuable && importance < 80)) continue;
        const int required=std::max(valuable?ordinary:0,ExpectedEnemyPower(country,id));
        urgentDemand=AddPower(urgentDemand,required);
        const int weight=std::max(80,GarrisonSiteValue(country,area))+std::min(2000,importance)+1200;
        shares.emplace_back(id,required,weight);
    }
    // Every non-emergency ordinary unit remains available for the offensive plan.
    const int budget=std::min(availablePower,urgentDemand);
    ApportionGarrisons(shares,budget);
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r########"    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return threats[id].capture ? 1 : threats[id].nextCapture ? 2 : defenseRequirements[id]>0?16:0;
}
"########], after: r########"    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return threats[id].capture ? 1 : 0;
}
"######## },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r########"        source->info.sea==target->info.sea;
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id))return 0;
    const int power = AreaPower(source), unitPower = ArmyPower(army);
    const int lost = advances || retreats ? unitPower : static_cast<int>(unitPower *
"########], after: r########"        source->info.sea==target->info.sea;
    const int power = AreaPower(source), unitPower = ArmyPower(army);
    const bool relievesGuard=reliableKill&&GarrisonTransfer(army,source->id)&&
        afterThreat<=std::max(0,power-unitPower);
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&!relievesGuard)return 0;
    const int lost = advances || retreats ? unitPower : static_cast<int>(unitPower *
"######## },
    SourcePatch { path: "app/src/main/cpp/simulation/AndroidSimulationBridge.cpp", before: &[r########"        CArea *target=g_Scene.GetArea(id);
        if(!target||target->country!=country||target->armyCount||AIStrategy::GarrisonSiteValue(country,target)<=0)continue;
        int ready=0,legal=0,unreserved=0,transfer=0,draft=0;
"########], after: r########"        CArea *target=g_Scene.GetArea(id);
        if(!target||target->country!=country||target->armyCount||AIStrategy::GarrisonSiteValue(country,target)<=0||
            AIStrategy::RequiredDefense(country,id)<=0)continue;
        int ready=0,legal=0,unreserved=0,transfer=0,draft=0;
"######## },
];
