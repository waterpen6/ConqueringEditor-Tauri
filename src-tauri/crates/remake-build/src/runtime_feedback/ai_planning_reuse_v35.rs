use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"        best.time=static_cast<int>(std::min<double>(Horizon*100,
            node.time+remaining*(node.time+100.0)/std::max(1.0f,distance-remaining)));
    }
    if(retainEstimate&&estimateCells<524288) { road.estimates[target]=best;++estimateCells; }
    return best;
}
RoadNode RouteTo(CArmy *army,int target) { return RouteTo(Routes(army),target); }
struct FrontNavigation {
    using Cell=std::tuple<CCountry *,bool,bool,bool,bool,bool,bool>;
    PlanningDependency dependency;
    PlanningChangeSet changes;
    std::vector<Cell> cells;
    std::uint64_t epoch=0;
};
FrontNavigation &Navigation() {
    static FrontNavigation board;
    const int count=g_Scene.GetNumAreas();
    auto cell=[](int id) {
        auto area=g_Scene.GetArea(id);
        return FrontNavigation::Cell(area->country,area->info.enable,area->info.sea,area->country!=owner&&area->armyCount>0,
            AreaCanAcceptArmyKind(area,false),AreaCanAcceptArmyKind(area,true),HasCaptureValue(area));
    };
    const bool fresh=board.epoch!=PlanningEpoch()||board.cells.size()!=static_cast<size_t>(count)||!board.dependency.Valid();
    bool changed=fresh;
    if(fresh) {
        board.cells.resize(count);board.epoch=PlanningEpoch();
        for(int id=0;id<count;++id)board.cells[id]=cell(id);
    } else for(int id:board.changes.Areas()) {
        const auto now=cell(id);
        if(board.cells[id]!=now){board.cells[id]=now;changed=true;}
    }
    board.changes.Clear();
    if(changed) {
        // Invalidate every dependent route, including cached negative answers,
        // only when passability or a firing target changes, not on each HP roll.
        PlanningReadScope read(board.dependency);WatchPlanningRules();WatchPlanningGoals();
        frontDependency.Clear();
    }
    return board;
}
const std::map<int,int> &FrontCandidates() {
    static PlanningChangeSet changes;
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> sources;
    static std::map<int,int> references;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    std::set<int> pending;
"######],
        after: r######"        best.time=static_cast<int>(std::min<double>(Horizon*100,
            node.time+remaining*(node.time+100.0)/std::max(1.0f,distance-remaining)));
    }
    if(retainEstimate&&estimateCells<524288) { road.estimates[target]=best;++estimateCells; }
    return best;
}
RoadNode RouteTo(CArmy *army,int target) { return RouteTo(Routes(army),target); }
struct FrontNavigation {
    using Cell=std::tuple<CCountry *,bool,bool,bool,bool,bool,bool>;
    PlanningDependency dependency;
    PlanningDependency invalidation;
    PlanningChangeSet changes;
    std::vector<Cell> cells;
    std::uint64_t epoch=0;
};
FrontNavigation &Navigation() {
    static FrontNavigation board;
    const int count=g_Scene.GetNumAreas();
    auto cell=[](int id) {
        auto area=g_Scene.GetArea(id);
        return FrontNavigation::Cell(area->country,area->info.enable,area->info.sea,area->country!=owner&&area->armyCount>0,
            AreaCanAcceptArmyKind(area,false),AreaCanAcceptArmyKind(area,true),HasCaptureValue(area));
    };
    const bool fresh=board.epoch!=PlanningEpoch()||board.cells.size()!=static_cast<size_t>(count);
    bool changed=fresh;
    auto refresh=[&](int id) {
        const auto now=cell(id);
        if(board.cells[id]!=now){board.cells[id]=now;changed=true;}
    };
    // A roster notification need not change passability or firing targets.
    // Reconcile its inputs separately from publishing a changed distance field.
    if(fresh||!board.invalidation.Valid()) {
        PlanningReadScope read(board.invalidation);WatchPlanningRules();WatchPlanningGoals();
        board.cells.resize(count);board.epoch=PlanningEpoch();
        for(int id=0;id<count;++id)refresh(id);
    } else for(int id:board.changes.Areas()) {
        refresh(id);
    }
    board.changes.Clear();
    if(changed) {
        // Invalidate every dependent route, including cached negative answers,
        // only when passability or a firing target changes, not on each HP roll.
        PlanningReadScope read(board.dependency);
        frontDependency.Clear();
    }
    board.dependency.Valid();
    return board;
}
const std::map<int,int> &FrontCandidates() {
    static PlanningChangeSet changes;
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> sources;
    static std::map<int,int> references;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    std::set<int> pending;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"FrontFlow *FrontDistances(ArmyDef *ability,int domain) {
    using Profile=std::tuple<int,bool,int,int,int,int,int,float,bool>;
    static std::map<Profile,FrontFlow> flows;
    static std::uint64_t epoch=0;
    const int count=g_Scene.GetNumAreas();
    if(count<=0||count>4194304)return nullptr;
    if(epoch!=PlanningEpoch()){flows.clear();epoch=PlanningEpoch();}
    auto &board=Navigation();
    const bool crossCountry=ability->crossCountry;
    const int speed=std::max(0,ability->movement);
    ArmyDef *carrier=domain==2&&!ability->CanSailWithoutTransport()?CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,owner->name):nullptr;
    const int seaSpeed=domain==2&&!ability->CanSailWithoutTransport()?(carrier?std::max(0,carrier->movement):1):speed;
    const bool radiusAttack=ability->UsesCombatRadius();
    const float radius=radiusAttack?FrontRadius(ability):0;
    const Profile profile(domain,crossCountry,speed,seaSpeed,ability->targetingMode,ability->minRange,ability->maxRange,radius,ability->canOccupy);
    auto found=flows.find(profile);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)*6>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=FrontUnreachable;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();WatchPlanningGoals();
        board.dependency.Valid();
        flow.distance.assign(count,std::array<FrontLabel,2>{{{far,-1},{far,-1}}});
        flow.next.assign(count,std::array<int,2>{{-1,-1}});
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area) {
            return supports(area)&&(area->country==owner||
                (!area->info.sea&&AreDiplomaticAllies(owner,area->country)&&IsFriendly(owner,area))||
                (area->armyCount==0&&(area->info.sea||
                 (ability->canOccupy&&!IsFriendly(owner,area)&&
                  CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner))))));
