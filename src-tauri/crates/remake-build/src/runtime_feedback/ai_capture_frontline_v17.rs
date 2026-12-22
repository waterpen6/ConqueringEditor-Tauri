use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"int Strength(CArea *area) { int n = 0; if (area) for (int i=0;i<area->armyCount;++i) n = std::min(10000000, n + ArmyPower(area->GetArmy(i))); return n; }
std::string Identity(CArmy *army) {
    if (const auto id = PlanningArmyIdentity(army)) return *id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const auto id = PlanningArmyIdentity(army); return id ? *id : std::string{};
}
bool Hostile(CCountry *country, CArea *area) {
    return area && area->country && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country));
}
Road &Routes(CArmy *army) {
    const int source = PlanningArmyArea(army);
    const int budget=army->basicAbilities?static_cast<int>(std::min(1000000LL,std::max(0,army->basicAbilities->movement)*2LL)):0;
    if(!roads.count(army)&&roads.size()>=4096) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    auto &road = roads[army];
    road.used=++roadClock;
    if (road.source == source && road.budget==budget && road.movement==army->movement &&
        road.active==army->active && road.dependency.Valid()) return road;
    PlanningReadScope read(road.dependency);
    WatchPlanningRules();
    road.revision=++roadRevision;
    roadCells-=road.nodes.size();estimateCells-=road.estimates.size();
    road.source = source; road.budget=budget; road.nodes.clear(); road.estimates.clear(); road.positions.Clear();
    road.movement=army->movement;road.active=army->active;
    road.mobilizeRevision=0;
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    PlanningArea(source);
    const auto ability = army->basicAbilities;
    struct Scratch {
        std::vector<RoadNode> nodes;
        std::vector<unsigned int> visited;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &nodes=scratch.nodes;
    auto &visited=scratch.visited;
    auto &generation=scratch.generation;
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
        CArea *from = g_Scene.GetArea(current); WatchPlanningTransit(current, owner);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || !to->country) continue;
            if (to->country != owner && !Hostile(owner,to)) continue;
            if (army->IsNavy() && !to->info.sea) continue;
            if (!army->IsNavy() && to->info.sea && !army->HasCard(CARRIER) && !army->IsTransport() && !ability->CanSailWithoutTransport()) continue;
            int speed = NextTurnMovement(army,from);
            if (!from->info.sea && to->info.sea) speed = std::min(speed,NextTurnMovement(army,to));
            const int cost = GetArmyTransitionMovementCost(army,current,next);
            if (speed <= 0 || cost <= 0 || cost > speed) continue;
            if(spent+cost>budget)continue;
            // Capacity blocks this entrance; depleted movement only delays it
            // until next turn and must not erase a long campaign's route.
            if(current==source&&to->country==owner&&!to->CanContainArmy(army))continue;
            int available = (100-time%100)*speed/100;
            if (current == source && time == 0) available = std::min(available,army->movement);
            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                PlanningArea(next);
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
    std::vector<MapAreaSpatialIndex::Entry> positions;
    for (size_t i=0;i<road.nodes.size();++i) if(road.nodes[i].second.step>=0) {
        const auto &info=g_Scene.GetArea(road.nodes[i].first)->info;
        const float x=info.armyPos[0],y=info.armyPos[1];
        positions.push_back({{x,y,x,y},static_cast<int>(i)});
    }
    road.positions.BuildEntries(positions);
    roadCells+=road.nodes.size();
    return road;
}
struct EvaluationDistances {
    int count;
    std::vector<float> values;
    std::vector<int> targets;
    explicit EvaluationDistances(int count):count(count) {}
    float Get(int from,int target) {
        if(count<=0||count>262144||from<0||target<0||from>=count||target>=count)
            return g_Scene.GetTwoAreasDistance(from,target);
        if(values.empty()){values.resize(count);targets.assign(count,-1);}
        if(targets[from]!=target) {
            values[from]=g_Scene.GetTwoAreasDistance(from,target);targets[from]=target;
        }
        return values[from];
    }
};
RoadNode RouteTo(Road &road,int target,bool retainEstimate=true,EvaluationDistances *distances=nullptr) {
    auto reached=std::lower_bound(road.nodes.begin(),road.nodes.end(),target,
        [](const std::pair<int,RoadNode> &node,int id){return node.first<id;});
    if(reached!=road.nodes.end()&&reached->first==target)return reached->second;
    auto cached=road.estimates.find(target);
    if(cached!=road.estimates.end())return cached->second;
    RoadNode best;
    if(road.source<0||target<0)return best;
    auto distanceFrom=[&](int from) {
        return distances?distances->Get(from,target):g_Scene.GetTwoAreasDistance(from,target);
    };
    const float distance=distanceFrom(road.source);
    const auto &point=g_Scene.GetArea(target)->info;
    const float x=point.armyPos[0],y=point.armyPos[1],width=g_Scene.camera.mapSize[0];
    auto lowerBound=[&](const MapAreaSpatialIndex::Bounds &bounds) {
        const float center=bounds.left+(bounds.right-bounds.left)*0.5f;
        const float localX=center+WorldWrap::Delta(center,x,width);
        // Runtime distance truncates squared coordinates before sqrt. Leave a
        // conservative margin for that truncation and float coordinate rounding.
        const float margin=1+8*std::numeric_limits<float>::epsilon()*(std::abs(x)+std::abs(y)+
            std::abs(bounds.left)+std::abs(bounds.right)+std::abs(bounds.top)+std::abs(bounds.bottom));
        return std::max(0.0f,std::max(std::max(bounds.left-localX,localX-bounds.right),
                                    std::max(bounds.top-y,y-bounds.bottom))-margin);
    };
    const int nearest=road.positions.Nearest(distance,lowerBound,[&](int index) {
        return distanceFrom(road.nodes[index].first);
    });
    if(nearest>=0) {
        const auto &entry=road.nodes[nearest];const auto &node=entry.second;
        const float remaining=distanceFrom(entry.first);
        best=node;
        // Outside the search window this is only a direction/ETA estimate.
        // Movement and attack still execute a locally verified edge, never this distance.
        best.time=static_cast<int>(std::min<double>(Horizon*100,
            node.time+remaining*(node.time+100.0)/std::max(1.0f,distance-remaining)));
    }
    if(retainEstimate&&estimateCells<524288) { road.estimates[target]=best;++estimateCells; }
    return best;
}
RoadNode RouteTo(CArmy *army,int target) { return RouteTo(Routes(army),target); }
const std::map<int,int> &FrontCandidates() {
    static PlanningChangeSet changes;
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> sources;
    static std::map<int,int> references;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    std::set<int> pending;
    if(fresh) {
        sources.clear();references.clear();epoch=PlanningEpoch();frontDependency.Clear();
        PlanningReadScope read(rules);WatchPlanningRules();WatchPlanningGoals();
        for(const auto &entry:PlanningArmies())pending.insert(entry.second);
    } else for(int id:changes.Areas()) {
        pending.insert(id);
        for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id))pending.insert(incoming);
    }
    for(int id:pending) {
        std::vector<int> candidates;
        CArea *area=g_Scene.GetArea(id);
        bool occupied=false;
        if(area&&area->info.enable)for(int i=0;i<area->armyCount;++i) {
            CArmy *army=area->GetArmy(i);occupied|=army&&army->hp>0;
        }
        if(occupied) {
            if(area->country==owner) {
                for(int n=0;n<g_Scene.GetNumAdjacentAreas(id);++n) {
                    CArea *next=g_Scene.GetArea(g_Scene.GetAdjacentAreaID(id,n));
                    if(next&&next->info.enable&&Hostile(owner,next))candidates.push_back(next->id);
                }
            } else if(IsEnemy(owner,area)) {
                for(int n=0;n<g_Scene.GetNumAdjacentAreas(id);++n) {
                    CArea *next=g_Scene.GetArea(g_Scene.GetAdjacentAreaID(id,n));
                    if(next&&next->info.enable&&next->country==owner){candidates.push_back(id);break;}
                }
            }
        }
        std::sort(candidates.begin(),candidates.end());
        candidates.erase(std::unique(candidates.begin(),candidates.end()),candidates.end());
        auto previous=sources.find(id);
        if(previous!=sources.end()) {
            if(previous->second==candidates)continue;
            for(int target:previous->second)if(--references.at(target)==0){references.erase(target);frontDependency.Clear();}
            sources.erase(previous);
        }
        for(int target:candidates)if(++references[target]==1)frontDependency.Clear();
        if(!candidates.empty())sources.emplace(id,std::move(candidates));
    }
    changes.Clear();
    return references;
}
const std::vector<FrontHint> &Fronts() {
    const auto &references=FrontCandidates();
    const auto plan=longCampaigns.find(ownerId);
    const int target=plan==longCampaigns.end()?-1:plan->second.target;
    const int destination=plan==longCampaigns.end()?-1:plan->second.destination;
    if(frontTarget==target&&frontDestination==destination&&frontDependency.Valid())return frontHints;
    MAP_TIMING_SCOPE("ai-fronts");
    PlanningReadScope read(frontDependency);WatchPlanningRules();WatchPlanningBudget();
    frontTarget=target;frontDestination=destination;
    auto previous=std::move(frontHints);frontHints.clear();
    std::set<int> candidates;
    if(target>=0)candidates.insert(target);
    if(destination>=0)candidates.insert(destination);
    for(const auto &entry:references)candidates.insert(entry.first);
    for(int id:candidates) {
        CArea *area=PlanningArea(id);if(!area||!area->info.enable||!Hostile(owner,area))continue;
        const int demand=std::max(120,Strength(area)*5/4);
        long long support=0;
        for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
            CArea *friendly=PlanningArea(next);
            if(friendly&&friendly->info.enable&&friendly->country==owner)
                support+=std::max(0,Strength(friendly)-RequiredDefense(owner,next));
        }
        const int weight=static_cast<int>((240LL+AreaObjectiveValue(owner,area)+std::min(1600,demand))*
            demand/std::max<long long>(1,demand+support));
        frontHints.push_back({id,std::max(40,weight)});
    }
    if(frontHints!=previous||frontRevision==0)++frontRevision;
    return frontHints;
}
bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr,bool idle=false) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       IsLowHealth(army,0.25f)||NeedsRecovery(army)||(!idle&&OperationAssigned(army)))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    // An in-range enemy may be an unprofitable attack. Only an executable
    // operation reserves the unit; otherwise its remaining movement can advance.
    const auto &fronts=Fronts();
    if(readFronts)*readFronts=true;
    auto &road=Routes(army);
    if(road.mobilizeRevision!=frontRevision) {
        MAP_TIMING_SCOPE("ai-mobilize");
        road.mobilizeStep=-1;road.mobilizeBonus=0;road.mobilizeRevision=frontRevision;
        std::vector<std::pair<long long,int>> candidates;
        for(const auto &front:fronts) {
            const int distance=std::max(0,static_cast<int>(g_Scene.GetTwoAreasDistance(sourceId,front.area)));
            candidates.emplace_back(front.weight*1024LL/(100+distance),front.area);
        }
        std::partial_sort(candidates.begin(),candidates.begin()+std::min<size_t>(8,candidates.size()),candidates.end(),[](const std::pair<long long,int> &a,const std::pair<long long,int> &b){return a.first!=b.first?a.first>b.first:a.second<b.second;});
        if(candidates.size()>8)candidates.resize(8);
        long long best=0;
        for(const auto &candidate:candidates) {
            auto route=RouteTo(army,candidate.second);
            if(route.step<0||!PlanningCanMove(sourceId,route.step,source->GetArmyIdx(army))) {
                // The campaign route may start with a cost exceeding this turn's
                // remaining movement. Inspect existing outgoing edges for progress
                // now, without expanding another long-range search.
                float nearest=g_Scene.GetTwoAreasDistance(sourceId,candidate.second);
                int cost=0;route.step=-1;
                for(int next:GetOutgoingAdjacentAreaIDs(&g_Scene,sourceId)) {
                    const int entryCost=GetArmyTransitionMovementCost(army,sourceId,next);
                    if(entryCost>army->movement||!PlanningCanMove(sourceId,next,source->GetArmyIdx(army)))continue;
                    const float distance=g_Scene.GetTwoAreasDistance(next,candidate.second);
                    if(distance>=nearest)continue;
                    nearest=distance;route.step=next;cost=entryCost;
                }
                if(route.step<0)continue;
                route.time=cost*100/std::max(1,army->movement);
            }
            const long long score=candidate.first*1024/(100+route.time);
            if(score<=best)continue;
            best=score;road.mobilizeStep=route.step;
            // Cover the ordinary transit cost so a quiet rear tile does not beat
            // useful redeployment solely because reaching the front takes movement.
            road.mobilizeBonus=360+GetArmyTransitionMovementCost(army,sourceId,route.step)*20+
                std::min(360,ArmyPower(army)/2);
        }
    }
    if(written)*written=true;
    target=road.mobilizeStep;bonus=road.mobilizeBonus;
    return target>=0;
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
"############], after: r############"int Strength(CArea *area) { int n = 0; if (area) for (int i=0;i<area->armyCount;++i) n = std::min(10000000, n + ArmyPower(area->GetArmy(i))); return n; }
std::string Identity(CArmy *army) {
    if (const auto id = PlanningArmyIdentity(army)) return *id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const auto id = PlanningArmyIdentity(army); return id ? *id : std::string{};
}
bool Hostile(CCountry *country, CArea *area) {
    return area && area->country && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country));
}
Road &Routes(CArmy *army) {
    const int source = PlanningArmyArea(army);
    const int budget=army->basicAbilities?static_cast<int>(std::min(1000000LL,std::max(0,army->basicAbilities->movement)*2LL)):0;
    if(!roads.count(army)&&roads.size()>=4096) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    auto &road = roads[army];
    road.used=++roadClock;
    if (road.source == source && road.budget==budget && road.movement==army->movement &&
        road.active==army->active && road.dependency.Valid()) return road;
    PlanningReadScope read(road.dependency);
    WatchPlanningRules();
    road.revision=++roadRevision;
    roadCells-=road.nodes.size();estimateCells-=road.estimates.size();
    road.source = source; road.budget=budget; road.nodes.clear(); road.estimates.clear(); road.positions.Clear();
    road.movement=army->movement;road.active=army->active;
    road.mobilizeRevision=0;
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    PlanningArea(source);
    const auto ability = army->basicAbilities;
    struct Scratch {
        std::vector<RoadNode> nodes;
        std::vector<unsigned int> visited;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &nodes=scratch.nodes;
    auto &visited=scratch.visited;
    auto &generation=scratch.generation;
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
        CArea *from = g_Scene.GetArea(current); WatchPlanningTransit(current, owner);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || !to->country) continue;
            if (to->country != owner && !Hostile(owner,to)) continue;
            if (army->IsNavy() && !to->info.sea) continue;
            if (!army->IsNavy() && to->info.sea && !army->HasCard(CARRIER) && !army->IsTransport() && !ability->CanSailWithoutTransport()) continue;
            int speed = NextTurnMovement(army,from);
            if (!from->info.sea && to->info.sea) speed = std::min(speed,NextTurnMovement(army,to));
            const int cost = GetArmyTransitionMovementCost(army,current,next);
            if (speed <= 0 || cost <= 0 || cost > speed) continue;
            if(spent+cost>budget)continue;
            // Capacity blocks this entrance; depleted movement only delays it
            // until next turn and must not erase a long campaign's route.
            if(current==source&&to->country==owner&&!to->CanContainArmy(army))continue;
            int available = (100-time%100)*speed/100;
            if (current == source && time == 0) available = std::min(available,army->movement);
            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                PlanningArea(next);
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
    std::vector<MapAreaSpatialIndex::Entry> positions;
    for (size_t i=0;i<road.nodes.size();++i) if(road.nodes[i].second.step>=0) {
        const auto &info=g_Scene.GetArea(road.nodes[i].first)->info;
        const float x=info.armyPos[0],y=info.armyPos[1];
        positions.push_back({{x,y,x,y},static_cast<int>(i)});
    }
    road.positions.BuildEntries(positions);
    roadCells+=road.nodes.size();
    return road;
}
struct EvaluationDistances {
    int count;
    std::vector<float> values;
    std::vector<int> targets;
    explicit EvaluationDistances(int count):count(count) {}
    float Get(int from,int target) {
        if(count<=0||count>262144||from<0||target<0||from>=count||target>=count)
            return g_Scene.GetTwoAreasDistance(from,target);
        if(values.empty()){values.resize(count);targets.assign(count,-1);}
        if(targets[from]!=target) {
            values[from]=g_Scene.GetTwoAreasDistance(from,target);targets[from]=target;
        }
        return values[from];
    }
};
RoadNode RouteTo(Road &road,int target,bool retainEstimate=true,EvaluationDistances *distances=nullptr) {
    auto reached=std::lower_bound(road.nodes.begin(),road.nodes.end(),target,
        [](const std::pair<int,RoadNode> &node,int id){return node.first<id;});
    if(reached!=road.nodes.end()&&reached->first==target)return reached->second;
    auto cached=road.estimates.find(target);
    if(cached!=road.estimates.end())return cached->second;
    RoadNode best;
    if(road.source<0||target<0)return best;
    auto distanceFrom=[&](int from) {
        return distances?distances->Get(from,target):g_Scene.GetTwoAreasDistance(from,target);
    };
    const float distance=distanceFrom(road.source);
    const auto &point=g_Scene.GetArea(target)->info;
    const float x=point.armyPos[0],y=point.armyPos[1],width=g_Scene.camera.mapSize[0];
    auto lowerBound=[&](const MapAreaSpatialIndex::Bounds &bounds) {
        const float center=bounds.left+(bounds.right-bounds.left)*0.5f;
        const float localX=center+WorldWrap::Delta(center,x,width);
        // Runtime distance truncates squared coordinates before sqrt. Leave a
        // conservative margin for that truncation and float coordinate rounding.
        const float margin=1+8*std::numeric_limits<float>::epsilon()*(std::abs(x)+std::abs(y)+
            std::abs(bounds.left)+std::abs(bounds.right)+std::abs(bounds.top)+std::abs(bounds.bottom));
        return std::max(0.0f,std::max(std::max(bounds.left-localX,localX-bounds.right),
                                    std::max(bounds.top-y,y-bounds.bottom))-margin);
    };
    const int nearest=road.positions.Nearest(distance,lowerBound,[&](int index) {
        return distanceFrom(road.nodes[index].first);
    });
    if(nearest>=0) {
        const auto &entry=road.nodes[nearest];const auto &node=entry.second;
        const float remaining=distanceFrom(entry.first);
        best=node;
        // Outside the search window this is only a direction/ETA estimate.
        // Movement and attack still execute a locally verified edge, never this distance.
        best.time=static_cast<int>(std::min<double>(Horizon*100,
            node.time+remaining*(node.time+100.0)/std::max(1.0f,distance-remaining)));
    }
    if(retainEstimate&&estimateCells<524288) { road.estimates[target]=best;++estimateCells; }
    return best;
}
RoadNode RouteTo(CArmy *army,int target) { return RouteTo(Routes(army),target); }
const std::map<int,int> &FrontCandidates() {
    static PlanningChangeSet changes;
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> sources;
    static std::map<int,int> references;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    std::set<int> pending;
    if(fresh) {
        sources.clear();references.clear();epoch=PlanningEpoch();frontDependency.Clear();
        PlanningReadScope read(rules);WatchPlanningRules();WatchPlanningGoals();
        pending.insert(owner->areaIdList.begin(),owner->areaIdList.end());
    } else for(int id:changes.Areas()) {
        pending.insert(id);
        for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id))pending.insert(incoming);
    }
    for(int id:pending) {
        std::vector<int> candidates;
        CArea *area=g_Scene.GetArea(id);
        // Empty borders are still fronts. Requiring a resident army hid open
        // enemy cities from every rear unit until somebody arrived by chance.
        if(area&&area->info.enable&&area->country==owner) {
            for(int nextId:GetOutgoingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *next=g_Scene.GetArea(nextId);
                if(next&&next->info.enable&&Hostile(owner,next))candidates.push_back(next->id);
            }
        }
        std::sort(candidates.begin(),candidates.end());
        candidates.erase(std::unique(candidates.begin(),candidates.end()),candidates.end());
        auto previous=sources.find(id);
        if(previous!=sources.end()) {
            if(previous->second==candidates)continue;
            for(int target:previous->second)if(--references.at(target)==0){references.erase(target);frontDependency.Clear();}
            sources.erase(previous);
        }
        for(int target:candidates)if(++references[target]==1)frontDependency.Clear();
        if(!candidates.empty())sources.emplace(id,std::move(candidates));
    }
    changes.Clear();
    return references;
}
const std::vector<FrontHint> &Fronts() {
    const auto &references=FrontCandidates();
    const auto plan=longCampaigns.find(ownerId);
    const int target=plan==longCampaigns.end()?-1:plan->second.target;
    const int destination=plan==longCampaigns.end()?-1:plan->second.destination;
    if(frontTarget==target&&frontDestination==destination&&frontDependency.Valid())return frontHints;
    MAP_TIMING_SCOPE("ai-fronts");
    PlanningReadScope read(frontDependency);WatchPlanningRules();WatchPlanningBudget();
    frontTarget=target;frontDestination=destination;
    auto previous=std::move(frontHints);frontHints.clear();
    std::set<int> candidates;
    if(target>=0)candidates.insert(target);
    if(destination>=0)candidates.insert(destination);
    for(const auto &entry:references)candidates.insert(entry.first);
    for(int id:candidates) {
        CArea *area=PlanningArea(id);if(!area||!area->info.enable||!Hostile(owner,area))continue;
        const int demand=std::max(120,Strength(area)*5/4);
        long long support=0;
        for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
            CArea *friendly=PlanningArea(next);
            if(friendly&&friendly->info.enable&&friendly->country==owner)
                support+=std::max(0,Strength(friendly)-RequiredDefense(owner,next));
        }
        const int weight=static_cast<int>((240LL+AreaObjectiveValue(owner,area)+std::min(1600,demand))*
            demand/std::max<long long>(1,demand+support));
        frontHints.push_back({id,std::max(40,weight)});
    }
    if(frontHints!=previous||frontRevision==0)++frontRevision;
    return frontHints;
}
bool FrontlineAdvance(CArmy *army,CArea *source,int &target,int &bonus) {
    // Share one reverse graph per movement profile, not one map search per
    // army/action. Friendly roster changes do not alter this distance field;
    // capacity, event locks and danger are checked on the actual move below.
    struct Flow { PlanningDependency dependency; std::vector<int> distance; };
    using Profile=std::tuple<int,bool,int>;
    using Cell=std::tuple<CCountry *,bool,bool>;
    static std::map<Profile,Flow> flows;
    static std::vector<Cell> cells;
    static PlanningChangeSet changes;
    static std::uint64_t epoch=0;
    const int count=g_Scene.GetNumAreas();
    if(count<=0||count>4194304)return false;
    auto cell=[](int id) { auto area=g_Scene.GetArea(id);return Cell(area->country,area->info.enable,area->info.sea); };
    if(epoch!=PlanningEpoch()||cells.size()!=static_cast<size_t>(count)) {
        flows.clear();cells.resize(count);epoch=PlanningEpoch();
        for(int id=0;id<count;++id)cells[id]=cell(id);
    } else for(int id:changes.Areas()) {
        const auto now=cell(id);
        if(cells[id]!=now){cells[id]=now;flows.clear();}
    }
    changes.Clear();
    const int domain=army->IsNavy()?1:(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport()?2:0);
    const bool crossCountry=army->basicAbilities->crossCountry;
    const int speed=NextTurnMovement(army,source);
    const Profile profile(domain,crossCountry,speed);
    auto found=flows.find(profile);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=INT_MAX/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();WatchPlanningGoals();
        flow.distance.assign(count,far);
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        using Node=std::pair<int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        for(const auto &front:FrontCandidates()) {
            CArea *area=g_Scene.GetArea(front.first);
            if(!supports(area))continue;
            flow.distance[front.first]=0;pending.emplace(0,front.first);
        }
        while(!pending.empty()) {
            const auto node=pending.top();pending.pop();
            if(flow.distance[node.second]!=node.first)continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(area->country!=owner||!supports(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,node.second);
                if(cost<=0||cost>speed||node.first>far-cost)continue;
                const int distance=node.first+cost;
                if(distance>=flow.distance[incoming])continue;
                flow.distance[incoming]=distance;pending.emplace(distance,incoming);
            }
        }
    }
    const int before=flow.distance[source->id];
    if(before==far)return false;
    std::vector<std::tuple<int,int,int>> candidates;
    for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
        if(flow.distance[move.first]<before)candidates.emplace_back(flow.distance[move.first],move.second,move.first);
    }
    const size_t retained=std::min<size_t>(8,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+retained,candidates.end());
    for(size_t i=0;i<retained;++i) {
        int remaining,cost,id;std::tie(remaining,cost,id)=candidates[i];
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
       IsLowHealth(army,0.25f)||NeedsRecovery(army)||(!idle&&OperationAssigned(army)))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    if(idle&&FrontlineAdvance(army,source,target,bonus))return true;
    // An in-range enemy may be an unprofitable attack. Only an executable
    // operation reserves the unit; otherwise its remaining movement can advance.
    const auto &fronts=Fronts();
    if(readFronts)*readFronts=true;
    auto &road=Routes(army);
    if(road.mobilizeRevision!=frontRevision) {
        MAP_TIMING_SCOPE("ai-mobilize");
        road.mobilizeStep=-1;road.mobilizeBonus=0;road.mobilizeRevision=frontRevision;
        std::vector<std::pair<long long,int>> candidates;
        for(const auto &front:fronts) {
            const int distance=std::max(0,static_cast<int>(g_Scene.GetTwoAreasDistance(sourceId,front.area)));
            candidates.emplace_back(front.weight*1024LL/(100+distance),front.area);
        }
        std::partial_sort(candidates.begin(),candidates.begin()+std::min<size_t>(8,candidates.size()),candidates.end(),[](const std::pair<long long,int> &a,const std::pair<long long,int> &b){return a.first!=b.first?a.first>b.first:a.second<b.second;});
        if(candidates.size()>8)candidates.resize(8);
        long long best=0;
        for(const auto &candidate:candidates) {
            auto route=RouteTo(army,candidate.second);
            if(route.step<0||!PlanningCanMove(sourceId,route.step,source->GetArmyIdx(army))) {
                // The campaign route may start with a cost exceeding this turn's
                // remaining movement. Inspect existing outgoing edges for progress
                // now, without expanding another long-range search.
                float nearest=g_Scene.GetTwoAreasDistance(sourceId,candidate.second);
                int cost=0;route.step=-1;
                for(int next:GetOutgoingAdjacentAreaIDs(&g_Scene,sourceId)) {
                    const int entryCost=GetArmyTransitionMovementCost(army,sourceId,next);
                    if(entryCost>army->movement||!PlanningCanMove(sourceId,next,source->GetArmyIdx(army)))continue;
                    const float distance=g_Scene.GetTwoAreasDistance(next,candidate.second);
                    if(distance>=nearest)continue;
                    nearest=distance;route.step=next;cost=entryCost;
                }
                if(route.step<0)continue;
                route.time=cost*100/std::max(1,army->movement);
            }
            const long long score=candidate.first*1024/(100+route.time);
            if(score<=best)continue;
            best=score;road.mobilizeStep=route.step;
            // Cover the ordinary transit cost so a quiet rear tile does not beat
            // useful redeployment solely because reaching the front takes movement.
            road.mobilizeBonus=360+GetArmyTransitionMovementCost(army,sourceId,route.step)*20+
                std::min(360,ArmyPower(army)/2);
        }
    }
    if(written)*written=true;
    target=road.mobilizeStep;bonus=road.mobilizeBonus;
    return target>=0;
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"int Strength(CArea *area) {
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
                if(before<round||(before==round&&old.remaining>=node.remaining))return;
                old.uses&=~use;
            }
            previous=static_cast<int>(index);node.uses|=use;
        };
        if(node.remaining>0)offer(scratch.attack[node.id],1);
        offer(scratch.deployment[node.id],2);
    }
    // Same-position scoring uses only arrival round and remaining movement.
    // Preserve the original queue order of each winner, including waiting ties.
    route.erase(std::remove_if(route.begin(),route.end(),[](const Approaches::Position &node){return node.uses==0;}),route.end());
}
"############], after: r############"int Strength(CArea *area) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"void FindApproaches(CArea *source, int index) {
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
                (found->second.round == round && found->second.remaining < left)) {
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
                (found->second.round == round && found->second.remaining * 80 -
                 found->second.pressure >= left * 80 - safety))) continue;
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
"############], after: r############"void FindApproaches(CArea *source, int index) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"void ResetDeploymentCosts() {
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
            if(best==available.end()||value<least||(value==least&&
               std::tie(unit->source->id,unit->index)<std::tie(best->source->id,best->index))){best=unit;least=value;}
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
"############], after: r############"void ResetDeploymentCosts() {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
    auto compute=[&](bool *reusable) {
        PreparedMove result;
        auto consider=[&](int step,int bonus) {
            if(step<0||!AIStrategy::PlanningCanMove(source->id,step,index))return;
            CArea *target=g_Scene.GetArea(step);
            if(reusable&&AIStrategy::DefenseNeed(source->country,step)>0)*reusable=false;
            const int score=AIStrategy::MoveValue(source,target,army,GetArmyTransitionMovementCost(army,source->id,step))+bonus;
            const int value=AIStrategy::ConstrainMoveValue(source,target,army,score);
            if(value>result.value){result.target=step;result.value=value;}
        };
        int step=-1,bonus=0;
        if(AIStrategy::OperationMove(army,step,bonus))consider(step,bonus);
        if(AIStrategy::CampaignMove(army,step,bonus))consider(step,bonus);
        return result;
    };
    int objective=0;
    // Screening reads the current tactical roster; retain its full calculation.
    if(!AIStrategy::PlanningScopeActive()||AIStrategy::IsRemote(army)||
       AIStrategy::DefenseDeadline(source->country,source->id)>0||
       !AIStrategy::ReadPlanningObjective(source->country,source->id,objective))return compute(nullptr);
    struct CachedMove {
        AIStrategy::PlanningDependency dependency;
        std::array<int,12> operation{};
        std::array<int,4> campaign{};
        PreparedMove value;
        int source=-1,index=-1;
    };
    static std::unordered_map<CArmy *,CachedMove> cache;
    static std::uint64_t epoch=0;
    if(epoch!=AIStrategy::PlanningEpoch()){cache.clear();epoch=AIStrategy::PlanningEpoch();}
    auto found=cache.find(army);
    if(found==cache.end()) {
        if(cache.size()>=4096)cache.erase(cache.begin());
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const auto operation=AIStrategy::ReadOperationMoveInputs(army);
    const auto campaign=AIStrategy::ReadCampaignMoveInputs(army);
    if(cached.source==source->id&&cached.index==index&&cached.operation==operation&&
       cached.campaign==campaign&&cached.dependency.Valid())return cached.value;
    AIStrategy::PlanningReadScope read(cached.dependency);
    AIStrategy::PlanningArea(source->id);AIStrategy::WatchPlanningRules();
    AIStrategy::WatchPlanningInitialDefense(source->id);
    cached.source=source->id;cached.index=index;cached.operation=operation;cached.campaign=campaign;
    bool reusable=true;
    cached.value=compute(&reusable);
    if(!reusable)cached.dependency.Clear();
    return cached.value;
}

int CombatDamageValue(CArmy *army,int damage) {
    return static_cast<int>(AIStrategy::UnitStrategicValue(army)*
        static_cast<long long>(std::min(army->hp,std::max(0,damage)))/std::max(1,army->GetMaxStrength()));
}

long long ProtectedStackRisk(CArea *area,AIStrategy::RangedSafety &safety,CArmy *front=nullptr) {
    long long risk=0;
    for(int i=0;i<area->armyCount;++i) {
        CArmy *army=area->GetArmy(i);
        if(AIStrategy::IsRemote(army)||AIStrategy::NeedsRecovery(army))risk+=safety.Risk(area,army,front);
    }
    return risk;
}

bool ChooseRecoveryAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!NeedsRecovery(army)||!army->active||army->movement<=0||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int missing=std::max(0,army->GetMaxStrength()-army->hp-CombatRecovery(army));
            auto replenishment=[&](CArea *area,int cost) {
                return cost<army->movement?std::min(missing,GetAreaRestReplenishment(area,army)):0;
            };
            const int before=safety.Damage(source,army);
            int least=before,recovery=replenishment(source,0),destination=id,bestCost=0;
            CArmy *screen=safety.BestScreen(source,army);
            if(screen&&ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            if(screen) {
                const int protectedDamage=safety.Damage(source,army,screen);
                if(protectedDamage<least)least=protectedDamage;
                else screen=nullptr;
            }
            if(DefenseAllowsDeparture(source,{army})) {
                struct Retreat { int area,cost,recovery; long long pressure; };
                std::vector<Retreat> candidates;
                for(const auto &move:PlanningReachableMoves(id,index)) {
                    CArea *target=g_Scene.GetArea(move.first);
                    if(!target||target==source||!target->info.enable||target->country!=country)continue;
                    const int restored=replenishment(target,move.second);
                    if(least==0&&restored<=recovery)continue;
                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(target->id,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({target->id,move.second,restored,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Retreat &a,const Retreat &b) {
                    if(a.pressure!=b.pressure)return a.pressure<b.pressure;
                    if(a.recovery!=b.recovery)return a.recovery>b.recovery;
                    return std::tie(a.cost,a.area)<std::tie(b.cost,b.area);
                });
                // Only wounded valuable troops enter this search; reuse legal
                // reachability and compare at most 24 actual combat forecasts.
                const size_t count=std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    const auto &candidate=candidates[i];
                    CArea *target=g_Scene.GetArea(candidate.area);
                    const int damage=safety.Damage(target,army,army);
                    if(damage>least || (damage==least &&
                       (candidate.recovery<recovery || (candidate.recovery==recovery&&candidate.cost>=bestCost))))continue;
                    least=damage;recovery=candidate.recovery;bestCost=candidate.cost;destination=target->id;screen=nullptr;
                }
            }
            // Trapped troops may still fight their way out instead of waiting
            // for a lethal attack that their available recovery cannot offset.
            if(destination==id&&!screen&&(recovery<=0||least>=army->hp||least>recovery+CombatRecovery(army)))continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.targetAreaId=destination;action.x1888=0;
            action.actionType=screen?ActionNode::MOVE_FRONT_NODE:ActionNode::MOVE_NODE;
            action.armyIndex=screen?source->GetArmyIdx(screen):index;
            return true;
        }
    }
    return false;
}

