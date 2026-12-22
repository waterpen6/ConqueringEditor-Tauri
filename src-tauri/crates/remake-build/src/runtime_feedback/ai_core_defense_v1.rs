use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.h", before: &[r######"int InitialRequiredDefense(CCountry *country, int area);
int GarrisonSiteValue(CCountry *country, CArea *area);
int StrategicSiteValue(CArea *area);
bool HasDefenseEmergency(CCountry *country);
int DefensePriority(CCountry *country, int area);
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army);
void NoteRouteCandidate(CArmy *army, int step, int target);
void CommitStrategicMove(CArmy *army, int step);
"######], after: r######"int InitialRequiredDefense(CCountry *country, int area);
int GarrisonSiteValue(CCountry *country, CArea *area);
int StrategicSiteValue(CArea *area);
bool HasDefenseEmergency(CCountry *country);
bool IsCoreDefenseSite(CCountry *country, int area);
bool HasCoreDefenseEmergency(CCountry *country);
int CoreCounterattackValue(CCountry *country, int area);
const std::vector<int> &CoreDefenseTargets(CCountry *country);
bool CoreDefenseMove(CArmy *army, int &target, int &bonus);
int DefensePriority(CCountry *country, int area);
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army);
void NoteRouteCandidate(CArmy *army, int step, int target);
void CommitStrategicMove(CArmy *army, int step);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"using ContactState = std::tuple<CArmy *,int,int,int,int,bool,bool,int,int,int>;
std::vector<std::vector<ContactState>> threatContacts;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, defenseDeadlines, objectiveValues;
std::vector<int> initialDefenseRequirements, initialDefenseDeadlines;
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::unordered_map<std::string, CArmy *> liveArmies;
std::unordered_map<CArmy *,std::string> liveArmyIdentities;
std::unordered_map<std::string,std::vector<CArmy *>> liveIdentityMembers;
"######], after: r######"using ContactState = std::tuple<CArmy *,int,int,int,int,bool,bool,int,int,int>;
std::vector<std::vector<ContactState>> threatContacts;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, defenseDeadlines, objectiveValues;
std::vector<int> initialDefenseRequirements, initialDefenseDeadlines;
CCountry *coreDefenseCountry = nullptr;
std::set<int> coreDefenseSites;
std::vector<int> coreDefenseTargets;
std::map<int, int> coreCounterattacks;
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::unordered_map<std::string, CArmy *> liveArmies;
std::unordered_map<CArmy *,std::string> liveArmyIdentities;
std::unordered_map<std::string,std::vector<CArmy *>> liveIdentityMembers;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"
// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns!=1)return true;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    guards.erase(std::remove_if(guards.begin(),guards.end(),[&](const DefenseUnit &guard){
        return std::find(leaving.begin(),leaving.end(),guard.army)!=leaving.end();
    }),guards.end());
    const auto after=AssessDefense(area,guards,turns,removedSource);
    // Do not pin mobile troops merely to reduce the damage of a site which
    // already falls this enemy turn. Complete reinforcement orders reserve them.
    return after.fall==0||before.fall==1||after.danger<=before.danger;
}

bool HigherPriorityDefense(CArea *source,CArea *target) {
    return source&&target&&source!=target&&source->country==target->country&&
        DefenseDeadline(target->country,target->id)==1&&
        GarrisonSiteValue(target->country,target)>GarrisonSiteValue(source->country,source)&&
        AssessDefense(target,StationedDefense(target),1).fall==1;
}

int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns!=1)return 0;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const auto after=AssessDefense(area,guards,turns,removedSource);
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*std::max(0,after.danger-before.danger)/1024);
}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    const auto before = std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]);
"######], after: r######"
// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    const bool core=IsCoreDefenseSite(area->country,area->id);
    if(turns!=1&&!(core&&turns==2))return true;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    guards.erase(std::remove_if(guards.begin(),guards.end(),[&](const DefenseUnit &guard){
        return std::find(leaving.begin(),leaving.end(),guard.army)!=leaving.end();
    }),guards.end());
    const auto after=AssessDefense(area,guards,turns,removedSource);
    // Do not pin mobile troops merely to reduce the damage of a site which
    // already falls this enemy turn. Complete reinforcement orders reserve them.
    if(core)return after.fall==0||(before.fall>0&&after.fall>before.fall)||after.danger<before.danger;
    return after.fall==0||before.fall==1||after.danger<=before.danger;
}

bool HigherPriorityDefense(CArea *source,CArea *target) {
    return source&&target&&source!=target&&source->country==target->country&&
        (DefenseDeadline(target->country,target->id)==1||
         (IsCoreDefenseSite(target->country,target->id)&&DefenseDeadline(target->country,target->id)==2))&&
        GarrisonSiteValue(target->country,target)>GarrisonSiteValue(source->country,source)&&
        AssessDefense(target,StationedDefense(target),DefenseDeadline(target->country,target->id)).fall>0;
}