"######],
        after: r######"FrontFlow *FrontDistances(ArmyDef *ability,int domain) {
    using Profile=std::tuple<int,bool,int,int,int,int,int,float,bool>;
    static std::map<Profile,FrontFlow> flows;
    static std::uint64_t epoch=0;
    const int count=g_Scene.GetNumAreas();
    if(count<=0||count>4194304)return nullptr;
    if(epoch!=PlanningEpoch()){flows.clear();epoch=PlanningEpoch();}
    auto &board=Navigation();
    const bool crossCountry=ability->crossCountry;
    const int speed=std::max(0,ability->movement);
    ArmyDef *carrier=domain==2&&!ability->CanSailWithoutTransport()?PlanningArmyDefinition(CARRIER_ARMY,owner):nullptr;
    const int seaSpeed=domain==2&&!ability->CanSailWithoutTransport()?(carrier?std::max(0,carrier->movement):1):speed;
    const bool radiusAttack=ability->UsesCombatRadius();
    const float radius=radiusAttack?FrontRadius(ability):0;
    const Profile profile(domain,crossCountry,speed,seaSpeed,ability->targetingMode,ability->minRange,ability->maxRange,radius,ability->canOccupy);
    auto found=flows.find(profile);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)*6>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=FrontUnreachable;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();
        board.dependency.Valid();
        flow.distance.assign(count,std::array<FrontLabel,2>{{{far,-1},{far,-1}}});
        flow.next.assign(count,std::array<int,2>{{-1,-1}});
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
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
        before: &[r######"        ready>0?CampaignPhase::Assemble:plan.completed>0?CampaignPhase::Exploit:CampaignPhase::Approach;
    if(phase!=plan.phase){plan.phase=phase;Log(plan,"phase");}
    if(plan.stalls==2&&newRound){plan.assignments.clear();++plan.repairs;ClearRoads();Log(plan,"repair");}
    plan.production=-1;plan.reserveMoney=plan.reserveIndustry=0;
    int supplyDistance=Unreachable;
    std::map<int,int> supplyRoutes;
    int supplyBudget=0;
    if(objective)for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(ability)supplyBudget=std::max(supplyBudget,static_cast<int>(std::min(1000000LL,std::max(0,ability->movement)*2LL)));
    }
    if(objective&&plan.assigned<plan.required) {
        using Node=std::pair<int,int>;std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        pending.emplace(0,target);supplyRoutes[target]=0;
        while(!pending.empty()) {
            const auto node=pending.top();pending.pop();if(supplyRoutes[node.second]!=node.first)continue;
            for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                CArea *area=g_Scene.GetArea(next);if(!area||!area->info.enable||area->country!=country||area->info.sea!=objective->info.sea)continue;
                int cost=node.first+GetAreaTransitionMovementCost(next,node.second);
"######],
        after: r######"        ready>0?CampaignPhase::Assemble:plan.completed>0?CampaignPhase::Exploit:CampaignPhase::Approach;
    if(phase!=plan.phase){plan.phase=phase;Log(plan,"phase");}
    if(plan.stalls==2&&newRound){plan.assignments.clear();++plan.repairs;ClearRoads();Log(plan,"repair");}
    plan.production=-1;plan.reserveMoney=plan.reserveIndustry=0;
    int supplyDistance=Unreachable;
    std::map<int,int> supplyRoutes;
    int supplyBudget=0;
    if(objective)for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD))continue;
        ArmyDef *ability=PlanningArmyDefinition(card->relatedArmyId,country);
        if(ability)supplyBudget=std::max(supplyBudget,static_cast<int>(std::min(1000000LL,std::max(0,ability->movement)*2LL)));
    }
    if(objective&&plan.assigned<plan.required) {
        using Node=std::pair<int,int>;std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        pending.emplace(0,target);supplyRoutes[target]=0;
        while(!pending.empty()) {
            const auto node=pending.top();pending.pop();if(supplyRoutes[node.second]!=node.first)continue;
            for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                CArea *area=g_Scene.GetArea(next);if(!area||!area->info.enable||area->country!=country||area->info.sea!=objective->info.sea)continue;
                int cost=node.first+GetAreaTransitionMovementCost(next,node.second);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"                supplyRoutes[next]=cost;pending.emplace(cost,next);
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

bool CampaignAllowsAllAt(int target) {
"######],
        after: r######"                supplyRoutes[next]=cost;pending.emplace(cost,next);
            }
        }
    }
    if(plan.assigned<plan.required)for(int id:country->areaIdList){
        CArea *area=g_Scene.GetArea(id);if(!area||!area->info.enable)continue;
        auto supply=supplyRoutes.find(id);if(supply==supplyRoutes.end())continue;
        for(CARD_ID cardId:CObjectDef::Instance()->GetCardIdsForCountry(country->name)){
            CardDef *card=CObjectDef::Instance()->GetCardDef(cardId,country);
            if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD)||!country->CheckCardTargetArea(card,id))continue;
            ArmyDef *ability=PlanningArmyDefinition(card->relatedArmyId,country);
            if(!ability||ability->movement<=0)continue;
            int distanceToFront=100+(supply->second+ability->movement-1)/ability->movement*100;
            if(distanceToFront<supplyDistance){supplyDistance=distanceToFront;plan.production=id;plan.reserveMoney=country->GetCardPrice(card);plan.reserveIndustry=country->GetCardIndustry(card);}
        }
    }
    plan.eta=Round()+(chosen.time+99)/100;plan.reviewed=Round();
    if(newRound)Log(plan,"review");
}