bool ChooseRangedSafetyAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country||ForecastPower(country,id)<=0)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||!IsRemote(army)||army->hp<=0||army->IsTransport()||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int before=safety.Damage(source,army);
            if(before<=0)continue;
            CArmy *screen=safety.BestScreen(source,army);
            if(screen) {
                if(ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            }
            int least=screen?safety.Damage(source,army,screen):before;
            int destination=-1;
            // A real formation change is offered before firing. A future escort
            // at the destination is never assumed to have moved to the front.
            if(least>0&&army->active&&army->movement>0) {
                struct Escape { int area,cost; long long pressure; };
                std::vector<Escape> candidates;
                for(const auto &move:PlanningReachableMoves(id,index)) {
                    if(move.first==id)continue;
                    auto target=g_Scene.GetArea(move.first);
                    if(!target||!target->info.enable)continue;
                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(move.first,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({move.first,move.second,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Escape &a,const Escape &b) {
                    return std::tie(a.pressure,a.cost,a.area)<std::tie(b.pressure,b.cost,b.area);
                });
                // Reuse this turn's reach/threat caches and bound expensive combat
                // comparisons to the least exposed destinations.
                const size_t count=std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    auto target=g_Scene.GetArea(candidates[i].area);
                    const int after=safety.Damage(target,army,army);
                    if(after>=least)continue;
                    least=after;destination=target->id;
                    if(least==0)break;
                }
            }
            if(least>=before)continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.x1888=0;
            if(destination>=0) {
                action.actionType=ActionNode::MOVE_NODE;action.targetAreaId=destination;action.armyIndex=index;
            } else {
                const int guard=source->GetArmyIdx(screen);
                if(guard<=0)continue;
                action.actionType=ActionNode::MOVE_FRONT_NODE;action.targetAreaId=id;action.armyIndex=guard;
            }
            return true;
        }
    }
    return false;
}