int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    const bool core=IsCoreDefenseSite(area->country,area->id);
    if(turns!=1&&!(core&&turns==2))return 0;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const auto after=AssessDefense(area,guards,turns,removedSource);
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*(core?4:1)*
        std::max(0,after.danger-before.danger)/1024);
}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    const auto before = std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
"######], after: r######"        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
    coreDefenseCountry=nullptr;coreDefenseSites.clear();coreDefenseTargets.clear();coreCounterattacks.clear();
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
"######], after: r######"    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

static void RefreshCoreDefense(CCountry *country) {
    std::set<int> candidates(country->areaIdList.begin(),country->areaIdList.end());
    // Existing homeland memory also identifies lost core sites in old saves.
    for(const auto &home:longCampaigns[country->id].ground.homeland)candidates.insert(home.first);
    for(const auto &plan:campaignPlans[country->id])
        if(plan.kind==0&&plan.expires>=Round())candidates.insert(plan.area);
    int highest=0,highestOwned=0;
    for(int id:candidates) {
        CArea *area=g_Scene.GetArea(id);
        if(StrategicSiteValue(area)>0) {
            const int value=IntrinsicAreaValue(area);
            highest=std::max(highest,value);
            if(area->country==country)highestOwned=std::max(highestOwned,value);
        }
    }
    std::set<int> sites,targets;
    std::map<int,int> counterattacks;
    for(int id:candidates) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable)continue;
        const int maximum=area->country==country?highestOwned:highest;
        if(maximum<=0||IntrinsicAreaValue(area)!=maximum)continue;
        sites.insert(id);
        const int value=std::min(12000,1200+maximum/2);
        if(area->country!=country) {
            bool connected=false;
            for(int from:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *neighbor=g_Scene.GetArea(from);
                if(neighbor&&neighbor->info.enable&&neighbor->country==country)connected=true;
            }
            // Distant lost territory keeps the normal reconquest campaign;
            // it must not freeze every local front without a counterattack entry.
            if(connected&&IsEnemy(country,area)) {targets.insert(id);counterattacks[id]=value;}
            continue;
        }
        if(!threats[id].capture&&!threats[id].nextCapture&&
           (!AirborneThreat(area)||AssessDefense(area,StationedDefense(area),2).fall==0))continue;
        targets.insert(id);
        for(int horizon=0;horizon<2;++horizon)for(const auto &contact:EnemyContactView(id,horizon)) {
            CArea *source=contact.source;
            if(!source||!source->info.enable||!IsEnemy(country,source))continue;
            targets.insert(source->id);
            counterattacks[source->id]=std::max(counterattacks[source->id],value);
        }
    }
    const std::vector<int> ordered(targets.begin(),targets.end());
    const bool changed=coreDefenseCountry!=country||sites!=coreDefenseSites||
        ordered!=coreDefenseTargets||counterattacks!=coreCounterattacks;
    coreDefenseCountry=country;coreDefenseSites=std::move(sites);
    coreDefenseTargets=ordered;coreCounterattacks=std::move(counterattacks);
    // Attack, movement and campaign caches all observe this rare doctrine change.
    if(changed)PlanningRulesChanged();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"    ThreatSnapshots previousThreats;
    UpdateThreats(count,&previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
"######], after: r######"    ThreatSnapshots previousThreats;
    UpdateThreats(count,&previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    RefreshCoreDefense(country);
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"    }
    auto &plans = campaignPlans[country->id];
    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        // Defensive objectives are derived again from the next enemy turn.
        // Saved two-turn reservations must not keep a now-safe rear tile alive.
        return plan.kind == 0 || !target || !target->info.enable || plan.expires < Round() ||
               !OffensiveObjective(country, target);
    }), plans.end());
    const int ordinary=OrdinaryGuardPower(country);
