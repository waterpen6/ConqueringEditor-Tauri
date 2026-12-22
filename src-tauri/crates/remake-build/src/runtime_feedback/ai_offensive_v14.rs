use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"std::string Identity(CArmy *army) {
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
bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       IsLowHealth(army,0.25f)||OperationAssigned(army))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    // Units already able to engage use their local combat/positioning planner.
    if(!PlanningAttackTargets(owner,army,source).empty())return false;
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
            const auto route=RouteTo(army,candidate.second);
            if(route.step<0||!PlanningCanMove(sourceId,route.step,source->GetArmyIdx(army)))continue;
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
"############], after: r############"std::string Identity(CArmy *army) {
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
bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       IsLowHealth(army,0.25f)||OperationAssigned(army))return false;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"std::set<CArmy *> &DirtyCampaignUnits() {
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
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&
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
    plan.assigned=0;
    std::map<int,std::vector<CArmy *>> departing;
    for(auto it=plan.assignments.begin();it!=plan.assignments.end();) {
        auto found=live.find(it->first);
        if(found==live.end()||it->second.target!=target||std::find(units.begin(),units.end(),found->second)==units.end()||
            RouteTo(found->second,target).time==Unreachable){it=plan.assignments.erase(it);continue;}
        CArmy *army=found->second;int source=PlanningArmyArea(army),power=ArmyPower(army);
        auto leaving=departing[source];leaving.push_back(army);
        if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving)) {it=plan.assignments.erase(it);continue;}
        departing[source]=std::move(leaving);plan.assigned+=power;++it;
    }
    if(objective) {
        std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){return RouteTo(a,target).time<RouteTo(b,target).time;});
        bool capturer=false;
        for(const auto &a:plan.assignments)if(live.count(a.first)&&live[a.first]->basicAbilities->canOccupy)capturer=true;
        for(CArmy *army:units) {
            const auto route=RouteTo(army,target);
            if(route.time==Unreachable)continue;
            const std::string id=Identity(army);if(id.empty()||plan.assignments.count(id))continue;
            // Generated identities must enter the same collision table immediately.
            PublishCampaignIdentity(army,id.c_str());
            if(plan.assigned>=plan.required && (capturer||!army->basicAbilities->canOccupy))continue;
            const int source=PlanningArmyArea(army),power=ArmyPower(army);
            auto leaving=departing[source];leaving.push_back(army);
            if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving))continue;
            CampaignAssignment order;order.target=target;order.arrival=Round()+(route.time+99)/100;
            order.role=IsRemote(army)?CampaignRole::Fire:army->basicAbilities->canOccupy?CampaignRole::Capture:CampaignRole::Screen;
            plan.assignments[id]=order;live[id]=army;plan.assigned+=power;departing[source]=std::move(leaving);
            capturer|=army->basicAbilities->canOccupy;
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
bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner)return false;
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
            if(source&&objective&&objective->armyCount>0&&PlanningAttackReach(owner,army,source,objective))return result;
        }
        const auto route=RouteTo(army,a->second.target);
        result.written=true;result.target=route.step;
        result.bonus=std::min(1000,160+AreaObjectiveValue(owner,g_Scene.GetArea(a->second.target))/4);
        result.offered=result.target>=0;return result;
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
    const bool occupied=!assigned&&OperationAssigned(army);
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
"############], after: r############"std::set<CArmy *> &DirtyCampaignUnits() {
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
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&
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
    plan.assigned=0;
    std::map<int,std::vector<CArmy *>> departing;
    for(auto it=plan.assignments.begin();it!=plan.assignments.end();) {
        auto found=live.find(it->first);
        if(found==live.end()||it->second.target!=target||std::find(units.begin(),units.end(),found->second)==units.end()||
            RouteTo(found->second,target).time==Unreachable){it=plan.assignments.erase(it);continue;}
        CArmy *army=found->second;int source=PlanningArmyArea(army),power=ArmyPower(army);
        auto leaving=departing[source];leaving.push_back(army);
        if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving)) {it=plan.assignments.erase(it);continue;}
        departing[source]=std::move(leaving);plan.assigned+=power;++it;
    }
    if(objective) {
        std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){return RouteTo(a,target).time<RouteTo(b,target).time;});
        bool capturer=false;
        for(const auto &a:plan.assignments)if(live.count(a.first)&&live[a.first]->basicAbilities->canOccupy)capturer=true;
        for(CArmy *army:units) {
            const auto route=RouteTo(army,target);
            if(route.time==Unreachable)continue;
            const std::string id=Identity(army);if(id.empty()||plan.assignments.count(id))continue;
            // Generated identities must enter the same collision table immediately.
            PublishCampaignIdentity(army,id.c_str());
            if(plan.assigned>=plan.required && (capturer||!army->basicAbilities->canOccupy))continue;
            const int source=PlanningArmyArea(army),power=ArmyPower(army);
            auto leaving=departing[source];leaving.push_back(army);
            if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving))continue;
            CampaignAssignment order;order.target=target;order.arrival=Round()+(route.time+99)/100;
            order.role=IsRemote(army)?CampaignRole::Fire:army->basicAbilities->canOccupy?CampaignRole::Capture:CampaignRole::Screen;
            plan.assignments[id]=order;live[id]=army;plan.assigned+=power;departing[source]=std::move(leaving);
            capturer|=army->basicAbilities->canOccupy;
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
bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner)return false;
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
        result.written=true;result.target=route.step;
        result.bonus=std::min(1000,160+AreaObjectiveValue(owner,g_Scene.GetArea(a->second.target))/4);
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"
bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &action) {
"############], after: r############"
CArmy *PreferredCommanderArmy(CCountry *country) {
    if (!country || !country->CanUseCommander()) return nullptr;
    CardDef *card = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, country);
    if (!card || !country->CanBuyCard(card)) return nullptr;
    CArmy *best = nullptr;
    int bestKind = 3, bestValue = -1;
    // Compare the whole roster once; a ship's immediate attack must not consume
    // the commander while a more valuable eligible land unit is available.
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) continue;
        for (int index = 0; index < area->armyCount; ++index) {
            CArmy *army = area->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->country != country ||
                !Ready(country, card, id, index, false, true)) continue;
            const int kind = IsLandCombat(army) ? 0 : army->IsNavy() ? 1 : 2;
            const int value = UnitStrategicValue(army);
            if (kind < bestKind || (kind == bestKind && value > bestValue)) {
                best = army; bestKind = kind; bestValue = value;
            }
        }
    }
    return best;
}

bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &action) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"    CardDef *commander = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, country);
    if (Ready(country, commander, source->id, attack.armyIndex)) {
        const auto current = GetArmyAbility(army->level);
"############], after: r############"    CardDef *commander = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, country);
    if (army == PreferredCommanderArmy(country)) {
        const auto current = GetArmyAbility(army->level);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"        }
        if(!areasReady) {
"############], after: r############"        }
        if (id == COMMANDER_CARD && card->type == STRATEGY_TYPE_CARD) {
            CArmy *army = PreferredCommanderArmy(country);
            if (army) {
                const int areaId = PlanningArmyArea(army);
                CArea *area = g_Scene.GetArea(areaId);
                const int value = 180 + UnitStrategicValue(army) / 3 +
                    std::min(600, UnitBattleOpportunity(army) / 3) - Cost(country, card, areaId);
                if (area && value > best) { best = value; SetCard(action, card, areaId, area->GetArmyIdx(army)); }
            }
            continue;
        }
        if(!areasReady) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"            if (campaignOnly && !CampaignPriorityPurchase(country, card, areaId) && DefenseNeed(country,areaId)<=0) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD || id == COMMANDER_CARD || id == CARRIER_CARD)) {
                for (int index = 0; index < area->armyCount; ++index) {
"############], after: r############"            if (campaignOnly && !CampaignPriorityPurchase(country, card, areaId) && DefenseNeed(country,areaId)<=0) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD || id == CARRIER_CARD)) {
                for (int index = 0; index < area->armyCount; ++index) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"                    int value = 0;
                    if (id == COMMANDER_CARD && opportunity > 0) value = std::min(600, opportunity / 3) + UnitStrategicValue(army) / 3;
                    if (id == DEFEND_ART_CARD && threat > 0) value = std::min(240, threat / 3) + army->GetNumDices() * 12;
"############], after: r############"                    int value = 0;
                    if (id == DEFEND_ART_CARD && threat > 0) value = std::min(240, threat / 3) + army->GetNumDices() * 12;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.h", before: &[r############"struct CCountry;
struct ActionNode;
namespace AIStrategy {
bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
"############], after: r############"struct CCountry;
struct CArmy;
struct ActionNode;
namespace AIStrategy {
CArmy *PreferredCommanderArmy(CCountry *country);
bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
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
        return allocated.count(unit.army)||(!allowed&&!CampaignAllows(unit.army,target->id))||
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
        return (allocated.count(unit.army)&&!counterattack)||(!counterattack&&!allowed&&!CampaignAllows(unit.army,target->id));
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
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0;
        std::vector<Participant> candidates,chosen;
        std::vector<DefenseUnit> guards;
        DefenseForecast forecast;
    };
    std::vector<DefenseSite> sites;
    for(const auto &entry:deployments) {
        CArea *area=g_Scene.GetArea(entry.first);
        if(!area||area->country!=country||RequiredDefense(country,area->id)<=0)continue;
        DefenseSite site;site.area=area;site.turns=DefenseDeadline(country,area->id);
        site.weight=std::max(80,GarrisonSiteValue(country,area));
        site.freeSlots=std::max(0,GetAreaUnitCapacity(area->id)-GetAreaOccupiedUnitCount(area));
        for(const auto &candidate:entry.second) {
            CArmy *army=candidate.army;
            const bool stationed=candidate.source->id==area->id;
            if(!stationed&&(army->IsTransport()||candidate.round>=site.turns||site.freeSlots<=0))continue;
            if(candidate.round>0) {
                CArea *stage=g_Scene.GetArea(candidate.staging);
                std::vector<DefenseUnit> screening;
                for(int i=0;i<stage->armyCount;++i)screening.emplace_back(stage->GetArmy(i));
                if(stage->GetArmyIdx(army)<0)screening.emplace_back(army);
                if(AssessDefense(stage,screening,1).fall>0)continue;
            }
            site.candidates.push_back(candidate);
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
        shares.emplace_back(site.area->id,RequiredDefense(country,site.area->id),site.weight/site.turns);
        shares.back().freeSlots=site.freeSlots;
        for(const auto &unit:site.candidates) {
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
        for(const auto &unit:site.candidates)if(assignment[unitIds.at(unit.army)]==static_cast<int>(s)) {
            site.chosen.push_back(unit);site.guards.emplace_back(unit.army,unit.round);
            site.power+=ArmyPower(unit.army);
            if(unit.source!=site.area)++site.arriving;
            allocated.insert(unit.army);
        }
        site.forecast=AssessDefense(site.area,site.guards,site.turns);
    }
    }
    // Seed complete weighted rosters before measuring marginal combat benefit:
    // two guards may hold together although neither changes a lone-guard defeat.
    // Release actual surplus, then spend remaining troops on unresolved gaps.
    {
    MAP_TIMING_SCOPE("ai-garrison-refine");
    for(int pass=0;pass<2;++pass) {
        for(auto &site:sites) {
            for(size_t i=0;i<site.chosen.size();) {
                auto guards=site.guards;guards.erase(guards.begin()+i);
                const auto after=AssessDefense(site.area,guards,site.turns);
                if(after.fall==0) {
                    const auto unit=site.chosen[i];allocated.erase(unit.army);
                    site.power-=ArmyPower(unit.army);
                    if(unit.source!=site.area)--site.arriving;
                    site.chosen.erase(site.chosen.begin()+i);site.guards=std::move(guards);site.forecast=after;
                } else ++i;
            }
        }
        while(true) {
            int bestSite=-1,bestUnit=-1;long long bestScore=0;
            DefenseForecast bestForecast;
            for(size_t s=0;s<sites.size();++s) {
                auto &site=sites[s];if(site.forecast.danger<=0)continue;
                for(size_t u=0;u<site.candidates.size();++u) {
                    const auto &unit=site.candidates[u];
                    if(allocated.count(unit.army)||(unit.source!=site.area&&site.arriving>=site.freeSlots))continue;
                    auto guards=site.guards;guards.emplace_back(unit.army,unit.round);
                    const auto after=AssessDefense(site.area,guards,site.turns);
                    const int missing=std::max(0,shares[s].quota-site.power);
                    const int coverage=static_cast<int>(256LL*std::min(missing,ArmyPower(unit.army))/std::max(1,shares[s].quota));
                    const int gain=std::max(0,site.forecast.danger-after.danger)+coverage;
                    if(gain<=0)continue;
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
        }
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
    return order!=garrisons.end()&&(order->second.turns==1||order->second.step>=0);
}
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
int ChooseGarrisonMove(CCountry *country,int &source,int &index,int &target) {
    int best=0;
    for(const auto &entry:garrisons) {
        CArmy *army=entry.first;const auto &order=entry.second;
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
        result[6]=1;result[7]=order.target;result[8]=order.step;
        result[9]=order.bonus;result[10]=order.turns;result[11]=order.defense;
    }
    return result;
}
bool OperationAssigned(CArmy *army) {
    // Campaign move reuse compares this current allocation on every query.
    if(!army||army->country!=planningCountry)return false;
    const auto order=ReadOperationOrder(army);
    // A future assault without a move this turn must not immobilize the rear.
    return order&&(order->defense||order->turns==1||order->step>=0);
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
        return allocated.count(unit.army)||(!allowed&&!CampaignAllows(unit.army,target->id))||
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
        return (allocated.count(unit.army)&&!counterattack)||(!counterattack&&!allowed&&!CampaignAllows(unit.army,target->id));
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
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0;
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
            if(!stationed&&(army->IsTransport()||candidate.round>=site.turns||site.freeSlots<=0))continue;
            if(candidate.round>0) {
                CArea *stage=g_Scene.GetArea(candidate.staging);
                std::vector<DefenseUnit> screening;
                for(int i=0;i<stage->armyCount;++i)screening.emplace_back(stage->GetArmy(i));
                if(stage->GetArmyIdx(army)<0)screening.emplace_back(army);
                if(AssessDefense(stage,screening,1).fall>0)continue;
            }
            site.candidates.push_back(candidate);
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
        shares.emplace_back(site.area->id,RequiredDefense(country,site.area->id),site.weight/site.turns);
        shares.back().freeSlots=site.freeSlots;
        for(const auto &unit:site.candidates) {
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
        for(const auto &unit:site.candidates)if(assignment[unitIds.at(unit.army)]==static_cast<int>(s)) {
            site.chosen.push_back(unit);site.guards.emplace_back(unit.army,unit.round);
            site.power+=ArmyPower(unit.army);
            if(unit.source!=site.area)++site.arriving;
            allocated.insert(unit.army);
        }
        site.forecast=AssessDefense(site.area,site.guards,site.turns);
    }
    }
    // Seed complete weighted rosters before measuring marginal combat benefit:
    // two guards may hold together although neither changes a lone-guard defeat.
    // Release actual surplus, then spend remaining troops on unresolved gaps.
    {
    MAP_TIMING_SCOPE("ai-garrison-refine");
    for(int pass=0;pass<2;++pass) {
        for(auto &site:sites) {
            for(size_t i=0;i<site.chosen.size();) {
                auto guards=site.guards;guards.erase(guards.begin()+i);
                const auto after=AssessDefense(site.area,guards,site.turns);
                if(after.fall==0 || (site.forecast.fall>0 && after.danger<=site.forecast.danger)) {
                    const auto unit=site.chosen[i];allocated.erase(unit.army);
                    site.power-=ArmyPower(unit.army);
                    if(unit.source!=site.area)--site.arriving;
                    site.chosen.erase(site.chosen.begin()+i);site.guards=std::move(guards);site.forecast=after;
                } else ++i;
            }
        }
        while(true) {
            int bestSite=-1,bestUnit=-1;long long bestScore=0;
            DefenseForecast bestForecast;
            for(size_t s=0;s<sites.size();++s) {
                auto &site=sites[s];if(site.forecast.danger<=0)continue;
                for(size_t u=0;u<site.candidates.size();++u) {
                    const auto &unit=site.candidates[u];
                    if(allocated.count(unit.army)||(unit.source!=site.area&&site.arriving>=site.freeSlots))continue;
                    auto guards=site.guards;guards.emplace_back(unit.army,unit.round);
                    const auto after=AssessDefense(site.area,guards,site.turns);
                    const int missing=std::max(0,shares[s].quota-site.power);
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
        }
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
    return order!=garrisons.end()&&(order->second.turns==1||order->second.step>=0);
}
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
int ChooseGarrisonMove(CCountry *country,int &source,int &index,int &target) {
    int best=0;
    for(const auto &entry:garrisons) {
        CArmy *army=entry.first;const auto &order=entry.second;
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
        result[6]=1;result[7]=order.target;result[8]=order.step;
        result[9]=order.bonus;result[10]=order.turns;result[11]=order.defense;
    }
    return result;
}
bool OperationAssigned(CArmy *army) {
    // Campaign move reuse compares this current allocation on every query.
    if(!army||army->country!=planningCountry)return false;
    const auto order=ReadOperationOrder(army);
    if(!order)return false;
    if(order->defense)return DefenseDeadline(planningCountry,order->target)==1;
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
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp", before: &[r############"#include "AIOperations.h"
#include "../NativeAdjacency.h"
"############], after: r############"#include "AIOperations.h"
#include "AICardPlanning.h"
#include "../NativeAdjacency.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp", before: &[r############"    int tgtArmyIndex = 0;
    bool canUseCommanderAtSea = false;
    int seaAreaCount = 0;
    int landAreaCount = 0;
    int navyCount = 0;
    for (int areaId = 0; areaId < g_Scene.GetNumAreas(); areaId++) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || !area->info.enable) continue;
        if (area->info.sea) seaAreaCount++; else landAreaCount++;
        for (int armyIndex = 0; armyIndex < area->armyCount; armyIndex++) {
            CArmy *army = area->GetArmy(armyIndex);
            CCountry *owner = army != nullptr && army->country != nullptr
                              ? army->country : area->country;
            if (owner == curCountry && army != nullptr && army->IsNavy()) navyCount++;
        }
    }
    canUseCommanderAtSea = seaAreaCount > landAreaCount || navyCount >= 3;

"############], after: r############"    int tgtArmyIndex = 0;
    CArmy *commanderArmy = AIStrategy::PreferredCommanderArmy(curCountry);

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp", before: &[r############"
            if (g_NationInfo.canUseCard[COMMANDER_CARD] && !army->HasCard(COMMANDER) &&
                (!area->info.sea || canUseCommanderAtSea)) {
                CardDef *card = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, curCountry);
"############], after: r############"
            if (g_NationInfo.canUseCard[COMMANDER_CARD] && army == commanderArmy) {
                CardDef *card = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, curCountry);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"
    for (CArea *area : visibleRenderAreas) {
"############], after: r############"
    // The frame belongs behind map objects, including original-size sprites
    // whose upper pixels extend past the map edge.
    this->background->RenderBox(&this->camera, this->topLeftPos[0],
                                this->topLeftPos[1], this->size[0], this->size[1]);

    for (CArea *area : visibleRenderAreas) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"    RenderFogOfWar(this, fogOfWar, xFactor);

    this->background->RenderBox(&this->camera, this->topLeftPos[0],
                                this->topLeftPos[1], this->size[0], this->size[1]);

"############], after: r############"    RenderFogOfWar(this, fogOfWar, xFactor);

"############ },
];