bool ChooseImmediateAssault(CCountry *country,ActionNode &action) {
    MAP_TIMING_SCOPE("ai-assault");
    using namespace AIStrategy;
    RangedSafety safety;safety.Reset(country,{},true);
    if(ChooseRecoveryAction(country,safety,action))return true;
    if(ChooseRangedSafetyAction(country,safety,action))return true;
    struct Attack { CArea *source,*target; CArmy *army; int index; CombatForecast hit; };
    std::vector<Attack> attacks;
    std::map<int,long long> focus;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||!army->basicAbilities||army->hp<=0||!army->active||army->movement<=0||army->IsTransport()||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            // Splash needs the full friendly-fire and stack simulation below.
            if(army->basicAbilities->adjacentSplashPercent>0||army->basicAbilities->stackSplashFalloff>0)continue;
            for(int targetId:PlanningAttackTargets(country,army,source)) {
                const auto ability=army->basicAbilities;
                const bool legal=ability->targetingMode==ARMY_TARGET_RANGE&&!ability->UsesCombatRadius()?
                    CActionAssist::Instance()->aiCheckAttackable(id,targetId,index,id):g_Scene.CheckAttackable(id,targetId,index);
                if(!legal)continue;
                CArea *target=g_Scene.GetArea(targetId);CArmy *defender=target->GetArmy(0);
                const auto hit=ForecastCombat(source,source,army,target,defender,army->hp,defender->hp);
                if(hit.damage<=0||hit.counter>=army->hp)continue;
                if(CombatDamageValue(defender,hit.damage)*5<CombatDamageValue(army,hit.counter)*3)continue;
                attacks.push_back({source,target,army,index,hit});
                focus[targetId]+=std::min(defender->hp,hit.damage);
            }
        }
    }
    if(attacks.empty())return false;
    struct Rescue { int id,need,value,power=0; std::map<CArmy *,int> costs; };
    std::map<int,Rescue> rescues;
    for(int id:country->areaIdList)if(DefenseDeadline(country,id)==1&&DefenseNeed(country,id)>0) {
        Rescue rescue;rescue.id=id;rescue.need=DefenseNeed(country,id);
        rescue.value=GarrisonSiteValue(country,g_Scene.GetArea(id));rescues.emplace(id,std::move(rescue));
    }
    // Reserve only the movement needed by otherwise uncovered imminent rescues.
    // An army may fire first if it can still arrive, or if other relief is sufficient.
    if(!rescues.empty())for(const auto &entry:PlanningArmies()) {
        CArmy *army=entry.first;CArea *source=g_Scene.GetArea(entry.second);
        if(!army->basicAbilities||army->country!=country||source->country!=country||!army->active||
           army->movement<=0||army->IsTransport()||IsConquestScenarioArmyMovementBlocked(army,source->id)||
           !DefenseAllowsDeparture(source,{army}))continue;
        for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
            auto found=rescues.find(move.first);if(found==rescues.end()||source->id==move.first)continue;
            found->second.costs[army]=move.second;found->second.power+=ArmyPower(army);
        }
    }
    int best=0;
    for(const auto &attack:attacks) {
        CArea *source=attack.source,*target=attack.target;CArmy *army=attack.army,*defender=target->GetArmy(0);
        const auto &hit=attack.hit;const auto ability=army->basicAbilities;
        const bool reliable=target->armyCount==1&&hit.killChance>=0.90&&hit.deathChance<=0.10;
        const bool mayAdvance=target->armyCount==1&&hit.killChance>0&&ability->canOccupy&&
            !ability->UsesAirstrikeAttack()&&source->info.sea==target->info.sea;
        const bool retreats=hit.counterRisk>0&&CanArmyRetreatFrom(source,army);
        const int stayingRisk=DefenseDamageRisk(source,army,std::max(0,army->hp-hit.counterRisk),reliable?target->id:-1);
        const int leavingRisk=mayAdvance||retreats?DefenseDamageRisk(source,army,0,reliable?target->id:-1):stayingRisk;
        const int risk=retreats?leavingRisk:stayingRisk+static_cast<int>(std::max(0,leavingRisk-stayingRisk)*hit.killChance);
        const int objective=AreaObjectiveValue(country,target);
        const int gain=CombatDamageValue(defender,hit.damage),loss=CombatDamageValue(army,hit.counter);
        // Keep essential defenders unless the immediate breakthrough pays for their loss.
        const int capture=mayAdvance?static_cast<int>(objective*hit.killChance):0;
        if(risk>gain*3+capture)continue;
        long long score=180+gain*6LL-loss*3LL-risk+capture+
            objective*static_cast<long long>(std::min(hit.damage,target->calcAreaArmyHp(false)))/std::max(1,target->calcAreaArmyHp(false));
        score+=static_cast<int>((240+VictoryAttackValue(defender))*hit.killChance);
        score-=static_cast<int>((UnitStrategicValue(army)+VictoryArmyValue(army)*2LL)*hit.deathChance);
        if(focus[target->id]>=defender->hp)score+=240;
        score+=CampaignTargetBonus(army,target->id);
        if(hit.counter==0&&hit.damage>1)score+=240;
        if(leavingRisk>0&&(mayAdvance||retreats)&&(!reliable||EnemyPowerAfterCapture(country,source->id,target->id)>0))
            score-=static_cast<long long>(safety.DepartureValue(source,army)*(retreats?1.0:hit.killChance));
        const int remaining=CombatMovementAfterAttack(army,target,army->movement,false,true);
        for(const auto &entry:rescues) {
            const auto &rescue=entry.second;auto reach=rescue.costs.find(army);
            if(reach==rescue.costs.end())continue;
            const int power=ArmyPower(army);
            const int after=mayAdvance||retreats||remaining<reach->second?0:
                static_cast<int>(power*static_cast<long long>(std::max(0,army->hp-hit.counterRisk))/std::max(1,army->hp));
            const int lost=std::max(0,rescue.need-std::max(0,rescue.power-power+after))-std::max(0,rescue.need-rescue.power);
            if(lost<=0)continue;
            bool relieved=false;
            if(reliable) {
                CArea *area=g_Scene.GetArea(rescue.id);std::vector<DefenseUnit> guards;
                for(int i=0;i<area->armyCount;++i)guards.emplace_back(area->GetArmy(i));
                relieved=AssessDefense(area,guards,1,target->id).fall==0;
            }
            if(!relieved)score-=rescue.value*2LL*lost/std::max(1,rescue.need);
        }
        if(IsRemote(army)) {
            CArmy *eliminated=reliable&&CanGuaranteeKill(army,source,defender,target)?defender:nullptr;
            auto screen=safety.BestScreen(source,army,eliminated);
            const int before=safety.Damage(source,army),after=safety.Damage(source,army,screen?screen:army,nullptr,eliminated);
            if(after>before&&after*4>=army->hp)continue;
            score-=safety.Risk(source,army,screen?screen:army,nullptr,eliminated)*3LL;
        }
        if(score<=best)continue;
        best=static_cast<int>(std::min(1000000LL,score));
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::ATTACK_NODE;
        action.startAreaId=source->id;action.targetAreaId=target->id;action.armyIndex=attack.index;action.x1888=0;
    }
    return best>0;
}