"######], after: r######"    }
    auto &plans = campaignPlans[country->id];
    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        // A lost core remains a counterattack objective. Safe owned sites are
        // still rebuilt, so an old reservation cannot keep the rear mobilized.
        if(target&&target->info.enable&&plan.expires>=Round()&&plan.kind==0&&
           IsCoreDefenseSite(country,target->id)&&IsEnemy(country,target))return false;
        return plan.kind == 0 || !target || !target->info.enable || plan.expires < Round() ||
               !OffensiveObjective(country, target);
    }), plans.end());
    const int ordinary=OrdinaryGuardPower(country);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"        defenseNeeds[id] = danger.fall?std::max(ordinary,required-AreaStrength(area)):0;
        defenseRequirements[id] = required;
        defensePriorities[id] = static_cast<int>(std::min(8000LL,std::max(importance,GarrisonSiteValue(country,area))*
                static_cast<long long>(danger.danger)/1024));
        plans.push_back({id, 0, Round(), Round() + 1, required});
    }
    for(int id:country->areaIdList) {
        if(previousRequirements[id]!=defenseRequirements[id]||previousDeadlines[id]!=defenseDeadlines[id]||
           previousNeeds[id]!=defenseNeeds[id]||previousPriorities[id]!=defensePriorities[id])PlanningDefenseChanged(id);
"######], after: r######"        defenseNeeds[id] = danger.fall?std::max(ordinary,required-AreaStrength(area)):0;
        defenseRequirements[id] = required;
        defensePriorities[id] = static_cast<int>(std::min(8000LL,std::max(importance,GarrisonSiteValue(country,area))*
                static_cast<long long>(danger.danger)/1024));
        plans.push_back({id, 0, Round(), Round() + (IsCoreDefenseSite(country,id)?3:1), required});
    }
    for(int id:country->areaIdList) {
        if(previousRequirements[id]!=defenseRequirements[id]||previousDeadlines[id]!=defenseDeadlines[id]||
           previousNeeds[id]!=defenseNeeds[id]||previousPriorities[id]!=defensePriorities[id])PlanningDefenseChanged(id);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int importance = objectiveValues[id];
    const int concentration = importance >= 2000 ? 100 : importance >= 500 ? 70 : 35;
    return std::min(threat.possible, std::max(threat.likely,
        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
"######], after: r######"    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int importance = objectiveValues[id];
    const int concentration = IsCoreDefenseSite(country,id)||importance >= 2000 ? 100 : importance >= 500 ? 70 : 35;
    return std::min(threat.possible, std::max(threat.likely,
        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"    WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
"######], after: r######"    WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (IsCoreDefenseSite(country,id)?100:objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
    return std::min(8000,160+IntrinsicAreaValue(area));
}
int GarrisonSiteValue(CCountry *country, CArea *area) {
    return country&&area&&area->country==country?StrategicSiteValue(area):0;
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
    if (country != planningCountry) return false;
    for (int id : country->areaIdList)
        if (defenseDeadlines[id] > 0 && defenseNeeds[id] > 0) return true;
    return false;
}
"######], after: r######"        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
    return std::min(8000,160+IntrinsicAreaValue(area));
}
int GarrisonSiteValue(CCountry *country, CArea *area) {
    return country&&area&&area->country==country?
        StrategicSiteValue(area)*(IsCoreDefenseSite(country,area->id)?4:1):0;
}
bool IsCoreDefenseSite(CCountry *country,int area) {
    WatchPlanningRules();
    return country&&country==coreDefenseCountry&&coreDefenseSites.count(area)!=0;
}
bool HasCoreDefenseEmergency(CCountry *country) {
    WatchPlanningRules();
    return country&&country==coreDefenseCountry&&!coreDefenseTargets.empty();
}
int CoreCounterattackValue(CCountry *country,int area) {
    WatchPlanningRules();
    if(country!=coreDefenseCountry)return 0;
    const auto found=coreCounterattacks.find(area);
    return found==coreCounterattacks.end()?0:found->second;
}
const std::vector<int> &CoreDefenseTargets(CCountry *country) {
    WatchPlanningRules();
    static const std::vector<int> empty;
    return country==coreDefenseCountry?coreDefenseTargets:empty;
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
    if (country != planningCountry) return false;
    if(HasCoreDefenseEmergency(country))return true;
    for (int id : country->areaIdList)
        if (defenseDeadlines[id] > 0 && defenseNeeds[id] > 0) return true;
    return false;
}
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"    restoreOrder(operationTargets,changedTargets);restoreOrder(operationDeployments,changedDeployments);
    previousAreaOrder=areaOrder;
    }
    const auto &targets=operationTargets,&deployments=operationDeployments;
    std::vector<Operation> ranked;
    std::map<int,Operation> initialAttacks;
    // Membership only: candidate and tie order still comes from the ordered groups.
    static AllocatedArmies allocated;
    allocated.clear();
    // Price the attacks before reserving guards, so a useful assault unit is not
    // treated as free merely because defense happens to run first.
    for(const auto &entry:targets) {
        auto operation=EvaluateOperation(g_Scene.GetArea(entry.first),entry.second,allocated,false);
        for(const auto &unit:operation.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,operation.value);
        }
"######], after: r######"    restoreOrder(operationTargets,changedTargets);restoreOrder(operationDeployments,changedDeployments);
    previousAreaOrder=areaOrder;
    }
    const auto &targets=operationTargets,&deployments=operationDeployments;
    const bool coreEmergency=HasCoreDefenseEmergency(country);
    std::vector<Operation> ranked;
    std::map<int,Operation> initialAttacks;
    // Membership only: candidate and tie order still comes from the ordered groups.
    static AllocatedArmies allocated;
    allocated.clear();
    // Price the attacks before reserving guards, so a useful assault unit is not
    // treated as free merely because defense happens to run first.
    for(const auto &entry:targets) {
        if(coreEmergency&&CoreCounterattackValue(country,entry.first)<=0)continue;
        auto operation=EvaluateOperation(g_Scene.GetArea(entry.first),entry.second,allocated,false);
        for(const auto &unit:operation.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,operation.value);
        }
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"    }
    for(const auto &entry:deployments) {
        CArea *target=g_Scene.GetArea(entry.first);
        if(target->country==country)continue;
        const auto capture=EvaluateOperation(target,entry.second,allocated,true);
        for(const auto &unit:capture.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,capture.value);
        }
    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0,fixedPower=0,quota=0;
        std::vector<Participant> candidates,chosen;
        std::vector<DefenseUnit> guards;
        DefenseForecast forecast;
    };
    std::vector<DefenseSite> sites;
    for(const auto &entry:deployments) {
        CArea *area=g_Scene.GetArea(entry.first);
        if(!area||area->country!=country||DefenseDeadline(country,area->id)!=1||
           RequiredDefense(country,area->id)<=0)continue;
        DefenseSite site;site.area=area;site.turns=DefenseDeadline(country,area->id);
        site.weight=std::max(80,GarrisonSiteValue(country,area));
        site.freeSlots=std::max(0,GetAreaUnitCapacity(area->id)-GetAreaOccupiedUnitCount(area));
        for(const auto &candidate:entry.second) {
            CArmy *army=candidate.army;
            const bool stationed=candidate.source->id==area->id;
            const auto prior=previousGarrisons.find(army);
            const bool prepared=prior!=previousGarrisons.end()&&prior->second.target==area->id;
            if(site.turns==2&&!stationed&&candidate.waitable&&!prepared)continue;
            const int step=candidate.round==0?area->id:
                (candidate.waitable&&prepared?candidate.source->id:candidate.staging);
            if(!stationed&&(army->IsTransport()||NeedsRecovery(army)||candidate.round>=site.turns||site.freeSlots<=0||
                (!prepared&&(!army->active||army->movement<=0))||
"######], after: r######"    }
    for(const auto &entry:deployments) {
        CArea *target=g_Scene.GetArea(entry.first);
        if(target->country==country)continue;
        if(coreEmergency&&CoreCounterattackValue(country,entry.first)<=0)continue;
        const auto capture=EvaluateOperation(target,entry.second,allocated,true);
        for(const auto &unit:capture.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,capture.value);
        }
    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0,fixedPower=0,quota=0;
        bool core=false;
        std::vector<Participant> candidates,chosen;
        std::vector<DefenseUnit> guards;
        DefenseForecast forecast;
    };
    std::vector<DefenseSite> sites;
    for(const auto &entry:deployments) {
        CArea *area=g_Scene.GetArea(entry.first);
        if(!area||area->country!=country||
           (DefenseDeadline(country,area->id)!=1&&!(IsCoreDefenseSite(country,area->id)&&DefenseDeadline(country,area->id)==2))||
           RequiredDefense(country,area->id)<=0)continue;
        DefenseSite site;site.area=area;site.turns=DefenseDeadline(country,area->id);
        site.core=IsCoreDefenseSite(country,area->id);
        site.weight=std::max(80,GarrisonSiteValue(country,area));
        site.freeSlots=std::max(0,GetAreaUnitCapacity(area->id)-GetAreaOccupiedUnitCount(area));
        for(const auto &candidate:entry.second) {
            CArmy *army=candidate.army;
            const bool stationed=candidate.source->id==area->id;
            const auto prior=previousGarrisons.find(army);
            const bool prepared=prior!=previousGarrisons.end()&&prior->second.target==area->id;
            if(site.turns==2&&!site.core&&!stationed&&candidate.waitable&&!prepared)continue;
            const int step=candidate.round==0?area->id:
                (candidate.waitable&&prepared?candidate.source->id:candidate.staging);
            if(!stationed&&(army->IsTransport()||NeedsRecovery(army)||candidate.round>=site.turns||site.freeSlots<=0||
                (!prepared&&(!army->active||army->movement<=0))||
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"    auto canDepart=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source==site.area)return true;
        auto leaving=departures[unit.source];leaving.push_back(unit.army);
        if(DefenseAllowsDeparture(unit.source,leaving))return true;
        if(site.turns!=1)return false;
        if(unit.source->armyCount>static_cast<int>(leaving.size())||HigherPriorityDefense(unit.source,site.area))return true;
        const auto source=defensiveSites.find(unit.source);
        if(source==defensiveSites.end())return false;
        std::vector<DefenseUnit> replacement;
        for(const auto &guard:source->second->chosen)if(guard.source!=unit.source&&guard.round==0)
"######], after: r######"    auto canDepart=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source==site.area)return true;
        auto leaving=departures[unit.source];leaving.push_back(unit.army);
        if(DefenseAllowsDeparture(unit.source,leaving))return true;
        if(site.turns!=1&&!site.core)return false;
        if((!IsCoreDefenseSite(country,unit.source->id)&&unit.source->armyCount>static_cast<int>(leaving.size()))||
           HigherPriorityDefense(unit.source,site.area))return true;
        const auto source=defensiveSites.find(unit.source);
        if(source==defensiveSites.end())return false;
        std::vector<DefenseUnit> replacement;
        for(const auto &guard:source->second->chosen)if(guard.source!=unit.source&&guard.round==0)
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"            const auto unit=site.chosen[index];if(fixedGuard(unit,site))continue;
            auto guards=site.guards;guards.erase(guards.begin()+index);
            const auto reduced=AssessDefense(site.area,guards,site.turns);
            if(reduced.danger>site.forecast.danger)continue;
            allocated.erase(unit.army);releaseDeparture(unit,site);
            site.power-=ArmyPower(unit.army);site.arriving-=unit.source!=site.area;
            site.chosen.erase(site.chosen.begin()+index);site.guards=std::move(guards);site.forecast=reduced;
        }
"######], after: r######"            const auto unit=site.chosen[index];if(fixedGuard(unit,site))continue;
            auto guards=site.guards;guards.erase(guards.begin()+index);
            const auto reduced=AssessDefense(site.area,guards,site.turns);
            if(reduced.danger>site.forecast.danger)continue;
            if(site.core&&reduced.fall>0&&site.forecast.fall>0&&
               reduced.fall<=site.forecast.fall&&reduced.danger>=site.forecast.danger)continue;
            allocated.erase(unit.army);releaseDeparture(unit,site);
            site.power-=ArmyPower(unit.army);site.arriving-=unit.source!=site.area;
            site.chosen.erase(site.chosen.begin()+index);site.guards=std::move(guards);site.forecast=reduced;
        }
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"        }
        site.fixedPower=site.power;site.quota=site.power;
        site.forecast=AssessDefense(site.area,site.guards,site.turns);
    }
    // Match coverage before filling any one stronghold. Shares are calculated per
    // connected reinforcement pool, so unreachable fronts cannot spend its budget.
    for(int deadline=1;deadline<=2;++deadline) {
        std::vector<GarrisonShare> shares;
        std::vector<int> indices;
        std::vector<GarrisonUnit> units;
        std::map<CArmy *,int> unitIndex;
        std::vector<GarrisonEdge> edges;
        std::map<std::pair<int,int>,Participant> participants;
        for(size_t id=0;id<sites.size();++id) {
            auto &site=sites[id];
            if(site.turns!=deadline||site.forecast.fall==0)continue;
            const int target=static_cast<int>(shares.size());
            const int need=std::max(1,RequiredDefense(country,site.area->id)-site.fixedPower);
            shares.emplace_back(site.area->id,need,need);shares.back().freeSlots=site.freeSlots;
"######], after: r######"        }
        site.fixedPower=site.power;site.quota=site.power;
        site.forecast=AssessDefense(site.area,site.guards,site.turns);
    }
    // A threatened national core gets the reachable reserve before peripheral
    // sites share what remains. Equal-value cores still share their own pool.
    for(int tier=0;tier<2;++tier)for(int deadline=1;deadline<=2;++deadline) {
        std::vector<GarrisonShare> shares;
        std::vector<int> indices;
        std::vector<GarrisonUnit> units;
        std::map<CArmy *,int> unitIndex;
        std::vector<GarrisonEdge> edges;
        std::map<std::pair<int,int>,Participant> participants;
        for(size_t id=0;id<sites.size();++id) {
            auto &site=sites[id];
            if(site.core!=(tier==0))continue;
            if(site.turns!=deadline||site.forecast.fall==0)continue;
            const int target=static_cast<int>(shares.size());
            const int need=std::max(1,RequiredDefense(country,site.area->id)-site.fixedPower);
            shares.emplace_back(site.area->id,need,need);shares.back().freeSlots=site.freeSlots;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"            }
            if(roster.arriving>freeSlots||navy>AREA_NAVY_LIMIT||land>AREA_TROOP_LIMIT||
                (navy==AREA_NAVY_LIMIT&&land>0))return false;
            for(const auto &entry:leaving)if(!DefenseAllowsDeparture(entry.first,entry.second)&&
                (site.turns!=1||(entry.first->armyCount<=static_cast<int>(entry.second.size())&&
                 !HigherPriorityDefense(entry.first,site.area))))return false;
            ++evaluations;roster.forecast=AssessDefense(site.area,guards,site.turns);
            if(roster.forecast.danger<site.forecast.danger&&
               (best.cost==std::numeric_limits<int>::max()||roster.forecast.danger<best.forecast.danger||
"######], after: r######"            }
            if(roster.arriving>freeSlots||navy>AREA_NAVY_LIMIT||land>AREA_TROOP_LIMIT||
                (navy==AREA_NAVY_LIMIT&&land>0))return false;
            for(const auto &entry:leaving)if(!DefenseAllowsDeparture(entry.first,entry.second)&&
                ((site.turns!=1&&!site.core)||((IsCoreDefenseSite(country,entry.first->id)||
                 entry.first->armyCount<=static_cast<int>(entry.second.size()))&&
                 !HigherPriorityDefense(entry.first,site.area))))return false;
            ++evaluations;roster.forecast=AssessDefense(site.area,guards,site.turns);
            if(roster.forecast.danger<site.forecast.danger&&
               (best.cost==std::numeric_limits<int>::max()||roster.forecast.danger<best.forecast.danger||
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"    {
    MAP_TIMING_SCOPE("ai-operations-rank");
    for (const auto &entry : deployments) {
        if(g_Scene.GetArea(entry.first)->country==country)continue;
        auto operation = EvaluateOperation(g_Scene.GetArea(entry.first), entry.second, allocated,true);
        if (operation.value > 0) ranked.push_back(std::move(operation));
    }
    for (const auto &entry : targets) {
        CArea *target = g_Scene.GetArea(entry.first);
        auto operation = sites.empty() ? std::move(initialAttacks.at(entry.first)) : EvaluateOperation(target, entry.second, allocated,false);
        if (operation.value > 0) ranked.push_back(std::move(operation));
        else {
"######], after: r######"    {
    MAP_TIMING_SCOPE("ai-operations-rank");
    for (const auto &entry : deployments) {
        if(g_Scene.GetArea(entry.first)->country==country)continue;
        if(coreEmergency&&CoreCounterattackValue(country,entry.first)<=0)continue;
        auto operation = EvaluateOperation(g_Scene.GetArea(entry.first), entry.second, allocated,true);
        if (operation.value > 0) ranked.push_back(std::move(operation));
    }
    for (const auto &entry : targets) {
        if(coreEmergency&&CoreCounterattackValue(country,entry.first)<=0)continue;
        CArea *target = g_Scene.GetArea(entry.first);
        auto operation = sites.empty() ? std::move(initialAttacks.at(entry.first)) : EvaluateOperation(target, entry.second, allocated,false);
        if (operation.value > 0) ranked.push_back(std::move(operation));
        else {
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
    }
    AddFrontlineRecruitment(country,areaOrder);
}
bool GarrisonReserved(CArmy *army) {
    auto order=garrisons.find(army);
    if(order==garrisons.end()||DefenseDeadline(planningCountry,order->second.target)<=0)return false;
"######], after: r######"            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
    }
    if(!coreEmergency)AddFrontlineRecruitment(country,areaOrder);
}
bool GarrisonReserved(CArmy *army) {
    auto order=garrisons.find(army);
    if(order==garrisons.end()||DefenseDeadline(planningCountry,order->second.target)<=0)return false;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r######"    owner=country;
    ownerId=country->id;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if (!settled && !newRound) return;
    settled=false;
    while(roadCells>524288&&!roads.empty()) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
"######], after: r######"    owner=country;
    ownerId=country->id;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if(HasCoreDefenseEmergency(country)) {
        plan.assignments.clear();plan.reserveMoney=plan.reserveIndustry=0;plan.production=-1;
        activeGoal=CampaignGoal{};settled=true;
        return;
    }
    if (!settled && !newRound) return;
    settled=false;
    while(roadCells>524288&&!roads.empty()) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r######"    return a->second.role==CampaignRole::Fire?continuity*5/4:continuity;
}
bool MobilizeIdleArmy(CArmy *army,int &target,int &bonus) {
    if(!owner||!army||army->country!=owner||GarrisonReserved(army))return false;
    for(const auto &attack:AttackOptions(army))if(attack.second>0)return false;
    // Called only after all scored attacks and assigned moves failed. An old
    // legal-but-unprofitable order must not consume the rest of this turn.
    return MobilizeRear(army,target,bonus,nullptr,nullptr,true);
"######], after: r######"    return a->second.role==CampaignRole::Fire?continuity*5/4:continuity;
}
bool MobilizeIdleArmy(CArmy *army,int &target,int &bonus) {
    if(!owner||!army||army->country!=owner||GarrisonReserved(army))return false;
    if(HasCoreDefenseEmergency(owner))return CoreDefenseMove(army,target,bonus);
    for(const auto &attack:AttackOptions(army))if(attack.second>0)return false;
    // Called only after all scored attacks and assigned moves failed. An old
    // legal-but-unprofitable order must not consume the rest of this turn.
    return MobilizeRear(army,target,bonus,nullptr,nullptr,true);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r######"    }
    return step;
}

bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner||NeedsRecovery(army))return false;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return false;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    struct Result { bool offered=false,written=false,fronts=false;int target=-1,bonus=0; };
    auto compute=[&]() {
"######], after: r######"    }
    return step;
}

bool CoreDefenseMove(CArmy *army,int &target,int &bonus) {
    if(!owner||!army||army->country!=owner||!HasCoreDefenseEmergency(owner)||
       !army->active||army->movement<=0||army->IsTransport()||NeedsRecovery(army)||GarrisonReserved(army))return false;
    CArea *source=PlanningArea(PlanningArmyArea(army));
    if(!source||!DefenseAllowsDeparture(source,{army}))return false;
    int chosen=-1,bestTime=Unreachable,bestValue=0;
    for(int id:CoreDefenseTargets(owner)) {
        CArea *objective=PlanningArea(id);
        if(!objective||objective==source)continue;
        const bool defend=objective->country==owner;
        if(defend&&DefenseNeed(owner,id)<=0)continue;
        if(!defend&&objective->armyCount>0&&PlanningAttackReach(owner,army,source,objective))continue;
        const auto route=RouteTo(army,id);
        if(route.time==Unreachable||route.step<0||route.step==source->id||
           !PlanningCanMove(source->id,route.step,source->GetArmyIdx(army)))continue;
        const int value=defend?GarrisonSiteValue(owner,objective):CoreCounterattackValue(owner,id);
        if(chosen<0||(defend&&DefenseDeadline(owner,id)==1&&bestTime>100)||
           static_cast<long long>(value)*(100+bestTime)>static_cast<long long>(bestValue)*(100+route.time)) {
            chosen=route.step;bestTime=route.time;bestValue=value;
        }
    }
    if(chosen<0)return false;
    target=chosen;bonus=4000+std::min(6000,bestValue);
    return true;
}

bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner||NeedsRecovery(army))return false;
    if(HasCoreDefenseEmergency(owner))return CoreDefenseMove(army,target,bonus);
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return false;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    struct Result { bool offered=false,written=false,fronts=false;int target=-1,bonus=0; };
    auto compute=[&]() {
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"            const int exposure = DepartureRisk(source, army) + AssignedActionCost(army, target->id);
            score -= oldThreat > 0 ? static_cast<int>(exposure * static_cast<long long>(newThreat) / oldThreat) : exposure;
        }
    }
    return score;
}

int ConstrainAttackValue(CArea *source, CArmy *army, CArea *target,
                         const BattleEstimate &forecast, int value) {
    if (value <= 0) return value;
    const bool reliableKill = target->armyCount == 1 && forecast.killChance >= 0.90 && forecast.deathChance <= 0.10;
    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const bool mayAdvance=target->armyCount==1&&forecast.killChance>0&&army->basicAbilities->canOccupy&&
        !army->basicAbilities->UsesAirstrikeAttack()&&army->basicAbilities->stackSplashFalloff<=0&&
"######], after: r######"            const int exposure = DepartureRisk(source, army) + AssignedActionCost(army, target->id);
            score -= oldThreat > 0 ? static_cast<int>(exposure * static_cast<long long>(newThreat) / oldThreat) : exposure;
        }
    }
    score += static_cast<int>(CoreCounterattackValue(source->country,target->id)*
        static_cast<long long>(std::min(defendingHp,forecast.damage))/defendingHp);
    return score;
}

int ConstrainAttackValue(CArea *source, CArmy *army, CArea *target,
                         const BattleEstimate &forecast, int value) {
    if (value <= 0) return value;
    if(HasCoreDefenseEmergency(source->country)&&CoreCounterattackValue(source->country,target->id)<=0)return 0;
    const bool reliableKill = target->armyCount == 1 && forecast.killChance >= 0.90 && forecast.deathChance <= 0.10;
    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const bool mayAdvance=target->armyCount==1&&forecast.killChance>0&&army->basicAbilities->canOccupy&&
        !army->basicAbilities->UsesAirstrikeAttack()&&army->basicAbilities->stackSplashFalloff<=0&&
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"}

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value, bool reinforcement) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!reinforcement&&!DefenseAllowsDeparture(source,{army})&&
       (!(GarrisonReserved(army)&&GarrisonTransfer(army,target->id))||
        (source->armyCount<=1&&!HigherPriorityDefense(source,target))))return 0;
    const bool exposed=ExpectedEnemyPower(source->country,target->id)>0||
        (source->armyCount==1&&ForecastPower(source->country,source->id)>0);
    if(exposed||IsRemote(army)) {
        const int before=rangedSafety.Damage(source,army);
"######], after: r######"}

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value, bool reinforcement) {
    if (value <= 0) return value;
    if(!reinforcement&&source!=target&&HasCoreDefenseEmergency(source->country)&&!GarrisonTransfer(army,target->id)) {
        int step=-1,bonus=0;
        if(!CoreDefenseMove(army,step,bonus)||step!=target->id) {
            // Preserve an endangered unit's existing retreat and recovery path.
            const int danger=rangedSafety.Damage(source,army);
            if(target->country!=source->country||(!NeedsRecovery(army)&&danger<army->hp)||
               rangedSafety.ArrivalDamage(target,army)>=danger)return 0;
        }
    }
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!reinforcement&&!DefenseAllowsDeparture(source,{army})&&
       (!(GarrisonReserved(army)&&GarrisonTransfer(army,target->id))||
        ((IsCoreDefenseSite(source->country,source->id)||source->armyCount<=1)&&!HigherPriorityDefense(source,target))))return 0;
    const bool exposed=ExpectedEnemyPower(source->country,target->id)>0||
        (source->armyCount==1&&ForecastPower(source->country,source->id)>0);
    if(exposed||IsRemote(army)) {
        const int before=rangedSafety.Damage(source,army);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r######"    }
    return false;
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false, bool immediateAssault = false) {
    if(!card||immediateAssault||!target||target->armyCount!=1||!IsEnemy(country,target)||
       (card->id!=AIR_STRIKE_CARD&&card->id!=BOMBER_CARD)||!GroundAirAvailable(country)||
       !GroundFoughtHere(country,target->id)||GroundAttackAvailable(country,target->id)||
       country->money<4LL*std::max(0,country->GetCardPrice(card))||
"######], after: r######"    }
    return false;
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false, bool immediateAssault = false) {
    if(HasCoreDefenseEmergency(country)&&(!target||CoreCounterattackValue(country,target->id)<=0))return 0;
    if(!card||immediateAssault||!target||target->armyCount!=1||!IsEnemy(country,target)||
       (card->id!=AIR_STRIKE_CARD&&card->id!=BOMBER_CARD)||!GroundAirAvailable(country)||
       !GroundFoughtHere(country,target->id)||GroundAttackAvailable(country,target->id)||
       country->money<4LL*std::max(0,country->GetCardPrice(card))||
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r######"    return std::max(0,required-power);
}

void ChooseSeaAssaultPurchase(CCountry *country,ActionNode &action,int &best) {
    if(best>20&&DefenseNeed(country,action.targetAreaId)>0)return;
    CardDef *carrier=CObjectDef::Instance()->GetCardDef(CARRIER_CARD,country);
    const bool canBuyTransport=carrier&&carrier->type==STRATEGY_TYPE_CARD&&country->CanBuyCard(carrier);
    struct Candidate { CArmy *army; CArea *area; SeaAssaultRoute route; };
"######], after: r######"    return std::max(0,required-power);
}

void ChooseSeaAssaultPurchase(CCountry *country,ActionNode &action,int &best) {
    if(HasCoreDefenseEmergency(country))return;
    if(best>20&&DefenseNeed(country,action.targetAreaId)>0)return;
    CardDef *carrier=CObjectDef::Instance()->GetCardDef(CARRIER_CARD,country);
    const bool canBuyTransport=carrier&&carrier->type==STRATEGY_TYPE_CARD&&country->CanBuyCard(carrier);
    struct Candidate { CArmy *army; CArea *area; SeaAssaultRoute route; };
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r######"                for (int target : PlanningRadiusAreas(area, country->AirstrikeRadius())) targets.insert(target);
            }
            for (int id : targets) {
                CArea *target = g_Scene.GetArea(id);
                if (!IsCaptureObjective(country,target)||target->armyCount>0||target->info.sea||
                    (target->info.constructionType==NO_CONSTRUCTION&&target->info.areaType==NORMAL)||
                    !GroundFoughtHere(country,id)||GroundOccupierAvailable(country,id,false)||
                    country->money<4LL*std::max(0,country->GetCardPrice(card))||
"######], after: r######"                for (int target : PlanningRadiusAreas(area, country->AirstrikeRadius())) targets.insert(target);
            }
            for (int id : targets) {
                CArea *target = g_Scene.GetArea(id);
                if(HasCoreDefenseEmergency(country)&&CoreCounterattackValue(country,id)<=0)continue;
                if (!IsCaptureObjective(country,target)||target->armyCount>0||target->info.sea||
                    (target->info.constructionType==NO_CONSTRUCTION&&target->info.areaType==NORMAL)||
                    !GroundFoughtHere(country,id)||GroundOccupierAvailable(country,id,false)||
                    country->money<4LL*std::max(0,country->GetCardPrice(card))||
"###### },
];
