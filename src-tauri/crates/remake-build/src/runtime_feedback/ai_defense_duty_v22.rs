use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"#include <unordered_map>

namespace AIStrategy {
LongCampaigns longCampaigns;
namespace {
constexpr int Unreachable = 1000000, Horizon = 16, MaxPlanners = 48;
struct RoadNode { int time = Unreachable, step = -1, barrier = -1, cost = Unreachable; };
struct Road {
    int source = -1, budget = -1, movement = -1, mobilizeStep = -1, mobilizeBonus = 0;
    bool active = false;
    std::uint64_t used = 0, mobilizeRevision = 0, revision = 0;
    PlanningDependency dependency;
    std::vector<std::pair<int,RoadNode>> nodes;
    MapAreaSpatialIndex positions;
    std::unordered_map<int,RoadNode> estimates;
};
std::map<CArmy *, Road> roads;
size_t roadCells=0, estimateCells=0;
void EraseRoad(std::map<CArmy *,Road>::iterator entry) {
    roadCells-=entry->second.nodes.size();estimateCells-=entry->second.estimates.size();roads.erase(entry);
}
void ClearRoads() { roads.clear();roadCells=estimateCells=0; }
CCountry *owner = nullptr;
std::string ownerId;
std::uint64_t roadEpoch = 0, roadClock = 0, roadRevision = 0;
struct ArrivalCache {
    struct Row { std::uint64_t revision=0,changed=0; std::vector<int> times; };
    std::map<CArmy *,Row> rows;
    std::vector<std::pair<CArmy *,std::uint64_t>> roads;
    std::vector<int> times;
    std::vector<std::pair<CArmy *,std::uint64_t>> fastest;
    std::vector<std::uint64_t> stamps;
    std::uint64_t generation=1;
};
ArrivalCache goalArrivals[2];
void ClearArrivals() { for(auto &cached:goalArrivals) { cached.rows.clear();cached.roads.clear();cached.times.clear();cached.fastest.clear();cached.stamps.clear();cached.generation=1; } }
struct FrontHint {
    int area, weight;
    bool operator==(const FrontHint &other) const { return area==other.area&&weight==other.weight; }
};
std::vector<FrontHint> frontHints;
PlanningDependency frontDependency;
std::uint64_t frontRevision = 0;
int frontTarget = -1, frontDestination = -1;
bool settled = true;
CampaignGoal activeGoal;
int Round() { return g_GameManager.currentTurnNumMinusOne + 1; }
int Strength(CArea *area) { int n = 0; if (area) for (int i=0;i<area->armyCount;++i) n = std::min(10000000, n + ArmyPower(area->GetArmy(i))); return n; }
std::string Identity(CArmy *army) {
    if (const auto id = PlanningArmyIdentity(army)) return *id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const auto id = PlanningArmyIdentity(army); return id ? *id : std::string{};
}
"############], after: r############"#include <unordered_map>
#include <array>

namespace AIStrategy {
LongCampaigns longCampaigns;
namespace {
constexpr int Unreachable = 1000000, Horizon = 16, MaxPlanners = 48;
struct RoadNode { int time = Unreachable, step = -1, barrier = -1, cost = Unreachable; };
struct Road {
    int source = -1, budget = -1, movement = -1, mobilizeStep = -1, mobilizeBonus = 0;
    bool active = false;
    std::uint64_t used = 0, mobilizeRevision = 0, revision = 0;
    PlanningDependency dependency;
    std::vector<std::pair<int,RoadNode>> nodes;
    MapAreaSpatialIndex positions;
    std::unordered_map<int,RoadNode> estimates;
};
std::map<CArmy *, Road> roads;
size_t roadCells=0, estimateCells=0;
void EraseRoad(std::map<CArmy *,Road>::iterator entry) {
    roadCells-=entry->second.nodes.size();estimateCells-=entry->second.estimates.size();roads.erase(entry);
}
void ClearRoads() { roads.clear();roadCells=estimateCells=0; }
CCountry *owner = nullptr;
std::string ownerId;
std::uint64_t roadEpoch = 0, roadClock = 0, roadRevision = 0;
struct ArrivalCache {
    struct Row { std::uint64_t revision=0,changed=0; std::vector<int> times; };
    std::map<CArmy *,Row> rows;
    std::vector<std::pair<CArmy *,std::uint64_t>> roads;
    std::vector<int> times;
    std::vector<std::pair<CArmy *,std::uint64_t>> fastest;
    std::vector<std::uint64_t> stamps;
    std::uint64_t generation=1;
};
ArrivalCache goalArrivals[2];
void ClearArrivals() { for(auto &cached:goalArrivals) { cached.rows.clear();cached.roads.clear();cached.times.clear();cached.fastest.clear();cached.stamps.clear();cached.generation=1; } }
struct FrontHint {
    int area, weight;
    bool operator==(const FrontHint &other) const { return area==other.area&&weight==other.weight; }
};
std::vector<FrontHint> frontHints;
PlanningDependency frontDependency;
std::uint64_t frontRevision = 0;
int frontTarget = -1, frontDestination = -1;
bool settled = true;
CampaignGoal activeGoal;
int Round() { return g_GameManager.currentTurnNumMinusOne + 1; }
int Strength(CArea *area) { int n = 0; if (area) for (int i=0;i<area->armyCount;++i) n = std::min(10000000, n + ArmyPower(area->GetArmy(i))); return n; }
std::string Identity(CArmy *army) {
    if (const auto id = PlanningArmyIdentity(army)) return *id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const auto id = PlanningArmyIdentity(army); return id ? *id : std::string{};
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"bool FrontlineAdvance(CArmy *army,CArea *source,int &target,int &bonus) {
    // A profile shares its reverse route to both capture sites and real firing
    // positions. A full friendly stack is an endpoint, never a transit corridor.
    struct Flow { PlanningDependency dependency; std::vector<int> distance; };
    using Profile=std::tuple<int,bool,int,int,int,int,float,bool>;
    static std::map<Profile,Flow> flows;
    static std::uint64_t epoch=0;
    const int count=g_Scene.GetNumAreas();
    if(count<=0||count>4194304)return false;
    if(epoch!=PlanningEpoch()){flows.clear();epoch=PlanningEpoch();}
    auto &board=Navigation();
    const auto ability=army->basicAbilities;
    const int domain=army->IsNavy()?1:(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport()?2:0);
    const bool crossCountry=ability->crossCountry;
    const int speed=NextTurnMovement(army,source);
    const bool radiusAttack=ability->UsesCombatRadius();
    float radius=radiusAttack?army->GetCombatRadius(owner):0;
    if(radiusAttack&&radius<=0&&ability->targetingMode==ARMY_TARGET_AIRSTRIKE)radius=owner->AirstrikeRadius();
    const Profile profile(domain,crossCountry,speed,ability->targetingMode,ability->minRange,ability->maxRange,radius,ability->canOccupy);
    auto found=flows.find(profile);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=INT_MAX/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();WatchPlanningGoals();
        board.dependency.Valid();
        flow.distance.assign(count,far);
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area) {
            return supports(area)&&(area->country==owner||
                (ability->canOccupy&&area->armyCount==0&&!IsFriendly(owner,area)&&
                 CanCountryOccupyTerritory(owner,area->country,IsDiplomacyAiControlled(owner))));
        };
        using Node=std::pair<int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        auto seed=[&](int id,int bias) {
            if(bias>=flow.distance[id])return;
            flow.distance[id]=bias;pending.emplace(bias,id);
        };
        auto biasOf=[&](CArea *area) {
            return static_cast<int>(400LL*std::max(1,speed)*1200/(1200+AreaObjectiveValue(owner,area)));
        };
        std::vector<int> seen(count,-1),depth(count),queue;
        for(int enemy=0;enemy<count;++enemy) {
            CArea *objective=g_Scene.GetArea(enemy);
            if(!std::get<3>(board.cells[enemy])) {
                if(ability->canOccupy&&objective->country!=owner&&transit(objective)&&
                   (Hostile(owner,objective)||(!objective->country&&AreaObjectiveValue(owner,objective)>=500)))
                    seed(enemy,biasOf(objective));
                continue;
            }
            if(!objective->info.enable||!IsEnemy(owner,objective))continue;
            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(transit(area))seed(id,bias);
            };
            if(radiusAttack) {
                for(int id:PlanningRadiusAreas(enemy,radius)) {
                    const float distance=g_Scene.GetTwoAreasDistance(id,enemy);
                    if(distance>0&&distance<radius)firingSite(id);
                }
            } else if(ability->targetingMode==ARMY_TARGET_RANGE) {
                // Reverse the directed graph; searching outward from the target
                // would invent firing positions on one-way map connections.
                queue.clear();queue.push_back(enemy);seen[enemy]=enemy;depth[enemy]=0;
                for(size_t index=0;index<queue.size();++index) {
                    const int id=queue[index],distance=depth[id];
                    if(distance>=std::max(1,ability->minRange))firingSite(id);
                    if(distance>=ability->maxRange)continue;
                    for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                        if(seen[incoming]==enemy)continue;
                        seen[incoming]=enemy;depth[incoming]=distance+1;queue.push_back(incoming);
                    }
                }
            } else for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,enemy))firingSite(id);
        }
        while(!pending.empty()) {
            const auto node=pending.top();pending.pop();
            if(flow.distance[node.second]!=node.first)continue;
            const auto &cell=board.cells[node.second];
            if(!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,node.second);
                if(cost<=0||cost>speed||node.first>far-cost*100LL)continue;
                const int distance=node.first+cost*100;
                if(distance>=flow.distance[incoming])continue;
                flow.distance[incoming]=distance;pending.emplace(distance,incoming);
            }
        }
    }
    const int before=flow.distance[source->id];
    if(before==far)return false;
    std::vector<std::tuple<int,int,int,int>> candidates;
    const bool remote=IsRemote(army);
    for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
        if(flow.distance[move.first]>=before)continue;
        // Rank sheltered progress before exposed front cells. Otherwise all eight
        // expensive safety checks can reject the closest cells and hide a safe
        // intermediate move that still uses this turn's remaining movement.
        int exposed=0;
        if(remote&&ExpectedEnemyPower(owner,move.first)>0) {
            const auto contacts=EnemyContacts(move.first);
            if(std::any_of(contacts.begin(),contacts.end(),[](const ThreatContact &contact){return !contact.moveOnly;})) {
                exposed=2;
                CArea *stage=PlanningArea(move.first);
                if(stage->country==owner)for(int i=0;i<stage->armyCount;++i) {
                    CArmy *guard=stage->GetArmy(i);
                    if(guard&&guard->hp>0&&!IsRemote(guard)&&!guard->IsTransport()&&!guard->HasCard(COMMANDER))exposed=1;
                }
            }
        }
        candidates.emplace_back(exposed,flow.distance[move.first],move.second,move.first);
    }
    const size_t retained=std::min<size_t>(8,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+retained,candidates.end());
    for(size_t i=0;i<retained;++i) {
        int exposed,remaining,cost,id;std::tie(exposed,remaining,cost,id)=candidates[i];
        if(ConstrainMoveValue(source,g_Scene.GetArea(id),army,1)<=0)continue;
        target=id;bonus=360+cost*20+std::min(360,ArmyPower(army)/2);
        return true;
    }
    return false;
}

bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr,bool idle=false) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       (!idle&&IsLowHealth(army,0.25f))||NeedsRecovery(army)||(!idle&&OperationAssigned(army)))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    // Use the same strictly decreasing topological distance for ordinary and
    // leftover movement. Picture-space distance cannot justify a redeployment.
    Fronts();
    if(readFronts)*readFronts=true;
    target=-1;bonus=0;
    if(written)*written=true;
    return FrontlineAdvance(army,source,target,bonus);
}
struct Choice { CampaignGoal goal; std::vector<int> targets; int time=Unreachable,target=-1; };
Choice EvaluateUncached(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    MAP_TIMING_SCOPE("ai-campaign-evaluate");
    Choice result;
    {
        MAP_TIMING_SCOPE("ai-campaign-goal-targets");
        result.goal=goal; result.targets=CampaignGoalTargets(country,goal);
        if (CampaignGoalDone(country,goal)) return result;
    }
    std::vector<Road *> available;
    std::vector<std::pair<CArmy *,std::uint64_t>> versions;
    const auto enemy=goal.enemy.empty()?nullptr:g_GameManager.FindCountry(goal.enemy.c_str());
    const bool allUnits=!goal.armies.empty()||(enemy&&enemy->defeatType==ARMY);
    {
    MAP_TIMING_SCOPE("ai-campaign-roads");
    for(CArmy *unit:units) if(unit->basicAbilities->canOccupy||allUnits) {
        auto &road=Routes(unit);
        available.push_back(&road);versions.emplace_back(unit,road.revision);
    }
    }
    auto &cached=goalArrivals[allUnits?1:0];
    if(cached.times.size()!=g_Scene.GetNumAreas()) {
        cached.rows.clear();
        cached.roads.clear();cached.times.assign(g_Scene.GetNumAreas(),-1);
        cached.fastest.assign(cached.times.size(),{nullptr,0});
        cached.stamps.assign(cached.times.size(),0);
    }
    if(cached.roads!=versions) {
        if(++cached.generation==0){std::fill(cached.stamps.begin(),cached.stamps.end(),0);cached.generation=1;}
        cached.roads=versions;
    }
    // A changed winner does not invalidate the arrival times of other units.
    // Keep those columns, bounded to 16 MiB per capture/army goal category.
    const bool retainRows=cached.times.size()<=4194304/std::max<size_t>(1,versions.size());
    std::vector<ArrivalCache::Row *> rows;
    for(auto it=cached.rows.begin();it!=cached.rows.end();) {
        if(std::none_of(versions.begin(),versions.end(),[&](const std::pair<CArmy *,std::uint64_t> &v){return v.first==it->first;}))
            it=cached.rows.erase(it);
        else ++it;
    }
    for(const auto &version:versions) {
        auto &row=cached.rows[version.first];
        if(row.revision!=version.second||(retainRows&&row.times.size()!=cached.times.size())) {
            row.revision=version.second;row.changed=cached.generation;
            if(retainRows)row.times.assign(cached.times.size(),-1);
        }
        if(!retainRows)std::vector<int>().swap(row.times);
        rows.push_back(&row);
    }
    const std::map<CArmy *,std::uint64_t> current(versions.begin(),versions.end());
    std::vector<size_t> changedRows;
    for(size_t index=0;index<rows.size();++index)
        if(rows[index]->changed==cached.generation)changedRows.push_back(index);
    // Different armies inspect the same coordinates in this synchronous evaluation.
    // Store the actual runtime result, including integer truncation and wrapping;
    // discard it before any action can change the map.
    EvaluationDistances distances(g_Scene.GetNumAreas());
    auto ensureArrival=[&](int target) {
        int &arrival=cached.times[target];
        const auto stamp=cached.stamps[target];
        if(arrival>=0&&stamp==cached.generation)return;
        auto &fastest=cached.fastest[target];
        const auto old=current.find(fastest.first);
        const bool reset=arrival<0||old==current.end()||old->second!=fastest.second;
        if(reset){arrival=Unreachable;fastest={nullptr,0};}
        // Other goals may not have been queried for several roster changes.
        // Compare every route changed since this target's own last query.
        auto consider=[&](size_t index) {
            int time=retainRows?rows[index]->times[target]:-1;
            if(time<0) {
                // The arrival row already retains this result for the same road
                // revision; avoid a second allocated cache entry for every goal.
                time=RouteTo(*available[index],target,!retainRows,&distances).time;
                if(retainRows)rows[index]->times[target]=time;
            }
            if(!fastest.first||time<arrival){arrival=time;fastest=versions[index];}
        };
        if(!reset&&stamp!=0&&stamp+1==cached.generation) {
            for(size_t index:changedRows)consider(index);
        } else for(size_t index=0;index<available.size();++index) {
            if(reset||rows[index]->changed>stamp)consider(index);
        }
        cached.stamps[target]=cached.generation;
    };
    long long sequential=0,bestPriority=-1; int first=Unreachable,slowest=0;
    {
    MAP_TIMING_SCOPE("ai-campaign-target-scores");
    const auto campaign=longCampaigns.find(country->id);
    for (int target:result.targets) {
        if(campaign!=longCampaigns.end()&&campaign->second.avoidTarget==target&&Round()<campaign->second.avoidUntil){slowest=Unreachable;continue;}
        ensureArrival(target);
        const int arrival=cached.times[target];
        if (arrival==Unreachable) { slowest=Unreachable; continue; }
        sequential+=arrival; slowest=std::max(slowest,arrival);
        first=std::min(first,arrival);
        const long long priority=(160LL+AreaObjectiveValue(country,g_Scene.GetArea(target)))*1000/(100+arrival);
        if(priority>bestPriority){bestPriority=priority;result.target=target;}
    }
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
Choice Evaluate(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    if(goal.enemy.empty()||!goal.areas.empty()||!goal.holdAreas.empty()||!goal.armies.empty()||
       !goal.resources.empty()||goal.earliest||goal.deadline||goal.hold||goal.deny)
        return EvaluateUncached(country,goal,units);
    struct CachedChoice {
        PlanningDependency dependency;
        std::vector<CArmy *> units;
        Choice value;
        int avoid=-1,until=0,defeat=-1;
    };
    static std::map<std::string,CachedChoice> choices;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){choices.clear();epoch=PlanningEpoch();}
    auto found=choices.find(goal.id);
    if(found==choices.end()) {
        if(choices.size()>=64)return EvaluateUncached(country,goal,units);
        found=choices.emplace(std::piecewise_construct,std::forward_as_tuple(goal.id),std::tuple<>()).first;
    }
    const auto current=longCampaigns.find(country->id);
    const int avoid=current==longCampaigns.end()?-1:current->second.avoidTarget;
    const int until=current==longCampaigns.end()?0:current->second.avoidUntil;
    CCountry *enemy=g_GameManager.FindCountry(goal.enemy.c_str());
    const int defeat=enemy?static_cast<int>(enemy->defeatType):-1;
    auto &cached=found->second;
    if(cached.units==units&&cached.value.goal.enemy==goal.enemy&&cached.avoid==avoid&&
       cached.until==until&&cached.defeat==defeat&&cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningGoals();WatchPlanningRules();
    cached.units=units;cached.avoid=avoid;cached.until=until;cached.defeat=defeat;
    cached.value=EvaluateUncached(country,goal,units);
    return cached.value;
}

struct CampaignUnit {
    PlanningDependency dependency;
    std::string identity;
    bool named=false,eligible=false;
    int area=-1,index=-1,power=0;
};
std::map<CArmy *,CampaignUnit> campaignRoster;
std::map<std::string,CArmy *> campaignLive;
std::map<std::string,std::vector<CArmy *>> campaignIdentityMembers;
std::uint64_t campaignRosterEpoch=0;
CCountry *campaignRosterCountry=nullptr;
std::set<CArmy *> &DirtyCampaignUnits() {
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void CampaignUnitInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyCampaignUnits().insert(static_cast<CArmy *>(army));
}
void RemoveCampaignIdentity(CArmy *army,CampaignUnit &unit) {
    if(!unit.named)return;
    auto group=campaignIdentityMembers.find(unit.identity);
    auto &members=group->second;
    members.erase(std::remove(members.begin(),members.end(),army),members.end());
    if(members.empty()) { campaignLive.erase(unit.identity);campaignIdentityMembers.erase(group); }
    else campaignLive[unit.identity]=members.size()==1?members.front():nullptr;
    unit.named=false;unit.identity.clear();
}
void PublishCampaignIdentity(CArmy *army,const char *identity) {
    auto &unit=campaignRoster.at(army);
    if(unit.named&&identity&&unit.identity==identity)return;
    RemoveCampaignIdentity(army,unit);
    if(!identity)return;
    unit.named=true;unit.identity=identity;
    auto &members=campaignIdentityMembers[unit.identity];members.push_back(army);
    campaignLive[unit.identity]=members.size()==1?army:nullptr;
}
void ClearCampaignRoster() {
    campaignRoster.clear();campaignLive.clear();campaignIdentityMembers.clear();
    DirtyCampaignUnits().clear();campaignRosterEpoch=0;campaignRosterCountry=nullptr;
}
void RefreshCampaignRoster(CCountry *country) {
    static PlanningChangeSet changes;
    const bool fresh=campaignRosterEpoch!=PlanningEpoch()||campaignRosterCountry!=country;
    if(fresh){ClearCampaignRoster();campaignRosterEpoch=PlanningEpoch();campaignRosterCountry=country;}
    std::set<CArmy *> pending;
    pending.swap(DirtyCampaignUnits());
    if(fresh)for(const auto &entry:PlanningArmies())pending.insert(entry.first);
    else for(int id:changes.Areas()) {
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->info.enable&&area->country==country)
            for(int index=0;index<area->armyCount;++index)if(area->GetArmy(index))pending.insert(area->GetArmy(index));
    }
    changes.Clear();
    for(CArmy *army:pending) {
        // A dirty address may already have been freed. Resolve its live location
        // before reading any unit data, as in the shared planning roster.
        const int id=PlanningArmyArea(army);
        CArea *area=id<0?nullptr:g_Scene.GetArea(id);
        if(!area||area->country!=country||army->country!=country||army->hp<=0||!army->basicAbilities) {
            auto found=campaignRoster.find(army);
            if(found!=campaignRoster.end()){RemoveCampaignIdentity(army,found->second);campaignRoster.erase(found);}
        } else {
            auto &unit=campaignRoster[army];
            unit.dependency.OnInvalidate(CampaignUnitInvalidated,army);
            PlanningReadScope read(unit.dependency);PlanningArea(id);WatchPlanningRules();
            PublishCampaignIdentity(army,GetArmyInstanceId(army));
            unit.area=id;unit.index=area->GetArmyIdx(army);
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&!NeedsRecovery(army)&&
                DefenseAllowsDeparture(area,{army});
            unit.power=unit.eligible?ArmyPower(army):0;
        }
        DirtyCampaignUnits().erase(army);
    }
}
void Log(const CampaignState &plan,const char *event) {
    WriteNativeLog("AICampaign","country=%s event=%s goal=%s phase=%d target=%d round=%d eta=%d assigned=%d required=%d completed=%d stalls=%d",
        owner->id,event,plan.goal.c_str(),static_cast<int>(plan.phase),plan.target,Round(),plan.eta,plan.assigned,plan.required,plan.completed,plan.stalls);
}
}

void ResetLongCampaigns() {
    longCampaigns.clear();ClearRoads();ClearArrivals();frontHints.clear();frontDependency.Clear();
    ClearCampaignRoster();
    owner=nullptr;ownerId.clear();roadEpoch=roadClock=frontRevision=0;frontTarget=frontDestination=-1;settled=true;
}
void CampaignActionSettled(CCountry *country) { if (country==owner) settled=true; }
void BeginCampaign(CCountry *country) {
    MAP_TIMING_SCOPE("ai-campaign");
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { ClearRoads();ClearArrivals();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
    ownerId=country->id;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if (!settled && !newRound) return;
    settled=false;
    while(roadCells>524288&&!roads.empty()) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    if(newRound&&plan.stalls>=3) {
        plan.avoidTarget=plan.target;plan.avoidUntil=Round()+2;plan.target=-1;plan.assignments.clear();plan.stalls=0;
        Log(plan,"blocked_target");
    }
    RefreshCampaignRoster(country);
    auto &live=campaignLive;
    std::vector<CArmy *> units;
    for (const auto &entry:campaignRoster) {
        const auto &unit=entry.second;
        if(unit.eligible&&(!unit.named||live.at(unit.identity)==entry.first))units.push_back(entry.first);
    }
    struct RankedArmy { CArmy *army; bool committed; int power,area,index; size_t order; };
    std::vector<RankedArmy> ranked;
    ranked.reserve(units.size());
    for(CArmy *army:units) {
        const auto &unit=campaignRoster.at(army);
        ranked.push_back({army,unit.named&&plan.assignments.count(unit.identity)!=0,unit.power,unit.area,
                          unit.index,ranked.size()});
    }
    const size_t retained=std::min<size_t>(MaxPlanners,ranked.size());
    std::partial_sort(ranked.begin(),ranked.begin()+retained,ranked.end(),[](const RankedArmy &a,const RankedArmy &b){
        if(a.committed!=b.committed)return a.committed;
        if(a.power!=b.power)return a.power>b.power;
        return std::tie(a.area,a.index,a.order)<std::tie(b.area,b.index,b.order);
    });
    units.clear();
    for(size_t i=0;i<retained;++i)units.push_back(ranked[i].army);
    for(auto it=roads.begin();it!=roads.end();) {
        if(!PlanningArmies().count(it->first)||it->first->country!=country) { auto old=it++;EraseRoad(old); } else ++it;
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
    // Preserve useful progress, but reconsider a substantially better nearby endpoint.
    if(plan.stalls<2&&finalTarget>=0&&
       std::find(chosen.targets.begin(),chosen.targets.end(),plan.destination)!=chosen.targets.end()) {
        int previousTime=Unreachable,nextTime=Unreachable;
        for(CArmy *army:units){
            previousTime=std::min(previousTime,RouteTo(army,plan.destination).time);
            nextTime=std::min(nextTime,RouteTo(army,finalTarget).time);
        }
        const long long previousValue=160+AreaObjectiveValue(country,g_Scene.GetArea(plan.destination));
        const long long nextValue=160+AreaObjectiveValue(country,g_Scene.GetArea(finalTarget));
        if(previousTime<Unreachable&&previousValue*(100+nextTime)*5>=nextValue*(100+previousTime)*4)
            finalTarget=plan.destination;
    }
    plan.destination=finalTarget;
    int target=finalTarget,bestRoad=Unreachable;
    for(CArmy *army:units) if(finalTarget>=0) {
        const auto route=RouteTo(army,finalTarget);
        if(route.time<bestRoad){
            bestRoad=route.time;
            CArea *barrier=route.barrier>=0?g_Scene.GetArea(route.barrier):nullptr;
            target=Hostile(country,barrier)&&barrier->armyCount>0?route.barrier:finalTarget;
        }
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
    const bool concentrate=objective&&objective->armyCount>0&&AreaObjectiveValue(country,objective)>=500;
    if(concentrate)plan.required=std::max(plan.required,Strength(objective)*3/2+
        FutureEnemyPower(country,target)/2+std::min(800,AreaObjectiveValue(country,objective)/2));
    const int captureNeed=concentrate?2:1;
    int capturers=0;
    plan.assigned=0;
    std::map<int,std::vector<CArmy *>> departing;
    for(auto it=plan.assignments.begin();it!=plan.assignments.end();) {
        auto found=live.find(it->first);
        if(found==live.end()||it->second.target!=target||std::find(units.begin(),units.end(),found->second)==units.end()||
            RouteTo(found->second,target).time==Unreachable){it=plan.assignments.erase(it);continue;}
        CArmy *army=found->second;int source=PlanningArmyArea(army),power=ArmyPower(army);
        if(plan.assigned>=plan.required&&(capturers>=captureNeed||!army->basicAbilities->canOccupy)) {
            it=plan.assignments.erase(it);continue;
        }
        auto leaving=departing[source];leaving.push_back(army);
        if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving)) {it=plan.assignments.erase(it);continue;}
        departing[source]=std::move(leaving);plan.assigned+=power;
        if(army->basicAbilities->canOccupy)++capturers;
        ++it;
    }
    if(objective) {
        std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){return RouteTo(a,target).time<RouteTo(b,target).time;});
        for(CArmy *army:units) {
            const auto route=RouteTo(army,target);
            if(route.time==Unreachable)continue;
            const std::string id=Identity(army);if(id.empty()||plan.assignments.count(id))continue;
            // Generated identities must enter the same collision table immediately.
            PublishCampaignIdentity(army,id.c_str());
            if(plan.assigned>=plan.required && (capturers>=captureNeed||!army->basicAbilities->canOccupy))continue;
            const int source=PlanningArmyArea(army),power=ArmyPower(army);
            auto leaving=departing[source];leaving.push_back(army);
            if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving))continue;
            CampaignAssignment order;order.target=target;order.arrival=Round()+(route.time+99)/100;
            order.role=IsRemote(army)?CampaignRole::Fire:army->basicAbilities->canOccupy?CampaignRole::Capture:CampaignRole::Screen;
            plan.assignments[id]=order;live[id]=army;plan.assigned+=power;departing[source]=std::move(leaving);
            if(army->basicAbilities->canOccupy)++capturers;
        }
    }
    int distance=0,ready=0;
    for(const auto &a:plan.assignments) {
        CArmy *army=live[a.first];const auto route=RouteTo(army,target);distance+=route.time;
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
                auto old=supplyRoutes.find(next);if(cost>supplyBudget||(old!=supplyRoutes.end()&&old->second<=cost))continue;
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

bool CampaignAllowsAllAt(int target) {
    if(!owner||longCampaigns.find(ownerId)==longCampaigns.end())return true;
    CArea *area=g_Scene.GetArea(target);
    return (area&&area->country==owner&&DefenseNeed(owner,target)>0)||Hostile(owner,area);
}
bool CampaignAllows(CArmy *army,int target) {
    if(!owner||army->country!=owner)return true;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return true;
    const auto id=PlanningArmyIdentity(army);auto order=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(order==p->second.assignments.end())return true;
    if(target==order->second.target)return true;
    // Operations already enforce a two-turn approach and simulate the whole force.
    // The campaign's solo breach estimate must not veto a cooperative local attack.
    // Continuing the strategic target is rewarded by its value-based bonus below.
    return CampaignAllowsAllAt(target);
}
int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return 0;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(a==p->second.assignments.end()||a->second.target!=target)return 0;
    CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(target);
    if(!source||!objective)return 0;
    if(objective->armyCount>0) {
        CArmy *defender=objective->GetArmy(0);
        const auto hit=ForecastCombat(source,source,army,objective,defender,army->hp,defender->hp);
        if(hit.deathChance>0.10)return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counterRisk>0&&hit.killChance<0.90)return 0;
    }
    const int continuity=std::min(1000,160+AreaObjectiveValue(owner,objective)/4);
    return a->second.role==CampaignRole::Fire?continuity*5/4:continuity;
}
bool MobilizeIdleArmy(CArmy *army,int &target,int &bonus) {
    if(!owner||!army||army->country!=owner||GarrisonReserved(army))return false;
    for(const auto &attack:AttackOptions(army))if(attack.second>0)return false;
    // Called only after all scored attacks and assigned moves failed. An old
    // legal-but-unprofitable order must not consume the rest of this turn.
    return MobilizeRear(army,target,bonus,nullptr,nullptr,true);
}

static int CampaignApproach(CArmy *army,CArea *objective,const RoadNode &direct) {
    CArea *source=PlanningArea(PlanningArmyArea(army));
    if(!source||!objective||objective->armyCount<=0||AreaObjectiveValue(owner,objective)<500||
       PlanningAttackReach(owner,army,source,objective))return direct.step;
    std::vector<std::pair<float,int>> candidates;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,objective->id)) {
        CArea *stage=PlanningArea(id);
        if(!stage||!stage->info.enable||stage==source||
           (stage->country!=owner&&(!Hostile(owner,stage)||stage->armyCount>0))||
           !stage->CanContainArmy(army)||!PlanningAttackReach(owner,army,stage,objective))continue;
        candidates.emplace_back(g_Scene.GetTwoAreasDistance(source->id,id),id);
    }
    const size_t count=std::min<size_t>(12,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+count,candidates.end());
    int step=direct.step;
    long long best=LLONG_MAX;
    for(size_t i=0;i<count;++i) {
        CArea *stage=PlanningArea(candidates[i].second);
        const auto route=RouteTo(army,stage->id);
        if(route.time==Unreachable||route.time>direct.time+100||route.barrier>=0||route.step<0||
           !PlanningCanMove(source->id,route.step,source->GetArmyIdx(army)))continue;
        const int power=Strength(stage),capacity=std::max(1,GetAreaUnitCapacity(stage->id));
        const int pressure=ExpectedEnemyPower(owner,stage->id);
        // Distribute the assault across legal entry directions. Existing stacks
        // and capacity are live dependencies, so arrivals release other flanks.
        const long long score=route.time*8LL+GetAreaOccupiedUnitCount(stage)*240LL/capacity+
            std::min(600,power/2)+std::max(0,pressure-power-ArmyPower(army));
        if(score<best){best=score;step=route.step;}
    }
    return step;
}

bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner||NeedsRecovery(army))return false;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return false;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    struct Result { bool offered=false,written=false,fronts=false;int target=-1,bonus=0; };
    auto compute=[&]() {
        Result result;
        if(a==p->second.assignments.end()) {
            result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
            return result;
        }
        if(a->second.role==CampaignRole::Fire) {
            CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(a->second.target);
            if(source&&objective&&objective->armyCount>0&&OperationAssigned(army)&&
               PlanningAttackReach(owner,army,source,objective))return result;
        }
        const auto route=RouteTo(army,a->second.target);
        CArea *objective=PlanningArea(a->second.target);
        result.written=true;result.target=CampaignApproach(army,objective,route);
        result.bonus=std::min(2000,240+AreaObjectiveValue(owner,objective)/2);
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army));
        result.offered=source&&result.target>=0&&PlanningCanMove(source->id,result.target,source->GetArmyIdx(army));
        if(!result.offered)result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
        return result;
    };
    auto publish=[&](const Result &result) {
        // Early failure used to leave both output arguments untouched.
        if(result.written){target=result.target;bonus=result.bonus;}
        return result.offered;
    };
    const int source=PlanningArmyArea(army);int objective=0;
    if(!PlanningScopeActive()||source<0||!ReadPlanningObjective(owner,source,objective))return publish(compute());
    struct CachedMove {
        PlanningDependency dependency;
        Result value;
        int source=-1,target=-1,role=-1;
        bool assigned=false,occupied=false;
        std::uint64_t fronts=0;
    };
    static std::unordered_map<CArmy *,CachedMove> moves;
    static std::uint64_t epoch=0;
    static CCountry *cachedOwner=nullptr;
    if(epoch!=PlanningEpoch()||cachedOwner!=owner){moves.clear();epoch=PlanningEpoch();cachedOwner=owner;}
    auto found=moves.find(army);
    if(found==moves.end()) {
        if(moves.size()>=4096)moves.erase(moves.begin());
        found=moves.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const bool assigned=a!=p->second.assignments.end();
    const int assignedTarget=assigned?a->second.target:-1,role=assigned?static_cast<int>(a->second.role):-1;
    const bool occupied=OperationAssigned(army);
    if(cached.source==source&&cached.assigned==assigned&&cached.target==assignedTarget&&
       cached.role==role&&cached.occupied==occupied&&cached.dependency.Valid()) {
        // New fronts may appear outside the former front's dependency footprint.
        if(cached.value.fronts)Fronts();
        if((!cached.value.fronts||cached.fronts==frontRevision)&&cached.dependency.Valid())return publish(cached.value);
    }
    PlanningReadScope read(cached.dependency);PlanningArea(source);WatchPlanningRules();
    if(assigned)PlanningArea(assignedTarget);
    cached.source=source;cached.assigned=assigned;cached.target=assignedTarget;cached.role=role;cached.occupied=occupied;
    cached.value=compute();cached.fronts=frontRevision;
    return publish(cached.value);
}
std::array<int,4> ReadCampaignMoveInputs(CArmy *army) {
    std::array<int,4> result{};
    if(!owner||army->country!=owner)return result;
    const auto plan=longCampaigns.find(ownerId);
    if(plan==longCampaigns.end())return result;
    result[0]=1;
    const auto identity=PlanningArmyIdentity(army);
    const auto order=identity?plan->second.assignments.find(*identity):plan->second.assignments.end();
    if(order!=plan->second.assignments.end()) {
        result[1]=1;result[2]=order->second.target;result[3]=static_cast<int>(order->second.role);
    }
    return result;
}
void RefreshCampaignMoveInputs(CCountry *country) {
    // Discover new fronts even when outer move results bypass CampaignMove.
    if(owner==country&&owner&&longCampaigns.find(ownerId)!=longCampaigns.end())Fronts();
}
"############], after: r############"bool FrontlineAdvance(CArmy *army,CArea *source,int &target,int &bonus) {
    // Retain two distinct objectives: a firing position for an unprofitable
    // attack must not hide a route to another front. Both share one bounded search.
    using Label=std::pair<int,int>;
    struct Flow { PlanningDependency dependency; std::vector<std::array<Label,2>> distance; };
    struct Advance { int objective=-1; std::set<int> finished; };
    static std::map<CArmy *,Advance> advances;
    using Profile=std::tuple<int,bool,int,int,int,int,float,bool>;
    static std::map<Profile,Flow> flows;
    static std::uint64_t epoch=0;
    const int count=g_Scene.GetNumAreas();
    if(count<=0||count>4194304)return false;
    if(epoch!=PlanningEpoch()){flows.clear();advances.clear();epoch=PlanningEpoch();}
    auto &board=Navigation();
    const auto ability=army->basicAbilities;
    const int domain=army->IsNavy()?1:(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport()?2:0);
    const bool crossCountry=ability->crossCountry;
    const int speed=NextTurnMovement(army,source);
    const bool radiusAttack=ability->UsesCombatRadius();
    float radius=radiusAttack?army->GetCombatRadius(owner):0;
    if(radiusAttack&&radius<=0&&ability->targetingMode==ARMY_TARGET_AIRSTRIKE)radius=owner->AirstrikeRadius();
    const Profile profile(domain,crossCountry,speed,ability->targetingMode,ability->minRange,ability->maxRange,radius,ability->canOccupy);
    auto found=flows.find(profile);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)*4>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=INT_MAX/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();WatchPlanningGoals();
        board.dependency.Valid();
        flow.distance.assign(count,std::array<Label,2>{{{far,-1},{far,-1}}});
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area) {
            return supports(area)&&(area->country==owner||
                (ability->canOccupy&&area->armyCount==0&&!IsFriendly(owner,area)&&
                 CanCountryOccupyTerritory(owner,area->country,IsDiplomacyAiControlled(owner))));
        };
        using Node=std::tuple<int,int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        auto seed=[&](int id,int bias,int objective) {
            auto &labels=flow.distance[id];
            int slot=labels[0].second==objective?0:labels[1].second==objective?1:1;
            const Label candidate(bias,objective);
            if(candidate>=labels[slot])return;
            labels[slot]=candidate;
            if(labels[1]<labels[0])std::swap(labels[0],labels[1]);
            pending.emplace(bias,id,objective);
        };
        auto biasOf=[&](CArea *area) {
            return static_cast<int>(400LL*std::max(1,speed)*1200/(1200+AreaObjectiveValue(owner,area)));
        };
        std::vector<int> seen(count,-1),depth(count),queue;
        for(int enemy=0;enemy<count;++enemy) {
            CArea *objective=g_Scene.GetArea(enemy);
            if(!std::get<3>(board.cells[enemy])) {
                if(ability->canOccupy&&objective->country!=owner&&transit(objective)&&
                   (Hostile(owner,objective)||(!objective->country&&AreaObjectiveValue(owner,objective)>=500)))
                    seed(enemy,biasOf(objective),enemy);
                continue;
            }
            if(!objective->info.enable||!IsEnemy(owner,objective))continue;
            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(transit(area))seed(id,bias,enemy);
            };
            if(radiusAttack) {
                for(int id:PlanningRadiusAreas(enemy,radius)) {
                    const float distance=g_Scene.GetTwoAreasDistance(id,enemy);
                    if(distance>0&&distance<radius)firingSite(id);
                }
            } else if(ability->targetingMode==ARMY_TARGET_RANGE) {
                // Reverse the directed graph; searching outward from the target
                // would invent firing positions on one-way map connections.
                queue.clear();queue.push_back(enemy);seen[enemy]=enemy;depth[enemy]=0;
                for(size_t index=0;index<queue.size();++index) {
                    const int id=queue[index],distance=depth[id];
                    if(distance>=std::max(1,ability->minRange))firingSite(id);
                    if(distance>=ability->maxRange)continue;
                    for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                        if(seen[incoming]==enemy)continue;
                        seen[incoming]=enemy;depth[incoming]=distance+1;queue.push_back(incoming);
                    }
                }
            } else for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,enemy))firingSite(id);
        }
        while(!pending.empty()) {
            int distance,id,objective;std::tie(distance,id,objective)=pending.top();pending.pop();
            const Label label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            if(!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,id);
                if(cost<=0||cost>speed||distance>far-cost*100LL)continue;
                seed(incoming,distance+cost*100,objective);
            }
        }
    }
    if(flow.distance[source->id][0].first==far)return false;
    auto progress=advances.find(army);
    if(progress==advances.end()&&advances.size()<8192)progress=advances.emplace(army,Advance{}).first;
    if(progress!=advances.end())for(const auto &label:flow.distance[source->id]) {
        if(label.second<0)continue;
        CArea *objective=g_Scene.GetArea(label.second);
        if(objective==source||(objective->armyCount>0&&PlanningAttackReach(owner,army,source,objective)))
            progress->second.finished.insert(label.second);
    }
    std::vector<std::tuple<int,int,int,int,int,int>> candidates;
    const bool remote=IsRemote(army);
    for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
        int remaining=far,objective=-1,continuing=1;
        for(const auto &before:flow.distance[source->id]) {
            if(before.second<0||(progress!=advances.end()&&progress->second.finished.count(before.second)))continue;
            // Without a retained duty, use only the nearest objective, preserving
            // strict descent even when the per-turn tracking budget is full.
            if(progress==advances.end()&&before!=flow.distance[source->id][0])continue;
            for(const auto &after:flow.distance[move.first])if(after.second==before.second&&after.first<before.first) {
                const int priority=progress!=advances.end()&&progress->second.objective==after.second?0:1;
                if(std::make_pair(priority,after.first)<std::make_pair(continuing,remaining)) {
                    continuing=priority;remaining=after.first;objective=after.second;
                }
            }
        }
        if(objective<0)continue;
        // Rank sheltered progress before exposed front cells. Otherwise all eight
        // expensive safety checks can reject the closest cells and hide a safe
        // intermediate move that still uses this turn's remaining movement.
        int exposed=0;
        if(remote&&ExpectedEnemyPower(owner,move.first)>0) {
            const auto contacts=EnemyContacts(move.first);
            if(std::any_of(contacts.begin(),contacts.end(),[](const ThreatContact &contact){return !contact.moveOnly;})) {
                exposed=2;
                CArea *stage=PlanningArea(move.first);
                if(stage->country==owner)for(int i=0;i<stage->armyCount;++i) {
                    CArmy *guard=stage->GetArmy(i);
                    if(guard&&guard->hp>0&&!IsRemote(guard)&&!guard->IsTransport()&&!guard->HasCard(COMMANDER))exposed=1;
                }
            }
        }
        candidates.emplace_back(exposed,continuing,remaining,move.second,move.first,objective);
    }
    const size_t retained=std::min<size_t>(8,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+retained,candidates.end());
    for(size_t i=0;i<retained;++i) {
        int exposed,continuing,remaining,cost,id,objective;
        std::tie(exposed,continuing,remaining,cost,id,objective)=candidates[i];
        if(ConstrainMoveValue(source,g_Scene.GetArea(id),army,1)<=0)continue;
        if(progress!=advances.end())progress->second.objective=objective;
        target=id;bonus=360+cost*20+std::min(360,ArmyPower(army)/2);
        return true;
    }
    return false;
}

bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr,bool idle=false) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       (!idle&&IsLowHealth(army,0.25f))||NeedsRecovery(army)||(!idle&&OperationAssigned(army)))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    // Use the same strictly decreasing topological distance for ordinary and
    // leftover movement. Picture-space distance cannot justify a redeployment.
    Fronts();
    if(readFronts)*readFronts=true;
    target=-1;bonus=0;
    if(written)*written=true;
    return FrontlineAdvance(army,source,target,bonus);
}
struct Choice { CampaignGoal goal; std::vector<int> targets; int time=Unreachable,target=-1; };
Choice EvaluateUncached(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    MAP_TIMING_SCOPE("ai-campaign-evaluate");
    Choice result;
    {
        MAP_TIMING_SCOPE("ai-campaign-goal-targets");
        result.goal=goal; result.targets=CampaignGoalTargets(country,goal);
        if (CampaignGoalDone(country,goal)) return result;
    }
    std::vector<Road *> available;
    std::vector<std::pair<CArmy *,std::uint64_t>> versions;
    const auto enemy=goal.enemy.empty()?nullptr:g_GameManager.FindCountry(goal.enemy.c_str());
    const bool allUnits=!goal.armies.empty()||(enemy&&enemy->defeatType==ARMY);
    {
    MAP_TIMING_SCOPE("ai-campaign-roads");
    for(CArmy *unit:units) if(unit->basicAbilities->canOccupy||allUnits) {
        auto &road=Routes(unit);
        available.push_back(&road);versions.emplace_back(unit,road.revision);
    }
    }
    auto &cached=goalArrivals[allUnits?1:0];
    if(cached.times.size()!=g_Scene.GetNumAreas()) {
        cached.rows.clear();
        cached.roads.clear();cached.times.assign(g_Scene.GetNumAreas(),-1);
        cached.fastest.assign(cached.times.size(),{nullptr,0});
        cached.stamps.assign(cached.times.size(),0);
    }
    if(cached.roads!=versions) {
        if(++cached.generation==0){std::fill(cached.stamps.begin(),cached.stamps.end(),0);cached.generation=1;}
        cached.roads=versions;
    }
    // A changed winner does not invalidate the arrival times of other units.
    // Keep those columns, bounded to 16 MiB per capture/army goal category.
    const bool retainRows=cached.times.size()<=4194304/std::max<size_t>(1,versions.size());
    std::vector<ArrivalCache::Row *> rows;
    for(auto it=cached.rows.begin();it!=cached.rows.end();) {
        if(std::none_of(versions.begin(),versions.end(),[&](const std::pair<CArmy *,std::uint64_t> &v){return v.first==it->first;}))
            it=cached.rows.erase(it);
        else ++it;
    }
    for(const auto &version:versions) {
        auto &row=cached.rows[version.first];
        if(row.revision!=version.second||(retainRows&&row.times.size()!=cached.times.size())) {
            row.revision=version.second;row.changed=cached.generation;
            if(retainRows)row.times.assign(cached.times.size(),-1);
        }
        if(!retainRows)std::vector<int>().swap(row.times);
        rows.push_back(&row);
    }
    const std::map<CArmy *,std::uint64_t> current(versions.begin(),versions.end());
    std::vector<size_t> changedRows;
    for(size_t index=0;index<rows.size();++index)
        if(rows[index]->changed==cached.generation)changedRows.push_back(index);
    // Different armies inspect the same coordinates in this synchronous evaluation.
    // Store the actual runtime result, including integer truncation and wrapping;
    // discard it before any action can change the map.
    EvaluationDistances distances(g_Scene.GetNumAreas());
    auto ensureArrival=[&](int target) {
        int &arrival=cached.times[target];
        const auto stamp=cached.stamps[target];
        if(arrival>=0&&stamp==cached.generation)return;
        auto &fastest=cached.fastest[target];
        const auto old=current.find(fastest.first);
        const bool reset=arrival<0||old==current.end()||old->second!=fastest.second;
        if(reset){arrival=Unreachable;fastest={nullptr,0};}
        // Other goals may not have been queried for several roster changes.
        // Compare every route changed since this target's own last query.
        auto consider=[&](size_t index) {
            int time=retainRows?rows[index]->times[target]:-1;
            if(time<0) {
                // The arrival row already retains this result for the same road
                // revision; avoid a second allocated cache entry for every goal.
                time=RouteTo(*available[index],target,!retainRows,&distances).time;
                if(retainRows)rows[index]->times[target]=time;
            }
            if(!fastest.first||time<arrival){arrival=time;fastest=versions[index];}
        };
        if(!reset&&stamp!=0&&stamp+1==cached.generation) {
            for(size_t index:changedRows)consider(index);
        } else for(size_t index=0;index<available.size();++index) {
            if(reset||rows[index]->changed>stamp)consider(index);
        }
        cached.stamps[target]=cached.generation;
    };
    long long sequential=0,bestPriority=-1; int first=Unreachable,slowest=0;
    {
    MAP_TIMING_SCOPE("ai-campaign-target-scores");
    const auto campaign=longCampaigns.find(country->id);
    for (int target:result.targets) {
        if(campaign!=longCampaigns.end()&&campaign->second.avoidTarget==target&&Round()<campaign->second.avoidUntil){slowest=Unreachable;continue;}
        ensureArrival(target);
        const int arrival=cached.times[target];
        if (arrival==Unreachable) { slowest=Unreachable; continue; }
        sequential+=arrival; slowest=std::max(slowest,arrival);
        first=std::min(first,arrival);
        const long long priority=(160LL+AreaObjectiveValue(country,g_Scene.GetArea(target)))*1000/(100+arrival);
        if(priority>bestPriority){bestPriority=priority;result.target=target;}
    }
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
Choice Evaluate(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    if(goal.enemy.empty()||!goal.areas.empty()||!goal.holdAreas.empty()||!goal.armies.empty()||
       !goal.resources.empty()||goal.earliest||goal.deadline||goal.hold||goal.deny)
        return EvaluateUncached(country,goal,units);
    struct CachedChoice {
        PlanningDependency dependency;
        std::vector<CArmy *> units;
        Choice value;
        int avoid=-1,until=0,defeat=-1;
    };
    static std::map<std::string,CachedChoice> choices;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){choices.clear();epoch=PlanningEpoch();}
    auto found=choices.find(goal.id);
    if(found==choices.end()) {
        if(choices.size()>=64)return EvaluateUncached(country,goal,units);
        found=choices.emplace(std::piecewise_construct,std::forward_as_tuple(goal.id),std::tuple<>()).first;
    }
    const auto current=longCampaigns.find(country->id);
    const int avoid=current==longCampaigns.end()?-1:current->second.avoidTarget;
    const int until=current==longCampaigns.end()?0:current->second.avoidUntil;
    CCountry *enemy=g_GameManager.FindCountry(goal.enemy.c_str());
    const int defeat=enemy?static_cast<int>(enemy->defeatType):-1;
    auto &cached=found->second;
    if(cached.units==units&&cached.value.goal.enemy==goal.enemy&&cached.avoid==avoid&&
       cached.until==until&&cached.defeat==defeat&&cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningGoals();WatchPlanningRules();
    cached.units=units;cached.avoid=avoid;cached.until=until;cached.defeat=defeat;
    cached.value=EvaluateUncached(country,goal,units);
    return cached.value;
}

struct CampaignUnit {
    PlanningDependency dependency;
    std::string identity;
    bool named=false,eligible=false;
    int area=-1,index=-1,power=0;
};
std::map<CArmy *,CampaignUnit> campaignRoster;
std::map<std::string,CArmy *> campaignLive;
std::map<std::string,std::vector<CArmy *>> campaignIdentityMembers;
std::uint64_t campaignRosterEpoch=0;
CCountry *campaignRosterCountry=nullptr;
std::set<CArmy *> &DirtyCampaignUnits() {
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void CampaignUnitInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyCampaignUnits().insert(static_cast<CArmy *>(army));
}
void RemoveCampaignIdentity(CArmy *army,CampaignUnit &unit) {
    if(!unit.named)return;
    auto group=campaignIdentityMembers.find(unit.identity);
    auto &members=group->second;
    members.erase(std::remove(members.begin(),members.end(),army),members.end());
    if(members.empty()) { campaignLive.erase(unit.identity);campaignIdentityMembers.erase(group); }
    else campaignLive[unit.identity]=members.size()==1?members.front():nullptr;
    unit.named=false;unit.identity.clear();
}
void PublishCampaignIdentity(CArmy *army,const char *identity) {
    auto &unit=campaignRoster.at(army);
    if(unit.named&&identity&&unit.identity==identity)return;
    RemoveCampaignIdentity(army,unit);
    if(!identity)return;
    unit.named=true;unit.identity=identity;
    auto &members=campaignIdentityMembers[unit.identity];members.push_back(army);
    campaignLive[unit.identity]=members.size()==1?army:nullptr;
}
void ClearCampaignRoster() {
    campaignRoster.clear();campaignLive.clear();campaignIdentityMembers.clear();
    DirtyCampaignUnits().clear();campaignRosterEpoch=0;campaignRosterCountry=nullptr;
}
void RefreshCampaignRoster(CCountry *country) {
    static PlanningChangeSet changes;
    const bool fresh=campaignRosterEpoch!=PlanningEpoch()||campaignRosterCountry!=country;
    if(fresh){ClearCampaignRoster();campaignRosterEpoch=PlanningEpoch();campaignRosterCountry=country;}
    std::set<CArmy *> pending;
    pending.swap(DirtyCampaignUnits());
    if(fresh)for(const auto &entry:PlanningArmies())pending.insert(entry.first);
    else for(int id:changes.Areas()) {
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->info.enable&&area->country==country)
            for(int index=0;index<area->armyCount;++index)if(area->GetArmy(index))pending.insert(area->GetArmy(index));
    }
    changes.Clear();
    for(CArmy *army:pending) {
        // A dirty address may already have been freed. Resolve its live location
        // before reading any unit data, as in the shared planning roster.
        const int id=PlanningArmyArea(army);
        CArea *area=id<0?nullptr:g_Scene.GetArea(id);
        if(!area||area->country!=country||army->country!=country||army->hp<=0||!army->basicAbilities) {
            auto found=campaignRoster.find(army);
            if(found!=campaignRoster.end()){RemoveCampaignIdentity(army,found->second);campaignRoster.erase(found);}
        } else {
            auto &unit=campaignRoster[army];
            unit.dependency.OnInvalidate(CampaignUnitInvalidated,army);
            PlanningReadScope read(unit.dependency);PlanningArea(id);WatchPlanningRules();
            PublishCampaignIdentity(army,GetArmyInstanceId(army));
            unit.area=id;unit.index=area->GetArmyIdx(army);
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&!NeedsRecovery(army)&&
                DefenseAllowsDeparture(area,{army});
            unit.power=unit.eligible?ArmyPower(army):0;
        }
        DirtyCampaignUnits().erase(army);
    }
}
void Log(const CampaignState &plan,const char *event) {
    WriteNativeLog("AICampaign","country=%s event=%s goal=%s phase=%d target=%d round=%d eta=%d assigned=%d required=%d completed=%d stalls=%d",
        owner->id,event,plan.goal.c_str(),static_cast<int>(plan.phase),plan.target,Round(),plan.eta,plan.assigned,plan.required,plan.completed,plan.stalls);
}
}

void ResetLongCampaigns() {
    longCampaigns.clear();ClearRoads();ClearArrivals();frontHints.clear();frontDependency.Clear();
    ClearCampaignRoster();
    owner=nullptr;ownerId.clear();roadEpoch=roadClock=frontRevision=0;frontTarget=frontDestination=-1;settled=true;
}
void CampaignActionSettled(CCountry *country) { if (country==owner) settled=true; }
void BeginCampaign(CCountry *country) {
    MAP_TIMING_SCOPE("ai-campaign");
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { ClearRoads();ClearArrivals();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
    ownerId=country->id;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if (!settled && !newRound) return;
    settled=false;
    while(roadCells>524288&&!roads.empty()) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    if(newRound&&plan.stalls>=3) {
        plan.avoidTarget=plan.target;plan.avoidUntil=Round()+2;plan.target=-1;plan.assignments.clear();plan.stalls=0;
        Log(plan,"blocked_target");
    }
    RefreshCampaignRoster(country);
    auto &live=campaignLive;
    std::vector<CArmy *> units;
    for (const auto &entry:campaignRoster) {
        const auto &unit=entry.second;
        if(unit.eligible&&(!unit.named||live.at(unit.identity)==entry.first))units.push_back(entry.first);
    }
    struct RankedArmy { CArmy *army; bool committed; int power,area,index; size_t order; };
    std::vector<RankedArmy> ranked;
    ranked.reserve(units.size());
    for(CArmy *army:units) {
        const auto &unit=campaignRoster.at(army);
        ranked.push_back({army,unit.named&&plan.assignments.count(unit.identity)!=0,unit.power,unit.area,
                          unit.index,ranked.size()});
    }
    const size_t retained=std::min<size_t>(MaxPlanners,ranked.size());
    std::partial_sort(ranked.begin(),ranked.begin()+retained,ranked.end(),[](const RankedArmy &a,const RankedArmy &b){
        if(a.committed!=b.committed)return a.committed;
        if(a.power!=b.power)return a.power>b.power;
        return std::tie(a.area,a.index,a.order)<std::tie(b.area,b.index,b.order);
    });
    units.clear();
    for(size_t i=0;i<retained;++i)units.push_back(ranked[i].army);
    for(auto it=roads.begin();it!=roads.end();) {
        if(!PlanningArmies().count(it->first)||it->first->country!=country) { auto old=it++;EraseRoad(old); } else ++it;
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
    // Preserve useful progress, but reconsider a substantially better nearby endpoint.
    if(plan.stalls<2&&finalTarget>=0&&
       std::find(chosen.targets.begin(),chosen.targets.end(),plan.destination)!=chosen.targets.end()) {
        int previousTime=Unreachable,nextTime=Unreachable;
        for(CArmy *army:units){
            previousTime=std::min(previousTime,RouteTo(army,plan.destination).time);
            nextTime=std::min(nextTime,RouteTo(army,finalTarget).time);
        }
        const long long previousValue=160+AreaObjectiveValue(country,g_Scene.GetArea(plan.destination));
        const long long nextValue=160+AreaObjectiveValue(country,g_Scene.GetArea(finalTarget));
        if(previousTime<Unreachable&&previousValue*(100+nextTime)*5>=nextValue*(100+previousTime)*4)
            finalTarget=plan.destination;
    }
    plan.destination=finalTarget;
    int target=finalTarget,bestRoad=Unreachable;
    for(CArmy *army:units) if(finalTarget>=0) {
        const auto route=RouteTo(army,finalTarget);
        if(route.time<bestRoad){
            bestRoad=route.time;
            CArea *barrier=route.barrier>=0?g_Scene.GetArea(route.barrier):nullptr;
            target=Hostile(country,barrier)&&barrier->armyCount>0?route.barrier:finalTarget;
        }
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
    const bool concentrate=objective&&objective->armyCount>0&&AreaObjectiveValue(country,objective)>=500;
    if(concentrate)plan.required=std::max(plan.required,Strength(objective)*3/2+
        FutureEnemyPower(country,target)/2+std::min(800,AreaObjectiveValue(country,objective)/2));
    const int captureNeed=concentrate?2:1;
    int capturers=0;
    plan.assigned=0;
    std::map<int,std::vector<CArmy *>> departing;
    for(auto it=plan.assignments.begin();it!=plan.assignments.end();) {
        auto found=live.find(it->first);
        if(found==live.end()||it->second.target!=target||std::find(units.begin(),units.end(),found->second)==units.end()||
            RouteTo(found->second,target).time==Unreachable){it=plan.assignments.erase(it);continue;}
        CArmy *army=found->second;int source=PlanningArmyArea(army),power=ArmyPower(army);
        if(plan.assigned>=plan.required&&(capturers>=captureNeed||!army->basicAbilities->canOccupy)) {
            it=plan.assignments.erase(it);continue;
        }
        auto leaving=departing[source];leaving.push_back(army);
        if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving)) {it=plan.assignments.erase(it);continue;}
        departing[source]=std::move(leaving);plan.assigned+=power;
        if(army->basicAbilities->canOccupy)++capturers;
        ++it;
    }
    if(objective) {
        std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){return RouteTo(a,target).time<RouteTo(b,target).time;});
        for(CArmy *army:units) {
            const auto route=RouteTo(army,target);
            if(route.time==Unreachable)continue;
            const std::string id=Identity(army);if(id.empty()||plan.assignments.count(id))continue;
            // Generated identities must enter the same collision table immediately.
            PublishCampaignIdentity(army,id.c_str());
            if(plan.assigned>=plan.required && (capturers>=captureNeed||!army->basicAbilities->canOccupy))continue;
            const int source=PlanningArmyArea(army),power=ArmyPower(army);
            auto leaving=departing[source];leaving.push_back(army);
            if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving))continue;
            CampaignAssignment order;order.target=target;order.arrival=Round()+(route.time+99)/100;
            order.role=IsRemote(army)?CampaignRole::Fire:army->basicAbilities->canOccupy?CampaignRole::Capture:CampaignRole::Screen;
            plan.assignments[id]=order;live[id]=army;plan.assigned+=power;departing[source]=std::move(leaving);
            if(army->basicAbilities->canOccupy)++capturers;
        }
    }
    int distance=0,ready=0;
    for(const auto &a:plan.assignments) {
        CArmy *army=live[a.first];const auto route=RouteTo(army,target);distance+=route.time;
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
                auto old=supplyRoutes.find(next);if(cost>supplyBudget||(old!=supplyRoutes.end()&&old->second<=cost))continue;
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

bool CampaignAllowsAllAt(int target) {
    if(!owner||longCampaigns.find(ownerId)==longCampaigns.end())return true;
    CArea *area=g_Scene.GetArea(target);
    return (area&&area->country==owner&&DefenseNeed(owner,target)>0)||Hostile(owner,area);
}
bool CampaignAllows(CArmy *army,int target) {
    if(!owner||army->country!=owner)return true;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return true;
    const auto id=PlanningArmyIdentity(army);auto order=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(order==p->second.assignments.end())return true;
    if(target==order->second.target)return true;
    // Operations already enforce a two-turn approach and simulate the whole force.
    // The campaign's solo breach estimate must not veto a cooperative local attack.
    // Continuing the strategic target is rewarded by its value-based bonus below.
    return CampaignAllowsAllAt(target);
}
int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return 0;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(a==p->second.assignments.end()||a->second.target!=target)return 0;
    CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(target);
    if(!source||!objective)return 0;
    if(objective->armyCount>0) {
        CArmy *defender=objective->GetArmy(0);
        const auto hit=ForecastCombat(source,source,army,objective,defender,army->hp,defender->hp);
        if(hit.deathChance>0.10)return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counterRisk>0&&hit.killChance<0.90)return 0;
    }
    const int continuity=std::min(1000,160+AreaObjectiveValue(owner,objective)/4);
    return a->second.role==CampaignRole::Fire?continuity*5/4:continuity;
}
bool MobilizeIdleArmy(CArmy *army,int &target,int &bonus) {
    if(!owner||!army||army->country!=owner||GarrisonReserved(army))return false;
    for(const auto &attack:AttackOptions(army))if(attack.second>0)return false;
    // Called only after all scored attacks and assigned moves failed. An old
    // legal-but-unprofitable order must not consume the rest of this turn.
    return MobilizeRear(army,target,bonus,nullptr,nullptr,true);
}

static int CampaignApproach(CArmy *army,CArea *objective,const RoadNode &direct) {
    CArea *source=PlanningArea(PlanningArmyArea(army));
    if(!source||!objective||objective->armyCount<=0||AreaObjectiveValue(owner,objective)<500||
       PlanningAttackReach(owner,army,source,objective))return direct.step;
    std::vector<std::pair<float,int>> candidates;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,objective->id)) {
        CArea *stage=PlanningArea(id);
        if(!stage||!stage->info.enable||stage==source||
           (stage->country!=owner&&(!Hostile(owner,stage)||stage->armyCount>0))||
           !stage->CanContainArmy(army)||!PlanningAttackReach(owner,army,stage,objective))continue;
        candidates.emplace_back(g_Scene.GetTwoAreasDistance(source->id,id),id);
    }
    const size_t count=std::min<size_t>(12,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+count,candidates.end());
    int step=direct.step;
    long long best=LLONG_MAX;
    for(size_t i=0;i<count;++i) {
        CArea *stage=PlanningArea(candidates[i].second);
        const auto route=RouteTo(army,stage->id);
        if(route.time==Unreachable||route.time>direct.time+100||route.barrier>=0||route.step<0||
           !PlanningCanMove(source->id,route.step,source->GetArmyIdx(army)))continue;
        const int power=Strength(stage),capacity=std::max(1,GetAreaUnitCapacity(stage->id));
        const int pressure=ExpectedEnemyPower(owner,stage->id);
        // Distribute the assault across legal entry directions. Existing stacks
        // and capacity are live dependencies, so arrivals release other flanks.
        const long long score=route.time*8LL+GetAreaOccupiedUnitCount(stage)*240LL/capacity+
            std::min(600,power/2)+std::max(0,pressure-power-ArmyPower(army));
        if(score<best){best=score;step=route.step;}
    }
    return step;
}

bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner||NeedsRecovery(army))return false;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return false;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    struct Result { bool offered=false,written=false,fronts=false;int target=-1,bonus=0; };
    auto compute=[&]() {
        Result result;
        if(a==p->second.assignments.end()) {
            result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
            return result;
        }
        if(a->second.role==CampaignRole::Fire) {
            CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(a->second.target);
            if(source&&objective&&objective->armyCount>0&&OperationAssigned(army)&&
               PlanningAttackReach(owner,army,source,objective))return result;
        }
        const auto route=RouteTo(army,a->second.target);
        CArea *objective=PlanningArea(a->second.target);
        result.written=true;result.target=CampaignApproach(army,objective,route);
        result.bonus=std::min(2000,240+AreaObjectiveValue(owner,objective)/2);
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army));
        result.offered=source&&result.target>=0&&PlanningCanMove(source->id,result.target,source->GetArmyIdx(army));
        if(!result.offered)result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
        return result;
    };
    auto publish=[&](const Result &result) {
        // Early failure used to leave both output arguments untouched.
        if(result.written){target=result.target;bonus=result.bonus;}
        return result.offered;
    };
    const int source=PlanningArmyArea(army);int objective=0;
    if(!PlanningScopeActive()||source<0||!ReadPlanningObjective(owner,source,objective))return publish(compute());
    struct CachedMove {
        PlanningDependency dependency;
        Result value;
        int source=-1,target=-1,role=-1;
        bool assigned=false,occupied=false;
        std::uint64_t fronts=0;
    };
    static std::unordered_map<CArmy *,CachedMove> moves;
    static std::uint64_t epoch=0;
    static CCountry *cachedOwner=nullptr;
    if(epoch!=PlanningEpoch()||cachedOwner!=owner){moves.clear();epoch=PlanningEpoch();cachedOwner=owner;}
    auto found=moves.find(army);
    if(found==moves.end()) {
        if(moves.size()>=4096)moves.erase(moves.begin());
        found=moves.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const bool assigned=a!=p->second.assignments.end();
    const int assignedTarget=assigned?a->second.target:-1,role=assigned?static_cast<int>(a->second.role):-1;
    const bool occupied=OperationAssigned(army);
    if(cached.source==source&&cached.assigned==assigned&&cached.target==assignedTarget&&
       cached.role==role&&cached.occupied==occupied&&cached.dependency.Valid()) {
        // New fronts may appear outside the former front's dependency footprint.
        if(cached.value.fronts)Fronts();
        if((!cached.value.fronts||cached.fronts==frontRevision)&&cached.dependency.Valid())return publish(cached.value);
    }
    PlanningReadScope read(cached.dependency);PlanningArea(source);WatchPlanningRules();
    if(assigned)PlanningArea(assignedTarget);
    cached.source=source;cached.assigned=assigned;cached.target=assignedTarget;cached.role=role;cached.occupied=occupied;
    cached.value=compute();cached.fronts=frontRevision;
    return publish(cached.value);
}
std::array<int,4> ReadCampaignMoveInputs(CArmy *army) {
    std::array<int,4> result{};
    if(!owner||army->country!=owner)return result;
    const auto plan=longCampaigns.find(ownerId);
    if(plan==longCampaigns.end())return result;
    result[0]=1;
    const auto identity=PlanningArmyIdentity(army);
    const auto order=identity?plan->second.assignments.find(*identity):plan->second.assignments.end();
    if(order!=plan->second.assignments.end()) {
        result[1]=1;result[2]=order->second.target;result[3]=static_cast<int>(order->second.role);
    }
    return result;
}
void RefreshCampaignMoveInputs(CCountry *country) {
    // Discover new fronts even when outer move results bypass CampaignMove.
    if(owner==country&&owner&&longCampaigns.find(ownerId)!=longCampaigns.end())Fronts();
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"void ResetOperationState() {
    ++operationGeneration;
    // Retain nodes across actions, but expose only the current partial allocation.
    // A large live roster is allowed in full and released at the next rebuild.
    if(operationEpoch!=PlanningEpoch()||operationGeneration==0||operationArmies.size()>8192) {
        operationArmies.clear();operationGeneration=1;operationEpoch=PlanningEpoch();
    }
}
OperationArmyState &WriteOperationArmy(CArmy *army) {
    auto &state=operationArmies[army];
    if(state.generation!=operationGeneration) {
        state.generation=operationGeneration;state.assigned=false;state.opportunity=0;
    }
    return state;
}
const OperationArmyState *ReadOperationArmy(CArmy *army) {
    const auto found=operationArmies.find(army);
    return found!=operationArmies.end()&&found->second.generation==operationGeneration?&found->second:nullptr;
}
const Order *ReadOperationOrder(CArmy *army) {
    const auto state=ReadOperationArmy(army);
    return state&&state->assigned?&state->order:nullptr;
}
void WriteOperationOrder(CArmy *army,const Order &order) {
    auto &state=WriteOperationArmy(army);state.order=order;state.assigned=true;
}
std::map<CArmy *, Order> garrisons;
std::map<int, int> recruitment;
std::map<int, CArmy *> firstStrikes;
struct Approaches {
    PlanningDependency dependency;
    PlanningDependency routeDependency;
    struct Position { int phase, id, remaining, step, staging, uses; };
    std::vector<Position> route;
    std::unordered_map<int, Participant> attacks, deployments;
    std::uint64_t used = 0, revision = 0;
};
std::map<CArmy *, Approaches> approachCache;
std::uint64_t approachEpoch = 0, approachClock = 0;
size_t approachRouteCells = 0, approachResultCells = 0;
std::set<CArmy *> &DirtyApproaches() {
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void ApproachInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyApproaches().insert(static_cast<CArmy *>(army));
}
void EraseApproach(std::map<CArmy *,Approaches>::iterator entry) {
    approachRouteCells-=entry->second.route.size();
    approachResultCells-=entry->second.attacks.size()+entry->second.deployments.size();approachCache.erase(entry);
}
std::map<int,std::vector<Participant>> operationTargets,operationDeployments;
std::map<int,std::uint64_t> deploymentRevisions;
std::vector<std::vector<CArmy *>> publishedSources;
struct PublishedApproach {
    std::vector<int> attacks,deployments;
    std::uint64_t revision=0;
    int source=-1,index=-1;
};
std::map<CArmy *,PublishedApproach> publishedApproaches;
std::set<int> changedTargets,changedDeployments;
std::vector<int> previousAreaOrder;
std::uint64_t publicationEpoch=0,approachRevision=0;

void RemovePublishedApproach(CArmy *army) {
    const auto found=publishedApproaches.find(army);
    if(found==publishedApproaches.end())return;
    auto &members=publishedSources[found->second.source];
    members.erase(std::remove(members.begin(),members.end(),army),members.end());
    auto remove=[&](std::map<int,std::vector<Participant>> &groups,const std::vector<int> &ids,std::set<int> &changed) {
        for(int id:ids) {
            auto group=groups.find(id);
            auto &units=group->second;
            units.erase(std::remove_if(units.begin(),units.end(),[&](const Participant &unit){return unit.army==army;}),units.end());
            if(units.empty())groups.erase(group);
            changed.insert(id);
        }
    };
    remove(operationTargets,found->second.attacks,changedTargets);
    remove(operationDeployments,found->second.deployments,changedDeployments);
    publishedApproaches.erase(found);
}

void PublishApproach(CArmy *army,int source,int index,std::uint64_t revision,
                     const std::unordered_map<int,Participant> &attacks,
                     const std::unordered_map<int,Participant> &deployments) {
    const auto known=publishedApproaches.find(army);
    if(known!=publishedApproaches.end()&&known->second.revision==revision&&known->second.source==source&&known->second.index==index)return;
    RemovePublishedApproach(army);
    auto &record=publishedApproaches[army];record.revision=revision;record.source=source;record.index=index;
    if(publishedSources.size()<=static_cast<size_t>(source))publishedSources.resize(source+1);
    publishedSources[source].push_back(army);
    auto add=[&](std::map<int,std::vector<Participant>> &groups,const std::unordered_map<int,Participant> &values,
                 std::vector<int> &ids,std::set<int> &changed) {
        for(const auto &entry:values) {
            auto unit=entry.second;unit.index=index;
            groups[entry.first].push_back(unit);ids.push_back(entry.first);changed.insert(entry.first);
        }
    };
    add(operationTargets,attacks,record.attacks,changedTargets);
    add(operationDeployments,deployments,record.deployments,changedDeployments);
}

int Strength(CArea *area) {
    int result = 0;
    for (int i = 0; i < area->armyCount; ++i) result += ArmyPower(area->GetArmy(i));
    return result;
}
bool CanCapture(const Participant &unit, CArea *target) {
    ArmyDef *ability = unit.army->basicAbilities;
    CArea *position = g_Scene.GetArea(unit.position);
    return ability->canOccupy && !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
           position->info.sea == target->info.sea;
}
int LossValue(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
            static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength()))) +
            (damage >= army->hp ? VictoryArmyValue(army) : 0);
}

struct ApproachSite {
    PlanningDependency dependency;
    bool expansion=false;
    int deadline=0,pressure=0;
    std::vector<int> targets;
};
const ApproachSite *ReadApproachSite(CCountry *country,CArmy *army,CArea *position) {
    // Ordinary adjacency attacks share all these inputs across units. Bound the
    // table and its per-site target payload; other maps/units use the same direct calculation.
    if(army->basicAbilities->UsesCombatRadius()||army->basicAbilities->targetingMode==ARMY_TARGET_RANGE||
       g_Scene.GetNumAreas()>32768||g_Scene.GetNumAdjacentAreas(position->id)>16)return nullptr;
    static std::deque<ApproachSite> sites;
    static std::uint64_t epoch=0;
    static CCountry *owner=nullptr;
    if(epoch!=PlanningEpoch()||owner!=country) {
        sites.clear();sites.resize(g_Scene.GetNumAreas());epoch=PlanningEpoch();owner=country;
    }
    auto &site=sites[position->id];
    if(site.dependency.Valid())return &site;
    PlanningReadScope read(site.dependency);
    WatchPlanningRules();WatchPlanningTransit(position->id,country);
    site.deadline=position->country==country&&InitialRequiredDefense(country,position->id)>0?
        DefenseDeadline(country,position->id):0;
    site.expansion=position->armyCount==0&&position->country!=country&&!IsFriendly(country,position)&&
        CanCountryOccupyTerritory(country,position->country,IsDiplomacyAiControlled(country));
    site.targets=PlanningAttackTargets(country,army,position);
    site.pressure=site.targets.empty()?0:ExpectedEnemyPower(country,position->id);
    return &site;
}

void CompactApproachRoute(std::vector<Approaches::Position> &route,int count) {
    struct Scratch {
        std::vector<int> attack,deployment;
        std::vector<unsigned int> seen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    scratch.attack.resize(count);scratch.deployment.resize(count);scratch.seen.resize(count,0);
    if(++scratch.generation==0){std::fill(scratch.seen.begin(),scratch.seen.end(),0);scratch.generation=1;}
    for(size_t index=0;index<route.size();++index) {
        auto &node=route[index];node.uses=0;
        if(scratch.seen[node.id]!=scratch.generation) {
            scratch.seen[node.id]=scratch.generation;scratch.attack[node.id]=scratch.deployment[node.id]=-1;
        }
        auto offer=[&](int &previous,int use) {
            if(previous>=0) {
                auto &old=route[previous];
                const int round=std::min(node.phase,1),before=std::min(old.phase,1);
                if(before<round)return;
                if(before==round) {
                    const bool moves=round>0&&node.step>=0,previousMoves=round>0&&old.step>=0;
                    if(previousMoves!=moves) { if(previousMoves)return; }
                    else if(old.remaining>=node.remaining)return;
                }
                old.uses&=~use;
            }
            previous=static_cast<int>(index);node.uses|=use;
        };
        if(node.remaining>0)offer(scratch.attack[node.id],1);
        offer(scratch.deployment[node.id],2);
    }
    // Keep an executable approach ahead of a same-round wait before publishing
    // candidates; otherwise later task selection never sees the moving route.
    route.erase(std::remove_if(route.begin(),route.end(),[](const Approaches::Position &node){return node.uses==0;}),route.end());
}

void FindApproaches(CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) {
        RemovePublishedApproach(army);return;
    }
    if (IsConquestScenarioArmyMovementBlocked(army, source->id)) {
        std::unordered_map<int,Participant> stationed;
        if (InitialRequiredDefense(source->country, source->id)>0) {
            Participant unit; unit.source=source; unit.army=army; unit.index=index;
            unit.position=unit.staging=source->id;
            stationed.emplace(source->id,unit);
        }
        PublishApproach(army,source->id,index,++approachRevision,std::unordered_map<int,Participant>(),stationed);
        return;
    }
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachRouteCells=approachResultCells=0; approachEpoch = PlanningEpoch(); }
    if (!approachCache.count(army) && approachCache.size() >= 4096) {
        auto oldest = std::min_element(approachCache.begin(), approachCache.end(),
            [](const std::pair<CArmy *const, Approaches> &a, const std::pair<CArmy *const, Approaches> &b) { return a.second.used < b.second.used; });
        EraseApproach(oldest);
    }
    auto &cached = approachCache[army]; cached.used = ++approachClock;
    cached.dependency.OnInvalidate(ApproachInvalidated,army);
    if (cached.dependency.Valid()) {
        PublishApproach(army,source->id,index,cached.revision,cached.attacks,cached.deployments);
        return;
    }
    PlanningReadScope scope(cached.dependency);
    MAP_TIMING_SCOPE("ai-approaches");
    PlanningArea(source->id); WatchPlanningRules();
    if(!cached.routeDependency.Valid()) {
    MAP_TIMING_SCOPE("ai-approach-route");
    PlanningReadScope routeRead(cached.routeDependency);
    WatchPlanningArmyMovement(source->id,index);WatchPlanningRules();
    PlanningMoveContext movement(source->id,index);
    approachRouteCells-=cached.route.size();cached.route.clear();
    const int count = g_Scene.GetNumAreas();
    struct Scratch {
        std::vector<int> remaining,steps,staging;
        std::vector<unsigned int> seen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &remaining=scratch.remaining,&steps=scratch.steps,&staging=scratch.staging;
    auto &seen=scratch.seen;
    auto &generation=scratch.generation;
    remaining.resize(count * 3); steps.resize(count * 3); staging.resize(count * 3); seen.resize(count * 3, 0);
    if (++generation == 0) { std::fill(seen.begin(), seen.end(), 0); generation = 1; }
    using Node = std::tuple<int, int, int>;
    std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
    const int initial = army->active ? std::max(0, army->movement) : 0;
    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    pending.emplace(0, -initial, source->id);
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
        remaining[key] = left; steps[key] = step; staging[key] = stage; seen[key] = generation;
        pending.emplace(round, -left, next);
    };
    while (!pending.empty()) {
        int phase, negative, id; std::tie(phase, negative, id) = pending.top(); pending.pop();
        const int round=std::min(phase,1);
        const int key = phase * count + id, left = -negative;
        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);WatchPlanningTransit(id, source->country);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        cached.route.push_back({phase,id,left,steps[key],staging[key],3});
        if (round == 0) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
            // but must not erase a route that needs no deployment this turn.
            if(id==source->id)offer(2,id,NextTurnMovement(army,source),-1,id);
        }
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,id)) {
            const int entryCost=GetArmyTransitionMovementCost(army,id,next);
            if(entryCost>left)continue;
            const int nextState=phase*count+next;
            // Sea transitions can only reduce this upper bound. A route already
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
    approachRouteCells+=cached.route.size();
    }
    // Threats and defensive assignments can change without changing movement.
    // Replay the exact per-position winners in their original queue order.
    static MapTimingStats approachScoreTiming;
    MapTimingScope approachScoreScope("ai-approach-score",approachScoreTiming);
    std::unordered_map<int, Participant> best, bestDeployment;
    for(const auto &node:cached.route) {
        const int id=node.id,left=node.remaining,round=std::min(node.phase,1);
        CArea *position=g_Scene.GetArea(id);
        const auto site=ReadApproachSite(source->country,army,position);
        bool expansion;
        int deadline;
        if(site) {
            expansion=site->expansion&&army->basicAbilities->canOccupy;
            deadline=site->deadline;
        } else {
        WatchPlanningTransit(id, source->country);
        if (position->country != source->country) PlanningArea(id);
        const bool defensive = position->country == source->country && InitialRequiredDefense(source->country, id) > 0;
        expansion = position->armyCount == 0 && position->country != source->country &&
            !IsFriendly(source->country, position) && army->basicAbilities->canOccupy &&
            CanCountryOccupyTerritory(source->country, position->country, IsDiplomacyAiControlled(source->country));
        deadline=defensive?DefenseDeadline(source->country,id):0;
        }
        if ((node.uses&2)&&(round < deadline || expansion)) {
            const auto found = bestDeployment.find(id);
            if (found == bestDeployment.end() || found->second.round > round ||
                (found->second.round == round &&
                 ((found->second.step<0&&node.step>=0) ||
                  ((found->second.step<0)==(node.step<0)&&found->second.remaining<left)))) {
                Participant unit; unit.source = source; unit.army = army; unit.index = index;
                unit.position = id; unit.staging = round ? node.staging : id; unit.step = node.step;
                unit.round = round; unit.remaining = left; bestDeployment[id] = unit;
            }
        }
        if (!(node.uses&1))continue;
        std::vector<int> directTargets;
        if(!site)directTargets=PlanningAttackTargets(source->country,army,position);
        const auto &targets=site?site->targets:directTargets;
        const int safety=targets.empty()?0:site?site->pressure:ExpectedEnemyPower(source->country,id);
        for (int target : targets) {
            auto found = best.find(target);
            if (found != best.end() && (found->second.round < round ||
                (found->second.round == round &&
                 ((round>0&&found->second.step>=0&&node.step<0) ||
                  ((round==0||(found->second.step<0)==(node.step<0))&&
                   found->second.remaining*80-found->second.pressure>=left*80-safety))))) continue;
            Participant unit;
            unit.source = source; unit.army = army; unit.index = index; unit.position = id;
            unit.staging = round == 0 ? id : node.staging;
            unit.step = node.step; unit.round = round; unit.remaining = left;
            unit.pressure=safety;
            best[target] = unit;
        }
    }
    if(approachRouteCells>524288) {
        approachRouteCells-=cached.route.size();cached.route.clear();cached.routeDependency.Clear();
    }
    cached.revision=++approachRevision;
    PublishApproach(army,source->id,index,cached.revision,best,bestDeployment);
    approachResultCells-=cached.attacks.size()+cached.deployments.size();
    if (best.size() + bestDeployment.size() <= 256 &&
        approachResultCells+best.size()+bestDeployment.size()<=262144) {
        approachResultCells+=best.size()+bestDeployment.size();
        cached.attacks = std::move(best); cached.deployments = std::move(bestDeployment);
    } else {
        cached.dependency.Clear(); cached.attacks.clear(); cached.deployments.clear();
    }
}

// Only membership is consumed; retain nodes across actions without retaining
// assignments. Candidate order continues to come from the original rosters.
class AllocatedArmies {
    std::unordered_map<CArmy *,std::uint64_t> entries;
    std::uint64_t generation=1;
public:
    void clear() {
        if(++generation==0||entries.size()>16384) { entries.clear();generation=1; }
    }
    size_t count(CArmy *army) const {
        auto found=entries.find(army);
        return found!=entries.end()&&found->second==generation;
    }
    void insert(CArmy *army) { entries[army]=generation; }
    void erase(CArmy *army) {
        auto found=entries.find(army);
        if(found!=entries.end())found->second=0;
    }
};
struct DeploymentCost {
    int mobility=0, power=0, departure=0;
    bool departureReady=false;
    std::uint64_t generation=0;
};
std::unordered_map<CArmy *,DeploymentCost> deploymentCosts;
std::uint64_t deploymentCostGeneration=1;
void ResetDeploymentCosts() {
    if(++deploymentCostGeneration==0||deploymentCosts.size()>16384) {
        deploymentCosts.clear();deploymentCostGeneration=1;
    }
}
const DeploymentCost &DeploymentCostFor(const Participant &unit,bool leaving) {
    auto found=deploymentCosts.find(unit.army);
    if(found==deploymentCosts.end())found=deploymentCosts.emplace(unit.army,DeploymentCost{}).first;
    auto &cost=found->second;
    if(cost.generation!=deploymentCostGeneration) {
        cost=DeploymentCost{};cost.generation=deploymentCostGeneration;
        cost.mobility=(IsHighValue(unit.army)?180+NextTurnMovement(unit.army,unit.source)*35:0)+(IsRemote(unit.army)?160:0);
        cost.power=std::max(1,ArmyPower(unit.army));
    }
    if(leaving&&!cost.departureReady){cost.departure=DepartureRisk(unit.source,unit.army);cost.departureReady=true;}
    return cost;
}

Operation EvaluateDeployment(CArea *target, const std::vector<Participant> &available, const AllocatedArmies &allocated) {
    Operation result; result.target = target->id; result.deployment = true;
    result.defense = target->country == planningCountry;
    const bool allowed=CampaignAllowsAllAt(target->id);
    auto excluded=[&](const Participant &unit) {
        return (unit.source!=target&&NeedsRecovery(unit.army))||allocated.count(unit.army)||(!allowed&&!CampaignAllows(unit.army,target->id))||
            (result.defense&&unit.army->HasCard(COMMANDER))||(!result.defense&&!unit.army->basicAbilities->canOccupy);
    };
    std::vector<Participant> candidates;
    Participant selected;
    auto cost = [&](const Participant &unit) {
        const auto &value=DeploymentCostFor(unit,unit.source!=target);
        return (50+value.mobility+unit.round*100+(unit.source==target?0:value.departure+60))*100LL/value.power;
    };
    if(!result.defense) {
        const int free=GetAreaUnitCapacity(target->id)-GetAreaOccupiedUnitCount(target);
        auto best=available.end();long long least=0;
        for(auto unit=available.begin();unit!=available.end();++unit) {
            if(excluded(*unit))continue;
            if(unit->source!=target&&free<=0)continue;
            const auto value=cost(*unit);
            // Take an open site this turn with a usable mover before reserving
            // a cheaper army whose path starts by waiting until next turn.
            const auto priority=std::make_tuple(unit->round,unit->step<0,value,unit->source->id,unit->index);
            if(best==available.end()||priority<std::make_tuple(best->round,best->step<0,least,best->source->id,best->index))
                {best=unit;least=value;}
        }
        if(best==available.end())return result;
        selected=*best;
    } else {
    for(const auto &unit:available)if(!excluded(unit))candidates.push_back(unit);
    if(candidates.empty())return result;
    std::unordered_map<CArmy *, long long> costs;
    for (const auto &unit : candidates) costs[unit.army] = cost(unit);
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        const auto x = costs[a.army], y = costs[b.army];
        if (x != y) return x < y;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
    }
    const int required = result.defense ? RequiredDefense(planningCountry, target->id) :
        std::max(1, FutureEnemyPower(planningCountry, target->id));
    int fixedPower = 0;
    if (result.defense) for (int i = 0; i < target->armyCount; ++i) {
        CArmy *guard = target->GetArmy(i);
        if (!guard->HasCard(COMMANDER) && !allocated.count(guard) && std::none_of(candidates.begin(), candidates.end(),
                [&](const Participant &candidate) { return candidate.army == guard; })) fixedPower += ArmyPower(guard);
    }
    if (fixedPower >= required) return result;
    int power = fixedPower, arriving = 0, expense = 0;
    std::map<int, int> leaving;
    const int free = GetAreaUnitCapacity(target->id) - GetAreaOccupiedUnitCount(target);
    const size_t candidateCount=result.defense?candidates.size():1;
    for (size_t candidate=0;candidate<candidateCount;++candidate) {
        const auto &unit=result.defense?candidates[candidate]:selected;
        if (unit.source != target && arriving >= free) continue;
        result.units.push_back(unit); power += ArmyPower(unit.army);
        result.turns = std::max(result.turns, unit.round + 1);
        if (unit.source != target) {
            ++arriving;
            const int stationed = Strength(unit.source), unitPower = ArmyPower(unit.army);
            const int prior = result.defense?leaving[unit.source->id]:0;
            const int separate = std::max(0, DefenseLossValue(planningCountry, unit.source, stationed - unitPower) -
                DefenseLossValue(planningCountry, unit.source, stationed));
            const int combined = prior==0&&stationed>=unitPower&&stationed>=0?separate:std::max(0, DefenseLossValue(planningCountry, unit.source, std::max(0, stationed - prior - unitPower)) -
                DefenseLossValue(planningCountry, unit.source, std::max(0, stationed - prior)));
            expense += DeploymentCostFor(unit,true).departure + std::max(0, combined - separate) + unit.round * 80;
            if(result.defense)leaving[unit.source->id] += unitPower;
        }
        if (!result.defense || power >= required) break;
    }
    if (result.units.empty()) return result;
    const int value = AreaObjectiveValue(planningCountry, target);
    if (result.defense) {
        result.value = std::max(0, (DefenseLossValue(planningCountry, target, fixedPower) -
            DefenseLossValue(planningCountry, target, power) - expense) / std::max(1, result.turns));
    } else {
        const int exposed = std::max(0, required - power);
        result.value = std::max(0, (160 + value - expense -
            static_cast<int>((value + UnitStrategicValue(result.units[0].army)) *
                static_cast<long long>(exposed) / std::max(1, required))) / result.turns);
    }
    return result;
}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const AllocatedArmies &allocated) {
    MAP_TIMING_SCOPE("ai-coalition");
    Operation result; result.target = target->id;
    const bool allowed=CampaignAllowsAllAt(target->id);
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        const auto guard=garrisons.find(unit.army);
        bool counterattack=false;
        if(guard!=garrisons.end()&&guard->second.target==unit.source->id) {
            for(int round=0;round<DefenseDeadline(planningCountry,unit.source->id);++round)
                for(const auto &contact:EnemyContacts(unit.source->id,round))counterattack|=contact.source==target;
        }
        return (NeedsRecovery(unit.army)&&!counterattack)||
            (allocated.count(unit.army)&&!counterattack)||(!counterattack&&!allowed&&!CampaignAllows(unit.army,target->id));
    }), candidates.end());
    if (candidates.empty()) return result;
    std::unordered_map<CArmy *, int> fireOrder;
    for (const auto &unit : candidates) {
        const auto hit = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, target->GetArmy(0), unit.army->hp, target->GetArmy(0)->hp);
        fireOrder[unit.army] = hit.damage * 100 / std::max(1, hit.counter + 10);
    }
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        if (a.round != b.round) return a.round < b.round;
        const int xv = fireOrder[a.army], yv = fireOrder[b.army];
        if (xv != yv) return xv > yv;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
    std::map<int, int> arriving;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        if (unit.position == unit.source->id) return false;
        const int free = GetAreaUnitCapacity(unit.position) - GetAreaOccupiedUnitCount(g_Scene.GetArea(unit.position));
        if (arriving[unit.position] >= free) return true;
        ++arriving[unit.position]; return false;
    }), candidates.end());
    std::vector<int> hp, budgets, defended;
    std::vector<bool> used(candidates.size(), false), withdrawn(candidates.size(), false);
    for (const auto &unit : candidates) hp.push_back(unit.army->hp);
    for (int i = 0; i < target->armyCount; ++i) defended.push_back(target->GetArmy(i)->hp);
    int front = 0, loss = 0, capturer = -1;
    for (int round = 0; round < 2; ++round) {
        budgets.assign(candidates.size(), 0);
        for (size_t i = 0; i < candidates.size(); ++i) {
            const auto &unit = candidates[i];
            if (unit.round > round || hp[i] <= 0 || withdrawn[i]) continue;
            if (round == 1) hp[i] = std::min(unit.army->GetMaxStrength(), hp[i] + CombatRecovery(unit.army));
            budgets[i] = unit.round == round ? unit.remaining : NextTurnMovement(unit.army, g_Scene.GetArea(unit.position));
            while (budgets[i] > 0 && hp[i] > 0 && front < static_cast<int>(defended.size())) {
                CArmy *defender = target->GetArmy(front);
                const auto forecast = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, defender, hp[i], defended[front]);
                if (forecast.damage <= 0) break;
                used[i] = true;
                loss += LossValue(unit.army, std::min(hp[i], forecast.counter));
                loss += static_cast<int>(UnitStrategicValue(unit.army) * forecast.deathChance);
                hp[i] = std::max(0, hp[i] - forecast.counter);
                ArmyDef *ability = unit.army->basicAbilities;
                if (ability->stackSplashFalloff > 0 && !ability->UsesAirstrikeAttack()) {
                    for (int j = front + 1; j < static_cast<int>(defended.size()); ++j) {
                        const float falloff = std::max(0.0f, 1.0f - (j - front) / ability->stackSplashFalloff);
                        const float water = GetArmyWaterAttackMultiplier(ability, target->GetArmy(j)->basicAbilities, target) /
                                GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                        defended[j] = std::max(0, defended[j] - static_cast<int>(forecast.damage * falloff * water));
                    }
                }
                const int reliableDamage = forecast.killChance >= 0.90 ? forecast.damage : std::min(forecast.damage, defended[front] - 1);
                defended[front] = std::max(0, defended[front] - reliableDamage);
                const bool killed = defended[front] == 0;
                while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
                budgets[i] = CombatMovementAfterAttack(unit.army, target, budgets[i], killed, front < static_cast<int>(defended.size()));
                if (hp[i] > 0 && front == static_cast<int>(defended.size()) && CanCapture(unit, target)) capturer = static_cast<int>(i);
                if (forecast.counter > 0 && CanArmyRetreatFrom(g_Scene.GetArea(unit.position), unit.army)) { withdrawn[i] = true; break; }
            }
        }
        if (front == static_cast<int>(defended.size())) {
            if (capturer < 0) for (size_t i = 0; i < candidates.size(); ++i) {
                const auto &unit = candidates[i];
                if (hp[i] > 0 && !withdrawn[i] && CanCapture(unit, target) && g_Scene.CheckAdjacent(unit.position, target->id) &&
                    budgets[i] >= GetArmyTransitionMovementCost(unit.army, unit.position, target->id)) {
                    capturer = static_cast<int>(i); used[i] = true; break;
                }
            }
            if (capturer >= 0) { result.turns = round + 1; break; }
        }
        if (round == 0) {
            // The defending side gets a real turn between our two waves.
            for (int j = front; j < static_cast<int>(defended.size()); ++j) {
                if (defended[j] <= 0) continue;
                CArmy *defender = target->GetArmy(j);
                defended[j] = std::min(defender->GetMaxStrength(), defended[j] + CombatRecovery(defender));
                if (IsConquestScenarioArmyMovementBlocked(defender, target->id) || defender->IsTransport()) continue;
                int movement = NextTurnMovement(defender, target);
                while (movement > 0 && defended[j] > 0) {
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
                    }
                    if (chosen < 0) break;
                    loss += LossValue(candidates[chosen].army, std::min(hp[chosen], response.damage));
                    hp[chosen] = std::max(0, hp[chosen] - response.damage);
                    defended[j] = std::max(0, defended[j] - response.counter);
                    movement = CombatMovementAfterAttack(defender, g_Scene.GetArea(candidates[chosen].staging), movement, hp[chosen] == 0, false);
                    if (defender->basicAbilities->mobileRetreat) break;
                }
            }
            while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
        }
    }
    if (result.turns == 0) return result;
    int defeatedValue = 0;
    int victory = 0;
    for (int i = 0; i < target->armyCount; ++i) {
        defeatedValue += UnitStrategicValue(target->GetArmy(i));
        victory += VictoryAttackValue(target->GetArmy(i));
    }
    std::map<int, int> positionPower;
    for (size_t i = 0; i < candidates.size(); ++i) if (used[i]) {
        const auto &unit = candidates[i]; result.units.push_back(unit);
        positionPower[static_cast<int>(i) == capturer ? target->id : unit.position] +=
            static_cast<int>(ArmyPower(unit.army) * static_cast<long long>(hp[i]) / std::max(1, unit.army->hp));
    }
    int risk = 0;
    std::set<int> origins;
    for(size_t i=0;i<candidates.size();++i)if(used[i])origins.insert(candidates[i].source->id);
    for(int id:origins) {
        CArea *source=g_Scene.GetArea(id);
        const int deadline=DefenseDeadline(planningCountry,id);
        std::vector<DefenseUnit> before,after;
        bool releasesGuard=false;
        for(int j=0;j<source->armyCount;++j) {
            CArmy *army=source->GetArmy(j);before.emplace_back(army);
            int remaining=army->hp;
            for(size_t i=0;i<candidates.size();++i)if(used[i]&&candidates[i].army==army) {
                remaining=candidates[i].position!=id||static_cast<int>(i)==capturer?0:hp[i];
                releasesGuard|=garrisons.count(army)!=0;
            }
            after.emplace_back(army,0,remaining);
        }
        const int prior=AssessDefense(source,before,deadline).danger;
        const int following=AssessDefense(source,after,deadline,result.turns==1?target->id:-1).danger;
        if(releasesGuard&&(result.turns>1||following>prior))return Operation{};
        risk+=static_cast<int>((120+AreaObjectiveValue(planningCountry,source)*2LL)*std::max(0,following-prior)/1024);
    }
    for (const auto &entry : positionPower) {
        const int pressure = EnemyPowerAfterCapture(planningCountry, entry.first, target->id);
        const int exposed = std::max(0, pressure - entry.second);
        risk += static_cast<int>((AreaObjectiveValue(planningCountry, g_Scene.GetArea(entry.first)) + 300) *
            static_cast<long long>(exposed) / std::max(1, pressure));
    }
    const long long income = std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL;
    const long long benefit = 160 + AreaObjectiveValue(planningCountry, target) + std::min(500LL, income * 3) + defeatedValue * 2LL + victory +
        CapturedThreatRelief(planningCountry, target->id);
    result.value = static_cast<int>(std::max(0LL, std::min(12000LL, (benefit - loss * 3LL - risk) / result.turns)));
    int continuing = 0;
    for (const auto &unit : result.units) {
        const auto identity = PlanningArmyIdentity(unit.army);
        const auto plan = identity ? armyPlans.find(*identity) : armyPlans.end();
        if (plan != armyPlans.end() && plan->second.target == target->id) ++continuing;
    }
    if (!result.units.empty() && result.value > 0)
        result.value += std::min(180, result.value * continuing / static_cast<int>(result.units.size()) / 8);
    return result;
}
}

namespace {
struct FrontlineRecruitment {
    PlanningDependency dependency;
    int source = -1, area = -1, demand = 0;
};
std::map<int, FrontlineRecruitment> frontlineRecruitment;
std::map<int,std::multiset<int>> frontlineDemands;
std::uint64_t recruitmentEpoch = 0;
std::set<int> &DirtyFrontlineRecruitment() {
    static auto *dirty=new std::set<int>;
    return *dirty;
}
void FrontlineRecruitmentInvalidated(void *context) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyFrontlineRecruitment().insert(static_cast<FrontlineRecruitment *>(context)->source);
}
void RemoveFrontlineDemand(const FrontlineRecruitment &cached) {
    if(cached.area<0)return;
    auto found=frontlineDemands.find(cached.area);
    found->second.erase(found->second.find(cached.demand));
    if(found->second.empty())frontlineDemands.erase(found);
}

bool HasAvailableDraft(CCountry *country, CArea *area, bool navy) {
    for (CARD_ID id : AllCardTab[navy ? 1 : 0]) {
        if (!g_NationInfo.canUseCard[id]) continue;
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (card && country->CheckCardTargetArea(card, area->id)) return true;
    }
    return false;
}

void AddFrontlineRecruitment(CCountry *country,const std::vector<int> &areaOrder) {
    MAP_TIMING_SCOPE("ai-front-recruitment");
    static PlanningChangeSet changes;
    const bool fresh=recruitmentEpoch!=PlanningEpoch();
    if (fresh) {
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
        RemoveFrontlineDemand(cached);
        cached.source=id;cached.dependency.OnInvalidate(FrontlineRecruitmentInvalidated,&cached);
        PlanningReadScope read(cached.dependency);
        PlanningArea(id); WatchPlanningRules(); WatchPlanningBudget();
        cached.area = -1; cached.demand = 0;
        int demand = 0;
        for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n) {
            CArea *target = PlanningArea(g_Scene.GetAdjacentAreaID(id, n));
            if (!target || !target->info.enable || target->info.sea != front->info.sea) continue;
            if (IsEnemy(country, target) || (target->armyCount == 0 && target->country != country &&
                !IsFriendly(country, target) && CanCountryOccupyTerritory(country, target->country, IsDiplomacyAiControlled(country))))
                demand = std::max(demand, std::min(600, Strength(target) * 5 / 4 + 120));
        }
        if (demand == 0) continue;
        int available = std::max(0, Strength(front) - RequiredDefense(country, id));
        for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) {
            CArea *area = PlanningArea(incoming);
            if (area && area->info.enable && area->country == country && area->info.sea == front->info.sea)
                available += std::max(0, Strength(area) - RequiredDefense(country, incoming));
        }
        demand = std::max(0, demand - available);
        if (demand == 0) continue;
        std::map<int, int> distance;
        using Node = std::pair<int, int>;
        std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
        distance[id] = 0; pending.emplace(0, id);
        while (!pending.empty()) {
            const auto node = pending.top(); pending.pop();
            if (distance[node.second] != node.first) continue;
            CArea *area = PlanningArea(node.second);
            const int reserve = node.second == id ? 0 : std::max(0, Strength(area) - RequiredDefense(country, area->id));
            if (reserve >= demand) break;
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

namespace {
struct CachedExpansion {
    PlanningDependency dependency;
    Operation value;
    std::uint64_t revision=0;
};

Operation EvaluateExpansion(CArea *target,const std::vector<Participant> &candidates,
                            const AllocatedArmies &allocated) {
    int objective=0;
    if(target->country==planningCountry||!CampaignAllowsAllAt(target->id)||
       !PlanningScopeActive()||!ReadPlanningObjective(planningCountry,target->id,objective))
        return EvaluateDeployment(target,candidates,allocated);
    static std::map<int,CachedExpansion> cache;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){cache.clear();epoch=PlanningEpoch();}
    auto found=cache.find(target->id);
    if(found==cache.end()) {
        if(cache.size()>=4096)cache.erase(cache.begin());
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(target->id),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const auto revision=deploymentRevisions[target->id];
    if(cached.revision!=revision||!cached.dependency.Valid()) {
        PlanningReadScope read(cached.dependency);
        // Ready objectives and threats publish their own changes. Remote territory
        // or money changes do not alter this local, unopposed deployment score.
        PlanningArea(target->id);WatchPlanningRules();
        for(const auto &unit:candidates) {
            PlanningArea(unit.source->id);
            // Zero deadline makes departure risk exactly zero. Contested sources
            // retain the complete roster-sensitive defensive calculation.
            if(DefenseDeadline(planningCountry,unit.source->id)>0) {
                cached.dependency.Clear();return EvaluateDeployment(target,candidates,allocated);
            }
        }
        static const AllocatedArmies none;
        cached.value=EvaluateDeployment(target,candidates,none);cached.revision=revision;
    }
    // Expansion selects one unit. Reserving any losing candidate cannot change
    // that winner; reserving the winner needs the original complete selection.
    if(!cached.value.units.empty()&&allocated.count(cached.value.units.front().army))
        return EvaluateDeployment(target,candidates,allocated);
    return cached.value;
}

struct CachedOperation {
    PlanningDependency dependency;
    std::vector<Participant> candidates;
    std::vector<unsigned char> context;
    Operation value;
    std::uint64_t strategicRevision=0;
};

Operation EvaluateOperation(CArea *target,const std::vector<Participant> &candidates,
                            const AllocatedArmies &allocated,bool deployment) {
    if(deployment)return EvaluateExpansion(target,candidates,allocated);
    auto compute=[&](){return Evaluate(target,candidates,allocated);};
    if(candidates.size()>256)return compute();
    static std::map<std::pair<int,bool>,CachedOperation> cache;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){cache.clear();cells=0;epoch=PlanningEpoch();}
    const bool restricted=std::any_of(candidates.begin(),candidates.end(),[&](const Participant &unit){return allocated.count(unit.army)!=0;});
    const auto key=std::make_pair(target->id,restricted);
    auto found=cache.find(key);
    if(found==cache.end()) {
        while(!cache.empty()&&(cache.size()>=4096||cells+candidates.size()>131072)) {
            cells-=cache.begin()->second.candidates.size();cache.erase(cache.begin());
        }
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    std::vector<unsigned char> context;
    context.reserve(candidates.size());
    const bool allowed=CampaignAllowsAllAt(target->id);
    for(const auto &unit:candidates) {
        unsigned char flags=allocated.count(unit.army)?1:0;
        if(allowed||CampaignAllows(unit.army,target->id))flags|=2;
        const auto guard=garrisons.find(unit.army);
        if(guard!=garrisons.end()){flags|=4;if(guard->second.target==unit.source->id)flags|=8;}
        const auto identity=PlanningArmyIdentity(unit.army);
        const auto plan=identity?armyPlans.find(*identity):armyPlans.end();
        if(plan!=armyPlans.end()&&plan->second.target==target->id)flags|=16;
        context.push_back(flags);
    }
    auto &cached=found->second;
    if(cached.strategicRevision==PlanningStrategicRevision()&&cached.context==context&&
       cached.candidates==candidates&&cached.dependency.Valid())return cached.value;
    if(cells-cached.candidates.size()+candidates.size()>131072)return compute();
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();WatchPlanningGoals();WatchPlanningBudget();PlanningArea(target->id);
    for(const auto &unit:candidates) {
        PlanningArea(unit.source->id);PlanningArea(unit.position);PlanningArea(unit.staging);
    }
    cells-=cached.candidates.size();cached.candidates=candidates;cells+=cached.candidates.size();
    cached.context=std::move(context);cached.strategicRevision=PlanningStrategicRevision();
    cached.value=compute();
    return cached.value;
}
}

void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    ResetDeploymentCosts();
    planningCountry = country; ResetOperationState(); garrisons.clear(); recruitment.clear(); firstStrikes.clear();
    std::vector<int> areaOrder(g_Scene.GetNumAreas(),-1);
    int order=0;
    for(int id:country->areaIdList)areaOrder[id]=order++;
    {
    MAP_TIMING_SCOPE("ai-operations-groups");
    static PlanningChangeSet changes;
    static std::set<CArmy *> uncached;
    const bool fresh=publicationEpoch!=PlanningEpoch();
    if(fresh) {
        approachCache.clear();approachRouteCells=approachResultCells=0;approachEpoch=PlanningEpoch();
        DirtyApproaches().clear();uncached.clear();
        operationTargets.clear();operationDeployments.clear();publishedApproaches.clear();
        deploymentRevisions.clear();
        publishedSources.assign(g_Scene.GetNumAreas(),{});
        changedTargets.clear();changedDeployments.clear();previousAreaOrder.clear();publicationEpoch=PlanningEpoch();
    }
    std::set<CArmy *> pending;
    pending.swap(DirtyApproaches());pending.insert(uncached.begin(),uncached.end());
    auto changedArea=[&](int id) {
        pending.insert(publishedSources[id].begin(),publishedSources[id].end());
        CArea *source=g_Scene.GetArea(id);
        if(source&&source->info.enable&&source->country==country&&areaOrder[id]>=0)
            for(int i=0;i<source->armyCount;++i)if(source->GetArmy(i))pending.insert(source->GetArmy(i));
    };
    if(fresh)for(int id:country->areaIdList)changedArea(id);
    else for(int id:changes.Areas())changedArea(id);
    changes.Clear();
    for(CArmy *army:pending) {
        const int id=PlanningArmyArea(army);
        CArea *source=id<0?nullptr:g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country||areaOrder[id]<0) {
            RemovePublishedApproach(army);uncached.erase(army);
            const auto cached=approachCache.find(army);if(cached!=approachCache.end())EraseApproach(cached);
        } else {
            FindApproaches(source,source->GetArmyIdx(army));
            const auto cached=approachCache.find(army);
            // Blocked units and results outside the cache budget retain their
            // original every-action evaluation, even when no cell changed.
            if(cached==approachCache.end()||!cached->second.dependency.Valid()||!publishedApproaches.count(army))uncached.insert(army);
            else uncached.erase(army);
        }
        DirtyApproaches().erase(army);
    }
    bool reordered=false;int previous=-1;
    if(previousAreaOrder.size()==areaOrder.size())for(int id:country->areaIdList) {
        const int old=previousAreaOrder[id];if(old<0)continue;
        if(old<previous){reordered=true;break;}previous=old;
    }
    auto restoreOrder=[&](std::map<int,std::vector<Participant>> &groups,std::set<int> &changed) {
        if(reordered)for(const auto &group:groups)changed.insert(group.first);
        for(int id:changed) {
            if(&groups==&operationDeployments)++deploymentRevisions[id];
            auto group=groups.find(id);if(group==groups.end())continue;
            std::stable_sort(group->second.begin(),group->second.end(),[&](const Participant &a,const Participant &b) {
                return std::tie(areaOrder[a.source->id],a.index)<std::tie(areaOrder[b.source->id],b.index);
            });
        }
        changed.clear();
    };
    restoreOrder(operationTargets,changedTargets);restoreOrder(operationDeployments,changedDeployments);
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
        initialAttacks.emplace(entry.first,std::move(operation));
    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0,fixedPower=0;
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
            if(!stationed&&(army->IsTransport()||NeedsRecovery(army)||candidate.round>=site.turns||site.freeSlots<=0||
                !army->active||army->movement<=0||
                !PlanningCanMove(candidate.source->id,area->id,candidate.index)||
                ConstrainMoveValue(candidate.source,area,army,1)<=0))continue;
            if(candidate.round>0) {
                CArea *stage=g_Scene.GetArea(candidate.staging);
                std::vector<DefenseUnit> screening;
                for(int i=0;i<stage->armyCount;++i)screening.emplace_back(stage->GetArmy(i));
                if(stage->GetArmyIdx(army)<0)screening.emplace_back(army);
                if(AssessDefense(stage,screening,1).fall>0)continue;
            }
            site.candidates.push_back(candidate);
            // This defense is due this turn. Arrive at the actual site in one
            // legal multi-edge move instead of replanning at an arbitrary hop.
            if(!stationed)site.candidates.back().step=area->id;
        }
        for(int i=0;i<area->armyCount;++i) {
            CArmy *army=area->GetArmy(i);
            if(std::none_of(site.candidates.begin(),site.candidates.end(),[&](const Participant &unit){return unit.army==army;})) {
                Participant unit;unit.source=area;unit.army=army;unit.index=i;unit.position=unit.staging=area->id;
                site.candidates.push_back(unit);
            }
        }
        site.forecast=AssessDefense(area,{},site.turns);
        sites.push_back(std::move(site));
    }
    auto guardCost=[&](const Participant &unit,const DefenseSite &site) {
        return 80+(unit.source==site.area?0:60)+unit.round*80+
            (IsHighValue(unit.army)?160:0)+(IsRemote(unit.army)?120:0)+
            UnitStrategicValue(unit.army)/4+WriteOperationArmy(unit.army).opportunity/6;
    };
    auto fixedGuard=[](const Participant &unit,const DefenseSite &site) {
        return unit.source==site.area&&(!unit.army->active||unit.army->movement<=0||NeedsRecovery(unit.army)||
            IsConquestScenarioArmyMovementBlocked(unit.army,unit.source->id));
    };
    std::map<CArea *,std::vector<CArmy *>> departures;
    auto canDepart=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source==site.area)return true;
        auto leaving=departures[unit.source];leaving.push_back(unit.army);
        return DefenseAllowsDeparture(unit.source,leaving);
    };
    auto reserveDeparture=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source!=site.area)departures[unit.source].push_back(unit.army);
    };
    auto releaseDeparture=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source==site.area)return;
        auto &leaving=departures[unit.source];
        leaving.erase(std::remove(leaving.begin(),leaving.end(),unit.army),leaving.end());
    };
    std::vector<GarrisonShare> shares;
    std::vector<GarrisonUnit> units;
    std::vector<GarrisonEdge> edges;
    std::map<CArmy *,int> unitIds;
    std::vector<int> components;
    for(size_t s=0;s<sites.size();++s)components.push_back(static_cast<int>(s));
    auto component=[&](int id){while(components[id]!=id)id=components[id];return id;};
    std::vector<int> firstSite;
    for(size_t s=0;s<sites.size();++s) {
        auto &site=sites[s];
        // Resting, spent and event-locked residents already defend this turn.
        // They must close the gap before another active army is reserved.
        for(const auto &unit:site.candidates)if(fixedGuard(unit,site)) {
            site.chosen.push_back(unit);site.guards.emplace_back(unit.army);
            site.power+=ArmyPower(unit.army);allocated.insert(unit.army);
        }
        site.fixedPower=site.power;
        site.forecast=AssessDefense(site.area,site.guards,site.turns);
        const int need=site.forecast.fall?std::max(1,RequiredDefense(country,site.area->id)-site.fixedPower):0;
        shares.emplace_back(site.area->id,need,site.weight/site.turns);
        shares.back().freeSlots=site.freeSlots;
        for(const auto &unit:site.candidates) {
            if(fixedGuard(unit,site))continue;
            auto inserted=unitIds.emplace(unit.army,static_cast<int>(units.size()));
            const int id=inserted.first->second;
            if(inserted.second){units.push_back({ArmyPower(unit.army),unit.source->id});firstSite.push_back(static_cast<int>(s));}
            else components[component(static_cast<int>(s))]=component(firstSite[id]);
            edges.push_back({id,static_cast<int>(s),guardCost(unit,site)});
        }
    }
    // Shares are computed only among sites that can exchange the same troops.
    // Disconnected reserves must not inflate the budget of a threatened front.
    std::map<int,int> budgets;
    for(size_t u=0;u<units.size();++u)
        budgets[component(firstSite[u])]=static_cast<int>(std::min(10000000LL,
            budgets[component(firstSite[u])]+static_cast<long long>(units[u].power)));
    for(const auto &budget:budgets) {
        std::vector<GarrisonShare> connected;
        std::vector<int> indices;
        for(size_t s=0;s<sites.size();++s)if(component(static_cast<int>(s))==budget.first){connected.push_back(shares[s]);indices.push_back(static_cast<int>(s));}
        ApportionGarrisons(connected,budget.second);
        for(size_t s=0;s<indices.size();++s)shares[indices[s]].quota=connected[s].quota;
    }
    {
    MAP_TIMING_SCOPE("ai-garrison-assign");
    const auto assignment=AssignGarrisonUnits(shares,units,edges);
    for(size_t s=0;s<sites.size();++s) {
        auto &site=sites[s];
        for(const auto &unit:site.candidates)if(!fixedGuard(unit,site)&&assignment[unitIds.at(unit.army)]==static_cast<int>(s)) {
            if(!canDepart(unit,site))continue;
            site.chosen.push_back(unit);site.guards.emplace_back(unit.army,unit.round);
            site.power+=ArmyPower(unit.army);
            if(unit.source!=site.area)++site.arriving;
            allocated.insert(unit.army);
            reserveDeparture(unit,site);
        }
        site.forecast=AssessDefense(site.area,site.guards,site.turns);
    }
    }
    // Seed complete weighted rosters before measuring marginal combat benefit:
    // two guards may hold together although neither changes a lone-guard defeat.
    // Release actual surplus, then spend remaining troops on unresolved gaps.
    {
    MAP_TIMING_SCOPE("ai-garrison-refine");
    auto releaseSurplus=[&](DefenseSite &site) {
        std::vector<Participant> release=site.chosen;
        std::stable_sort(release.begin(),release.end(),[&](const Participant &a,const Participant &b) {
            return guardCost(a,site)>guardCost(b,site);
        });
        for(const auto &unit:release) {
            if(fixedGuard(unit,site))continue;
            auto found=std::find_if(site.chosen.begin(),site.chosen.end(),[&](const Participant &entry){return entry.army==unit.army;});
            const size_t i=static_cast<size_t>(found-site.chosen.begin());
            auto guards=site.guards;guards.erase(guards.begin()+i);
            const auto after=AssessDefense(site.area,guards,site.turns);
            if(after.fall==0 || (site.forecast.fall>0 && after.danger<=site.forecast.danger)) {
                allocated.erase(unit.army);site.power-=ArmyPower(unit.army);
                releaseDeparture(unit,site);
                if(unit.source!=site.area)--site.arriving;
                site.chosen.erase(found);site.guards=std::move(guards);site.forecast=after;
            }
        }
    };
    for(int pass=0;pass<2;++pass) {
        for(auto &site:sites)releaseSurplus(site);
        while(true) {
            int bestSite=-1,bestUnit=-1;long long bestScore=0;
            DefenseForecast bestForecast;
            for(size_t s=0;s<sites.size();++s) {
                auto &site=sites[s];if(site.forecast.fall==0)continue;
                for(size_t u=0;u<site.candidates.size();++u) {
                    const auto &unit=site.candidates[u];
                    if(allocated.count(unit.army)||(unit.source!=site.area&&site.arriving>=site.freeSlots)||!canDepart(unit,site))continue;
                    auto guards=site.guards;guards.emplace_back(unit.army,unit.round);
                    const auto after=AssessDefense(site.area,guards,site.turns);
                    const int missing=std::max(0,shares[s].quota-(site.power-site.fixedPower));
                    const int coverage=static_cast<int>(256LL*std::min(missing,ArmyPower(unit.army))/std::max(1,shares[s].quota));
                    const int reduction=site.forecast.danger-after.danger;
                    if(reduction<=0)continue;
                    const int gain=reduction+coverage;
                    const int cost=guardCost(unit,site);
                    const long long score=site.weight*static_cast<long long>(gain)*1024/
                        (std::max(1,cost)*site.turns);
                    if(score>bestScore){bestScore=score;bestSite=static_cast<int>(s);bestUnit=static_cast<int>(u);bestForecast=after;}
                }
            }
            if(bestSite<0)break;
            auto &site=sites[bestSite];const auto unit=site.candidates[bestUnit];
            site.chosen.push_back(unit);site.guards.emplace_back(unit.army,unit.round);site.forecast=bestForecast;
            site.power+=ArmyPower(unit.army);
            if(unit.source!=site.area)++site.arriving;
            allocated.insert(unit.army);
            reserveDeparture(unit,site);
        }
    }
    // Trade a costly guard for a cheaper sufficient resident/reinforcement.
    // Bound combat work instead of searching every possible subset of armies.
    for(auto &site:sites) {
        if(site.forecast.fall>0)continue;
        int comparisons=0;
        std::vector<Participant> replacements=site.candidates;
        std::stable_sort(replacements.begin(),replacements.end(),[&](const Participant &a,const Participant &b) {
            return guardCost(a,site)<guardCost(b,site);
        });
        for(size_t i=0;i<site.chosen.size()&&comparisons<16;++i) {
            if(fixedGuard(site.chosen[i],site))continue;
            for(const auto &unit:replacements) {
                const auto old=site.chosen[i];
                if(guardCost(unit,site)>=guardCost(old,site))break;
                if(allocated.count(unit.army)||NeedsRecovery(unit.army))continue;
                const int arriving=site.arriving-(old.source!=site.area)+(unit.source!=site.area);
                if(arriving>site.freeSlots)continue;
                releaseDeparture(old,site);
                const bool legalDeparture=canDepart(unit,site);
                reserveDeparture(old,site);
                if(!legalDeparture)continue;
                if(comparisons++>=16)break;
                auto guards=site.guards;guards[i]=DefenseUnit(unit.army,unit.round);
                const auto after=AssessDefense(site.area,guards,site.turns);
                if(after.fall>0)continue;
                allocated.erase(old.army);allocated.insert(unit.army);
                releaseDeparture(old,site);reserveDeparture(unit,site);
                site.power+=ArmyPower(unit.army)-ArmyPower(old.army);site.arriving=arriving;
                site.chosen[i]=unit;site.guards=std::move(guards);site.forecast=after;
                break;
            }
        }
        releaseSurplus(site);
    }
    }
    for(const auto &site:sites) {
        RecordDefenseAllocation(site.area,site.guards);
        for(const auto &unit:site.chosen) {
            Order order;order.target=site.area->id;order.step=unit.step;order.turns=unit.round+1;order.defense=true;
            order.bonus=std::min(10000,180+site.weight/site.turns);
            garrisons[unit.army]=order;WriteOperationOrder(unit.army,order);
        }
    }
    {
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
            int force = 0; for (const auto &unit : entry.second) force += ArmyPower(unit.army);
            const int need = std::min(600, std::max(0, Strength(target) * 5 / 4 - force));
            for (const auto &unit : entry.second)
                recruitment[unit.source->id] = std::max(recruitment[unit.source->id], need);
        }
    }
    std::vector<size_t> rankOrder;
    rankOrder.reserve(ranked.size());
    for(size_t i=0;i<ranked.size();++i)rankOrder.push_back(i);
    std::stable_sort(rankOrder.begin(), rankOrder.end(), [&](size_t left, size_t right) {
        const auto &a=ranked[left],&b=ranked[right];
        return a.value != b.value ? a.value > b.value : a.target < b.target;
    });
    for (size_t rankIndex : rankOrder) {
        const auto &rank=ranked[rankIndex];
        for (const auto &unit : rank.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,rank.value);
        }
        const auto &candidates = rank.deployment ? deployments.at(rank.target) : targets.at(rank.target);
        // Expansion chooses exactly one cheapest unit. Allocating a losing
        // candidate cannot change that winner or its score.
        const auto assigned=[&](const Participant &unit){return allocated.count(unit.army)!=0;};
        const bool changed = rank.deployment&&!rank.defense ?
            std::any_of(rank.units.begin(),rank.units.end(),assigned) :
            std::any_of(candidates.begin(),candidates.end(),assigned);
        Operation recalculated;
        if(changed)recalculated=EvaluateOperation(g_Scene.GetArea(rank.target),candidates,allocated,rank.deployment);
        const auto &operation=changed?recalculated:rank;
        if (operation.value <= 0) continue;
        for (const auto &unit : operation.units) {
            Order order; order.target = operation.target; order.step = unit.step;
            order.bonus = std::min(10000, operation.value); order.turns = operation.turns; order.defense = operation.defense;
            garrisons.erase(unit.army);
            WriteOperationOrder(unit.army,order); allocated.insert(unit.army);
            if (!operation.deployment && !firstStrikes.count(order.target) && unit.round == 0 &&
                unit.position == unit.source->id && unit.army->active && unit.army->movement > 0 &&
                g_Scene.CheckAttackable(unit.source->id, order.target, unit.index)) firstStrikes[order.target] = unit.army;
            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
    }
    AddFrontlineRecruitment(country,areaOrder);
}
bool GarrisonReserved(CArmy *army) {
    auto order=garrisons.find(army);
    if(order==garrisons.end()||DefenseDeadline(planningCountry,order->second.target)!=1)return false;
    CArea *site=PlanningArea(order->second.target);
    if(!site||site->country!=planningCountry)return false;
    // Recheck the actual roster: allocation may omit troops still present at
    // the site, and a reservation is not evidence that another guard is needed.
    if(site->GetArmyIdx(army)>=0)return !DefenseAllowsDeparture(site,{army});
    if(order->second.step<0||!army->active||army->movement<=0)return false;
    const int from=PlanningArmyArea(army);
    CArea *source=PlanningArea(from);
    if(!source||source->country!=planningCountry||order->second.step==from||
       !PlanningCanMove(from,order->second.step,source->GetArmyIdx(army)))return false;
    std::vector<DefenseUnit> stationed;
    for(int i=0;i<site->armyCount;++i)stationed.emplace_back(site->GetArmy(i));
    return AssessDefense(site,stationed,1).fall==1;
}
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
int ChooseGarrisonMove(CCountry *country,int &source,int &index,int &target) {
    int best=0;
    for(const auto &entry:garrisons) {
        CArmy *army=entry.first;const auto &order=entry.second;
        if(!GarrisonReserved(army))continue;
        const int from=PlanningArmyArea(army);if(from<0||order.step<0||!army->active||army->movement<=0)continue;
        CArea *area=g_Scene.GetArea(from),*next=g_Scene.GetArea(order.step);
        if(!area||area->country!=country||!next)continue;
        const int slot=area->GetArmyIdx(army);if(!PlanningCanMove(from,order.step,slot))continue;
        const int value=ConstrainMoveValue(area,next,army,order.bonus);
        if(value>best){best=value;source=from;index=slot;target=order.step;}
    }
    return best;
}
int OperationAttackValue(CArmy *army, int target) {
    const auto order = ReadOperationOrder(army);
    if (!order || order->target != target) return 0;
    const auto first = firstStrikes.find(target);
    return first == firstStrikes.end() || first->second == army ? order->bonus : order->bonus / 5;
}
int AssignedActionCost(CArmy *army, int destination) {
    int step=-1, value=0;
    if (!CampaignAllowsAllAt(destination) && CampaignMove(army, step, value) &&
        destination != step && !CampaignAllows(army, destination)) return 500;
    const auto order = ReadOperationOrder(army);
    if (!order || destination == order->step || destination == order->target) return 0;
    if(order->defense&&!GarrisonReserved(army))return 0;
    if(!order->defense&&order->turns>1&&order->step<0)return 0;
    return order->defense ? order->bonus : order->bonus / 3;
}
int UnitBattleOpportunity(CArmy *army) {
    const auto state = ReadOperationArmy(army);
    return state ? state->opportunity : 0;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    const auto order = ReadOperationOrder(army);
    if (!order || order->step < 0) return false;
    if(order->defense&&!GarrisonReserved(army))return false;
    target = order->step; value = order->bonus; return true;
}
std::array<int,12> ReadOperationMoveInputs(CArmy *army) {
    std::array<int,12> result{};
    if(const auto order=ReadOperationOrder(army)) {
        result[0]=1;result[1]=order->target;result[2]=order->step;
        result[3]=order->bonus;result[4]=order->turns;result[5]=order->defense;
    }
    const auto guard=garrisons.find(army);
    if(guard!=garrisons.end()) {
        const auto &order=guard->second;
        result[6]=GarrisonReserved(army);result[7]=order.target;result[8]=order.step;
        result[9]=order.bonus;result[10]=order.turns;result[11]=order.defense;
    }
    return result;
}
bool OperationAssigned(CArmy *army) {
    // Campaign move reuse compares this current allocation on every query.
    if(!army||army->country!=planningCountry)return false;
    const auto order=ReadOperationOrder(army);
    if(!order)return false;
    if(order->defense)return GarrisonReserved(army);
    const int sourceId=PlanningArmyArea(army);
    CArea *source=PlanningArea(sourceId);
    if(!source||!army->active||army->movement<=0)return false;
    const int index=source->GetArmyIdx(army);
    if(order->step>=0&&order->step!=sourceId&&PlanningCanMove(sourceId,order->step,index))return true;
    PlanningArea(order->target);WatchPlanningRules();
    // A completed, blocked or next-turn order does not spend remaining movement.
    return g_Scene.CheckAttackable(sourceId,order->target,index);
}
void CommitOperationAction(CArmy *army, int target, bool attack) {
    const auto order = ReadOperationOrder(army);
    if (!order || target != (attack ? order->target : order->step)) return;
    AssignArmyObjective(army, order->target, 2);
}
"############], after: r############"void ResetOperationState() {
    ++operationGeneration;
    // Retain nodes across actions, but expose only the current partial allocation.
    // A large live roster is allowed in full and released at the next rebuild.
    if(operationEpoch!=PlanningEpoch()||operationGeneration==0||operationArmies.size()>8192) {
        operationArmies.clear();operationGeneration=1;operationEpoch=PlanningEpoch();
    }
}
OperationArmyState &WriteOperationArmy(CArmy *army) {
    auto &state=operationArmies[army];
    if(state.generation!=operationGeneration) {
        state.generation=operationGeneration;state.assigned=false;state.opportunity=0;
    }
    return state;
}
const OperationArmyState *ReadOperationArmy(CArmy *army) {
    const auto found=operationArmies.find(army);
    return found!=operationArmies.end()&&found->second.generation==operationGeneration?&found->second:nullptr;
}
const Order *ReadOperationOrder(CArmy *army) {
    const auto state=ReadOperationArmy(army);
    return state&&state->assigned?&state->order:nullptr;
}
void WriteOperationOrder(CArmy *army,const Order &order) {
    auto &state=WriteOperationArmy(army);state.order=order;state.assigned=true;
}
std::map<CArmy *, Order> garrisons;
std::map<int, int> recruitment;
std::map<int, CArmy *> firstStrikes;
struct Approaches {
    PlanningDependency dependency;
    PlanningDependency routeDependency;
    struct Position { int phase, id, remaining, step, staging, uses; };
    std::vector<Position> route;
    std::unordered_map<int, Participant> attacks, deployments;
    std::uint64_t used = 0, revision = 0;
};
std::map<CArmy *, Approaches> approachCache;
std::uint64_t approachEpoch = 0, approachClock = 0;
size_t approachRouteCells = 0, approachResultCells = 0;
std::set<CArmy *> &DirtyApproaches() {
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void ApproachInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyApproaches().insert(static_cast<CArmy *>(army));
}
void EraseApproach(std::map<CArmy *,Approaches>::iterator entry) {
    approachRouteCells-=entry->second.route.size();
    approachResultCells-=entry->second.attacks.size()+entry->second.deployments.size();approachCache.erase(entry);
}
std::map<int,std::vector<Participant>> operationTargets,operationDeployments;
std::map<int,std::uint64_t> deploymentRevisions;
std::vector<std::vector<CArmy *>> publishedSources;
struct PublishedApproach {
    std::vector<int> attacks,deployments;
    std::uint64_t revision=0;
    int source=-1,index=-1;
};
std::map<CArmy *,PublishedApproach> publishedApproaches;
std::set<int> changedTargets,changedDeployments;
std::vector<int> previousAreaOrder;
std::uint64_t publicationEpoch=0,approachRevision=0;

void RemovePublishedApproach(CArmy *army) {
    const auto found=publishedApproaches.find(army);
    if(found==publishedApproaches.end())return;
    auto &members=publishedSources[found->second.source];
    members.erase(std::remove(members.begin(),members.end(),army),members.end());
    auto remove=[&](std::map<int,std::vector<Participant>> &groups,const std::vector<int> &ids,std::set<int> &changed) {
        for(int id:ids) {
            auto group=groups.find(id);
            auto &units=group->second;
            units.erase(std::remove_if(units.begin(),units.end(),[&](const Participant &unit){return unit.army==army;}),units.end());
            if(units.empty())groups.erase(group);
            changed.insert(id);
        }
    };
    remove(operationTargets,found->second.attacks,changedTargets);
    remove(operationDeployments,found->second.deployments,changedDeployments);
    publishedApproaches.erase(found);
}

void PublishApproach(CArmy *army,int source,int index,std::uint64_t revision,
                     const std::unordered_map<int,Participant> &attacks,
                     const std::unordered_map<int,Participant> &deployments) {
    const auto known=publishedApproaches.find(army);
    if(known!=publishedApproaches.end()&&known->second.revision==revision&&known->second.source==source&&known->second.index==index)return;
    RemovePublishedApproach(army);
    auto &record=publishedApproaches[army];record.revision=revision;record.source=source;record.index=index;
    if(publishedSources.size()<=static_cast<size_t>(source))publishedSources.resize(source+1);
    publishedSources[source].push_back(army);
    auto add=[&](std::map<int,std::vector<Participant>> &groups,const std::unordered_map<int,Participant> &values,
                 std::vector<int> &ids,std::set<int> &changed) {
        for(const auto &entry:values) {
            auto unit=entry.second;unit.index=index;
            groups[entry.first].push_back(unit);ids.push_back(entry.first);changed.insert(entry.first);
        }
    };
    add(operationTargets,attacks,record.attacks,changedTargets);
    add(operationDeployments,deployments,record.deployments,changedDeployments);
}

int Strength(CArea *area) {
    int result = 0;
    for (int i = 0; i < area->armyCount; ++i) result += ArmyPower(area->GetArmy(i));
    return result;
}
bool CanCapture(const Participant &unit, CArea *target) {
    ArmyDef *ability = unit.army->basicAbilities;
    CArea *position = g_Scene.GetArea(unit.position);
    return ability->canOccupy && !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
           position->info.sea == target->info.sea;
}
int LossValue(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
            static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength()))) +
            (damage >= army->hp ? VictoryArmyValue(army) : 0);
}

struct ApproachSite {
    PlanningDependency dependency;
    bool expansion=false;
    int deadline=0,pressure=0;
    std::vector<int> targets;
};
const ApproachSite *ReadApproachSite(CCountry *country,CArmy *army,CArea *position) {
    // Ordinary adjacency attacks share all these inputs across units. Bound the
    // table and its per-site target payload; other maps/units use the same direct calculation.
    if(army->basicAbilities->UsesCombatRadius()||army->basicAbilities->targetingMode==ARMY_TARGET_RANGE||
       g_Scene.GetNumAreas()>32768||g_Scene.GetNumAdjacentAreas(position->id)>16)return nullptr;
    static std::deque<ApproachSite> sites;
    static std::uint64_t epoch=0;
    static CCountry *owner=nullptr;
    if(epoch!=PlanningEpoch()||owner!=country) {
        sites.clear();sites.resize(g_Scene.GetNumAreas());epoch=PlanningEpoch();owner=country;
    }
    auto &site=sites[position->id];
    if(site.dependency.Valid())return &site;
    PlanningReadScope read(site.dependency);
    WatchPlanningRules();WatchPlanningTransit(position->id,country);
    site.deadline=position->country==country&&InitialRequiredDefense(country,position->id)>0?
        DefenseDeadline(country,position->id):0;
    site.expansion=position->armyCount==0&&position->country!=country&&!IsFriendly(country,position)&&
        CanCountryOccupyTerritory(country,position->country,IsDiplomacyAiControlled(country));
    site.targets=PlanningAttackTargets(country,army,position);
    site.pressure=site.targets.empty()?0:ExpectedEnemyPower(country,position->id);
    return &site;
}

void CompactApproachRoute(std::vector<Approaches::Position> &route,int count) {
    struct Scratch {
        std::vector<int> attack,deployment;
        std::vector<unsigned int> seen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    scratch.attack.resize(count);scratch.deployment.resize(count);scratch.seen.resize(count,0);
    if(++scratch.generation==0){std::fill(scratch.seen.begin(),scratch.seen.end(),0);scratch.generation=1;}
    for(size_t index=0;index<route.size();++index) {
        auto &node=route[index];node.uses=0;
        if(scratch.seen[node.id]!=scratch.generation) {
            scratch.seen[node.id]=scratch.generation;scratch.attack[node.id]=scratch.deployment[node.id]=-1;
        }
        auto offer=[&](int &previous,int use) {
            if(previous>=0) {
                auto &old=route[previous];
                const int round=std::min(node.phase,1),before=std::min(old.phase,1);
                if(before<round)return;
                if(before==round) {
                    const bool moves=round>0&&node.step>=0,previousMoves=round>0&&old.step>=0;
                    if(previousMoves!=moves) { if(previousMoves)return; }
                    else if(old.remaining>=node.remaining)return;
                }
                old.uses&=~use;
            }
            previous=static_cast<int>(index);node.uses|=use;
        };
        if(node.remaining>0)offer(scratch.attack[node.id],1);
        offer(scratch.deployment[node.id],2);
    }
    // Keep an executable approach ahead of a same-round wait before publishing
    // candidates; otherwise later task selection never sees the moving route.
    route.erase(std::remove_if(route.begin(),route.end(),[](const Approaches::Position &node){return node.uses==0;}),route.end());
}

void FindApproaches(CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) {
        RemovePublishedApproach(army);return;
    }
    if (IsConquestScenarioArmyMovementBlocked(army, source->id)) {
        std::unordered_map<int,Participant> stationed;
        if (InitialRequiredDefense(source->country, source->id)>0) {
            Participant unit; unit.source=source; unit.army=army; unit.index=index;
            unit.position=unit.staging=source->id;
            stationed.emplace(source->id,unit);
        }
        PublishApproach(army,source->id,index,++approachRevision,std::unordered_map<int,Participant>(),stationed);
        return;
    }
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachRouteCells=approachResultCells=0; approachEpoch = PlanningEpoch(); }
    if (!approachCache.count(army) && approachCache.size() >= 4096) {
        auto oldest = std::min_element(approachCache.begin(), approachCache.end(),
            [](const std::pair<CArmy *const, Approaches> &a, const std::pair<CArmy *const, Approaches> &b) { return a.second.used < b.second.used; });
        EraseApproach(oldest);
    }
    auto &cached = approachCache[army]; cached.used = ++approachClock;
    cached.dependency.OnInvalidate(ApproachInvalidated,army);
    if (cached.dependency.Valid()) {
        PublishApproach(army,source->id,index,cached.revision,cached.attacks,cached.deployments);
        return;
    }
    PlanningReadScope scope(cached.dependency);
    MAP_TIMING_SCOPE("ai-approaches");
    PlanningArea(source->id); WatchPlanningRules();
    if(!cached.routeDependency.Valid()) {
    MAP_TIMING_SCOPE("ai-approach-route");
    PlanningReadScope routeRead(cached.routeDependency);
    WatchPlanningArmyMovement(source->id,index);WatchPlanningRules();
    PlanningMoveContext movement(source->id,index);
    approachRouteCells-=cached.route.size();cached.route.clear();
    const int count = g_Scene.GetNumAreas();
    struct Scratch {
        std::vector<int> remaining,steps,staging;
        std::vector<unsigned int> seen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &remaining=scratch.remaining,&steps=scratch.steps,&staging=scratch.staging;
    auto &seen=scratch.seen;
    auto &generation=scratch.generation;
    remaining.resize(count * 3); steps.resize(count * 3); staging.resize(count * 3); seen.resize(count * 3, 0);
    if (++generation == 0) { std::fill(seen.begin(), seen.end(), 0); generation = 1; }
    using Node = std::tuple<int, int, int>;
    std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
    const int initial = army->active ? std::max(0, army->movement) : 0;
    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    pending.emplace(0, -initial, source->id);
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
        remaining[key] = left; steps[key] = step; staging[key] = stage; seen[key] = generation;
        pending.emplace(round, -left, next);
    };
    while (!pending.empty()) {
        int phase, negative, id; std::tie(phase, negative, id) = pending.top(); pending.pop();
        const int round=std::min(phase,1);
        const int key = phase * count + id, left = -negative;
        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);WatchPlanningTransit(id, source->country);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        cached.route.push_back({phase,id,left,steps[key],staging[key],3});
        if (round == 0) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
            // but must not erase a route that needs no deployment this turn.
            if(id==source->id)offer(2,id,NextTurnMovement(army,source),-1,id);
        }
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,id)) {
            const int entryCost=GetArmyTransitionMovementCost(army,id,next);
            if(entryCost>left)continue;
            const int nextState=phase*count+next;
            // Sea transitions can only reduce this upper bound. A route already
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
    approachRouteCells+=cached.route.size();
    }
    // Threats and defensive assignments can change without changing movement.
    // Replay the exact per-position winners in their original queue order.
    static MapTimingStats approachScoreTiming;
    MapTimingScope approachScoreScope("ai-approach-score",approachScoreTiming);
    std::unordered_map<int, Participant> best, bestDeployment;
    for(const auto &node:cached.route) {
        const int id=node.id,left=node.remaining,round=std::min(node.phase,1);
        CArea *position=g_Scene.GetArea(id);
        const auto site=ReadApproachSite(source->country,army,position);
        bool expansion;
        int deadline;
        if(site) {
            expansion=site->expansion&&army->basicAbilities->canOccupy;
            deadline=site->deadline;
        } else {
        WatchPlanningTransit(id, source->country);
        if (position->country != source->country) PlanningArea(id);
        const bool defensive = position->country == source->country && InitialRequiredDefense(source->country, id) > 0;
        expansion = position->armyCount == 0 && position->country != source->country &&
            !IsFriendly(source->country, position) && army->basicAbilities->canOccupy &&
            CanCountryOccupyTerritory(source->country, position->country, IsDiplomacyAiControlled(source->country));
        deadline=defensive?DefenseDeadline(source->country,id):0;
        }
        if ((node.uses&2)&&(round < deadline || expansion)) {
            const auto found = bestDeployment.find(id);
            if (found == bestDeployment.end() || found->second.round > round ||
                (found->second.round == round &&
                 ((found->second.step<0&&node.step>=0) ||
                  ((found->second.step<0)==(node.step<0)&&found->second.remaining<left)))) {
                Participant unit; unit.source = source; unit.army = army; unit.index = index;
                unit.position = id; unit.staging = round ? node.staging : id; unit.step = node.step;
                unit.round = round; unit.remaining = left; bestDeployment[id] = unit;
            }
        }
        if (!(node.uses&1))continue;
        std::vector<int> directTargets;
        if(!site)directTargets=PlanningAttackTargets(source->country,army,position);
        const auto &targets=site?site->targets:directTargets;
        const int safety=targets.empty()?0:site?site->pressure:ExpectedEnemyPower(source->country,id);
        for (int target : targets) {
            auto found = best.find(target);
            if (found != best.end() && (found->second.round < round ||
                (found->second.round == round &&
                 ((round>0&&found->second.step>=0&&node.step<0) ||
                  ((round==0||(found->second.step<0)==(node.step<0))&&
                   found->second.remaining*80-found->second.pressure>=left*80-safety))))) continue;
            Participant unit;
            unit.source = source; unit.army = army; unit.index = index; unit.position = id;
            unit.staging = round == 0 ? id : node.staging;
            unit.step = node.step; unit.round = round; unit.remaining = left;
            unit.pressure=safety;
            best[target] = unit;
        }
    }
    if(approachRouteCells>524288) {
        approachRouteCells-=cached.route.size();cached.route.clear();cached.routeDependency.Clear();
    }
    cached.revision=++approachRevision;
    PublishApproach(army,source->id,index,cached.revision,best,bestDeployment);
    approachResultCells-=cached.attacks.size()+cached.deployments.size();
    if (best.size() + bestDeployment.size() <= 256 &&
        approachResultCells+best.size()+bestDeployment.size()<=262144) {
        approachResultCells+=best.size()+bestDeployment.size();
        cached.attacks = std::move(best); cached.deployments = std::move(bestDeployment);
    } else {
        cached.dependency.Clear(); cached.attacks.clear(); cached.deployments.clear();
    }
}

// Only membership is consumed; retain nodes across actions without retaining
// assignments. Candidate order continues to come from the original rosters.
class AllocatedArmies {
    std::unordered_map<CArmy *,std::uint64_t> entries;
    std::uint64_t generation=1;
public:
    void clear() {
        if(++generation==0||entries.size()>16384) { entries.clear();generation=1; }
    }
    size_t count(CArmy *army) const {
        auto found=entries.find(army);
        return found!=entries.end()&&found->second==generation;
    }
    void insert(CArmy *army) { entries[army]=generation; }
    void erase(CArmy *army) {
        auto found=entries.find(army);
        if(found!=entries.end())found->second=0;
    }
};
struct DeploymentCost {
    int mobility=0, power=0, departure=0;
    bool departureReady=false;
    std::uint64_t generation=0;
};
std::unordered_map<CArmy *,DeploymentCost> deploymentCosts;
std::uint64_t deploymentCostGeneration=1;
void ResetDeploymentCosts() {
    if(++deploymentCostGeneration==0||deploymentCosts.size()>16384) {
        deploymentCosts.clear();deploymentCostGeneration=1;
    }
}
const DeploymentCost &DeploymentCostFor(const Participant &unit,bool leaving) {
    auto found=deploymentCosts.find(unit.army);
    if(found==deploymentCosts.end())found=deploymentCosts.emplace(unit.army,DeploymentCost{}).first;
    auto &cost=found->second;
    if(cost.generation!=deploymentCostGeneration) {
        cost=DeploymentCost{};cost.generation=deploymentCostGeneration;
        cost.mobility=(IsHighValue(unit.army)?180+NextTurnMovement(unit.army,unit.source)*35:0)+(IsRemote(unit.army)?160:0);
        cost.power=std::max(1,ArmyPower(unit.army));
    }
    if(leaving&&!cost.departureReady){cost.departure=DepartureRisk(unit.source,unit.army);cost.departureReady=true;}
    return cost;
}

Operation EvaluateDeployment(CArea *target, const std::vector<Participant> &available, const AllocatedArmies &allocated) {
    Operation result; result.target = target->id; result.deployment = true;
    result.defense = target->country == planningCountry;
    const bool allowed=CampaignAllowsAllAt(target->id);
    auto excluded=[&](const Participant &unit) {
        return (unit.source!=target&&NeedsRecovery(unit.army))||allocated.count(unit.army)||(!allowed&&!CampaignAllows(unit.army,target->id))||
            (result.defense&&unit.army->HasCard(COMMANDER))||(!result.defense&&!unit.army->basicAbilities->canOccupy);
    };
    std::vector<Participant> candidates;
    Participant selected;
    auto cost = [&](const Participant &unit) {
        const auto &value=DeploymentCostFor(unit,unit.source!=target);
        return (50+value.mobility+unit.round*100+(unit.source==target?0:value.departure+60))*100LL/value.power;
    };
    if(!result.defense) {
        const int free=GetAreaUnitCapacity(target->id)-GetAreaOccupiedUnitCount(target);
        auto best=available.end();long long least=0;
        for(auto unit=available.begin();unit!=available.end();++unit) {
            if(excluded(*unit))continue;
            if(unit->source!=target&&free<=0)continue;
            const auto value=cost(*unit);
            // Take an open site this turn with a usable mover before reserving
            // a cheaper army whose path starts by waiting until next turn.
            const auto priority=std::make_tuple(unit->round,unit->step<0,value,unit->source->id,unit->index);
            if(best==available.end()||priority<std::make_tuple(best->round,best->step<0,least,best->source->id,best->index))
                {best=unit;least=value;}
        }
        if(best==available.end())return result;
        selected=*best;
    } else {
    for(const auto &unit:available)if(!excluded(unit))candidates.push_back(unit);
    if(candidates.empty())return result;
    std::unordered_map<CArmy *, long long> costs;
    for (const auto &unit : candidates) costs[unit.army] = cost(unit);
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        const auto x = costs[a.army], y = costs[b.army];
        if (x != y) return x < y;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
    }
    const int required = result.defense ? RequiredDefense(planningCountry, target->id) :
        std::max(1, FutureEnemyPower(planningCountry, target->id));
    int fixedPower = 0;
    if (result.defense) for (int i = 0; i < target->armyCount; ++i) {
        CArmy *guard = target->GetArmy(i);
        if (!guard->HasCard(COMMANDER) && !allocated.count(guard) && std::none_of(candidates.begin(), candidates.end(),
                [&](const Participant &candidate) { return candidate.army == guard; })) fixedPower += ArmyPower(guard);
    }
    if (fixedPower >= required) return result;
    int power = fixedPower, arriving = 0, expense = 0;
    std::map<int, int> leaving;
    const int free = GetAreaUnitCapacity(target->id) - GetAreaOccupiedUnitCount(target);
    const size_t candidateCount=result.defense?candidates.size():1;
    for (size_t candidate=0;candidate<candidateCount;++candidate) {
        const auto &unit=result.defense?candidates[candidate]:selected;
        if (unit.source != target && arriving >= free) continue;
        result.units.push_back(unit); power += ArmyPower(unit.army);
        result.turns = std::max(result.turns, unit.round + 1);
        if (unit.source != target) {
            ++arriving;
            const int stationed = Strength(unit.source), unitPower = ArmyPower(unit.army);
            const int prior = result.defense?leaving[unit.source->id]:0;
            const int separate = std::max(0, DefenseLossValue(planningCountry, unit.source, stationed - unitPower) -
                DefenseLossValue(planningCountry, unit.source, stationed));
            const int combined = prior==0&&stationed>=unitPower&&stationed>=0?separate:std::max(0, DefenseLossValue(planningCountry, unit.source, std::max(0, stationed - prior - unitPower)) -
                DefenseLossValue(planningCountry, unit.source, std::max(0, stationed - prior)));
            expense += DeploymentCostFor(unit,true).departure + std::max(0, combined - separate) + unit.round * 80;
            if(result.defense)leaving[unit.source->id] += unitPower;
        }
        if (!result.defense || power >= required) break;
    }
    if (result.units.empty()) return result;
    const int value = AreaObjectiveValue(planningCountry, target);
    if (result.defense) {
        result.value = std::max(0, (DefenseLossValue(planningCountry, target, fixedPower) -
            DefenseLossValue(planningCountry, target, power) - expense) / std::max(1, result.turns));
    } else {
        const int exposed = std::max(0, required - power);
        result.value = std::max(0, (160 + value - expense -
            static_cast<int>((value + UnitStrategicValue(result.units[0].army)) *
                static_cast<long long>(exposed) / std::max(1, required))) / result.turns);
    }
    return result;
}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const AllocatedArmies &allocated) {
    MAP_TIMING_SCOPE("ai-coalition");
    Operation result; result.target = target->id;
    const bool allowed=CampaignAllowsAllAt(target->id);
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        const auto guard=garrisons.find(unit.army);
        bool counterattack=false;
        if(guard!=garrisons.end()&&guard->second.target==unit.source->id) {
            for(int round=0;round<DefenseDeadline(planningCountry,unit.source->id);++round)
                for(const auto &contact:EnemyContacts(unit.source->id,round))counterattack|=contact.source==target;
        }
        return (NeedsRecovery(unit.army)&&!counterattack)||
            (allocated.count(unit.army)&&!counterattack)||(!counterattack&&!allowed&&!CampaignAllows(unit.army,target->id));
    }), candidates.end());
    if (candidates.empty()) return result;
    std::unordered_map<CArmy *, int> fireOrder;
    for (const auto &unit : candidates) {
        const auto hit = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, target->GetArmy(0), unit.army->hp, target->GetArmy(0)->hp);
        fireOrder[unit.army] = hit.damage * 100 / std::max(1, hit.counter + 10);
    }
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        if (a.round != b.round) return a.round < b.round;
        const int xv = fireOrder[a.army], yv = fireOrder[b.army];
        if (xv != yv) return xv > yv;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
    std::map<int, int> arriving;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        if (unit.position == unit.source->id) return false;
        const int free = GetAreaUnitCapacity(unit.position) - GetAreaOccupiedUnitCount(g_Scene.GetArea(unit.position));
        if (arriving[unit.position] >= free) return true;
        ++arriving[unit.position]; return false;
    }), candidates.end());
    std::vector<int> hp, budgets, defended;
    std::vector<bool> used(candidates.size(), false), withdrawn(candidates.size(), false);
    for (const auto &unit : candidates) hp.push_back(unit.army->hp);
    for (int i = 0; i < target->armyCount; ++i) defended.push_back(target->GetArmy(i)->hp);
    int front = 0, loss = 0, capturer = -1;
    for (int round = 0; round < 2; ++round) {
        budgets.assign(candidates.size(), 0);
        for (size_t i = 0; i < candidates.size(); ++i) {
            const auto &unit = candidates[i];
            if (unit.round > round || hp[i] <= 0 || withdrawn[i]) continue;
            if (round == 1) hp[i] = std::min(unit.army->GetMaxStrength(), hp[i] + CombatRecovery(unit.army));
            budgets[i] = unit.round == round ? unit.remaining : NextTurnMovement(unit.army, g_Scene.GetArea(unit.position));
            while (budgets[i] > 0 && hp[i] > 0 && front < static_cast<int>(defended.size())) {
                CArmy *defender = target->GetArmy(front);
                const auto forecast = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, defender, hp[i], defended[front]);
                if (forecast.damage <= 0) break;
                used[i] = true;
                loss += LossValue(unit.army, std::min(hp[i], forecast.counter));
                loss += static_cast<int>(UnitStrategicValue(unit.army) * forecast.deathChance);
                hp[i] = std::max(0, hp[i] - forecast.counter);
                ArmyDef *ability = unit.army->basicAbilities;
                if (ability->stackSplashFalloff > 0 && !ability->UsesAirstrikeAttack()) {
                    for (int j = front + 1; j < static_cast<int>(defended.size()); ++j) {
                        const float falloff = std::max(0.0f, 1.0f - (j - front) / ability->stackSplashFalloff);
                        const float water = GetArmyWaterAttackMultiplier(ability, target->GetArmy(j)->basicAbilities, target) /
                                GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                        defended[j] = std::max(0, defended[j] - static_cast<int>(forecast.damage * falloff * water));
                    }
                }
                const int reliableDamage = forecast.killChance >= 0.90 ? forecast.damage : std::min(forecast.damage, defended[front] - 1);
                defended[front] = std::max(0, defended[front] - reliableDamage);
                const bool killed = defended[front] == 0;
                while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
                budgets[i] = CombatMovementAfterAttack(unit.army, target, budgets[i], killed, front < static_cast<int>(defended.size()));
                if (hp[i] > 0 && front == static_cast<int>(defended.size()) && CanCapture(unit, target)) capturer = static_cast<int>(i);
                if (forecast.counter > 0 && CanArmyRetreatFrom(g_Scene.GetArea(unit.position), unit.army)) { withdrawn[i] = true; break; }
            }
        }
        if (front == static_cast<int>(defended.size())) {
            if (capturer < 0) for (size_t i = 0; i < candidates.size(); ++i) {
                const auto &unit = candidates[i];
                if (hp[i] > 0 && !withdrawn[i] && CanCapture(unit, target) && g_Scene.CheckAdjacent(unit.position, target->id) &&
                    budgets[i] >= GetArmyTransitionMovementCost(unit.army, unit.position, target->id)) {
                    capturer = static_cast<int>(i); used[i] = true; break;
                }
            }
            if (capturer >= 0) { result.turns = round + 1; break; }
        }
        if (round == 0) {
            // The defending side gets a real turn between our two waves.
            for (int j = front; j < static_cast<int>(defended.size()); ++j) {
                if (defended[j] <= 0) continue;
                CArmy *defender = target->GetArmy(j);
                defended[j] = std::min(defender->GetMaxStrength(), defended[j] + CombatRecovery(defender));
                if (IsConquestScenarioArmyMovementBlocked(defender, target->id) || defender->IsTransport()) continue;
                int movement = NextTurnMovement(defender, target);
                while (movement > 0 && defended[j] > 0) {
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
                    }
                    if (chosen < 0) break;
                    loss += LossValue(candidates[chosen].army, std::min(hp[chosen], response.damage));
                    hp[chosen] = std::max(0, hp[chosen] - response.damage);
                    defended[j] = std::max(0, defended[j] - response.counter);
                    movement = CombatMovementAfterAttack(defender, g_Scene.GetArea(candidates[chosen].staging), movement, hp[chosen] == 0, false);
                    if (defender->basicAbilities->mobileRetreat) break;
                }
            }
            while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
        }
    }
    if (result.turns == 0) return result;
    int defeatedValue = 0;
    int victory = 0;
    for (int i = 0; i < target->armyCount; ++i) {
        defeatedValue += UnitStrategicValue(target->GetArmy(i));
        victory += VictoryAttackValue(target->GetArmy(i));
    }
    std::map<int, int> positionPower;
    for (size_t i = 0; i < candidates.size(); ++i) if (used[i]) {
        const auto &unit = candidates[i]; result.units.push_back(unit);
        positionPower[static_cast<int>(i) == capturer ? target->id : unit.position] +=
            static_cast<int>(ArmyPower(unit.army) * static_cast<long long>(hp[i]) / std::max(1, unit.army->hp));
    }
    int risk = 0;
    std::set<int> origins;
    for(size_t i=0;i<candidates.size();++i)if(used[i])origins.insert(candidates[i].source->id);
    for(int id:origins) {
        CArea *source=g_Scene.GetArea(id);
        const int deadline=DefenseDeadline(planningCountry,id);
        std::vector<DefenseUnit> before,after;
        bool releasesGuard=false;
        for(int j=0;j<source->armyCount;++j) {
            CArmy *army=source->GetArmy(j);before.emplace_back(army);
            int remaining=army->hp;
            for(size_t i=0;i<candidates.size();++i)if(used[i]&&candidates[i].army==army) {
                remaining=candidates[i].position!=id||static_cast<int>(i)==capturer?0:hp[i];
                releasesGuard|=garrisons.count(army)!=0;
            }
            after.emplace_back(army,0,remaining);
        }
        const int prior=AssessDefense(source,before,deadline).danger;
        const int following=AssessDefense(source,after,deadline,result.turns==1?target->id:-1).danger;
        if(releasesGuard&&(result.turns>1||following>prior))return Operation{};
        risk+=static_cast<int>((120+AreaObjectiveValue(planningCountry,source)*2LL)*std::max(0,following-prior)/1024);
    }
    for (const auto &entry : positionPower) {
        const int pressure = EnemyPowerAfterCapture(planningCountry, entry.first, target->id);
        const int exposed = std::max(0, pressure - entry.second);
        risk += static_cast<int>((AreaObjectiveValue(planningCountry, g_Scene.GetArea(entry.first)) + 300) *
            static_cast<long long>(exposed) / std::max(1, pressure));
    }
    const long long income = std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL;
    const long long benefit = 160 + AreaObjectiveValue(planningCountry, target) + std::min(500LL, income * 3) + defeatedValue * 2LL + victory +
        CapturedThreatRelief(planningCountry, target->id);
    result.value = static_cast<int>(std::max(0LL, std::min(12000LL, (benefit - loss * 3LL - risk) / result.turns)));
    int continuing = 0;
    for (const auto &unit : result.units) {
        const auto identity = PlanningArmyIdentity(unit.army);
        const auto plan = identity ? armyPlans.find(*identity) : armyPlans.end();
        if (plan != armyPlans.end() && plan->second.target == target->id) ++continuing;
    }
    if (!result.units.empty() && result.value > 0)
        result.value += std::min(180, result.value * continuing / static_cast<int>(result.units.size()) / 8);
    return result;
}
}

namespace {
struct FrontlineRecruitment {
    PlanningDependency dependency;
    int source = -1, area = -1, demand = 0;
};
std::map<int, FrontlineRecruitment> frontlineRecruitment;
std::map<int,std::multiset<int>> frontlineDemands;
std::uint64_t recruitmentEpoch = 0;
std::set<int> &DirtyFrontlineRecruitment() {
    static auto *dirty=new std::set<int>;
    return *dirty;
}
void FrontlineRecruitmentInvalidated(void *context) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyFrontlineRecruitment().insert(static_cast<FrontlineRecruitment *>(context)->source);
}
void RemoveFrontlineDemand(const FrontlineRecruitment &cached) {
    if(cached.area<0)return;
    auto found=frontlineDemands.find(cached.area);
    found->second.erase(found->second.find(cached.demand));
    if(found->second.empty())frontlineDemands.erase(found);
}

bool HasAvailableDraft(CCountry *country, CArea *area, bool navy) {
    for (CARD_ID id : AllCardTab[navy ? 1 : 0]) {
        if (!g_NationInfo.canUseCard[id]) continue;
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (card && country->CheckCardTargetArea(card, area->id)) return true;
    }
    return false;
}

void AddFrontlineRecruitment(CCountry *country,const std::vector<int> &areaOrder) {
    MAP_TIMING_SCOPE("ai-front-recruitment");
    static PlanningChangeSet changes;
    const bool fresh=recruitmentEpoch!=PlanningEpoch();
    if (fresh) {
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
        RemoveFrontlineDemand(cached);
        cached.source=id;cached.dependency.OnInvalidate(FrontlineRecruitmentInvalidated,&cached);
        PlanningReadScope read(cached.dependency);
        PlanningArea(id); WatchPlanningRules(); WatchPlanningBudget();
        cached.area = -1; cached.demand = 0;
        int demand = 0;
        for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n) {
            CArea *target = PlanningArea(g_Scene.GetAdjacentAreaID(id, n));
            if (!target || !target->info.enable || target->info.sea != front->info.sea) continue;
            if (IsEnemy(country, target) || (target->armyCount == 0 && target->country != country &&
                !IsFriendly(country, target) && CanCountryOccupyTerritory(country, target->country, IsDiplomacyAiControlled(country))))
                demand = std::max(demand, std::min(600, Strength(target) * 5 / 4 + 120));
        }
        if (demand == 0) continue;
        int available = std::max(0, Strength(front) - RequiredDefense(country, id));
        for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) {
            CArea *area = PlanningArea(incoming);
            if (area && area->info.enable && area->country == country && area->info.sea == front->info.sea)
                available += std::max(0, Strength(area) - RequiredDefense(country, incoming));
        }
        demand = std::max(0, demand - available);
        if (demand == 0) continue;
        std::map<int, int> distance;
        using Node = std::pair<int, int>;
        std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
        distance[id] = 0; pending.emplace(0, id);
        while (!pending.empty()) {
            const auto node = pending.top(); pending.pop();
            if (distance[node.second] != node.first) continue;
            CArea *area = PlanningArea(node.second);
            const int reserve = node.second == id ? 0 : std::max(0, Strength(area) - RequiredDefense(country, area->id));
            if (reserve >= demand) break;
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

namespace {
struct CachedExpansion {
    PlanningDependency dependency;
    Operation value;
    std::uint64_t revision=0;
};

Operation EvaluateExpansion(CArea *target,const std::vector<Participant> &candidates,
                            const AllocatedArmies &allocated) {
    int objective=0;
    if(target->country==planningCountry||!CampaignAllowsAllAt(target->id)||
       !PlanningScopeActive()||!ReadPlanningObjective(planningCountry,target->id,objective))
        return EvaluateDeployment(target,candidates,allocated);
    static std::map<int,CachedExpansion> cache;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){cache.clear();epoch=PlanningEpoch();}
    auto found=cache.find(target->id);
    if(found==cache.end()) {
        if(cache.size()>=4096)cache.erase(cache.begin());
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(target->id),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const auto revision=deploymentRevisions[target->id];
    if(cached.revision!=revision||!cached.dependency.Valid()) {
        PlanningReadScope read(cached.dependency);
        // Ready objectives and threats publish their own changes. Remote territory
        // or money changes do not alter this local, unopposed deployment score.
        PlanningArea(target->id);WatchPlanningRules();
        for(const auto &unit:candidates) {
            PlanningArea(unit.source->id);
            // Zero deadline makes departure risk exactly zero. Contested sources
            // retain the complete roster-sensitive defensive calculation.
            if(DefenseDeadline(planningCountry,unit.source->id)>0) {
                cached.dependency.Clear();return EvaluateDeployment(target,candidates,allocated);
            }
        }
        static const AllocatedArmies none;
        cached.value=EvaluateDeployment(target,candidates,none);cached.revision=revision;
    }
    // Expansion selects one unit. Reserving any losing candidate cannot change
    // that winner; reserving the winner needs the original complete selection.
    if(!cached.value.units.empty()&&allocated.count(cached.value.units.front().army))
        return EvaluateDeployment(target,candidates,allocated);
    return cached.value;
}

struct CachedOperation {
    PlanningDependency dependency;
    std::vector<Participant> candidates;
    std::vector<unsigned char> context;
    Operation value;
    std::uint64_t strategicRevision=0;
};

Operation EvaluateOperation(CArea *target,const std::vector<Participant> &candidates,
                            const AllocatedArmies &allocated,bool deployment) {
    if(deployment)return EvaluateExpansion(target,candidates,allocated);
    auto compute=[&](){return Evaluate(target,candidates,allocated);};
    if(candidates.size()>256)return compute();
    static std::map<std::pair<int,bool>,CachedOperation> cache;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){cache.clear();cells=0;epoch=PlanningEpoch();}
    const bool restricted=std::any_of(candidates.begin(),candidates.end(),[&](const Participant &unit){return allocated.count(unit.army)!=0;});
    const auto key=std::make_pair(target->id,restricted);
    auto found=cache.find(key);
    if(found==cache.end()) {
        while(!cache.empty()&&(cache.size()>=4096||cells+candidates.size()>131072)) {
            cells-=cache.begin()->second.candidates.size();cache.erase(cache.begin());
        }
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    std::vector<unsigned char> context;
    context.reserve(candidates.size());
    const bool allowed=CampaignAllowsAllAt(target->id);
    for(const auto &unit:candidates) {
        unsigned char flags=allocated.count(unit.army)?1:0;
        if(allowed||CampaignAllows(unit.army,target->id))flags|=2;
        const auto guard=garrisons.find(unit.army);
        if(guard!=garrisons.end()){flags|=4;if(guard->second.target==unit.source->id)flags|=8;}
        const auto identity=PlanningArmyIdentity(unit.army);
        const auto plan=identity?armyPlans.find(*identity):armyPlans.end();
        if(plan!=armyPlans.end()&&plan->second.target==target->id)flags|=16;
        context.push_back(flags);
    }
    auto &cached=found->second;
    if(cached.strategicRevision==PlanningStrategicRevision()&&cached.context==context&&
       cached.candidates==candidates&&cached.dependency.Valid())return cached.value;
    if(cells-cached.candidates.size()+candidates.size()>131072)return compute();
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();WatchPlanningGoals();WatchPlanningBudget();PlanningArea(target->id);
    for(const auto &unit:candidates) {
        PlanningArea(unit.source->id);PlanningArea(unit.position);PlanningArea(unit.staging);
    }
    cells-=cached.candidates.size();cached.candidates=candidates;cells+=cached.candidates.size();
    cached.context=std::move(context);cached.strategicRevision=PlanningStrategicRevision();
    cached.value=compute();
    return cached.value;
}
}

void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    ResetDeploymentCosts();
    planningCountry = country; ResetOperationState(); garrisons.clear(); recruitment.clear(); firstStrikes.clear();
    std::vector<int> areaOrder(g_Scene.GetNumAreas(),-1);
    int order=0;
    for(int id:country->areaIdList)areaOrder[id]=order++;
    {
    MAP_TIMING_SCOPE("ai-operations-groups");
    static PlanningChangeSet changes;
    static std::set<CArmy *> uncached;
    const bool fresh=publicationEpoch!=PlanningEpoch();
    if(fresh) {
        approachCache.clear();approachRouteCells=approachResultCells=0;approachEpoch=PlanningEpoch();
        DirtyApproaches().clear();uncached.clear();
        operationTargets.clear();operationDeployments.clear();publishedApproaches.clear();
        deploymentRevisions.clear();
        publishedSources.assign(g_Scene.GetNumAreas(),{});
        changedTargets.clear();changedDeployments.clear();previousAreaOrder.clear();publicationEpoch=PlanningEpoch();
    }
    std::set<CArmy *> pending;
    pending.swap(DirtyApproaches());pending.insert(uncached.begin(),uncached.end());
    auto changedArea=[&](int id) {
        pending.insert(publishedSources[id].begin(),publishedSources[id].end());
        CArea *source=g_Scene.GetArea(id);
        if(source&&source->info.enable&&source->country==country&&areaOrder[id]>=0)
            for(int i=0;i<source->armyCount;++i)if(source->GetArmy(i))pending.insert(source->GetArmy(i));
    };
    if(fresh)for(int id:country->areaIdList)changedArea(id);
    else for(int id:changes.Areas())changedArea(id);
    changes.Clear();
    for(CArmy *army:pending) {
        const int id=PlanningArmyArea(army);
        CArea *source=id<0?nullptr:g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country||areaOrder[id]<0) {
            RemovePublishedApproach(army);uncached.erase(army);
            const auto cached=approachCache.find(army);if(cached!=approachCache.end())EraseApproach(cached);
        } else {
            FindApproaches(source,source->GetArmyIdx(army));
            const auto cached=approachCache.find(army);
            // Blocked units and results outside the cache budget retain their
            // original every-action evaluation, even when no cell changed.
            if(cached==approachCache.end()||!cached->second.dependency.Valid()||!publishedApproaches.count(army))uncached.insert(army);
            else uncached.erase(army);
        }
        DirtyApproaches().erase(army);
    }
    bool reordered=false;int previous=-1;
    if(previousAreaOrder.size()==areaOrder.size())for(int id:country->areaIdList) {
        const int old=previousAreaOrder[id];if(old<0)continue;
        if(old<previous){reordered=true;break;}previous=old;
    }
    auto restoreOrder=[&](std::map<int,std::vector<Participant>> &groups,std::set<int> &changed) {
        if(reordered)for(const auto &group:groups)changed.insert(group.first);
        for(int id:changed) {
            if(&groups==&operationDeployments)++deploymentRevisions[id];
            auto group=groups.find(id);if(group==groups.end())continue;
            std::stable_sort(group->second.begin(),group->second.end(),[&](const Participant &a,const Participant &b) {
                return std::tie(areaOrder[a.source->id],a.index)<std::tie(areaOrder[b.source->id],b.index);
            });
        }
        changed.clear();
    };
    restoreOrder(operationTargets,changedTargets);restoreOrder(operationDeployments,changedDeployments);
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
        initialAttacks.emplace(entry.first,std::move(operation));
    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0,fixedPower=0;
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
            if(!stationed&&(army->IsTransport()||NeedsRecovery(army)||candidate.round>=site.turns||site.freeSlots<=0||
                !army->active||army->movement<=0||
                !PlanningCanMove(candidate.source->id,area->id,candidate.index)||
                ConstrainMoveValue(candidate.source,area,army,1,true)<=0))continue;
            if(candidate.round>0) {
                CArea *stage=g_Scene.GetArea(candidate.staging);
                std::vector<DefenseUnit> screening;
                for(int i=0;i<stage->armyCount;++i)screening.emplace_back(stage->GetArmy(i));
                if(stage->GetArmyIdx(army)<0)screening.emplace_back(army);
                if(AssessDefense(stage,screening,1).fall>0)continue;
            }
            site.candidates.push_back(candidate);
            // This defense is due this turn. Arrive at the actual site in one
            // legal multi-edge move instead of replanning at an arbitrary hop.
            if(!stationed)site.candidates.back().step=area->id;
        }
        for(int i=0;i<area->armyCount;++i) {
            CArmy *army=area->GetArmy(i);
            if(std::none_of(site.candidates.begin(),site.candidates.end(),[&](const Participant &unit){return unit.army==army;})) {
                Participant unit;unit.source=area;unit.army=army;unit.index=i;unit.position=unit.staging=area->id;
                site.candidates.push_back(unit);
            }
        }
        site.forecast=AssessDefense(area,{},site.turns);
        sites.push_back(std::move(site));
    }
    auto guardCost=[&](const Participant &unit,const DefenseSite &site) {
        return 80+(unit.source==site.area?0:60)+unit.round*80+
            (IsHighValue(unit.army)?160:0)+(IsRemote(unit.army)?120:0)+
            UnitStrategicValue(unit.army)/4+WriteOperationArmy(unit.army).opportunity/6;
    };
    auto fixedGuard=[](const Participant &unit,const DefenseSite &site) {
        return unit.source==site.area&&(!unit.army->active||unit.army->movement<=0||NeedsRecovery(unit.army)||
            IsConquestScenarioArmyMovementBlocked(unit.army,unit.source->id));
    };
    std::map<CArea *,std::vector<CArmy *>> departures;
    auto canDepart=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source==site.area)return true;
        auto leaving=departures[unit.source];leaving.push_back(unit.army);
        return DefenseAllowsDeparture(unit.source,leaving)||HigherPriorityDefense(unit.source,site.area);
    };
    auto reserveDeparture=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source!=site.area)departures[unit.source].push_back(unit.army);
    };
    auto releaseDeparture=[&](const Participant &unit,const DefenseSite &site) {
        if(unit.source==site.area)return;
        auto &leaving=departures[unit.source];
        leaving.erase(std::remove(leaving.begin(),leaving.end(),unit.army),leaving.end());
    };
    std::stable_sort(sites.begin(),sites.end(),[](const DefenseSite &a,const DefenseSite &b) {
        return a.weight!=b.weight?a.weight>b.weight:a.area->id<b.area->id;
    });
    {
    MAP_TIMING_SCOPE("ai-garrison-assign");
    for(auto &site:sites) {
        for(const auto &unit:site.candidates)if(fixedGuard(unit,site)) {
            site.chosen.push_back(unit);site.guards.emplace_back(unit.army);
            site.power+=ArmyPower(unit.army);allocated.insert(unit.army);
        }
        site.fixedPower=site.power;
        site.forecast=AssessDefense(site.area,site.guards,1);
        if(site.forecast.fall==0)continue;
        std::vector<Participant> available;
        for(const auto &unit:site.candidates)
            if(!allocated.count(unit.army)&&canDepart(unit,site))available.push_back(unit);
        auto cheaper=[&](const Participant &a,const Participant &b) {
            const int x=guardCost(a,site),y=guardCost(b,site);
            return x!=y?x<y:std::tie(a.source->id,a.index)<std::tie(b.source->id,b.index);
        };
        std::stable_sort(available.begin(),available.end(),cheaper);
        // Keep cheap replacements, strong defenders and every resident. Search
        // only these already reachable troops, without any additional map search.
        std::vector<Participant> pool;
        auto include=[&](const Participant &unit) {
            if(std::none_of(pool.begin(),pool.end(),[&](const Participant &entry){return entry.army==unit.army;}))pool.push_back(unit);
        };
        for(size_t i=0;i<std::min<size_t>(4,available.size());++i)include(available[i]);
        for(const auto &unit:available)if(unit.source==site.area)include(unit);
        auto strongest=available;
        std::stable_sort(strongest.begin(),strongest.end(),[&](const Participant &a,const Participant &b) {
            const int x=ArmyPower(a.army),y=ArmyPower(b.army);
            return x!=y?x>y:cheaper(a,b);
        });
        for(size_t i=0;i<std::min<size_t>(4,strongest.size());++i)include(strongest[i]);
        std::stable_sort(pool.begin(),pool.end(),cheaper);
        struct Roster {
            std::vector<int> units;
            int cost=0,power=0,arriving=0;
            DefenseForecast forecast;
        };
        Roster best;best.cost=std::numeric_limits<int>::max();
        int evaluations=0;
        const int slots=std::max(0,GetAreaUnitCapacity(site.area->id)-static_cast<int>(site.guards.size()));
        int residentNavy=0,residentLand=0;
        std::set<CArmy *> residents;
        for(int i=0;i<site.area->armyCount;++i)residents.insert(site.area->GetArmy(i));
        for(CArmy *pending:{site.area->armyDrafting,site.area->armyMovingIn,site.area->armyMovingToFront})
            if(pending)residents.insert(pending);
        for(CArmy *unit:residents)if(unit) { if(unit->IsNavy())++residentNavy;else ++residentLand; }
        using RosterInput=std::tuple<CArmy *,int,int,int,std::vector<CArmy *>>;
        struct CachedRoster {
            PlanningDependency dependency;
            std::vector<RosterInput> inputs;
            std::vector<CArmy *> fixed;
            std::array<int,4> capacity{};
            Roster result;
        };
        static std::map<int,CachedRoster> rosters;
        static std::uint64_t rosterEpoch=0;
        if(rosterEpoch!=PlanningEpoch()){rosters.clear();rosterEpoch=PlanningEpoch();}
        auto known=rosters.find(site.area->id);
        if(known==rosters.end()) {
            if(rosters.size()>=256)rosters.erase(rosters.begin());
            known=rosters.emplace(std::piecewise_construct,std::forward_as_tuple(site.area->id),std::tuple<>()).first;
        }
        auto &cached=known->second;
        std::vector<RosterInput> inputs;
        for(const auto &unit:pool)inputs.emplace_back(unit.army,unit.source->id,unit.round,
            guardCost(unit,site),departures[unit.source]);
        std::vector<CArmy *> fixed;
        for(const auto &guard:site.guards)fixed.push_back(guard.army);
        const std::array<int,4> capacity{{slots,site.freeSlots,residentNavy,residentLand}};
        auto evaluate=[&](Roster &roster) {
            auto guards=site.guards;
            int navy=residentNavy,land=residentLand;
            std::map<CArea *,std::vector<CArmy *>> leaving;
            for(int index:roster.units) {
                const auto &unit=pool[index];guards.emplace_back(unit.army,unit.round);
                if(unit.source!=site.area) {
                    if(unit.army->IsNavy())++navy;else ++land;
                    if(!leaving.count(unit.source))leaving[unit.source]=departures[unit.source];
                    leaving[unit.source].push_back(unit.army);
                }
            }
            if(roster.arriving>site.freeSlots||navy>AREA_NAVY_LIMIT||land>AREA_TROOP_LIMIT||
                (navy==AREA_NAVY_LIMIT&&land>0))return false;
            for(const auto &entry:leaving)if(!DefenseAllowsDeparture(entry.first,entry.second)&&
                !HigherPriorityDefense(entry.first,site.area))return false;
            ++evaluations;roster.forecast=AssessDefense(site.area,guards,1);
            if(roster.forecast.fall==0&&roster.cost<best.cost)best=roster;
            return true;
        };
        auto append=[&](Roster &roster,int index) {
            roster.units.push_back(index);roster.cost+=guardCost(pool[index],site);
            roster.power+=ArmyPower(pool[index].army);roster.arriving+=pool[index].source!=site.area;
        };
        if(cached.inputs==inputs&&cached.fixed==fixed&&cached.capacity==capacity&&cached.dependency.Valid())best=cached.result;
        else {
        PlanningReadScope rosterRead(cached.dependency);WatchPlanningRules();PlanningArea(site.area->id);
        for(const auto &unit:pool)PlanningArea(unit.source->id);
        // Never lose an already complete resident defense to a shortlist cutoff.
        Roster stationed;
        for(size_t i=0;i<pool.size();++i)if(pool[i].source==site.area)append(stationed,static_cast<int>(i));
        if(!stationed.units.empty())evaluate(stationed);
        // A pair may hold although neither guard alone improves the loss score.
        // Seed complete cheap and strong packs before bounded refinement.
        for(int pass=0;pass<2;++pass) {
            std::vector<int> order;
            for(size_t i=0;i<pool.size();++i)order.push_back(static_cast<int>(i));
            if(pass)std::stable_sort(order.begin(),order.end(),[&](int a,int b) {
                return ArmyPower(pool[a].army)>ArmyPower(pool[b].army);
            });
            Roster candidate;
            for(int index:order) {
                if(static_cast<int>(candidate.units.size())>=slots)break;
                auto added=candidate;append(added,index);
                if(!evaluate(added))continue;
                candidate=std::move(added);
                if(candidate.forecast.fall==0)break;
            }
        }
        std::vector<Roster> frontier(1);
        for(int size=1;size<=slots&&!frontier.empty()&&evaluations<96;++size) {
            std::vector<Roster> next;
            const int limit=std::min(96,evaluations+std::max(1,(96-evaluations)/(slots-size+1)));
            for(const auto &previous:frontier) {
                const int start=previous.units.empty()?0:previous.units.back()+1;
                for(int index=start;index<static_cast<int>(pool.size())&&evaluations<limit;++index) {
                    Roster candidate=previous;append(candidate,index);
                    if(candidate.cost>=best.cost||candidate.arriving>site.freeSlots)continue;
                    if(evaluate(candidate)&&candidate.forecast.fall>0)next.push_back(std::move(candidate));
                }
            }
            std::stable_sort(next.begin(),next.end(),[](const Roster &a,const Roster &b) {
                if(a.forecast.danger!=b.forecast.danger)return a.forecast.danger<b.forecast.danger;
                if(a.power!=b.power)return a.power>b.power;
                return a.cost!=b.cost?a.cost<b.cost:a.units<b.units;
            });
            if(next.size()>8)next.resize(8);
            frontier=std::move(next);
        }
        cached.inputs=std::move(inputs);cached.fixed=std::move(fixed);cached.capacity=capacity;cached.result=best;
        }
        // A partial quota which still loses the site is not a defensive task.
        if(best.cost==std::numeric_limits<int>::max())continue;
        for(int index:best.units) {
            const auto &unit=pool[index];site.chosen.push_back(unit);site.guards.emplace_back(unit.army,unit.round);
            site.power+=ArmyPower(unit.army);site.arriving+=unit.source!=site.area;
            allocated.insert(unit.army);reserveDeparture(unit,site);
        }
        site.forecast=best.forecast;
        for(size_t index=site.chosen.size();index-->0;) {
            const auto unit=site.chosen[index];if(fixedGuard(unit,site))continue;
            auto guards=site.guards;guards.erase(guards.begin()+index);
            if(AssessDefense(site.area,guards,1).fall>0)continue;
            allocated.erase(unit.army);releaseDeparture(unit,site);
            site.power-=ArmyPower(unit.army);site.arriving-=unit.source!=site.area;
            site.chosen.erase(site.chosen.begin()+index);site.guards=std::move(guards);
        }
    }
    }
    for(const auto &site:sites) {
        RecordDefenseAllocation(site.area,site.guards);
        if(site.forecast.fall>0)continue;
        for(const auto &unit:site.chosen) {
            Order order;order.target=site.area->id;order.step=unit.step;order.turns=unit.round+1;order.defense=true;
            order.bonus=std::min(10000,180+site.weight/site.turns);
            garrisons[unit.army]=order;WriteOperationOrder(unit.army,order);
        }
    }
    {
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
            int force = 0; for (const auto &unit : entry.second) force += ArmyPower(unit.army);
            const int need = std::min(600, std::max(0, Strength(target) * 5 / 4 - force));
            for (const auto &unit : entry.second)
                recruitment[unit.source->id] = std::max(recruitment[unit.source->id], need);
        }
    }
    std::vector<size_t> rankOrder;
    rankOrder.reserve(ranked.size());
    for(size_t i=0;i<ranked.size();++i)rankOrder.push_back(i);
    std::stable_sort(rankOrder.begin(), rankOrder.end(), [&](size_t left, size_t right) {
        const auto &a=ranked[left],&b=ranked[right];
        return a.value != b.value ? a.value > b.value : a.target < b.target;
    });
    for (size_t rankIndex : rankOrder) {
        const auto &rank=ranked[rankIndex];
        for (const auto &unit : rank.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,rank.value);
        }
        const auto &candidates = rank.deployment ? deployments.at(rank.target) : targets.at(rank.target);
        // Expansion chooses exactly one cheapest unit. Allocating a losing
        // candidate cannot change that winner or its score.
        const auto assigned=[&](const Participant &unit){return allocated.count(unit.army)!=0;};
        const bool changed = rank.deployment&&!rank.defense ?
            std::any_of(rank.units.begin(),rank.units.end(),assigned) :
            std::any_of(candidates.begin(),candidates.end(),assigned);
        Operation recalculated;
        if(changed)recalculated=EvaluateOperation(g_Scene.GetArea(rank.target),candidates,allocated,rank.deployment);
        const auto &operation=changed?recalculated:rank;
        if (operation.value <= 0) continue;
        for (const auto &unit : operation.units) {
            Order order; order.target = operation.target; order.step = unit.step;
            order.bonus = std::min(10000, operation.value); order.turns = operation.turns; order.defense = operation.defense;
            garrisons.erase(unit.army);
            WriteOperationOrder(unit.army,order); allocated.insert(unit.army);
            if (!operation.deployment && !firstStrikes.count(order.target) && unit.round == 0 &&
                unit.position == unit.source->id && unit.army->active && unit.army->movement > 0 &&
                g_Scene.CheckAttackable(unit.source->id, order.target, unit.index)) firstStrikes[order.target] = unit.army;
            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
    }
    AddFrontlineRecruitment(country,areaOrder);
}
bool GarrisonReserved(CArmy *army) {
    auto order=garrisons.find(army);
    if(order==garrisons.end()||DefenseDeadline(planningCountry,order->second.target)!=1)return false;
    CArea *site=PlanningArea(order->second.target);
    if(!site||site->country!=planningCountry)return false;
    // A complete minimal holding roster includes replacements which must arrive
    // before the valuable resident can leave. Replanning follows every action.
    if(site->GetArmyIdx(army)>=0)return true;
    if(order->second.step<0||!army->active||army->movement<=0)return false;
    const int from=PlanningArmyArea(army);
    CArea *source=PlanningArea(from);
    if(!source||source->country!=planningCountry||order->second.step==from||
       !PlanningCanMove(from,order->second.step,source->GetArmyIdx(army)))return false;
    return true;
}
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
int ChooseGarrisonMove(CCountry *country,int &source,int &index,int &target) {
    int best=0;
    for(const auto &entry:garrisons) {
        CArmy *army=entry.first;const auto &order=entry.second;
        if(!GarrisonReserved(army))continue;
        const int from=PlanningArmyArea(army);if(from<0||order.step<0||!army->active||army->movement<=0)continue;
        CArea *area=g_Scene.GetArea(from),*next=g_Scene.GetArea(order.step);
        if(!area||area->country!=country||!next)continue;
        const int slot=area->GetArmyIdx(army);if(!PlanningCanMove(from,order.step,slot))continue;
        const int value=ConstrainMoveValue(area,next,army,order.bonus);
        if(value>best){best=value;source=from;index=slot;target=order.step;}
    }
    return best;
}
int OperationAttackValue(CArmy *army, int target) {
    const auto order = ReadOperationOrder(army);
    if (!order || order->target != target) return 0;
    const auto first = firstStrikes.find(target);
    return first == firstStrikes.end() || first->second == army ? order->bonus : order->bonus / 5;
}
int AssignedActionCost(CArmy *army, int destination) {
    int step=-1, value=0;
    if (!CampaignAllowsAllAt(destination) && CampaignMove(army, step, value) &&
        destination != step && !CampaignAllows(army, destination)) return 500;
    const auto order = ReadOperationOrder(army);
    if (!order || destination == order->step || destination == order->target) return 0;
    if(order->defense&&!GarrisonReserved(army))return 0;
    if(!order->defense&&order->turns>1&&order->step<0)return 0;
    return order->defense ? order->bonus : order->bonus / 3;
}
int UnitBattleOpportunity(CArmy *army) {
    const auto state = ReadOperationArmy(army);
    return state ? state->opportunity : 0;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    const auto order = ReadOperationOrder(army);
    if (!order || order->step < 0) return false;
    if(order->defense&&!GarrisonReserved(army))return false;
    target = order->step; value = order->bonus; return true;
}
std::array<int,12> ReadOperationMoveInputs(CArmy *army) {
    std::array<int,12> result{};
    if(const auto order=ReadOperationOrder(army)) {
        result[0]=1;result[1]=order->target;result[2]=order->step;
        result[3]=order->bonus;result[4]=order->turns;result[5]=order->defense;
    }
    const auto guard=garrisons.find(army);
    if(guard!=garrisons.end()) {
        const auto &order=guard->second;
        result[6]=GarrisonReserved(army);result[7]=order.target;result[8]=order.step;
        result[9]=order.bonus;result[10]=order.turns;result[11]=order.defense;
    }
    return result;
}
bool OperationAssigned(CArmy *army) {
    // Campaign move reuse compares this current allocation on every query.
    if(!army||army->country!=planningCountry)return false;
    const auto order=ReadOperationOrder(army);
    if(!order)return false;
    if(order->defense)return GarrisonReserved(army);
    const int sourceId=PlanningArmyArea(army);
    CArea *source=PlanningArea(sourceId);
    if(!source||!army->active||army->movement<=0)return false;
    const int index=source->GetArmyIdx(army);
    if(order->step>=0&&order->step!=sourceId&&PlanningCanMove(sourceId,order->step,index))return true;
    PlanningArea(order->target);WatchPlanningRules();
    // A completed, blocked or next-turn order does not spend remaining movement.
    return g_Scene.CheckAttackable(sourceId,order->target,index);
}
void CommitOperationAction(CArmy *army, int target, bool attack) {
    const auto order = ReadOperationOrder(army);
    if (!order || target != (attack ? order->target : order->step)) return;
    AssignArmyObjective(army, order->target, 2);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"ArmyMovementProfile ReadArmyMovementProfile(CArmy *army,int id) {
    ArmyMovementProfile result;
    CArea *area=g_Scene.GetArea(id);
    result.source=id;result.owner=area->country;result.country=army->country;result.ability=army->basicAbilities;
    result.values={{army->hp,army->maxHp,army->movement,army->cards,army->level,army->exp,army->morale,army->moraleUpTurn,
                   result.ability?result.ability->movement:0}};
    result.direction=army->direction;result.enabled=area->info.enable;result.sea=area->info.sea;result.active=army->active;
    result.navy=army->IsNavy();result.transport=army->IsTransport();
    result.sailor=result.ability&&result.ability->CanSailWithoutTransport();
    result.crossCountry=result.ability&&result.ability->crossCountry;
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
};
struct ProjectionWatch { int key=-1; ProjectionProfile value; };
ProjectionProfile ReadProjectionProfile(int id) {
    ProjectionProfile result;CArea *area=g_Scene.GetArea(id);
    if(!area)return result;
    result.owner=area->country;result.occupied=area->armyCount>0;
    result.occupant=result.occupied?ResolveDiplomaticAreaTarget(area):nullptr;
    result.enabled=area->info.enable;result.sea=area->info.sea;
    result.vacatable=!area->armyDrafting&&!area->armyMovingIn&&!area->armyMovingToFront&&GetAreaUnitCapacity(id)>0;
    result.attackBonus=GetAreaAttackBonus(area);
    return result;
}
TransitProfile ReadTransitProfile(int id, CCountry *country) {
    TransitProfile result;
    CArea *area = g_Scene.GetArea(id);
    if (!area) return result;
    result.owner = area->country; result.enabled = area->info.enable; result.sea = area->info.sea;
    CCountry *occupant = area->armyCount > 0 ? ResolveDiplomaticAreaTarget(area) : nullptr;
    result.occupant = occupant == country ? nullptr : occupant;
    result.foreignOccupied = area->country != country && area->armyCount > 0;
    result.landSpace = AreaCanAcceptArmyKind(area, false);
    result.navySpace = AreaCanAcceptArmyKind(area, true);
    return result;
}
std::array<int,13> ReadCountryRules(CCountry *owner) {
    std::array<int,13> values{{owner->GetCommanderLevel(),owner->tech,owner->commanderAlive}};
    for(int medal=0;medal<6;++medal)values[medal+3]=owner->GetWarMedalLevel(static_cast<WARMEDAL_ID>(medal));
    values[9]=owner->alliance;values[10]=owner->ai;values[11]=IsDiplomacyAiControlled(owner);
    // Peace-time AI eligibility changes when the last living war opponent falls,
    // rather than after every ordinary territory or army change.
    values[12]=IsDiplomacyEnabled()&&!owner->defeated&&!owner->IsConquested();
    return values;
}
struct State {
    std::uint64_t epoch = 1, clock = 0;
    std::uint64_t strategicRevision = 0;
    bool reindex = true;
    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    std::vector<std::pair<std::string,int>> resources;
    CCountry *country = nullptr;
    std::vector<std::vector<std::pair<PlanningDependency *,std::size_t>>> observers;
    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
    std::map<CCountry *, std::vector<TransitWatch>> transit;
    std::unordered_map<CArmy *,ArmyMovementWatch> armyMovement;
    std::vector<ProjectionWatch> projections;
    std::vector<int> pressureKeys;
    int nextTransitKey = 0;
    std::vector<std::pair<CCountry *,std::array<int,13>>> countryRules;
    std::set<int> pending;
    std::vector<int> changed;
    std::vector<CArmy *> changedArmies;
    std::vector<PlanningChangeSet *> changeSets;
    std::map<CArmy *, int> armies;
    // Preserve the ordered roster for planning ties; use a separate lookup index.
    std::unordered_map<CArmy *, int> armyLocations;
    std::unordered_map<int,int> areaArmyCounts;
    std::vector<int> occupiedAreas;
    bool occupiedDirty=true;
    unsigned occupiedEdits=0;
    std::vector<std::vector<CArmy *>> stationed;
    MapAreaSpatialIndex spatial;
    bool spatialReady = false;
    std::map<std::pair<int,float>,std::vector<int>> radiusAreas;
    std::map<std::tuple<int,int,int>,std::vector<int>> graphRanges;
    size_t radiusCells = 0, rangeCells = 0;
};
__attribute__((noinline,cold))
State *CreatePlanningState() { return new State(); }
__attribute__((always_inline))
inline State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = CreatePlanningState();
    return *state;
}
thread_local PlanningReadScope *reading = nullptr;
struct Reach {
    PlanningDependency dependency;
    std::vector<std::pair<int, int>> moves;
    int source = -1, movement = -1;
    std::uint64_t used = 0;
};
std::map<CArmy *, Reach> reachCache;
std::size_t reachCells = 0;
struct Route {
    PlanningDependency dependency;
    std::vector<RouteNode> nodes;
    int source = -1, movement = -1, budget = -1;
    std::list<CArmy *>::iterator age;
};
std::map<CArmy *, Route> routes;
std::list<CArmy *> routeAges;
std::size_t routeCells = 0;
void ClearRoutes() { routes.clear(); routeAges.clear(); routeCells = 0; }

void UpdateOccupiedArea(int area,bool occupied) {
    auto &state=Cache();
    if(state.occupiedDirty)return;
    // Large batches sort once on read instead of repeatedly shifting the list.
    if(++state.occupiedEdits>=64) { state.occupiedDirty=true;return; }
    auto position=std::lower_bound(state.occupiedAreas.begin(),state.occupiedAreas.end(),area);
    if(occupied)state.occupiedAreas.insert(position,area);
    else state.occupiedAreas.erase(position);
}
void AddIndexedArea(int area) {
    auto &state=Cache();
    if(state.areaArmyCounts[area]++==0)UpdateOccupiedArea(area,true);
}
void RemoveIndexedArea(int area) {
    auto &state=Cache();
    if(--state.areaArmyCounts.at(area)==0) {
        state.areaArmyCounts.erase(area);
        UpdateOccupiedArea(area,false);
    }
}
void EraseArmyIndex(std::map<CArmy *,int>::iterator entry) {
    auto &state=Cache();
    RemoveIndexedArea(entry->second);
    state.armyLocations.erase(entry->first);state.armies.erase(entry);
}
void SetArmyIndex(CArmy *army,int area) {
    auto &state=Cache();
    auto found=state.armies.find(army);
    if(found==state.armies.end()) {
        AddIndexedArea(area);state.armies.emplace(army,area);
    } else if(found->second!=area) {
        RemoveIndexedArea(found->second);AddIndexedArea(area);found->second=area;
    }
    state.armyLocations[army]=area;
}
const std::vector<int> &OccupiedAreas() {
    auto &state=Cache();
    if(state.occupiedDirty) {
        state.occupiedAreas.clear();state.occupiedAreas.reserve(state.areaArmyCounts.size());
        for(const auto &entry:state.areaArmyCounts)state.occupiedAreas.push_back(entry.first);
        std::sort(state.occupiedAreas.begin(),state.occupiedAreas.end());state.occupiedDirty=false;
    }
    state.occupiedEdits=0;return state.occupiedAreas;
}
void ClearArmyIndex() {
    auto &state=Cache();
    state.armies.clear();state.armyLocations.clear();state.areaArmyCounts.clear();
    state.occupiedAreas.clear();state.occupiedDirty=true;state.occupiedEdits=0;
}

void IndexArea(int id,std::set<CArmy *> *changed=nullptr) {
    auto &state = Cache();
    if (id < 0 || id >= state.count) return;
    for (CArmy *army : state.stationed[id]) {
        if(changed)changed->insert(army);
        auto found = state.armies.find(army);
        if (found != state.armies.end() && found->second == id) {
            EraseArmyIndex(found);
        }
    }
    state.stationed[id].clear();
    CArea *area = g_Scene.GetArea(id);
    if (!area || !area->info.enable) return;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (!army || army->hp <= 0) continue;
        if(changed)changed->insert(army);
        SetArmyIndex(army,id);
        state.stationed[id].push_back(army);
    }
}
}

size_t PlanningKeySlot(int key) {
    return key >= 0 ? static_cast<size_t>(key)*2 : static_cast<size_t>(-static_cast<std::int64_t>(key))*2-1;
}
static std::atomic<unsigned int> activePlanningReaders{0};
// Old Android Clang speculates the emulated TLS lookup across the idle branch
// when this accessor is inlined. Keep the lookup behind the conditional call.
__attribute__((noinline))
static PlanningReadScope *ThreadPlanningReader() { return reading; }
PlanningReadScope *CurrentPlanningReader() {
    // Most score lookups consume a cache without recording another dependency.
    // Keep TLS isolation; avoid Android's emulated TLS call only with no readers.
    if(activePlanningReaders.load(std::memory_order_relaxed)==0)return nullptr;
    return ThreadPlanningReader();
}
void WatchPlanningKey(int key) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->Watch(key);
}
void PlanningReadScope::Watch(int key) {
    // The value is still computed, but an invalid result cannot reuse these reads.
    if(!dependency.valid)return;
    auto &state = Cache();
    const size_t slot = PlanningKeySlot(key);
    // New keys commonly arrive consecutively; spare slots remain unobserved.
    if (state.lastRead.size() <= slot) state.lastRead.resize(slot+1024,0);
    if (state.lastRead[slot] == readId) return;
    if (previous) priorStamps->emplace_back(slot,state.lastRead[slot]);
    state.lastRead[slot] = readId;
    // Repeated searches often read the same prefix. Keep its reciprocal slots;
    // an unread suffix is inactive until this scope observes it again.
    if (dependency.keysRead < dependency.keys.size() && dependency.keys[dependency.keysRead].first == key) {
        ++dependency.keysRead; return;
    }
    dependency.TrimKeys(dependency.keysRead);
    if (state.observers.size() <= slot) state.observers.resize(slot+1024);
    auto &observers=state.observers[slot];
    observers.emplace_back(&dependency,dependency.keys.size());
    dependency.keys.emplace_back(key,observers.size()-1);
    ++dependency.keysRead;
}
void PlanningDependency::Invalidate() {
    if (!valid) return;
    valid = false;
    if(invalidated)invalidated(invalidationContext);
    for (const auto &parent : parents) parent.first->Invalidate();
}
void PlanningDependency::AttachToReader() const {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (!reader || &reader->dependency == this || !reader->dependency.valid) return;
    auto child = const_cast<PlanningDependency *>(this);
    auto parent = &reader->dependency;
    // Reciprocal slots avoid allocating hash nodes for every derived read.
    // Nested readers may add another edge; each edge has its own removal slot.
    if (child->readerStamp != reader->readId) {
        child->readerStamp = reader->readId;
        parent->children.emplace_back(child,child->parents.size());
        child->parents.emplace_back(parent,parent->children.size()-1);
    }
    if (!valid || epoch != Cache().epoch) parent->Invalidate();
}
void InvalidatePlanningKey(int key) {
    auto &observers = Cache().observers;
    const size_t slot = PlanningKeySlot(key);
    if (slot < observers.size()) for (const auto &observer : observers[slot])
        if(observer.second < observer.first->keysRead)observer.first->Invalidate();
}
PlanningDependency::~PlanningDependency() { Clear(); }
void PlanningDependency::BeginRead() {
    Invalidate();
    for (const auto &parent : parents) {
        auto &row=parent.first->children;
        const auto moved=row.back();row[parent.second]=moved;
        moved.first->parents[moved.second].second=parent.second;row.pop_back();
    }
    for (const auto &child : children) {
        auto &row=child.first->parents;
        const auto moved=row.back();row[child.second]=moved;
        moved.first->children[moved.second].second=child.second;row.pop_back();
    }
    parents.clear(); children.clear();
    readerStamp=0;
    if(epoch!=Cache().epoch)TrimKeys(0);
    keysRead=0;
}
void PlanningDependency::TrimKeys(std::size_t keep) {
    auto &observers = Cache().observers;
    for (std::size_t i=keep;i<keys.size();++i) {
        const auto &key=keys[i];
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
    keys.resize(keep);
}
void PlanningDependency::Clear() {
    BeginRead();TrimKeys(0);valid=false;
}
bool PlanningDependency::Valid() const {
    if (!valid || epoch != Cache().epoch) return false;
    AttachToReader();
    return true;
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value) : dependency(value), previous(reading) {
    static thread_local std::vector<std::pair<std::size_t,std::uint64_t>> stamps;
    priorStamps=&stamps;priorStampBegin=stamps.size();
    activePlanningReaders.fetch_add(1,std::memory_order_relaxed);
    auto &state = Cache();
    readId = ++state.readClock;
    if (!readId) { std::fill(state.lastRead.begin(),state.lastRead.end(),0); readId=++state.readClock; }
    dependency.BeginRead(); dependency.epoch = Cache().epoch; dependency.valid = true;
    dependency.AttachToReader(); reading = this;
}
PlanningReadScope::~PlanningReadScope() {
    dependency.TrimKeys(dependency.keysRead);
    // Restore the enclosing reader's stamps so its next read still deduplicates
    // in O(1), without searching other units or allocating a set node per cell.
    auto &stamps = Cache().lastRead;
    for (std::size_t i=priorStampBegin;i<priorStamps->size();++i) {
        const auto &entry=(*priorStamps)[i];stamps[entry.first]=entry.second;
    }
    priorStamps->resize(priorStampBegin);
    // Nested scopes reuse one thread-local stack; release unusually large scratch
    // storage only when the outermost reader has finished restoring every stamp.
    if(!previous&&priorStamps->capacity()>65536)std::vector<std::pair<std::size_t,std::uint64_t>>().swap(*priorStamps);
    reading = previous;
    activePlanningReaders.fetch_sub(1,std::memory_order_relaxed);
}

std::uint64_t PlanningEpoch() { return Cache().epoch; }
std::uint64_t PlanningStrategicRevision() { return Cache().strategicRevision; }
void WatchPlanningMovement(int area) { if (area >= 0) WatchPlanningKey(area * 3); }
void WatchPlanningArmyMovement(int area,int armyIndex) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchArmyMovement(area,armyIndex);
}
void PlanningReadScope::WatchArmyMovement(int area,int armyIndex) {
    if(area==movementArea&&armyIndex==movementIndex)return;
    auto &state=Cache();
    CArea *source=g_Scene.GetArea(area);
    CArmy *army=source&&armyIndex>=0&&armyIndex<source->armyCount?source->GetArmy(armyIndex):nullptr;
    if(!army||state.reindex||!state.pending.empty()) { WatchPlanningMovement(area);return; }
    auto &watch=state.armyMovement[army];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadArmyMovementProfile(army,area);}
    Watch(watch.key);WatchRules();
    movementArea=area;movementIndex=armyIndex;
}
void WatchPlanningTransit(int area, CCountry *country) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (reader) reader->WatchTransit(area,country);
}
void PlanningReadScope::WatchTransit(int area, CCountry *country) {
    if (area < 0) return;
    auto &state = Cache();
    if (area >= state.count) return;
    // The fixed-size row survives map insertions. Every clear/count change advances
    // the epoch, so a nested state reset cannot leave this reader with a stale row.
    if(!transitRows||transitCountry!=country||transitEpoch!=state.epoch) {
        auto &rows=state.transit[country];
        if(rows.empty())rows.resize(state.count);
        transitRows=rows.data();transitCountry=country;transitEpoch=state.epoch;
    }
    auto &watch=static_cast<TransitWatch *>(transitRows)[area];
    if (watch.key < 0) {
        watch.key = state.count * 3 + state.nextTransitKey++;
        watch.value = ReadTransitProfile(area, country);
    }
    Watch(watch.key); WatchRules();
}
void WatchPlanningThreat(int area) { if (area >= 0) WatchPlanningKey(area * 3 + 2); }
void WatchPlanningPressure(int area) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||area<0)return;
    auto &state=Cache();if(area>=state.count)return;
    if(state.pressureKeys.empty())state.pressureKeys.assign(state.count,-1);
    int &key=state.pressureKeys[area];
    if(key<0)key=state.count*3+state.nextTransitKey++;
    reader->Watch(key);
}
void WatchPlanningProjection(int area) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||area<0)return;
    auto &state=Cache();if(area>=state.count)return;
    if(state.projections.empty())state.projections.resize(state.count);
    auto &watch=state.projections[area];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadProjectionProfile(area);}
    reader->Watch(watch.key);reader->WatchRules();
}
void PlanningContactsChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(area * 3 + 2); }
}
void PlanningThreatChanged(int area) {
    PlanningContactsChanged(area);
    const auto &keys=Cache().pressureKeys;
    if(area>=0&&static_cast<size_t>(area)<keys.size()&&keys[area]>=0)InvalidatePlanningKey(keys[area]);
}
void WatchPlanningGoals() { WatchPlanningKey(-1); }
void WatchPlanningBudget() { WatchPlanningKey(-2); }
CArea *PlanningArea(int id) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    // Every area mutation notifies this key, including movement changes. The
    // movement-only key is needed only by consumers which ignore other changes.
    if (reader && id >= 0) reader->Watch(id * 3 + 1);
    return g_Scene.GetArea(id);
}
PlanningChangeSet::PlanningChangeSet() { Cache().changeSets.push_back(this); }
PlanningChangeSet::~PlanningChangeSet() {
    auto &sets=Cache().changeSets;
    sets.erase(std::remove(sets.begin(),sets.end(),this),sets.end());
}
void PlanningAreaChanged(int area, bool movement) {
    if (area < 0) return;
    auto &state = Cache();
    if (state.reindex) return;
    state.pending.insert(area);
    for(auto changes:state.changeSets)changes->areas.insert(area);
    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningRulesChanged() { InvalidatePlanningKey(-3); }
void WatchPlanningRules() {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchRules();
}
void WatchPlanningObjective(int area) { if (area >= 0) WatchPlanningKey(-4 - area * 3); }
void PlanningObjectiveChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-4 - area * 3); }
}
void WatchPlanningDefense(int area) { if (area >= 0) WatchPlanningKey(-5 - area * 3); }
void PlanningDefenseChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-5 - area * 3); }
}
void WatchPlanningInitialDefense(int area) { if (area >= 0) WatchPlanningKey(-6 - area * 3); }
void PlanningInitialDefenseChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-6 - area * 3); }
}
void PlanningTerritoryChanged() { InvalidatePlanningKey(-1); }
void PlanningGoalsChanged() { PlanningTerritoryChanged(); PlanningRulesChanged(); }
int PlanningArmyArea(CArmy *army) {
    const auto &locations=Cache().armyLocations;
    auto found = locations.find(army);
    return found == locations.end() ? -1 : found->second;
}
void PlanningArmyChanged(CArmy *army) { PlanningAreaChanged(PlanningArmyArea(army), false); }
void PlanningArmyPlaced(CArmy *army, int area) {
    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningTerritoryChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) SetArmyIndex(army,area);
    PlanningAreaChanged(area);
}
void PlanningArmyRemoved(CArmy *army) {
    PlanningAreaChanged(PlanningArmyArea(army));
    const auto movement=Cache().armyMovement.find(army);
    if(movement!=Cache().armyMovement.end()) {
        InvalidatePlanningKey(movement->second.key);Cache().armyMovement.erase(movement);
    }
    const auto indexed=Cache().armies.find(army);
    if(indexed!=Cache().armies.end())EraseArmyIndex(indexed);
    else Cache().armyLocations.erase(army);
    auto reach = reachCache.find(army);
    if (reach != reachCache.end()) { reachCells -= reach->second.moves.size(); reachCache.erase(reach); }
    auto route = routes.find(army);
    if (route != routes.end()) {
        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
    }
    PlanningTerritoryChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; state.reindex = true; state.spatialReady = false;
    state.radiusAreas.clear(); state.graphRanges.clear(); state.radiusCells=state.rangeCells=0;
    state.observers.clear(); state.pending.clear(); state.changed.clear(); state.changedArmies.clear();
    state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
    state.armyMovement.clear();
    reachCache.clear(); reachCells = 0;
    ClearRoutes();
}
void ResetPlanningState() {
    InvalidatePlanningState();
    auto &state = Cache();
    state.country = nullptr; state.count = -1; state.round = -1;
    ClearArmyIndex(); state.stationed.clear();
}
void BeginPlanningState(CCountry *country) {
    MAP_TIMING_SCOPE("ai-delta");
    auto &state = Cache();
    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
    // National abilities can change after combat or cards. Compare the actual
    // inputs instead of discarding every unit's routes after every such action.
    std::vector<std::pair<CCountry *,std::array<int,13>>> rules;
    rules.reserve(g_GameManager.allCountry.size());
    for (CCountry *owner : g_GameManager.allCountry) {
        rules.emplace_back(owner,ReadCountryRules(owner));
    }
    if (rules != state.countryRules) { InvalidatePlanningState(); state.countryRules=std::move(rules); }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
        state.armyMovement.clear();
        reachCache.clear(); reachCells = 0;
        ClearRoutes();
    }
    state.country = country; state.round = round; state.diplomacy = diplomacy; state.count = count;
    if (state.reindex) {
        ClearArmyIndex(); state.stationed.assign(count, {});
        for (int id = 0; id < count; ++id) IndexArea(id);
        state.reindex = false;
    }
    state.changed.assign(state.pending.begin(), state.pending.end());
    std::set<CArmy *> changedArmies;
    for (int id : state.changed) {
        IndexArea(id,&changedArmies);
        if(!state.projections.empty()&&state.projections[id].key>=0) {
            auto &watch=state.projections[id];const auto value=ReadProjectionProfile(id);
            if(!(watch.value==value)){watch.value=value;InvalidatePlanningKey(watch.key);}
        }
        for (auto &entry : state.transit) {
            auto &watch = entry.second[id];
            if (watch.key < 0) continue;
            const auto value = ReadTransitProfile(id, entry.first);
            if (!(watch.value == value)) {
                watch.value = value; InvalidatePlanningKey(watch.key);
            }
        }
    }
    // Resolve the new live index first: removed units must never be dereferenced.
    // Changing a different member of a stack does not change this unit's route.
    for(CArmy *army:changedArmies) {
        const auto watched=state.armyMovement.find(army);
        if(watched==state.armyMovement.end())continue;
        const auto live=state.armies.find(army);
        if(live==state.armies.end()) {
            InvalidatePlanningKey(watched->second.key);state.armyMovement.erase(watched);continue;
        }
        const auto value=ReadArmyMovementProfile(army,live->second);
        if(!(watched->second.value==value)) { watched->second.value=value;InvalidatePlanningKey(watched->second.key); }
    }
    state.pending.clear();
    state.changedArmies.assign(changedArmies.begin(),changedArmies.end());
    std::vector<std::pair<std::string,int>> resources;
    if(country)for(const auto &resource:Gameplay::config.resources)
        resources.emplace_back(resource.id,GameplayResourceStock(country,resource.id));
    if (country && (state.money != country->money || state.industry != country->industry || state.tech != country->tech || state.resources != resources)) {
        InvalidatePlanningKey(-2);
        if (state.tech != country->tech) { ++state.epoch; reachCache.clear(); reachCells = 0; }
        state.money = country->money; state.industry = country->industry; state.tech = country->tech;
        state.resources = std::move(resources);
    }
}
const std::vector<int> &PlanningChangedAreas() { return Cache().changed; }
const std::vector<CArmy *> &PlanningChangedArmies() { return Cache().changedArmies; }
const std::map<CArmy *, int> &PlanningArmies() { return Cache().armies; }
const std::vector<int> &PlanningOccupiedAreas() { return OccupiedAreas(); }
"############], after: r############"ArmyMovementProfile ReadArmyMovementProfile(CArmy *army,int id) {
    ArmyMovementProfile result;
    CArea *area=g_Scene.GetArea(id);
    result.source=id;result.owner=area->country;result.country=army->country;result.ability=army->basicAbilities;
    result.values={{army->hp,army->maxHp,army->movement,army->cards,army->level,army->exp,army->morale,army->moraleUpTurn,
                   result.ability?result.ability->movement:0}};
    result.direction=army->direction;result.enabled=area->info.enable;result.sea=area->info.sea;result.active=army->active;
    result.navy=army->IsNavy();result.transport=army->IsTransport();
    result.sailor=result.ability&&result.ability->CanSailWithoutTransport();
    result.crossCountry=result.ability&&result.ability->crossCountry;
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
};
struct ProjectionWatch { int key=-1; ProjectionProfile value; };
ProjectionProfile ReadProjectionProfile(int id) {
    ProjectionProfile result;CArea *area=g_Scene.GetArea(id);
    if(!area)return result;
    result.owner=area->country;result.occupied=area->armyCount>0;
    result.occupant=result.occupied?ResolveDiplomaticAreaTarget(area):nullptr;
    result.enabled=area->info.enable;result.sea=area->info.sea;
    result.vacatable=!area->armyDrafting&&!area->armyMovingIn&&!area->armyMovingToFront&&GetAreaUnitCapacity(id)>0;
    result.attackBonus=GetAreaAttackBonus(area);
    return result;
}
TransitProfile ReadTransitProfile(int id, CCountry *country) {
    TransitProfile result;
    CArea *area = g_Scene.GetArea(id);
    if (!area) return result;
    result.owner = area->country; result.enabled = area->info.enable; result.sea = area->info.sea;
    CCountry *occupant = area->armyCount > 0 ? ResolveDiplomaticAreaTarget(area) : nullptr;
    result.occupant = occupant == country ? nullptr : occupant;
    result.foreignOccupied = area->country != country && area->armyCount > 0;
    result.landSpace = AreaCanAcceptArmyKind(area, false);
    result.navySpace = AreaCanAcceptArmyKind(area, true);
    return result;
}
std::array<int,13> ReadCountryRules(CCountry *owner) {
    std::array<int,13> values{{owner->GetCommanderLevel(),owner->tech,owner->commanderAlive}};
    for(int medal=0;medal<6;++medal)values[medal+3]=owner->GetWarMedalLevel(static_cast<WARMEDAL_ID>(medal));
    values[9]=owner->alliance;values[10]=owner->ai;values[11]=IsDiplomacyAiControlled(owner);
    // Defeated countries never act, even when diplomacy is disabled. Preserve
    // the existing diplomacy-only territory scan instead of adding it per army.
    values[12]=!owner->defeated&&(!IsDiplomacyEnabled()||!owner->IsConquested());
    return values;
}
struct State {
    std::uint64_t epoch = 1, clock = 0;
    std::uint64_t strategicRevision = 0;
    bool reindex = true;
    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    std::vector<std::pair<std::string,int>> resources;
    CCountry *country = nullptr;
    std::vector<std::vector<std::pair<PlanningDependency *,std::size_t>>> observers;
    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
    std::map<CCountry *, std::vector<TransitWatch>> transit;
    std::unordered_map<CArmy *,ArmyMovementWatch> armyMovement;
    std::vector<ProjectionWatch> projections;
    std::vector<int> pressureKeys;
    int nextTransitKey = 0;
    std::vector<std::pair<CCountry *,std::array<int,13>>> countryRules;
    std::set<int> pending;
    std::vector<int> changed;
    std::vector<CArmy *> changedArmies;
    std::vector<PlanningChangeSet *> changeSets;
    std::map<CArmy *, int> armies;
    // Preserve the ordered roster for planning ties; use a separate lookup index.
    std::unordered_map<CArmy *, int> armyLocations;
    std::unordered_map<int,int> areaArmyCounts;
    std::vector<int> occupiedAreas;
    bool occupiedDirty=true;
    unsigned occupiedEdits=0;
    std::vector<std::vector<CArmy *>> stationed;
    MapAreaSpatialIndex spatial;
    bool spatialReady = false;
    std::map<std::pair<int,float>,std::vector<int>> radiusAreas;
    std::map<std::tuple<int,int,int>,std::vector<int>> graphRanges;
    size_t radiusCells = 0, rangeCells = 0;
};
__attribute__((noinline,cold))
State *CreatePlanningState() { return new State(); }
__attribute__((always_inline))
inline State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = CreatePlanningState();
    return *state;
}
thread_local PlanningReadScope *reading = nullptr;
struct Reach {
    PlanningDependency dependency;
    std::vector<std::pair<int, int>> moves;
    int source = -1, movement = -1;
    std::uint64_t used = 0;
};
std::map<CArmy *, Reach> reachCache;
std::size_t reachCells = 0;
struct Route {
    PlanningDependency dependency;
    std::vector<RouteNode> nodes;
    int source = -1, movement = -1, budget = -1;
    std::list<CArmy *>::iterator age;
};
std::map<CArmy *, Route> routes;
std::list<CArmy *> routeAges;
std::size_t routeCells = 0;
void ClearRoutes() { routes.clear(); routeAges.clear(); routeCells = 0; }

void UpdateOccupiedArea(int area,bool occupied) {
    auto &state=Cache();
    if(state.occupiedDirty)return;
    // Large batches sort once on read instead of repeatedly shifting the list.
    if(++state.occupiedEdits>=64) { state.occupiedDirty=true;return; }
    auto position=std::lower_bound(state.occupiedAreas.begin(),state.occupiedAreas.end(),area);
    if(occupied)state.occupiedAreas.insert(position,area);
    else state.occupiedAreas.erase(position);
}
void AddIndexedArea(int area) {
    auto &state=Cache();
    if(state.areaArmyCounts[area]++==0)UpdateOccupiedArea(area,true);
}
void RemoveIndexedArea(int area) {
    auto &state=Cache();
    if(--state.areaArmyCounts.at(area)==0) {
        state.areaArmyCounts.erase(area);
        UpdateOccupiedArea(area,false);
    }
}
void EraseArmyIndex(std::map<CArmy *,int>::iterator entry) {
    auto &state=Cache();
    RemoveIndexedArea(entry->second);
    state.armyLocations.erase(entry->first);state.armies.erase(entry);
}
void SetArmyIndex(CArmy *army,int area) {
    auto &state=Cache();
    auto found=state.armies.find(army);
    if(found==state.armies.end()) {
        AddIndexedArea(area);state.armies.emplace(army,area);
    } else if(found->second!=area) {
        RemoveIndexedArea(found->second);AddIndexedArea(area);found->second=area;
    }
    state.armyLocations[army]=area;
}
const std::vector<int> &OccupiedAreas() {
    auto &state=Cache();
    if(state.occupiedDirty) {
        state.occupiedAreas.clear();state.occupiedAreas.reserve(state.areaArmyCounts.size());
        for(const auto &entry:state.areaArmyCounts)state.occupiedAreas.push_back(entry.first);
        std::sort(state.occupiedAreas.begin(),state.occupiedAreas.end());state.occupiedDirty=false;
    }
    state.occupiedEdits=0;return state.occupiedAreas;
}
void ClearArmyIndex() {
    auto &state=Cache();
    state.armies.clear();state.armyLocations.clear();state.areaArmyCounts.clear();
    state.occupiedAreas.clear();state.occupiedDirty=true;state.occupiedEdits=0;
}

void IndexArea(int id,std::set<CArmy *> *changed=nullptr) {
    auto &state = Cache();
    if (id < 0 || id >= state.count) return;
    for (CArmy *army : state.stationed[id]) {
        if(changed)changed->insert(army);
        auto found = state.armies.find(army);
        if (found != state.armies.end() && found->second == id) {
            EraseArmyIndex(found);
        }
    }
    state.stationed[id].clear();
    CArea *area = g_Scene.GetArea(id);
    if (!area || !area->info.enable) return;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (!army || army->hp <= 0) continue;
        if(changed)changed->insert(army);
        SetArmyIndex(army,id);
        state.stationed[id].push_back(army);
    }
}
}

size_t PlanningKeySlot(int key) {
    return key >= 0 ? static_cast<size_t>(key)*2 : static_cast<size_t>(-static_cast<std::int64_t>(key))*2-1;
}
static std::atomic<unsigned int> activePlanningReaders{0};
// Old Android Clang speculates the emulated TLS lookup across the idle branch
// when this accessor is inlined. Keep the lookup behind the conditional call.
__attribute__((noinline))
static PlanningReadScope *ThreadPlanningReader() { return reading; }
PlanningReadScope *CurrentPlanningReader() {
    // Most score lookups consume a cache without recording another dependency.
    // Keep TLS isolation; avoid Android's emulated TLS call only with no readers.
    if(activePlanningReaders.load(std::memory_order_relaxed)==0)return nullptr;
    return ThreadPlanningReader();
}
void WatchPlanningKey(int key) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->Watch(key);
}
void PlanningReadScope::Watch(int key) {
    // The value is still computed, but an invalid result cannot reuse these reads.
    if(!dependency.valid)return;
    auto &state = Cache();
    const size_t slot = PlanningKeySlot(key);
    // New keys commonly arrive consecutively; spare slots remain unobserved.
    if (state.lastRead.size() <= slot) state.lastRead.resize(slot+1024,0);
    if (state.lastRead[slot] == readId) return;
    if (previous) priorStamps->emplace_back(slot,state.lastRead[slot]);
    state.lastRead[slot] = readId;
    // Repeated searches often read the same prefix. Keep its reciprocal slots;
    // an unread suffix is inactive until this scope observes it again.
    if (dependency.keysRead < dependency.keys.size() && dependency.keys[dependency.keysRead].first == key) {
        ++dependency.keysRead; return;
    }
    dependency.TrimKeys(dependency.keysRead);
    if (state.observers.size() <= slot) state.observers.resize(slot+1024);
    auto &observers=state.observers[slot];
    observers.emplace_back(&dependency,dependency.keys.size());
    dependency.keys.emplace_back(key,observers.size()-1);
    ++dependency.keysRead;
}
void PlanningDependency::Invalidate() {
    if (!valid) return;
    valid = false;
    if(invalidated)invalidated(invalidationContext);
    for (const auto &parent : parents) parent.first->Invalidate();
}
void PlanningDependency::AttachToReader() const {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (!reader || &reader->dependency == this || !reader->dependency.valid) return;
    auto child = const_cast<PlanningDependency *>(this);
    auto parent = &reader->dependency;
    // Reciprocal slots avoid allocating hash nodes for every derived read.
    // Nested readers may add another edge; each edge has its own removal slot.
    if (child->readerStamp != reader->readId) {
        child->readerStamp = reader->readId;
        parent->children.emplace_back(child,child->parents.size());
        child->parents.emplace_back(parent,parent->children.size()-1);
    }
    if (!valid || epoch != Cache().epoch) parent->Invalidate();
}
void InvalidatePlanningKey(int key) {
    auto &observers = Cache().observers;
    const size_t slot = PlanningKeySlot(key);
    if (slot < observers.size()) for (const auto &observer : observers[slot])
        if(observer.second < observer.first->keysRead)observer.first->Invalidate();
}
PlanningDependency::~PlanningDependency() { Clear(); }
void PlanningDependency::BeginRead() {
    Invalidate();
    for (const auto &parent : parents) {
        auto &row=parent.first->children;
        const auto moved=row.back();row[parent.second]=moved;
        moved.first->parents[moved.second].second=parent.second;row.pop_back();
    }
    for (const auto &child : children) {
        auto &row=child.first->parents;
        const auto moved=row.back();row[child.second]=moved;
        moved.first->children[moved.second].second=child.second;row.pop_back();
    }
    parents.clear(); children.clear();
    readerStamp=0;
    if(epoch!=Cache().epoch)TrimKeys(0);
    keysRead=0;
}
void PlanningDependency::TrimKeys(std::size_t keep) {
    auto &observers = Cache().observers;
    for (std::size_t i=keep;i<keys.size();++i) {
        const auto &key=keys[i];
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
    keys.resize(keep);
}
void PlanningDependency::Clear() {
    BeginRead();TrimKeys(0);valid=false;
}
bool PlanningDependency::Valid() const {
    if (!valid || epoch != Cache().epoch) return false;
    AttachToReader();
    return true;
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value) : dependency(value), previous(reading) {
    static thread_local std::vector<std::pair<std::size_t,std::uint64_t>> stamps;
    priorStamps=&stamps;priorStampBegin=stamps.size();
    activePlanningReaders.fetch_add(1,std::memory_order_relaxed);
    auto &state = Cache();
    readId = ++state.readClock;
    if (!readId) { std::fill(state.lastRead.begin(),state.lastRead.end(),0); readId=++state.readClock; }
    dependency.BeginRead(); dependency.epoch = Cache().epoch; dependency.valid = true;
    dependency.AttachToReader(); reading = this;
}
PlanningReadScope::~PlanningReadScope() {
    dependency.TrimKeys(dependency.keysRead);
    // Restore the enclosing reader's stamps so its next read still deduplicates
    // in O(1), without searching other units or allocating a set node per cell.
    auto &stamps = Cache().lastRead;
    for (std::size_t i=priorStampBegin;i<priorStamps->size();++i) {
        const auto &entry=(*priorStamps)[i];stamps[entry.first]=entry.second;
    }
    priorStamps->resize(priorStampBegin);
    // Nested scopes reuse one thread-local stack; release unusually large scratch
    // storage only when the outermost reader has finished restoring every stamp.
    if(!previous&&priorStamps->capacity()>65536)std::vector<std::pair<std::size_t,std::uint64_t>>().swap(*priorStamps);
    reading = previous;
    activePlanningReaders.fetch_sub(1,std::memory_order_relaxed);
}

std::uint64_t PlanningEpoch() { return Cache().epoch; }
std::uint64_t PlanningStrategicRevision() { return Cache().strategicRevision; }
void WatchPlanningMovement(int area) { if (area >= 0) WatchPlanningKey(area * 3); }
void WatchPlanningArmyMovement(int area,int armyIndex) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchArmyMovement(area,armyIndex);
}
void PlanningReadScope::WatchArmyMovement(int area,int armyIndex) {
    if(area==movementArea&&armyIndex==movementIndex)return;
    auto &state=Cache();
    CArea *source=g_Scene.GetArea(area);
    CArmy *army=source&&armyIndex>=0&&armyIndex<source->armyCount?source->GetArmy(armyIndex):nullptr;
    if(!army||state.reindex||!state.pending.empty()) { WatchPlanningMovement(area);return; }
    auto &watch=state.armyMovement[army];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadArmyMovementProfile(army,area);}
    Watch(watch.key);WatchRules();
    movementArea=area;movementIndex=armyIndex;
}
void WatchPlanningTransit(int area, CCountry *country) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (reader) reader->WatchTransit(area,country);
}
void PlanningReadScope::WatchTransit(int area, CCountry *country) {
    if (area < 0) return;
    auto &state = Cache();
    if (area >= state.count) return;
    // The fixed-size row survives map insertions. Every clear/count change advances
    // the epoch, so a nested state reset cannot leave this reader with a stale row.
    if(!transitRows||transitCountry!=country||transitEpoch!=state.epoch) {
        auto &rows=state.transit[country];
        if(rows.empty())rows.resize(state.count);
        transitRows=rows.data();transitCountry=country;transitEpoch=state.epoch;
    }
    auto &watch=static_cast<TransitWatch *>(transitRows)[area];
    if (watch.key < 0) {
        watch.key = state.count * 3 + state.nextTransitKey++;
        watch.value = ReadTransitProfile(area, country);
    }
    Watch(watch.key); WatchRules();
}
void WatchPlanningThreat(int area) { if (area >= 0) WatchPlanningKey(area * 3 + 2); }
void WatchPlanningPressure(int area) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||area<0)return;
    auto &state=Cache();if(area>=state.count)return;
    if(state.pressureKeys.empty())state.pressureKeys.assign(state.count,-1);
    int &key=state.pressureKeys[area];
    if(key<0)key=state.count*3+state.nextTransitKey++;
    reader->Watch(key);
}
void WatchPlanningProjection(int area) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||area<0)return;
    auto &state=Cache();if(area>=state.count)return;
    if(state.projections.empty())state.projections.resize(state.count);
    auto &watch=state.projections[area];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadProjectionProfile(area);}
    reader->Watch(watch.key);reader->WatchRules();
}
void PlanningContactsChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(area * 3 + 2); }
}
void PlanningThreatChanged(int area) {
    PlanningContactsChanged(area);
    const auto &keys=Cache().pressureKeys;
    if(area>=0&&static_cast<size_t>(area)<keys.size()&&keys[area]>=0)InvalidatePlanningKey(keys[area]);
}
void WatchPlanningGoals() { WatchPlanningKey(-1); }
void WatchPlanningBudget() { WatchPlanningKey(-2); }
CArea *PlanningArea(int id) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    // Every area mutation notifies this key, including movement changes. The
    // movement-only key is needed only by consumers which ignore other changes.
    if (reader && id >= 0) reader->Watch(id * 3 + 1);
    return g_Scene.GetArea(id);
}
PlanningChangeSet::PlanningChangeSet() { Cache().changeSets.push_back(this); }
PlanningChangeSet::~PlanningChangeSet() {
    auto &sets=Cache().changeSets;
    sets.erase(std::remove(sets.begin(),sets.end(),this),sets.end());
}
void PlanningAreaChanged(int area, bool movement) {
    if (area < 0) return;
    auto &state = Cache();
    if (state.reindex) return;
    state.pending.insert(area);
    for(auto changes:state.changeSets)changes->areas.insert(area);
    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningRulesChanged() { InvalidatePlanningKey(-3); }
void WatchPlanningRules() {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchRules();
}
void WatchPlanningObjective(int area) { if (area >= 0) WatchPlanningKey(-4 - area * 3); }
void PlanningObjectiveChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-4 - area * 3); }
}
void WatchPlanningDefense(int area) { if (area >= 0) WatchPlanningKey(-5 - area * 3); }
void PlanningDefenseChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-5 - area * 3); }
}
void WatchPlanningInitialDefense(int area) { if (area >= 0) WatchPlanningKey(-6 - area * 3); }
void PlanningInitialDefenseChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-6 - area * 3); }
}
void PlanningTerritoryChanged() { InvalidatePlanningKey(-1); }
void PlanningGoalsChanged() { PlanningTerritoryChanged(); PlanningRulesChanged(); }
int PlanningArmyArea(CArmy *army) {
    const auto &locations=Cache().armyLocations;
    auto found = locations.find(army);
    return found == locations.end() ? -1 : found->second;
}
void PlanningArmyChanged(CArmy *army) { PlanningAreaChanged(PlanningArmyArea(army), false); }
void PlanningArmyPlaced(CArmy *army, int area) {
    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningTerritoryChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) SetArmyIndex(army,area);
    PlanningAreaChanged(area);
}
void PlanningArmyRemoved(CArmy *army) {
    PlanningAreaChanged(PlanningArmyArea(army));
    const auto movement=Cache().armyMovement.find(army);
    if(movement!=Cache().armyMovement.end()) {
        InvalidatePlanningKey(movement->second.key);Cache().armyMovement.erase(movement);
    }
    const auto indexed=Cache().armies.find(army);
    if(indexed!=Cache().armies.end())EraseArmyIndex(indexed);
    else Cache().armyLocations.erase(army);
    auto reach = reachCache.find(army);
    if (reach != reachCache.end()) { reachCells -= reach->second.moves.size(); reachCache.erase(reach); }
    auto route = routes.find(army);
    if (route != routes.end()) {
        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
    }
    PlanningTerritoryChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; state.reindex = true; state.spatialReady = false;
    state.radiusAreas.clear(); state.graphRanges.clear(); state.radiusCells=state.rangeCells=0;
    state.observers.clear(); state.pending.clear(); state.changed.clear(); state.changedArmies.clear();
    state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
    state.armyMovement.clear();
    reachCache.clear(); reachCells = 0;
    ClearRoutes();
}
void ResetPlanningState() {
    InvalidatePlanningState();
    auto &state = Cache();
    state.country = nullptr; state.count = -1; state.round = -1;
    ClearArmyIndex(); state.stationed.clear();
}
void BeginPlanningState(CCountry *country) {
    MAP_TIMING_SCOPE("ai-delta");
    auto &state = Cache();
    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
    // National abilities can change after combat or cards. Compare the actual
    // inputs instead of discarding every unit's routes after every such action.
    std::vector<std::pair<CCountry *,std::array<int,13>>> rules;
    rules.reserve(g_GameManager.allCountry.size());
    for (CCountry *owner : g_GameManager.allCountry) {
        rules.emplace_back(owner,ReadCountryRules(owner));
    }
    if (rules != state.countryRules) { InvalidatePlanningState(); state.countryRules=std::move(rules); }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
        state.armyMovement.clear();
        reachCache.clear(); reachCells = 0;
        ClearRoutes();
    }
    state.country = country; state.round = round; state.diplomacy = diplomacy; state.count = count;
    if (state.reindex) {
        ClearArmyIndex(); state.stationed.assign(count, {});
        for (int id = 0; id < count; ++id) IndexArea(id);
        state.reindex = false;
    }
    state.changed.assign(state.pending.begin(), state.pending.end());
    std::set<CArmy *> changedArmies;
    for (int id : state.changed) {
        IndexArea(id,&changedArmies);
        if(!state.projections.empty()&&state.projections[id].key>=0) {
            auto &watch=state.projections[id];const auto value=ReadProjectionProfile(id);
            if(!(watch.value==value)){watch.value=value;InvalidatePlanningKey(watch.key);}
        }
        for (auto &entry : state.transit) {
            auto &watch = entry.second[id];
            if (watch.key < 0) continue;
            const auto value = ReadTransitProfile(id, entry.first);
            if (!(watch.value == value)) {
                watch.value = value; InvalidatePlanningKey(watch.key);
            }
        }
    }
    // Resolve the new live index first: removed units must never be dereferenced.
    // Changing a different member of a stack does not change this unit's route.
    for(CArmy *army:changedArmies) {
        const auto watched=state.armyMovement.find(army);
        if(watched==state.armyMovement.end())continue;
        const auto live=state.armies.find(army);
        if(live==state.armies.end()) {
            InvalidatePlanningKey(watched->second.key);state.armyMovement.erase(watched);continue;
        }
        const auto value=ReadArmyMovementProfile(army,live->second);
        if(!(watched->second.value==value)) { watched->second.value=value;InvalidatePlanningKey(watched->second.key); }
    }
    state.pending.clear();
    state.changedArmies.assign(changedArmies.begin(),changedArmies.end());
    std::vector<std::pair<std::string,int>> resources;
    if(country)for(const auto &resource:Gameplay::config.resources)
        resources.emplace_back(resource.id,GameplayResourceStock(country,resource.id));
    if (country && (state.money != country->money || state.industry != country->industry || state.tech != country->tech || state.resources != resources)) {
        InvalidatePlanningKey(-2);
        if (state.tech != country->tech) { ++state.epoch; reachCache.clear(); reachCells = 0; }
        state.money = country->money; state.industry = country->industry; state.tech = country->tech;
        state.resources = std::move(resources);
    }
}
const std::vector<int> &PlanningChangedAreas() { return Cache().changed; }
const std::vector<CArmy *> &PlanningChangedArmies() { return Cache().changedArmies; }
const std::map<CArmy *, int> &PlanningArmies() { return Cache().armies; }
const std::vector<int> &PlanningOccupiedAreas() { return OccupiedAreas(); }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"std::vector<Threat> threats;
using ContactState = std::tuple<CArmy *,int,int,int,int,bool,bool>;
std::vector<std::vector<ContactState>> threatContacts;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, defenseDeadlines, objectiveValues;
std::vector<int> initialDefenseRequirements, initialDefenseDeadlines;
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::unordered_map<std::string, CArmy *> liveArmies;
std::unordered_map<CArmy *,std::string> liveArmyIdentities;
std::unordered_map<std::string,std::vector<CArmy *>> liveIdentityMembers;

void RefreshLiveIdentity(CArmy *army,bool live) {
    const char *identity=live?GetArmyInstanceId(army):nullptr;
    auto previous=liveArmyIdentities.find(army);
    if(previous!=liveArmyIdentities.end()) {
        if(identity&&previous->second==identity)return;
        auto group=liveIdentityMembers.find(previous->second);
        auto &members=group->second;
        members.erase(std::remove(members.begin(),members.end(),army),members.end());
        if(members.empty()) { liveArmies.erase(previous->second);liveIdentityMembers.erase(group); }
        else liveArmies[previous->second]=members.size()==1?members.front():nullptr;
        liveArmyIdentities.erase(previous);
    }
    if(!identity)return;
    auto &members=liveIdentityMembers[identity];
    members.push_back(army);liveArmyIdentities.emplace(army,identity);
    liveArmies[identity]=members.size()==1?army:nullptr;
}

void RefreshLiveIdentities(bool fresh) {
    if(fresh) {
        liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear();
        for(const auto &entry:PlanningArmies())RefreshLiveIdentity(entry.first,true);
    } else for(CArmy *army:PlanningChangedArmies()) {
        // Removed addresses remain in the delta so their IDs can be removed;
        // consult the live index before reading any unit data.
        RefreshLiveIdentity(army,PlanningArmyArea(army)>=0);
    }
}
"############], after: r############"std::vector<Threat> threats;
using ContactState = std::tuple<CArmy *,int,int,int,int,bool,bool,int,int,int>;
std::vector<std::vector<ContactState>> threatContacts;
std::vector<int> defenseNeeds, defensePriorities, defenseRequirements, defenseDeadlines, objectiveValues;
std::vector<int> initialDefenseRequirements, initialDefenseDeadlines;
std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::unordered_map<std::string, CArmy *> liveArmies;
std::unordered_map<CArmy *,std::string> liveArmyIdentities;
std::unordered_map<std::string,std::vector<CArmy *>> liveIdentityMembers;

void RefreshLiveIdentity(CArmy *army,bool live) {
    const char *identity=live?GetArmyInstanceId(army):nullptr;
    auto previous=liveArmyIdentities.find(army);
    if(previous!=liveArmyIdentities.end()) {
        if(identity&&previous->second==identity)return;
        auto group=liveIdentityMembers.find(previous->second);
        auto &members=group->second;
        members.erase(std::remove(members.begin(),members.end(),army),members.end());
        if(members.empty()) { liveArmies.erase(previous->second);liveIdentityMembers.erase(group); }
        else liveArmies[previous->second]=members.size()==1?members.front():nullptr;
        liveArmyIdentities.erase(previous);
    }
    if(!identity)return;
    auto &members=liveIdentityMembers[identity];
    members.push_back(army);liveArmyIdentities.emplace(army,identity);
    liveArmies[identity]=members.size()==1?army:nullptr;
}

void RefreshLiveIdentities(bool fresh) {
    if(fresh) {
        liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear();
        for(const auto &entry:PlanningArmies())RefreshLiveIdentity(entry.first,true);
    } else for(CArmy *army:PlanningChangedArmies()) {
        // Removed addresses remain in the delta so their IDs can be removed;
        // consult the live index before reading any unit data.
        RefreshLiveIdentity(army,PlanningArmyArea(army)>=0);
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"struct ReachForecast {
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
"############], after: r############"struct ReachForecast {
    PlanningDependency dependency;
    std::vector<ContactState> seeds;
    std::vector<std::pair<int, bool>> targets;
    struct Contact {
        int position, movement, hp; bool occupy, moveOnly;
        int capturePosition = -1, captureMovement = 0, captureHp = 0;
        Contact(int position,int movement,int hp,bool occupy,bool moveOnly)
            :position(position),movement(movement),hp(hp),occupy(occupy),moveOnly(moveOnly){}
    };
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"void ApplyForecast(CArmy *army, ArmyForecast &forecast, ReachForecast &reach) {
    auto &applied=appliedForecasts[army];
    const int layer=ordinaryForecastPass?1:0;
    if(applied.forecast&&applied.forecast!=&forecast)applied.forecast->appliedRevision[layer]=0;
    const int count=g_Scene.GetNumAreas();
    // Both projections are ordered by target. Preserve unchanged contributors
    // and contact rows instead of removing and reinserting the whole footprint.
    size_t next=0;
    for(const auto &part:applied.contributions) {
        while(next<forecast.contributions.size()&&forecast.contributions[next].key<part.key)++next;
        if(next<forecast.contributions.size()&&forecast.contributions[next].key==part.key)continue;
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key%count);
    }
    auto &reached=enemyReach[army];
    reached.clear();
    auto nextContact=reach.contacts.begin();
    for(const auto &part:forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        ContactState contact{army,reach.source,-1,0,0,false,false};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
            contact=ContactState{army,reach.source,value.position,value.movement,value.hp,value.occupy,value.moveOnly};
        }
        ForecastOwner entry{army,part,contact};
        if(owner==owners.end()||owner->army!=army) {
            owners.insert(owner,std::move(entry));changedThreats.insert(part.key%count);
        } else if(owner->contact!=contact||
            std::tie(owner->part.power,owner->part.likely,owner->part.capture)!=
            std::tie(part.power,part.likely,part.capture)) {
            *owner=std::move(entry);changedThreats.insert(part.key%count);
        }
        if(part.key<count)reached.push_back(part.key);
    }
    applied.forecast=&forecast;applied.revision=forecast.revision;applied.contributions=forecast.contributions;
    forecast.appliedRevision[layer]=forecast.revision;
}
"############], after: r############"void ApplyForecast(CArmy *army, ArmyForecast &forecast, ReachForecast &reach) {
    auto &applied=appliedForecasts[army];
    const int layer=ordinaryForecastPass?1:0;
    if(applied.forecast&&applied.forecast!=&forecast)applied.forecast->appliedRevision[layer]=0;
    const int count=g_Scene.GetNumAreas();
    // Both projections are ordered by target. Preserve unchanged contributors
    // and contact rows instead of removing and reinserting the whole footprint.
    size_t next=0;
    for(const auto &part:applied.contributions) {
        while(next<forecast.contributions.size()&&forecast.contributions[next].key<part.key)++next;
        if(next<forecast.contributions.size()&&forecast.contributions[next].key==part.key)continue;
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key%count);
    }
    auto &reached=enemyReach[army];
    reached.clear();
    auto nextContact=reach.contacts.begin();
    for(const auto &part:forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        ContactState contact{army,reach.source,-1,0,0,false,false,-1,0,0};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
            contact=ContactState{army,reach.source,value.position,value.movement,value.hp,value.occupy,value.moveOnly,
                value.capturePosition,value.captureMovement,value.captureHp};
        }
        ForecastOwner entry{army,part,contact};
        if(owner==owners.end()||owner->army!=army) {
            owners.insert(owner,std::move(entry));changedThreats.insert(part.key%count);
        } else if(owner->contact!=contact||
            std::tie(owner->part.power,owner->part.likely,owner->part.capture)!=
            std::tie(part.power,part.likely,part.capture)) {
            *owner=std::move(entry);changedThreats.insert(part.key%count);
        }
        if(part.key<count)reached.push_back(part.key);
    }
    applied.forecast=&forecast;applied.revision=forecast.revision;applied.contributions=forecast.contributions;
    forecast.appliedRevision[layer]=forecast.revision;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    CCountry *owner=army&&army->country?army->country:source->country;
    const int budget=army&&army->basicAbilities?TurnMovement(army,source):0;
    if(!army||!army->basicAbilities||army->hp<=0||budget<=0||
       IsConquestScenarioArmyMovementBlocked(army,source->id)||!owner||
       !CanCountryInitiateAttack(owner,country,IsDiplomacyAiControlled(owner))) {
        // An immobilized or otherwise ineligible enemy must also withdraw its
        // previous cached contribution, not leave a phantom capture threat.
        auto applied=appliedForecasts.find(army);
        if(applied!=appliedForecasts.end()) {
            RemoveForecast(army,applied->second);appliedForecasts.erase(applied);
        }
        auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end())known->second.dependency.Clear();
        auto breached=breachArmyForecasts.find(army);
        if(breached!=breachArmyForecasts.end())breached->second.dependency.Clear();
        return;
    }
    if(!breachSeeds.count(army)) {
        const auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end()&&known->second.appliedRevision[ordinaryForecastPass?1:0]==known->second.revision&&
           known->second.dependency.Valid())return;
    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breachSeeds.count(army)?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = ReachFor(army);
    std::vector<ContactState> seedsState;
    const auto seeds=breachSeeds.find(army);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second)
        seedsState.emplace_back(seed.army,seed.source->id,seed.position->id,seed.movement,seed.hp,seed.occupy,seed.moveOnly);
    const bool reusable=projection.dependency.Valid()&&reach.seeds==seedsState;
    const auto applied=appliedForecasts.find(army);
    if(reusable&&applied!=appliedForecasts.end()&&applied->second.forecast==&projection&&applied->second.revision==projection.revision)return;
    if(reusable) { ApplyForecast(army,projection,reach);return; }
    MAP_TIMING_SCOPE("ai-enemy-projection");
    PlanningReadScope projectRead(projection.dependency);
    ++projection.revision;
    projection.contributions.clear();
    PlanningArea(source->id);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    WatchPlanningArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    struct Scratch {
        std::vector<int> remaining,health,targetIndex,contactIndex;
        std::vector<unsigned int> visited,affected,contactSeen;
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
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0);
        std::fill(scratch.contactSeen.begin(),scratch.contactSeen.end(),0);generation = 1;
    }
    // Contacts are updated in queue order. Index the temporary rows directly,
    // then restore key order once, before any consumer reads the finished reach.
    auto findContact=[&](int key)->const ReachForecast::Contact * {
        return scratch.contactSeen[key]==generation?&reach.contacts[scratch.contactIndex[key]].second:nullptr;
    };
    auto setContact=[&](int key,ReachForecast::Contact contact) {
        if(scratch.contactSeen[key]==generation)reach.contacts[scratch.contactIndex[key]].second=contact;
        else {
            scratch.contactSeen[key]=generation;scratch.contactIndex[key]=static_cast<int>(reach.contacts.size());
            reach.contacts.emplace_back(key,contact);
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
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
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
        if (current != source->id) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0) {
            const int key = (2 + breached) * count + current, restored = TurnMovement(army, position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(army->GetMaxStrength(),projectedHp+CombatRecovery(army));
                pending.emplace(-1, restored, current, breached);
            }
        }
        if (left <= 0) continue;
        ArmyDef *ability = army->basicAbilities;
        auto canOccupyVacated = [&](CArea *target) {
            return target && target->info.enable && ability->canOccupy &&
                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyTerritory(owner,target->country,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()?std::vector<int>{}:PlanningAttackRange(owner,army,position);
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
                        { mark(id, true); setContact(horizon*count+id,{current,left,projectedHp,true,true}); }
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
                entryBudget=std::min(entryBudget,TurnMovement(army,target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= entryCost) {
                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                if(!findContact(key))setContact(key,{current,entryBudget,projectedHp,true,true});
            }
            // Keep the occupation/contact updates above even for a dominated
            // movement route; they are independently used by combat prediction.
            const int key = (horizon * 2 + breached) * count + next;
            if(visited[key]==generation&&remaining[key]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(current,next,entryCost)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    }
    long long totalWeight[2]{};
    std::vector<int> targetWeights(reach.targets.size(),0);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = PlanningArea(id);
        if (area->country == country) {
            int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            if (area->armyCount > 0) {
                CArmy *defender = area->GetArmy(0);
                const auto contact = reach.FindContact(key);
                CArea *position = !contact ? source : g_Scene.GetArea(contact->position);
                const auto battle = ForecastCombat(source, position, army, area, defender, army->hp, defender->hp);
                const long long gain = UnitStrategicValue(defender) * static_cast<long long>(std::min(defender->hp, battle.damage)) / std::max(1, defender->GetMaxStrength());
                const long long loss = UnitStrategicValue(army) * static_cast<long long>(std::min(army->hp, battle.counter)) / std::max(1, army->GetMaxStrength());
                weight += static_cast<int>(std::max(-60LL, std::min(1200LL, (gain - loss) * 3))) + static_cast<int>(battle.killChance * UnitStrategicValue(defender));
            }
            targetWeights[targetIndex] = std::max(20, weight); totalWeight[key / count] += targetWeights[targetIndex];
        }
    }
    const int power = ArmyPower(army);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count, round = key / count;
        int likely = 0;
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight[round] > 0) {
            const int weight = targetWeights[targetIndex];
            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
        }
        projection.contributions.push_back({key, power, likely, entry.second});
    }
    std::sort(projection.contributions.begin(),projection.contributions.end(),
        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
    ApplyForecast(army,projection,reach);
}
"############], after: r############"int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    CCountry *owner=army&&army->country?army->country:source->country;
    const int budget=army&&army->basicAbilities?TurnMovement(army,source):0;
    if(!army||!army->basicAbilities||army->hp<=0||budget<=0||
       IsConquestScenarioArmyMovementBlocked(army,source->id)||!owner||owner->defeated||
       !CanCountryInitiateAttack(owner,country,IsDiplomacyAiControlled(owner))) {
        // An immobilized or otherwise ineligible enemy must also withdraw its
        // previous cached contribution, not leave a phantom capture threat.
        auto applied=appliedForecasts.find(army);
        if(applied!=appliedForecasts.end()) {
            RemoveForecast(army,applied->second);appliedForecasts.erase(applied);
        }
        auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end())known->second.dependency.Clear();
        auto breached=breachArmyForecasts.find(army);
        if(breached!=breachArmyForecasts.end())breached->second.dependency.Clear();
        return;
    }
    if(!breachSeeds.count(army)) {
        const auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end()&&known->second.appliedRevision[ordinaryForecastPass?1:0]==known->second.revision&&
           known->second.dependency.Valid())return;
    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breachSeeds.count(army)?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = ReachFor(army);
    std::vector<ContactState> seedsState;
    const auto seeds=breachSeeds.find(army);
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
    PlanningArea(source->id);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    WatchPlanningArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    struct Scratch {
        std::vector<int> remaining,health,targetIndex,contactIndex;
        std::vector<unsigned int> visited,affected,contactSeen;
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
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0);
        std::fill(scratch.contactSeen.begin(),scratch.contactSeen.end(),0);generation = 1;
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
            contact.captureHp=previous.captureHp;
            previous=contact;
        }
        else {
            scratch.contactSeen[key]=generation;scratch.contactIndex[key]=static_cast<int>(reach.contacts.size());
            reach.contacts.emplace_back(key,contact);
        }
    };
    auto setCapture=[&](int key,int position,int movement,int hp,int cost) {
        if(!findContact(key))setContact(key,{position,movement,hp,true,true});
        auto &contact=reach.contacts[scratch.contactIndex[key]].second;
        const int previousCost=contact.capturePosition<0||army->IsTransport()?1:
            GetArmyTransitionMovementCost(army,contact.capturePosition,key%count);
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
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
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
        if (current != source->id) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0) {
            const int key = (2 + breached) * count + current, restored = TurnMovement(army, position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(army->GetMaxStrength(),projectedHp+CombatRecovery(army));
                pending.emplace(-1, restored, current, breached);
            }
        }
        if (left <= 0) continue;
        ArmyDef *ability = army->basicAbilities;
        auto canOccupyVacated = [&](CArea *target) {
            return target && target->info.enable && ability->canOccupy &&
                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyTerritory(owner,target->country,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()?std::vector<int>{}:PlanningAttackRange(owner,army,position);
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
                entryBudget=std::min(entryBudget,TurnMovement(army,target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= entryCost) {
                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                setCapture(key,current,entryBudget,projectedHp,entryCost);
            }
            // Keep the occupation/contact updates above even for a dominated
            // movement route; they are independently used by combat prediction.
            const int key = (horizon * 2 + breached) * count + next;
            if(visited[key]==generation&&remaining[key]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(current,next,entryCost)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    }
    long long totalWeight[2]{};
    std::vector<int> targetWeights(reach.targets.size(),0);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = PlanningArea(id);
        if (area->country == country) {
            int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            if (area->armyCount > 0) {
                CArmy *defender = area->GetArmy(0);
                const auto contact = reach.FindContact(key);
                CArea *position = !contact ? source : g_Scene.GetArea(contact->position);
                const auto battle = ForecastCombat(source, position, army, area, defender, army->hp, defender->hp);
                const long long gain = UnitStrategicValue(defender) * static_cast<long long>(std::min(defender->hp, battle.damage)) / std::max(1, defender->GetMaxStrength());
                const long long loss = UnitStrategicValue(army) * static_cast<long long>(std::min(army->hp, battle.counter)) / std::max(1, army->GetMaxStrength());
                weight += static_cast<int>(std::max(-60LL, std::min(1200LL, (gain - loss) * 3))) + static_cast<int>(battle.killChance * UnitStrategicValue(defender));
            }
            targetWeights[targetIndex] = std::max(20, weight); totalWeight[key / count] += targetWeights[targetIndex];
        }
    }
    const int power = ArmyPower(army);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count, round = key / count;
        int likely = 0;
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight[round] > 0) {
            const int weight = targetWeights[targetIndex];
            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
        }
        projection.contributions.push_back({key, power, likely, entry.second});
    }
    std::sort(projection.contributions.begin(),projection.contributions.end(),
        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
    ApplyForecast(army,projection,reach);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
                               int removedSource, std::vector<ThreatContact> *breakthrough=nullptr) {
    MAP_TIMING_SCOPE("ai-defense-assault");
    PlanningArea(area->id);
    for (const auto &guard : guards) PlanningArea(PlanningArmyArea(guard.army));
    // Move-in inserts at the front. Later arrivals precede survivors from the
    // earlier wave, while stationary units retain their actual stack order.
    std::reverse(guards.begin(),guards.end());
    std::stable_sort(guards.begin(),guards.end(),[&](const DefenseUnit &a,const DefenseUnit &b){
        if(a.arrival!=b.arrival)return a.arrival>b.arrival;
        const int x=area->GetArmyIdx(a.army),y=area->GetArmyIdx(b.army);
        if((x>=0)!=(y>=0))return x<0;
        return x>=0&&y>=0&&x<y;
    });
    std::vector<int> hp;
    for(const auto &guard:guards)hp.push_back(guard.hp<0?guard.army->hp:guard.hp);
    struct Attacker {
        ThreatContact contact; int hp, movement; bool used=false, withdrawn=false;
        explicit Attacker(const ThreatContact &contact):contact(contact),hp(contact.hp),movement(contact.movement){}
    };
    std::map<CArmy *,Attacker> attackers;
    for(int round=0;round<turns;++round) {
        if(round)for(size_t j=0;j<guards.size();++j)if(hp[j]>0&&guards[j].arrival<round)
            hp[j]=std::min(guards[j].army->GetMaxStrength(),hp[j]+CombatRecovery(guards[j].army));
        auto contacts=EnemyContacts(area->id,round);
        std::vector<CArmy *> order;
        for(const auto &contact:contacts) {
            if(contact.source->id==removedSource)continue;
            PlanningArea(contact.source->id);
            PlanningArea(contact.position->id);
            auto found=attackers.find(contact.army);
            if(found==attackers.end()) {
                Attacker state(contact);
                found=attackers.emplace(contact.army,state).first;
            } else {
                auto &state=found->second;
                if(state.hp<=0||state.withdrawn)continue;
                state.hp=std::min(contact.army->GetMaxStrength(),state.hp+CombatRecovery(contact.army));
                // A unit which fired in wave one cannot also take an independent full-movement route.
                if(state.used)state.movement=TurnMovement(contact.army,state.contact.position);
                else {state.contact=contact;state.movement=contact.movement;state.hp=std::min(state.hp,contact.hp);}
            }
            order.push_back(contact.army);
        }
        auto front=[&](){
            for(size_t j=0;j<guards.size();++j)if(guards[j].arrival<=round&&hp[j]>0)return static_cast<int>(j);
            return -1;
        };
        const int first=front();
        std::map<CArmy *,int> fireOrder;
        for(CArmy *army:order) {
            const auto &state=attackers.at(army);
            if(first>=0&&!state.contact.moveOnly) {
                const auto hit=ForecastCombat(state.contact.source,state.contact.position,army,area,
                    guards[first].army,state.hp,hp[first]);
                fireOrder[army]=hit.damage*100/std::max(1,hit.counter+10);
            }
        }
        std::stable_sort(order.begin(),order.end(),[&](CArmy *a,CArmy *b){
            if(fireOrder[a]!=fireOrder[b])return fireOrder[a]>fireOrder[b];
            const auto &x=attackers.at(a).contact,&y=attackers.at(b).contact;
            return std::make_pair(x.source->id,x.source->GetArmyIdx(a))<std::make_pair(y.source->id,y.source->GetArmyIdx(b));
        });
        long long initial=0;
        for(CArmy *army:order)initial+=ArmyPower(army)*static_cast<long long>(std::max(1,attackers.at(army).movement));
        CArmy *capturer=nullptr;
        std::map<int,int> arrivals;
        for(CArmy *army:order) {
            auto &state=attackers.at(army);const auto &contact=state.contact;
            const bool moving=contact.position!=contact.source;
            if(moving) {
                // A projected captured barrier has lost its old defenders; other
                // staging tiles retain their real occupied slots.
                const int occupied=contact.position->country==planningCountry?0:GetAreaOccupiedUnitCount(contact.position);
                const int free=std::max(0,GetAreaUnitCapacity(contact.position->id)-occupied);
                if(arrivals[contact.position->id]>=free){state.movement=0;continue;}
                ++arrivals[contact.position->id];
            }
            while(state.hp>0&&state.movement>0&&!state.withdrawn&&!contact.moveOnly&&front()>=0) {
                const int j=front();CArmy *defender=guards[j].army;
                const auto hit=ForecastCombat(contact.source,contact.position,army,area,defender,state.hp,hp[j]);
                if(hit.damage<=0)break;
                state.used=true;
                // Use the same damage distribution as offensive planning, but protect against a
                // plausible killing roll instead of requiring the attacker to guarantee its kill.
                const int damage=hit.killChance>=0.25?std::max(hit.damage,hp[j]):hit.damage;
                state.hp=std::max(0,state.hp-hit.counter);
                const auto ability=army->basicAbilities;
                if(ability->stackSplashFalloff>0&&!ability->UsesAirstrikeAttack()) {
                    int rank=0;
                    for(size_t k=j+1;k<guards.size();++k)if(guards[k].arrival<=round&&hp[k]>0) {
                        const float falloff=std::max(0.0f,1.0f-(++rank)/ability->stackSplashFalloff);
                        const float water=GetArmyWaterAttackMultiplier(ability,guards[k].army->basicAbilities,area)/
                            GetArmyWaterAttackMultiplier(ability,defender->basicAbilities,area);
                        const int splash=static_cast<int>(hit.damage*falloff*water);
                        hp[k]=std::max(0,hp[k]-splash);
                        if(splash>0&&CanArmyRetreatFrom(area,guards[k].army))hp[k]=0;
                    }
                }
                hp[j]=std::max(0,hp[j]-damage);
                const bool killed=hp[j]==0;
                if(damage>0&&CanArmyRetreatFrom(area,defender))hp[j]=0;
                state.movement=CombatMovementAfterAttack(army,area,state.movement,killed,front()>=0);
                if(killed&&state.hp>0&&front()<0&&contact.occupy&&!ability->UsesAirstrikeAttack()&&
                    ability->stackSplashFalloff<=0&&contact.position->info.sea==area->info.sea)capturer=army;
                if(hit.counter>0&&CanArmyRetreatFrom(contact.position,army))state.withdrawn=true;
                if(capturer)break;
            }
            if(moving&&(state.hp<=0||state.withdrawn||capturer==army))--arrivals[contact.position->id];
            if(capturer)break;
        }
        if(front()<0&&!capturer)for(CArmy *army:order) {
            auto &state=attackers.at(army);const auto &contact=state.contact;
            if(state.hp<=0||state.withdrawn||!contact.occupy)continue;
            const bool landing=army->IsTransport()&&state.hp>army->GetMaxStrength()/2;
            const int cost=landing?1:GetArmyTransitionMovementCost(army,contact.position->id,area->id);
            int available=state.movement;
            if(!landing&&!contact.position->info.sea&&area->info.sea&&!army->IsNavy()&&
               !army->basicAbilities->CanSailWithoutTransport())available=std::min(available,TurnMovement(army,area));
            if((landing||g_Scene.CheckAdjacent(contact.position->id,area->id))&&available>=cost) {
                state.movement=available-cost;capturer=army;break;
            }
        }
        if(capturer) {
            long long remaining=0;
            for(CArmy *army:order) {
                const auto &state=attackers.at(army);
                if(state.hp<=0||state.withdrawn)continue;
                remaining+=ArmyPower(army)*static_cast<long long>(state.hp)*std::max(0,state.movement)/std::max(1,army->hp);
                if(breakthrough&&state.contact.occupy) {
                    int left=state.movement;
                    if(army!=capturer) {
                        if(!g_Scene.CheckAdjacent(state.contact.position->id,area->id)||army->IsTransport())continue;
                        if(!state.contact.position->info.sea&&area->info.sea&&!army->IsNavy()&&
                           !army->basicAbilities->CanSailWithoutTransport())left=std::min(left,TurnMovement(army,area));
                        left-=GetArmyTransitionMovementCost(army,state.contact.position->id,area->id);
                    }
                    if(left>=0)breakthrough->emplace_back(state.contact.source,area,army,left,state.hp,true);
                }
            }
            DefenseForecast result;result.fall=round+1;
            // Delaying occupation by a whole enemy turn is useful even when both
            // assaults use their last movement. Keep that benefit in the risk scale.
            const int urgency=round==0?512:192;
            result.danger=urgency+static_cast<int>(urgency*std::min(initial,remaining)/std::max(1LL,initial));
            return result;
        }
    }
    return {};
}
}

namespace {
std::vector<ThreatContact> ForecastBreachSeeds(CArea *area) {
    struct Seeds {
        PlanningDependency dependency;
        std::vector<ContactState> contacts;
        std::vector<ThreatContact> survivors;
    };
    static std::map<int,Seeds> cache;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){cache.clear();cells=0;epoch=PlanningEpoch();}
    auto compute=[&](){
        std::vector<ThreatContact> survivors;
        ForecastAssault(area,StationedDefense(area),1,-1,&survivors);
        return survivors;
    };
    const auto &contacts=threatContacts[area->id];
    if(contacts.size()>512)return compute();
    auto found=cache.find(area->id);
    if(found==cache.end()) {
        while(!cache.empty()&&(cache.size()>=4096||cells+contacts.size()>131072)) {
            cells-=cache.begin()->second.contacts.size();cache.erase(cache.begin());
        }
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(area->id),std::tuple<>()).first;
    }
    auto &cached=found->second;
    // This runs against the ordinary layer, before final threat notifications.
    // Compare its actual contacts as well as the recorded combat dependencies.
    if(cached.contacts==contacts&&cached.dependency.Valid())return cached.survivors;
    if(cells-cached.contacts.size()+contacts.size()>131072)return compute();
    PlanningReadScope read(cached.dependency);WatchPlanningRules();
    cells-=cached.contacts.size();cached.contacts=contacts;cells+=cached.contacts.size();
    cached.survivors=compute();
    return cached.survivors;
}

int OrdinaryGuardPower(CCountry *country) {
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> stacks;
    static std::multiset<int> powers;
    static int ordinary=120;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    if(fresh) {
        stacks.clear();powers.clear();epoch=PlanningEpoch();
        PlanningReadScope read(rules);WatchPlanningRules();
    }
    bool changed=fresh;
    auto refresh=[&](int id) {
        std::vector<int> values;
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->country==country&&area->info.enable&&(fresh||country->FindArea(id)))
            for(int i=0;i<area->armyCount;++i) {
                CArmy *army=area->GetArmy(i);
                if(army&&army->hp>0&&!army->HasCard(COMMANDER)&&!IsRemote(army)&&!army->IsTransport())
                    values.push_back(ArmyPower(army));
            }
        std::sort(values.begin(),values.end());
        auto found=stacks.find(id);
        if(found!=stacks.end()) {
            if(found->second==values)return;
            for(int value:found->second)powers.erase(powers.find(value));
            stacks.erase(found);
        } else if(values.empty())return;
        for(int value:values)powers.insert(value);
        if(!values.empty())stacks.emplace(id,std::move(values));
        changed=true;
    };
    if(fresh)for(int id:country->areaIdList)refresh(id);
    else for(int id:PlanningChangedAreas())refresh(id);
    if(changed) {
        auto selected=powers.begin();std::advance(selected,powers.size()/3);
        ordinary=powers.empty()?120:std::max(1,*selected);
    }
    return ordinary;
}
"############], after: r############"DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
                               int removedSource, std::vector<ThreatContact> *breakthrough=nullptr) {
    MAP_TIMING_SCOPE("ai-defense-assault");
    PlanningArea(area->id);
    for (const auto &guard : guards) PlanningArea(PlanningArmyArea(guard.army));
    // Move-in inserts at the front. Later arrivals precede survivors from the
    // earlier wave, while stationary units retain their actual stack order.
    std::reverse(guards.begin(),guards.end());
    std::stable_sort(guards.begin(),guards.end(),[&](const DefenseUnit &a,const DefenseUnit &b){
        if(a.arrival!=b.arrival)return a.arrival>b.arrival;
        const int x=area->GetArmyIdx(a.army),y=area->GetArmyIdx(b.army);
        if((x>=0)!=(y>=0))return x<0;
        return x>=0&&y>=0&&x<y;
    });
    std::vector<int> hp;
    for(const auto &guard:guards)hp.push_back(guard.hp<0?guard.army->hp:guard.hp);
    struct Attacker {
        ThreatContact contact; int hp, movement; bool used=false, withdrawn=false;
        explicit Attacker(const ThreatContact &contact):contact(contact),hp(contact.hp),movement(contact.movement){}
    };
    std::map<CArmy *,Attacker> attackers;
    for(int round=0;round<turns;++round) {
        if(round)for(size_t j=0;j<guards.size();++j)if(hp[j]>0&&guards[j].arrival<round)
            hp[j]=std::min(guards[j].army->GetMaxStrength(),hp[j]+CombatRecovery(guards[j].army));
        auto contacts=EnemyContacts(area->id,round);
        std::vector<CArmy *> order;
        for(const auto &contact:contacts) {
            if(contact.source->id==removedSource)continue;
            PlanningArea(contact.source->id);
            PlanningArea(contact.position->id);
            auto found=attackers.find(contact.army);
            if(found==attackers.end()) {
                Attacker state(contact);
                found=attackers.emplace(contact.army,state).first;
            } else {
                auto &state=found->second;
                if(state.hp<=0||state.withdrawn)continue;
                state.hp=std::min(contact.army->GetMaxStrength(),state.hp+CombatRecovery(contact.army));
                // A unit which fired in wave one cannot also take an independent full-movement route.
                if(state.used)state.movement=TurnMovement(contact.army,state.contact.position);
                else {state.contact=contact;state.movement=contact.movement;state.hp=std::min(state.hp,contact.hp);}
            }
            order.push_back(contact.army);
        }
        auto front=[&](){
            for(size_t j=0;j<guards.size();++j)if(guards[j].arrival<=round&&hp[j]>0)return static_cast<int>(j);
            return -1;
        };
        const int first=front();
        std::map<CArmy *,int> fireOrder;
        for(CArmy *army:order) {
            const auto &state=attackers.at(army);
            if(first>=0&&!state.contact.moveOnly) {
                const auto hit=ForecastCombat(state.contact.source,state.contact.position,army,area,
                    guards[first].army,state.hp,hp[first]);
                fireOrder[army]=hit.damage*100/std::max(1,hit.counter+10);
            }
        }
        std::stable_sort(order.begin(),order.end(),[&](CArmy *a,CArmy *b){
            if(fireOrder[a]!=fireOrder[b])return fireOrder[a]>fireOrder[b];
            const auto &x=attackers.at(a).contact,&y=attackers.at(b).contact;
            return std::make_pair(x.source->id,x.source->GetArmyIdx(a))<std::make_pair(y.source->id,y.source->GetArmyIdx(b));
        });
        long long initial=0;
        for(CArmy *army:order)initial+=ArmyPower(army)*static_cast<long long>(std::max(1,attackers.at(army).movement));
        CArmy *capturer=nullptr;
        std::map<int,int> arrivals;
        for(CArmy *army:order) {
            auto &state=attackers.at(army);const auto &contact=state.contact;
            if(front()<0)break;
            if(contact.moveOnly||state.movement<=0)continue;
            const bool moving=contact.position!=contact.source;
            if(moving) {
                // A projected captured barrier has lost its old defenders; other
                // staging tiles retain their real occupied slots.
                const int occupied=contact.position->country==planningCountry?0:GetAreaOccupiedUnitCount(contact.position);
                const int free=std::max(0,GetAreaUnitCapacity(contact.position->id)-occupied);
                if(arrivals[contact.position->id]>=free){state.movement=0;continue;}
                ++arrivals[contact.position->id];
            }
            while(state.hp>0&&state.movement>0&&!state.withdrawn&&!contact.moveOnly&&front()>=0) {
                const int j=front();CArmy *defender=guards[j].army;
                const auto hit=ForecastCombat(contact.source,contact.position,army,area,defender,state.hp,hp[j]);
                if(hit.damage<=0)break;
                state.used=true;
                // Use the same damage distribution as offensive planning, but protect against a
                // plausible killing roll instead of requiring the attacker to guarantee its kill.
                const int damage=hit.killChance>=0.25?std::max(hit.damage,hp[j]):hit.damage;
                state.hp=std::max(0,state.hp-hit.counter);
                const auto ability=army->basicAbilities;
                if(ability->stackSplashFalloff>0&&!ability->UsesAirstrikeAttack()) {
                    int rank=0;
                    for(size_t k=j+1;k<guards.size();++k)if(guards[k].arrival<=round&&hp[k]>0) {
                        const float falloff=std::max(0.0f,1.0f-(++rank)/ability->stackSplashFalloff);
                        const float water=GetArmyWaterAttackMultiplier(ability,guards[k].army->basicAbilities,area)/
                            GetArmyWaterAttackMultiplier(ability,defender->basicAbilities,area);
                        const int splash=static_cast<int>(hit.damage*falloff*water);
                        hp[k]=std::max(0,hp[k]-splash);
                        if(splash>0&&CanArmyRetreatFrom(area,guards[k].army))hp[k]=0;
                    }
                }
                hp[j]=std::max(0,hp[j]-damage);
                const bool killed=hp[j]==0;
                if(damage>0&&CanArmyRetreatFrom(area,defender))hp[j]=0;
                state.movement=CombatMovementAfterAttack(army,area,state.movement,killed,front()>=0);
                if(killed&&state.hp>0&&front()<0&&contact.occupy&&!ability->UsesAirstrikeAttack()&&
                    ability->stackSplashFalloff<=0&&contact.position->info.sea==area->info.sea)capturer=army;
                if(hit.counter>0&&CanArmyRetreatFrom(contact.position,army))state.withdrawn=true;
                if(capturer)break;
            }
            if(moving&&(state.hp<=0||state.withdrawn||capturer==army))--arrivals[contact.position->id];
            if(capturer)break;
        }
        auto captureMove=[&](Attacker &state,int &left,int &health) {
            const auto &contact=state.contact;CArmy *army=contact.army;
            if(state.hp<=0||state.withdrawn||!contact.occupy)return false;
            CArea *position=contact.position;left=state.movement;health=state.hp;
            // Firing and walking are alternative routes, not interchangeable
            // movement budgets. A unit that fired must stay on its spent route.
            if(!state.used&&contact.capturePosition) {
                position=contact.capturePosition;left=contact.captureMovement;health=contact.captureHp;
            }
            const bool landing=army->IsTransport()&&position==contact.source&&health>army->GetMaxStrength()/2;
            if(!landing&&!g_Scene.CheckAdjacent(position->id,area->id))return false;
            if(!landing&&!position->info.sea&&area->info.sea&&!army->IsNavy()&&
               !army->basicAbilities->CanSailWithoutTransport())left=std::min(left,TurnMovement(army,area));
            left-=landing?1:GetArmyTransitionMovementCost(army,position->id,area->id);
            return health>0&&left>=0;
        };
        if(front()<0&&!capturer)for(CArmy *army:order) {
            auto &state=attackers.at(army);int left=0,health=0;
            if(!captureMove(state,left,health))continue;
            state.movement=left;state.hp=health;capturer=army;break;
        }
        if(capturer) {
            long long remaining=0;
            for(CArmy *army:order) {
                const auto &state=attackers.at(army);
                if(state.hp<=0||state.withdrawn)continue;
                remaining+=ArmyPower(army)*static_cast<long long>(state.hp)*std::max(0,state.movement)/std::max(1,army->hp);
                if(breakthrough&&state.contact.occupy) {
                    // Only the capturing country can continue through its new
                    // occupied tile. Allies cannot share that same breach route.
                    if(army->country!=capturer->country)continue;
                    int left=state.movement,health=state.hp;
                    if(army!=capturer) {
                        if(army->IsTransport()||!captureMove(attackers.at(army),left,health))continue;
                    }
                    if(left>=0)breakthrough->emplace_back(state.contact.source,area,army,left,health,true);
                }
            }
            DefenseForecast result;result.fall=round+1;
            // Delaying occupation by a whole enemy turn is useful even when both
            // assaults use their last movement. Keep that benefit in the risk scale.
            const int urgency=round==0?512:192;
            result.danger=urgency+static_cast<int>(urgency*std::min(initial,remaining)/std::max(1LL,initial));
            return result;
        }
    }
    return {};
}
}

namespace {
std::vector<ThreatContact> ForecastBreachSeeds(CArea *area) {
    struct Seeds {
        PlanningDependency dependency;
        std::vector<ContactState> contacts;
        std::vector<ThreatContact> survivors;
    };
    static std::map<int,Seeds> cache;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){cache.clear();cells=0;epoch=PlanningEpoch();}
    auto compute=[&](){
        std::vector<ThreatContact> survivors;
        ForecastAssault(area,StationedDefense(area),1,-1,&survivors);
        return survivors;
    };
    const auto &contacts=threatContacts[area->id];
    if(contacts.size()>512)return compute();
    auto found=cache.find(area->id);
    if(found==cache.end()) {
        while(!cache.empty()&&(cache.size()>=4096||cells+contacts.size()>131072)) {
            cells-=cache.begin()->second.contacts.size();cache.erase(cache.begin());
        }
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(area->id),std::tuple<>()).first;
    }
    auto &cached=found->second;
    // This runs against the ordinary layer, before final threat notifications.
    // Compare its actual contacts as well as the recorded combat dependencies.
    if(cached.contacts==contacts&&cached.dependency.Valid())return cached.survivors;
    if(cells-cached.contacts.size()+contacts.size()>131072)return compute();
    PlanningReadScope read(cached.dependency);WatchPlanningRules();
    cells-=cached.contacts.size();cached.contacts=contacts;cells+=cached.contacts.size();
    cached.survivors=compute();
    return cached.survivors;
}

int OrdinaryGuardPower(CCountry *country) {
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> stacks;
    static std::multiset<int> powers;
    static int ordinary=120;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    if(fresh) {
        stacks.clear();powers.clear();epoch=PlanningEpoch();
        PlanningReadScope read(rules);WatchPlanningRules();
    }
    bool changed=fresh;
    auto refresh=[&](int id) {
        std::vector<int> values;
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->country==country&&area->info.enable&&(fresh||country->FindArea(id)))
            for(int i=0;i<area->armyCount;++i) {
                CArmy *army=area->GetArmy(i);
                if(army&&army->hp>0&&!army->HasCard(COMMANDER)&&!IsRemote(army)&&!army->IsTransport())
                    values.push_back(ArmyPower(army));
            }
        std::sort(values.begin(),values.end());
        auto found=stacks.find(id);
        if(found!=stacks.end()) {
            if(found->second==values)return;
            for(int value:found->second)powers.erase(powers.find(value));
            stacks.erase(found);
        } else if(values.empty())return;
        for(int value:values)powers.insert(value);
        if(!values.empty())stacks.emplace(id,std::move(values));
        changed=true;
    };
    if(fresh)for(int id:country->areaIdList)refresh(id);
    else for(int id:PlanningChangedAreas())refresh(id);
    if(changed) {
        auto selected=powers.begin();std::advance(selected,powers.size()/3);
        ordinary=powers.empty()?120:std::max(1,*selected);
    }
    return ordinary;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return true;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    guards.erase(std::remove_if(guards.begin(),guards.end(),[&](const DefenseUnit &guard){
        return std::find(leaving.begin(),leaving.end(),guard.army)!=leaving.end();
    }),guards.end());
    return AssessDefense(area,guards,turns,removedSource).danger<=before.danger;
}
"############], after: r############"bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return true;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return 0;
    auto guards=StationedDefense(area);
    const int before=AssessDefense(area,guards,turns).danger;
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const int after=AssessDefense(area,guards,turns,removedSource).danger;
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*std::max(0,after-before)/1024);
}
"############], after: r############"int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return 0;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const auto after=AssessDefense(area,guards,turns,removedSource);
    if(before.fall==1&&after.fall==1)return 0;
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*std::max(0,after.danger-before.danger)/1024);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"void ResetCampaignPlans() {
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats=ThreatLayer{};
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); defenseForecastCache.clear();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
        ordinaryThreats=ThreatLayer{};
        ordinaryThreats.values.resize(count);ordinaryThreats.contacts.resize(count*2);
        ordinaryThreats.armies.resize(count);ordinaryThreats.owners.resize(count*2);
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
    objectivesReady=true;
    std::set<CArmy *> pendingForecasts;
    const bool rosterChanged=fresh||!forecastRosterRules.Valid();
    if(rosterChanged) {
        PlanningReadScope read(forecastRosterRules);WatchPlanningRules();
        for(const auto &entry:PlanningArmies())pendingForecasts.insert(entry.first);
        for(const auto &entry:armyForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:appliedForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:ordinaryThreats.applied)pendingForecasts.insert(entry.first);
    } else pendingForecasts.insert(PlanningChangedArmies().begin(),PlanningChangedArmies().end());
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    auto incoming=[&](CArmy *army) {
        const auto live=PlanningArmies().find(army);
        return live!=PlanningArmies().end()&&IsIncomingEnemy(country,g_Scene.GetArea(live->second));
    };
    for(int layer=0;layer<2;++layer) {
    for(CArmy *army:pendingForecasts) {
        const auto it=appliedForecasts.find(army);
        if(it!=appliedForecasts.end()&&!incoming(army)) {
            RemoveForecast(army,it->second);appliedForecasts.erase(it);
        }
    }
    ordinaryThreats.Swap();
    }
    for(CArmy *army:pendingForecasts)if(!incoming(army)) {
        reachForecasts.erase(army);breachReachForecasts.erase(army);breachArmyForecasts.erase(army);armyForecasts.erase(army);
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-ordinary");
    RefreshLiveIdentities(fresh);
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        CArea *area=g_Scene.GetArea(live->second);ForecastArmy(country,area,area->GetArmyIdx(army));
    }
    ThreatSnapshots ordinaryChanges;
    UpdateThreats(count,ordinaryChanges);
    }
    // Resolve a complete first wave at a blocking stack before projecting through it.
    // The surviving attackers carry their spent movement and lost HP into the rear.
    {
    MAP_TIMING_SCOPE("ai-forecast-seeds");
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->country!=country||area->armyCount<=0||!threats[id].capture)continue;
        const auto survivors=ForecastBreachSeeds(area);
        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
    }
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-breaches");
    pendingForecasts.insert(previousBreaches.begin(),previousBreaches.end());
    for(const auto &entry:breachSeeds)pendingForecasts.insert(entry.first);
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        auto source=g_Scene.GetArea(live->second);
        ForecastArmy(country,source,source->GetArmyIdx(army));
        DirtyForecasts().erase(army);
    }
    ThreatSnapshots previousThreats;
    UpdateThreats(count,previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
    const auto previousNeeds=defenseNeeds, previousPriorities=defensePriorities;
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = defenseDeadlines[id] = pledgedPower[id] = 0;
    }
    for (auto it = campaignPlans.begin(); it != campaignPlans.end();) {
        CCountry *owner = g_GameManager.FindCountry(it->first.c_str());
        if (!owner || owner->defeated) it = campaignPlans.erase(it); else ++it;
    }
    auto &plans = campaignPlans[country->id];
    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        // Defensive objectives are derived again from the next enemy turn.
        // Saved two-turn reservations must not keep a now-safe rear tile alive.
        return plan.kind == 0 || !target || !target->info.enable || plan.expires < Round() ||
               !OffensiveObjective(country, target);
    }), plans.end());
    const int ordinary=OrdinaryGuardPower(country);
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) continue;
        if(!threats[id].capture)continue;
        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        // Proximity to an attractive enemy raises offensive importance, not the
        // value of holding every ordinary tile along the front.
        if(!valuable)continue;
        auto stationed=StationedDefense(area);
        // Reserve troops only if vacating the site permits capture during the
        // next enemy turn. Distant two-turn pressure remains offensive context.
        if(AssessDefense(area,{},1).fall==0)continue;
        const int deadline=1;
        defenseDeadlines[id]=deadline;
        const auto danger=AssessDefense(area,stationed,deadline);
        int required=0;
        if(danger.fall==0) {
            std::vector<CArmy *> release;
            for(const auto &guard:stationed)release.push_back(guard.army);
            std::stable_sort(release.begin(),release.end(),[](CArmy *a,CArmy *b){return UnitStrategicValue(a)>UnitStrategicValue(b);});
            for(CArmy *army:release) {
                auto reduced=stationed;
                reduced.erase(std::remove_if(reduced.begin(),reduced.end(),[&](const DefenseUnit &g){return g.army==army;}),reduced.end());
                if(AssessDefense(area,reduced,deadline).fall==0)stationed=std::move(reduced);
            }
            for(const auto &guard:stationed)required=AddPower(required,ArmyPower(guard.army));
        } else {
            const int pressure=ExpectedEnemyPower(country,id);
            required=std::max(AddPower(AreaStrength(area),ordinary),pressure);
        }
        defenseNeeds[id] = danger.fall?std::max(ordinary,required-AreaStrength(area)):0;
        defenseRequirements[id] = required;
        defensePriorities[id] = static_cast<int>(std::min(8000LL,std::max(importance,GarrisonSiteValue(country,area))*
                static_cast<long long>(danger.danger)/1024));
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
        CArea *target = g_Scene.GetArea(it->second.target);
        if (!army || !army->country || it->second.country != army->country->id ||
            !target || !target->info.enable || it->second.expires < Round() ||
            PlanningArmyArea(army) == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, PlanningArmyArea(army)) ||
            (target->country == army->country && !target->CanContainArmy(army)) ||
            (target->country != army->country && !OffensiveObjective(army->country, target))) {
            it = armyPlans.erase(it); continue;
        }
        if (army->country == country && target->country == country) {
            if(army->HasCard(COMMANDER)){it=armyPlans.erase(it);continue;}
            if (pledgedPower[target->id] >= defenseNeeds[target->id]) { it = armyPlans.erase(it); continue; }
            pledgedPower[target->id] = AddPower(pledgedPower[target->id], ArmyPower(army));
        }
        ++it;
    }
    }
}

bool ReadPlanningObjective(CCountry *country,int area,int &value) {
    // A successful read records the key used by persistent movement decisions.
    if(!objectivesReady||country!=planningCountry||area<0||area>=static_cast<int>(objectiveValues.size()))return false;
    WatchPlanningObjective(area);value=objectiveValues[area];return true;
}
"############], after: r############"void ResetCampaignPlans() {
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats=ThreatLayer{};
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); defenseForecastCache.clear();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
        ordinaryThreats=ThreatLayer{};
        ordinaryThreats.values.resize(count);ordinaryThreats.contacts.resize(count*2);
        ordinaryThreats.armies.resize(count);ordinaryThreats.owners.resize(count*2);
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
    objectivesReady=true;
    std::set<CArmy *> pendingForecasts;
    const bool rosterChanged=fresh||!forecastRosterRules.Valid();
    if(rosterChanged) {
        PlanningReadScope read(forecastRosterRules);WatchPlanningRules();
        for(const auto &entry:PlanningArmies())pendingForecasts.insert(entry.first);
        for(const auto &entry:armyForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:appliedForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:ordinaryThreats.applied)pendingForecasts.insert(entry.first);
    } else pendingForecasts.insert(PlanningChangedArmies().begin(),PlanningChangedArmies().end());
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    auto incoming=[&](CArmy *army) {
        const auto live=PlanningArmies().find(army);
        return live!=PlanningArmies().end()&&IsIncomingEnemy(country,g_Scene.GetArea(live->second));
    };
    for(int layer=0;layer<2;++layer) {
    for(CArmy *army:pendingForecasts) {
        const auto it=appliedForecasts.find(army);
        if(it!=appliedForecasts.end()&&!incoming(army)) {
            RemoveForecast(army,it->second);appliedForecasts.erase(it);
        }
    }
    ordinaryThreats.Swap();
    }
    for(CArmy *army:pendingForecasts)if(!incoming(army)) {
        reachForecasts.erase(army);breachReachForecasts.erase(army);breachArmyForecasts.erase(army);armyForecasts.erase(army);
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-ordinary");
    RefreshLiveIdentities(fresh);
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        CArea *area=g_Scene.GetArea(live->second);ForecastArmy(country,area,area->GetArmyIdx(army));
    }
    ThreatSnapshots ordinaryChanges;
    UpdateThreats(count,ordinaryChanges);
    }
    // Resolve a complete first wave at a blocking stack before projecting through it.
    // The surviving attackers carry their spent movement and lost HP into the rear.
    {
    MAP_TIMING_SCOPE("ai-forecast-seeds");
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->country!=country||area->armyCount<=0||!threats[id].capture)continue;
        const auto survivors=ForecastBreachSeeds(area);
        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
    }
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-breaches");
    pendingForecasts.insert(previousBreaches.begin(),previousBreaches.end());
    for(const auto &entry:breachSeeds)pendingForecasts.insert(entry.first);
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        auto source=g_Scene.GetArea(live->second);
        ForecastArmy(country,source,source->GetArmyIdx(army));
        DirtyForecasts().erase(army);
    }
    ThreatSnapshots previousThreats;
    UpdateThreats(count,previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
    const auto previousNeeds=defenseNeeds, previousPriorities=defensePriorities;
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = defenseDeadlines[id] = pledgedPower[id] = 0;
    }
    for (auto it = campaignPlans.begin(); it != campaignPlans.end();) {
        CCountry *owner = g_GameManager.FindCountry(it->first.c_str());
        if (!owner || owner->defeated) it = campaignPlans.erase(it); else ++it;
    }
    auto &plans = campaignPlans[country->id];
    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        // Defensive objectives are derived again from the next enemy turn.
        // Saved two-turn reservations must not keep a now-safe rear tile alive.
        return plan.kind == 0 || !target || !target->info.enable || plan.expires < Round() ||
               !OffensiveObjective(country, target);
    }), plans.end());
    const int ordinary=OrdinaryGuardPower(country);
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) continue;
        if(!threats[id].capture)continue;
        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        // Proximity to an attractive enemy raises offensive importance, not the
        // value of holding every ordinary tile along the front.
        if(!valuable)continue;
        auto stationed=StationedDefense(area);
        // Reserve troops only if vacating the site permits capture during the
        // next enemy turn. Distant two-turn pressure remains offensive context.
        if(AssessDefense(area,{},1).fall==0)continue;
        const int deadline=1;
        defenseDeadlines[id]=deadline;
        const auto danger=AssessDefense(area,stationed,deadline);
        int required=0;
        if(danger.fall==0) {
            std::vector<CArmy *> release;
            for(const auto &guard:stationed)release.push_back(guard.army);
            std::stable_sort(release.begin(),release.end(),[](CArmy *a,CArmy *b){return UnitStrategicValue(a)>UnitStrategicValue(b);});
            for(CArmy *army:release) {
                auto reduced=stationed;
                reduced.erase(std::remove_if(reduced.begin(),reduced.end(),[&](const DefenseUnit &g){return g.army==army;}),reduced.end());
                if(AssessDefense(area,reduced,deadline).fall==0)stationed=std::move(reduced);
            }
            for(const auto &guard:stationed)required=AddPower(required,ArmyPower(guard.army));
        } else {
            const int pressure=ExpectedEnemyPower(country,id);
            required=std::max(AddPower(AreaStrength(area),ordinary),pressure);
        }
        defenseNeeds[id] = danger.fall?std::max(ordinary,required-AreaStrength(area)):0;
        defenseRequirements[id] = required;
        defensePriorities[id] = static_cast<int>(std::min(8000LL,std::max(importance,GarrisonSiteValue(country,area))*
                static_cast<long long>(danger.danger)/1024));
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
        CArea *target = g_Scene.GetArea(it->second.target);
        if (!army || !army->country || it->second.country != army->country->id ||
            !target || !target->info.enable || it->second.expires < Round() ||
            PlanningArmyArea(army) == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, PlanningArmyArea(army)) ||
            (target->country == army->country && !target->CanContainArmy(army)) ||
            (target->country != army->country && !OffensiveObjective(army->country, target))) {
            it = armyPlans.erase(it); continue;
        }
        if (army->country == country && target->country == country) {
            // Defensive orders are rebuilt from this turn's complete, reachable
            // roster. A saved approach must not keep pulling troops into the rear.
            it=armyPlans.erase(it);continue;
        }
        ++it;
    }
    }
}

bool ReadPlanningObjective(CCountry *country,int area,int &value) {
    // A successful read records the key used by persistent movement decisions.
    if(!objectivesReady||country!=planningCountry||area<0||area>=static_cast<int>(objectiveValues.size()))return false;
    WatchPlanningObjective(area);value=objectiveValues[area];return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
    WatchPlanningThreat(area);
    std::vector<ThreatContact> result;
    const int count=static_cast<int>(areaThreatArmies.size());
    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (const auto &contact : threatContacts[horizon*count+area]) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back({g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
            std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)});
    }
    return result;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningTransit(id, country); WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int importance = objectiveValues[id];
    const int concentration = importance >= 2000 ? 100 : importance >= 500 ? 70 : 35;
    return std::min(threat.possible, std::max(threat.likely,
        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
"############], after: r############"std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
    WatchPlanningThreat(area);
    std::vector<ThreatContact> result;
    const int count=static_cast<int>(areaThreatArmies.size());
    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (const auto &contact : threatContacts[horizon*count+area]) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back({g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
            std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)});
        auto &value=result.back();
        if(std::get<7>(contact)>=0)value.capturePosition=g_Scene.GetArea(std::get<7>(contact));
        value.captureMovement=std::get<8>(contact);value.captureHp=std::get<9>(contact);
    }
    return result;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningTransit(id, country); WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int importance = objectiveValues[id];
    const int concentration = importance >= 2000 ? 100 : importance >= 500 ? 70 : 35;
    return std::min(threat.possible, std::max(threat.likely,
        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    // Equal power arguments have the same value within one synchronous evaluation.
    if (country != planningCountry || !area || area->country != country) return 0;
    WatchPlanningDefense(area->id); WatchPlanningObjective(area->id);
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = PlanningArea(g_Scene.GetAdjacentAreaID(area->id, i));
        if (rear) WatchPlanningObjective(rear->id);
        if (rear && rear->country == country && rear->armyCount == 0)
            value = std::max(value, 80 + objectiveValues[rear->id] * 2 / 3);
    }
    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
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
    const int economic=EconomicAreaValue(area->id),victory=VictoryAreaValue(area);
    if(area->info.areaType==NORMAL&&area->info.constructionType==NO_CONSTRUCTION&&
        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
    return std::min(8000,160+IntrinsicAreaValue(area));
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
    if (country != planningCountry) return false;
    for (int id : country->areaIdList)
        if (defenseDeadlines[id] == 1 && defenseNeeds[id] > 0) return true;
    return false;
}
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army) {
    const auto identity = PlanningArmyIdentity(army);
    auto order = identity ? armyPlans.find(*identity) : armyPlans.end();
    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    const int available = DefenseNeed(country, area->id);
    if (area->country == country && !army->HasCard(COMMANDER) && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
                std::max(1, available) + (continuing ? 80 : 0);
    if (continuing && OffensiveObjective(country, area)) return 140;
    auto found = campaignPlans.find(country->id);
    if (found != campaignPlans.end()) for (const auto &plan : found->second)
        if (plan.kind == 1 && plan.area == area->id && OffensiveObjective(country, area)) return 80;
    return 0;
}
void NoteRouteCandidate(CArmy *army, int step, int target) { routeCandidates[army] = {step, target}; }
void CommitStrategicMove(CArmy *army, int step) {
    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != step || !planningCountry) return;
    CArea *target = g_Scene.GetArea(route->second.second);
    if (!target || (target->country != planningCountry && !OffensiveObjective(planningCountry, target))) return;
    AssignArmyObjective(army, target->id, 4);
}
void AssignArmyObjective(CArmy *army, int targetId, int horizon) {
    CArea *target = g_Scene.GetArea(targetId);
    if (!planningCountry || !target || !army || army->country != planningCountry) return;
    // Existing identifiers are stable throughout this synchronous assignment.
    std::string generated;
    const std::string *identity = PlanningArmyIdentity(army);
    if (!identity) {
        do {
            char name[65]{};
            ::snprintf(name, sizeof(name), "ai:%s:%d:%u", planningCountry->id, Round(), ++nextIdentity);
            generated = name;
        }
        while (liveArmies.count(generated) || armyPlans.count(generated));
        SetArmyInstanceId(army, generated.c_str());
        RefreshLiveIdentity(army,true);
        identity=&generated;
    }
    if (liveArmies[*identity] != army) return;
    auto &order = armyPlans[*identity];
    if (order.target != target->id) order.created = Round();
    order.country = planningCountry->id; order.target = target->id; order.expires = Round() + horizon;
    if (target->country == planningCountry) return;
    auto &plans = campaignPlans[planningCountry->id];
    for (const auto &plan : plans) if (plan.kind == 1 && plan.area == target->id) return;
    plans.push_back({target->id, 1, Round(), Round() + horizon});
}
"############], after: r############"int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    // Equal power arguments have the same value within one synchronous evaluation.
    if (country != planningCountry || !area || area->country != country) return 0;
    WatchPlanningDefense(area->id); WatchPlanningObjective(area->id);
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = PlanningArea(g_Scene.GetAdjacentAreaID(area->id, i));
        if (rear) WatchPlanningObjective(rear->id);
        if (rear && rear->country == country && rear->armyCount == 0)
            value = std::max(value, 80 + objectiveValues[rear->id] * 2 / 3);
    }
    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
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
    const int economic=EconomicAreaValue(area->id),victory=VictoryAreaValue(area);
    if(area->info.areaType==NORMAL&&area->info.constructionType==NO_CONSTRUCTION&&
        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
    return std::min(8000,160+IntrinsicAreaValue(area));
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
    if (country != planningCountry) return false;
    for (int id : country->areaIdList)
        if (defenseDeadlines[id] == 1 && defenseNeeds[id] > 0) return true;
    return false;
}
int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army) {
    if(area->country==country)return 0;
    const auto identity = PlanningArmyIdentity(army);
    auto order = identity ? armyPlans.find(*identity) : armyPlans.end();
    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    if (continuing && OffensiveObjective(country, area)) return 140;
    auto found = campaignPlans.find(country->id);
    if (found != campaignPlans.end()) for (const auto &plan : found->second)
        if (plan.kind == 1 && plan.area == area->id && OffensiveObjective(country, area)) return 80;
    return 0;
}
void NoteRouteCandidate(CArmy *army, int step, int target) { routeCandidates[army] = {step, target}; }
void CommitStrategicMove(CArmy *army, int step) {
    auto route = routeCandidates.find(army);
    if (route == routeCandidates.end() || route->second.first != step || !planningCountry) return;
    CArea *target = g_Scene.GetArea(route->second.second);
    if (!target || (target->country != planningCountry && !OffensiveObjective(planningCountry, target))) return;
    AssignArmyObjective(army, target->id, 4);
}
void AssignArmyObjective(CArmy *army, int targetId, int horizon) {
    CArea *target = g_Scene.GetArea(targetId);
    if (!planningCountry || !target || !army || army->country != planningCountry) return;
    // Existing identifiers are stable throughout this synchronous assignment.
    std::string generated;
    const std::string *identity = PlanningArmyIdentity(army);
    if (!identity) {
        do {
            char name[65]{};
            ::snprintf(name, sizeof(name), "ai:%s:%d:%u", planningCountry->id, Round(), ++nextIdentity);
            generated = name;
        }
        while (liveArmies.count(generated) || armyPlans.count(generated));
        SetArmyInstanceId(army, generated.c_str());
        RefreshLiveIdentity(army,true);
        identity=&generated;
    }
    if (liveArmies[*identity] != army) return;
    auto &order = armyPlans[*identity];
    if (order.target != target->id) order.created = Round();
    order.country = planningCountry->id; order.target = target->id; order.expires = Round() + horizon;
    if (target->country == planningCountry) return;
    auto &plans = campaignPlans[planningCountry->id];
    for (const auto &plan : plans) if (plan.kind == 1 && plan.area == target->id) return;
    plans.push_back({target->id, 1, Round(), Round() + horizon});
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.h", before: &[r############"struct ThreatContact {
    CArea *source; CArea *position; CArmy *army; int movement;
    int hp; bool occupy, moveOnly;
    ThreatContact(CArea *source, CArea *position, CArmy *army, int movement,
                  int hp, bool occupy, bool moveOnly = false)
        : source(source), position(position), army(army), movement(movement),
          hp(hp), occupy(occupy), moveOnly(moveOnly) {}
};
"############], after: r############"struct ThreatContact {
    CArea *source; CArea *position; CArmy *army; int movement;
    int hp; bool occupy, moveOnly;
    CArea *capturePosition = nullptr;
    int captureMovement = 0, captureHp = 0;
    ThreatContact(CArea *source, CArea *position, CArmy *army, int movement,
                  int hp, bool occupy, bool moveOnly = false)
        : source(source), position(position), army(army), movement(movement),
          hp(hp), occupy(occupy), moveOnly(moveOnly) {}
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.h", before: &[r############"bool DefenseAllowsDeparture(CArea *area, const std::vector<CArmy *> &leaving, int removedSource = -1);
int DefenseDamageRisk(CArea *area, CArmy *army, int remainingHp, int removedSource = -1);
"############], after: r############"bool DefenseAllowsDeparture(CArea *area, const std::vector<CArmy *> &leaving, int removedSource = -1);
bool HigherPriorityDefense(CArea *source, CArea *target);
int DefenseDamageRisk(CArea *area, CArmy *army, int remainingHp, int removedSource = -1);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"int ReadArmyValue(std::unordered_map<const CArmy *,CachedArmyValue> &values,const CArmy *army,
                  int (*calculate)(const CArmy *)) {
    // Source-area changes also invalidate callers that read the surrounding stack.
    if(g_planningDepth<=0)return calculate(army);
    if(g_armyValueEpoch!=AIStrategy::PlanningEpoch()) {
        g_planningArmyPower.clear();g_planningUnitValue.clear();g_armyValueEpoch=AIStrategy::PlanningEpoch();
    }
    auto found=values.find(army);
    if(found==values.end()) {
        if(values.size()>=8192)values.erase(values.begin());
        found=values.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    const int source=AIStrategy::PlanningArmyArea(const_cast<CArmy *>(army));
    if(source<0)return calculate(army);
    AIStrategy::PlanningReadScope read(cached.dependency);
    AIStrategy::PlanningArea(source);AIStrategy::WatchPlanningRules();
    cached.value=calculate(army);return cached.value;
}

struct PlanningTargets {
    bool strategic = false;
    bool attackable = false;
};
std::map<CCountry *, PlanningTargets> g_planningTargets;

PlanningTargets GetPlanningTargets(CCountry *country) {
    if (g_planningDepth > 0) {
        auto found = g_planningTargets.find(country);
        if (found != g_planningTargets.end()) return found->second;
    }
    PlanningTargets result;
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || !area->info.enable) continue;
        result.strategic = result.strategic || AIStrategy::IsEnemy(country, area) ||
            (area->armyCount == 0 && area->country != country && !AIStrategy::IsFriendly(country, area) &&
             CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
        if (!result.attackable && area->armyCount > 0)
            result.attackable = CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(area),
                                                        IsDiplomacyAiControlled(country));
        if (result.strategic && result.attackable) break;
    }
    if (g_planningDepth > 0) g_planningTargets.emplace(country, result);
    return result;
}

int PlanningIncome(CCountry *country, bool industry) {
    const auto key = std::make_pair(country, industry);
    if (g_planningDepth > 0) {
        auto found = g_planningIncome.find(key);
        if (found != g_planningIncome.end()) return found->second;
    }
    const int value = industry ? country->GetIndustrys() : country->GetTaxes();
    if (g_planningDepth > 0) g_planningIncome.emplace(key, value);
    return value;
}

int PlanningMaintenanceCost(CCountry *country, bool industry) {
    if (g_planningDepth == 0) return GetCountryUnitMaintenanceCost(country, industry);
    const auto key = std::make_pair(country, industry);
    auto found = g_planningMaintenance.find(key);
    if (found == g_planningMaintenance.end())
        found = g_planningMaintenance.emplace(key, GetCountryUnitMaintenanceCost(country, industry)).first;
    return found->second;
}

bool IsSameSide(const CCountry *first, const CCountry *second) {
    if (first == nullptr || second == nullptr) return false;
    if (first == second) return true;
    if (IsDiplomacyEnabled()) return AreDiplomaticAllies(first, second);
    return first->alliance == second->alliance &&
           first->alliance != NEUTRAL && first->alliance != NO_BELONGING;
}

bool IsValidAreaId(int areaId) {
    return areaId >= 0 && areaId < g_Scene.GetNumAreas();
}

std::string LowerTypeName(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return std::string();
    const char *name = GetArmyDefTypeName(army->basicAbilities);
    if (name == nullptr) return std::string();
    std::string result(name);
    for (char &value: result) {
        value = static_cast<char>(std::tolower(static_cast<unsigned char>(value)));
    }
    return result;
}

int AreaArmyHp(const CArea *area) {
    return area == nullptr ? 0 : std::max(0, const_cast<CArea *>(area)->calcAreaArmyHp(false));
}

int AreaLandArmyHp(const CArea *area) {
    if (area == nullptr) return 0;
    CArea *mutableArea = const_cast<CArea *>(area);
    int result = 0;
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = mutableArea->GetArmy(index);
        if (AIStrategy::IsLandCombat(army)) {
            result += std::max(0, army->hp);
        }
    }
    return result;
}

template<typename Predicate>
int SupportHp(const CCountry *country, int areaId, int maxDepth, Predicate predicate,
              bool landOnly) {
    if (country == nullptr || !IsValidAreaId(areaId) || maxDepth < 0) return 0;
    struct Scratch {
        std::vector<int> distances,pending;
        std::vector<unsigned int> visited;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &distances=scratch.distances,&pending=scratch.pending;
    auto &visited=scratch.visited;
    auto &generation=scratch.generation;
    const size_t count = static_cast<size_t>(g_Scene.GetNumAreas());
    distances.resize(count);
    visited.resize(count, 0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        generation = 1;
    }
    pending.clear();
    size_t head = 0;
    distances[areaId] = 0;
    visited[areaId] = generation;
    pending.push_back(areaId);
    int result = 0;
    while (head < pending.size()) {
        int current = pending[head++];
        CArea *area = g_Scene.GetArea(current);
        if (area != nullptr && predicate(country, area)) {
            result += landOnly ? AreaLandArmyHp(area) : AreaArmyHp(area);
        }
        if (distances[current] >= maxDepth) continue;

        for (int next : GetIncomingAdjacentAreaIDs(&g_Scene, current)) {
            if (!IsValidAreaId(next) || visited[next] == generation) continue;

            CArea *nextArea = g_Scene.GetArea(next);
            if (landOnly && (nextArea == nullptr || nextArea->info.sea ||
                             AIStrategy::IsEnemy(country, nextArea))) continue;
            distances[next] = distances[current] + 1;
            visited[next] = generation;
            pending.push_back(next);
        }
    }
    return result;
}

}

namespace AIStrategy {
namespace { RangedSafety rangedSafety; }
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
        mutableArmy->IsTransport()) return false;
    return army->basicAbilities->id == ROCKET ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ARTILLERY ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET ||
           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE ||
           army->basicAbilities->UsesCombatRadius();
}

bool IsAirCombat(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    return mutableArmy != nullptr && mutableArmy->IsAirForce() && !mutableArmy->IsTransport();
}

bool IsFighter(const CArmy *army) {
    if (!IsAirCombat(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("fighter") != std::string::npos ||
           name.find("interceptor") != std::string::npos ||
           name.find("战斗机") != std::string::npos ||
           name.find("截击机") != std::string::npos;
}

bool IsAttackAircraft(const CArmy *army) {
    if (!IsAirCombat(army) || IsBomber(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("attack") != std::string::npos ||
           name.find("strike") != std::string::npos ||
           name.find("攻击机") != std::string::npos ||
           name.find("强击机") != std::string::npos ||
           (army->basicAbilities != nullptr && army->basicAbilities->id == AIRSTRIKE_ARMY);
}

bool IsBomber(const CArmy *army) {
    if (!IsAirCombat(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("bomber") != std::string::npos ||
           name.find("轰炸机") != std::string::npos ||
           (army->basicAbilities != nullptr && army->basicAbilities->id == BOMBER_ARMY);
}

bool IsSubmarine(const CArmy *army) {
    std::string name = LowerTypeName(army);
    return name.find("submarine") != std::string::npos || name == "sub" ||
           name.find("潜艇") != std::string::npos;
}

bool IsMachineGun(const CArmy *army) {
    return army != nullptr && IsMachineGun(army->basicAbilities);
}

bool IsMachineGun(const ArmyDef *armyDef) {
    if (armyDef == nullptr) return false;
    const char *typeName = GetArmyDefTypeName(const_cast<ArmyDef *>(armyDef));
    std::string name = typeName != nullptr ? typeName : "";
    for (char &value: name) {
        value = static_cast<char>(std::tolower(static_cast<unsigned char>(value)));
    }
    return name.find("machinegun") != std::string::npos ||
           name.find("machine gun") != std::string::npos ||
           name.find("machine-gun") != std::string::npos ||
           name.find("machine_gun") != std::string::npos ||
           name.find("机枪") != std::string::npos ||
           name == "mg";
}

bool IsInfantry(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    if (army->basicAbilities->id == INFANTRY || army->basicAbilities->id == ELITE_INFANTRY)
        return true;
    std::string name = LowerTypeName(army);
    return name.find("infantry") != std::string::npos ||
           name.find("步兵") != std::string::npos;
}

bool IsHighValue(const CArmy *army) {
    // Expansion reuse requires these unit traits to be independent of cash and remote territory.
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy->HasCard(COMMANDER)) return true;

    if (mutableArmy->IsTransport()) return false;
    switch (army->basicAbilities->id) {
        case TANK:
        case HEAVY_TANK:
        case CRUISER:
        case BATTLESHIP:
        case AIRCRAFT_CARRIER:
            return true;
        default:
            break;
    }
    std::string name = LowerTypeName(army);
    return name.find("tank") != std::string::npos ||
           name.find("battleship") != std::string::npos ||
           name.find("carrier") != std::string::npos ||
           name.find("cruiser") != std::string::npos ||
           name.find("坦克") != std::string::npos ||
           name.find("战列舰") != std::string::npos ||
           name.find("航母") != std::string::npos ||
           name.find("航空母舰") != std::string::npos ||
           name.find("巡洋舰") != std::string::npos || army->level >= 3;
}

bool IsLowValue(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (!IsLandCombat(army)) return false;
    if (mutableArmy->HasCard(ASSAULT) || mutableArmy->HasCard(DEFENCE) ||
        mutableArmy->HasCard(COMMANDER)) return false;

    if (army->level >= 3) return false;

    std::string name = LowerTypeName(army);
    if (army->basicAbilities->id == ELITE_INFANTRY ||
        name.find("elite") != std::string::npos ||
        name.find("精英") != std::string::npos) return false;
    if (IsInfantry(army)) return true;
    if (name.find("cavalry") != std::string::npos ||
        name.find("horse") != std::string::npos ||
        name.find("骑兵") != std::string::npos) return true;
    if (army->basicAbilities->id == PANZER || army->basicAbilities->id == ARTILLERY ||
        army->basicAbilities->id == ROCKET || IsMachineGun(army)) return false;
    return army->level <= 1 && army->basicAbilities->canOccupy &&
           army->basicAbilities->maxAttack <= 4;
}

// Campaign eligibility caches this predicate with the source stack and country rules.
bool IsLowHealth(const CArmy *army, float threshold) {
    if (army == nullptr) return false;
    int maxStrength = const_cast<CArmy *>(army)->GetMaxStrength();
    return maxStrength > 0 && static_cast<float>(army->hp) <= maxStrength * threshold;
}

bool NeedsRecovery(const CArmy *army) {
    return army && army->hp > 0 && (IsHighValue(army) || IsRemote(army)) &&
        IsLowHealth(army, 0.5f);
}

bool IsLandCombat(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);

    return mutableArmy != nullptr && !mutableArmy->IsNavy() &&
           !mutableArmy->IsAirForce() && !mutableArmy->IsTransport();
}

static int MinimumRawDamage(const CArmy *army, const CArea *armyArea) {
    if (army == nullptr || armyArea == nullptr || army->basicAbilities == nullptr) return 0;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    int dice = std::max(1, mutableArmy->GetNumDices());
    long long damage = static_cast<long long>(
            std::max(0, army->basicAbilities->minAttack)) * dice;
    ArmyAbility *levelAbility = GetArmyAbility(std::max(0, std::min(MAX_ARMY_LEVEL, army->level)));
    int abilityAttack = levelAbility != nullptr ? levelAbility->attack : 0;
    if (mutableArmy->HasCard(COMMANDER)) {
        if (armyArea->country != nullptr) {
            CommanderAbility *commander = GetCommanderAbility(
                    armyArea->country->GetCommanderLevel());
            if (commander != nullptr) {
                abilityAttack = std::max(abilityAttack, commander->armyAbility.attack);
            }
        } else {
            abilityAttack = 0;
        }
    }
    damage += static_cast<long long>(abilityAttack) * dice;
    damage += static_cast<long long>(GetArmyEventAttackBonus(mutableArmy)) * dice;
    damage += static_cast<long long>(GetAreaAttackBonus(armyArea)) * dice;
    if (mutableArmy->HasCard(ASSAULT)) damage += dice;
    if (army->morale == MORALE_HIGH) damage += dice;
    if (army->morale == MORALE_UPSET) damage -= dice;
    return static_cast<int>(std::max(0LL, std::min<long long>(INT_MAX, damage)));
}

bool CanGuaranteeKill(const CArmy *army, const CArea *armyArea,
                      const CArmy *target, const CArea *targetArea) {
    if (army == nullptr || armyArea == nullptr || target == nullptr ||
        targetArea == nullptr || target->hp <= 0 ||
        army->basicAbilities == nullptr || target->basicAbilities == nullptr) return false;

    if (army->basicAbilities->UsesAirstrikeAttack()) return false;
    ArmyAbility *targetAbility = GetArmyAbility(
            std::max(0, std::min(MAX_ARMY_LEVEL, target->level)));
    int targetDefence = targetAbility != nullptr ? targetAbility->defence : 0;
    CArmy *mutableTarget = const_cast<CArmy *>(target);
    if (mutableTarget->HasCard(COMMANDER)) {
        if (targetArea->country != nullptr) {
            CommanderAbility *commander = GetCommanderAbility(
                    targetArea->country->GetCommanderLevel());
            if (commander != nullptr) {
                targetDefence = std::max(targetDefence, commander->armyAbility.defence);
            }
        } else {
            targetDefence = 0;
        }
    }
    targetDefence += GetArmyEventDefenceBonus(mutableTarget);
    if (mutableTarget->HasCard(DEFENCE)) targetDefence++;
    targetDefence += GetAreaDefenseBonus(targetArea);
    int targetDices = std::max(1, mutableTarget->GetNumDices());
    long long damageAfterDefence = static_cast<long long>(MinimumRawDamage(army, armyArea)) -
                                   static_cast<long long>(targetDefence) * targetDices;
    double damageRate = static_cast<double>(army->basicAbilities->attackMultiplier) *
                        static_cast<double>(target->basicAbilities->receivedDamageMultiplier) *
                        static_cast<double>(GetArmyMatchupDamageMultiplier(
                                army->basicAbilities, target->basicAbilities));
    damageRate *= GetGlobalArmyCombatMultiplier(army->basicAbilities, target->basicAbilities, false);
    damageRate *= GetArmyWaterAttackMultiplier(army->basicAbilities, target->basicAbilities, targetArea);
    if (targetArea->installationType == RADAR) {
        damageRate *= army->basicAbilities->radarDamageMultiplier;
    }
    damageRate = std::max(0.0, std::min(100.0, damageRate));
    long long effectiveDamage = static_cast<long long>(damageAfterDefence * damageRate);
    if (effectiveDamage <= 0) effectiveDamage = 1;
    return effectiveDamage >= target->hp;
}

bool IsEnemy(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) return false;
    CCountry *owner = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    if (owner == nullptr || owner == country || IsSameSide(country, owner)) return false;
    if (IsDiplomacyEnabled()) return CanCountryInitiateAttack(country, owner, true);
    return owner->alliance != NEUTRAL && owner->alliance != NO_BELONGING &&
           owner->alliance != country->alliance;
}

bool IsIncomingEnemy(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) return false;
    CCountry *owner = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    if (owner == nullptr || owner == country || IsSameSide(country, owner)) return false;
    if (IsDiplomacyEnabled()) return CanCountryInitiateAttack(owner, country, true);
    return IsEnemy(country, area);
}

bool IsFriendly(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) return false;
    CCountry *owner = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    return owner != nullptr && IsSameSide(country, owner);
}

bool IsEncircled(const CArea *area) {
    if (area == nullptr) return false;
    CCountry *defender = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    const auto &neighbors = GetIncidentAdjacentAreaIDs(&g_Scene, area->id);
    if (defender == nullptr || neighbors.empty()) return false;
    for (int adjacentId : neighbors) {
        CArea *adjacent = g_Scene.GetArea(adjacentId);
        CCountry *occupant = ResolveDiplomaticAreaTarget(adjacent);
        if (adjacent == nullptr || occupant == nullptr || IsSameSide(defender, occupant)) {
            return false;
        }
        if (IsDiplomacyEnabled()) {
            if (GetDiplomaticRelation(defender, occupant) != DIPLOMACY_RELATION_WAR) {
                return false;
            }
        } else {
            if (occupant->alliance == NEUTRAL || occupant->alliance == NO_BELONGING ||
                defender->alliance == occupant->alliance) return false;
        }
        if ((adjacent->info.areaType == CAPITAL ||
             adjacent->info.areaType == LARGE_CITY) && adjacent->armyCount <= 0) {
            return false;
        }
    }
    return true;
}

int AdjacentEnemyHp(const CCountry *country, int areaId) {
    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = PlanningArea(adjacentId);
        if (IsIncomingEnemy(country, area)) result += AreaArmyHp(area);
    }
    return result;
}

int FriendlyLandSupportHp(const CCountry *country, int areaId, int maxDepth) {
    return SupportHp(country, areaId, maxDepth,
                     [](const CCountry *owner, const CArea *area) {
                         return IsFriendly(owner, area);
                     }, true);
}

int EnemySupportHp(const CCountry *country, int areaId, int maxDepth) {
    return SupportHp(country, areaId, maxDepth,
                     [](const CCountry *owner, const CArea *area) {
                         return IsIncomingEnemy(owner, area);
                     }, false);
}

bool HasSufficientAirborneSupport(int friendlySupportHp, int enemySupportHp) {

    if (enemySupportHp <= 100) return true;
    return friendlySupportHp >= 140 &&
           static_cast<long long>(friendlySupportHp) * 2 >= enemySupportHp;
}

int CountAdjacentEnemyAreas(const CCountry *country, int areaId) {
    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncidentAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = PlanningArea(adjacentId);
        if ((g_Scene.CheckAdjacent(areaId, adjacentId) && IsEnemy(country, area)) ||
            (g_Scene.CheckAdjacent(adjacentId, areaId) && IsIncomingEnemy(country, area))) result++;
    }
    return result;
}

int CountCountryAirSuperiorityUnits(const CCountry *country) {
    if (country == nullptr) return 0;
    int result = 0;
    for (int areaId = 0; areaId < g_Scene.GetNumAreas(); areaId++) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr) continue;
        for (int index = 0; index < area->armyCount; index++) {
            CArmy *army = area->GetArmy(index);
            bool ownedByCountry = army != nullptr &&
                    (army->country == country ||
                     (army->country == nullptr && area->country == country));
            if (ownedByCountry && army->hp > 0 &&
                (IsFighter(army) || IsAttackAircraft(army))) result++;
        }
    }
    return result;
}

bool IsFrontline(const CCountry *country, int areaId) {
    return CountAdjacentEnemyAreas(country, areaId) > 0;
}

bool HasThreatenedRemote(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) {
        return false;
    }
    PlanningArea(area->id);
    CArea *mutableArea = const_cast<CArea *>(area);
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = mutableArea->GetArmy(index);
        if (army != nullptr && army->hp > 0 && IsRemote(army))
            return AdjacentEnemyHp(country, area->id) > 0;
    }
    return false;
}

static int ComputeUnitStrategicValue(const CArmy *army) {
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
    const int result = static_cast<int>(std::max(0LL, std::min<long long>(INT_MAX, value)));
    return result;
}

int UnitStrategicValue(const CArmy *army) {
    if(!army||!army->basicAbilities)return 0;
    return ReadArmyValue(g_planningUnitValue,army,ComputeUnitStrategicValue);
}

static bool IsEmergencyResourceState(CCountry *country) {
    if (country == nullptr) return false;

    long long moneyNet = static_cast<long long>(PlanningIncome(country, false)) -
                         PlanningMaintenanceCost(country, false);
    long long industryNet = static_cast<long long>(PlanningIncome(country, true)) -
                             PlanningMaintenanceCost(country, true);
    return moneyNet < 0 || industryNet < 0;
}

static bool ShouldHoardForAmbush(CCountry *country) {
    if (country == nullptr) return false;
    if (g_planningDepth > 0) {
        auto found = g_planningHoard.find(country);
        if (found != g_planningHoard.end()) return found->second;
    }
    int threatenedAreas = 0;
    int superiorAreas = 0;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->armyCount <= 0) continue;
        int enemyHp = AdjacentEnemyHp(country, areaId);
        if (enemyHp <= 0) continue;
        threatenedAreas++;
        int ownHp = AreaArmyHp(area);
        if (static_cast<long long>(ownHp) * 2 >= static_cast<long long>(enemyHp) * 3) {
            superiorAreas++;
        }
    }

    const bool result = threatenedAreas > 0 && superiorAreas * 2 < threatenedAreas &&
                        !IsEmergencyResourceState(country);
    if (g_planningDepth > 0) g_planningHoard.emplace(country, result);
    return result;
}

bool CanAffordCardWithReserve(CCountry *country, CardDef *card, bool emergency) {
    if (country == nullptr || card == nullptr) return false;
    int price = std::max(0, country->GetCardPrice(card));
    int industry = std::max(0, country->GetCardIndustry(card));
    if (price > country->money || industry > country->industry) return false;

    int moneyUpkeep = PlanningMaintenanceCost(country, false);
    int industryUpkeep = PlanningMaintenanceCost(country, true);

    if (card->relatedArmyId >= 0) {
        ArmyDef *armyDef = CObjectDef::Instance()->GetArmyDef(
                card->relatedArmyId, country->name);
        bool persistentUnit = card->type == ARMY_TYPE_CARD || card->type == NAVY_TYPE_CARD ||
                              (card->type == AIR_FORCE_TYPE_CARD &&
                               card->id == AIRBORNE_FORCE_CARD);

        if (!persistentUnit && card->type == AIR_FORCE_TYPE_CARD && armyDef != nullptr) {
            persistentUnit = armyDef->hp > 0 || armyDef->IsTransport();
        }
        if (armyDef != nullptr && persistentUnit) {
            int unitPrice = std::max(0, country->GetCardPrice(card));
            int unitIndustry = std::max(0, country->GetCardIndustry(card));
            if (IsUnitMaintenanceMoneyEnabled()) {
                long long projected =
                        (static_cast<long long>(unitPrice) * GetUnitMaintenanceMoneyRate() + 99) / 100;
                moneyUpkeep = static_cast<int>(std::min<long long>(
                        INT_MAX, static_cast<long long>(moneyUpkeep) + projected));
            }
            if (IsUnitMaintenanceIndustryEnabled()) {
                long long projected =
                        (static_cast<long long>(unitIndustry) * GetUnitMaintenanceIndustryRate() + 99) / 100;
                industryUpkeep = static_cast<int>(std::min<long long>(
                        INT_MAX, static_cast<long long>(industryUpkeep) + projected));
            }
        }
    }
    int moneyIncome = std::max(0, PlanningIncome(country, false));
    int industryIncome = std::max(0, PlanningIncome(country, true));
    int moneyDeficit = std::max(0, moneyUpkeep - moneyIncome);
    int industryDeficit = std::max(0, industryUpkeep - industryIncome);
    int moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(moneyDeficit) * (emergency ? 1 : 2)));
    int industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(industryDeficit) * (emergency ? 1 : 2)));
    if (!emergency && ShouldHoardForAmbush(country)) {
        if (price > 0 || moneyUpkeep > 0) {
            moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(moneyReserve) +
                    std::max(50LL, static_cast<long long>(moneyUpkeep) * 2)));
        }
        if (industry > 0 || industryUpkeep > 0) {
            industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(industryReserve) +
                    std::max(25LL, static_cast<long long>(industryUpkeep) * 2)));
        }
    }

    long long moneyAfter = static_cast<long long>(country->money) - price;
    long long industryAfter = static_cast<long long>(country->industry) - industry;
    long long moneyThreshold = std::max(100LL,
            4LL * std::max(moneyUpkeep, moneyReserve));
    long long industryThreshold = std::max(100LL,
            4LL * std::max(industryUpkeep, industryReserve));
    bool abundantMoney = static_cast<long long>(country->money) >=
                         static_cast<long long>(price) + moneyThreshold;
    bool abundantIndustry = static_cast<long long>(country->industry) >=
                            static_cast<long long>(industry) + industryThreshold;
    if (abundantMoney && abundantIndustry) return true;
    if (moneyAfter < moneyReserve || industryAfter < industryReserve) return false;
    if (!emergency && IsEmergencyResourceState(country)) {
        return moneyAfter >= moneyReserve + moneyUpkeep &&
               industryAfter >= industryReserve + industryUpkeep;
    }
    return true;
}

void ClearAttackCandidateMarks() {
    g_attackCandidateMarks.clear();
}

void MarkAttackCandidate(int areaId, int targetAreaId, int armyIndex) {
    if (areaId < 0 || targetAreaId < 0 || armyIndex < 0) return;
    g_attackCandidateMarks.emplace(areaId, targetAreaId, armyIndex);
}

bool IsMarkedAttackCandidate(int areaId, int targetAreaId, int armyIndex) {
    return g_attackCandidateMarks.find(
            std::make_tuple(areaId, targetAreaId, armyIndex)) != g_attackCandidateMarks.end();
}

}

namespace AIStrategy {
namespace {
struct BattleEstimate : CombatForecast {
    int gain = 0;
    int loss = 0;
};
struct PlannedAttack {
    CArea *source;
    CArea *target;
    CArmy *army;
    BattleEstimate estimate;
};
std::map<CArmy *, std::vector<std::pair<int, int>>> g_tacticalAttacks;
std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;
using BattleKey = std::tuple<CArea *, CArmy *, CArea *, CArea *, CArmy *, int, int, int, int>;
struct BattleKeyHash {
    template<typename T> static void Add(size_t &value,const T &part) {
        value^=std::hash<T>()(part)+size_t(0x9e3779b9)+(value<<6)+(value>>2);
    }
    size_t operator()(const BattleKey &key) const {
        size_t value=0;
        Add(value,std::get<0>(key));Add(value,std::get<1>(key));Add(value,std::get<2>(key));
        Add(value,std::get<3>(key));Add(value,std::get<4>(key));Add(value,std::get<5>(key));
        Add(value,std::get<6>(key));Add(value,std::get<7>(key));Add(value,std::get<8>(key));
        return value;
    }
};
struct CachedBattle {
    PlanningDependency dependency;
    BattleEstimate value;
    std::list<BattleKey>::iterator age;
};
std::unordered_map<BattleKey, CachedBattle, BattleKeyHash> battleCache;
std::list<BattleKey> battleAges;
std::uint64_t battleEpoch = 0;

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
    std::vector<int> candidates;
    CCountry *attacker = army->country != nullptr ? army->country : source->country;
    if (!GetPlanningTargets(attacker).attackable) return candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) {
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
                !g_Scene.CheckAttackableFrom(source->id, position->id, id, index);
    }), candidates.end());
    return candidates;
}

int DamageValue(CArmy *army, int damage) {
    if (army == nullptr || army->hp <= 0) return 0;
    return static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(army->hp, damage)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
}

DamageOdds ArmyDamage(CArmy *army, int extra, int defence, int targetDice, float multiplier, int hp, int targetHp) {
    return PredictDiceDamage(army->basicAbilities->minAttack, army->basicAbilities->maxAttack,
        army->GetNumDices(hp), extra, defence, targetDice, multiplier, targetHp);
}

BattleEstimate EstimateBattle(CArea *source, CArmy *army, CArea *target, CArea *position = nullptr,
                              CArmy *defender = nullptr, int attackerHp = -1, int defenderHp = -1,
                              int extraAttack = 0, int extraDefense = 0) {
    BattleEstimate result;
    if (position == nullptr) position = source;
    if (!defender) defender = target->GetArmy(0);
    if (defender == nullptr || defender->basicAbilities == nullptr) return result;
    if (attackerHp < 0) attackerHp = army->hp;
    if (defenderHp < 0) defenderHp = defender->hp;
    if (battleEpoch != PlanningEpoch()) { battleCache.clear(); battleAges.clear(); battleEpoch = PlanningEpoch(); }
    const BattleKey key{source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense};
    auto found = battleCache.find(key);
    if (found == battleCache.end()) {
        if (battleCache.size() >= 8192) { battleCache.erase(battleAges.front()); battleAges.pop_front(); }
        found = battleCache.emplace(std::piecewise_construct, std::forward_as_tuple(key), std::tuple<>()).first;
        battleAges.push_back(key); found->second.age = --battleAges.end();
    } else battleAges.splice(battleAges.end(), battleAges, found->second.age);
    // LLM observations do not open a local planning epoch; always read their live state.
    if (g_planningDepth > 0 && found->second.dependency.Valid()) return found->second.value;
    PlanningReadScope scope(found->second.dependency);
    PlanningArea(source->id); PlanningArea(position->id); PlanningArea(target->id);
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
        float rate, counterRate;
        std::tie(attack, defence, rate) = fight.GetAttackDmgParameters(army, defender, source, target);
        std::tie(counterAttack, counterDefence, counterRate) = fight.GetCounterDmgParameters(army, defender, position, target);
        attack += GetAreaAttackBonus(position) - GetAreaAttackBonus(source) + extraAttack;
        defence += GetAreaDefenseBonus(position) - GetAreaDefenseBonus(source) + extraDefense;
        const auto attackOdds = ArmyDamage(army, attack, counterDefence, defender->GetNumDices(defenderHp), rate, attackerHp, defenderHp);
        result.damage = attackOdds.mean; result.safeDamage = attackOdds.safe; result.killChance = attackOdds.lethalLower;
        fight.CheckCounter(army, defender, target);
        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            const auto counterOdds = ArmyDamage(defender, counterAttack, defence, army->GetNumDices(attackerHp), counterRate, defenderHp, attackerHp);
            result.counter = counterOdds.mean; result.counterRisk = counterOdds.upper; result.deathChance = counterOdds.lethalUpper;
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defenderHp &&
                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender)) {
                const auto second = ArmyDamage(defender, counterAttack, defence,
                    army->GetNumDices(std::max(1, attackerHp - result.counter)), counterRate,
                    std::max(1, defenderHp - result.damage), std::max(1, attackerHp - result.counter));
                result.counter = static_cast<int>(std::min(1000000LL, result.counter + static_cast<long long>(second.mean)));
                result.counterRisk = static_cast<int>(std::min(1000000LL, result.counterRisk + static_cast<long long>(second.upper)));
                result.deathChance = std::min(1.0, result.deathChance + second.lethalUpper);
            }
        }
    }
    result.gain = DamageValue(defender, result.damage);
    result.loss = DamageValue(army, result.counter);
    if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0.0f) {
        for (int i = 1; i < target->armyCount; ++i) {
            const float rate = std::max(0.0f, 1.0f - i / ability->stackSplashFalloff);
            CArmy *victim = target->GetArmy(i);
            const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, target) /
                GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
            result.gain += DamageValue(victim, static_cast<int>(result.damage * rate * waterRate));
        }
    }
    if (ability->adjacentSplashPercent > 0) {
        const int splash = static_cast<int>(std::min(1000000LL,
                (static_cast<long long>(result.damage) * ability->adjacentSplashPercent + 99) / 100));
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(target->id); ++i) {
            CArea *area = PlanningArea(g_Scene.GetAdjacentAreaID(target->id, i));
            if (area == nullptr || !area->info.enable || area == position || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                if (area == source && area->GetArmy(j) == army) continue;
                CArmy *victim = area->GetArmy(j);
                const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, area) /
                    GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                const int value = DamageValue(victim, static_cast<int>(splash * waterRate));
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
        }
    }
    found->second.value = result;
    return result;
}

int AreaPower(CArea *area, CArmy *excluded = nullptr) {
    int value = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (army != excluded) value += ArmyPower(army);
    }
    return value;
}

int IncomingPower(CCountry *country, CArea *target) {
    return ExpectedEnemyPower(country, target->id);
}

int RestValue(CArea *area, CArmy *army, int remainingMovement) {
    if (remainingMovement <= 0 || army->hp >= army->GetMaxStrength()) return 0;
    const int recovery = GetAreaRestReplenishment(area, army);
    int passiveRecovery = GetArmyAbility(army->level)->turnRecovery;
    if (army->HasCard(COMMANDER) && area->country != nullptr)
        passiveRecovery = std::max(passiveRecovery,
                GetCommanderAbility(area->country->GetCommanderLevel())->armyAbility.turnRecovery);
    const int missing = std::max(0, army->GetMaxStrength() - army->hp - std::max(0, passiveRecovery));
    const int benefit = static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(missing, recovery)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
    const int hpPercent = army->hp * 100 / std::max(1, army->GetMaxStrength());
    return std::min(500, benefit * (hpPercent < 35 ? 4 : hpPercent < 60 ? 2 : 1));
}

int SafeRestValue(CArea *area, CArmy *army, int remainingMovement, int power) {
    const int threat = IncomingPower(area->country, area);
    return static_cast<int>(static_cast<long long>(RestValue(area, army, remainingMovement)) *
            std::max(0, power - threat) / std::max(1, power));
}

int AttackValue(CArea *source, CArea *position, CArmy *army, CArea *target,
                const BattleEstimate &forecast) {
    CArmy *defender = target->GetArmy(0);
    ArmyDef *ability = army->basicAbilities;
    int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
    const bool kill = forecast.killChance >= 0.90;
    const bool survives = forecast.deathChance <= 0.10;
    score += static_cast<int>((240 + VictoryAttackValue(defender)) * forecast.killChance);
    score -= static_cast<int>((300 + UnitStrategicValue(army) + VictoryArmyValue(army) * 2) * forecast.deathChance);
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    if (IsRemote(army)) {
        CArmy *removed = target->armyCount == 1 && CanGuaranteeKill(army, position, defender, target) ? defender : nullptr;
        // Spending the last movement on harmless fire must not hide next-turn contact losses.
        auto screen = rangedSafety.BestScreen(position, army, removed);
        score -= rangedSafety.Risk(position, army, screen ? screen : army, nullptr, removed) * 6;
    }
    if (position == source && forecast.counter > 0) {
        const int damageRisk=DefenseDamageRisk(source,army,std::max(0,army->hp-forecast.counter),
            kill&&target->armyCount==1?target->id:-1);
        score -= damageRisk;
    }
    const int defendingHp=std::max(1,target->calcAreaArmyHp(false));
    score += static_cast<int>(AreaObjectiveValue(source->country,target)*
        static_cast<long long>(std::min(defendingHp,forecast.damage))/defendingHp);
    if (kill && survives && ability->retainMovementOnKill && target->armyCount > 1 &&
        ability->stackSplashFalloff <= 0 &&
        !(target->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement)) {
        const int savedMovement = std::min(army->movement, std::max(0, ability->attackCost));
        if (savedMovement > 0)
            score += std::min(300, savedMovement * 60 + UnitStrategicValue(target->GetArmy(1)) / 4);
    }
    if (kill && survives && target->armyCount == 1 && ability->canOccupy &&
        !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
        position->info.sea == target->info.sea) {
        const int survivingPower = static_cast<int>(static_cast<long long>(ArmyPower(army)) *
                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, EnemyPowerAfterCapture(source->country, target->id, target->id) - survivingPower);
        score += AreaObjectiveValue(source->country, target) + CapturedThreatRelief(source->country, target->id);
        score -= static_cast<int>((AreaObjectiveValue(source->country, target) + UnitStrategicValue(army)) *
            static_cast<long long>(exposed) / std::max(1, exposed + survivingPower));
        if (position == source) {
            const int oldThreat = ExpectedEnemyPower(source->country, source->id);
            const int newThreat = EnemyPowerAfterCapture(source->country, source->id, target->id);
            const int exposure = DepartureRisk(source, army) + AssignedActionCost(army, target->id);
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
        source->info.sea==target->info.sea;
    const bool relievesGuard=reliableKill&&GarrisonTransfer(army,source->id)&&
        DefenseAllowsDeparture(source,{army},target->id);
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&!relievesGuard)return 0;
    const bool guaranteed=target->armyCount==1&&CanGuaranteeKill(army,source,target->GetArmy(0),target);
    const int risk=DefenseDamageRisk(source,army,mayAdvance||retreats?0:std::max(0,army->hp-forecast.counterRisk),
        guaranteed?target->id:-1);
    if (risk > 0) return 0;
    if (IsRemote(army)) {
        CArmy *removed = target->armyCount == 1 && CanGuaranteeKill(army, source, target->GetArmy(0), target) ? target->GetArmy(0) : nullptr;
        auto screen = rangedSafety.BestScreen(source, army, removed);
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.Damage(source, army, screen ? screen : army, nullptr, removed);
        if (after > before && after * 4 >= army->hp) return std::min(value, 0);
        // In a trapped position allow useful fire; if a safer firing/escape position exists, move first.
        if (!screen && after * 2 >= army->hp && after >= before) {
            std::vector<std::pair<int,int>> directMoves;
            const std::vector<std::pair<int,int>> *moves;
            if (g_planningDepth > 0 && army->active)
                moves = &PlanningReachableMoves(source->id, source->GetArmyIdx(army));
            else {
                directMoves = GetAreaReachableMoves(source->id, source->GetArmyIdx(army));
                moves = &directMoves;
            }
            for (const auto &move : *moves) {
                auto destination = g_Scene.GetArea(move.first);
                auto guard = rangedSafety.BestScreen(destination, army);
                if (rangedSafety.Damage(destination, army, guard ? guard : army) < after)
                    return std::min(value, 0);
            }
        }
    }
    return value;
}
}

static int ComputeArmyPower(const CArmy *value) {
    CArmy *army=const_cast<CArmy *>(value);
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    const auto ability = army->basicAbilities;
    int attackBonus = GetArmyAbility(army->level)->attack + GetArmyEventAttackBonus(army);
    int defenseBonus = GetArmyAbility(army->level)->defence + GetArmyEventDefenceBonus(army);
    if (army->HasCard(COMMANDER) && army->country) {
        const auto commander = GetCommanderAbility(army->country->GetCommanderLevel());
        attackBonus += std::max(0, commander->armyAbility.attack - GetArmyAbility(army->level)->attack);
        defenseBonus += std::max(0, commander->armyAbility.defence - GetArmyAbility(army->level)->defence);
    }
    if (army->HasCard(ASSAULT)) ++attackBonus;
    if (army->HasCard(DEFENCE)) ++defenseBonus;
    const double fire = std::max(0.0, (ability->minAttack + ability->maxAttack) * 0.5 + attackBonus) *
        army->GetNumDices() * std::max(0.0f, ability->attackMultiplier);
    const double endurance = (army->hp + std::max(0, defenseBonus) * army->GetNumDices() * 3) /
        std::max(0.1f, ability->receivedDamageMultiplier);
    const int result = static_cast<int>(std::min(1000000.0, endurance + fire *
        (ability->retainMovementOnKill ? 5 : 4)));
    return result;
}

int ArmyPower(CArmy *army) {
    if(!army||!army->basicAbilities||army->hp<=0)return 0;
    if(army->IsTransport())return army->hp/4;
    return ReadArmyValue(g_planningArmyPower,army,ComputeArmyPower);
}
"############], after: r############"int ReadArmyValue(std::unordered_map<const CArmy *,CachedArmyValue> &values,const CArmy *army,
                  int (*calculate)(const CArmy *)) {
    // Source-area changes also invalidate callers that read the surrounding stack.
    if(g_planningDepth<=0)return calculate(army);
    if(g_armyValueEpoch!=AIStrategy::PlanningEpoch()) {
        g_planningArmyPower.clear();g_planningUnitValue.clear();g_armyValueEpoch=AIStrategy::PlanningEpoch();
    }
    auto found=values.find(army);
    if(found==values.end()) {
        if(values.size()>=8192)values.erase(values.begin());
        found=values.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    const int source=AIStrategy::PlanningArmyArea(const_cast<CArmy *>(army));
    if(source<0)return calculate(army);
    AIStrategy::PlanningReadScope read(cached.dependency);
    AIStrategy::PlanningArea(source);AIStrategy::WatchPlanningRules();
    cached.value=calculate(army);return cached.value;
}

struct PlanningTargets {
    bool strategic = false;
    bool attackable = false;
};
std::map<CCountry *, PlanningTargets> g_planningTargets;

PlanningTargets GetPlanningTargets(CCountry *country) {
    if (g_planningDepth > 0) {
        auto found = g_planningTargets.find(country);
        if (found != g_planningTargets.end()) return found->second;
    }
    PlanningTargets result;
    for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || !area->info.enable) continue;
        result.strategic = result.strategic || AIStrategy::IsEnemy(country, area) ||
            (area->armyCount == 0 && area->country != country && !AIStrategy::IsFriendly(country, area) &&
             CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
        if (!result.attackable && area->armyCount > 0)
            result.attackable = CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(area),
                                                        IsDiplomacyAiControlled(country));
        if (result.strategic && result.attackable) break;
    }
    if (g_planningDepth > 0) g_planningTargets.emplace(country, result);
    return result;
}

int PlanningIncome(CCountry *country, bool industry) {
    const auto key = std::make_pair(country, industry);
    if (g_planningDepth > 0) {
        auto found = g_planningIncome.find(key);
        if (found != g_planningIncome.end()) return found->second;
    }
    const int value = industry ? country->GetIndustrys() : country->GetTaxes();
    if (g_planningDepth > 0) g_planningIncome.emplace(key, value);
    return value;
}

int PlanningMaintenanceCost(CCountry *country, bool industry) {
    if (g_planningDepth == 0) return GetCountryUnitMaintenanceCost(country, industry);
    const auto key = std::make_pair(country, industry);
    auto found = g_planningMaintenance.find(key);
    if (found == g_planningMaintenance.end())
        found = g_planningMaintenance.emplace(key, GetCountryUnitMaintenanceCost(country, industry)).first;
    return found->second;
}

bool IsSameSide(const CCountry *first, const CCountry *second) {
    if (first == nullptr || second == nullptr) return false;
    if (first == second) return true;
    if (IsDiplomacyEnabled()) return AreDiplomaticAllies(first, second);
    return first->alliance == second->alliance &&
           first->alliance != NEUTRAL && first->alliance != NO_BELONGING;
}

bool IsValidAreaId(int areaId) {
    return areaId >= 0 && areaId < g_Scene.GetNumAreas();
}

std::string LowerTypeName(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return std::string();
    const char *name = GetArmyDefTypeName(army->basicAbilities);
    if (name == nullptr) return std::string();
    std::string result(name);
    for (char &value: result) {
        value = static_cast<char>(std::tolower(static_cast<unsigned char>(value)));
    }
    return result;
}

int AreaArmyHp(const CArea *area) {
    return area == nullptr ? 0 : std::max(0, const_cast<CArea *>(area)->calcAreaArmyHp(false));
}

int AreaLandArmyHp(const CArea *area) {
    if (area == nullptr) return 0;
    CArea *mutableArea = const_cast<CArea *>(area);
    int result = 0;
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = mutableArea->GetArmy(index);
        if (AIStrategy::IsLandCombat(army)) {
            result += std::max(0, army->hp);
        }
    }
    return result;
}

template<typename Predicate>
int SupportHp(const CCountry *country, int areaId, int maxDepth, Predicate predicate,
              bool landOnly) {
    if (country == nullptr || !IsValidAreaId(areaId) || maxDepth < 0) return 0;
    struct Scratch {
        std::vector<int> distances,pending;
        std::vector<unsigned int> visited;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &distances=scratch.distances,&pending=scratch.pending;
    auto &visited=scratch.visited;
    auto &generation=scratch.generation;
    const size_t count = static_cast<size_t>(g_Scene.GetNumAreas());
    distances.resize(count);
    visited.resize(count, 0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        generation = 1;
    }
    pending.clear();
    size_t head = 0;
    distances[areaId] = 0;
    visited[areaId] = generation;
    pending.push_back(areaId);
    int result = 0;
    while (head < pending.size()) {
        int current = pending[head++];
        CArea *area = g_Scene.GetArea(current);
        if (area != nullptr && predicate(country, area)) {
            result += landOnly ? AreaLandArmyHp(area) : AreaArmyHp(area);
        }
        if (distances[current] >= maxDepth) continue;

        for (int next : GetIncomingAdjacentAreaIDs(&g_Scene, current)) {
            if (!IsValidAreaId(next) || visited[next] == generation) continue;

            CArea *nextArea = g_Scene.GetArea(next);
            if (landOnly && (nextArea == nullptr || nextArea->info.sea ||
                             AIStrategy::IsEnemy(country, nextArea))) continue;
            distances[next] = distances[current] + 1;
            visited[next] = generation;
            pending.push_back(next);
        }
    }
    return result;
}

}

namespace AIStrategy {
namespace { RangedSafety rangedSafety; }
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
        mutableArmy->IsTransport()) return false;
    return army->basicAbilities->id == ROCKET ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ARTILLERY ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET ||
           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE ||
           army->basicAbilities->UsesCombatRadius();
}

bool IsAirCombat(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    return mutableArmy != nullptr && mutableArmy->IsAirForce() && !mutableArmy->IsTransport();
}

bool IsFighter(const CArmy *army) {
    if (!IsAirCombat(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("fighter") != std::string::npos ||
           name.find("interceptor") != std::string::npos ||
           name.find("战斗机") != std::string::npos ||
           name.find("截击机") != std::string::npos;
}

bool IsAttackAircraft(const CArmy *army) {
    if (!IsAirCombat(army) || IsBomber(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("attack") != std::string::npos ||
           name.find("strike") != std::string::npos ||
           name.find("攻击机") != std::string::npos ||
           name.find("强击机") != std::string::npos ||
           (army->basicAbilities != nullptr && army->basicAbilities->id == AIRSTRIKE_ARMY);
}

bool IsBomber(const CArmy *army) {
    if (!IsAirCombat(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("bomber") != std::string::npos ||
           name.find("轰炸机") != std::string::npos ||
           (army->basicAbilities != nullptr && army->basicAbilities->id == BOMBER_ARMY);
}

bool IsSubmarine(const CArmy *army) {
    std::string name = LowerTypeName(army);
    return name.find("submarine") != std::string::npos || name == "sub" ||
           name.find("潜艇") != std::string::npos;
}

bool IsMachineGun(const CArmy *army) {
    return army != nullptr && IsMachineGun(army->basicAbilities);
}

bool IsMachineGun(const ArmyDef *armyDef) {
    if (armyDef == nullptr) return false;
    const char *typeName = GetArmyDefTypeName(const_cast<ArmyDef *>(armyDef));
    std::string name = typeName != nullptr ? typeName : "";
    for (char &value: name) {
        value = static_cast<char>(std::tolower(static_cast<unsigned char>(value)));
    }
    return name.find("machinegun") != std::string::npos ||
           name.find("machine gun") != std::string::npos ||
           name.find("machine-gun") != std::string::npos ||
           name.find("machine_gun") != std::string::npos ||
           name.find("机枪") != std::string::npos ||
           name == "mg";
}

bool IsInfantry(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    if (army->basicAbilities->id == INFANTRY || army->basicAbilities->id == ELITE_INFANTRY)
        return true;
    std::string name = LowerTypeName(army);
    return name.find("infantry") != std::string::npos ||
           name.find("步兵") != std::string::npos;
}

bool IsHighValue(const CArmy *army) {
    // Expansion reuse requires these unit traits to be independent of cash and remote territory.
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy->HasCard(COMMANDER)) return true;

    if (mutableArmy->IsTransport()) return false;
    switch (army->basicAbilities->id) {
        case TANK:
        case HEAVY_TANK:
        case CRUISER:
        case BATTLESHIP:
        case AIRCRAFT_CARRIER:
            return true;
        default:
            break;
    }
    std::string name = LowerTypeName(army);
    return name.find("tank") != std::string::npos ||
           name.find("battleship") != std::string::npos ||
           name.find("carrier") != std::string::npos ||
           name.find("cruiser") != std::string::npos ||
           name.find("坦克") != std::string::npos ||
           name.find("战列舰") != std::string::npos ||
           name.find("航母") != std::string::npos ||
           name.find("航空母舰") != std::string::npos ||
           name.find("巡洋舰") != std::string::npos || army->level >= 3;
}

bool IsLowValue(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (!IsLandCombat(army)) return false;
    if (mutableArmy->HasCard(ASSAULT) || mutableArmy->HasCard(DEFENCE) ||
        mutableArmy->HasCard(COMMANDER)) return false;

    if (army->level >= 3) return false;

    std::string name = LowerTypeName(army);
    if (army->basicAbilities->id == ELITE_INFANTRY ||
        name.find("elite") != std::string::npos ||
        name.find("精英") != std::string::npos) return false;
    if (IsInfantry(army)) return true;
    if (name.find("cavalry") != std::string::npos ||
        name.find("horse") != std::string::npos ||
        name.find("骑兵") != std::string::npos) return true;
    if (army->basicAbilities->id == PANZER || army->basicAbilities->id == ARTILLERY ||
        army->basicAbilities->id == ROCKET || IsMachineGun(army)) return false;
    return army->level <= 1 && army->basicAbilities->canOccupy &&
           army->basicAbilities->maxAttack <= 4;
}

// Campaign eligibility caches this predicate with the source stack and country rules.
bool IsLowHealth(const CArmy *army, float threshold) {
    if (army == nullptr) return false;
    int maxStrength = const_cast<CArmy *>(army)->GetMaxStrength();
    return maxStrength > 0 && static_cast<float>(army->hp) <= maxStrength * threshold;
}

bool NeedsRecovery(const CArmy *army) {
    return army && army->hp > 0 && (IsHighValue(army) || IsRemote(army)) &&
        IsLowHealth(army, 0.5f);
}

bool IsLandCombat(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);

    return mutableArmy != nullptr && !mutableArmy->IsNavy() &&
           !mutableArmy->IsAirForce() && !mutableArmy->IsTransport();
}

static int MinimumRawDamage(const CArmy *army, const CArea *armyArea) {
    if (army == nullptr || armyArea == nullptr || army->basicAbilities == nullptr) return 0;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    int dice = std::max(1, mutableArmy->GetNumDices());
    long long damage = static_cast<long long>(
            std::max(0, army->basicAbilities->minAttack)) * dice;
    ArmyAbility *levelAbility = GetArmyAbility(std::max(0, std::min(MAX_ARMY_LEVEL, army->level)));
    int abilityAttack = levelAbility != nullptr ? levelAbility->attack : 0;
    if (mutableArmy->HasCard(COMMANDER)) {
        if (armyArea->country != nullptr) {
            CommanderAbility *commander = GetCommanderAbility(
                    armyArea->country->GetCommanderLevel());
            if (commander != nullptr) {
                abilityAttack = std::max(abilityAttack, commander->armyAbility.attack);
            }
        } else {
            abilityAttack = 0;
        }
    }
    damage += static_cast<long long>(abilityAttack) * dice;
    damage += static_cast<long long>(GetArmyEventAttackBonus(mutableArmy)) * dice;
    damage += static_cast<long long>(GetAreaAttackBonus(armyArea)) * dice;
    if (mutableArmy->HasCard(ASSAULT)) damage += dice;
    if (army->morale == MORALE_HIGH) damage += dice;
    if (army->morale == MORALE_UPSET) damage -= dice;
    return static_cast<int>(std::max(0LL, std::min<long long>(INT_MAX, damage)));
}

bool CanGuaranteeKill(const CArmy *army, const CArea *armyArea,
                      const CArmy *target, const CArea *targetArea) {
    if (army == nullptr || armyArea == nullptr || target == nullptr ||
        targetArea == nullptr || target->hp <= 0 ||
        army->basicAbilities == nullptr || target->basicAbilities == nullptr) return false;

    if (army->basicAbilities->UsesAirstrikeAttack()) return false;
    ArmyAbility *targetAbility = GetArmyAbility(
            std::max(0, std::min(MAX_ARMY_LEVEL, target->level)));
    int targetDefence = targetAbility != nullptr ? targetAbility->defence : 0;
    CArmy *mutableTarget = const_cast<CArmy *>(target);
    if (mutableTarget->HasCard(COMMANDER)) {
        if (targetArea->country != nullptr) {
            CommanderAbility *commander = GetCommanderAbility(
                    targetArea->country->GetCommanderLevel());
            if (commander != nullptr) {
                targetDefence = std::max(targetDefence, commander->armyAbility.defence);
            }
        } else {
            targetDefence = 0;
        }
    }
    targetDefence += GetArmyEventDefenceBonus(mutableTarget);
    if (mutableTarget->HasCard(DEFENCE)) targetDefence++;
    targetDefence += GetAreaDefenseBonus(targetArea);
    int targetDices = std::max(1, mutableTarget->GetNumDices());
    long long damageAfterDefence = static_cast<long long>(MinimumRawDamage(army, armyArea)) -
                                   static_cast<long long>(targetDefence) * targetDices;
    double damageRate = static_cast<double>(army->basicAbilities->attackMultiplier) *
                        static_cast<double>(target->basicAbilities->receivedDamageMultiplier) *
                        static_cast<double>(GetArmyMatchupDamageMultiplier(
                                army->basicAbilities, target->basicAbilities));
    damageRate *= GetGlobalArmyCombatMultiplier(army->basicAbilities, target->basicAbilities, false);
    damageRate *= GetArmyWaterAttackMultiplier(army->basicAbilities, target->basicAbilities, targetArea);
    if (targetArea->installationType == RADAR) {
        damageRate *= army->basicAbilities->radarDamageMultiplier;
    }
    damageRate = std::max(0.0, std::min(100.0, damageRate));
    long long effectiveDamage = static_cast<long long>(damageAfterDefence * damageRate);
    if (effectiveDamage <= 0) effectiveDamage = 1;
    return effectiveDamage >= target->hp;
}

bool IsEnemy(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) return false;
    CCountry *owner = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    if (owner == nullptr || owner == country || IsSameSide(country, owner)) return false;
    if (IsDiplomacyEnabled()) return CanCountryInitiateAttack(country, owner, true);
    return owner->alliance != NEUTRAL && owner->alliance != NO_BELONGING &&
           owner->alliance != country->alliance;
}

bool IsIncomingEnemy(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) return false;
    CCountry *owner = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    if (owner == nullptr || owner == country || IsSameSide(country, owner)) return false;
    if (IsDiplomacyEnabled()) return CanCountryInitiateAttack(owner, country, true);
    return IsEnemy(country, area);
}

bool IsFriendly(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) return false;
    CCountry *owner = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    return owner != nullptr && IsSameSide(country, owner);
}

bool IsEncircled(const CArea *area) {
    if (area == nullptr) return false;
    CCountry *defender = ResolveDiplomaticAreaTarget(const_cast<CArea *>(area));
    const auto &neighbors = GetIncidentAdjacentAreaIDs(&g_Scene, area->id);
    if (defender == nullptr || neighbors.empty()) return false;
    for (int adjacentId : neighbors) {
        CArea *adjacent = g_Scene.GetArea(adjacentId);
        CCountry *occupant = ResolveDiplomaticAreaTarget(adjacent);
        if (adjacent == nullptr || occupant == nullptr || IsSameSide(defender, occupant)) {
            return false;
        }
        if (IsDiplomacyEnabled()) {
            if (GetDiplomaticRelation(defender, occupant) != DIPLOMACY_RELATION_WAR) {
                return false;
            }
        } else {
            if (occupant->alliance == NEUTRAL || occupant->alliance == NO_BELONGING ||
                defender->alliance == occupant->alliance) return false;
        }
        if ((adjacent->info.areaType == CAPITAL ||
             adjacent->info.areaType == LARGE_CITY) && adjacent->armyCount <= 0) {
            return false;
        }
    }
    return true;
}

int AdjacentEnemyHp(const CCountry *country, int areaId) {
    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = PlanningArea(adjacentId);
        if (IsIncomingEnemy(country, area)) result += AreaArmyHp(area);
    }
    return result;
}

int FriendlyLandSupportHp(const CCountry *country, int areaId, int maxDepth) {
    return SupportHp(country, areaId, maxDepth,
                     [](const CCountry *owner, const CArea *area) {
                         return IsFriendly(owner, area);
                     }, true);
}

int EnemySupportHp(const CCountry *country, int areaId, int maxDepth) {
    return SupportHp(country, areaId, maxDepth,
                     [](const CCountry *owner, const CArea *area) {
                         return IsIncomingEnemy(owner, area);
                     }, false);
}

bool HasSufficientAirborneSupport(int friendlySupportHp, int enemySupportHp) {

    if (enemySupportHp <= 100) return true;
    return friendlySupportHp >= 140 &&
           static_cast<long long>(friendlySupportHp) * 2 >= enemySupportHp;
}

int CountAdjacentEnemyAreas(const CCountry *country, int areaId) {
    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncidentAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = PlanningArea(adjacentId);
        if ((g_Scene.CheckAdjacent(areaId, adjacentId) && IsEnemy(country, area)) ||
            (g_Scene.CheckAdjacent(adjacentId, areaId) && IsIncomingEnemy(country, area))) result++;
    }
    return result;
}

int CountCountryAirSuperiorityUnits(const CCountry *country) {
    if (country == nullptr) return 0;
    int result = 0;
    for (int areaId = 0; areaId < g_Scene.GetNumAreas(); areaId++) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr) continue;
        for (int index = 0; index < area->armyCount; index++) {
            CArmy *army = area->GetArmy(index);
            bool ownedByCountry = army != nullptr &&
                    (army->country == country ||
                     (army->country == nullptr && area->country == country));
            if (ownedByCountry && army->hp > 0 &&
                (IsFighter(army) || IsAttackAircraft(army))) result++;
        }
    }
    return result;
}

bool IsFrontline(const CCountry *country, int areaId) {
    return CountAdjacentEnemyAreas(country, areaId) > 0;
}

bool HasThreatenedRemote(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr) {
        return false;
    }
    PlanningArea(area->id);
    CArea *mutableArea = const_cast<CArea *>(area);
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = mutableArea->GetArmy(index);
        if (army != nullptr && army->hp > 0 && IsRemote(army))
            return AdjacentEnemyHp(country, area->id) > 0;
    }
    return false;
}

static int ComputeUnitStrategicValue(const CArmy *army) {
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
    const int result = static_cast<int>(std::max(0LL, std::min<long long>(INT_MAX, value)));
    return result;
}

int UnitStrategicValue(const CArmy *army) {
    if(!army||!army->basicAbilities)return 0;
    return ReadArmyValue(g_planningUnitValue,army,ComputeUnitStrategicValue);
}

static bool IsEmergencyResourceState(CCountry *country) {
    if (country == nullptr) return false;

    long long moneyNet = static_cast<long long>(PlanningIncome(country, false)) -
                         PlanningMaintenanceCost(country, false);
    long long industryNet = static_cast<long long>(PlanningIncome(country, true)) -
                             PlanningMaintenanceCost(country, true);
    return moneyNet < 0 || industryNet < 0;
}

static bool ShouldHoardForAmbush(CCountry *country) {
    if (country == nullptr) return false;
    if (g_planningDepth > 0) {
        auto found = g_planningHoard.find(country);
        if (found != g_planningHoard.end()) return found->second;
    }
    int threatenedAreas = 0;
    int superiorAreas = 0;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->armyCount <= 0) continue;
        int enemyHp = AdjacentEnemyHp(country, areaId);
        if (enemyHp <= 0) continue;
        threatenedAreas++;
        int ownHp = AreaArmyHp(area);
        if (static_cast<long long>(ownHp) * 2 >= static_cast<long long>(enemyHp) * 3) {
            superiorAreas++;
        }
    }

    const bool result = threatenedAreas > 0 && superiorAreas * 2 < threatenedAreas &&
                        !IsEmergencyResourceState(country);
    if (g_planningDepth > 0) g_planningHoard.emplace(country, result);
    return result;
}

bool CanAffordCardWithReserve(CCountry *country, CardDef *card, bool emergency) {
    if (country == nullptr || card == nullptr) return false;
    int price = std::max(0, country->GetCardPrice(card));
    int industry = std::max(0, country->GetCardIndustry(card));
    if (price > country->money || industry > country->industry) return false;

    int moneyUpkeep = PlanningMaintenanceCost(country, false);
    int industryUpkeep = PlanningMaintenanceCost(country, true);

    if (card->relatedArmyId >= 0) {
        ArmyDef *armyDef = CObjectDef::Instance()->GetArmyDef(
                card->relatedArmyId, country->name);
        bool persistentUnit = card->type == ARMY_TYPE_CARD || card->type == NAVY_TYPE_CARD ||
                              (card->type == AIR_FORCE_TYPE_CARD &&
                               card->id == AIRBORNE_FORCE_CARD);

        if (!persistentUnit && card->type == AIR_FORCE_TYPE_CARD && armyDef != nullptr) {
            persistentUnit = armyDef->hp > 0 || armyDef->IsTransport();
        }
        if (armyDef != nullptr && persistentUnit) {
            int unitPrice = std::max(0, country->GetCardPrice(card));
            int unitIndustry = std::max(0, country->GetCardIndustry(card));
            if (IsUnitMaintenanceMoneyEnabled()) {
                long long projected =
                        (static_cast<long long>(unitPrice) * GetUnitMaintenanceMoneyRate() + 99) / 100;
                moneyUpkeep = static_cast<int>(std::min<long long>(
                        INT_MAX, static_cast<long long>(moneyUpkeep) + projected));
            }
            if (IsUnitMaintenanceIndustryEnabled()) {
                long long projected =
                        (static_cast<long long>(unitIndustry) * GetUnitMaintenanceIndustryRate() + 99) / 100;
                industryUpkeep = static_cast<int>(std::min<long long>(
                        INT_MAX, static_cast<long long>(industryUpkeep) + projected));
            }
        }
    }
    int moneyIncome = std::max(0, PlanningIncome(country, false));
    int industryIncome = std::max(0, PlanningIncome(country, true));
    int moneyDeficit = std::max(0, moneyUpkeep - moneyIncome);
    int industryDeficit = std::max(0, industryUpkeep - industryIncome);
    int moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(moneyDeficit) * (emergency ? 1 : 2)));
    int industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(industryDeficit) * (emergency ? 1 : 2)));
    if (!emergency && ShouldHoardForAmbush(country)) {
        if (price > 0 || moneyUpkeep > 0) {
            moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(moneyReserve) +
                    std::max(50LL, static_cast<long long>(moneyUpkeep) * 2)));
        }
        if (industry > 0 || industryUpkeep > 0) {
            industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(industryReserve) +
                    std::max(25LL, static_cast<long long>(industryUpkeep) * 2)));
        }
    }

    long long moneyAfter = static_cast<long long>(country->money) - price;
    long long industryAfter = static_cast<long long>(country->industry) - industry;
    long long moneyThreshold = std::max(100LL,
            4LL * std::max(moneyUpkeep, moneyReserve));
    long long industryThreshold = std::max(100LL,
            4LL * std::max(industryUpkeep, industryReserve));
    bool abundantMoney = static_cast<long long>(country->money) >=
                         static_cast<long long>(price) + moneyThreshold;
    bool abundantIndustry = static_cast<long long>(country->industry) >=
                            static_cast<long long>(industry) + industryThreshold;
    if (abundantMoney && abundantIndustry) return true;
    if (moneyAfter < moneyReserve || industryAfter < industryReserve) return false;
    if (!emergency && IsEmergencyResourceState(country)) {
        return moneyAfter >= moneyReserve + moneyUpkeep &&
               industryAfter >= industryReserve + industryUpkeep;
    }
    return true;
}

void ClearAttackCandidateMarks() {
    g_attackCandidateMarks.clear();
}

void MarkAttackCandidate(int areaId, int targetAreaId, int armyIndex) {
    if (areaId < 0 || targetAreaId < 0 || armyIndex < 0) return;
    g_attackCandidateMarks.emplace(areaId, targetAreaId, armyIndex);
}

bool IsMarkedAttackCandidate(int areaId, int targetAreaId, int armyIndex) {
    return g_attackCandidateMarks.find(
            std::make_tuple(areaId, targetAreaId, armyIndex)) != g_attackCandidateMarks.end();
}

}

namespace AIStrategy {
namespace {
struct BattleEstimate : CombatForecast {
    int gain = 0;
    int loss = 0;
};
struct PlannedAttack {
    CArea *source;
    CArea *target;
    CArmy *army;
    BattleEstimate estimate;
};
std::map<CArmy *, std::vector<std::pair<int, int>>> g_tacticalAttacks;
std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;
using BattleKey = std::tuple<CArea *, CArmy *, CArea *, CArea *, CArmy *, int, int, int, int>;
struct BattleKeyHash {
    template<typename T> static void Add(size_t &value,const T &part) {
        value^=std::hash<T>()(part)+size_t(0x9e3779b9)+(value<<6)+(value>>2);
    }
    size_t operator()(const BattleKey &key) const {
        size_t value=0;
        Add(value,std::get<0>(key));Add(value,std::get<1>(key));Add(value,std::get<2>(key));
        Add(value,std::get<3>(key));Add(value,std::get<4>(key));Add(value,std::get<5>(key));
        Add(value,std::get<6>(key));Add(value,std::get<7>(key));Add(value,std::get<8>(key));
        return value;
    }
};
struct CachedBattle {
    PlanningDependency dependency;
    BattleEstimate value;
    std::list<BattleKey>::iterator age;
};
std::unordered_map<BattleKey, CachedBattle, BattleKeyHash> battleCache;
std::list<BattleKey> battleAges;
std::uint64_t battleEpoch = 0;

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
    std::vector<int> candidates;
    CCountry *attacker = army->country != nullptr ? army->country : source->country;
    if (!GetPlanningTargets(attacker).attackable) return candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) {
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
                !g_Scene.CheckAttackableFrom(source->id, position->id, id, index);
    }), candidates.end());
    return candidates;
}

int DamageValue(CArmy *army, int damage) {
    if (army == nullptr || army->hp <= 0) return 0;
    return static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(army->hp, damage)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
}

DamageOdds ArmyDamage(CArmy *army, int extra, int defence, int targetDice, float multiplier, int hp, int targetHp) {
    return PredictDiceDamage(army->basicAbilities->minAttack, army->basicAbilities->maxAttack,
        army->GetNumDices(hp), extra, defence, targetDice, multiplier, targetHp);
}

BattleEstimate EstimateBattle(CArea *source, CArmy *army, CArea *target, CArea *position = nullptr,
                              CArmy *defender = nullptr, int attackerHp = -1, int defenderHp = -1,
                              int extraAttack = 0, int extraDefense = 0) {
    BattleEstimate result;
    if (position == nullptr) position = source;
    if (!defender) defender = target->GetArmy(0);
    if (defender == nullptr || defender->basicAbilities == nullptr) return result;
    if (attackerHp < 0) attackerHp = army->hp;
    if (defenderHp < 0) defenderHp = defender->hp;
    if (battleEpoch != PlanningEpoch()) { battleCache.clear(); battleAges.clear(); battleEpoch = PlanningEpoch(); }
    const BattleKey key{source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense};
    auto found = battleCache.find(key);
    if (found == battleCache.end()) {
        if (battleCache.size() >= 8192) { battleCache.erase(battleAges.front()); battleAges.pop_front(); }
        found = battleCache.emplace(std::piecewise_construct, std::forward_as_tuple(key), std::tuple<>()).first;
        battleAges.push_back(key); found->second.age = --battleAges.end();
    } else battleAges.splice(battleAges.end(), battleAges, found->second.age);
    // LLM observations do not open a local planning epoch; always read their live state.
    if (g_planningDepth > 0 && found->second.dependency.Valid()) return found->second.value;
    PlanningReadScope scope(found->second.dependency);
    PlanningArea(source->id); PlanningArea(position->id); PlanningArea(target->id);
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
        float rate, counterRate;
        std::tie(attack, defence, rate) = fight.GetAttackDmgParameters(army, defender, source, target);
        std::tie(counterAttack, counterDefence, counterRate) = fight.GetCounterDmgParameters(army, defender, position, target);
        attack += GetAreaAttackBonus(position) - GetAreaAttackBonus(source) + extraAttack;
        defence += GetAreaDefenseBonus(position) - GetAreaDefenseBonus(source) + extraDefense;
        const auto attackOdds = ArmyDamage(army, attack, counterDefence, defender->GetNumDices(defenderHp), rate, attackerHp, defenderHp);
        result.damage = attackOdds.mean; result.safeDamage = attackOdds.safe; result.killChance = attackOdds.lethalLower;
        fight.CheckCounter(army, defender, target);
        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            const auto counterOdds = ArmyDamage(defender, counterAttack, defence, army->GetNumDices(attackerHp), counterRate, defenderHp, attackerHp);
            result.counter = counterOdds.mean; result.counterRisk = counterOdds.upper; result.deathChance = counterOdds.lethalUpper;
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defenderHp &&
                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender)) {
                const auto second = ArmyDamage(defender, counterAttack, defence,
                    army->GetNumDices(std::max(1, attackerHp - result.counter)), counterRate,
                    std::max(1, defenderHp - result.damage), std::max(1, attackerHp - result.counter));
                result.counter = static_cast<int>(std::min(1000000LL, result.counter + static_cast<long long>(second.mean)));
                result.counterRisk = static_cast<int>(std::min(1000000LL, result.counterRisk + static_cast<long long>(second.upper)));
                result.deathChance = std::min(1.0, result.deathChance + second.lethalUpper);
            }
        }
    }
    result.gain = DamageValue(defender, result.damage);
    result.loss = DamageValue(army, result.counter);
    if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0.0f) {
        for (int i = 1; i < target->armyCount; ++i) {
            const float rate = std::max(0.0f, 1.0f - i / ability->stackSplashFalloff);
            CArmy *victim = target->GetArmy(i);
            const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, target) /
                GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
            result.gain += DamageValue(victim, static_cast<int>(result.damage * rate * waterRate));
        }
    }
    if (ability->adjacentSplashPercent > 0) {
        const int splash = static_cast<int>(std::min(1000000LL,
                (static_cast<long long>(result.damage) * ability->adjacentSplashPercent + 99) / 100));
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(target->id); ++i) {
            CArea *area = PlanningArea(g_Scene.GetAdjacentAreaID(target->id, i));
            if (area == nullptr || !area->info.enable || area == position || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                if (area == source && area->GetArmy(j) == army) continue;
                CArmy *victim = area->GetArmy(j);
                const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, area) /
                    GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                const int value = DamageValue(victim, static_cast<int>(splash * waterRate));
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
        }
    }
    found->second.value = result;
    return result;
}

int AreaPower(CArea *area, CArmy *excluded = nullptr) {
    int value = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (army != excluded) value += ArmyPower(army);
    }
    return value;
}

int IncomingPower(CCountry *country, CArea *target) {
    return ExpectedEnemyPower(country, target->id);
}

int RestValue(CArea *area, CArmy *army, int remainingMovement) {
    if (remainingMovement <= 0 || army->hp >= army->GetMaxStrength()) return 0;
    const int recovery = GetAreaRestReplenishment(area, army);
    int passiveRecovery = GetArmyAbility(army->level)->turnRecovery;
    if (army->HasCard(COMMANDER) && area->country != nullptr)
        passiveRecovery = std::max(passiveRecovery,
                GetCommanderAbility(area->country->GetCommanderLevel())->armyAbility.turnRecovery);
    const int missing = std::max(0, army->GetMaxStrength() - army->hp - std::max(0, passiveRecovery));
    const int benefit = static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(missing, recovery)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
    const int hpPercent = army->hp * 100 / std::max(1, army->GetMaxStrength());
    return std::min(500, benefit * (hpPercent < 35 ? 4 : hpPercent < 60 ? 2 : 1));
}

int SafeRestValue(CArea *area, CArmy *army, int remainingMovement, int power) {
    const int threat = IncomingPower(area->country, area);
    return static_cast<int>(static_cast<long long>(RestValue(area, army, remainingMovement)) *
            std::max(0, power - threat) / std::max(1, power));
}

int AttackValue(CArea *source, CArea *position, CArmy *army, CArea *target,
                const BattleEstimate &forecast) {
    CArmy *defender = target->GetArmy(0);
    ArmyDef *ability = army->basicAbilities;
    int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
    const bool kill = forecast.killChance >= 0.90;
    const bool survives = forecast.deathChance <= 0.10;
    score += static_cast<int>((240 + VictoryAttackValue(defender)) * forecast.killChance);
    score -= static_cast<int>((300 + UnitStrategicValue(army) + VictoryArmyValue(army) * 2) * forecast.deathChance);
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    if (IsRemote(army)) {
        CArmy *removed = target->armyCount == 1 && CanGuaranteeKill(army, position, defender, target) ? defender : nullptr;
        // Spending the last movement on harmless fire must not hide next-turn contact losses.
        auto screen = rangedSafety.BestScreen(position, army, removed);
        score -= rangedSafety.Risk(position, army, screen ? screen : army, nullptr, removed) * 6;
    }
    if (position == source && forecast.counter > 0) {
        const int damageRisk=DefenseDamageRisk(source,army,std::max(0,army->hp-forecast.counter),
            kill&&target->armyCount==1?target->id:-1);
        score -= damageRisk;
    }
    const int defendingHp=std::max(1,target->calcAreaArmyHp(false));
    score += static_cast<int>(AreaObjectiveValue(source->country,target)*
        static_cast<long long>(std::min(defendingHp,forecast.damage))/defendingHp);
    if (kill && survives && ability->retainMovementOnKill && target->armyCount > 1 &&
        ability->stackSplashFalloff <= 0 &&
        !(target->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement)) {
        const int savedMovement = std::min(army->movement, std::max(0, ability->attackCost));
        if (savedMovement > 0)
            score += std::min(300, savedMovement * 60 + UnitStrategicValue(target->GetArmy(1)) / 4);
    }
    if (kill && survives && target->armyCount == 1 && ability->canOccupy &&
        !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
        position->info.sea == target->info.sea) {
        const int survivingPower = static_cast<int>(static_cast<long long>(ArmyPower(army)) *
                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, EnemyPowerAfterCapture(source->country, target->id, target->id) - survivingPower);
        score += AreaObjectiveValue(source->country, target) + CapturedThreatRelief(source->country, target->id);
        score -= static_cast<int>((AreaObjectiveValue(source->country, target) + UnitStrategicValue(army)) *
            static_cast<long long>(exposed) / std::max(1, exposed + survivingPower));
        if (position == source) {
            const int oldThreat = ExpectedEnemyPower(source->country, source->id);
            const int newThreat = EnemyPowerAfterCapture(source->country, source->id, target->id);
            const int exposure = DepartureRisk(source, army) + AssignedActionCost(army, target->id);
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
        source->info.sea==target->info.sea;
    const bool relievesGuard=reliableKill&&GarrisonTransfer(army,source->id)&&
        DefenseAllowsDeparture(source,{army},target->id);
    // An incoming guard must retain the movement needed to complete its order.
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,source->id))return 0;
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&!relievesGuard)return 0;
    const bool guaranteed=target->armyCount==1&&CanGuaranteeKill(army,source,target->GetArmy(0),target);
    const int risk=DefenseDamageRisk(source,army,mayAdvance||retreats?0:std::max(0,army->hp-forecast.counterRisk),
        guaranteed?target->id:-1);
    if (risk > 0) return 0;
    if (IsRemote(army)) {
        CArmy *removed = target->armyCount == 1 && CanGuaranteeKill(army, source, target->GetArmy(0), target) ? target->GetArmy(0) : nullptr;
        auto screen = rangedSafety.BestScreen(source, army, removed);
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.Damage(source, army, screen ? screen : army, nullptr, removed);
        if (after > before && after * 4 >= army->hp) return std::min(value, 0);
        // In a trapped position allow useful fire; if a safer firing/escape position exists, move first.
        if (!screen && after * 2 >= army->hp && after >= before) {
            std::vector<std::pair<int,int>> directMoves;
            const std::vector<std::pair<int,int>> *moves;
            if (g_planningDepth > 0 && army->active)
                moves = &PlanningReachableMoves(source->id, source->GetArmyIdx(army));
            else {
                directMoves = GetAreaReachableMoves(source->id, source->GetArmyIdx(army));
                moves = &directMoves;
            }
            for (const auto &move : *moves) {
                auto destination = g_Scene.GetArea(move.first);
                auto guard = rangedSafety.BestScreen(destination, army);
                if (rangedSafety.Damage(destination, army, guard ? guard : army) < after)
                    return std::min(value, 0);
            }
        }
    }
    return value;
}
}

static int ComputeArmyPower(const CArmy *value) {
    CArmy *army=const_cast<CArmy *>(value);
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    const auto ability = army->basicAbilities;
    int attackBonus = GetArmyAbility(army->level)->attack + GetArmyEventAttackBonus(army);
    int defenseBonus = GetArmyAbility(army->level)->defence + GetArmyEventDefenceBonus(army);
    if (army->HasCard(COMMANDER) && army->country) {
        const auto commander = GetCommanderAbility(army->country->GetCommanderLevel());
        attackBonus += std::max(0, commander->armyAbility.attack - GetArmyAbility(army->level)->attack);
        defenseBonus += std::max(0, commander->armyAbility.defence - GetArmyAbility(army->level)->defence);
    }
    if (army->HasCard(ASSAULT)) ++attackBonus;
    if (army->HasCard(DEFENCE)) ++defenseBonus;
    const double fire = std::max(0.0, (ability->minAttack + ability->maxAttack) * 0.5 + attackBonus) *
        army->GetNumDices() * std::max(0.0f, ability->attackMultiplier);
    const double endurance = (army->hp + std::max(0, defenseBonus) * army->GetNumDices() * 3) /
        std::max(0.1f, ability->receivedDamageMultiplier);
    const int result = static_cast<int>(std::min(1000000.0, endurance + fire *
        (ability->retainMovementOnKill ? 5 : 4)));
    return result;
}

int ArmyPower(CArmy *army) {
    if(!army||!army->basicAbilities||army->hp<=0)return 0;
    if(army->IsTransport())return army->hp/4;
    return ReadArmyValue(g_planningArmyPower,army,ComputeArmyPower);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"int IntrinsicAreaValue(CArea *area) {
    if (!area || !area->info.enable) return 0;
    PlanningArea(area->id);WatchPlanningGoals();
    return static_cast<int>(std::min(8000LL,
        std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+
        EconomicAreaValue(area->id)+VictoryAreaValue(area)));
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
    int planned;
    if(g_planningDepth>0&&ReadPlanningObjective(country,area->id,planned))return planned;
    const auto key = std::make_tuple(country, area, VictoryPriorityRevision());
    if (g_planningDepth > 0) {
        const auto cached = g_planningAreaValue.find(key);
        if (cached != g_planningAreaValue.end()) return cached->second;
    }
    // Price the same income horizon when taking a site as when retaining it.
    // A low ceiling here used to make an ordinary town rival a major income hub.
    const int value=IntrinsicAreaValue(area);
    int approach = 0;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    const int result = std::min(8000,value+approach);
    if (g_planningDepth > 0) g_planningAreaValue.emplace(key, result);
    return result;
}

int DepartureRisk(CArea *source, CArmy *army) {
    const int captureRisk=DefenseDamageRisk(source,army,0);
    // Screens may reinforce a necessary guard, but cannot create another
    // reservation when the remaining stack still prevents next-turn capture.
    return captureRisk>0?captureRisk+rangedSafety.DepartureValue(source,army):0;
}

int HoldValue(CArea *area, CArmy *army) {
    return SafeRestValue(area, army, army->movement, AreaPower(area));
}

int RangedScreenIndex(CArea *area) {
    bool threatened = false;
    for(int i=0;i<area->armyCount;++i) {
        CArmy *unit=area->GetArmy(i);
        if(IsRemote(unit)||NeedsRecovery(unit))threatened|=rangedSafety.Damage(area,unit,unit)>0;
    }
    if(!threatened)return -1;
    CArmy *screen=rangedSafety.FormationScreen(area);
    return screen?area->GetArmyIdx(screen):0;
}

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!DefenseAllowsDeparture(source,{army}))return 0;
    if (IsRemote(army)) {
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.ArrivalDamage(target, army);
        if (after > 0 && after >= before) {
            // A healthy unit may close a real occupation gap if the resulting
            // garrison survives. Mere proximity or a saved assignment is not enough.
            if(NeedsRecovery(army)||target->country!=army->country||after*2LL>=army->hp||
               DefenseDeadline(army->country,target->id)!=1)return 0;
            std::vector<DefenseUnit> guards;
            for(int i=0;i<target->armyCount;++i)guards.emplace_back(target->GetArmy(i));
            // Allocation includes promised reinforcements; only the residents
            // determine whether the gap still exists before this arrival.
            if(AssessDefense(target,guards,1).fall!=1)return 0;
            guards.emplace_back(army);
            if(AssessDefense(target,guards,1).fall>0)return 0;
        }
    }
    return value;
}
"############], after: r############"int IntrinsicAreaValue(CArea *area) {
    if (!area || !area->info.enable) return 0;
    PlanningArea(area->id);WatchPlanningGoals();
    return static_cast<int>(std::min(8000LL,
        std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+
        EconomicAreaValue(area->id)+VictoryAreaValue(area)));
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
    int planned;
    if(g_planningDepth>0&&ReadPlanningObjective(country,area->id,planned))return planned;
    const auto key = std::make_tuple(country, area, VictoryPriorityRevision());
    if (g_planningDepth > 0) {
        const auto cached = g_planningAreaValue.find(key);
        if (cached != g_planningAreaValue.end()) return cached->second;
    }
    // Price the same income horizon when taking a site as when retaining it.
    // A low ceiling here used to make an ordinary town rival a major income hub.
    const int value=IntrinsicAreaValue(area);
    int approach = 0;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    const int result = std::min(8000,value+approach);
    if (g_planningDepth > 0) g_planningAreaValue.emplace(key, result);
    return result;
}

int DepartureRisk(CArea *source, CArmy *army) {
    const int captureRisk=DefenseDamageRisk(source,army,0);
    // Screens may reinforce a necessary guard, but cannot create another
    // reservation when the remaining stack still prevents next-turn capture.
    return captureRisk>0?captureRisk+rangedSafety.DepartureValue(source,army):0;
}

int HoldValue(CArea *area, CArmy *army) {
    return SafeRestValue(area, army, army->movement, AreaPower(area));
}

int RangedScreenIndex(CArea *area) {
    bool threatened = false;
    for(int i=0;i<area->armyCount;++i) {
        CArmy *unit=area->GetArmy(i);
        if(IsRemote(unit)||NeedsRecovery(unit))threatened|=rangedSafety.Damage(area,unit,unit)>0;
    }
    if(!threatened)return -1;
    CArmy *screen=rangedSafety.FormationScreen(area);
    return screen?area->GetArmyIdx(screen):0;
}

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value, bool reinforcement) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!DefenseAllowsDeparture(source,{army})&&
       (!(reinforcement||(GarrisonReserved(army)&&GarrisonTransfer(army,target->id)))||
        !HigherPriorityDefense(source,target)))return 0;
    if (IsRemote(army)) {
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.ArrivalDamage(target, army);
        if (after > 0 && after >= before) {
            // A healthy unit may close a real occupation gap if the resulting
            // garrison survives. Mere proximity or a saved assignment is not enough.
            if(NeedsRecovery(army)||target->country!=army->country||after*2LL>=army->hp||
               DefenseDeadline(army->country,target->id)!=1)return 0;
            std::vector<DefenseUnit> guards;
            for(int i=0;i<target->armyCount;++i)guards.emplace_back(target->GetArmy(i));
            // Allocation includes promised reinforcements; only the residents
            // determine whether the gap still exists before this arrival.
            if(AssessDefense(target,guards,1).fall!=1)return 0;
            guards.emplace_back(army);
            if(AssessDefense(target,guards,1).fall>0)return 0;
        }
    }
    return value;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"static int IntrinsicMoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    CCountry *country = source->country;
    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    const int need = DefenseNeed(country, target->id);
    const int screening=IsRemote(army)||need>0?rangedSafety.MoveValue(source,target,army):0;
    int score = -30 - movementCost * 20 - DepartureRisk(source, army) + screening;
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += 120 + AreaObjectiveValue(country, target) +
                std::min(500LL, (std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL) * 3);
    if (target->country == country && need > 0 && !army->HasCard(COMMANDER))
        score += std::max(0, DefenseLossValue(country, target, defenders) - DefenseLossValue(country, target, defenders + ownPower));
    score -= static_cast<int>(std::min(700LL, UnitStrategicValue(army) * 2LL *
            std::max(0, threat - defenders - ownPower) / std::max(1, threat)));
    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        const int targetDanger = std::max(0, threat - defenders);
        if (sourceDanger > targetDanger) score += std::min(800, (sourceDanger - targetDanger) * 2);
    }
    if (IsLowHealth(army, IsHighValue(army) ? 0.5f : 0.25f) &&
        target->country == country && threat <= defenders) {
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        if (sourceDanger > 0) score += 400 + std::min(400, sourceDanger);
    }
    if (target->country == country && threat <= defenders + ownPower) {
        score += SafeRestValue(target, army, army->movement - movementCost, defenders + ownPower);
    }
    return score - HoldValue(source, army);
}

int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    // Ranged screening and active defense read changing rosters. Cache only the
    // ordinary case, whose complete inputs are the two stacks and their threats.
    if(g_planningDepth<=0 || IsRemote(army) || DefenseDeadline(source->country,source->id)>0 ||
       DefenseNeed(source->country,target->id)>0)
        return IntrinsicMoveValue(source,target,army,movementCost)-AssignedActionCost(army,target->id);
    struct CachedMove { PlanningDependency dependency; int source=-1,cost=-1,value=0; };
    struct MoveHash {
        size_t operator()(const std::pair<CArmy *,int> &key) const {
            const size_t pointer=std::hash<CArmy *>{}(key.first);
            return pointer^(std::hash<int>{}(key.second)+0x9e3779b9+(pointer<<6)+(pointer>>2));
        }
    };
    static std::map<std::pair<CArmy *,int>,CachedMove> moves;
    static std::unordered_map<std::pair<CArmy *,int>,CachedMove *,MoveHash> lookup;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){lookup.clear();moves.clear();epoch=PlanningEpoch();}
    const auto key=std::make_pair(army,target->id);
    auto found=lookup.find(key);
    if(found==lookup.end()) {
        if(moves.size()>=8192){lookup.erase(moves.begin()->first);moves.erase(moves.begin());}
        auto entry=moves.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
        found=lookup.emplace(key,&entry->second).first;
    }
    auto &cached=*found->second;
    if(cached.source!=source->id || cached.cost!=movementCost || !cached.dependency.Valid()) {
        PlanningReadScope read(cached.dependency);
        PlanningArea(source->id);PlanningArea(target->id);WatchPlanningRules();
        WatchPlanningInitialDefense(source->id);WatchPlanningDefense(target->id);
        cached.source=source->id;cached.cost=movementCost;
        cached.value=IntrinsicMoveValue(source,target,army,movementCost);
    }
    // Allocation is rebuilt globally each action, so its opportunity cost must
    // be taken from this action's roster even when the local score is reusable.
    return cached.value-AssignedActionCost(army,target->id);
}
"############], after: r############"static int IntrinsicMoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    CCountry *country = source->country;
    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    const int need = DefenseNeed(country, target->id);
    const int screening=IsRemote(army)||need>0?rangedSafety.MoveValue(source,target,army):0;
    int score = -30 - movementCost * 20 - DepartureRisk(source, army) + screening;
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += 120 + AreaObjectiveValue(country, target) +
                std::min(500LL, (std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL) * 3);
    if (target->country == country && need > 0) {
        std::vector<DefenseUnit> guards;
        for(int i=0;i<target->armyCount;++i)guards.emplace_back(target->GetArmy(i));
        if(AssessDefense(target,guards,1).fall==1) {
            guards.emplace_back(army);
            if(AssessDefense(target,guards,1).fall==0)score+=GarrisonSiteValue(country,target);
        }
    }
    score -= static_cast<int>(std::min(700LL, UnitStrategicValue(army) * 2LL *
            std::max(0, threat - defenders - ownPower) / std::max(1, threat)));
    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        const int targetDanger = std::max(0, threat - defenders);
        if (sourceDanger > targetDanger) score += std::min(800, (sourceDanger - targetDanger) * 2);
    }
    if (IsLowHealth(army, IsHighValue(army) ? 0.5f : 0.25f) &&
        target->country == country && threat <= defenders) {
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        if (sourceDanger > 0) score += 400 + std::min(400, sourceDanger);
    }
    if (target->country == country && threat <= defenders + ownPower) {
        score += SafeRestValue(target, army, army->movement - movementCost, defenders + ownPower);
    }
    return score - HoldValue(source, army);
}

int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    // Ranged screening and active defense read changing rosters. Cache only the
    // ordinary case, whose complete inputs are the two stacks and their threats.
    if(g_planningDepth<=0 || IsRemote(army) || DefenseDeadline(source->country,source->id)>0 ||
       DefenseNeed(source->country,target->id)>0)
        return IntrinsicMoveValue(source,target,army,movementCost)-AssignedActionCost(army,target->id);
    struct CachedMove { PlanningDependency dependency; int source=-1,cost=-1,value=0; };
    struct MoveHash {
        size_t operator()(const std::pair<CArmy *,int> &key) const {
            const size_t pointer=std::hash<CArmy *>{}(key.first);
            return pointer^(std::hash<int>{}(key.second)+0x9e3779b9+(pointer<<6)+(pointer>>2));
        }
    };
    static std::map<std::pair<CArmy *,int>,CachedMove> moves;
    static std::unordered_map<std::pair<CArmy *,int>,CachedMove *,MoveHash> lookup;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){lookup.clear();moves.clear();epoch=PlanningEpoch();}
    const auto key=std::make_pair(army,target->id);
    auto found=lookup.find(key);
    if(found==lookup.end()) {
        if(moves.size()>=8192){lookup.erase(moves.begin()->first);moves.erase(moves.begin());}
        auto entry=moves.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
        found=lookup.emplace(key,&entry->second).first;
    }
    auto &cached=*found->second;
    if(cached.source!=source->id || cached.cost!=movementCost || !cached.dependency.Valid()) {
        PlanningReadScope read(cached.dependency);
        PlanningArea(source->id);PlanningArea(target->id);WatchPlanningRules();
        WatchPlanningInitialDefense(source->id);WatchPlanningDefense(target->id);
        cached.source=source->id;cached.cost=movementCost;
        cached.value=IntrinsicMoveValue(source,target,army,movementCost);
    }
    // Allocation is rebuilt globally each action, so its opportunity cost must
    // be taken from this action's roster even when the local score is reusable.
    return cached.value-AssignedActionCost(army,target->id);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.h", before: &[r############"int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost);
int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value);
int RangedScreenIndex(CArea *area);
"############], after: r############"int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost);
int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value, bool reinforcement = false);
int RangedScreenIndex(CArea *area);
"############ },
];
