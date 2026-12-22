use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
    std::vector<ContactState> contacts;
    PlanningDependency footprint;
    bool footprintReady=false;
};
// These tables are keyed lookups. Evaluation order still comes from the sorted
// pending roster and ordered target/contact vectors below.
std::unordered_map<CArmy *, ReachForecast> reachForecasts;
std::unordered_map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::unordered_map<CArmy *, ArmyForecast> armyForecasts;
std::unordered_map<CArmy *, ArmyForecast> breachArmyForecasts;
std::unordered_map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
class ChangedThreatAreas {
    std::vector<int> ids;
    std::vector<unsigned char> present;
    bool ordered=true;
public:
"######],
        after: r######"    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
    std::vector<ContactState> contacts;
    PlanningDependency footprint;
    bool footprintReady=false;
};
// These tables are keyed lookups. Evaluation order still comes from the sorted
// pending roster and ordered target/contact vectors below.
std::unordered_map<CArmy *, ReachForecast> reachForecasts;
std::unordered_map<CArmy *, ReachForecast> breachReachForecasts;
using SharedReachKey=std::tuple<int,CCountry *,ArmyDef *,int>;
struct SharedReach {
    PlanningDependency dependency{true};
    std::vector<std::pair<int,bool>> targets;
    std::vector<std::pair<int,ReachForecast::Contact>> contacts;
};
std::map<SharedReachKey,SharedReach> sharedReaches;
size_t sharedReachCells=0;
void ClearSharedReaches() { sharedReaches.clear();sharedReachCells=0; }
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::unordered_map<CArmy *, ArmyForecast> armyForecasts;
std::unordered_map<CArmy *, ArmyForecast> breachArmyForecasts;
std::unordered_map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
class ChangedThreatAreas {
    std::vector<int> ids;
    std::vector<unsigned char> present;
    bool ordered=true;
public:
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"ThreatContact ResolveThreatContact(const ContactState &contact) {
    ThreatContact result{g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
        std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)};
    if(std::get<7>(contact)>=0)result.capturePosition=g_Scene.GetArea(std::get<7>(contact));
    result.captureMovement=std::get<8>(contact);result.captureHp=std::get<9>(contact);
    return result;
}

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

void RemoveForecast(CArmy *army, AppliedForecast &forecast) {
    forecast.footprint.Clear();forecast.footprintReady=false;
    if(forecast.forecast)forecast.forecast->appliedRevision[ordinaryForecastPass?1:0]=0;
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
"######],
        after: r######"ThreatContact ResolveThreatContact(const ContactState &contact) {
    ThreatContact result{g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
        std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)};
    if(std::get<7>(contact)>=0)result.capturePosition=g_Scene.GetArea(std::get<7>(contact));
    result.captureMovement=std::get<8>(contact);result.captureHp=std::get<9>(contact);
    return result;
}

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

bool HasMatchingRoutePeer(CArea *source,CArmy *army) {
    for(int index=0;index<source->armyCount;++index) {
        CArmy *peer=source->GetArmy(index);
        if(peer&&peer!=army&&peer->hp>0&&peer->country==army->country&&
           peer->basicAbilities==army->basicAbilities&&peer->cards==army->cards)return true;
    }
    return false;
}

void PublishSharedReach(const SharedReachKey &key,ReachForecast &reach) {
    const size_t cells=reach.targets.size()+reach.contacts.size();
    if(cells>131072||!reach.dependency.IsCurrent())return;
    const auto previous=sharedReaches.find(key);
    if(previous!=sharedReaches.end()) {
        sharedReachCells-=previous->second.targets.size()+previous->second.contacts.size();
        sharedReaches.erase(previous);
    }
    while(!sharedReaches.empty()&&(sharedReaches.size()>=2048||sharedReachCells+cells>131072)) {
        const auto oldest=sharedReaches.begin();
        sharedReachCells-=oldest->second.targets.size()+oldest->second.contacts.size();
        sharedReaches.erase(oldest);
    }
    auto &shared=sharedReaches[key];
    // Publish only a freshly searched route after its read scope has closed.
    // A consumer copied from this cache must never publish a reverse dependency.
    PlanningReadScope publish(shared.dependency,false);
    reach.dependency.Valid();
    shared.targets=reach.targets;shared.contacts=reach.contacts;sharedReachCells+=cells;
}

