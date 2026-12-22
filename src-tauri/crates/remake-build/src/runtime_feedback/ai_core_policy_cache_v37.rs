use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"bool objectivesReady=false;
std::vector<Threat> threats;
using ContactState = std::tuple<CArmy *,int,int,int,int,bool,bool,int,int,int>;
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

void RefreshLiveIdentity(CArmy *army,bool live) {
    const char *identity=live?GetArmyInstanceId(army):nullptr;
    auto previous=liveArmyIdentities.find(army);
    if(previous!=liveArmyIdentities.end()) {
        if(identity&&previous->second==identity)return;
"######],
        after: r######"bool objectivesReady=false;
std::vector<Threat> threats;
using ContactState = std::tuple<CArmy *,int,int,int,int,bool,bool,int,int,int>;
std::vector<std::vector<ContactState>> threatContacts;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, defenseDeadlines, objectiveValues;
std::vector<int> initialDefenseRequirements, initialDefenseDeadlines;
CCountry *coreDefenseCountry = nullptr;
std::set<int> coreDefenseSites;
std::vector<int> coreDefenseTargets;
std::map<int, int> coreCounterattacks;
PlanningDependency coreDefenseDependency{true};

void WatchCoreDefense() {
    // A policy update does not change physical movement or combat rules.
    // Initialize even before the first policy publication so early readers
    // are notified when RefreshCoreDefense computes this country's state.
    if(!coreDefenseDependency.IsCurrent()) {
        PlanningReadScope publish(coreDefenseDependency,false);
    }
    coreDefenseDependency.Valid();
}
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::unordered_map<std::string, CArmy *> liveArmies;
std::unordered_map<CArmy *,std::string> liveArmyIdentities;
std::unordered_map<std::string,std::vector<CArmy *>> liveIdentityMembers;

void RefreshLiveIdentity(CArmy *army,bool live) {
    const char *identity=live?GetArmyInstanceId(army):nullptr;
    auto previous=liveArmyIdentities.find(army);
    if(previous!=liveArmyIdentities.end()) {
        if(identity&&previous->second==identity)return;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    else {
        // The committed roster already closes the gap. Generic route scoring must
        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
    coreDefenseCountry=nullptr;coreDefenseSites.clear();coreDefenseTargets.clear();coreCounterattacks.clear();
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats.Clear();
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); ClearDefenseForecasts();
"######],
        after: r######"    else {
        // The committed roster already closes the gap. Generic route scoring must
        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
    coreDefenseDependency.Clear();
    coreDefenseCountry=nullptr;coreDefenseSites.clear();coreDefenseTargets.clear();coreCounterattacks.clear();
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats.Clear();
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); ClearDefenseForecasts();
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            if(!source||!source->info.enable||!IsEnemy(country,source))continue;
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
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
"######],
        after: r######"            if(!source||!source->info.enable||!IsEnemy(country,source))continue;
            targets.insert(source->id);
            counterattacks[source->id]=std::max(counterattacks[source->id],value);
        }
    }
    const std::vector<int> ordered(targets.begin(),targets.end());
    const bool changed=coreDefenseCountry!=country||sites!=coreDefenseSites||
        ordered!=coreDefenseTargets||counterattacks!=coreCounterattacks;
    coreDefenseCountry=country;coreDefenseSites=std::move(sites);
    coreDefenseTargets=ordered;coreCounterattacks=std::move(counterattacks);
    if(changed) {
        PlanningReadScope publish(coreDefenseDependency,false);
    }
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    const int economic=EconomicAreaValue(area->id),victory=VictoryAreaValue(area);
    if(area->info.areaType==NORMAL&&area->info.constructionType==NO_CONSTRUCTION&&
        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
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
"######],
        after: r######"    const int economic=EconomicAreaValue(area->id),victory=VictoryAreaValue(area);
    if(area->info.areaType==NORMAL&&area->info.constructionType==NO_CONSTRUCTION&&
        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
    return std::min(8000,160+IntrinsicAreaValue(area));
}
int GarrisonSiteValue(CCountry *country, CArea *area) {
    return country&&area&&area->country==country?
        StrategicSiteValue(area)*(IsCoreDefenseSite(country,area->id)?4:1):0;
}
bool IsCoreDefenseSite(CCountry *country,int area) {
    WatchCoreDefense();
    return country&&country==coreDefenseCountry&&coreDefenseSites.count(area)!=0;
}
bool HasCoreDefenseEmergency(CCountry *country) {
    WatchCoreDefense();
    return country&&country==coreDefenseCountry&&!coreDefenseTargets.empty();
}
int CoreCounterattackValue(CCountry *country,int area) {
    WatchCoreDefense();
    if(country!=coreDefenseCountry)return 0;
    const auto found=coreCounterattacks.find(area);
    return found==coreCounterattacks.end()?0:found->second;
}
const std::vector<int> &CoreDefenseTargets(CCountry *country) {
    WatchCoreDefense();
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
"######,
    },
];