bool HasAdjacentThreatenedRemote(const CCountry *country, int areaId) {
    if (country == nullptr || areaId < 0 || areaId >= g_Scene.GetNumAreas()) return false;
    int adjacentCount = g_Scene.GetNumAdjacentAreas(areaId);
    for (int index = 0; index < adjacentCount; index++) {
        CArea *area = AIStrategy::PlanningArea(g_Scene.GetAdjacentAreaID(areaId, index));
        if (area != nullptr && AIStrategy::HasThreatenedRemote(country, area)) return true;
    }
    return false;
}

bool HasLocalRemoteProtector(CArea *area) {
    if (area == nullptr) return false;
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = area->GetArmy(index);
        if (army != nullptr && army->hp > 0 && AIStrategy::IsLandCombat(army) &&
            !AIStrategy::IsRemote(army) && !AIStrategy::IsLowHealth(army, 0.25f) &&
            !(AIStrategy::IsHighValue(army) &&
              AIStrategy::IsLowHealth(army, 0.35f))) return true;
    }
    return false;
}

bool IsMobilizableRemoteProtector(const CCountry *country, CArmy *army) {
    if (army == nullptr || army->hp <= 0 || !army->active || army->movement <= 0 ||
        army->country != country || !AIStrategy::IsLandCombat(army) ||
        AIStrategy::IsRemote(army)) return false;
    if (AIStrategy::IsLowHealth(army, 0.25f)) return false;
    if (AIStrategy::IsHighValue(army) && AIStrategy::IsLowHealth(army, 0.35f)) return false;
    return true;
}