void RemoveForecast(CArmy *army, AppliedForecast &forecast) {
    forecast.footprint.Clear();forecast.footprintReady=false;
    if(forecast.forecast)forecast.forecast->appliedRevision[ordinaryForecastPass?1:0]=0;
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breached?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = breached?breachReachForecasts[army]:reachForecasts[army];
    const bool transport=army->IsTransport(),navy=army->IsNavy();
    const bool sailor=army->basicAbilities->CanSailWithoutTransport();
    const bool ownerAi=IsDiplomacyAiControlled(owner);
    const int maxHp=army->GetMaxStrength(),recovery=CombatRecovery(army);
    const bool geometryOnly=!transport&&!breached;
    if(geometryOnly)for(auto &entry:reach.contacts) {
        // Without a breached stack all paths in one wave carry the same HP.
        // Refresh that payload without searching the unchanged movement graph.
        const int hp=entry.first<count?army->hp:std::min(maxHp,army->hp+recovery);
        entry.second.hp=hp;
        if(entry.second.capturePosition>=0)entry.second.captureHp=hp;
    }
    std::vector<ContactState> seedsState;
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second)
        seedsState.emplace_back(seed.army,seed.source->id,seed.position->id,seed.movement,seed.hp,seed.occupy,seed.moveOnly,
            seed.capturePosition?seed.capturePosition->id:-1,seed.captureMovement,seed.captureHp);
    const bool reusable=projection.dependency.Valid()&&reach.seeds==seedsState;
    const auto applied=appliedForecasts.find(army);
    if(reusable&&applied!=appliedForecasts.end()&&applied->second.forecast==&projection&&applied->second.revision==projection.revision)return;
    if(reusable) { ApplyForecast(army,projection,reach);return; }
    MAP_TIMING_SCOPE("ai-enemy-projection");
    PlanningReadScope projectRead(projection.dependency);
    ++projection.revision;
    projection.contributions.clear();
    PlanningArmySource(army);WatchPlanningCombatArmy(army);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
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
"######],
        after: r######"    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breached?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = breached?breachReachForecasts[army]:reachForecasts[army];
    const bool transport=army->IsTransport(),navy=army->IsNavy();
    const bool sailor=army->basicAbilities->CanSailWithoutTransport();
    const bool ownerAi=IsDiplomacyAiControlled(owner);
    const int maxHp=army->GetMaxStrength(),recovery=CombatRecovery(army);
    const bool geometryOnly=!transport&&!breached;
    auto refreshHealth=[&]() { for(auto &entry:reach.contacts) {
        // Without a breached stack all paths in one wave carry the same HP.
        // Refresh that payload without searching the unchanged movement graph.
        const int hp=entry.first<count?army->hp:std::min(maxHp,army->hp+recovery);
        entry.second.hp=hp;
        if(entry.second.capturePosition>=0)entry.second.captureHp=hp;
    } };
    if(geometryOnly)refreshHealth();
    std::vector<ContactState> seedsState;
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second)
        seedsState.emplace_back(seed.army,seed.source->id,seed.position->id,seed.movement,seed.hp,seed.occupy,seed.moveOnly,
            seed.capturePosition?seed.capturePosition->id:-1,seed.captureMovement,seed.captureHp);
    const bool reusable=projection.dependency.Valid()&&reach.seeds==seedsState;
    const auto applied=appliedForecasts.find(army);
    if(reusable&&applied!=appliedForecasts.end()&&applied->second.forecast==&projection&&applied->second.revision==projection.revision)return;
    if(reusable) { ApplyForecast(army,projection,reach);return; }
    MAP_TIMING_SCOPE("ai-enemy-projection");
    PlanningReadScope projectRead(projection.dependency);
    ++projection.revision;
    projection.contributions.clear();
    PlanningArmySource(army);WatchPlanningCombatArmy(army);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    const bool shareGeometry=geometryOnly&&HasMatchingRoutePeer(source,army);
    const SharedReachKey sharedKey(source->id,army->country,army->basicAbilities,army->cards);
    bool reusedGeometry=false;
    {
    PlanningReadScope reachRead(reach.dependency);
    if(geometryOnly)reachRead.WatchFutureRoute(source->id,index);
    else WatchPlanningFutureArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    if(shareGeometry) {
        const auto shared=sharedReaches.find(sharedKey);
        if(shared!=sharedReaches.end()&&shared->second.dependency.Valid()) {
            reach.targets=shared->second.targets;reach.contacts=shared->second.contacts;
            reach.source=source->id;reach.budget=budget;refreshHealth();reusedGeometry=true;
        }
    }
    if(!reusedGeometry) {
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"                available = std::min(available, nextMovement(target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    std::sort(reach.targets.begin(),reach.targets.end());
    }
    long long totalWeight[2]{};
    auto &targetWeights=projection.targetWeights;
    targetWeights.assign(reach.targets.size(),0);
    auto nextWeightedContact=reach.contacts.begin();
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = g_Scene.GetArea(id);
"######],
        after: r######"                available = std::min(available, nextMovement(target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    std::sort(reach.targets.begin(),reach.targets.end());
    }
    }
    if(shareGeometry&&!reusedGeometry)PublishSharedReach(sharedKey,reach);
    }
    long long totalWeight[2]{};
    auto &targetWeights=projection.targetWeights;
    targetWeights.assign(reach.targets.size(),0);
    auto nextWeightedContact=reach.contacts.begin();
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = g_Scene.GetArea(id);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats.Clear();
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); ClearDefenseForecasts();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

static void RefreshCoreDefense(CCountry *country) {
    std::set<int> candidates(country->areaIdList.begin(),country->areaIdList.end());
    // Existing homeland memory also identifies lost core sites in old saves.
    for(const auto &home:longCampaigns[country->id].ground.homeland)candidates.insert(home.first);
    for(const auto &plan:campaignPlans[country->id])
"######],
        after: r######"    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats.Clear();
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); ClearDefenseForecasts();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    ClearSharedReaches();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

static void RefreshCoreDefense(CCountry *country) {
    std::set<int> candidates(country->areaIdList.begin(),country->areaIdList.end());
    // Existing homeland memory also identifies lost core sites in old saves.
    for(const auto &home:longCampaigns[country->id].ground.homeland)candidates.insert(home.first);
    for(const auto &plan:campaignPlans[country->id])
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if(reachWorldEpoch!=PlanningWorldEpoch()) {
        reachForecasts.clear();reachWorldEpoch=PlanningWorldEpoch();
    }
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        resolvedThreatContacts.assign(count*2,{});resolvedThreatReady.assign(count*2,0);
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
"######],
        after: r######"    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if(reachWorldEpoch!=PlanningWorldEpoch()) {
        ClearSharedReaches();
        reachForecasts.clear();reachWorldEpoch=PlanningWorldEpoch();
    }
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        resolvedThreatContacts.assign(count*2,{});resolvedThreatReady.assign(count*2,0);
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
"######,
    },
];