bool CampaignAllowsAllAt(int target) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"    if (fresh) {
        frontlineRecruitment.clear(); recruitmentEpoch = PlanningEpoch();
        frontlineDemands.clear();DirtyFrontlineRecruitment().clear();
    }
    std::set<int> pending;
    pending.swap(DirtyFrontlineRecruitment());
    if(fresh)pending.insert(country->areaIdList.begin(),country->areaIdList.end());
    else pending.insert(changes.Areas().begin(),changes.Areas().end());
    changes.Clear();
    int budgets[2]{};
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(ability)budgets[card->type==NAVY_TYPE_CARD]=std::max(budgets[card->type==NAVY_TYPE_CARD],
            static_cast<int>(std::min(1000000LL,std::max(0,ability->movement)*2LL)));
    }
    // Route unmet frontier demand back to a usable production point, including empty cities.
    for (int id : pending) {
        CArea *front = g_Scene.GetArea(id);
        if (!front || !front->info.enable || front->country != country || areaOrder[id]<0) {
            const auto old=frontlineRecruitment.find(id);
            if(old!=frontlineRecruitment.end()){RemoveFrontlineDemand(old->second);frontlineRecruitment.erase(old);}
            DirtyFrontlineRecruitment().erase(id);continue;
        }
        auto &cached = frontlineRecruitment[id];
        if (cached.dependency.Valid())continue;
"######],
        after: r######"    if (fresh) {
        frontlineRecruitment.clear(); recruitmentEpoch = PlanningEpoch();
        frontlineDemands.clear();DirtyFrontlineRecruitment().clear();
    }
    std::set<int> pending;
    pending.swap(DirtyFrontlineRecruitment());
    if(fresh)pending.insert(country->areaIdList.begin(),country->areaIdList.end());
    else pending.insert(changes.Areas().begin(),changes.Areas().end());
    changes.Clear();
    int budgets[2]{};
    bool budgetsReady=false;
    auto movementBudget=[&](bool navy) {
        if(!budgetsReady) {
            for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
                CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
                if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD))continue;
                ArmyDef *ability=PlanningArmyDefinition(card->relatedArmyId,country);
                if(ability)budgets[card->type==NAVY_TYPE_CARD]=std::max(budgets[card->type==NAVY_TYPE_CARD],
                    static_cast<int>(std::min(1000000LL,std::max(0,ability->movement)*2LL)));
            }
            budgetsReady=true;
        }
        return budgets[navy?1:0];
    };
    // Route unmet frontier demand back to a usable production point, including empty cities.
    for (int id : pending) {
        CArea *front = g_Scene.GetArea(id);
        if (!front || !front->info.enable || front->country != country || areaOrder[id]<0) {
            const auto old=frontlineRecruitment.find(id);
            if(old!=frontlineRecruitment.end()){RemoveFrontlineDemand(old->second);frontlineRecruitment.erase(old);}
            DirtyFrontlineRecruitment().erase(id);continue;
        }
        auto &cached = frontlineRecruitment[id];
        if (cached.dependency.Valid())continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"            if (reserve >= demand) break;
            if (HasAvailableDraft(country, area, front->info.sea)) {
                cached.area = area->id; cached.demand = demand - reserve;
                frontlineDemands[cached.area].insert(cached.demand);
                break;
            }
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, area->id)) {
                CArea *next = PlanningArea(incoming);
                if (!next || !next->info.enable || next->country != country || next->info.sea != front->info.sea) continue;
                const int cost = node.first + GetAreaTransitionMovementCost(incoming, area->id);
                if(cost>budgets[front->info.sea?1:0])continue;
                auto known = distance.find(incoming);
                if (known != distance.end() && known->second <= cost) continue;
                distance[incoming] = cost; pending.emplace(cost, incoming);
            }
        }
    }
    for(const auto &entry:frontlineDemands)
        recruitment[entry.first]=std::max(recruitment[entry.first],*entry.second.rbegin());
}
}
"######],
        after: r######"            if (reserve >= demand) break;
            if (HasAvailableDraft(country, area, front->info.sea)) {
                cached.area = area->id; cached.demand = demand - reserve;
                frontlineDemands[cached.area].insert(cached.demand);
                break;
            }
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, area->id)) {
                CArea *next = PlanningArea(incoming);
                if (!next || !next->info.enable || next->country != country || next->info.sea != front->info.sea) continue;
                const int cost = node.first + GetAreaTransitionMovementCost(incoming, area->id);
                if(cost>movementBudget(front->info.sea))continue;
                auto known = distance.find(incoming);
                if (known != distance.end() && known->second <= cost) continue;
                distance[incoming] = cost; pending.emplace(cost, incoming);
            }
        }
    }
    for(const auto &entry:frontlineDemands)
        recruitment[entry.first]=std::max(recruitment[entry.first],*entry.second.rbegin());
}
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"                   result.ability?result.ability->movement:0}};
    // Experience below a level-up and sprite facing do not alter combat or routes.
    // Level, HP, movement and every effective ability remain independent inputs.
    result.enabled=area->info.enable;result.sea=area->info.sea;result.active=army->active;
    result.navy=army->IsNavy();result.transport=army->IsTransport();
    result.sailor=result.ability&&result.ability->CanSailWithoutTransport();
    result.crossCountry=result.ability&&result.ability->crossCountry;
    // Future searches restore the next turn's budget. Spending this turn's
    // movement or yielding a unit does not change those future routes.
    if(futureOnly){result.values[2]=0;result.active=false;}
    if(geometryOnly){result.values[0]=result.values[1]=0;}
    return result;
}
struct ProjectionProfile {
    CCountry *owner=nullptr,*occupant=nullptr;
    bool enabled=false,sea=false,occupied=false,vacatable=false;
    int attackBonus=0;
    bool operator==(const ProjectionProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,occupied,vacatable,attackBonus)==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.occupied,other.vacatable,other.attackBonus);
    }