bool HasMobilizableRemoteProtector(const CCountry *country) {
    if (country == nullptr) return false;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || !AIStrategy::HasThreatenedRemote(country, area) ||
            HasLocalRemoteProtector(area)) continue;
        for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
            CArea *adjacent = g_Scene.GetArea(adjacentId);
            if (adjacent == nullptr || adjacent->country != country ||
                !AIStrategy::IsFriendly(country, adjacent)) continue;
            for (int armyIndex = 0; armyIndex < adjacent->armyCount; armyIndex++) {
                CArmy *protector = adjacent->GetArmy(armyIndex);
                if (IsMobilizableRemoteProtector(country, protector) &&
                    area->CanContainArmy(protector)) return true;
            }
        }
    }
    return false;
}

bool NeedsRemoteProtector(const CCountry *country) {
    if (country == nullptr) return false;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || !AIStrategy::HasThreatenedRemote(country, area)) continue;
        if (HasLocalRemoteProtector(area)) continue;
        bool hasProtector = false;
        for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
            if (hasProtector) break;
            CArea *adjacent = g_Scene.GetArea(adjacentId);
            if (adjacent == nullptr || adjacent->country != country ||
                !AIStrategy::IsFriendly(country, adjacent)) continue;
            for (int armyIndex = 0; armyIndex < adjacent->armyCount; armyIndex++) {
                CArmy *protector = adjacent->GetArmy(armyIndex);
                if (IsMobilizableRemoteProtector(country, protector) &&
                    area->CanContainArmy(protector)) {
                    hasProtector = true;
                    break;
                }
            }
        }
        if (!hasProtector) return true;
    }
    return false;
}

int ComputeArmyActionPriority(const CCountry *country, int areaId, CArmy *army) {
    if (army == nullptr || !army->active) return INT_MIN;
    int detail = std::max(0, army->movement) + std::max(0, army->level) * 10;
    bool woundedHighValue = AIStrategy::IsHighValue(army) &&
                            AIStrategy::IsLowHealth(army, 0.35f);

    if (IsMobilizableRemoteProtector(country, army) &&
        HasAdjacentThreatenedRemote(country, areaId)) return 60000 + detail;
    if (AIStrategy::IsRemote(army) &&
        AIStrategy::AdjacentEnemyHp(country, areaId) > 0) return 55000 + detail;
    if (woundedHighValue) return 50000 + detail;
    if (army->IsTransport()) return 40000 + detail;
    if (army->HasCard(COMMANDER)) {
        return (AIStrategy::IsFrontline(country, areaId) ? 25000 : 30000) + detail;
    }
    return detail;
}

int ArmyActionPriority(const CCountry *country, int areaId, CArmy *army) {
    if (!army || !army->active) return INT_MIN;
    struct CachedPriority { AIStrategy::PlanningDependency dependency; int source = -1, value = 0; };
    static std::map<CArmy *, CachedPriority> priorities;
    static std::uint64_t epoch = 0;
    if (epoch != AIStrategy::PlanningEpoch()) { priorities.clear(); epoch = AIStrategy::PlanningEpoch(); }
    auto found = priorities.find(army);
    if (found == priorities.end()) {
        if (priorities.size() >= 4096) priorities.erase(priorities.begin());
        found = priorities.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached = found->second;
    if (cached.source == areaId && cached.dependency.Valid()) return cached.value;
    AIStrategy::PlanningReadScope read(cached.dependency);
    AIStrategy::PlanningArea(areaId); AIStrategy::WatchPlanningRules();
    cached.source = areaId; cached.value = ComputeArmyActionPriority(country,areaId,army);
    return cached.value;
}
"############], after: r############"PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
    auto compute=[&](bool *reusable) {
        PreparedMove result;
        auto consider=[&](int step,int bonus) {
            if(step<0||!AIStrategy::PlanningCanMove(source->id,step,index))return;
            CArea *target=g_Scene.GetArea(step);
            if(reusable&&AIStrategy::DefenseNeed(source->country,step)>0)*reusable=false;
            const int score=AIStrategy::MoveValue(source,target,army,GetArmyTransitionMovementCost(army,source->id,step))+bonus;
            const int value=AIStrategy::ConstrainMoveValue(source,target,army,score);
            if(value>result.value){result.target=step;result.value=value;}
        };
        int step=-1,bonus=0;
        if(AIStrategy::OperationMove(army,step,bonus))consider(step,bonus);
        if(AIStrategy::CampaignMove(army,step,bonus))consider(step,bonus);
        return result;
    };
    int objective=0;
    // Screening reads the current tactical roster; retain its full calculation.
    if(!AIStrategy::PlanningScopeActive()||AIStrategy::IsRemote(army)||
       AIStrategy::DefenseDeadline(source->country,source->id)>0||
       !AIStrategy::ReadPlanningObjective(source->country,source->id,objective))return compute(nullptr);
    struct CachedMove {
        AIStrategy::PlanningDependency dependency;
        std::array<int,12> operation{};
        std::array<int,4> campaign{};
        PreparedMove value;
        int source=-1,index=-1;
    };
    static std::unordered_map<CArmy *,CachedMove> cache;
    static std::uint64_t epoch=0;
    if(epoch!=AIStrategy::PlanningEpoch()){cache.clear();epoch=AIStrategy::PlanningEpoch();}
    auto found=cache.find(army);
    if(found==cache.end()) {
        if(cache.size()>=4096)cache.erase(cache.begin());
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const auto operation=AIStrategy::ReadOperationMoveInputs(army);
    const auto campaign=AIStrategy::ReadCampaignMoveInputs(army);
    if(cached.source==source->id&&cached.index==index&&cached.operation==operation&&
       cached.campaign==campaign&&cached.dependency.Valid())return cached.value;
    AIStrategy::PlanningReadScope read(cached.dependency);
    AIStrategy::PlanningArea(source->id);AIStrategy::WatchPlanningRules();
    AIStrategy::WatchPlanningInitialDefense(source->id);
    cached.source=source->id;cached.index=index;cached.operation=operation;cached.campaign=campaign;
    bool reusable=true;
    cached.value=compute(&reusable);
    if(!reusable)cached.dependency.Clear();
    return cached.value;
}

int CombatDamageValue(CArmy *army,int damage) {
    return static_cast<int>(AIStrategy::UnitStrategicValue(army)*
        static_cast<long long>(std::min(army->hp,std::max(0,damage)))/std::max(1,army->GetMaxStrength()));
}

long long ProtectedStackRisk(CArea *area,AIStrategy::RangedSafety &safety,CArmy *front=nullptr) {
    long long risk=0;
    for(int i=0;i<area->armyCount;++i) {
        CArmy *army=area->GetArmy(i);
        if(AIStrategy::IsRemote(army)||AIStrategy::NeedsRecovery(army))risk+=safety.Risk(area,army,front);
    }
    return risk;
}

bool ChooseRecoveryAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!NeedsRecovery(army)||!army->active||army->movement<=0||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int missing=std::max(0,army->GetMaxStrength()-army->hp-CombatRecovery(army));
            auto replenishment=[&](CArea *area,int cost) {
                return cost<army->movement?std::min(missing,GetAreaRestReplenishment(area,army)):0;
            };
            const int before=safety.Damage(source,army);
            int least=before,recovery=replenishment(source,0),destination=id,bestCost=0;
            CArmy *screen=safety.BestScreen(source,army);
            if(screen&&ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            if(screen) {
                const int protectedDamage=safety.Damage(source,army,screen);
                if(protectedDamage<least)least=protectedDamage;
                else screen=nullptr;
            }
            if(DefenseAllowsDeparture(source,{army})) {
                struct Retreat { int area,cost,recovery; long long pressure; };
                std::vector<Retreat> candidates;
                for(const auto &move:PlanningReachableMoves(id,index)) {
                    CArea *target=g_Scene.GetArea(move.first);
                    if(!target||target==source||!target->info.enable||target->country!=country)continue;
                    const int restored=replenishment(target,move.second);
                    if(least==0&&restored<=recovery)continue;
                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(target->id,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({target->id,move.second,restored,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Retreat &a,const Retreat &b) {
                    if(a.pressure!=b.pressure)return a.pressure<b.pressure;
                    if(a.recovery!=b.recovery)return a.recovery>b.recovery;
                    return std::tie(a.cost,a.area)<std::tie(b.cost,b.area);
                });
                // Only wounded valuable troops enter this search; reuse legal
                // reachability and compare at most 24 actual combat forecasts.
                const size_t count=std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    const auto &candidate=candidates[i];
                    CArea *target=g_Scene.GetArea(candidate.area);
                    const int damage=safety.Damage(target,army,army);
                    if(damage>least || (damage==least &&
                       (candidate.recovery<recovery || (candidate.recovery==recovery&&candidate.cost>=bestCost))))continue;
                    least=damage;recovery=candidate.recovery;bestCost=candidate.cost;destination=target->id;screen=nullptr;
                }
            }
            // Trapped troops may still fight their way out instead of waiting
            // for a lethal attack that their available recovery cannot offset.
            if(destination==id&&!screen&&(recovery<=0||least>=army->hp||least>recovery+CombatRecovery(army)))continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.targetAreaId=destination;action.x1888=0;
            action.actionType=screen?ActionNode::MOVE_FRONT_NODE:ActionNode::MOVE_NODE;
            action.armyIndex=screen?source->GetArmyIdx(screen):index;
            return true;
        }
    }
    return false;
}

