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
    std::vector<std::tuple<int,int,int,int>> candidates;
    const bool remote=IsRemote(army);
    for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
        if(flow.distance[move.first]>=before)continue;
        // Rank sheltered progress before exposed front cells. Otherwise all eight
        // expensive safety checks can reject the closest cells and hide a safe
        // intermediate move that still uses this turn's remaining movement.
        const int exposed=remote&&ExpectedEnemyPower(owner,move.first)>0?1:0;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr,bool idle=false) {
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
"############], after: r############"bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr,bool idle=false) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       (!idle&&IsLowHealth(army,0.25f))||NeedsRecovery(army)||(!idle&&OperationAssigned(army)))return false;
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
    PlanningMoveContext movement(source->id,index);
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

struct ThreatSnapshot {
    Threat value;
    std::vector<ContactState> contacts, nextContacts;
};
using ThreatSnapshots=std::map<int,ThreatSnapshot>;

void UpdateThreats(int count,ThreatSnapshots &previous) {
    for (int id : changedThreats) {
        auto saved=previous.emplace(id,ThreatSnapshot{});
        if(saved.second) {
            saved.first->second.value=threats[id];
            saved.first->second.contacts=threatContacts[id];
            saved.first->second.nextContacts=threatContacts[count+id];
        }
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            std::vector<ContactState> contacts;
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part.power);
                strongest = std::max(strongest, part.power);
                likely = AddPower(likely, part.likely); capture |= part.capture;
                if (round == 0) areaThreatArmies[id].push_back(owner.army);
            }
            threatContacts[key] = std::move(contacts);
        }
    }
    changedThreats.clear();
}

void PublishThreatChanges(int count,const ThreatSnapshots &snapshots) {
    for(const auto &saved:snapshots) {
        const int id=saved.first;
        const auto &previous=saved.second.value;
        const auto &next = threats[id];
        // Rebuilt contributions can describe exactly the same threat. Keep all
        // movement, health, occupation and ordering inputs in this comparison.
        if (std::tie(previous.possible,previous.likely,previous.strongest,previous.nextPossible,previous.nextLikely,previous.nextStrongest,previous.capture,previous.nextCapture) !=
            std::tie(next.possible,next.likely,next.strongest,next.nextPossible,next.nextLikely,next.nextStrongest,next.capture,next.nextCapture))
            PlanningThreatChanged(id);
        else if(saved.second.contacts!=threatContacts[id]||saved.second.nextContacts!=threatContacts[count+id])
            PlanningContactsChanged(id);
    }
}
}

int CombatRecovery(CArmy *army) {
    int value=std::max(0,GetArmyAbility(army->level)->turnRecovery);
    if(army->HasCard(COMMANDER)&&army->country)
        value=std::max(value,GetCommanderAbility(army->country->GetCommanderLevel())->armyAbility.turnRecovery);
    return value;
}
int CombatMovementAfterAttack(CArmy *army, CArea *target, int budget, bool killed, bool defendersRemain) {
    const auto ability=army->basicAbilities;
    if(target->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)return 0;
    if(killed&&defendersRemain&&ability->retainMovementOnKill)return budget;
    return std::max(0,budget-std::max(1,ability->attackCost));
}

namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
    for(int i=0;i<area->armyCount;++i)result.emplace_back(area->GetArmy(i));
    return result;
}

DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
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
            if((landing||g_Scene.CheckAdjacent(contact.position->id,area->id))&&state.movement>=cost) {
                state.movement-=cost;capturer=army;break;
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
}

DefenseForecast AssessDefense(CArea *area,const std::vector<DefenseUnit> &guards,int turns,int removedSource) {
    if(turns<=0)return {};
    std::vector<std::tuple<CArmy *,int,int>> roster;
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,roster};
    auto found=defenseForecastCache.find(key);
    if(found==defenseForecastCache.end()) {
        if(defenseForecastCache.size()>=4096)defenseForecastCache.erase(defenseForecastCache.begin());
        found=defenseForecastCache.emplace(std::piecewise_construct,std::forward_as_tuple(std::move(key)),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();
    cached.value=ForecastAssault(area,guards,turns,removedSource);
    return cached.value;
}

// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return true;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    guards.erase(std::remove_if(guards.begin(),guards.end(),[&](const DefenseUnit &guard){
        return std::find(leaving.begin(),leaving.end(),guard.army)!=leaving.end();
    }),guards.end());
    return AssessDefense(area,guards,turns,removedSource).danger<=before.danger;
}

int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return 0;
    auto guards=StationedDefense(area);
    const int before=AssessDefense(area,guards,turns).danger;
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const int after=AssessDefense(area,guards,turns,removedSource).danger;
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*std::max(0,after-before)/1024);
}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    const auto before = std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]);
    int power=0;for(const auto &guard:guards)power=AddPower(power,ArmyPower(guard.army));
    const auto remaining=AssessDefense(area,guards,DefenseDeadline(area->country,area->id));
    if(remaining.danger>0) {
        defenseNeeds[area->id]=std::max(defenseNeeds[area->id],std::max(1,defenseRequirements[area->id]-power));
        defenseRequirements[area->id]=AddPower(power,defenseNeeds[area->id]);
        defensePriorities[area->id]=static_cast<int>(std::max(AreaObjectiveValue(area->country,area),
            GarrisonSiteValue(area->country,area))*static_cast<long long>(remaining.danger)/1024);
    }
    else {
        // The committed roster already closes the gap. Generic route scoring must
        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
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

int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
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
int EnemyPowerAfterCapture(CCountry *country, int id, int captured) {
    CArea *target = g_Scene.GetArea(captured);
    if (!target || country != planningCountry || id < 0 || id >= static_cast<int>(areaThreatArmies.size()))
        return ExpectedEnemyPower(country, id);
    int possible = 0, strongest = 0;
    for (CArmy *army : areaThreatArmies[id]) {
        bool removed = false;
        for (int i = 0; i < target->armyCount; ++i) removed |= target->GetArmy(i) == army;
        if (removed) continue;
        const int power = ArmyPower(army);
        possible = AddPower(possible, power); strongest = std::max(strongest, power);
    }
    const int concentration = g_Scene.GetArea(id)->country != country ? 33 :
        objectiveValues[id] >= 2000 ? 100 : objectiveValues[id] >= 500 ? 70 : 35;
    return strongest + (possible - strongest) * concentration / 100;
}
int CapturedThreatRelief(CCountry *country, int captured) {
    if (country != planningCountry) return 0;
    const auto cached = captureRelief.find(captured);
    if (cached != captureRelief.end()) return cached->second;
    CArea *target = g_Scene.GetArea(captured);
    if (!target) return 0;
    std::set<int> relieved;
    for (int i = 0; i < target->armyCount; ++i) {
        const auto reach = enemyReach.find(target->GetArmy(i));
        if (reach != enemyReach.end()) relieved.insert(reach->second.begin(), reach->second.end());
    }
    int strongest = 0; long long combined = 0;
    for (int id : relieved) {
        CArea *area = g_Scene.GetArea(id);
        if (area->country != country || !threats[id].capture) continue;
        const int before = ExpectedEnemyPower(country, id), after = EnemyPowerAfterCapture(country, id, captured);
        const int saved = static_cast<int>((120 + objectiveValues[id] * 2LL) * std::max(0, before - after) / std::max(1, before));
        strongest = std::max(strongest, saved); combined += saved;
    }
    return captureRelief[captured] = static_cast<int>(std::min(12000LL, strongest + (combined - strongest) / 4));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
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
    return static_cast<int>(std::min(8000LL,160+std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+economic+victory));
}
int DefensePriority(CCountry *country, int area) {
    WatchPlanningDefense(area);
    return DefenseNeed(country, area) > 0 ? defensePriorities[area] : 0;
}
bool HasDefenseEmergency(CCountry *country) {
    if (country != planningCountry) return false;
    for (int id : country->areaIdList)
        if (objectiveValues[id] >= 500 && threats[id].capture && defenseNeeds[id] > 0 &&
            defenseNeeds[id] * 2 >= defenseRequirements[id]) return true;
    return false;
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
    PlanningMoveContext movement(source->id,index);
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

struct ThreatSnapshot {
    Threat value;
    std::vector<ContactState> contacts, nextContacts;
};
using ThreatSnapshots=std::map<int,ThreatSnapshot>;

void UpdateThreats(int count,ThreatSnapshots &previous) {
    for (int id : changedThreats) {
        auto saved=previous.emplace(id,ThreatSnapshot{});
        if(saved.second) {
            saved.first->second.value=threats[id];
            saved.first->second.contacts=threatContacts[id];
            saved.first->second.nextContacts=threatContacts[count+id];
        }
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            std::vector<ContactState> contacts;
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part.power);
                strongest = std::max(strongest, part.power);
                likely = AddPower(likely, part.likely); capture |= part.capture;
                if (round == 0) areaThreatArmies[id].push_back(owner.army);
            }
            threatContacts[key] = std::move(contacts);
        }
    }
    changedThreats.clear();
}

void PublishThreatChanges(int count,const ThreatSnapshots &snapshots) {
    for(const auto &saved:snapshots) {
        const int id=saved.first;
        const auto &previous=saved.second.value;
        const auto &next = threats[id];
        // Rebuilt contributions can describe exactly the same threat. Keep all
        // movement, health, occupation and ordering inputs in this comparison.
        if (std::tie(previous.possible,previous.likely,previous.strongest,previous.nextPossible,previous.nextLikely,previous.nextStrongest,previous.capture,previous.nextCapture) !=
            std::tie(next.possible,next.likely,next.strongest,next.nextPossible,next.nextLikely,next.nextStrongest,next.capture,next.nextCapture))
            PlanningThreatChanged(id);
        else if(saved.second.contacts!=threatContacts[id]||saved.second.nextContacts!=threatContacts[count+id])
            PlanningContactsChanged(id);
    }
}
}

int CombatRecovery(CArmy *army) {
    int value=std::max(0,GetArmyAbility(army->level)->turnRecovery);
    if(army->HasCard(COMMANDER)&&army->country)
        value=std::max(value,GetCommanderAbility(army->country->GetCommanderLevel())->armyAbility.turnRecovery);
    return value;
}
int CombatMovementAfterAttack(CArmy *army, CArea *target, int budget, bool killed, bool defendersRemain) {
    const auto ability=army->basicAbilities;
    if(target->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)return 0;
    if(killed&&defendersRemain&&ability->retainMovementOnKill)return budget;
    return std::max(0,budget-std::max(1,ability->attackCost));
}

namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
    for(int i=0;i<area->armyCount;++i)result.emplace_back(area->GetArmy(i));
    return result;
}

DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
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
            if((landing||g_Scene.CheckAdjacent(contact.position->id,area->id))&&state.movement>=cost) {
                state.movement-=cost;capturer=army;break;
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
}

DefenseForecast AssessDefense(CArea *area,const std::vector<DefenseUnit> &guards,int turns,int removedSource) {
    if(turns<=0)return {};
    std::vector<std::tuple<CArmy *,int,int>> roster;
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,roster};
    auto found=defenseForecastCache.find(key);
    if(found==defenseForecastCache.end()) {
        if(defenseForecastCache.size()>=4096)defenseForecastCache.erase(defenseForecastCache.begin());
        found=defenseForecastCache.emplace(std::piecewise_construct,std::forward_as_tuple(std::move(key)),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();
    cached.value=ForecastAssault(area,guards,turns,removedSource);
    return cached.value;
}

// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return true;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    guards.erase(std::remove_if(guards.begin(),guards.end(),[&](const DefenseUnit &guard){
        return std::find(leaving.begin(),leaving.end(),guard.army)!=leaving.end();
    }),guards.end());
    return AssessDefense(area,guards,turns,removedSource).danger<=before.danger;
}