"######],
        after: r######"                   result.ability?result.ability->movement:0}};
    // Experience below a level-up and sprite facing do not alter combat or routes.
    // Level, HP, movement and every effective ability remain independent inputs.
    result.enabled=area->info.enable;result.sea=area->info.sea;result.active=army->active;
    result.navy=army->IsNavy();result.transport=army->IsTransport();
    result.sailor=result.ability&&result.ability->CanSailWithoutTransport();
    result.crossCountry=result.ability&&result.ability->crossCountry;
    // Future searches restore the next turn's budget. Spending this turn's
    // movement or yielding a unit does not change those future routes.
    if(futureOnly){result.values[2]=0;result.active=false;}
    if(geometryOnly) {
        // Non-transport, unbreached reach uses terrain, movement and targeting
        // capabilities. HP, rank and morale are refreshed by the combat projection.
        result.values[0]=result.values[1]=result.values[4]=result.values[6]=result.values[7]=0;
    }
    return result;
}
struct ProjectionProfile {
    CCountry *owner=nullptr,*occupant=nullptr;
    bool enabled=false,sea=false,occupied=false,vacatable=false;
    int attackBonus=0;
    bool operator==(const ProjectionProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,occupied,vacatable,attackBonus)==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.occupied,other.vacatable,other.attackBonus);
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"bool OffensiveObjective(CCountry *country, CArea *area) {
    return area && ((area->armyCount > 0 && IsEnemy(country, area)) || IsCaptureObjective(country, area));
}
int Importance(CCountry *country, CArea *area) {
    WatchPlanningObjective(area->id);
    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

int ForecastTargetWeight(CCountry *country,CArea *source,CArmy *army,CArea *area,CArea *position) {
    if(area->armyCount==0) {
        PlanningCombatStack(area->id);
        return std::max(20,240+Importance(country,area));
    }
"######],
        after: r######"bool OffensiveObjective(CCountry *country, CArea *area) {
    return area && ((area->armyCount > 0 && IsEnemy(country, area)) || IsCaptureObjective(country, area));
}
int Importance(CCountry *country, CArea *area) {
    WatchPlanningObjective(area->id);
    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = PlanningArmyDefinition(CARRIER_ARMY,
                army->country ? army->country : area->country);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

int ForecastTargetWeight(CCountry *country,CArea *source,CArmy *army,CArea *area,CArea *position) {
    if(area->armyCount==0) {
        PlanningCombatStack(area->id);
        return std::max(20,240+Importance(country,area));
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    if(geometryOnly)reachRead.WatchFutureRoute(source->id,index);
    else WatchPlanningFutureArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true,geometryOnly);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    struct Scratch {
        std::vector<int> remaining,health,targetIndex,contactIndex,attackRange;
        std::vector<unsigned int> visited,affected,contactSeen,occupancySeen;
        std::vector<unsigned char> occupancyAllowed;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &remaining=scratch.remaining,&health=scratch.health,&targetIndex=scratch.targetIndex;
    auto &visited=scratch.visited,&affected=scratch.affected;
    auto &generation=scratch.generation;
    remaining.resize(count * 4); health.resize(count * 4);
    visited.resize(count * 4, 0); affected.resize(count * 2, 0);
    targetIndex.resize(count*2);
    scratch.contactIndex.resize(count*2);scratch.contactSeen.resize(count*2,0);
    scratch.occupancySeen.resize(count,0);scratch.occupancyAllowed.resize(count);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0);
        std::fill(scratch.contactSeen.begin(),scratch.contactSeen.end(),0);generation = 1;
        std::fill(scratch.occupancySeen.begin(),scratch.occupancySeen.end(),0);
    }
    // Contacts are updated in queue order. Index the temporary rows directly,
    // then restore key order once, before any consumer reads the finished reach.
    auto findContact=[&](int key)->const ReachForecast::Contact * {
        return scratch.contactSeen[key]==generation?&reach.contacts[scratch.contactIndex[key]].second:nullptr;
    };
    auto setContact=[&](int key,ReachForecast::Contact contact) {
        if(scratch.contactSeen[key]==generation) {
            auto &previous=reach.contacts[scratch.contactIndex[key]].second;
            contact.capturePosition=previous.capturePosition;
            contact.captureMovement=previous.captureMovement;
"######],
        after: r######"    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    if(geometryOnly)reachRead.WatchFutureRoute(source->id,index);
    else WatchPlanningFutureArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true,geometryOnly);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    struct Scratch {
        std::vector<int> remaining,health,targetIndex,contactIndex,attackRange;
        std::vector<unsigned int> visited,affected,contactSeen,occupancySeen,projectionSeen;
        std::vector<unsigned char> occupancyAllowed;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &remaining=scratch.remaining,&health=scratch.health,&targetIndex=scratch.targetIndex;
    auto &visited=scratch.visited,&affected=scratch.affected;
    auto &generation=scratch.generation;
    remaining.resize(count * 4); health.resize(count * 4);
    visited.resize(count * 4, 0); affected.resize(count * 2, 0);
    targetIndex.resize(count*2);
    scratch.contactIndex.resize(count*2);scratch.contactSeen.resize(count*2,0);
    scratch.occupancySeen.resize(count,0);scratch.occupancyAllowed.resize(count);
    scratch.projectionSeen.resize(count,0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0);
        std::fill(scratch.contactSeen.begin(),scratch.contactSeen.end(),0);generation = 1;
        std::fill(scratch.occupancySeen.begin(),scratch.occupancySeen.end(),0);
        std::fill(scratch.projectionSeen.begin(),scratch.projectionSeen.end(),0);
    }
    auto watchProjection=[&](int id) {
        if(scratch.projectionSeen[id]==generation)return;
        scratch.projectionSeen[id]=generation;WatchPlanningProjection(id);
    };
    // Contacts are updated in queue order. Index the temporary rows directly,
    // then restore key order once, before any consumer reads the finished reach.
    auto findContact=[&](int key)->const ReachForecast::Contact * {
        return scratch.contactSeen[key]==generation?&reach.contacts[scratch.contactIndex[key]].second:nullptr;
    };
    auto setContact=[&](int key,ReachForecast::Contact contact) {
        if(scratch.contactSeen[key]==generation) {
            auto &previous=reach.contacts[scratch.contactIndex[key]].second;
            contact.capturePosition=previous.capturePosition;
            contact.captureMovement=previous.captureMovement;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            GetArmyTransitionMovementCost(army,contact.capturePosition,key%count);
        if(contact.capturePosition<0||movement-cost>contact.captureMovement-previousCost||
           (movement-cost==contact.captureMovement-previousCost&&hp>contact.captureHp)) {
            contact.capturePosition=position;contact.captureMovement=movement;contact.captureHp=hp;
        }
    };
    int horizon = 0;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        WatchPlanningProjection(id);
        if (!target || !target->info.enable || id == source->id) return;
        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
            targetIndex[key]=static_cast<int>(reach.targets.size());
            reach.targets.emplace_back(key,capture);
        } else {
            reach.targets[targetIndex[key]].second |= capture;
        }
    };
"######],
        after: r######"            GetArmyTransitionMovementCost(army,contact.capturePosition,key%count);
        if(contact.capturePosition<0||movement-cost>contact.captureMovement-previousCost||
           (movement-cost==contact.captureMovement-previousCost&&hp>contact.captureHp)) {
            contact.capturePosition=position;contact.captureMovement=movement;contact.captureHp=hp;
        }
    };
    int horizon = 0;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        watchProjection(id);
        if (!target || !target->info.enable || id == source->id) return;
        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
            targetIndex[key]=static_cast<int>(reach.targets.size());
            reach.targets.emplace_back(key,capture);
        } else {
            reach.targets[targetIndex[key]].second |= capture;
        }
    };
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
        visited[key]=generation;remaining[key]=seed.movement;health[key]=seed.hp;
        pending.emplace(0,seed.movement,seed.position->id,1);
    }
    while (!pending.empty()) {
        int negative, left, current, breached; std::tie(negative, left, current, breached) = pending.top(); pending.pop();
        horizon = -negative;
        if (left != remaining[(horizon * 2 + breached) * count + current]) continue;
        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        WatchPlanningProjection(current);
        const bool transitOnly=current!=source->id&&movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
        if (current != source->id&&!transitOnly) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0&&!transitOnly) {
            const int key = (2 + breached) * count + current, restored = nextMovement(position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(army->GetMaxStrength(),projectedHp+CombatRecovery(army));
                pending.emplace(-1, restored, current, breached);
            }
"######],
        after: r######"        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
        visited[key]=generation;remaining[key]=seed.movement;health[key]=seed.hp;
        pending.emplace(0,seed.movement,seed.position->id,1);
    }
    while (!pending.empty()) {
        int negative, left, current, breached; std::tie(negative, left, current, breached) = pending.top(); pending.pop();
        horizon = -negative;
        if (left != remaining[(horizon * 2 + breached) * count + current]) continue;
        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        watchProjection(current);
        const bool transitOnly=current!=source->id&&movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
        if (current != source->id&&!transitOnly) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0&&!transitOnly) {
            const int key = (2 + breached) * count + current, restored = nextMovement(position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(army->GetMaxStrength(),projectedHp+CombatRecovery(army));
                pending.emplace(-1, restored, current, breached);
            }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
            scratch.occupancySeen[id]=generation;scratch.occupancyAllowed[id]=allowed;
            return allowed;
        };
        auto &attackRange=scratch.attackRange;attackRange.clear();
        if(!army->IsTransport()&&!transitOnly)FillPlanningAttackRange(owner,army,position,attackRange);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);WatchPlanningProjection(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=findContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                setContact(key,{current,left,projectedHp,occupy,false});
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && canOccupyVacated(target) && position->info.sea==target->info.sea &&
                !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff<=0 &&
                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(owner)))
                mark(targetId,true);
        }
        if (army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (current == source->id && army->hp > army->GetMaxStrength() / 2) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    WatchPlanningProjection(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    // Reserve against landing after the last defender leaves, not only after it has left.
                    if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                        GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                        { mark(id, true); setCapture(horizon*count+id,current,left,projectedHp,1); }
                }
            }
        } else {
            for(int target:attackRange)mark(target,false);
        }
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            const int entryCost=GetArmyTransitionMovementCost(army,current,next);
            if(entryCost>left)continue;
            CArea *target = g_Scene.GetArea(next);
            WatchPlanningProjection(next);
            const bool vacantCapture = !army->IsTransport() && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                entryBudget=std::min(entryBudget,nextMovement(target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= entryCost) {
                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                setCapture(key,current,entryBudget,projectedHp,entryCost);
"######],
        after: r######"                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
            scratch.occupancySeen[id]=generation;scratch.occupancyAllowed[id]=allowed;
            return allowed;
        };
        auto &attackRange=scratch.attackRange;attackRange.clear();
        if(!army->IsTransport()&&!transitOnly)FillPlanningAttackRange(owner,army,position,attackRange);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);watchProjection(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=findContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                setContact(key,{current,left,projectedHp,occupy,false});
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && canOccupyVacated(target) && position->info.sea==target->info.sea &&
                !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff<=0 &&
                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(owner)))
                mark(targetId,true);
        }
        if (army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (current == source->id && army->hp > army->GetMaxStrength() / 2) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    watchProjection(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    // Reserve against landing after the last defender leaves, not only after it has left.
                    if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                        GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                        { mark(id, true); setCapture(horizon*count+id,current,left,projectedHp,1); }
                }
            }
        } else {
            for(int target:attackRange)mark(target,false);
        }
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            const int entryCost=GetArmyTransitionMovementCost(army,current,next);
            if(entryCost>left)continue;
            CArea *target = g_Scene.GetArea(next);
            watchProjection(next);
            const bool vacantCapture = !army->IsTransport() && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                entryBudget=std::min(entryBudget,nextMovement(target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= entryCost) {
                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                setCapture(key,current,entryBudget,projectedHp,entryCost);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    }
    long long totalWeight[2]{};
    auto &targetWeights=projection.targetWeights;
    targetWeights.assign(reach.targets.size(),0);
    auto nextWeightedContact=reach.contacts.begin();
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = g_Scene.GetArea(id);
        WatchPlanningProjection(id);
        if (area->country == country) {
            // Only our targets contribute weight. Other countries' health and
            // movement cannot change it; ownership changes still invalidate it.
            while(nextWeightedContact!=reach.contacts.end()&&nextWeightedContact->first<key)++nextWeightedContact;
            const auto contact=nextWeightedContact!=reach.contacts.end()&&nextWeightedContact->first==key?&nextWeightedContact->second:nullptr;
            CArea *position=contact?g_Scene.GetArea(contact->position):source;
            targetWeights[targetIndex]=ForecastTargetWeight(country,source,army,area,position);
            totalWeight[key/count]+=targetWeights[targetIndex];
        }
    }