bool ChooseRangedSafetyAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country||ForecastPower(country,id)<=0)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||!IsRemote(army)||army->hp<=0||army->IsTransport()||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int before=safety.Damage(source,army);
            if(before<=0)continue;
            CArmy *screen=safety.BestScreen(source,army);
            if(screen) {
                if(ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            }
            int least=screen?safety.Damage(source,army,screen):before;
            int destination=-1;
            // A real formation change is offered before firing. A future escort
            // at the destination is never assumed to have moved to the front.
            if(least>0&&army->active&&army->movement>0) {
                struct Escape { int area,cost; long long pressure; };
                std::vector<Escape> candidates;
                for(const auto &move:PlanningReachableMoves(id,index)) {
                    if(move.first==id)continue;
                    auto target=g_Scene.GetArea(move.first);
                    if(!target||!target->info.enable)continue;
                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(move.first,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({move.first,move.second,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Escape &a,const Escape &b) {
                    return std::tie(a.pressure,a.cost,a.area)<std::tie(b.pressure,b.cost,b.area);
                });
                // Reuse this turn's reach/threat caches and bound expensive combat
                // comparisons to the least exposed destinations.
                const size_t count=std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    auto target=g_Scene.GetArea(candidates[i].area);
                    const int after=safety.Damage(target,army,army);
                    if(after>=least)continue;
                    least=after;destination=target->id;
                    if(least==0)break;
                }
            }
            if(least>=before)continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.x1888=0;
            if(destination>=0) {
                action.actionType=ActionNode::MOVE_NODE;action.targetAreaId=destination;action.armyIndex=index;
            } else {
                const int guard=source->GetArmyIdx(screen);
                if(guard<=0)continue;
                action.actionType=ActionNode::MOVE_FRONT_NODE;action.targetAreaId=id;action.armyIndex=guard;
            }
            return true;
        }
    }
    return false;
}

struct PreparedCapture { int target=-1,cost=0,value=0; };

PreparedCapture BestImmediateCapture(CArea *source,CArmy *army,int index,AIStrategy::RangedSafety &safety) {
    using namespace AIStrategy;
    if(!army->basicAbilities->canOccupy||NeedsRecovery(army))return {};
    struct CachedCapture { PlanningDependency dependency; int source=-1; PreparedCapture result; };
    static std::map<CArmy *,CachedCapture> captures;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){captures.clear();epoch=PlanningEpoch();}
    auto found=captures.find(army);
    if(found==captures.end()) {
        if(captures.size()>=4096)captures.erase(captures.begin());
        found=captures.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.source==source->id&&cached.dependency.Valid())return cached.result;
    PlanningReadScope read(cached.dependency);PlanningArea(source->id);WatchPlanningRules();
    cached.source=source->id;cached.result={};
    if(!DefenseAllowsDeparture(source,{army}))return cached.result;
    const bool opensThreat=source->armyCount==1&&ForecastPower(source->country,source->id)>0;
    struct Candidate { int target,cost,value,pressure; };
    std::vector<Candidate> candidates;
    for(const auto &move:PlanningReachableMoves(source->id,index)) {
        CArea *target=PlanningArea(move.first);
        if(!target||target->armyCount>0||target->country==source->country||IsFriendly(source->country,target)||
           !CanCountryOccupyTerritory(source->country,target->country,IsDiplomacyAiControlled(source->country)))continue;
        const int objective=AreaObjectiveValue(source->country,target);
        const int income=static_cast<int>(std::min(500LL,(std::max(0,target->GetRealTax())*2LL+
            std::max(0,target->GetIndustry())*3LL)*3));
        // A real capture competes with immediate damage before either spends
        // this army's movement. Multi-edge costs come from runtime reachability.
        const int value=240+objective*2+income-move.second*20-HoldValue(source,army);
        if(value>0)candidates.push_back({move.first,move.second,value,ExpectedEnemyPower(source->country,move.first)});
    }
    std::stable_sort(candidates.begin(),candidates.end(),[](const Candidate &a,const Candidate &b) {
        return a.value!=b.value?a.value>b.value:std::tie(a.cost,a.target)<std::tie(b.cost,b.target);
    });
    int forecasts=0;
    for(const auto &candidate:candidates) {
        if(candidate.value<=cached.result.value)break;
        int value=candidate.value;
        if(candidate.pressure>0||opensThreat) {
            if(forecasts>=8)continue;
            ++forecasts;
            CArea *target=PlanningArea(candidate.target);
            const int damage=safety.Damage(target,army,army);
            if((IsHighValue(army)&&damage>=army->hp)||
               (IsRemote(army)&&damage>0&&damage>=safety.Damage(source,army)))continue;
            value-=CombatDamageValue(army,damage)*3;
        }
        if(value>cached.result.value) {
            cached.result.target=candidate.target;cached.result.cost=candidate.cost;cached.result.value=value;
        }
    }
    return cached.result;
}

bool ChooseImmediateAssault(CCountry *country,ActionNode &action) {
    MAP_TIMING_SCOPE("ai-assault");
    using namespace AIStrategy;
    RangedSafety safety;safety.Reset(country,{},true);
    if(ChooseRecoveryAction(country,safety,action))return true;
    if(ChooseRangedSafetyAction(country,safety,action))return true;
    struct Attack { CArea *source,*target; CArmy *army; int index; CombatForecast hit; };
    std::vector<Attack> attacks;
    struct Capture { CArea *source; CArmy *army; int index; PreparedCapture move; };
    std::vector<Capture> captures;
    std::map<CArmy *,PreparedCapture> captureOpportunities;
    std::map<int,long long> focus;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||!army->basicAbilities||army->hp<=0||!army->active||army->movement<=0||army->IsTransport()||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const auto capture=BestImmediateCapture(source,army,index,safety);
            if(capture.value>0) {
                captures.push_back({source,army,index,capture});
                captureOpportunities.emplace(army,capture);
            }
            // Splash needs the full friendly-fire and stack simulation below.
            if(army->basicAbilities->adjacentSplashPercent>0||army->basicAbilities->stackSplashFalloff>0)continue;
            for(int targetId:PlanningAttackTargets(country,army,source)) {
                const auto ability=army->basicAbilities;
                const bool legal=ability->targetingMode==ARMY_TARGET_RANGE&&!ability->UsesCombatRadius()?
                    CActionAssist::Instance()->aiCheckAttackable(id,targetId,index,id):g_Scene.CheckAttackable(id,targetId,index);
                if(!legal)continue;
                CArea *target=g_Scene.GetArea(targetId);CArmy *defender=target->GetArmy(0);
                const auto hit=ForecastCombat(source,source,army,target,defender,army->hp,defender->hp);
                if(hit.damage<=0||hit.counter>=army->hp)continue;
                if(CombatDamageValue(defender,hit.damage)*5<CombatDamageValue(army,hit.counter)*3)continue;
                attacks.push_back({source,target,army,index,hit});
                focus[targetId]+=std::min(defender->hp,hit.damage);
            }
        }
    }
    if(attacks.empty()&&captures.empty())return false;
    struct Rescue { int id,need,value,power=0; std::map<CArmy *,int> costs; };
    std::map<int,Rescue> rescues;
    for(int id:country->areaIdList)if(DefenseDeadline(country,id)==1&&DefenseNeed(country,id)>0) {
        Rescue rescue;rescue.id=id;rescue.need=DefenseNeed(country,id);
        rescue.value=GarrisonSiteValue(country,g_Scene.GetArea(id));rescues.emplace(id,std::move(rescue));
    }
    // Reserve only the movement needed by otherwise uncovered imminent rescues.
    // An army may fire first if it can still arrive, or if other relief is sufficient.
    if(!rescues.empty())for(const auto &entry:PlanningArmies()) {
        CArmy *army=entry.first;CArea *source=g_Scene.GetArea(entry.second);
        if(!army->basicAbilities||army->country!=country||source->country!=country||!army->active||
           army->movement<=0||army->IsTransport()||IsConquestScenarioArmyMovementBlocked(army,source->id)||
           !DefenseAllowsDeparture(source,{army}))continue;
        for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
            auto found=rescues.find(move.first);if(found==rescues.end()||source->id==move.first)continue;
            found->second.costs[army]=move.second;found->second.power+=ArmyPower(army);
        }
    }
    int best=0;
    int captureUnitValue=INT_MAX;
    for(const auto &capture:captures) {
        long long score=capture.move.value;
        for(const auto &entry:rescues) {
            const auto &rescue=entry.second;
            if(!rescue.costs.count(capture.army))continue;
            const int lost=std::max(0,rescue.need-rescue.power+ArmyPower(capture.army))-
                std::max(0,rescue.need-rescue.power);
            score-=rescue.value*2LL*lost/std::max(1,rescue.need);
        }
        const int unitValue=UnitStrategicValue(capture.army);
        if(score<=0||score<best||(score==best&&unitValue>=captureUnitValue))continue;
        best=static_cast<int>(std::min(1000000LL,score));captureUnitValue=unitValue;
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::MOVE_NODE;
        action.startAreaId=capture.source->id;action.targetAreaId=capture.move.target;
        action.armyIndex=capture.index;action.x1888=0;
    }
    for(const auto &attack:attacks) {
        CArea *source=attack.source,*target=attack.target;CArmy *army=attack.army,*defender=target->GetArmy(0);
        const auto &hit=attack.hit;const auto ability=army->basicAbilities;
        const bool reliable=target->armyCount==1&&hit.killChance>=0.90&&hit.deathChance<=0.10;
        const bool mayAdvance=target->armyCount==1&&hit.killChance>0&&ability->canOccupy&&
            !ability->UsesAirstrikeAttack()&&source->info.sea==target->info.sea;
        const bool retreats=hit.counterRisk>0&&CanArmyRetreatFrom(source,army);
        const int stayingRisk=DefenseDamageRisk(source,army,std::max(0,army->hp-hit.counterRisk),reliable?target->id:-1);
        const int leavingRisk=mayAdvance||retreats?DefenseDamageRisk(source,army,0,reliable?target->id:-1):stayingRisk;
        const int risk=retreats?leavingRisk:stayingRisk+static_cast<int>(std::max(0,leavingRisk-stayingRisk)*hit.killChance);
        const int objective=AreaObjectiveValue(country,target);
        const int gain=CombatDamageValue(defender,hit.damage),loss=CombatDamageValue(army,hit.counter);
        // Keep essential defenders unless the immediate breakthrough pays for their loss.
        const int capture=mayAdvance?static_cast<int>(objective*hit.killChance):0;
        if(risk>gain*3+capture)continue;
        long long score=180+gain*6LL-loss*3LL-risk+capture+
            objective*static_cast<long long>(std::min(hit.damage,target->calcAreaArmyHp(false)))/std::max(1,target->calcAreaArmyHp(false));
        score+=static_cast<int>((240+VictoryAttackValue(defender))*hit.killChance);
        score-=static_cast<int>((UnitStrategicValue(army)+VictoryArmyValue(army)*2LL)*hit.deathChance);
        if(focus[target->id]>=defender->hp)score+=240;
        score+=CampaignTargetBonus(army,target->id);
        if(hit.counter==0&&hit.damage>1)score+=240;
        if(leavingRisk>0&&(mayAdvance||retreats)&&(!reliable||EnemyPowerAfterCapture(country,source->id,target->id)>0))
            score-=static_cast<long long>(safety.DepartureValue(source,army)*(retreats?1.0:hit.killChance));
        const int remaining=CombatMovementAfterAttack(army,target,army->movement,false,true);
        const auto captureOpportunity=captureOpportunities.find(army);
        if(captureOpportunity!=captureOpportunities.end()&&
           (remaining<captureOpportunity->second.cost||mayAdvance||retreats))
            score-=captureOpportunity->second.value;
        for(const auto &entry:rescues) {
            const auto &rescue=entry.second;auto reach=rescue.costs.find(army);
            if(reach==rescue.costs.end())continue;
            const int power=ArmyPower(army);
            const int after=mayAdvance||retreats||remaining<reach->second?0:
                static_cast<int>(power*static_cast<long long>(std::max(0,army->hp-hit.counterRisk))/std::max(1,army->hp));
            const int lost=std::max(0,rescue.need-std::max(0,rescue.power-power+after))-std::max(0,rescue.need-rescue.power);
            if(lost<=0)continue;
            bool relieved=false;
            if(reliable) {
                CArea *area=g_Scene.GetArea(rescue.id);std::vector<DefenseUnit> guards;
                for(int i=0;i<area->armyCount;++i)guards.emplace_back(area->GetArmy(i));
                relieved=AssessDefense(area,guards,1,target->id).fall==0;
            }
            if(!relieved)score-=rescue.value*2LL*lost/std::max(1,rescue.need);
        }
        if(IsRemote(army)) {
            CArmy *eliminated=reliable&&CanGuaranteeKill(army,source,defender,target)?defender:nullptr;
            auto screen=safety.BestScreen(source,army,eliminated);
            const int before=safety.Damage(source,army),after=safety.Damage(source,army,screen?screen:army,nullptr,eliminated);
            if(after>before&&after*4>=army->hp)continue;
            score-=safety.Risk(source,army,screen?screen:army,nullptr,eliminated)*3LL;
        }
        if(score<=best)continue;
        best=static_cast<int>(std::min(1000000LL,score));
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::ATTACK_NODE;
        action.startAreaId=source->id;action.targetAreaId=target->id;action.armyIndex=attack.index;action.x1888=0;
    }
    return best>0;
}