int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns<=0)return 0;
    auto guards=StationedDefense(area);
    const int before=AssessDefense(area,guards,turns).danger;
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const int after=AssessDefense(area,guards,turns,removedSource).danger;
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*std::max(0,after-before)/1024);
}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    const auto before = std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]);
    int power=0;for(const auto &guard:guards)power=AddPower(power,ArmyPower(guard.army));
    const auto remaining=AssessDefense(area,guards,DefenseDeadline(area->country,area->id));
    if(remaining.danger>0) {
        defenseNeeds[area->id]=std::max(defenseNeeds[area->id],std::max(1,defenseRequirements[area->id]-power));
        defenseRequirements[area->id]=AddPower(power,defenseNeeds[area->id]);
        defensePriorities[area->id]=static_cast<int>(std::max(AreaObjectiveValue(area->country,area),
            GarrisonSiteValue(area->country,area))*static_cast<long long>(remaining.danger)/1024);
    }
    else {
        // The committed roster already closes the gap. Generic route scoring must
        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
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

int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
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
int EnemyPowerAfterCapture(CCountry *country, int id, int captured) {
    CArea *target = g_Scene.GetArea(captured);
    if (!target || country != planningCountry || id < 0 || id >= static_cast<int>(areaThreatArmies.size()))
        return ExpectedEnemyPower(country, id);
    int possible = 0, strongest = 0;
    for (CArmy *army : areaThreatArmies[id]) {
        bool removed = false;
        for (int i = 0; i < target->armyCount; ++i) removed |= target->GetArmy(i) == army;
        if (removed) continue;
        const int power = ArmyPower(army);
        possible = AddPower(possible, power); strongest = std::max(strongest, power);
    }
    const int concentration = g_Scene.GetArea(id)->country != country ? 33 :
        objectiveValues[id] >= 2000 ? 100 : objectiveValues[id] >= 500 ? 70 : 35;
    return strongest + (possible - strongest) * concentration / 100;
}
int CapturedThreatRelief(CCountry *country, int captured) {
    if (country != planningCountry) return 0;
    const auto cached = captureRelief.find(captured);
    if (cached != captureRelief.end()) return cached->second;
    CArea *target = g_Scene.GetArea(captured);
    if (!target) return 0;
    std::set<int> relieved;
    for (int i = 0; i < target->armyCount; ++i) {
        const auto reach = enemyReach.find(target->GetArmy(i));
        if (reach != enemyReach.end()) relieved.insert(reach->second.begin(), reach->second.end());
    }
    int strongest = 0; long long combined = 0;
    for (int id : relieved) {
        CArea *area = g_Scene.GetArea(id);
        if (area->country != country || !threats[id].capture) continue;
        const int before = ExpectedEnemyPower(country, id), after = EnemyPowerAfterCapture(country, id, captured);
        const int saved = static_cast<int>((120 + objectiveValues[id] * 2LL) * std::max(0, before - after) / std::max(1, before));
        strongest = std::max(strongest, saved); combined += saved;
    }
    return captureRelief[captured] = static_cast<int>(std::min(12000LL, strongest + (combined - strongest) / 4));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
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
    return static_cast<int>(std::min(8000LL,160+std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+economic+victory));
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
    const int beforeThreat = ExpectedEnemyPower(source->country, source->id);
    const int afterThreat = reliableKill ? EnemyPowerAfterCapture(source->country, source->id, target->id) : beforeThreat;
    const bool advances = reliableKill && army->basicAbilities->canOccupy &&
        !army->basicAbilities->UsesAirstrikeAttack() && army->basicAbilities->stackSplashFalloff <= 0 &&
        source->info.sea == target->info.sea;
    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const bool mayAdvance=target->armyCount==1&&forecast.killChance>0&&army->basicAbilities->canOccupy&&
        !army->basicAbilities->UsesAirstrikeAttack()&&army->basicAbilities->stackSplashFalloff<=0&&
        source->info.sea==target->info.sea;
    const bool relievesGuard=reliableKill&&GarrisonTransfer(army,source->id)&&
        DefenseAllowsDeparture(source,{army},target->id);
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&!relievesGuard)return 0;
    const int risk=DefenseDamageRisk(source,army,advances||retreats?0:std::max(0,army->hp-forecast.counterRisk),
        reliableKill?target->id:-1);
    if (AreaObjectiveValue(source->country, source) >= 500 && risk > 0) {
        // Cooperation bonuses cannot sacrifice the necessary city defender on an uncertain roll.
        if (forecast.deathChance > 0.10 && afterThreat > 0) return std::min(value, 0);
        const int immediate = forecast.gain * 2 + (reliableKill ? CapturedThreatRelief(source->country, target->id) : 0) +
            (advances ? AreaObjectiveValue(source->country, target) : 0);
        if (risk > immediate) return std::min(value, 0);
    }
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"int AreaObjectiveValue(CCountry *country, CArea *area) {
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
    const long long value=std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL;
    int approach = 0;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    const int result = static_cast<int>(std::min(8000LL,value+approach+EconomicAreaValue(area->id)+VictoryAreaValue(area)));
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
    int best = -1;
    long long least = LLONG_MAX;
    bool threatened = false;
    for (int i = 0; i < area->armyCount; ++i) {
        auto guard = area->GetArmy(i);
        if (!guard || guard->hp <= 0 || IsRemote(guard) || guard->IsTransport() || guard->HasCard(COMMANDER)) continue;
        long long risk = 0;
        for (int j = 0; j < area->armyCount; ++j) {
            auto remote = area->GetArmy(j);
            if (!IsRemote(remote)) continue;
            threatened |= rangedSafety.Damage(area, remote, remote) > 0;
            risk += rangedSafety.Risk(area, remote, guard);
        }
        if (risk < least) { least = risk; best = i; }
    }
    return threatened ? best : -1;
}

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    const int uncovered = DefenseDamageRisk(source,army,0);
    if(uncovered>0) {
        const int immediate = target->country == source->country ?
            std::max(0, DefenseLossValue(source->country, target, AreaPower(target)) -
                DefenseLossValue(source->country, target, AreaPower(target) + ArmyPower(army))) :
            army->basicAbilities->canOccupy ? AreaObjectiveValue(source->country, target) : 0;
        if (AreaObjectiveValue(source->country, source) >= 500 && uncovered > immediate)
            return std::min(value, 0);
        if (rangedSafety.DepartureValue(source, army) > immediate + 120) return std::min(value, 0);
    }
    if (IsRemote(army)) {
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.Damage(target, army, army);
        if (after > 0 && after >= before)
            return std::min(value, 0);
    }
    return value;
}
"############], after: r############"int AreaObjectiveValue(CCountry *country, CArea *area) {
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
    const long long value=std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL;
    int approach = 0;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    const int result = static_cast<int>(std::min(8000LL,value+approach+EconomicAreaValue(area->id)+VictoryAreaValue(area)));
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
    int best = -1;
    long long least = LLONG_MAX;
    bool threatened = false;
    for (int i = 0; i < area->armyCount; ++i) {
        auto guard = area->GetArmy(i);
        if (!guard || guard->hp <= 0 || IsRemote(guard) || guard->IsTransport() || guard->HasCard(COMMANDER)) continue;
        long long risk = 0;
        for (int j = 0; j < area->armyCount; ++j) {
            auto remote = area->GetArmy(j);
            if (!IsRemote(remote)) continue;
            threatened |= rangedSafety.Damage(area, remote, remote) > 0;
            risk += rangedSafety.Risk(area, remote, guard);
        }
        if (risk < least) { least = risk; best = i; }
    }
    return threatened ? best : -1;
}

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!DefenseAllowsDeparture(source,{army}))return 0;
    if (IsRemote(army)) {
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.Damage(target, army, army);
        if (after > 0 && after >= before)
            return std::min(value, 0);
    }
    return value;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"namespace {