"######],
        after: r######"    }
    long long totalWeight[2]{};
    auto &targetWeights=projection.targetWeights;
    targetWeights.assign(reach.targets.size(),0);
    auto nextWeightedContact=reach.contacts.begin();
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = g_Scene.GetArea(id);
        // Every target was observed by reach.mark; its dependency is attached above.
        if (area->country == country) {
            // Only our targets contribute weight. Other countries' health and
            // movement cannot change it; ownership changes still invalidate it.
            while(nextWeightedContact!=reach.contacts.end()&&nextWeightedContact->first<key)++nextWeightedContact;
            const auto contact=nextWeightedContact!=reach.contacts.end()&&nextWeightedContact->first==key?&nextWeightedContact->second:nullptr;
            CArea *position=contact?g_Scene.GetArea(contact->position):source;
            targetWeights[targetIndex]=ForecastTargetWeight(country,source,army,area,position);
            totalWeight[key/count]+=targetWeights[targetIndex];
        }
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"#include <vector>
#include <unordered_map>
#include <array>
#include <memory>

namespace {

using AttackCandidateKey = std::tuple<int, int, int>;
std::set<AttackCandidateKey> g_attackCandidateMarks;
int g_planningDepth = 0;
std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
std::map<std::pair<CCountry *, bool>, int> g_planningIncome;
std::map<CCountry *, bool> g_planningHoard;
struct CachedArmyValue { AIStrategy::PlanningDependency dependency{true}; int value=0; };
struct ArmyValueCache {
    std::unordered_map<const CArmy *,CachedArmyValue> values;
    std::array<std::pair<const CArmy *,CachedArmyValue *>,1024> recent{};
    static size_t Slot(const CArmy *army) {
        const auto address=reinterpret_cast<uintptr_t>(army);
        return ((address>>4)^(address>>14))&1023;
"######],
        after: r######"#include <vector>
#include <unordered_map>
#include <array>
#include <memory>

namespace {

using AttackCandidateKey = std::tuple<int, int, int>;
std::set<AttackCandidateKey> g_attackCandidateMarks;
int g_planningDepth = 0;
std::map<std::tuple<CObjectDef *,CCountry *,int>,ArmyDef *> g_planningDefinitions;
std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
std::map<std::pair<CCountry *, bool>, int> g_planningIncome;
std::map<CCountry *, bool> g_planningHoard;
struct CachedArmyValue { AIStrategy::PlanningDependency dependency{true}; int value=0; };
struct ArmyValueCache {
    std::unordered_map<const CArmy *,CachedArmyValue> values;
    std::array<std::pair<const CArmy *,CachedArmyValue *>,1024> recent{};
    static size_t Slot(const CArmy *army) {
        const auto address=reinterpret_cast<uintptr_t>(army);
        return ((address>>4)^(address>>14))&1023;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"
namespace AIStrategy {
namespace { RangedSafety rangedSafety; }
RangedSafety &BeginSafetyPlanning(CCountry *country) {
    rangedSafety.Reset(country,{},true);
    return rangedSafety;
}
bool PlanningScopeActive() { return g_planningDepth>0; }
PlanningScope::PlanningScope() {
    if (g_planningDepth++ == 0) {
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningAreaValue.clear();
    }
}

PlanningScope::~PlanningScope() {
    if (--g_planningDepth == 0) {
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningAreaValue.clear();
    }
}

bool HasStrategicTargets(CCountry *country) {
    const PlanningTargets targets = GetPlanningTargets(country);
    return targets.strategic || targets.attackable;
}

bool IsRemote(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
"######],
        after: r######"
namespace AIStrategy {
namespace { RangedSafety rangedSafety; }
RangedSafety &BeginSafetyPlanning(CCountry *country) {
    rangedSafety.Reset(country,{},true);
    return rangedSafety;
}
bool PlanningScopeActive() { return g_planningDepth>0; }
PlanningScope::PlanningScope() {
    if (g_planningDepth++ == 0) {
        g_planningDefinitions.clear();
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningAreaValue.clear();
    }
}

PlanningScope::~PlanningScope() {
    if (--g_planningDepth == 0) {
        g_planningDefinitions.clear();
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningAreaValue.clear();
    }
}

ArmyDef *PlanningArmyDefinition(int type,CCountry *country) {
    auto definitions=CObjectDef::Instance();
    if(g_planningDepth<=0)return definitions->GetArmyDef(type,country?country->name:"others");
    // Definitions stay fixed during synchronous action selection. Keep live
    // pointers and discard lookups before the selected action is executed.
    const auto key=std::make_tuple(definitions,country,type);
    const auto found=g_planningDefinitions.find(key);
    if(found!=g_planningDefinitions.end())return found->second;
    ArmyDef *value=definitions->GetArmyDef(type,country?country->name:"others");
    g_planningDefinitions.emplace(key,value);return value;
}

bool HasStrategicTargets(CCountry *country) {
    const PlanningTargets targets = GetPlanningTargets(country);
    return targets.strategic || targets.attackable;
}

bool IsRemote(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"           army->basicAbilities->UsesCombatRadius();
}

int GroundUnitRole(ArmyDef *ability,CCountry *country) {
    if(!ability||ability->IsNavy()||ability->IsAirForce()||ability->IsTransport()||ability->hp<=0)return 0;
    if(ability->attackClass==ARMY_ATTACK_ARTILLERY||ability->attackClass==ARMY_ATTACK_ROCKET||
       ability->targetingMode==ARMY_TARGET_RANGE||ability->UsesCombatRadius())return 3;
    if(ability->retainMovementOnKill||ability->id==TANK||ability->id==HEAVY_TANK)return 2;
    // MOD units need not keep vanilla names or IDs. Compare their actual fire
    // and durability with the same nation's basic infantry, not absolute stats.
    ArmyDef *light=CObjectDef::Instance()->GetArmyDef(INFANTRY,country?country->name:"others");
    if(light&&light!=ability) {
        const double hp=ability->hp/std::max(0.1f,ability->receivedDamageMultiplier);
        const double baseHp=light->hp/std::max(0.1f,light->receivedDamageMultiplier);
        const double fire=(ability->minAttack+ability->maxAttack)*ability->attackMultiplier;
        const double baseFire=(light->minAttack+light->maxAttack)*light->attackMultiplier;
        if(hp>=baseHp*1.5&&fire>=baseFire*1.5)return 2;
    }
    return 1;
}

"######],
        after: r######"           army->basicAbilities->UsesCombatRadius();
}

int GroundUnitRole(ArmyDef *ability,CCountry *country) {
    if(!ability||ability->IsNavy()||ability->IsAirForce()||ability->IsTransport()||ability->hp<=0)return 0;
    if(ability->attackClass==ARMY_ATTACK_ARTILLERY||ability->attackClass==ARMY_ATTACK_ROCKET||
       ability->targetingMode==ARMY_TARGET_RANGE||ability->UsesCombatRadius())return 3;
    if(ability->retainMovementOnKill||ability->id==TANK||ability->id==HEAVY_TANK)return 2;
    // MOD units need not keep vanilla names or IDs. Compare their actual fire
    // and durability with the same nation's basic infantry, not absolute stats.
    ArmyDef *light=PlanningArmyDefinition(INFANTRY,country);
    if(light&&light!=ability) {
        const double hp=ability->hp/std::max(0.1f,ability->receivedDamageMultiplier);
        const double baseHp=light->hp/std::max(0.1f,light->receivedDamageMultiplier);
        const double fire=(ability->minAttack+ability->maxAttack)*ability->attackMultiplier;
        const double baseFire=(light->minAttack+light->maxAttack)*light->attackMultiplier;
        if(hp>=baseHp*1.5&&fire>=baseFire*1.5)return 2;
    }
    return 1;
}

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"        PlanningArea(source->id);PlanningArea(position->id);PlanningArea(target->id);
    }
    if (army->basicAbilities->mobileRetreat || defender->basicAbilities->mobileRetreat) {
        for (int id : {position->id, target->id}) for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n)
            WatchPlanningMovement(g_Scene.GetAdjacentAreaID(id, n));
    }
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
        CCountry *owner = source->country;
        ArmyDef *air = CObjectDef::Instance()->GetArmyDef(AIRSTRIKE_ARMY, owner->name);
        const int bonus = GetMedalLevelRule(AIR_FORCE_MEDAL,
                owner->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const double minimum = std::max(0, (air != nullptr ? air->minAttack : 0) + bonus);
        const double maximum = std::max(minimum, static_cast<double>((air != nullptr ? air->maxAttack : 0) + bonus));
        const auto odds = PredictDiceDamage(static_cast<int>(minimum), static_cast<int>(maximum), 1, 0, 0, 0,
            target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
            defenderHp, false, GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target));
        result.damage = odds.mean; result.safeDamage = odds.safe; result.killChance = odds.lethalLower;
    } else {
        int attack, defence, counterAttack, counterDefence;
"######],
        after: r######"        PlanningArea(source->id);PlanningArea(position->id);PlanningArea(target->id);
    }
    if (army->basicAbilities->mobileRetreat || defender->basicAbilities->mobileRetreat) {
        for (int id : {position->id, target->id}) for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n)
            WatchPlanningMovement(g_Scene.GetAdjacentAreaID(id, n));
    }
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
        CCountry *owner = source->country;
        ArmyDef *air = PlanningArmyDefinition(AIRSTRIKE_ARMY,owner);
        const int bonus = GetMedalLevelRule(AIR_FORCE_MEDAL,
                owner->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const double minimum = std::max(0, (air != nullptr ? air->minAttack : 0) + bonus);
        const double maximum = std::max(minimum, static_cast<double>((air != nullptr ? air->maxAttack : 0) + bonus));
        const auto odds = PredictDiceDamage(static_cast<int>(minimum), static_cast<int>(maximum), 1, 0, 0, 0,
            target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
            defenderHp, false, GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target));
        result.damage = odds.mean; result.safeDamage = odds.safe; result.killChance = odds.lethalLower;
    } else {
        int attack, defence, counterAttack, counterDefence;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r######"class PlanningScope {
public:
    PlanningScope();
    ~PlanningScope();
    PlanningScope(const PlanningScope &) = delete;
    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);
bool CanStageOnAlliedArea(CArea *source, CArea *target, CArmy *army);
bool HasStrategicTargets(CCountry *country);

bool IsRemote(const CArmy *army);
// 0: non-ground, 1: light occupier, 2: assault, 3: ranged support.
int GroundUnitRole(ArmyDef *ability, CCountry *country);
bool IsIsolatedGroundTarget(CCountry *country, CArea *target);
bool IsAirCombat(const CArmy *army);
bool IsFighter(const CArmy *army);
bool IsAttackAircraft(const CArmy *army);
bool IsBomber(const CArmy *army);
bool IsSubmarine(const CArmy *army);
"######],
        after: r######"class PlanningScope {
public:
    PlanningScope();
    ~PlanningScope();
    PlanningScope(const PlanningScope &) = delete;
    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);
bool CanStageOnAlliedArea(CArea *source, CArea *target, CArmy *army);
bool HasStrategicTargets(CCountry *country);
ArmyDef *PlanningArmyDefinition(int type, CCountry *country);

bool IsRemote(const CArmy *army);
// 0: non-ground, 1: light occupier, 2: assault, 3: ranged support.
int GroundUnitRole(ArmyDef *ability, CCountry *country);
bool IsIsolatedGroundTarget(CCountry *country, CArea *target);
bool IsAirCombat(const CArmy *army);
bool IsFighter(const CArmy *army);
bool IsAttackAircraft(const CArmy *army);
bool IsBomber(const CArmy *army);
bool IsSubmarine(const CArmy *army);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    // capacity without changing transit ownership. Both searches observe it.
    return PlanningCanContainArmy(targetArea,army);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost,bool transit) {
    if(reader)reader->WatchTransit(from,attacker);
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
        if(!seaBudgetReady) {
            ArmyDef *transport=CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,attacker->name);
            seaBudget=transport?transport->movement:1;seaBudgetReady=true;
        }
        available=seaBudget;
    }
    if(entryCost<=0||available<entryCost)return false;
    return CanStopAt(target)||(transit&&CanTransitThrough(target));
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    AIStrategy::PlanningMoveContext context(ArmyAreaID,ArmyIndex,futureTurn);
"######],
        after: r######"    // capacity without changing transit ownership. Both searches observe it.
    return PlanningCanContainArmy(targetArea,army);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost,bool transit) {
    if(reader)reader->WatchTransit(from,attacker);
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
        if(!seaBudgetReady) {
            ArmyDef *transport=AIStrategy::PlanningArmyDefinition(CARRIER_ARMY,attacker);
            seaBudget=transport?transport->movement:1;seaBudgetReady=true;
        }
        available=seaBudget;
    }
    if(entryCost<=0||available<entryCost)return false;
    return CanStopAt(target)||(transit&&CanTransitThrough(target));
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    AIStrategy::PlanningMoveContext context(ArmyAreaID,ArmyIndex,futureTurn);
"######,
    },
];