bool HasAdjacentThreatenedRemote(const CCountry *country, int areaId) {
    if (country == nullptr || areaId < 0 || areaId >= g_Scene.GetNumAreas()) return false;
    int adjacentCount = g_Scene.GetNumAdjacentAreas(areaId);
    for (int index = 0; index < adjacentCount; index++) {
        CArea *area = AIStrategy::PlanningArea(g_Scene.GetAdjacentAreaID(areaId, index));
        if (area != nullptr && AIStrategy::HasThreatenedRemote(country, area)) return true;
    }
    return false;
}

bool HasLocalRemoteProtector(CArea *area) {
    if (area == nullptr) return false;
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = area->GetArmy(index);
        if (army != nullptr && army->hp > 0 && AIStrategy::IsLandCombat(army) &&
            !AIStrategy::IsRemote(army) && !AIStrategy::IsLowHealth(army, 0.25f) &&
            !(AIStrategy::IsHighValue(army) &&
              AIStrategy::IsLowHealth(army, 0.35f))) return true;
    }
    return false;
}

bool IsMobilizableRemoteProtector(const CCountry *country, CArmy *army) {
    if (army == nullptr || army->hp <= 0 || !army->active || army->movement <= 0 ||
        army->country != country || !AIStrategy::IsLandCombat(army) ||
        AIStrategy::IsRemote(army)) return false;
    if (AIStrategy::IsLowHealth(army, 0.25f)) return false;
    if (AIStrategy::IsHighValue(army) && AIStrategy::IsLowHealth(army, 0.35f)) return false;
    return true;
}

bool HasMobilizableRemoteProtector(const CCountry *country) {
    if (country == nullptr) return false;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || !AIStrategy::HasThreatenedRemote(country, area) ||
            HasLocalRemoteProtector(area)) continue;
        for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
            CArea *adjacent = g_Scene.GetArea(adjacentId);
            if (adjacent == nullptr || adjacent->country != country ||
                !AIStrategy::IsFriendly(country, adjacent)) continue;
            for (int armyIndex = 0; armyIndex < adjacent->armyCount; armyIndex++) {
                CArmy *protector = adjacent->GetArmy(armyIndex);
                if (IsMobilizableRemoteProtector(country, protector) &&
                    area->CanContainArmy(protector)) return true;
            }
        }
    }
    return false;
}

bool NeedsRemoteProtector(const CCountry *country) {
    if (country == nullptr) return false;
    for (int areaId: country->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || !AIStrategy::HasThreatenedRemote(country, area)) continue;
        if (HasLocalRemoteProtector(area)) continue;
        bool hasProtector = false;
        for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
            if (hasProtector) break;
            CArea *adjacent = g_Scene.GetArea(adjacentId);
            if (adjacent == nullptr || adjacent->country != country ||
                !AIStrategy::IsFriendly(country, adjacent)) continue;
            for (int armyIndex = 0; armyIndex < adjacent->armyCount; armyIndex++) {
                CArmy *protector = adjacent->GetArmy(armyIndex);
                if (IsMobilizableRemoteProtector(country, protector) &&
                    area->CanContainArmy(protector)) {
                    hasProtector = true;
                    break;
                }
            }
        }
        if (!hasProtector) return true;
    }
    return false;
}

int ComputeArmyActionPriority(const CCountry *country, int areaId, CArmy *army) {
    if (army == nullptr || !army->active) return INT_MIN;
    int detail = std::max(0, army->movement) + std::max(0, army->level) * 10;
    bool woundedHighValue = AIStrategy::IsHighValue(army) &&
                            AIStrategy::IsLowHealth(army, 0.35f);

    if (IsMobilizableRemoteProtector(country, army) &&
        HasAdjacentThreatenedRemote(country, areaId)) return 60000 + detail;
    if (AIStrategy::IsRemote(army) &&
        AIStrategy::AdjacentEnemyHp(country, areaId) > 0) return 55000 + detail;
    if (woundedHighValue) return 50000 + detail;
    if (army->IsTransport()) return 40000 + detail;
    if (army->HasCard(COMMANDER)) {
        return (AIStrategy::IsFrontline(country, areaId) ? 25000 : 30000) + detail;
    }
    return detail;
}