struct PreparedMove { int target=-1,value=0; };
PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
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
"############], after: r############"namespace {
bool tacticalPlanningReady = false;

struct PreparedMove { int target=-1,value=0; };
PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"long long ProtectedStackRisk(CArea *area,AIStrategy::RangedSafety &safety,CArmy *front=nullptr) {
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
"############], after: r############"long long ProtectedStackRisk(CArea *area,AIStrategy::RangedSafety &safety,CArmy *front=nullptr) {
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
            if(least>0&&army->active&&army->movement>0&&DefenseAllowsDeparture(source,{army})) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"PreparedCapture BestImmediateCapture(CArea *source,CArmy *army,int index,AIStrategy::RangedSafety &safety) {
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
"############], after: r############"PreparedCapture BestImmediateCapture(CArea *source,CArmy *army,int index,AIStrategy::RangedSafety &safety) {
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
        const bool guaranteed=target->armyCount==1&&CanGuaranteeKill(army,source,defender,target);
        const int stayingRisk=DefenseDamageRisk(source,army,std::max(0,army->hp-hit.counterRisk),guaranteed?target->id:-1);
        const int leavingRisk=mayAdvance||retreats?DefenseDamageRisk(source,army,0,guaranteed?target->id:-1):stayingRisk;
        if(stayingRisk>0||leavingRisk>0)continue;
        const int risk=retreats?leavingRisk:stayingRisk+static_cast<int>(std::max(0,leavingRisk-stayingRisk)*hit.killChance);
        const int objective=AreaObjectiveValue(country,target);
        const int gain=CombatDamageValue(defender,hit.damage),loss=CombatDamageValue(army,hit.counter);
        // Necessary guards are a constraint; attack rewards cannot release them.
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
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"struct ActionNode *CActionAI::setCpuDriverbyId(int countryIndex, int CGameManagerx38) {
    MAP_TIMING_SCOPE("ai-plan");
    DiplomacyQueryScope diplomacyQueries;
    AIStrategy::PlanningScope planningQueries;

    this->action = false;
    CActionAssist::Instance()->actionToNextAreaTargetIdList.clear();
    this->setActionNodeClear();

    CCountry *curCountry = g_GameManager.GetCountryByIndex(countryIndex);
    this->currentCountry = curCountry;
    if (curCountry == nullptr || curCountry->IsConquested()) {

        CActionAssist::Instance()->actionNode.actionType = ActionNode::INV_NODE;
        return nullptr;
    } else {

        strncpy(this->currentCountryName, currentCountry->name,
                sizeof(this->currentCountryName) - 1);
        this->currentCountryName[sizeof(this->currentCountryName) - 1] = '\0';

        if ( this->currentCountryIndex != countryIndex ) {
            this->currentCountryIndex = countryIndex;
            this->turnBeginMoneyQuarter = this->currentCountry->money / 4;
            this->turnBeginIndustryQuarter = this->currentCountry->industry / 4;
            this->turnBeginActiveAreaCount = 0;
        }

        this->getAiPercent(countryIndex);

        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);
        AIStrategy::BeginCampaign(curCountry);
        ActionNode assault{};
        if(ChooseImmediateAssault(curCountry,assault)) {
            auto assist=CActionAssist::Instance();
            if(!AIStrategy::PrepareAttack(curCountry,assault,assist->actionNode)) {
                assist->actionNode=assault;
                if(assault.actionType==ActionNode::ATTACK_NODE)
                    AIStrategy::AssignArmyObjective(g_Scene.GetArea(assault.startAreaId)->GetArmy(assault.armyIndex),assault.targetAreaId,2);
            }
            this->action=true;
            return &assist->actionNode;
        }
        if (AIStrategy::ChooseEconomicAction(curCountry, CActionAssist::Instance()->actionNode, true)) {
            this->action = true;
            return &(CActionAssist::Instance()->actionNode);
        }

        this->moveAndAttack();
        const ActionNode deferred = CActionAssist::Instance()->actionNode;
        const bool resting = this->action && deferred.actionType == ActionNode::MOVE_NODE &&
                             deferred.startAreaId == deferred.targetAreaId;
        if (this->action && !resting) return &(CActionAssist::Instance()->actionNode);
        this->action = false;
        this->setActionNodeClear();

        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);
        bool cardAction = AIStrategy::ChooseEconomicAction(curCountry, CActionAssist::Instance()->actionNode);
        if (cardAction) this->action = true;

        if (!this->action && resting) {
            CActionAssist::Instance()->actionNode = deferred;
            this->action = true;
        }
        if ( this->action )
            return &(CActionAssist::Instance()->actionNode);
        SimulationAuditLocalTurn(curCountry);
        return nullptr;
    }
}
"############], after: r############"struct ActionNode *CActionAI::setCpuDriverbyId(int countryIndex, int CGameManagerx38) {
    MAP_TIMING_SCOPE("ai-plan");
    DiplomacyQueryScope diplomacyQueries;
    AIStrategy::PlanningScope planningQueries;

    this->action = false;
    tacticalPlanningReady = false;
    CActionAssist::Instance()->actionToNextAreaTargetIdList.clear();
    this->setActionNodeClear();

    CCountry *curCountry = g_GameManager.GetCountryByIndex(countryIndex);
    this->currentCountry = curCountry;
    if (curCountry == nullptr || curCountry->IsConquested()) {

        CActionAssist::Instance()->actionNode.actionType = ActionNode::INV_NODE;
        return nullptr;
    } else {

        strncpy(this->currentCountryName, currentCountry->name,
                sizeof(this->currentCountryName) - 1);
        this->currentCountryName[sizeof(this->currentCountryName) - 1] = '\0';

        if ( this->currentCountryIndex != countryIndex ) {
            this->currentCountryIndex = countryIndex;
            this->turnBeginMoneyQuarter = this->currentCountry->money / 4;
            this->turnBeginIndustryQuarter = this->currentCountry->industry / 4;
            this->turnBeginActiveAreaCount = 0;
        }

        this->getAiPercent(countryIndex);

        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);
        AIStrategy::BeginCampaign(curCountry);
        if (AIStrategy::HasDefenseEmergency(curCountry)) {
            AIStrategy::BeginActionPlanning(curCountry);
            tacticalPlanningReady = true;
            int source=-1, index=-1, target=-1;
            if (AIStrategy::ChooseGarrisonMove(curCountry,source,index,target)>0) {
                auto &guard=CActionAssist::Instance()->actionNode;
                guard={};guard.cardId=INVALID_CARD;guard.actionType=ActionNode::MOVE_NODE;
                guard.startAreaId=source;guard.targetAreaId=target;guard.armyIndex=index;
                this->action=true;
                return &guard;
            }
        }
        ActionNode assault{};
        if(ChooseImmediateAssault(curCountry,assault)) {
            auto assist=CActionAssist::Instance();
            if(!AIStrategy::PrepareAttack(curCountry,assault,assist->actionNode)) {
                assist->actionNode=assault;
                if(assault.actionType==ActionNode::ATTACK_NODE)
                    AIStrategy::AssignArmyObjective(g_Scene.GetArea(assault.startAreaId)->GetArmy(assault.armyIndex),assault.targetAreaId,2);
            }
            this->action=true;
            return &assist->actionNode;
        }
        if (AIStrategy::ChooseEconomicAction(curCountry, CActionAssist::Instance()->actionNode, true)) {
            this->action = true;
            return &(CActionAssist::Instance()->actionNode);
        }

        this->moveAndAttack();
        const ActionNode deferred = CActionAssist::Instance()->actionNode;
        const bool resting = this->action && deferred.actionType == ActionNode::MOVE_NODE &&
                             deferred.startAreaId == deferred.targetAreaId;
        if (this->action && !resting) return &(CActionAssist::Instance()->actionNode);
        this->action = false;
        this->setActionNodeClear();

        this->sortArmyToFront();
        if (this->action) return &(CActionAssist::Instance()->actionNode);
        bool cardAction = AIStrategy::ChooseEconomicAction(curCountry, CActionAssist::Instance()->actionNode);
        if (cardAction) this->action = true;

        if (!this->action && resting) {
            CActionAssist::Instance()->actionNode = deferred;
            this->action = true;
        }
        if ( this->action )
            return &(CActionAssist::Instance()->actionNode);
        SimulationAuditLocalTurn(curCountry);
        return nullptr;
    }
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
"############], after: r############"void CActionAI::moveAndAttack() {
    MAP_TIMING_SCOPE("ai-move");
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    if (!tacticalPlanningReady) AIStrategy::BeginActionPlanning(country);
    tacticalPlanningReady = true;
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
            const int score=std::max(0,AIStrategy::MoveValue(area,next,army,route->second)+
                AIStrategy::AssignedActionCost(army,target))+bonus;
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
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"static bool LoadExtendedBackgroundTile(int index) {
    if (IsMapHighDefinitionEnabled() && HighDefinitionLoadFailed) return false;
    if (index < 0 || index >= static_cast<int>(ExtendedBackgroundEligible.size()) ||
        ExtendedBackgroundEligible[index] == 0) {
        return false;
    }
    if (ExtendedBackgroundImage[index] != nullptr &&
        (BackgroundDetailEdges[index] == 0 || BackgroundDetailEdges[index] >= BackgroundDesiredEdge)) {
        return true;
    }
    if (BackgroundPreviewImages[index] && BackgroundDesiredEdge <= BackgroundPreviewEdge) return false;
    if (ExtendedBackgroundLastAttempt[index] != 0 &&
        ExtendedBackgroundFrame - ExtendedBackgroundLastAttempt[index] < 120) {
        return false;
    }

    if (BackgroundLoadsRemaining <= 0 && BackgroundPreviewImages[index] != nullptr) return false;
    if (BackgroundLoadsRemaining > 0) --BackgroundLoadsRemaining;
    if (BackgroundPreviewImages[index] != nullptr) {
        const std::uint64_t edge = std::min(BackgroundNativeEdges[index], BackgroundDesiredEdge);
        const auto workingBytes = std::max(edge * edge * 4, BackgroundMinimumDecodeBytes[index]);
        if (!CanQueueMapDecode(workingBytes)) return false;
        char name[32];
        snprintf(name, sizeof(name), "map%d_%d.webp", ExtendedBackgroundMapId, index + 1);
        if (QueueStreamedWebp(name, BackgroundDesiredEdge, -index - 1, workingBytes, true)) {
            ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
            return false;
        }
        if (MapWebpBusy()) return false;
    }
    ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
    MAP_TIMING_SCOPE("background-decode-upload");
    char fileName[32];
    snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
    ecGraphics *graphics = ecGraphics::Instance();
    ecTexture *texture = nullptr;
    bool replacement = false;

    for (const char *extension : {"png", "webp"}) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.%s", ExtendedBackgroundMapId, index + 1, extension);
        if ((g_contenscalefactor == 2.0f && Get2XPath(fileName, nullptr) != nullptr) || GetPath(fileName, nullptr) != nullptr) {
            replacement = true;
            texture = strcmp(extension, "webp") == 0
                    ? graphics->LoadWEBPTexture(fileName) : graphics->LoadTexture(fileName);
            break;
        }
    }
    if (!replacement) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
        texture = graphics->LoadETCTexture(fileName);
    }
    if (texture == nullptr) {
        WriteNativeLog("MapStreaming", "Background load failed: %s", fileName);
        return false;
    }
    ReleaseExtendedBackgroundTile(index);
    ExtendedBackgroundTexture[index] = texture;
    if (IsMapHighDefinitionEnabled()) BackgroundDetailEdges[index] = 4096;

    const float sourceScaleX = static_cast<float>(texture->w) / 512.0f;
    const float sourceScaleY = static_cast<float>(texture->h) / 512.0f;
    ExtendedBackgroundImage[index] = new ecImage(texture, 6.5f * sourceScaleX, 6.5f * sourceScaleY,
                                                499.0f * sourceScaleX, 499.0f * sourceScaleY);
    return true;
}
"############], after: r############"static bool LoadExtendedBackgroundTile(int index) {
    if (IsMapHighDefinitionEnabled() && HighDefinitionLoadFailed) return false;
    if (index < 0 || index >= static_cast<int>(ExtendedBackgroundEligible.size()) ||
        ExtendedBackgroundEligible[index] == 0) {
        return false;
    }
    if (ExtendedBackgroundImage[index] != nullptr &&
        (BackgroundDetailEdges[index] == 0 || BackgroundDetailEdges[index] >= BackgroundDesiredEdge)) {
        return true;
    }
    if (BackgroundPreviewImages[index] && BackgroundDesiredEdge <= BackgroundPreviewEdge) return false;
    if (ExtendedBackgroundLastAttempt[index] != 0 &&
        ExtendedBackgroundFrame - ExtendedBackgroundLastAttempt[index] < 120) {
        return false;
    }

    if (BackgroundLoadsRemaining <= 0) return false;
    --BackgroundLoadsRemaining;
    if (!BackgroundPreviewImages[index]) {
        // Initial previews use the same per-frame budget as detail requests.
        // Loading every tile here during Init blocks Android lifecycle events.
        ecTexture *preview = LoadMapTilePreview(ExtendedBackgroundMapId, index + 1, BackgroundPreviewEdge,
            &BackgroundNativeEdges[index], &BackgroundMinimumDecodeBytes[index]);
        if (preview) {
            BackgroundPreviewTextures[index] = preview;
            BackgroundPreviewImages[index] = new ecImage(preview, 0, 0, BackgroundPreviewEdge, BackgroundPreviewEdge);
            ++MapTextureProgress;
            RecountMapTextureProfile();
        }
    }
    if (BackgroundPreviewImages[index] != nullptr) {
        const std::uint64_t edge = std::min(BackgroundNativeEdges[index], BackgroundDesiredEdge);
        const auto workingBytes = std::max(edge * edge * 4, BackgroundMinimumDecodeBytes[index]);
        if (!CanQueueMapDecode(workingBytes)) return false;
        char name[32];
        snprintf(name, sizeof(name), "map%d_%d.webp", ExtendedBackgroundMapId, index + 1);
        if (QueueStreamedWebp(name, BackgroundDesiredEdge, -index - 1, workingBytes, true)) {
            ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
            return false;
        }
        if (MapWebpBusy()) return false;
    }
    ExtendedBackgroundLastAttempt[index] = ExtendedBackgroundFrame;
    MAP_TIMING_SCOPE("background-decode-upload");
    char fileName[32];
    snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
    ecGraphics *graphics = ecGraphics::Instance();
    ecTexture *texture = nullptr;
    bool replacement = false;

    for (const char *extension : {"png", "webp"}) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.%s", ExtendedBackgroundMapId, index + 1, extension);
        if ((g_contenscalefactor == 2.0f && Get2XPath(fileName, nullptr) != nullptr) || GetPath(fileName, nullptr) != nullptr) {
            replacement = true;
            texture = strcmp(extension, "webp") == 0
                    ? graphics->LoadWEBPTexture(fileName) : graphics->LoadTexture(fileName);
            break;
        }
    }
    if (!replacement) {
        snprintf(fileName, sizeof(fileName), "map%d_%d.pkm", ExtendedBackgroundMapId, index + 1);
        texture = graphics->LoadETCTexture(fileName);
    }
    if (texture == nullptr) {
        WriteNativeLog("MapStreaming", "Background load failed: %s", fileName);
        return false;
    }
    ReleaseExtendedBackgroundTile(index);
    ExtendedBackgroundTexture[index] = texture;
    if (IsMapHighDefinitionEnabled()) BackgroundDetailEdges[index] = 4096;

    const float sourceScaleX = static_cast<float>(texture->w) / 512.0f;
    const float sourceScaleY = static_cast<float>(texture->h) / 512.0f;
    ExtendedBackgroundImage[index] = new ecImage(texture, 6.5f * sourceScaleX, 6.5f * sourceScaleY,
                                                499.0f * sourceScaleX, 499.0f * sourceScaleY);
    return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"void CBackground::Init(int MapID, int TotalX, int TotalY, int TotalW, int TotalH, float EnableX,
                       float EnableY, float EnableW, float EnableH) {
    this->mapTopRightPos[0] = TotalX;
    this->mapTopRightPos[1] = TotalY;
    this->mapSize[0] = TotalW;
    this->mapSize[1] = TotalH;
    int MapGridSize[2];
    MapGridSize[0] = (TotalW / 500 + (TotalW % 500 != 0));
    MapGridSize[1] = (TotalH / 500 + (TotalH % 500 != 0));
    int EnableMapCount = 0;
    this->mapCount = MapGridSize[0] * MapGridSize[1];
    ExtendedBackgroundMapId = MapID;
    ExtendedBackgroundFrame = 0;
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
    int i;
    ExtendedBackgroundTexture = new ecTexture *[this->mapCount];
    ExtendedBackgroundImage = new ecImage *[this->mapCount];
    ExtendedBackgroundEligible.assign(this->mapCount, 0);
    ExtendedBackgroundLastUsed.assign(this->mapCount, 0);
    ExtendedBackgroundLastAttempt.assign(this->mapCount, 0);
    BackgroundPreviewTextures.assign(this->mapCount, nullptr);
    BackgroundPreviewImages.assign(this->mapCount, nullptr);
    BackgroundDetailEdges.assign(this->mapCount, 0);
    BackgroundDetailBytes.assign(this->mapCount, 0);
    BackgroundNativeEdges.assign(this->mapCount, 1024);
    BackgroundMinimumDecodeBytes.assign(this->mapCount, 0);
    char FileName[32];
    for (i = 0; i < this->mapCount; i++) {
        const double CurrentPos[2] = {static_cast<double>(i % MapGridSize[0]) * 500.0,
                                      static_cast<double>(i / MapGridSize[0]) * 500.0};
        ExtendedBackgroundTexture[i] = nullptr;
        ExtendedBackgroundImage[i] = nullptr;
        if (CurrentPos[0] < (EnableX + EnableW)
            && CurrentPos[1] < (EnableY + EnableH)
            && (CurrentPos[0] + 500.0) >= EnableX
            && (CurrentPos[1] + 500.0) >= EnableY) {
            ExtendedBackgroundEligible[i] = 1;
            EnableMapCount++;
        }
    }
    printf("streamable num bg = %d\n", EnableMapCount);
    int previewEdge = 128;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(EnableMapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    int previewCount = 0;
    for (i = 0; i < this->mapCount; ++i) {
        if (ExtendedBackgroundEligible[i] == 0) continue;
        ecTexture *texture = LoadMapTilePreview(MapID, i + 1, previewEdge, &BackgroundNativeEdges[i], &BackgroundMinimumDecodeBytes[i]);
        if (texture == nullptr) continue;
        BackgroundPreviewTextures[i] = texture;
        BackgroundPreviewImages[i] = new ecImage(texture, 0, 0, previewEdge, previewEdge);
        ++previewCount;
    }
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "preview tiles=%d/%d edge=%d bytes=%llu",
                   previewCount, EnableMapCount, previewEdge,
                   static_cast<unsigned long long>(previewCount) * previewEdge * previewEdge * 4);
    const ecTextureRect rect[] = {{0.0, 0.0, 82.0,  82.0,  0.0, 0.0},
                                  {1.0, 0.0, 139.0, 82.0,  0.0, 0.0},
                                  {0.0, 1.0, 82.0,  139.0, 0.0, 0.0}};
    for (i = 0; i < 3; i++) {
        sprintf(FileName, "box%d.png", i + 1);
        this->boxTexture[i] = ecGraphics::Instance()->LoadTexture(FileName);
        this->boxImage[i] = new ecImage(this->boxTexture[i], rect[i]);

    }
}
"############], after: r############"void CBackground::Init(int MapID, int TotalX, int TotalY, int TotalW, int TotalH, float EnableX,
                       float EnableY, float EnableW, float EnableH) {
    this->mapTopRightPos[0] = TotalX;
    this->mapTopRightPos[1] = TotalY;
    this->mapSize[0] = TotalW;
    this->mapSize[1] = TotalH;
    int MapGridSize[2];
    MapGridSize[0] = (TotalW / 500 + (TotalW % 500 != 0));
    MapGridSize[1] = (TotalH / 500 + (TotalH % 500 != 0));
    int EnableMapCount = 0;
    this->mapCount = MapGridSize[0] * MapGridSize[1];
    ExtendedBackgroundMapId = MapID;
    ExtendedBackgroundFrame = 0;
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
    int i;
    ExtendedBackgroundTexture = new ecTexture *[this->mapCount];
    ExtendedBackgroundImage = new ecImage *[this->mapCount];
    ExtendedBackgroundEligible.assign(this->mapCount, 0);
    ExtendedBackgroundLastUsed.assign(this->mapCount, 0);
    ExtendedBackgroundLastAttempt.assign(this->mapCount, 0);
    BackgroundPreviewTextures.assign(this->mapCount, nullptr);
    BackgroundPreviewImages.assign(this->mapCount, nullptr);
    BackgroundDetailEdges.assign(this->mapCount, 0);
    BackgroundDetailBytes.assign(this->mapCount, 0);
    BackgroundNativeEdges.assign(this->mapCount, 1024);
    BackgroundMinimumDecodeBytes.assign(this->mapCount, 0);
    char FileName[32];
    for (i = 0; i < this->mapCount; i++) {
        const double CurrentPos[2] = {static_cast<double>(i % MapGridSize[0]) * 500.0,
                                      static_cast<double>(i / MapGridSize[0]) * 500.0};
        ExtendedBackgroundTexture[i] = nullptr;
        ExtendedBackgroundImage[i] = nullptr;
        if (CurrentPos[0] < (EnableX + EnableW)
            && CurrentPos[1] < (EnableY + EnableH)
            && (CurrentPos[0] + 500.0) >= EnableX
            && (CurrentPos[1] + 500.0) >= EnableY) {
            ExtendedBackgroundEligible[i] = 1;
            EnableMapCount++;
        }
    }
    printf("streamable num bg = %d\n", EnableMapCount);
    int previewEdge = 128;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(EnableMapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "deferred background previews tiles=%d edge=%d", EnableMapCount, previewEdge);
    const ecTextureRect rect[] = {{0.0, 0.0, 82.0,  82.0,  0.0, 0.0},
                                  {1.0, 0.0, 139.0, 82.0,  0.0, 0.0},
                                  {0.0, 1.0, 82.0,  139.0, 0.0, 0.0}};
    for (i = 0; i < 3; i++) {
        sprintf(FileName, "box%d.png", i + 1);
        this->boxTexture[i] = ecGraphics::Instance()->LoadTexture(FileName);
        this->boxImage[i] = new ecImage(this->boxTexture[i], rect[i]);

    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"void ConfigureMapWorldWrap(CScene *scene) {
    if (!WorldWrap::IsEnabled() || !scene || !scene->background) return;
    CBackground *background = scene->background;

    scene->topLeftPos[0] = scene->camera.topLeftPos[0] = background->mapTopRightPos[0];
    scene->size[0] = scene->camera.mapSize[0] = background->mapSize[0];
    if (scene->size[1] <= 0 || scene->camera.mapSize[1] <= 0) {
        scene->topLeftPos[1] = scene->camera.topLeftPos[1] = background->mapTopRightPos[1];
        scene->size[1] = scene->camera.mapSize[1] = background->mapSize[1];
    }
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    if (columns <= 0) return;
    int previewEdge = BackgroundPreviewEdge;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(background->mapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    for (int index = 0; index < background->mapCount; ++index) {
        const float y = static_cast<float>((index / columns) * 500);
        if (y >= scene->topLeftPos[1] + scene->size[1] || y + 500 < scene->topLeftPos[1] ||
                ExtendedBackgroundEligible[index]) continue;
        ExtendedBackgroundEligible[index] = 1;
        ecTexture *texture = LoadMapTilePreview(ExtendedBackgroundMapId, index + 1,
                                                previewEdge, &BackgroundNativeEdges[index], &BackgroundMinimumDecodeBytes[index]);
        if (!texture) continue;
        BackgroundPreviewTextures[index] = texture;
        BackgroundPreviewImages[index] = new ecImage(texture, 0, 0, previewEdge, previewEdge);
    }
    RecountMapTextureProfile();
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
}
"############], after: r############"void ConfigureMapWorldWrap(CScene *scene) {
    if (!WorldWrap::IsEnabled() || !scene || !scene->background) return;
    CBackground *background = scene->background;

    scene->topLeftPos[0] = scene->camera.topLeftPos[0] = background->mapTopRightPos[0];
    scene->size[0] = scene->camera.mapSize[0] = background->mapSize[0];
    if (scene->size[1] <= 0 || scene->camera.mapSize[1] <= 0) {
        scene->topLeftPos[1] = scene->camera.topLeftPos[1] = background->mapTopRightPos[1];
        scene->size[1] = scene->camera.mapSize[1] = background->mapSize[1];
    }
    const int columns = (background->mapSize[0] / 500 + (background->mapSize[0] % 500 != 0));
    if (columns <= 0) return;
    int previewEdge = BackgroundPreviewEdge;
    const std::uint64_t previewBudget = std::min<std::uint64_t>(
            4ULL * 1024 * 1024, CurrentMapCachePolicy().backgroundBudgetBytes / 4);
    while (previewEdge > 8 && static_cast<std::uint64_t>(background->mapCount) *
            previewEdge * previewEdge * 4 > previewBudget) previewEdge /= 2;
    BackgroundPreviewEdge = previewEdge;
    for (int index = 0; index < background->mapCount; ++index) {
        const float y = static_cast<float>((index / columns) * 500);
        if (y >= scene->topLeftPos[1] + scene->size[1] || y + 500 < scene->topLeftPos[1] ||
                ExtendedBackgroundEligible[index]) continue;
        ExtendedBackgroundEligible[index] = 1;
    }
    RecountMapTextureProfile();
    BackgroundPrepareFrame = std::numeric_limits<std::uint64_t>::max();
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"static bool LoadAreaAtlas(CScene *scene, int atlasIndex) {
    StreamedAreaAtlas &atlas = StreamedAreaAtlases[atlasIndex];
    if (atlas.preview) return true;
    if (atlas.resource != nullptr) return true;
    if (atlas.loadAttempted && StreamedAreaFrame - atlas.lastLoadAttempt < 120) return false;
    atlas.loadAttempted = true;
    atlas.lastLoadAttempt = StreamedAreaFrame;
    MAP_TIMING_SCOPE("atlas-decode-upload");
    if (atlas.standaloneMask) {
        const bool loaded = PrepareAreaAtlasPreview(scene, atlas, AreaPreviewEdge);
        if (!loaded) WriteNativeLog("MapStreaming", "standalone mask decode failed: %s", atlas.textureName.c_str());
        return loaded;
    }
    ecTextureRes *resource = new ecTextureRes();
    if (!resource->LoadRes(atlas.fileName.c_str(), false)) {
        delete resource;
        return false;
    }
    atlas.resource = resource;
    atlas.estimatedBytes = EstimateResourceBytes(resource);
    char imageName[32];
    for (int areaId : atlas.areaIds) {
        snprintf(imageName, sizeof(imageName), "%04d.png", areaId);
        ecImageAttr *attribute = resource->GetImage(imageName);
        if (attribute != nullptr && scene->zoneImage[areaId] == nullptr) {
            scene->zoneImage[areaId] = new ecImage(attribute);
            scene->zoneImage[areaId]->SetColor(0xFFFFFFFF, -1);
        }
    }
    return true;
}
"############], after: r############"static bool LoadAreaAtlas(CScene *scene, int atlasIndex) {
    StreamedAreaAtlas &atlas = StreamedAreaAtlases[atlasIndex];
    if (atlas.preview) return true;
    if (atlas.resource != nullptr) return true;
    if (atlas.loadAttempted && StreamedAreaFrame - atlas.lastLoadAttempt < 120) return false;
    atlas.loadAttempted = true;
    atlas.lastLoadAttempt = StreamedAreaFrame;
    MAP_TIMING_SCOPE("atlas-decode-upload");
    if (!atlas.textureName.empty()) {
        const bool loaded = PrepareAreaAtlasPreview(scene, atlas, AreaPreviewEdge);
        if (loaded) return true;
        if (atlas.standaloneMask) {
            WriteNativeLog("MapStreaming", "standalone mask decode failed: %s", atlas.textureName.c_str());
            return false;
        }
    }
    ecTextureRes *resource = new ecTextureRes();
    if (!resource->LoadRes(atlas.fileName.c_str(), false)) {
        delete resource;
        return false;
    }
    atlas.resource = resource;
    atlas.estimatedBytes = EstimateResourceBytes(resource);
    char imageName[32];
    for (int areaId : atlas.areaIds) {
        snprintf(imageName, sizeof(imageName), "%04d.png", areaId);
        ecImageAttr *attribute = resource->GetImage(imageName);
        if (attribute != nullptr && scene->zoneImage[areaId] == nullptr) {
            scene->zoneImage[areaId] = new ecImage(attribute);
            scene->zoneImage[areaId]->SetColor(0xFFFFFFFF, -1);
        }
    }
    return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
    MAP_TIMING_SCOPE("map-streaming");
    if (!scene || scene != StreamedAreaScene || !scene->zoneImage) return;
    if (!MapWebpBusy()) MapDecodeReservation = 0;
    HighDefinitionLoadFailed = false;
    const bool highDefinition = IsMapHighDefinitionEnabled();
    static float previousX = 0, previousY = 0, previousScale = 0;
    const float x = scene->camera.centerPos[0], y = scene->camera.centerPos[1];
    float dx = StreamedAreaFrame ? x - previousX : 0;
    const float width = scene->camera.mapSize[0];
    if (WorldWrap::IsValid(width)) dx = ::remainderf(dx, width);
    const float dy = StreamedAreaFrame ? y - previousY : 0;
    if (StreamedAreaFrame && ((std::fabs(dx) + std::fabs(dy)) * scene->camera.scale > 0.25f ||
            std::fabs(scene->camera.scale - previousScale) > scene->camera.scale * 0.001f))
        CameraInteractionUntil = std::chrono::steady_clock::now() + std::chrono::milliseconds(120);
    PrefetchX = x + std::max(-1500.0f, std::min(1500.0f, dx * 24));
    PrefetchY = y + std::max(-1500.0f, std::min(1500.0f, dy * 24));
    previousX = x; previousY = y; previousScale = scene->camera.scale;
    ++StreamedAreaFrame;
    ++ExtendedBackgroundFrame;
    RefreshAreaRequirements(scene, highDefinition);
    RefreshClosedAreaPreviews(scene);
    const bool trimRequested = ConsumeMapTrimRequest(AREA_ATLAS_TRIM_REQUEST);
    const bool pressure = HighDefinitionMemoryPressure.load(std::memory_order_relaxed);
    const MapCachePolicy policy = CurrentMapCachePolicy();
    PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    const auto usefulRequest = [](int key, int edge) {
        if (key >= 0) return key < static_cast<int>(StreamedAreaAtlases.size())
            && edge > StreamedAreaAtlases[key].detailEdge
            && (StreamedAreaRequired[key] || StreamedAreaPreload[key]);
        const int i = -key - 1;
        return i < static_cast<int>(BackgroundActive.size()) && BackgroundActive[i]
            && edge > BackgroundDetailEdges[i];
    };
    const auto clearAttempt = [](int key) {
        if (key >= 0 && key < static_cast<int>(StreamedAreaAtlases.size())) StreamedAreaAtlases[key].lastLoadAttempt = 0;
        else if (key < 0 && -key - 1 < static_cast<int>(ExtendedBackgroundLastAttempt.size()))
            ExtendedBackgroundLastAttempt[-key - 1] = 0;
    };
    if (PendingMapUpload.Busy() && (!usefulRequest(UploadKey, UploadEdge)
            || (UploadKey >= 0 && UploadAreaStyleSignature != StreamedAreaAtlases[UploadKey].styleSignature))) {
        PendingMapUpload.Reset();
        clearAttempt(UploadKey);
    }
    UpdateMapResidentBytes();
    const std::uint64_t budget = HighDefinitionBudget();
    if (PendingMapUpload.Busy() && PendingMapUpload.CpuBytes() * 2 + MapDecodeReservation > budget) {
        clearAttempt(UploadKey);
        PendingMapUpload.Reset();
        UpdateMapWorkingBytes();
    }
    if (MapDecodeReservation > budget) CancelMapWebp();
    std::uint64_t working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    int completedKey = 0, completedEdge = 0;
    DecodedMapTexture decoded;
    const bool stackAnimating = !preparing && IsArmyStackPresentationActive();
    if (!stackAnimating && !PendingMapUpload.Busy() && TakeMapWebp(completedKey, completedEdge, decoded)) {
        MapDecodeReservation = 0;
        if (!usefulRequest(completedKey, completedEdge)) {
            clearAttempt(completedKey);
            decoded = DecodedMapTexture{};
        } else if (decoded.pixels.empty()) {

            if (!HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) HighDefinitionLoadFailed = true;
            WriteNativeLog("MapStreaming", "Decode failed key=%d edge=%d", completedKey, completedEdge);
        } else {
            const std::uint64_t incoming = decoded.pixels.size() * 2;
            if (incoming <= budget) TrimMapResidencyToBudget(scene, budget - incoming);
            if (incoming > budget || MapResidentBytes.load(std::memory_order_relaxed) > budget - incoming) {
                clearAttempt(completedKey);
            } else {
                UploadKey = completedKey; UploadEdge = completedEdge; UploadBytes = decoded.pixels.size();
                if (completedKey >= 0) {
                    ApplyClosedAreaMaterial(scene, StreamedAreaAtlases[completedKey], decoded);
                    UploadAreaStyleSignature = ClosedAreaSignature(scene, StreamedAreaAtlases[completedKey]);
                    UploadAreaFrames = decoded.frames.empty() ? StreamedAreaAtlases[completedKey].frames : decoded.frames;
                }
                PendingMapUpload.Begin(std::move(decoded));
            }
        }
        decoded = DecodedMapTexture{};
        UpdateMapWorkingBytes();
    }
    ecTexture *completedTexture = nullptr;
    if (!stackAnimating && PendingMapUpload.Busy() && PendingMapUpload.Step(completedTexture, IsMapCameraInteracting())) {
        if (!completedTexture) {
            WriteNativeLog("MapStreaming", "Upload failed key=%d edge=%d", UploadKey, UploadEdge);
        } else if (usefulRequest(UploadKey, UploadEdge)) {
            if (UploadKey >= 0) {
                auto &atlas = StreamedAreaAtlases[UploadKey];
                ecTexture *old = atlas.detail;
                BindAreaAtlasImages(scene, UploadAreaFrames, completedTexture);
                atlas.detail = completedTexture; atlas.detailEdge = UploadEdge; atlas.detailBytes = UploadBytes;
                if (StreamedAreaRequired[UploadKey]) ++MapTextureProgress;
                atlas.lastLoadAttempt = 0;
                completedTexture = nullptr;
                if (old) ecGraphics::Instance()->FreeTexture(old);
            } else {
                const int i = -UploadKey - 1;
                ReleaseExtendedBackgroundTile(i);
                ExtendedBackgroundTexture[i] = completedTexture;
                ExtendedBackgroundImage[i] = new (std::nothrow) ecImage(completedTexture, 0, 0, completedTexture->w, completedTexture->h);
                completedTexture = nullptr;
                if (ExtendedBackgroundImage[i]) {
                    BackgroundDetailEdges[i] = UploadEdge; BackgroundDetailBytes[i] = UploadBytes;
                    if (BackgroundVisible[i]) ++MapTextureProgress;
                }
                else { ReleaseExtendedBackgroundTile(i); RequestMapMemoryTrim(15); }
            }
        }
        if (completedTexture) ecGraphics::Instance()->FreeTexture(completedTexture);
        UpdateMapResidentBytes();
    }

    auto &required = StreamedAreaRequired;
    PrepareAreaAtlasCache(scene, required, policy.areaAtlasBudgetBytes, trimRequested);
    std::uint64_t detailBytes = 0, missingAreaBytes = 0;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (required[i]) atlas.lastUsed = StreamedAreaFrame;
        if (atlas.detail && trimRequested && !required[i]) ReleaseAreaDetail(scene, atlas);
        detailBytes += atlas.detailBytes + (atlas.resource ? atlas.estimatedBytes : 0);
        const std::uint64_t wanted = AreaBytesAtEdge(atlas, atlas.desiredEdge);
        if (required[i] && wanted > atlas.detailBytes) missingAreaBytes += wanted - atlas.detailBytes;
    }
    while (detailBytes + missingAreaBytes > policy.areaAtlasBudgetBytes) {
        int candidate = -1;
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (!atlas.detail || (required[i] && atlas.detailEdge <= atlas.desiredEdge)) continue;
            if (candidate < 0 || required[candidate] > required[i] ||
                (required[candidate] == required[i] && atlas.lastUsed < StreamedAreaAtlases[candidate].lastUsed))
                candidate = static_cast<int>(i);
        }
        if (candidate < 0) break;
        auto &atlas = StreamedAreaAtlases[candidate];
        detailBytes -= std::min(detailBytes, atlas.detailBytes);
        if (required[candidate]) missingAreaBytes += std::min(atlas.detailBytes, AreaBytesAtEdge(atlas, atlas.desiredEdge));
        ReleaseAreaDetail(scene, atlas);
    }
    UpdateMapResidentBytes();
    const auto distance = [scene](const StreamedAreaAtlas &atlas) {
        float dx = std::fabs(atlas.centerX - PrefetchX);
        const float width = scene->camera.mapSize[0];
        if (WorldWrap::IsValid(width)) { dx = std::fmod(dx, width); dx = std::min(dx, width - dx); }
        const float dy = atlas.centerY - PrefetchY;
        return dx * dx + dy * dy;
    };
    const auto chooseAtlas = [&](bool visible) {
        int next = -1;
        float nearest = std::numeric_limits<float>::max();
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (static_cast<bool>(required[i]) != visible || (!visible && !StreamedAreaPreload[i]) ||
                !atlas.preview || atlas.desiredEdge <= atlas.previewEdge || atlas.detailEdge >= atlas.desiredEdge ||
                (atlas.lastLoadAttempt && StreamedAreaFrame - atlas.lastLoadAttempt < 120)) continue;
            const std::uint64_t incoming = AreaBytesAtEdge(atlas, atlas.desiredEdge);
            if (detailBytes - std::min(detailBytes, atlas.detailBytes) + incoming > policy.areaAtlasBudgetBytes) continue;
            const float d = distance(atlas);
            if (d < nearest) { nearest = d; next = static_cast<int>(i); }
        }
        return next;
    };
    const auto queueAtlas = [&](int index) {
        if (index < 0) return;
        auto &atlas = StreamedAreaAtlases[index];
        const auto workingBytes = std::max({AreaBytesAtEdge(atlas, atlas.desiredEdge),
                                           AreaDecodeBytesAtEdge(atlas, atlas.desiredEdge), atlas.minimumDecodeBytes});
        if (QueueStreamedWebp(atlas.textureName.c_str(), atlas.desiredEdge, index, workingBytes, false, atlas.coverage))
            atlas.lastLoadAttempt = StreamedAreaFrame;
    };

    if (!MapWebpBusy() && (missingAreaBytes == 0 || StreamedAreaFrame % 2 == 0)) queueAtlas(chooseAtlas(true));
    BackgroundLoadsRemaining = 1;
    if (scene->background) PrepareBackground(scene->background, &scene->camera);
    if (!MapWebpBusy()) queueAtlas(chooseAtlas(true));
    bool missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if (BackgroundDesiredEdge > BackgroundPreviewEdge && (!ExtendedBackgroundImage[i] ||
                (BackgroundDetailEdges[i] != 0 && BackgroundDetailEdges[i] < BackgroundDesiredEdge))) missingBackground = true;
    if (!PreparingMapView && !MapWebpBusy() && !pressure && !trimRequested && missingAreaBytes == 0 && !missingBackground)
        queueAtlas(chooseAtlas(false));

    int standalonePreviewsRemaining = preparing ? 16 : 4;
    bool previewAdded = false;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (trimRequested && !required[i]) UnloadAreaAtlas(scene, static_cast<int>(i));
        if (required[i] && !atlas.preview && !atlas.resource) {
            if (atlas.standaloneMask && standalonePreviewsRemaining-- <= 0) continue;
            if (!LoadAreaAtlas(scene, static_cast<int>(i))) HighDefinitionLoadFailed = true;
            else if (atlas.standaloneMask) previewAdded = true;
        }
    }
    if (previewAdded) {
        RecountMapTextureProfile();
        PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    }
    UpdateMapResidentBytes();
    working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if ((!ExtendedBackgroundImage[i] && (!BackgroundPreviewImages[i] || BackgroundDesiredEdge > BackgroundPreviewEdge))
                || (BackgroundDetailEdges[i] != 0
                && BackgroundDetailEdges[i] < BackgroundDesiredEdge)) missingBackground = true;
    HighDefinitionViewReady = !missingBackground && !HighDefinitionLoadFailed;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (required[i] && (atlas.preview ? atlas.desiredEdge > atlas.previewEdge && atlas.detailEdge < atlas.desiredEdge : !atlas.resource))
            HighDefinitionViewReady = false;
    }
}
"############], after: r############"void UpdateVisibleAreaImages(CScene *scene, bool preparing) {
    MAP_TIMING_SCOPE("map-streaming");
    if (!scene || scene != StreamedAreaScene || !scene->zoneImage) return;
    if (!MapWebpBusy()) MapDecodeReservation = 0;
    HighDefinitionLoadFailed = false;
    const bool highDefinition = IsMapHighDefinitionEnabled();
    static float previousX = 0, previousY = 0, previousScale = 0;
    const float x = scene->camera.centerPos[0], y = scene->camera.centerPos[1];
    float dx = StreamedAreaFrame ? x - previousX : 0;
    const float width = scene->camera.mapSize[0];
    if (WorldWrap::IsValid(width)) dx = ::remainderf(dx, width);
    const float dy = StreamedAreaFrame ? y - previousY : 0;
    if (StreamedAreaFrame && ((std::fabs(dx) + std::fabs(dy)) * scene->camera.scale > 0.25f ||
            std::fabs(scene->camera.scale - previousScale) > scene->camera.scale * 0.001f))
        CameraInteractionUntil = std::chrono::steady_clock::now() + std::chrono::milliseconds(120);
    PrefetchX = x + std::max(-1500.0f, std::min(1500.0f, dx * 24));
    PrefetchY = y + std::max(-1500.0f, std::min(1500.0f, dy * 24));
    previousX = x; previousY = y; previousScale = scene->camera.scale;
    ++StreamedAreaFrame;
    ++ExtendedBackgroundFrame;
    RefreshAreaRequirements(scene, highDefinition);
    RefreshClosedAreaPreviews(scene);
    const bool trimRequested = ConsumeMapTrimRequest(AREA_ATLAS_TRIM_REQUEST);
    const bool pressure = HighDefinitionMemoryPressure.load(std::memory_order_relaxed);
    const MapCachePolicy policy = CurrentMapCachePolicy();
    PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    const auto usefulRequest = [](int key, int edge) {
        if (key >= 0) return key < static_cast<int>(StreamedAreaAtlases.size())
            && edge > StreamedAreaAtlases[key].detailEdge
            && (StreamedAreaRequired[key] || StreamedAreaPreload[key]);
        const int i = -key - 1;
        return i < static_cast<int>(BackgroundActive.size()) && BackgroundActive[i]
            && edge > BackgroundDetailEdges[i];
    };
    const auto clearAttempt = [](int key) {
        if (key >= 0 && key < static_cast<int>(StreamedAreaAtlases.size())) StreamedAreaAtlases[key].lastLoadAttempt = 0;
        else if (key < 0 && -key - 1 < static_cast<int>(ExtendedBackgroundLastAttempt.size()))
            ExtendedBackgroundLastAttempt[-key - 1] = 0;
    };
    if (PendingMapUpload.Busy() && (!usefulRequest(UploadKey, UploadEdge)
            || (UploadKey >= 0 && UploadAreaStyleSignature != StreamedAreaAtlases[UploadKey].styleSignature))) {
        PendingMapUpload.Reset();
        clearAttempt(UploadKey);
    }
    UpdateMapResidentBytes();
    const std::uint64_t budget = HighDefinitionBudget();
    if (PendingMapUpload.Busy() && PendingMapUpload.CpuBytes() * 2 + MapDecodeReservation > budget) {
        clearAttempt(UploadKey);
        PendingMapUpload.Reset();
        UpdateMapWorkingBytes();
    }
    if (MapDecodeReservation > budget) CancelMapWebp();
    std::uint64_t working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    int completedKey = 0, completedEdge = 0;
    DecodedMapTexture decoded;
    const bool stackAnimating = !preparing && IsArmyStackPresentationActive();
    if (!stackAnimating && !PendingMapUpload.Busy() && TakeMapWebp(completedKey, completedEdge, decoded)) {
        MapDecodeReservation = 0;
        if (!usefulRequest(completedKey, completedEdge)) {
            clearAttempt(completedKey);
            decoded = DecodedMapTexture{};
        } else if (decoded.pixels.empty()) {

            if (!HighDefinitionMemoryPressure.load(std::memory_order_relaxed)) HighDefinitionLoadFailed = true;
            WriteNativeLog("MapStreaming", "Decode failed key=%d edge=%d", completedKey, completedEdge);
        } else {
            const std::uint64_t incoming = decoded.pixels.size() * 2;
            if (incoming <= budget) TrimMapResidencyToBudget(scene, budget - incoming);
            if (incoming > budget || MapResidentBytes.load(std::memory_order_relaxed) > budget - incoming) {
                clearAttempt(completedKey);
            } else {
                UploadKey = completedKey; UploadEdge = completedEdge; UploadBytes = decoded.pixels.size();
                if (completedKey >= 0) {
                    ApplyClosedAreaMaterial(scene, StreamedAreaAtlases[completedKey], decoded);
                    UploadAreaStyleSignature = ClosedAreaSignature(scene, StreamedAreaAtlases[completedKey]);
                    UploadAreaFrames = decoded.frames.empty() ? StreamedAreaAtlases[completedKey].frames : decoded.frames;
                }
                PendingMapUpload.Begin(std::move(decoded));
            }
        }
        decoded = DecodedMapTexture{};
        UpdateMapWorkingBytes();
    }
    ecTexture *completedTexture = nullptr;
    if (!stackAnimating && PendingMapUpload.Busy() && PendingMapUpload.Step(completedTexture, IsMapCameraInteracting())) {
        if (!completedTexture) {
            WriteNativeLog("MapStreaming", "Upload failed key=%d edge=%d", UploadKey, UploadEdge);
        } else if (usefulRequest(UploadKey, UploadEdge)) {
            if (UploadKey >= 0) {
                auto &atlas = StreamedAreaAtlases[UploadKey];
                ecTexture *old = atlas.detail;
                BindAreaAtlasImages(scene, UploadAreaFrames, completedTexture);
                atlas.detail = completedTexture; atlas.detailEdge = UploadEdge; atlas.detailBytes = UploadBytes;
                if (StreamedAreaRequired[UploadKey]) ++MapTextureProgress;
                atlas.lastLoadAttempt = 0;
                completedTexture = nullptr;
                if (old) ecGraphics::Instance()->FreeTexture(old);
            } else {
                const int i = -UploadKey - 1;
                ReleaseExtendedBackgroundTile(i);
                ExtendedBackgroundTexture[i] = completedTexture;
                ExtendedBackgroundImage[i] = new (std::nothrow) ecImage(completedTexture, 0, 0, completedTexture->w, completedTexture->h);
                completedTexture = nullptr;
                if (ExtendedBackgroundImage[i]) {
                    BackgroundDetailEdges[i] = UploadEdge; BackgroundDetailBytes[i] = UploadBytes;
                    if (BackgroundVisible[i]) ++MapTextureProgress;
                }
                else { ReleaseExtendedBackgroundTile(i); RequestMapMemoryTrim(15); }
            }
        }
        if (completedTexture) ecGraphics::Instance()->FreeTexture(completedTexture);
        UpdateMapResidentBytes();
    }

    auto &required = StreamedAreaRequired;
    PrepareAreaAtlasCache(scene, required, policy.areaAtlasBudgetBytes, trimRequested);
    std::uint64_t detailBytes = 0, missingAreaBytes = 0;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (required[i]) atlas.lastUsed = StreamedAreaFrame;
        if (atlas.detail && trimRequested && !required[i]) ReleaseAreaDetail(scene, atlas);
        detailBytes += atlas.detailBytes + (atlas.resource ? atlas.estimatedBytes : 0);
        const std::uint64_t wanted = AreaBytesAtEdge(atlas, atlas.desiredEdge);
        if (required[i] && wanted > atlas.detailBytes) missingAreaBytes += wanted - atlas.detailBytes;
    }
    while (detailBytes + missingAreaBytes > policy.areaAtlasBudgetBytes) {
        int candidate = -1;
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (!atlas.detail || (required[i] && atlas.detailEdge <= atlas.desiredEdge)) continue;
            if (candidate < 0 || required[candidate] > required[i] ||
                (required[candidate] == required[i] && atlas.lastUsed < StreamedAreaAtlases[candidate].lastUsed))
                candidate = static_cast<int>(i);
        }
        if (candidate < 0) break;
        auto &atlas = StreamedAreaAtlases[candidate];
        detailBytes -= std::min(detailBytes, atlas.detailBytes);
        if (required[candidate]) missingAreaBytes += std::min(atlas.detailBytes, AreaBytesAtEdge(atlas, atlas.desiredEdge));
        ReleaseAreaDetail(scene, atlas);
    }
    UpdateMapResidentBytes();
    const auto distance = [scene](const StreamedAreaAtlas &atlas) {
        float dx = std::fabs(atlas.centerX - PrefetchX);
        const float width = scene->camera.mapSize[0];
        if (WorldWrap::IsValid(width)) { dx = std::fmod(dx, width); dx = std::min(dx, width - dx); }
        const float dy = atlas.centerY - PrefetchY;
        return dx * dx + dy * dy;
    };
    const auto chooseAtlas = [&](bool visible) {
        int next = -1;
        float nearest = std::numeric_limits<float>::max();
        for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
            const auto &atlas = StreamedAreaAtlases[i];
            if (static_cast<bool>(required[i]) != visible || (!visible && !StreamedAreaPreload[i]) ||
                !atlas.preview || atlas.desiredEdge <= atlas.previewEdge || atlas.detailEdge >= atlas.desiredEdge ||
                (atlas.lastLoadAttempt && StreamedAreaFrame - atlas.lastLoadAttempt < 120)) continue;
            const std::uint64_t incoming = AreaBytesAtEdge(atlas, atlas.desiredEdge);
            if (detailBytes - std::min(detailBytes, atlas.detailBytes) + incoming > policy.areaAtlasBudgetBytes) continue;
            const float d = distance(atlas);
            if (d < nearest) { nearest = d; next = static_cast<int>(i); }
        }
        return next;
    };
    const auto queueAtlas = [&](int index) {
        if (index < 0) return;
        auto &atlas = StreamedAreaAtlases[index];
        const auto workingBytes = std::max({AreaBytesAtEdge(atlas, atlas.desiredEdge),
                                           AreaDecodeBytesAtEdge(atlas, atlas.desiredEdge), atlas.minimumDecodeBytes});
        if (QueueStreamedWebp(atlas.textureName.c_str(), atlas.desiredEdge, index, workingBytes, false, atlas.coverage))
            atlas.lastLoadAttempt = StreamedAreaFrame;
    };

    if (!MapWebpBusy() && (missingAreaBytes == 0 || StreamedAreaFrame % 2 == 0)) queueAtlas(chooseAtlas(true));
    BackgroundLoadsRemaining = 1;
    if (scene->background) PrepareBackground(scene->background, &scene->camera);
    if (!MapWebpBusy()) queueAtlas(chooseAtlas(true));
    bool missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if (BackgroundDesiredEdge > BackgroundPreviewEdge && (!ExtendedBackgroundImage[i] ||
                (BackgroundDetailEdges[i] != 0 && BackgroundDetailEdges[i] < BackgroundDesiredEdge))) missingBackground = true;
    if (!PreparingMapView && !MapWebpBusy() && !pressure && !trimRequested && missingAreaBytes == 0 && !missingBackground)
        queueAtlas(chooseAtlas(false));

    int previewsRemaining = 1;
    bool previewAdded = false;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        auto &atlas = StreamedAreaAtlases[i];
        if (trimRequested && !required[i]) UnloadAreaAtlas(scene, static_cast<int>(i));
        if (required[i] && !atlas.preview && !atlas.resource) {
            if (previewsRemaining-- <= 0) continue;
            if (!LoadAreaAtlas(scene, static_cast<int>(i))) HighDefinitionLoadFailed = true;
            else { previewAdded = true; ++MapTextureProgress; }
        }
    }
    if (previewAdded) {
        RecountMapTextureProfile();
        PrepareAreaDetailEdges(scene, highDefinition, policy.areaAtlasBudgetBytes);
    }
    UpdateMapResidentBytes();
    working = MapWorkingBytes.load(std::memory_order_relaxed);
    TrimMapResidencyToBudget(scene, budget > working ? budget - working : 0, pressure);
    missingBackground = false;
    for (int i : VisibleBackgroundTiles)
        if ((!ExtendedBackgroundImage[i] && (!BackgroundPreviewImages[i] || BackgroundDesiredEdge > BackgroundPreviewEdge))
                || (BackgroundDetailEdges[i] != 0
                && BackgroundDetailEdges[i] < BackgroundDesiredEdge)) missingBackground = true;
    HighDefinitionViewReady = !missingBackground && !HighDefinitionLoadFailed;
    for (size_t i = 0; i < StreamedAreaAtlases.size(); ++i) {
        const auto &atlas = StreamedAreaAtlases[i];
        if (required[i] && (atlas.preview ? atlas.desiredEdge > atlas.previewEdge && atlas.detailEdge < atlas.desiredEdge : !atlas.resource))
            HighDefinitionViewReady = false;
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapExtension.cpp", before: &[r############"void CScene::InitAreaImage(int MapID) {
    ResetFogOfWarCache();
    ReleaseStreamedAreaImages(StreamedAreaScene);
    ResetMapRenderView();
    AreaSpatialIndex.Build(this);
    StreamedAreaScene = this;
    StreamedAreaFrame = 0;
    const int areaCount = static_cast<int>(this->areaList.size());
    MapInterior = PrepareMapInteriorCoverage(this, MapID);
    CameraInteractionUntil = {};
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    StreamedAreaAtlasById.assign(areaCount, -1);
    StreamedAreaScaleById.assign(areaCount, 1.0f);
    this->zoneImage = new ecImage *[areaCount];
    for (int areaId = 0; areaId < areaCount; areaId++) this->zoneImage[areaId] = nullptr;

    const int mapWidth = static_cast<int>(this->areaMark.size[0] * 8.0f);
    const int mapHeight = static_cast<int>(this->areaMark.size[1] * 8.0f);
    const int zoneCount = ((mapWidth - 1) / 1000 + 1) * ((mapHeight - 1) / 1000 + 1);
    char fileName[32];
    int indexedCount = 0;
    for (int zone = 1; zone <= zoneCount; zone++) {
        if (g_contenscalefactor == 1.0f) {
            snprintf(fileName, sizeof(fileName), "m%d_zone%d.xml", MapID, zone);
            if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
        } else {
            for (int part = 1; part <= 2; part++) {
                snprintf(fileName, sizeof(fileName), "m%d_zone%d_%d.xml", MapID, zone, part);
                if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
            }
        }
    }
    const int standaloneCount = IndexStandaloneAreaMasks(this, MapID, areaCount);
    WriteNativeLog("MapStreaming", "indexed map=%d atlases=%d standaloneMasks=%d", MapID, indexedCount, standaloneCount);
    printf("indexed num zone atlas = %d\n", indexedCount);
    int previewEdge = 128;
    while (previewEdge > 16 && StreamedAreaAtlases.size() * previewEdge * previewEdge * 4 > 12 * 1024 * 1024) previewEdge /= 2;
    AreaPreviewEdge = previewEdge;
    int previewCount = 0;
    for (auto &atlas : StreamedAreaAtlases) {
        if (!atlas.standaloneMask && PrepareAreaAtlasPreview(this, atlas, previewEdge)) ++previewCount;
    }
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "area coverage previews=%d/%d edge=%d", previewCount, indexedCount, previewEdge);
    int closedCount = 0;
    for (const CArea *area : this->areaList)
        if (area && !area->info.enable && !area->info.sea) ++closedCount;
    WriteNativeLog("ClosedLand", "Native material ready map=%d closedLand=%d source=%dx%d",
                   MapID, closedCount, ClosedLandMaterialSource().width, ClosedLandMaterialSource().height);
}
"############], after: r############"void CScene::InitAreaImage(int MapID) {
    ResetFogOfWarCache();
    ReleaseStreamedAreaImages(StreamedAreaScene);
    ResetMapRenderView();
    AreaSpatialIndex.Build(this);
    StreamedAreaScene = this;
    StreamedAreaFrame = 0;
    const int areaCount = static_cast<int>(this->areaList.size());
    MapInterior = PrepareMapInteriorCoverage(this, MapID);
    CameraInteractionUntil = {};
    HighDefinitionViewReady = false;
    HighDefinitionLoadFailed = false;
    StreamedAreaAtlasById.assign(areaCount, -1);
    StreamedAreaScaleById.assign(areaCount, 1.0f);
    this->zoneImage = new ecImage *[areaCount];
    for (int areaId = 0; areaId < areaCount; areaId++) this->zoneImage[areaId] = nullptr;

    const int mapWidth = static_cast<int>(this->areaMark.size[0] * 8.0f);
    const int mapHeight = static_cast<int>(this->areaMark.size[1] * 8.0f);
    const int zoneCount = ((mapWidth - 1) / 1000 + 1) * ((mapHeight - 1) / 1000 + 1);
    char fileName[32];
    int indexedCount = 0;
    for (int zone = 1; zone <= zoneCount; zone++) {
        if (g_contenscalefactor == 1.0f) {
            snprintf(fileName, sizeof(fileName), "m%d_zone%d.xml", MapID, zone);
            if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
        } else {
            for (int part = 1; part <= 2; part++) {
                snprintf(fileName, sizeof(fileName), "m%d_zone%d_%d.xml", MapID, zone, part);
                if (IndexAreaAtlas(fileName, areaCount)) indexedCount++;
            }
        }
    }
    const int standaloneCount = IndexStandaloneAreaMasks(this, MapID, areaCount);
    WriteNativeLog("MapStreaming", "indexed map=%d atlases=%d standaloneMasks=%d", MapID, indexedCount, standaloneCount);
    printf("indexed num zone atlas = %d\n", indexedCount);
    int previewEdge = 128;
    while (previewEdge > 16 && StreamedAreaAtlases.size() * previewEdge * previewEdge * 4 > 12 * 1024 * 1024) previewEdge /= 2;
    AreaPreviewEdge = previewEdge;
    RecountMapTextureProfile();
    WriteNativeLog("MapStreaming", "deferred area previews atlases=%d edge=%d", indexedCount, previewEdge);
    int closedCount = 0;
    for (const CArea *area : this->areaList)
        if (area && !area->info.enable && !area->info.sea) ++closedCount;
    WriteNativeLog("ClosedLand", "Native material ready map=%d closedLand=%d source=%dx%d",
                   MapID, closedCount, ClosedLandMaterialSource().width, ClosedLandMaterialSource().height);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"#include <mutex>
#include <sys/stat.h>
"############], after: r############"#include <mutex>
#include <set>
#include <sys/stat.h>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"std::map<std::string, Entry> entries;
std::uint64_t diskBytes = 0, accessCounter = 0, hits = 0, misses = 0;
"############], after: r############"std::map<std::string, Entry> entries;
std::set<std::pair<std::uint64_t, std::string>> ages;
std::uint64_t diskBytes = 0, accessCounter = 0, hits = 0, misses = 0;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"bool RemoveEntry(std::map<std::string, Entry>::iterator entry) {
    if (::unlink((directory + "/" + entry->first).c_str()) != 0 && errno != ENOENT) return false;
    diskBytes -= entry->second.bytes;
    entries.erase(entry);
    return true;
}
"############], after: r############"bool RemoveEntry(std::map<std::string, Entry>::iterator entry) {
    if (::unlink((directory + "/" + entry->first).c_str()) != 0 && errno != ENOENT) return false;
    diskBytes -= entry->second.bytes;
    ages.erase({entry->second.used, entry->first});
    entries.erase(entry);
    return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"bool MakeRoom(std::uint64_t incoming) {
    while (!entries.empty() && (diskBytes + incoming > DiskBudget || entries.size() >= FileLimit)) {
        const auto oldest = std::min_element(entries.begin(), entries.end(), [](const std::pair<const std::string, Entry> &a, const std::pair<const std::string, Entry> &b) {
            return a.second.used < b.second.used;
        });
        if (!RemoveEntry(oldest)) return false;
    }
    return diskBytes + incoming <= DiskBudget;
}
"############], after: r############"bool MakeRoom(std::uint64_t incoming) {
    while (!entries.empty() && (diskBytes + incoming > DiskBudget || entries.size() >= FileLimit)) {
        const auto oldest = entries.find(ages.begin()->second);
        if (!RemoveEntry(oldest)) return false;
    }
    return diskBytes + incoming <= DiskBudget;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"bool EnsureDirectory() {
    if (directory.empty()) return false;
    if (indexed) return true;
    if (::mkdir(directory.c_str(), 0700) != 0 && errno != EEXIST) return false;
    DIR *dir = ::opendir(directory.c_str());
    if (!dir) return false;
    while (dirent *entry = ::readdir(dir)) {
        const std::string name(entry->d_name);
        if (!CacheName(name)) continue;
        struct stat status{};
        if (::stat((directory + "/" + name).c_str(), &status) != 0 || !S_ISREG(status.st_mode)) continue;
        const auto used = static_cast<std::uint64_t>(std::max<time_t>(0, status.st_mtime));
        entries[name] = {static_cast<std::uint64_t>(status.st_size), used};
        diskBytes += status.st_size;
        accessCounter = std::max(accessCounter, used);
    }
    ::closedir(dir);
    indexed = true;
    return MakeRoom(0);
}
"############], after: r############"bool EnsureDirectory() {
    if (directory.empty()) return false;
    if (indexed) return true;
    if (::mkdir(directory.c_str(), 0700) != 0 && errno != EEXIST) return false;
    DIR *dir = ::opendir(directory.c_str());
    if (!dir) return false;
    while (dirent *entry = ::readdir(dir)) {
        const std::string name(entry->d_name);
        if (!CacheName(name)) continue;
        struct stat status{};
        if (::stat((directory + "/" + name).c_str(), &status) != 0 || !S_ISREG(status.st_mode)) continue;
        const auto used = static_cast<std::uint64_t>(std::max<time_t>(0, status.st_mtime));
        entries[name] = {static_cast<std::uint64_t>(status.st_size), used};
        ages.emplace(used, name);
        diskBytes += status.st_size;
        accessCounter = std::max(accessCounter, used);
    }
    ::closedir(dir);
    indexed = true;
    return MakeRoom(0);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"void ConfigureMapPreviewCache(const char *path, const char *identity) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    const std::string next = path && *path ? std::string(path) + "/map-previews-v1" : std::string();
    apkIdentity = identity ? identity : "";
    if (next == directory) return;
    directory = next;
    entries.clear();
    diskBytes = accessCounter = hits = misses = 0;
    indexed = writeFailureReported = false;
}
"############], after: r############"void ConfigureMapPreviewCache(const char *path, const char *identity) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    const std::string next = path && *path ? std::string(path) + "/map-previews-v1" : std::string();
    apkIdentity = identity ? identity : "";
    if (next == directory) return;
    directory = next;
    entries.clear();
    ages.clear();
    diskBytes = accessCounter = hits = misses = 0;
    indexed = writeFailureReported = false;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"bool ReadMapPreviewCache(const std::string &key, DecodedMapTexture &decoded) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    ++misses;
    if (!EnsureDirectory()) return false;
    const auto entry = entries.find(key);
    if (entry == entries.end()) return false;
    if (entry->second.bytes < 56 || entry->second.bytes > EntryLimit) { RemoveEntry(entry); return false; }
    std::vector<unsigned char> bytes(static_cast<std::size_t>(entry->second.bytes));
    FILE *file = std::fopen((directory + "/" + key).c_str(), "rb");
    if (!file) { RemoveEntry(entry); return false; }
    const bool read = std::fread(bytes.data(), 1, bytes.size(), file) == bytes.size() && std::fgetc(file) == EOF;
    std::fclose(file);
    std::uint64_t checksum = 0;
    std::size_t offset = bytes.size() - sizeof(checksum);
    Read(bytes, offset, checksum);
    if (!read || checksum != Hash(bytes.data(), bytes.size() - sizeof(checksum))) { RemoveEntry(entry); return false; }
    bytes.resize(bytes.size() - sizeof(checksum));
    offset = 0;
    std::uint32_t header[10];
    for (auto &value : header) if (!Read(bytes, offset, value)) return false;
    if (header[0] != 0x3150434d || !header[1] || !header[2] || header[1] > 4096 || header[2] > 4096 ||
        !header[3] || !header[4] || header[3] > 1048576 || header[4] > 1048576 ||
        (header[5] != 1 && header[5] != 2) || !header[6] || !header[7] || header[6] > 4096 || header[7] > 4096 ||
        header[8] > 65536 || header[9] != static_cast<std::uint64_t>(header[1]) * header[2] * 4 ||
        bytes.size() != 48ULL + header[8] * 28ULL + header[9]) { RemoveEntry(entry); return false; }
    DecodedMapTexture result;
    result.width = header[1]; result.height = header[2];
    result.sourceWidth = header[3]; result.sourceHeight = header[4]; result.density = header[5];
    result.originalWidth = header[6]; result.originalHeight = header[7];
    Read(bytes, offset, result.minimumDecodeBytes);
    result.frames.resize(header[8]);
    for (auto &frame : result.frames) {
        std::int32_t id;
        Read(bytes, offset, id); frame.areaId = id;
        for (float *value : {&frame.rect.x, &frame.rect.y, &frame.rect.w, &frame.rect.h, &frame.rect.refx, &frame.rect.refy}) {
            Read(bytes, offset, *value);
            if (!std::isfinite(*value)) { RemoveEntry(entry); return false; }
        }
        const auto &r = frame.rect;
        if (id < 0 || r.x < 0 || r.y < 0 || r.w <= 0 || r.h <= 0 ||
            (r.x + r.w) * result.density > result.sourceWidth ||
            (r.y + r.h) * result.density > result.sourceHeight) { RemoveEntry(entry); return false; }
    }
    result.pixels.assign(bytes.begin() + offset, bytes.end());
    decoded = std::move(result);
    entry->second.used = ++accessCounter;
    ++hits; --misses;
    return true;
}
"############], after: r############"bool ReadMapPreviewCache(const std::string &key, DecodedMapTexture &decoded) {
    std::lock_guard<std::mutex> lock(cacheMutex);
    ++misses;
    if (!EnsureDirectory()) return false;
    const auto entry = entries.find(key);
    if (entry == entries.end()) return false;
    if (entry->second.bytes < 56 || entry->second.bytes > EntryLimit) { RemoveEntry(entry); return false; }
    std::vector<unsigned char> bytes(static_cast<std::size_t>(entry->second.bytes));
    FILE *file = std::fopen((directory + "/" + key).c_str(), "rb");
    if (!file) { RemoveEntry(entry); return false; }
    const bool read = std::fread(bytes.data(), 1, bytes.size(), file) == bytes.size() && std::fgetc(file) == EOF;
    std::fclose(file);
    std::uint64_t checksum = 0;
    std::size_t offset = bytes.size() - sizeof(checksum);
    Read(bytes, offset, checksum);
    if (!read || checksum != Hash(bytes.data(), bytes.size() - sizeof(checksum))) { RemoveEntry(entry); return false; }
    bytes.resize(bytes.size() - sizeof(checksum));
    offset = 0;
    std::uint32_t header[10];
    for (auto &value : header) if (!Read(bytes, offset, value)) return false;
    if (header[0] != 0x3150434d || !header[1] || !header[2] || header[1] > 4096 || header[2] > 4096 ||
        !header[3] || !header[4] || header[3] > 1048576 || header[4] > 1048576 ||
        (header[5] != 1 && header[5] != 2) || !header[6] || !header[7] || header[6] > 4096 || header[7] > 4096 ||
        header[8] > 65536 || header[9] != static_cast<std::uint64_t>(header[1]) * header[2] * 4 ||
        bytes.size() != 48ULL + header[8] * 28ULL + header[9]) { RemoveEntry(entry); return false; }
    DecodedMapTexture result;
    result.width = header[1]; result.height = header[2];
    result.sourceWidth = header[3]; result.sourceHeight = header[4]; result.density = header[5];
    result.originalWidth = header[6]; result.originalHeight = header[7];
    Read(bytes, offset, result.minimumDecodeBytes);
    result.frames.resize(header[8]);
    for (auto &frame : result.frames) {
        std::int32_t id;
        Read(bytes, offset, id); frame.areaId = id;
        for (float *value : {&frame.rect.x, &frame.rect.y, &frame.rect.w, &frame.rect.h, &frame.rect.refx, &frame.rect.refy}) {
            Read(bytes, offset, *value);
            if (!std::isfinite(*value)) { RemoveEntry(entry); return false; }
        }
        const auto &r = frame.rect;
        if (id < 0 || r.x < 0 || r.y < 0 || r.w <= 0 || r.h <= 0 ||
            (r.x + r.w) * result.density > result.sourceWidth ||
            (r.y + r.h) * result.density > result.sourceHeight) { RemoveEntry(entry); return false; }
    }
    result.pixels.assign(bytes.begin() + offset, bytes.end());
    decoded = std::move(result);
    ages.erase({entry->second.used, key});
    entry->second.used = ++accessCounter;
    ages.emplace(entry->second.used, key);
    ++hits; --misses;
    return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapPreviewCache.cpp", before: &[r############"void WriteMapPreviewCache(const std::string &key, const DecodedMapTexture &decoded) {
    if (decoded.pixels.empty() || 56ULL + decoded.frames.size() * 28ULL + decoded.pixels.size() > EntryLimit) return;
    std::lock_guard<std::mutex> lock(cacheMutex);
    if (!EnsureDirectory()) return;
    if (entries.count(key)) return;
    std::vector<unsigned char> bytes;
    const std::uint32_t header[] = {0x3150434d, static_cast<std::uint32_t>(decoded.width), static_cast<std::uint32_t>(decoded.height),
        static_cast<std::uint32_t>(decoded.sourceWidth), static_cast<std::uint32_t>(decoded.sourceHeight),
        static_cast<std::uint32_t>(decoded.density), static_cast<std::uint32_t>(decoded.originalWidth),
        static_cast<std::uint32_t>(decoded.originalHeight), static_cast<std::uint32_t>(decoded.frames.size()),
        static_cast<std::uint32_t>(decoded.pixels.size())};
    for (auto value : header) Append(bytes, value);
    Append(bytes, decoded.minimumDecodeBytes);
    for (const auto &frame : decoded.frames) AppendFrame(bytes, frame);
    bytes.insert(bytes.end(), decoded.pixels.begin(), decoded.pixels.end());
    Append(bytes, Hash(bytes.data(), bytes.size()));
    if (!MakeRoom(bytes.size())) return;
    const std::string path = directory + "/" + key, temporary = directory + "/pending.tmp";
    FILE *file = std::fopen(temporary.c_str(), "wb");
    bool saved = false;
    if (file) {
        saved = std::fwrite(bytes.data(), 1, bytes.size(), file) == bytes.size();
        if (std::fclose(file) != 0) saved = false;
        if (saved) saved = std::rename(temporary.c_str(), path.c_str()) == 0;
    }
    if (saved) { entries[key] = {bytes.size(), ++accessCounter}; diskBytes += bytes.size(); }
    else {
        ::unlink(temporary.c_str());
        if (!writeFailureReported) WriteNativeLog("MapPreviewCache", "cache write unavailable; using decoded source");
        writeFailureReported = true;
    }
}
"############], after: r############"void WriteMapPreviewCache(const std::string &key, const DecodedMapTexture &decoded) {
    if (decoded.pixels.empty() || 56ULL + decoded.frames.size() * 28ULL + decoded.pixels.size() > EntryLimit) return;
    std::lock_guard<std::mutex> lock(cacheMutex);
    if (!EnsureDirectory()) return;
    if (entries.count(key)) return;
    std::vector<unsigned char> bytes;
    const std::uint32_t header[] = {0x3150434d, static_cast<std::uint32_t>(decoded.width), static_cast<std::uint32_t>(decoded.height),
        static_cast<std::uint32_t>(decoded.sourceWidth), static_cast<std::uint32_t>(decoded.sourceHeight),
        static_cast<std::uint32_t>(decoded.density), static_cast<std::uint32_t>(decoded.originalWidth),
        static_cast<std::uint32_t>(decoded.originalHeight), static_cast<std::uint32_t>(decoded.frames.size()),
        static_cast<std::uint32_t>(decoded.pixels.size())};
    for (auto value : header) Append(bytes, value);
    Append(bytes, decoded.minimumDecodeBytes);
    for (const auto &frame : decoded.frames) AppendFrame(bytes, frame);
    bytes.insert(bytes.end(), decoded.pixels.begin(), decoded.pixels.end());
    Append(bytes, Hash(bytes.data(), bytes.size()));
    if (!MakeRoom(bytes.size())) return;
    const std::string path = directory + "/" + key, temporary = directory + "/pending.tmp";
    FILE *file = std::fopen(temporary.c_str(), "wb");
    bool saved = false;
    if (file) {
        saved = std::fwrite(bytes.data(), 1, bytes.size(), file) == bytes.size();
        if (std::fclose(file) != 0) saved = false;
        if (saved) saved = std::rename(temporary.c_str(), path.c_str()) == 0;
    }
    if (saved) {
        entries[key] = {bytes.size(), ++accessCounter};
        ages.emplace(accessCounter, key);
        diskBytes += bytes.size();
    }
    else {
        ::unlink(temporary.c_str());
        if (!writeFailureReported) WriteNativeLog("MapPreviewCache", "cache write unavailable; using decoded source");
        writeFailureReported = true;
    }
}
"############ },
];