int ArmyActionPriority(const CCountry *country, int areaId, CArmy *army) {
    if (!army || !army->active) return INT_MIN;
    struct CachedPriority { AIStrategy::PlanningDependency dependency; int source = -1, value = 0; };
    static std::map<CArmy *, CachedPriority> priorities;
    static std::uint64_t epoch = 0;
    if (epoch != AIStrategy::PlanningEpoch()) { priorities.clear(); epoch = AIStrategy::PlanningEpoch(); }
    auto found = priorities.find(army);
    if (found == priorities.end()) {
        if (priorities.size() >= 4096) priorities.erase(priorities.begin());
        found = priorities.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached = found->second;
    if (cached.source == areaId && cached.dependency.Valid()) return cached.value;
    AIStrategy::PlanningReadScope read(cached.dependency);
    AIStrategy::PlanningArea(areaId); AIStrategy::WatchPlanningRules();
    cached.source = areaId; cached.value = ComputeArmyActionPriority(country,areaId,army);
    return cached.value;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"void CActionAI::moveAndAttack() {
    MAP_TIMING_SCOPE("ai-move");
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    AIStrategy::BeginActionPlanning(country);
    static MapTimingStats moveChoiceTiming;
    MapTimingScope moveChoiceScope("ai-move-choice",moveChoiceTiming);
    AIStrategy::RefreshCampaignMoveInputs(country);
    CActionAssist *assist = CActionAssist::Instance();
    int guardSource=-1,guardIndex=-1,guardTarget=-1;
    const int guardValue=AIStrategy::ChooseGarrisonMove(country,guardSource,guardIndex,guardTarget);
    std::vector<std::pair<int, int>> areas;
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || area->country != country || !area->info.enable || !area->IsActive()) continue;
        areas.emplace_back(INT_MIN,id);
    }
    auto priorityOf=[&](std::pair<int,int> &entry) {
        if(entry.first!=INT_MIN)return entry.first;
        const int id=entry.second;CArea *area=g_Scene.GetArea(id);
        int priority = INT_MIN;
        for (int i = 0; i < area->armyCount; ++i) {
            CArmy *army = area->GetArmy(i);
            if (army == nullptr || !army->active) continue;
            int value = std::max(0, ArmyActionPriority(country, id, army) / 100);
            for (const auto &attack : AIStrategy::AttackOptions(army)) value = std::max(value, attack.second);
            priority = std::max(priority, value);
        }
        return entry.first=priority;
    };
    int restArea = -1, restArmy = -1;
    int bestValue = guardValue;
    ActionNode bestAction{};
    std::pair<int,int> *bestArea=nullptr;
    if(guardValue>0) {
        bestAction.cardId=INVALID_CARD;bestAction.actionType=ActionNode::MOVE_NODE;
        bestAction.startAreaId=guardSource;bestAction.targetAreaId=guardTarget;
        bestAction.armyIndex=guardIndex;bestAction.x1888=0;
    }
    // Execute the best legal attack or already evaluated plan before opening a
    // whole-map route search for every idle unit. Every real action replans again.
    for(auto &entry:areas) {
        CArea *area=g_Scene.GetArea(entry.second);
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||!army->basicAbilities||!army->active||army->movement<=0)continue;
            auto offer=[&](int target,int value,bool attack) {
                if(value<bestValue||value<=0)return;
                // Original stable area sorting affects only equal action values.
                // Keep guard precedence and country/stack order, evaluating the
                // area priority only when another area actually ties the winner.
                if(value==bestValue&&(!bestArea||bestArea==&entry||priorityOf(entry)<=priorityOf(*bestArea)))return;
                bestArea=&entry;
                bestValue=value;bestAction={};bestAction.cardId=INVALID_CARD;
                bestAction.actionType=attack?ActionNode::ATTACK_NODE:ActionNode::MOVE_NODE;
                bestAction.startAreaId=area->id;bestAction.targetAreaId=target;bestAction.armyIndex=index;bestAction.x1888=0;
            };
            for(const auto &attack:AIStrategy::AttackOptions(army))offer(attack.first,attack.second,true);
            const auto move=BestPlannedMove(area,army,index);
            offer(move.target,move.value,false);
        }
    }
    const bool searchRoutes=bestValue<=0;
    if(searchRoutes)for(const auto &entry:areas) {
        CArea *area=g_Scene.GetArea(entry.second);
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            int target=-1,bonus=0;
            if(!AIStrategy::MobilizeIdleArmy(army,target,bonus))continue;
            CArea *next=g_Scene.GetArea(target);
            const int score=AIStrategy::MoveValue(area,next,army,GetArmyTransitionMovementCost(army,area->id,target))+
                AIStrategy::AssignedActionCost(army,target)+bonus;
            const int value=AIStrategy::ConstrainMoveValue(area,next,army,score);
            if(value<=bestValue)continue;
            bestValue=value;bestAction={};bestAction.cardId=INVALID_CARD;
            bestAction.actionType=ActionNode::MOVE_NODE;bestAction.startAreaId=area->id;
            bestAction.targetAreaId=target;bestAction.armyIndex=index;bestAction.x1888=0;
        }
    }
    const bool mobilized=searchRoutes&&bestValue>0;
    if(searchRoutes) {
        for(auto &entry:areas)priorityOf(entry);
        areas.erase(std::remove_if(areas.begin(),areas.end(),[](const std::pair<int,int> &entry){return entry.first==INT_MIN;}),areas.end());
        std::stable_sort(areas.begin(),areas.end(),[](const std::pair<int,int> &a,const std::pair<int,int> &b){return a.first>b.first;});
    }
    for (const auto &entry : areas) {
        if(!searchRoutes||mobilized)break;
        CArea *area = g_Scene.GetArea(entry.second);
        AIStrategy::ClearAttackCandidateMarks();
        assist->actionToNextAreaTargetIdList.clear();
        const int first = this->setArmyAction(area);
        if (first < 0 || assist->actionToNextAreaTargetIdList.empty()) continue;
        const auto &best = assist->actionToNextAreaTargetIdList[this->getMaxId()];
        if (best.targetValue <= 0) {
            if(restArea<0)for(int index=0;index<area->armyCount;++index) {
                CArmy *army=area->GetArmy(index);
                if(army&&army->active&&army->movement>0&&army->hp<army->GetMaxStrength()&&GetAreaRestReplenishment(area,army)>0) {
                    restArea=area->id;restArmy=index;break;
                }
            }
            continue;
        }
        if (best.targetValue <= bestValue) continue;
        bestValue = best.targetValue;
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = AIStrategy::IsMarkedAttackCandidate(area->id,
                best.actionToNextAreaTargetId, best.actionToNextAreaArmyIndex)
                ? ActionNode::ATTACK_NODE : ActionNode::MOVE_NODE;
        assist->actionNode.startAreaId = area->id;
        assist->actionNode.targetAreaId = best.actionToNextAreaTargetId;
        assist->actionNode.armyIndex = best.actionToNextAreaArmyIndex;
        assist->actionNode.x1888 = 0;
        bestAction = assist->actionNode;
    }
    if (bestValue > 0) {
        if (AIStrategy::PrepareAttack(country, bestAction, assist->actionNode)) {
            this->action = true;
            return;
        }
        assist->actionNode = bestAction;
        if (bestAction.actionType == ActionNode::MOVE_NODE)
            AIStrategy::CommitStrategicMove(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex), bestAction.targetAreaId);
        AIStrategy::CommitOperationAction(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex),
                bestAction.targetAreaId, bestAction.actionType == ActionNode::ATTACK_NODE);
        this->action = true;
        return;
    }
    if (restArea >= 0) {
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = ActionNode::MOVE_NODE;
        assist->actionNode.startAreaId = restArea;
        assist->actionNode.targetAreaId = restArea;
        assist->actionNode.armyIndex = restArmy;
        assist->actionNode.x1888 = 0;
        this->action = true;
    }
}
"############], after: r############"void CActionAI::moveAndAttack() {
    MAP_TIMING_SCOPE("ai-move");
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    AIStrategy::BeginActionPlanning(country);
    static MapTimingStats moveChoiceTiming;
    MapTimingScope moveChoiceScope("ai-move-choice",moveChoiceTiming);
    AIStrategy::RefreshCampaignMoveInputs(country);
    CActionAssist *assist = CActionAssist::Instance();
    int guardSource=-1,guardIndex=-1,guardTarget=-1;
    const int guardValue=AIStrategy::ChooseGarrisonMove(country,guardSource,guardIndex,guardTarget);
    std::vector<std::pair<int, int>> areas;
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || area->country != country || !area->info.enable || !area->IsActive()) continue;
        areas.emplace_back(INT_MIN,id);
    }
    auto priorityOf=[&](std::pair<int,int> &entry) {
        if(entry.first!=INT_MIN)return entry.first;
        const int id=entry.second;CArea *area=g_Scene.GetArea(id);
        int priority = INT_MIN;
        for (int i = 0; i < area->armyCount; ++i) {
            CArmy *army = area->GetArmy(i);
            if (army == nullptr || !army->active) continue;
            int value = std::max(0, ArmyActionPriority(country, id, army) / 100);
            for (const auto &attack : AIStrategy::AttackOptions(army)) value = std::max(value, attack.second);
            priority = std::max(priority, value);
        }
        return entry.first=priority;
    };
    int restArea = -1, restArmy = -1;
    int bestValue = guardValue;
    ActionNode bestAction{};
    std::pair<int,int> *bestArea=nullptr;
    if(guardValue>0) {
        bestAction.cardId=INVALID_CARD;bestAction.actionType=ActionNode::MOVE_NODE;
        bestAction.startAreaId=guardSource;bestAction.targetAreaId=guardTarget;
        bestAction.armyIndex=guardIndex;bestAction.x1888=0;
    }
    // Execute the best legal attack or already evaluated plan before opening a
    // whole-map route search for every idle unit. Every real action replans again.
    for(auto &entry:areas) {
        CArea *area=g_Scene.GetArea(entry.second);
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||!army->basicAbilities||!army->active||army->movement<=0)continue;
            auto offer=[&](int target,int value,bool attack) {
                if(value<bestValue||value<=0)return;
                // Original stable area sorting affects only equal action values.
                // Keep guard precedence and country/stack order, evaluating the
                // area priority only when another area actually ties the winner.
                if(value==bestValue&&(!bestArea||bestArea==&entry||priorityOf(entry)<=priorityOf(*bestArea)))return;
                bestArea=&entry;
                bestValue=value;bestAction={};bestAction.cardId=INVALID_CARD;
                bestAction.actionType=attack?ActionNode::ATTACK_NODE:ActionNode::MOVE_NODE;
                bestAction.startAreaId=area->id;bestAction.targetAreaId=target;bestAction.armyIndex=index;bestAction.x1888=0;
            };
            for(const auto &attack:AIStrategy::AttackOptions(army))offer(attack.first,attack.second,true);
            const auto move=BestPlannedMove(area,army,index);
            offer(move.target,move.value,false);
        }
    }
    const bool searchRoutes=bestValue<=0;
    if(searchRoutes)for(const auto &entry:areas) {
        CArea *area=g_Scene.GetArea(entry.second);
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            int target=-1,bonus=0;
            if(!AIStrategy::MobilizeIdleArmy(army,target,bonus))continue;
            CArea *next=g_Scene.GetArea(target);
            const auto &reachable=AIStrategy::PlanningReachableMoves(area->id,index);
            const auto route=std::lower_bound(reachable.begin(),reachable.end(),std::make_pair(target,0));
            if(route==reachable.end()||route->first!=target)continue;
            const int score=AIStrategy::MoveValue(area,next,army,route->second)+
                AIStrategy::AssignedActionCost(army,target)+bonus;
            const int value=AIStrategy::ConstrainMoveValue(area,next,army,score);
            if(value<=bestValue)continue;
            bestValue=value;bestAction={};bestAction.cardId=INVALID_CARD;
            bestAction.actionType=ActionNode::MOVE_NODE;bestAction.startAreaId=area->id;
            bestAction.targetAreaId=target;bestAction.armyIndex=index;bestAction.x1888=0;
        }
    }
    const bool mobilized=searchRoutes&&bestValue>0;
    if(searchRoutes) {
        for(auto &entry:areas)priorityOf(entry);
        areas.erase(std::remove_if(areas.begin(),areas.end(),[](const std::pair<int,int> &entry){return entry.first==INT_MIN;}),areas.end());
        std::stable_sort(areas.begin(),areas.end(),[](const std::pair<int,int> &a,const std::pair<int,int> &b){return a.first>b.first;});
    }
    for (const auto &entry : areas) {
        if(!searchRoutes||mobilized)break;
        CArea *area = g_Scene.GetArea(entry.second);
        AIStrategy::ClearAttackCandidateMarks();
        assist->actionToNextAreaTargetIdList.clear();
        const int first = this->setArmyAction(area);
        if (first < 0 || assist->actionToNextAreaTargetIdList.empty()) continue;
        const auto &best = assist->actionToNextAreaTargetIdList[this->getMaxId()];
        if (best.targetValue <= 0) {
            if(restArea<0)for(int index=0;index<area->armyCount;++index) {
                CArmy *army=area->GetArmy(index);
                if(army&&army->active&&army->movement>0&&army->hp<army->GetMaxStrength()&&GetAreaRestReplenishment(area,army)>0) {
                    restArea=area->id;restArmy=index;break;
                }
            }
            continue;
        }
        if (best.targetValue <= bestValue) continue;
        bestValue = best.targetValue;
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = AIStrategy::IsMarkedAttackCandidate(area->id,
                best.actionToNextAreaTargetId, best.actionToNextAreaArmyIndex)
                ? ActionNode::ATTACK_NODE : ActionNode::MOVE_NODE;
        assist->actionNode.startAreaId = area->id;
        assist->actionNode.targetAreaId = best.actionToNextAreaTargetId;
        assist->actionNode.armyIndex = best.actionToNextAreaArmyIndex;
        assist->actionNode.x1888 = 0;
        bestAction = assist->actionNode;
    }
    if (bestValue > 0) {
        if (AIStrategy::PrepareAttack(country, bestAction, assist->actionNode)) {
            this->action = true;
            return;
        }
        assist->actionNode = bestAction;
        if (bestAction.actionType == ActionNode::MOVE_NODE)
            AIStrategy::CommitStrategicMove(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex), bestAction.targetAreaId);
        AIStrategy::CommitOperationAction(g_Scene.GetArea(bestAction.startAreaId)->GetArmy(bestAction.armyIndex),
                bestAction.targetAreaId, bestAction.actionType == ActionNode::ATTACK_NODE);
        this->action = true;
        return;
    }
    if (restArea >= 0) {
        assist->actionNode.cardId = INVALID_CARD;
        assist->actionNode.actionType = ActionNode::MOVE_NODE;
        assist->actionNode.startAreaId = restArea;
        assist->actionNode.targetAreaId = restArea;
        assist->actionNode.armyIndex = restArmy;
        assist->actionNode.x1888 = 0;
        this->action = true;
    }
}
"############ },
];
