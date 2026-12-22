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
            if (!to || !to->info.enable || (!to->country && !to->info.sea)) continue;
            if (to->country != owner && !Hostile(owner,to) && !(to->info.sea && to->armyCount==0)) continue;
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
        // The spatial estimate is useful for ETA only. It is not evidence that
        // this edge approaches a target on maps with directed or distant links.
        best.step=-1;
        // Outside the search window this is only a direction/ETA estimate.
        // Movement and attack still execute a locally verified edge, never this distance.
        best.time=static_cast<int>(std::min<double>(Horizon*100,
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
                if(next&&next->info.enable&&((next->armyCount>0&&Hostile(owner,next))||IsCaptureObjective(owner,next)))candidates.push_back(next->id);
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
    Navigation();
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
        CArea *area=PlanningArea(id);
        if(!area||!area->info.enable||!((area->armyCount>0&&Hostile(owner,area))||IsCaptureObjective(owner,area)))continue;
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
using FrontLabel=std::pair<int,int>;
struct FrontFlow {
    PlanningDependency dependency;
    std::vector<std::array<FrontLabel,2>> distance;
    std::vector<std::array<int,2>> next;
};
constexpr int FrontUnreachable=INT_MAX/4;
float FrontRadius(ArmyDef *ability) {
    float radius=ability->combatRadius;
    if(radius>0) {
        radius+=ability->combatRadiusTechBonus*(std::max(1,owner->tech)-1);
        if(owner->GetWarMedalLevel(AIR_FORCE_MEDAL)>0)radius+=ability->combatRadiusMedalBonus;
        if(ability->maxCombatRadius>0)radius=std::min(radius,ability->maxCombatRadius);
    }
    if(radius<=0&&ability->targetingMode==ARMY_TARGET_AIRSTRIKE)radius=owner->AirstrikeRadius();
    return radius;
}
FrontFlow *FrontDistances(ArmyDef *ability,int domain) {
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
                (area->armyCount==0&&(area->info.sea||
                 (ability->canOccupy&&!IsFriendly(owner,area)&&
                  CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner))))));
        };
        using Node=std::tuple<int,int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        auto seed=[&](int id,int bias,int objective,int next=-1) {
            auto &labels=flow.distance[id];
            int slot=labels[0].second==objective?0:labels[1].second==objective?1:1;
            const FrontLabel candidate(bias,objective);
            if(candidate>=labels[slot])return;
            labels[slot]=candidate;flow.next[id][slot]=next;
            if(labels[1]<labels[0]){std::swap(labels[0],labels[1]);std::swap(flow.next[id][0],flow.next[id][1]);}
            pending.emplace(bias,id,objective);
        };
        auto biasOf=[&](CArea *area) {
            return static_cast<int>(400LL*1200/(1200+AreaObjectiveValue(owner,area)));
        };
        std::vector<int> seen(count,-1),depth(count),queue;
        for(int enemy=0;enemy<count;++enemy) {
            CArea *objective=g_Scene.GetArea(enemy);
            if(!std::get<3>(board.cells[enemy])) {
                if(ability->canOccupy&&transit(objective)&&IsCaptureObjective(owner,objective)&&
                   (objective->country||objective->info.sea||AreaObjectiveValue(owner,objective)>=500))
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
            const FrontLabel label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            if(!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,id);
                const int edgeSpeed=area->info.sea?seaSpeed:g_Scene.GetArea(id)->info.sea?std::min(speed,seaSpeed):speed;
                if(cost<=0||edgeSpeed<=0||cost>edgeSpeed)continue;
                const int elapsed=static_cast<int>((cost*100LL+edgeSpeed-1)/edgeSpeed);
                if(distance>far-elapsed)continue;
                seed(incoming,distance+elapsed,objective,id);
            }
        }
    }
    return &flow;
}
bool FrontlineAdvance(CArmy *army,CArea *source,int &target,int &bonus) {
    struct Advance { int objective=-1; std::set<int> finished; };
    static std::map<CArmy *,Advance> advances;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){advances.clear();epoch=PlanningEpoch();}
    const int domain=army->IsNavy()?1:(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport()?2:0);
    FrontFlow *routes=FrontDistances(army->basicAbilities,domain);
    if(!routes)return false;
    auto &flow=*routes;
    constexpr int far=FrontUnreachable;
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
            if (!to || !to->info.enable || (!to->country && !to->info.sea)) continue;
            if (to->country != owner && !Hostile(owner,to) && !(to->info.sea && to->armyCount==0)) continue;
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
        // The spatial estimate is useful for ETA only. It is not evidence that
        // this edge approaches a target on maps with directed or distant links.
        best.step=-1;
        // Outside the search window this is only a direction/ETA estimate.
        // Movement and attack still execute a locally verified edge, never this distance.
        best.time=static_cast<int>(std::min<double>(Horizon*100,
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
                if(next&&next->info.enable&&((next->armyCount>0&&Hostile(owner,next))||IsCaptureObjective(owner,next)))candidates.push_back(next->id);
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
    Navigation();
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
        CArea *area=PlanningArea(id);
        if(!area||!area->info.enable||!((area->armyCount>0&&Hostile(owner,area))||IsCaptureObjective(owner,area)))continue;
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
using FrontLabel=std::pair<int,int>;
struct FrontFlow {
    PlanningDependency dependency;
    std::vector<std::array<FrontLabel,2>> distance;
    std::vector<std::array<int,2>> next;
};
constexpr int FrontUnreachable=INT_MAX/4;
float FrontRadius(ArmyDef *ability) {
    float radius=ability->combatRadius;
    if(radius>0) {
        radius+=ability->combatRadiusTechBonus*(std::max(1,owner->tech)-1);
        if(owner->GetWarMedalLevel(AIR_FORCE_MEDAL)>0)radius+=ability->combatRadiusMedalBonus;
        if(ability->maxCombatRadius>0)radius=std::min(radius,ability->maxCombatRadius);
    }
    if(radius<=0&&ability->targetingMode==ARMY_TARGET_AIRSTRIKE)radius=owner->AirstrikeRadius();
    return radius;
}
FrontFlow *FrontDistances(ArmyDef *ability,int domain) {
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
                (area->armyCount==0&&(area->info.sea||
                 (ability->canOccupy&&!IsFriendly(owner,area)&&
                  CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner))))));
        };
        using Node=std::tuple<int,int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        auto seed=[&](int id,int bias,int objective,int next=-1) {
            auto &labels=flow.distance[id];
            int slot=labels[0].second==objective?0:labels[1].second==objective?1:1;
            const FrontLabel candidate(bias,objective);
            if(candidate>=labels[slot])return;
            labels[slot]=candidate;flow.next[id][slot]=next;
            if(labels[1]<labels[0]){std::swap(labels[0],labels[1]);std::swap(flow.next[id][0],flow.next[id][1]);}
            pending.emplace(bias,id,objective);
        };
        auto biasOf=[&](CArea *area) {
            return static_cast<int>(400LL*1200/(1200+AreaObjectiveValue(owner,area)));
        };
        std::vector<int> seen(count,-1),depth(count),queue;
        for(int enemy=0;enemy<count;++enemy) {
            CArea *objective=g_Scene.GetArea(enemy);
            if(!std::get<3>(board.cells[enemy])) {
                if(ability->canOccupy&&transit(objective)&&IsCaptureObjective(owner,objective)&&
                   (objective->country||objective->info.sea||AreaObjectiveValue(owner,objective)>=500))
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
            const FrontLabel label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            if(!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,id);
                const int edgeSpeed=area->info.sea?seaSpeed:g_Scene.GetArea(id)->info.sea?std::min(speed,seaSpeed):speed;
                if(cost<=0||edgeSpeed<=0||cost>edgeSpeed)continue;
                const int elapsed=static_cast<int>((cost*100LL+edgeSpeed-1)/edgeSpeed);
                if(distance>far-elapsed)continue;
                seed(incoming,distance+elapsed,objective,id);
            }
        }
    }
    return &flow;
}
bool FrontlineAdvance(CArmy *army,CArea *source,int &target,int &bonus) {
    struct Advance { int objective=-1; std::set<int> finished; };
    static std::map<CArmy *,Advance> advances;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){advances.clear();epoch=PlanningEpoch();}
    const int domain=army->IsNavy()?1:(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport()?2:0);
    FrontFlow *routes=FrontDistances(army->basicAbilities,domain);
    if(!routes)return false;
    auto &flow=*routes;
    constexpr int far=FrontUnreachable;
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
        if(ExpectedEnemyPower(owner,move.first)>0) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"Choice EvaluateUncached(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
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
    campaignRosterEpoch=0;campaignRosterCountry=nullptr;
}
void RefreshCampaignRoster(CCountry *country) {
    static PlanningChangeSet changes;
    const bool fresh=campaignRosterEpoch!=PlanningEpoch()||campaignRosterCountry!=country;
    if(fresh){ClearCampaignRoster();campaignRosterEpoch=PlanningEpoch();campaignRosterCountry=country;}
    if(fresh)for(const auto &entry:PlanningArmies()) {
        CArea *area=g_Scene.GetArea(entry.second);
        if(area&&area->info.enable&&area->country==country)campaignRoster[entry.first];
    }
    else for(int id:changes.Areas()) {
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->info.enable&&area->country==country)
            for(int index=0;index<area->armyCount;++index)if(area->GetArmy(index))campaignRoster[area->GetArmy(index)];
    }
    changes.Clear();
    // Invalidations coalesce while a dependency is invalid, including during a
    // nested forecast rebuild. They cannot serve as unit-lifetime notifications.
    // Reconcile this small cached roster, not the map, before borrowing any army.
    for(auto it=campaignRoster.begin();it!=campaignRoster.end();) {
        CArmy *army=it->first;
        auto &unit=it->second;
        const int id=PlanningArmyArea(army);
        CArea *area=id<0?nullptr:g_Scene.GetArea(id);
        const int index=area?area->GetArmyIdx(army):-1;
        if(!area||!area->info.enable||area->country!=country||index<0||
           army->country!=country||army->hp<=0||!army->basicAbilities) {
            RemoveCampaignIdentity(army,unit);
            it=campaignRoster.erase(it);
            continue;
        }
        if(unit.area!=id||unit.index!=index||!unit.dependency.Valid()) {
            PlanningReadScope read(unit.dependency);PlanningArea(id);WatchPlanningRules();
            PublishCampaignIdentity(army,GetArmyInstanceId(army));
            unit.area=id;unit.index=index;
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&!NeedsRecovery(army)&&
                DefenseAllowsDeparture(area,{army});
            unit.power=unit.eligible?ArmyPower(army):0;
        }
        ++it;
    }
}
void Log(const CampaignState &plan,const char *event) {
    WriteNativeLog("AICampaign","country=%s event=%s goal=%s phase=%d target=%d round=%d eta=%d assigned=%d required=%d completed=%d stalls=%d",
        owner->id,event,plan.goal.c_str(),static_cast<int>(plan.phase),plan.target,Round(),plan.eta,plan.assigned,plan.required,plan.completed,plan.stalls);
}
}

SeaAssaultRoute PlanSeaAssault(CCountry *country,CArea *source,ArmyDef *ability,CArmy *army) {
    if(country!=owner||!source||!source->info.enable||source->country!=country||!ability||
       ability->IsNavy()||ability->IsTransport()||ability->movement<=0||(!ability->canOccupy&&ability->maxAttack<=0))return {};
    FrontFlow *land=FrontDistances(ability,0);
    if(!land)return {};
    // Copy before requesting another profile: the bounded cache may evict land.
    const int landScore=source->info.sea?FrontUnreachable:land->distance[source->id][0].first;
    FrontFlow *sea=FrontDistances(ability,2);
    if(!sea)return {};
    for(const auto &candidate:sea->distance[source->id]) {
        if(candidate.second<0||candidate.first>=landScore||candidate.first>Horizon*100+400)continue;
        int position=source->id,elapsed=0;
        bool crossed=source->info.sea;
        for(int steps=0;steps<g_Scene.GetNumAreas();++steps) {
            if(army&&IsConquestScenarioArmyMovementBlocked(army,position))break;
            const auto &labels=sea->distance[position];
            const int slot=labels[0].second==candidate.second?0:labels[1].second==candidate.second?1:-1;
            if(slot<0)break;
            const int next=sea->next[position][slot];
            if(next<0) {
                if(crossed&&elapsed<=Horizon*100)return {candidate.second,std::max(1,(elapsed+99)/100)};
                break;
            }
            const auto &after=sea->distance[next];
            const int nextSlot=after[0].second==candidate.second?0:after[1].second==candidate.second?1:-1;
            if(nextSlot<0||after[nextSlot].first>=labels[slot].first)break;
            elapsed+=labels[slot].first-after[nextSlot].first;
            if(elapsed>Horizon*100)break;
            crossed|=g_Scene.GetArea(next)->info.sea;
            position=next;
        }
    }
    return {};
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
"############], after: r############"Choice EvaluateUncached(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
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
    long long sequential=0,bestPriority=-1,force=0; int first=Unreachable,slowest=0;
    for(CArmy *army:units)force=std::min(10000000LL,force+ArmyPower(army));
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
        CArea *site=g_Scene.GetArea(target);
        const long long distance=100LL+arrival;
        const long long pressure=1024+Strength(site)*1024LL/std::max(1LL,force);
        const long long priority=(160LL+AreaObjectiveValue(country,site))*1000000000LL/distance/distance/pressure;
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
    campaignRosterEpoch=0;campaignRosterCountry=nullptr;
}
void RefreshCampaignRoster(CCountry *country) {
    static PlanningChangeSet changes;
    const bool fresh=campaignRosterEpoch!=PlanningEpoch()||campaignRosterCountry!=country;
    if(fresh){ClearCampaignRoster();campaignRosterEpoch=PlanningEpoch();campaignRosterCountry=country;}
    if(fresh)for(const auto &entry:PlanningArmies()) {
        CArea *area=g_Scene.GetArea(entry.second);
        if(area&&area->info.enable&&area->country==country)campaignRoster[entry.first];
    }
    else for(int id:changes.Areas()) {
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->info.enable&&area->country==country)
            for(int index=0;index<area->armyCount;++index)if(area->GetArmy(index))campaignRoster[area->GetArmy(index)];
    }
    changes.Clear();
    // Invalidations coalesce while a dependency is invalid, including during a
    // nested forecast rebuild. They cannot serve as unit-lifetime notifications.
    // Reconcile this small cached roster, not the map, before borrowing any army.
    for(auto it=campaignRoster.begin();it!=campaignRoster.end();) {
        CArmy *army=it->first;
        auto &unit=it->second;
        const int id=PlanningArmyArea(army);
        CArea *area=id<0?nullptr:g_Scene.GetArea(id);
        const int index=area?area->GetArmyIdx(army):-1;
        if(!area||!area->info.enable||area->country!=country||index<0||
           army->country!=country||army->hp<=0||!army->basicAbilities) {
            RemoveCampaignIdentity(army,unit);
            it=campaignRoster.erase(it);
            continue;
        }
        if(unit.area!=id||unit.index!=index||!unit.dependency.Valid()) {
            PlanningReadScope read(unit.dependency);PlanningArea(id);WatchPlanningRules();
            PublishCampaignIdentity(army,GetArmyInstanceId(army));
            unit.area=id;unit.index=index;
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&!NeedsRecovery(army)&&
                DefenseAllowsDeparture(area,{army});
            unit.power=unit.eligible?ArmyPower(army):0;
        }
        ++it;
    }
}
void Log(const CampaignState &plan,const char *event) {
    WriteNativeLog("AICampaign","country=%s event=%s goal=%s phase=%d target=%d round=%d eta=%d assigned=%d required=%d completed=%d stalls=%d",
        owner->id,event,plan.goal.c_str(),static_cast<int>(plan.phase),plan.target,Round(),plan.eta,plan.assigned,plan.required,plan.completed,plan.stalls);
}
}

SeaAssaultRoute PlanSeaAssault(CCountry *country,CArea *source,ArmyDef *ability,CArmy *army) {
    if(country!=owner||!source||!source->info.enable||source->country!=country||!ability||
       ability->IsNavy()||ability->IsTransport()||ability->movement<=0||(!ability->canOccupy&&ability->maxAttack<=0))return {};
    FrontFlow *land=FrontDistances(ability,0);
    if(!land)return {};
    // Copy before requesting another profile: the bounded cache may evict land.
    const int landScore=source->info.sea?FrontUnreachable:land->distance[source->id][0].first;
    FrontFlow *sea=FrontDistances(ability,2);
    if(!sea)return {};
    for(const auto &candidate:sea->distance[source->id]) {
        if(candidate.second<0||candidate.first>=landScore||candidate.first>Horizon*100+400)continue;
        int position=source->id,elapsed=0;
        bool crossed=source->info.sea;
        for(int steps=0;steps<g_Scene.GetNumAreas();++steps) {
            if(army&&IsConquestScenarioArmyMovementBlocked(army,position))break;
            const auto &labels=sea->distance[position];
            const int slot=labels[0].second==candidate.second?0:labels[1].second==candidate.second?1:-1;
            if(slot<0)break;
            const int next=sea->next[position][slot];
            if(next<0) {
                if(crossed&&elapsed<=Horizon*100)return {candidate.second,std::max(1,(elapsed+99)/100)};
                break;
            }
            const auto &after=sea->distance[next];
            const int nextSlot=after[0].second==candidate.second?0:after[1].second==candidate.second?1:-1;
            if(nextSlot<0||after[nextSlot].first>=labels[slot].first)break;
            elapsed+=labels[slot].first-after[nextSlot].first;
            if(elapsed>Horizon*100)break;
            crossed|=g_Scene.GetArea(next)->info.sea;
            position=next;
        }
    }
    return {};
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"int Cost(CCountry *country, CardDef *card, int area) {
    int money = country->GetCardPrice(card), industry = country->GetCardIndustry(card);
    if (IsGameplayConstructionCard(card)) {
        money = GameplayConstructionPrice(country, card, area, false);
        industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        money = GameplayBuildingPrice(card, area, false); industry = GameplayBuildingPrice(card, area, true);
    }
    const int industrialWeight = country->industry < country->money / 2 ? 3 : 2;
    return static_cast<int>(std::max(0LL, std::min(1000000LL, money + industry * static_cast<long long>(industrialWeight))));
}
bool Ready(CCountry *country, CardDef *card, int area, int index = -1, bool emergency = false, bool purchaseReady = false) {
    if (!card || (!purchaseReady && !country->CanBuyCard(card))) return false;
    if (index >= 0 ? !country->CheckCardTargetArmy(card, area, index) : !country->CheckCardTargetArea(card, area)) return false;
    CardDef price = *card;
    if (IsGameplayConstructionCard(card)) {
        price.price = GameplayConstructionPrice(country, card, area, false);
        price.industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        price.price = GameplayBuildingPrice(card, area, false); price.industry = GameplayBuildingPrice(card, area, true);
    }
    return CanAffordCardWithReserve(country, &price, emergency) &&
        (emergency || CampaignBudgetAllows(country, &price, area));
}
void SetCard(ActionNode &action, CardDef *card, int area, int index = 0) {
    action.actionType = ActionNode::CARD_NODE; action.cardId = card->id;
    action.startAreaId = action.targetAreaId = area; action.armyIndex = index; action.x1888 = 0;
}
int DamageWorth(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false) {
    if (!target || target->armyCount == 0 || !Ready(country, card, target->id, -1, false, purchaseReady)) return 0;
    int value = 0;
    if (card->id == NUCLEAR_BOMB_CARD) {
        for (int i = 0; i < target->armyCount; ++i) value += UnitStrategicValue(target->GetArmy(i)) + VictoryAttackValue(target->GetArmy(i));
        value += CapturedThreatRelief(country, target->id);
        value -= static_cast<int>(std::min(2000LL, (std::max(0, target->GetRealTax()) + 2LL * std::max(0, target->GetIndustry())) * 6));
    } else {
        const bool bomber = card->id == BOMBER_CARD;
        ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(bomber ? BOMBER_ARMY : AIRSTRIKE_ARMY, country->name);
        if (!ability) return 0;
        const int extra = GetMedalLevelRule(AIR_FORCE_MEDAL, country->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const auto hit = PredictDiceDamage(ability->minAttack + extra, ability->maxAttack + extra, 1, 0, 0, 0,
            target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
            target->GetArmy(0)->hp, false);
        for (int i = 0; i < (bomber ? target->armyCount : 1); ++i) {
            CArmy *victim = target->GetArmy(i);
            const float falloff = bomber ? std::max(0.0f, 1.0f - i / 5.0f) : 1.0f;
            const int damage = static_cast<int>(hit.mean * falloff * GetArmyWaterAttackMultiplier(ability, victim->basicAbilities, target));
            value += DamageWorth(victim, damage);
            if (i == 0) value += static_cast<int>(VictoryAttackValue(victim) * hit.lethalLower);
        }
    }
    return value * 3 - Cost(country, card, target->id);
}

int RecruitmentValue(CCountry *country, CArea *area, CardDef *card) {
    ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId, country->name);
    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = std::max(OffensiveRecruitmentNeed(country, area->id), CampaignRecruitmentNeed(country, area->id));
    const bool protection = HasThreatenedRemote(country, area);
    const int need = defense + offense + (protection ? 120 : 0);
    if (need <= 0) return 0;
    const bool support = ability->attackClass == ARMY_ATTACK_ARTILLERY || ability->attackClass == ARMY_ATTACK_ROCKET ||
        ability->targetingMode == ARMY_TARGET_RANGE || ability->UsesCombatRadius();
    double matchup = 1.0; int enemies = 0;
    for (int id : GetIncomingAdjacentAreaIDs(&g_Scene, area->id)) {
        CArea *enemy = g_Scene.GetArea(id);
        if (!IsIncomingEnemy(country, enemy)) continue;
        for (int i = 0; i < enemy->armyCount; ++i) {
            CArmy *opponent = enemy->GetArmy(i);
            if (!opponent || !opponent->basicAbilities) continue;
            matchup += GetArmyMatchupDamageMultiplier(ability, opponent->basicAbilities) /
                std::max(0.1f, GetArmyMatchupDamageMultiplier(opponent->basicAbilities, ability));
            if (!opponent->basicAbilities->CanCounter(ability->attackClass)) matchup += 0.3;
            ++enemies;
        }
    }
    matchup = std::max(0.25, std::min(3.0, matchup / (enemies + 1)));
    const double fire = (ability->minAttack + ability->maxAttack) * 2.5 * ability->attackMultiplier;
    const double power = ability->hp / std::max(0.1f, ability->receivedDamageMultiplier) + fire * 4 * matchup;
    int capturers = 0, screens = 0, guns = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *unit = area->GetArmy(i);
        if (unit->basicAbilities->canOccupy) ++capturers;
        if (IsRemote(unit)) ++guns; else if (!unit->IsTransport()) ++screens;
    }
    int value = static_cast<int>(std::min<double>(need, power) * 900 / (80 + Cost(country, card, area->id)));
    value += DefensePriority(country, area->id) * static_cast<int>(std::min<double>(need, power)) / std::max(1, need);
    if (offense > 0 && capturers == 0) value += ability->canOccupy ? 180 : -180;
    if (protection && screens == 0) value += support || !ability->canOccupy ? -600 : 350;
    if (support && guns >= screens + 1) value -= 250;
    if (offense > defense) value += std::min(120, ability->movement * 30);
    return value;
}

int SeaAssaultNeed(CCountry *country,int target,const std::map<int,std::set<CArmy *>> &forces) {
    CArea *objective=PlanningArea(target);
    int enemy=0;
    for(int i=0;i<objective->armyCount;++i)enemy=std::min(10000000,enemy+ArmyPower(objective->GetArmy(i)));
    const int required=std::max(120,enemy*3/2+FutureEnemyPower(country,target)/2);
    std::set<CArmy *> available;
    const auto found=forces.find(target);
    if(found!=forces.end())available=found->second;
    // Include troops already landed or screening the objective, so a completed
    // crossing does not immediately cause another unnecessary production wave.
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,target)) {
        CArea *area=PlanningArea(id);
        if(!area||area->country!=country||!area->info.enable)continue;
        for(int i=0;i<area->armyCount;++i) {
            CArmy *army=area->GetArmy(i);
            if(!army||!army->basicAbilities||army->hp<=0||army->IsTransport()||NeedsRecovery(army)||
               GarrisonReserved(army)||IsConquestScenarioArmyMovementBlocked(army,id)||!DefenseAllowsDeparture(area,{army}))continue;
            // A land-only unit across a coastal edge is the missing transport,
            // not an already delivered assault force.
            if(area->info.sea!=objective->info.sea&&!army->IsNavy()&&!army->HasCard(CARRIER)&&
               !army->basicAbilities->CanSailWithoutTransport())continue;
            available.insert(army);
        }
    }
    int power=0;
    for(CArmy *army:available)
        if(objective->armyCount>0||(army->basicAbilities->canOccupy&&(!army->IsNavy()||objective->info.sea)))
            power=std::min(10000000,power+ArmyPower(army));
    return std::max(0,required-power);
}

void ChooseSeaAssaultPurchase(CCountry *country,ActionNode &action,int &best) {
    if(best>20&&DefenseNeed(country,action.targetAreaId)>0)return;
    CardDef *carrier=CObjectDef::Instance()->GetCardDef(CARRIER_CARD,country);
    const bool canBuyTransport=carrier&&carrier->type==STRATEGY_TYPE_CARD&&country->CanBuyCard(carrier);
    struct Candidate { CArmy *army; CArea *area; SeaAssaultRoute route; };
    std::vector<Candidate> candidates;
    std::map<int,std::set<CArmy *>> ready,pending;
    for(const auto &entry:PlanningArmies()) {
        CArea *area=PlanningArea(entry.second);CArmy *army=entry.first;
        if(!area||!area->info.enable||area->country!=country||army->country!=country||!army->basicAbilities||
           army->hp<=0||army->IsNavy()||army->IsTransport()||NeedsRecovery(army)||IsLowHealth(army,0.35f)||
           GarrisonReserved(army)||IsConquestScenarioArmyMovementBlocked(army,area->id)||!DefenseAllowsDeparture(area,{army}))continue;
        const auto route=PlanSeaAssault(country,area,army->basicAbilities,army);
        if(route.target<0)continue;
        if(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport())ready[route.target].insert(army);
        else {
            if(canBuyTransport)pending[route.target].insert(army);
            if(canBuyTransport&&Ready(country,carrier,area->id,area->GetArmyIdx(army),false,true))
                candidates.push_back({army,area,route});
        }
    }
    bool equipExisting=false;
    std::map<int,int> need;
    auto demand=[&](int target) {
        const auto old=need.find(target);
        if(old!=need.end())return old->second;
        return need[target]=SeaAssaultNeed(country,target,ready);
    };
    for(const auto &candidate:candidates) {
        const int missing=demand(candidate.route.target);
        if(missing<=0)continue;
        equipExisting=true;
        const int utility=600+AreaObjectiveValue(country,g_Scene.GetArea(candidate.route.target))/2+
            std::min(800,std::min(missing,ArmyPower(candidate.army)));
        const int value=static_cast<int>(utility*600LL/(100+Cost(country,carrier,candidate.area->id)))/(1+candidate.route.turns/4);
        if(value>best){best=value;SetCard(action,carrier,candidate.area->id,candidate.area->GetArmyIdx(candidate.army));}
    }
    if(equipExisting)return;
    const bool medalTransport=GetMedalLevelRule(NAVY_MEDAL,country->GetWarMedalLevel(NAVY_MEDAL)).navyLandTransport;
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||card->type!=ARMY_TYPE_CARD||!country->CanBuyCard(card))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(!ability||ability->IsNavy()||ability->IsTransport()||!ability->canOccupy||ability->movement<=0)continue;
        CardDef *followup=ability->CanSailWithoutTransport()||medalTransport?nullptr:carrier;
        if((followup&&!canBuyTransport)||(!followup&&!ability->CanSailWithoutTransport()&&!medalTransport))continue;
        if(!CanAffordCardWithReserve(country,card,false,followup))continue;
        for(int areaId:country->areaIdList) {
            CArea *area=PlanningArea(areaId);
            if(!area||!area->info.enable||area->country!=country||area->info.sea||
               !country->CheckCardTargetArea(card,areaId)||!CampaignBudgetAllows(country,card,areaId,followup))continue;
            const auto route=PlanSeaAssault(country,area,ability);
            if(route.target<0)continue;
            int missing=demand(route.target);
            const auto waiting=pending.find(route.target);
            if(waiting!=pending.end())for(CArmy *army:waiting->second)missing-=std::min(missing,ArmyPower(army));
            if(missing<=0)continue;
            const int power=static_cast<int>(std::min(10000000.0,ability->hp/std::max(0.1f,ability->receivedDamageMultiplier)+
                (ability->minAttack+ability->maxAttack)*10.0*ability->attackMultiplier));
            const int utility=400+AreaObjectiveValue(country,g_Scene.GetArea(route.target))/3+std::min(800,std::min(missing,power));
            const int cost=Cost(country,card,areaId)+(followup?Cost(country,followup,areaId):0);
            const int value=static_cast<int>(utility*500LL/(100+cost))/(1+route.turns/4);
            if(value>best){best=value;SetCard(action,card,areaId);}
        }
    }
}
"############], after: r############"int Cost(CCountry *country, CardDef *card, int area) {
    int money = country->GetCardPrice(card), industry = country->GetCardIndustry(card);
    if (IsGameplayConstructionCard(card)) {
        money = GameplayConstructionPrice(country, card, area, false);
        industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        money = GameplayBuildingPrice(card, area, false); industry = GameplayBuildingPrice(card, area, true);
    }
    const int industrialWeight = country->industry < country->money / 2 ? 3 : 2;
    return static_cast<int>(std::max(0LL, std::min(1000000LL, money + industry * static_cast<long long>(industrialWeight))));
}
bool Ready(CCountry *country, CardDef *card, int area, int index = -1, bool emergency = false, bool purchaseReady = false) {
    if (!card || (!purchaseReady && !country->CanBuyCard(card))) return false;
    if (index >= 0 ? !country->CheckCardTargetArmy(card, area, index) : !country->CheckCardTargetArea(card, area)) return false;
    CardDef price = *card;
    if (IsGameplayConstructionCard(card)) {
        price.price = GameplayConstructionPrice(country, card, area, false);
        price.industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        price.price = GameplayBuildingPrice(card, area, false); price.industry = GameplayBuildingPrice(card, area, true);
    }
    return CanAffordCardWithReserve(country, &price, emergency) &&
        (emergency || CampaignBudgetAllows(country, &price, area));
}
void SetCard(ActionNode &action, CardDef *card, int area, int index = 0) {
    action.actionType = ActionNode::CARD_NODE; action.cardId = card->id;
    action.startAreaId = action.targetAreaId = area; action.armyIndex = index; action.x1888 = 0;
}
int DamageWorth(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false) {
    if (!target || target->armyCount == 0 || !Ready(country, card, target->id, -1, false, purchaseReady)) return 0;
    int value = 0;
    if (card->id == NUCLEAR_BOMB_CARD) {
        for (int i = 0; i < target->armyCount; ++i) value += UnitStrategicValue(target->GetArmy(i)) + VictoryAttackValue(target->GetArmy(i));
        value += CapturedThreatRelief(country, target->id);
        value -= static_cast<int>(std::min(2000LL, (std::max(0, target->GetRealTax()) + 2LL * std::max(0, target->GetIndustry())) * 6));
    } else {
        const bool bomber = card->id == BOMBER_CARD;
        ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(bomber ? BOMBER_ARMY : AIRSTRIKE_ARMY, country->name);
        if (!ability) return 0;
        const int extra = GetMedalLevelRule(AIR_FORCE_MEDAL, country->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
        const auto hit = PredictDiceDamage(ability->minAttack + extra, ability->maxAttack + extra, 1, 0, 0, 0,
            target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
            target->GetArmy(0)->hp, false);
        for (int i = 0; i < (bomber ? target->armyCount : 1); ++i) {
            CArmy *victim = target->GetArmy(i);
            const float falloff = bomber ? std::max(0.0f, 1.0f - i / 5.0f) : 1.0f;
            const int damage = static_cast<int>(hit.mean * falloff * GetArmyWaterAttackMultiplier(ability, victim->basicAbilities, target));
            value += DamageWorth(victim, damage);
            if (i == 0) value += static_cast<int>(VictoryAttackValue(victim) * hit.lethalLower);
        }
    }
    return value * 3 - Cost(country, card, target->id);
}

int RecruitmentValue(CCountry *country, CArea *area, CardDef *card) {
    ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId, country->name);
    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = std::max(OffensiveRecruitmentNeed(country, area->id), CampaignRecruitmentNeed(country, area->id));
    const bool protection = HasThreatenedRemote(country, area);
    const int need = defense + offense + (protection ? 120 : 0);
    if (need <= 0) return 0;
    const bool support = ability->attackClass == ARMY_ATTACK_ARTILLERY || ability->attackClass == ARMY_ATTACK_ROCKET ||
        ability->targetingMode == ARMY_TARGET_RANGE || ability->UsesCombatRadius();
    double matchup = 1.0; int enemies = 0;
    for (const auto &contact : EnemyContacts(area->id,1)) {
            CArmy *opponent = contact.army;
            if (!opponent || !opponent->basicAbilities) continue;
            matchup += GetArmyMatchupDamageMultiplier(ability, opponent->basicAbilities) /
                std::max(0.1f, GetArmyMatchupDamageMultiplier(opponent->basicAbilities, ability));
            if (!opponent->basicAbilities->CanCounter(ability->attackClass)) matchup += 0.3;
            ++enemies;
    }
    matchup = std::max(0.25, std::min(3.0, matchup / (enemies + 1)));
    const double fire = (ability->minAttack + ability->maxAttack) * 2.5 * ability->attackMultiplier;
    const double power = ability->hp / std::max(0.1f, ability->receivedDamageMultiplier) + fire * 4 * matchup;
    int capturers = 0, screens = 0, guns = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *unit = area->GetArmy(i);
        if (unit->basicAbilities->canOccupy) ++capturers;
        if (IsRemote(unit)) ++guns; else if (!unit->IsTransport()) ++screens;
    }
    int value = static_cast<int>(std::min<double>(need, power) * 900 / (80 + Cost(country, card, area->id)));
    value += DefensePriority(country, area->id) * static_cast<int>(std::min<double>(need, power)) / std::max(1, need);
    if (offense > 0 && capturers == 0) value += ability->canOccupy ? 180 : -180;
    if (protection && screens == 0) value += support || !ability->canOccupy ? -600 : 350;
    if (support && guns >= screens + 1) value -= 250;
    if(defense>0&&DefenseDeadline(country,area->id)==1&&screens==0) {
        if(ability->counterMask==0)value-=600;
        else value+=300+static_cast<int>(std::min<double>(300,power));
    }
    if (offense > defense) value += std::min(120, ability->movement * 30);
    return value;
}

int SeaAssaultNeed(CCountry *country,int target,const std::map<int,std::set<CArmy *>> &forces) {
    CArea *objective=PlanningArea(target);
    int enemy=0;
    for(int i=0;i<objective->armyCount;++i)enemy=std::min(10000000,enemy+ArmyPower(objective->GetArmy(i)));
    const int required=std::max(120,enemy*3/2+FutureEnemyPower(country,target)/2);
    std::set<CArmy *> available;
    const auto found=forces.find(target);
    if(found!=forces.end())available=found->second;
    // Include troops already landed or screening the objective, so a completed
    // crossing does not immediately cause another unnecessary production wave.
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,target)) {
        CArea *area=PlanningArea(id);
        if(!area||area->country!=country||!area->info.enable)continue;
        for(int i=0;i<area->armyCount;++i) {
            CArmy *army=area->GetArmy(i);
            if(!army||!army->basicAbilities||army->hp<=0||army->IsTransport()||NeedsRecovery(army)||
               GarrisonReserved(army)||IsConquestScenarioArmyMovementBlocked(army,id)||!DefenseAllowsDeparture(area,{army}))continue;
            // A land-only unit across a coastal edge is the missing transport,
            // not an already delivered assault force.
            if(area->info.sea!=objective->info.sea&&!army->IsNavy()&&!army->HasCard(CARRIER)&&
               !army->basicAbilities->CanSailWithoutTransport())continue;
            available.insert(army);
        }
    }
    int power=0;
    for(CArmy *army:available)
        if(objective->armyCount>0||(army->basicAbilities->canOccupy&&(!army->IsNavy()||objective->info.sea)))
            power=std::min(10000000,power+ArmyPower(army));
    return std::max(0,required-power);
}

void ChooseSeaAssaultPurchase(CCountry *country,ActionNode &action,int &best) {
    if(best>20&&DefenseNeed(country,action.targetAreaId)>0)return;
    CardDef *carrier=CObjectDef::Instance()->GetCardDef(CARRIER_CARD,country);
    const bool canBuyTransport=carrier&&carrier->type==STRATEGY_TYPE_CARD&&country->CanBuyCard(carrier);
    struct Candidate { CArmy *army; CArea *area; SeaAssaultRoute route; };
    std::vector<Candidate> candidates;
    std::map<int,std::set<CArmy *>> ready,pending;
    for(const auto &entry:PlanningArmies()) {
        CArea *area=PlanningArea(entry.second);CArmy *army=entry.first;
        if(!area||!area->info.enable||area->country!=country||army->country!=country||!army->basicAbilities||
           army->hp<=0||army->IsNavy()||army->IsTransport()||NeedsRecovery(army)||IsLowHealth(army,0.35f)||
           GarrisonReserved(army)||IsConquestScenarioArmyMovementBlocked(army,area->id)||!DefenseAllowsDeparture(area,{army}))continue;
        const auto route=PlanSeaAssault(country,area,army->basicAbilities,army);
        if(route.target<0)continue;
        if(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport())ready[route.target].insert(army);
        else {
            if(canBuyTransport)pending[route.target].insert(army);
            if(canBuyTransport&&Ready(country,carrier,area->id,area->GetArmyIdx(army),false,true))
                candidates.push_back({army,area,route});
        }
    }
    bool equipExisting=false;
    std::map<int,int> need;
    auto demand=[&](int target) {
        const auto old=need.find(target);
        if(old!=need.end())return old->second;
        return need[target]=SeaAssaultNeed(country,target,ready);
    };
    for(const auto &candidate:candidates) {
        const int missing=demand(candidate.route.target);
        if(missing<=0)continue;
        equipExisting=true;
        const int utility=600+AreaObjectiveValue(country,g_Scene.GetArea(candidate.route.target))/2+
            std::min(800,std::min(missing,ArmyPower(candidate.army)));
        const int value=static_cast<int>(utility*600LL/(100+Cost(country,carrier,candidate.area->id)))/(1+candidate.route.turns/4);
        if(value>best){best=value;SetCard(action,carrier,candidate.area->id,candidate.area->GetArmyIdx(candidate.army));}
    }
    if(equipExisting)return;
    const bool medalTransport=GetMedalLevelRule(NAVY_MEDAL,country->GetWarMedalLevel(NAVY_MEDAL)).navyLandTransport;
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||card->type!=ARMY_TYPE_CARD||!country->CanBuyCard(card))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(!ability||ability->IsNavy()||ability->IsTransport()||!ability->canOccupy||ability->movement<=0)continue;
        CardDef *followup=ability->CanSailWithoutTransport()||medalTransport?nullptr:carrier;
        if((followup&&!canBuyTransport)||(!followup&&!ability->CanSailWithoutTransport()&&!medalTransport))continue;
        if(!CanAffordCardWithReserve(country,card,false,followup))continue;
        for(int areaId:country->areaIdList) {
            CArea *area=PlanningArea(areaId);
            if(!area||!area->info.enable||area->country!=country||area->info.sea||
               !country->CheckCardTargetArea(card,areaId)||!CampaignBudgetAllows(country,card,areaId,followup))continue;
            const auto route=PlanSeaAssault(country,area,ability);
            if(route.target<0)continue;
            int missing=demand(route.target);
            const auto waiting=pending.find(route.target);
            if(waiting!=pending.end())for(CArmy *army:waiting->second)missing-=std::min(missing,ArmyPower(army));
            if(missing<=0)continue;
            const int power=static_cast<int>(std::min(10000000.0,ability->hp/std::max(0.1f,ability->receivedDamageMultiplier)+
                (ability->minAttack+ability->maxAttack)*10.0*ability->attackMultiplier));
            const int utility=400+AreaObjectiveValue(country,g_Scene.GetArea(route.target))/3+std::min(800,std::min(missing,power));
            const int cost=Cost(country,card,areaId)+(followup?Cost(country,followup,areaId):0);
            const int value=static_cast<int>(utility*500LL/(100+cost))/(1+route.turns/4);
            if(value>best){best=value;SetCard(action,card,areaId);}
        }
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    MAP_TIMING_SCOPE("ai-cards");
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
    std::vector<int> candidateAreas;
    bool areasReady=false;
    int best = 20;
    for (CARD_ID id : ids) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (!card || !country->CanBuyCard(card)) continue;
        if (campaignOnly && card->type != ARMY_TYPE_CARD && card->type != NAVY_TYPE_CARD) continue;
        if (id == RESEARCH_CARD && card->type == STRATEGY_TYPE_CARD) {
            if (!HasDefenseEmergency(country) && CanAffordCardWithReserve(country, card, false)) {
                const int value = CampaignBudgetAllows(country, card, -1) ?
                    500 / std::max(1, country->tech) - Cost(country, card, -1) / 3 + CampaignCardValue(country, nullptr, card) : 0;
                if (value > best) { best = value; SetCard(action, card, -1); }
            }
            continue;
        }
        if (card->type == AIR_FORCE_TYPE_CARD && (id == AIR_STRIKE_CARD || id == BOMBER_CARD || id == NUCLEAR_BOMB_CARD)) {
            std::set<int> enemies;
            for (const auto &entry : PlanningArmies()) if (IsEnemy(country, g_Scene.GetArea(entry.second))) enemies.insert(entry.second);
            for (int area : enemies) {
                const int value = AirValue(country, g_Scene.GetArea(area), card, true);
                if (value > best) { best = value; SetCard(action, card, area); }
            }
            continue;
        }
        if (id == AIRBORNE_FORCE_CARD && card->type == AIR_FORCE_TYPE_CARD) {
            std::set<int> targets;
            for (int area : country->areaIdList) {
                CArea *airport = g_Scene.GetArea(area);
                if (!airport || airport->info.constructionType != AIRPORT) continue;
                for (int target : PlanningRadiusAreas(area, country->AirstrikeRadius())) targets.insert(target);
            }
            for (int id : targets) {
                CArea *target = g_Scene.GetArea(id);
                if (target->country == country || !Ready(country, card, id, -1, false, true)) continue;
                ArmyDef *infantry = CObjectDef::Instance()->GetArmyDef(INFANTRY, country->name);
                if (!infantry || FutureEnemyPower(country, id) > infantry->hp * 2) continue;
                const int value = AreaObjectiveValue(country, target) - Cost(country, card, id);
                if (value > best) { best = value; SetCard(action, card, id); }
            }
            continue;
        }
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
            for(int area:country->areaIdList)
                if(!campaignOnly||DefenseNeed(country,area)>0||CampaignRecruitmentNeed(country,area)>0)candidateAreas.push_back(area);
            areasReady=true;
        }
        for (int areaId : candidateAreas) {
            CArea *area = g_Scene.GetArea(areaId);
            if (!area || !area->info.enable || area->country != country) continue;
            if (campaignOnly && !CampaignPriorityPurchase(country, card, areaId) && DefenseNeed(country,areaId)<=0) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD)) {
                for (int index = 0; index < area->armyCount; ++index) {
                    CArmy *army = area->GetArmy(index);
                    if (!Ready(country, card, areaId, index, id == DEFEND_ART_CARD, true)) continue;
                    const int opportunity = UnitBattleOpportunity(army), threat = ExpectedEnemyPower(country, areaId);
                    int value = 0;
                    if (id == DEFEND_ART_CARD && threat > 0) value = std::min(240, threat / 3) + army->GetNumDices() * 12;
                    if (id == ASSAULT_ART_CARD && opportunity > 0) value = army->GetNumDices() * 20 + std::min(180, opportunity / 6);
                    value -= Cost(country, card, areaId);
                    if (value > best) { best = value; SetCard(action, card, areaId, index); }
                }
                continue;
            }
            const bool emergency = DefenseNeed(country, areaId) > 0;
            if (!Ready(country, card, areaId, -1, emergency, true)) continue;
            int value = 0;
            if (card->type == ARMY_TYPE_CARD || card->type == NAVY_TYPE_CARD) value = RecruitmentValue(country, area, card);
            else if (IsGameplayBuildingCard(card)) value = 160 + EconomicAreaValue(areaId) / 4 - Cost(country, card, areaId) / 2;
            else if (id == CITY_CARD || id == INDUSTRY_CARD) {
                const bool industry = id == INDUSTRY_CARD;
                const int level = industry ? area->GetIndustryLevel() : area->GetCityLevel();
                const int delta = GameplayConstructionIncome(industry, level + 1) - GameplayConstructionIncome(industry, level);
                value = delta * (industry && country->industry < country->money / 2 ? 18 : 12) - Cost(country, card, areaId);
                if (OffensiveRecruitmentNeed(country, areaId) > 0) value += 120;
            } else if (id == AIRPORT_CARD) {
                for (const auto &entry : PlanningArmies()) {
                    CArea *enemy = g_Scene.GetArea(entry.second);
                    if (IsEnemy(country, enemy) && g_Scene.GetTwoAreasDistance(areaId, enemy->id) < country->AirstrikeRadius()) value += 20;
                }
                value = std::min(250, value) - Cost(country, card, areaId);
            } else if (id >= LAND_FORT_CARD && id <= RADAR_CARD) {
                int direct = 0, artillery = 0, air = 0, rocket = 0;
                for (int enemyId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
                    CArea *enemy = g_Scene.GetArea(enemyId);
                    if (!IsIncomingEnemy(country, enemy)) continue;
                    for (int i = 0; i < enemy->armyCount; ++i) {
                        CArmy *army = enemy->GetArmy(i);
                        if (army->IsAirForce() || army->basicAbilities->UsesAirstrikeAttack()) ++air;
                        else if (army->basicAbilities->attackClass == ARMY_ATTACK_ARTILLERY) ++artillery;
                        else if (army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET) ++rocket;
                        else ++direct;
                    }
                }
                value = area->armyCount == 0 ? 0 : id == ANTIAIRCRAFT_CARD ? air * 150 : id == RADAR_CARD ? rocket * 120 + air * 80 :
                    id == LAND_FORT_CARD ? artillery * 100 + direct * 40 : direct * 70;
                value -= Cost(country, card, areaId);
            } else if (id == SUPPLY_LINE_CARD && ExpectedEnemyPower(country, areaId) > 0) {
                for (int i = 0; i < area->armyCount; ++i) {
                    CArmy *army = area->GetArmy(i);
                    value += UnitStrategicValue(army) * std::max(0, army->GetMaxStrength() - army->hp) / std::max(1, army->GetMaxStrength());
                }
                value = value * 3 - Cost(country, card, areaId);
            } else if (id == ACE_FORCES_CARD && area->armyCount > 0 && UnitBattleOpportunity(area->GetArmy(0)) > 0)
                value = UnitStrategicValue(area->GetArmy(0)) / 2 - Cost(country, card, areaId);
            value += CampaignCardValue(country, area, card);
            if(campaignOnly&&DefenseNeed(country,areaId)>0&&area->armyCount==0)value+=1200+DefensePriority(country,areaId);
            if (value > best) { best = value; SetCard(action, card, areaId); }
        }
    }
    ChooseSeaAssaultPurchase(country,action,best);
    return best > 20;
}
"############], after: r############"bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    MAP_TIMING_SCOPE("ai-cards");
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
    std::vector<int> candidateAreas;
    bool areasReady=false;
    int best = 20;
    for (CARD_ID id : ids) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (!card || !country->CanBuyCard(card)) continue;
        if (campaignOnly && card->type != ARMY_TYPE_CARD && card->type != NAVY_TYPE_CARD) continue;
        if (id == RESEARCH_CARD && card->type == STRATEGY_TYPE_CARD) {
            if (!HasDefenseEmergency(country) && CanAffordCardWithReserve(country, card, false)) {
                const int value = CampaignBudgetAllows(country, card, -1) ?
                    500 / std::max(1, country->tech) - Cost(country, card, -1) / 3 + CampaignCardValue(country, nullptr, card) : 0;
                if (value > best) { best = value; SetCard(action, card, -1); }
            }
            continue;
        }
        if (card->type == AIR_FORCE_TYPE_CARD && (id == AIR_STRIKE_CARD || id == BOMBER_CARD || id == NUCLEAR_BOMB_CARD)) {
            std::set<int> enemies;
            for (const auto &entry : PlanningArmies()) if (IsEnemy(country, g_Scene.GetArea(entry.second))) enemies.insert(entry.second);
            for (int area : enemies) {
                const int value = AirValue(country, g_Scene.GetArea(area), card, true);
                if (value > best) { best = value; SetCard(action, card, area); }
            }
            continue;
        }
        if (id == AIRBORNE_FORCE_CARD && card->type == AIR_FORCE_TYPE_CARD) {
            std::set<int> targets;
            for (int area : country->areaIdList) {
                CArea *airport = g_Scene.GetArea(area);
                if (!airport || airport->info.constructionType != AIRPORT) continue;
                for (int target : PlanningRadiusAreas(area, country->AirstrikeRadius())) targets.insert(target);
            }
            for (int id : targets) {
                CArea *target = g_Scene.GetArea(id);
                if (target->country == country || !Ready(country, card, id, -1, false, true)) continue;
                ArmyDef *infantry = CObjectDef::Instance()->GetArmyDef(INFANTRY, country->name);
                if (!infantry || FutureEnemyPower(country, id) > infantry->hp * 2) continue;
                const int value = AreaObjectiveValue(country, target) - Cost(country, card, id);
                if (value > best) { best = value; SetCard(action, card, id); }
            }
            continue;
        }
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
            for(int area:country->areaIdList)
                if(!campaignOnly||DefenseNeed(country,area)>0||CampaignRecruitmentNeed(country,area)>0)candidateAreas.push_back(area);
            areasReady=true;
        }
        for (int areaId : candidateAreas) {
            CArea *area = g_Scene.GetArea(areaId);
            if (!area || !area->info.enable || area->country != country) continue;
            if (campaignOnly && !CampaignPriorityPurchase(country, card, areaId) && DefenseNeed(country,areaId)<=0) continue;
            if (card->type == STRATEGY_TYPE_CARD && (id == ASSAULT_ART_CARD || id == DEFEND_ART_CARD)) {
                for (int index = 0; index < area->armyCount; ++index) {
                    CArmy *army = area->GetArmy(index);
                    if (!Ready(country, card, areaId, index, id == DEFEND_ART_CARD, true)) continue;
                    const int opportunity = UnitBattleOpportunity(army), threat = ExpectedEnemyPower(country, areaId);
                    int value = 0;
                    if (id == DEFEND_ART_CARD && threat > 0) value = std::min(240, threat / 3) + army->GetNumDices() * 12;
                    if (id == ASSAULT_ART_CARD && opportunity > 0) value = army->GetNumDices() * 20 + std::min(180, opportunity / 6);
                    value -= Cost(country, card, areaId);
                    if (value > best) { best = value; SetCard(action, card, areaId, index); }
                }
                continue;
            }
            const bool emergency = DefenseNeed(country, areaId) > 0;
            if (!Ready(country, card, areaId, -1, emergency, true)) continue;
            int value = 0;
            if (card->type == ARMY_TYPE_CARD || card->type == NAVY_TYPE_CARD) value = RecruitmentValue(country, area, card);
            else if (IsGameplayBuildingCard(card)) value = 160 + EconomicAreaValue(areaId) / 4 - Cost(country, card, areaId) / 2;
            else if (id == CITY_CARD || id == INDUSTRY_CARD) {
                const bool industry = id == INDUSTRY_CARD;
                const int level = industry ? area->GetIndustryLevel() : area->GetCityLevel();
                const int delta = GameplayConstructionIncome(industry, level + 1) - GameplayConstructionIncome(industry, level);
                value = delta * (industry && country->industry < country->money / 2 ? 18 : 12) - Cost(country, card, areaId);
                if (OffensiveRecruitmentNeed(country, areaId) > 0) value += 120;
            } else if (id == AIRPORT_CARD) {
                for (const auto &entry : PlanningArmies()) {
                    CArea *enemy = g_Scene.GetArea(entry.second);
                    if (IsEnemy(country, enemy) && g_Scene.GetTwoAreasDistance(areaId, enemy->id) < country->AirstrikeRadius()) value += 20;
                }
                value = std::min(250, value) - Cost(country, card, areaId);
            } else if (id >= LAND_FORT_CARD && id <= RADAR_CARD) {
                int direct = 0, artillery = 0, air = 0, rocket = 0;
                for (int enemyId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
                    CArea *enemy = g_Scene.GetArea(enemyId);
                    if (!IsIncomingEnemy(country, enemy)) continue;
                    for (int i = 0; i < enemy->armyCount; ++i) {
                        CArmy *army = enemy->GetArmy(i);
                        if (army->IsAirForce() || army->basicAbilities->UsesAirstrikeAttack()) ++air;
                        else if (army->basicAbilities->attackClass == ARMY_ATTACK_ARTILLERY) ++artillery;
                        else if (army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET) ++rocket;
                        else ++direct;
                    }
                }
                value = area->armyCount == 0 ? 0 : id == ANTIAIRCRAFT_CARD ? air * 150 : id == RADAR_CARD ? rocket * 120 + air * 80 :
                    id == LAND_FORT_CARD ? artillery * 100 + direct * 40 : direct * 70;
                value -= Cost(country, card, areaId);
            } else if (id == SUPPLY_LINE_CARD) {
                for (int i = 0; i < area->armyCount; ++i) {
                    CArmy *army = area->GetArmy(i);
                    value += UnitStrategicValue(army) * std::max(0, army->GetMaxStrength() - army->hp) / std::max(1, army->GetMaxStrength());
                }
                value = value * 3 - Cost(country, card, areaId);
            } else if (id == ACE_FORCES_CARD && area->armyCount > 0 && UnitBattleOpportunity(area->GetArmy(0)) > 0)
                value = UnitStrategicValue(area->GetArmy(0)) / 2 - Cost(country, card, areaId);
            value += CampaignCardValue(country, area, card);
            if(campaignOnly&&DefenseNeed(country,areaId)>0&&area->armyCount==0)value+=1200+DefensePriority(country,areaId);
            if (value > best) { best = value; SetCard(action, card, areaId); }
        }
    }
    ChooseSeaAssaultPurchase(country,action,best);
    return best > 20;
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
    site.expansion=IsCaptureObjective(country,position);
    site.targets=PlanningAttackTargets(country,army,position);
    site.pressure=site.targets.empty()?0:ExpectedEnemyPower(country,position->id);
    return &site;
}

void CompactApproachRoute(std::vector<Approaches::Position> &route,int count) {
    struct Scratch {
        std::vector<int> attack,deployment,waiting;
        std::vector<unsigned int> seen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    scratch.attack.resize(count);scratch.deployment.resize(count);scratch.waiting.resize(count);scratch.seen.resize(count,0);
    if(++scratch.generation==0){std::fill(scratch.seen.begin(),scratch.seen.end(),0);scratch.generation=1;}
    for(size_t index=0;index<route.size();++index) {
        auto &node=route[index];node.uses=0;
        if(scratch.seen[node.id]!=scratch.generation) {
            scratch.seen[node.id]=scratch.generation;scratch.attack[node.id]=scratch.deployment[node.id]=scratch.waiting[node.id]=-1;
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
        if(node.phase==2)offer(scratch.waiting[node.id],4);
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
    std::unordered_set<int> waitingTargets;
    for(const auto &node:cached.route)if(node.uses&4)waitingTargets.insert(node.id);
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
        expansion = army->basicAbilities->canOccupy && IsCaptureObjective(source->country, position);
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
                bestDeployment[id].waitable=waitingTargets.count(id)>0;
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
        const int objective=AreaObjectiveValue(planningCountry,target);
        for(auto unit=available.begin();unit!=available.end();++unit) {
            if(excluded(*unit))continue;
            if(unit->source!=target&&free<=0)continue;
            const int pressure=std::max(1,unit->round==0?ExpectedEnemyPower(planningCountry,target->id):
                FutureEnemyPower(planningCountry,target->id));
            const auto &deployment=DeploymentCostFor(*unit,unit->source!=target);
            const long long risk=UnitStrategicValue(unit->army)*static_cast<long long>(std::max(0,pressure-deployment.power))/pressure;
            const long long value=(160LL+objective-deployment.departure-unit->round*80-risk)/(unit->round+1);
            if(value<=0)continue;
            // Take an open site this turn with a usable mover before reserving
            // a cheaper army whose path starts by waiting until next turn.
            const auto priority=std::make_tuple(unit->round,unit->step<0,-value,unit->source->id,unit->index);
            if(best==available.end()||priority<std::make_tuple(best->round,best->step<0,-least,best->source->id,best->index))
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
        std::max(1,selected.round==0?ExpectedEnemyPower(planningCountry,target->id):FutureEnemyPower(planningCountry,target->id));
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
            static_cast<int>(UnitStrategicValue(result.units[0].army) *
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
            if ((target->armyCount > 0 && IsEnemy(country, target)) || IsCaptureObjective(country, target))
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
    site.expansion=IsCaptureObjective(country,position);
    site.targets=PlanningAttackTargets(country,army,position);
    site.pressure=site.targets.empty()?0:ExpectedEnemyPower(country,position->id);
    return &site;
}

void CompactApproachRoute(std::vector<Approaches::Position> &route,int count) {
    struct Scratch {
        std::vector<int> attack,deployment,waiting;
        std::vector<unsigned int> seen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    scratch.attack.resize(count);scratch.deployment.resize(count);scratch.waiting.resize(count);scratch.seen.resize(count,0);
    if(++scratch.generation==0){std::fill(scratch.seen.begin(),scratch.seen.end(),0);scratch.generation=1;}
    for(size_t index=0;index<route.size();++index) {
        auto &node=route[index];node.uses=0;
        if(scratch.seen[node.id]!=scratch.generation) {
            scratch.seen[node.id]=scratch.generation;scratch.attack[node.id]=scratch.deployment[node.id]=scratch.waiting[node.id]=-1;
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
        if(node.phase==2)offer(scratch.waiting[node.id],4);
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
    std::unordered_set<int> waitingTargets;
    for(const auto &node:cached.route)if(node.uses&4)waitingTargets.insert(node.id);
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
        expansion = army->basicAbilities->canOccupy && IsCaptureObjective(source->country, position);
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
                bestDeployment[id].waitable=waitingTargets.count(id)>0;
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
        const int objective=AreaObjectiveValue(planningCountry,target);
        for(auto unit=available.begin();unit!=available.end();++unit) {
            if(excluded(*unit))continue;
            if(unit->source!=target&&free<=0)continue;
            const int pressure=std::max(1,unit->round==0?ExpectedEnemyPower(planningCountry,target->id):
                FutureEnemyPower(planningCountry,target->id));
            const auto &deployment=DeploymentCostFor(*unit,unit->source!=target);
            const long long risk=UnitStrategicValue(unit->army)*static_cast<long long>(std::max(0,pressure-deployment.power))/pressure;
            const long long value=(160LL+objective-deployment.departure-unit->round*80-risk)/(unit->round+1);
            if(value<=0)continue;
            // Take an open site this turn with a usable mover before reserving
            // a cheaper army whose path starts by waiting until next turn.
            const auto priority=std::make_tuple(unit->round,unit->step<0,-value,unit->source->id,unit->index);
            if(best==available.end()||priority<std::make_tuple(best->round,best->step<0,-least,best->source->id,best->index))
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
        std::max(1,selected.round==0?ExpectedEnemyPower(planningCountry,target->id):FutureEnemyPower(planningCountry,target->id));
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
            static_cast<int>(UnitStrategicValue(result.units[0].army) *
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
        fireOrder[unit.army] = AttackInitiative(unit.army,hit);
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
                if (!SustainableAttack(unit.army,forecast,hp[i])) break;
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
            if ((target->armyCount > 0 && IsEnemy(country, target)) || IsCaptureObjective(country, target))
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"void RefreshLiveIdentity(CArmy *army,bool live) {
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
std::vector<int> pledgedPower;
std::vector<std::vector<CArmy *>> areaThreatArmies;
std::map<CArmy *, std::vector<int>> enemyReach;
std::map<int, int> captureRelief;
unsigned int nextIdentity = 0;
struct ReachForecast {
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
struct Contribution { int key, power, likely; bool capture; };
struct ForecastOwner {
    CArmy *army;
    Contribution part;
    ContactState contact;
};
struct ArmyForecast {
    PlanningDependency dependency;
    std::vector<Contribution> contributions;
    std::uint64_t revision=0;
    std::uint64_t appliedRevision[2]{};
};
std::set<CArmy *> &DirtyForecasts() {
    // Forecast dependencies can be destroyed after other translation-unit statics.
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void ForecastInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyForecasts().insert(static_cast<CArmy *>(army));
}
PlanningDependency forecastRosterRules;
struct AppliedForecast {
    ArmyForecast *forecast=nullptr;
    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::map<CArmy *, ArmyForecast> breachArmyForecasts;
std::map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
std::set<int> changedThreats;
std::uint64_t forecastEpoch = 0;
unsigned int victoryRevision = 0;
bool ordinaryForecastPass=false;
struct ThreatLayer {
    bool ordinary=true;
    std::vector<Threat> values;
    std::vector<std::vector<ContactState>> contacts;
    std::vector<std::vector<CArmy *>> armies;
    std::vector<std::vector<ForecastOwner>> owners;
    std::map<CArmy *,std::vector<int>> reach;
    std::map<CArmy *,AppliedForecast> applied;
    std::set<int> changed;
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
        values.swap(threats);contacts.swap(threatContacts);armies.swap(areaThreatArmies);
        owners.swap(forecastOwners);reach.swap(enemyReach);applied.swap(appliedForecasts);
        changed.swap(changedThreats);
    }
};
ThreatLayer ordinaryThreats;

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

void RemoveForecast(CArmy *army, AppliedForecast &forecast) {
    if(forecast.forecast)forecast.forecast->appliedRevision[ordinaryForecastPass?1:0]=0;
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key % g_Scene.GetNumAreas());
    }
    enemyReach.erase(army);
}

void ApplyForecast(CArmy *army, ArmyForecast &forecast, ReachForecast &reach) {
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

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
    int result = 0;
    if (area) for (int i = 0; i < area->armyCount; ++i) result = AddPower(result, ArmyPower(area->GetArmy(i)));
    return result;
}
int Round() { return g_GameManager.currentTurnNumMinusOne; }
bool OffensiveObjective(CCountry *country, CArea *area) {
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
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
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
"############], after: r############"void RefreshLiveIdentity(CArmy *army,bool live) {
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
std::vector<int> pledgedPower;
std::vector<std::vector<CArmy *>> areaThreatArmies;
std::map<CArmy *, std::vector<int>> enemyReach;
std::map<int, int> captureRelief;
unsigned int nextIdentity = 0;
struct ReachForecast {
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
struct Contribution { int key, power, likely; bool capture; };
struct ForecastOwner {
    CArmy *army;
    Contribution part;
    ContactState contact;
};
struct ArmyForecast {
    PlanningDependency dependency;
    std::vector<Contribution> contributions;
    std::uint64_t revision=0;
    std::uint64_t appliedRevision[2]{};
};
std::set<CArmy *> &DirtyForecasts() {
    // Forecast dependencies can be destroyed after other translation-unit statics.
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void ForecastInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyForecasts().insert(static_cast<CArmy *>(army));
}
PlanningDependency forecastRosterRules;
struct AppliedForecast {
    ArmyForecast *forecast=nullptr;
    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::map<CArmy *, ArmyForecast> breachArmyForecasts;
std::map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
std::set<int> changedThreats;
std::uint64_t forecastEpoch = 0;
unsigned int victoryRevision = 0;
bool ordinaryForecastPass=false;
struct ThreatLayer {
    bool ordinary=true;
    std::vector<Threat> values;
    std::vector<std::vector<ContactState>> contacts;
    std::vector<std::vector<CArmy *>> armies;
    std::vector<std::vector<ForecastOwner>> owners;
    std::map<CArmy *,std::vector<int>> reach;
    std::map<CArmy *,AppliedForecast> applied;
    std::set<int> changed;
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
        values.swap(threats);contacts.swap(threatContacts);armies.swap(areaThreatArmies);
        owners.swap(forecastOwners);reach.swap(enemyReach);applied.swap(appliedForecasts);
        changed.swap(changedThreats);
    }
};
ThreatLayer ordinaryThreats;

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

void RemoveForecast(CArmy *army, AppliedForecast &forecast) {
    if(forecast.forecast)forecast.forecast->appliedRevision[ordinaryForecastPass?1:0]=0;
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key % g_Scene.GetNumAreas());
    }
    enemyReach.erase(army);
}

void ApplyForecast(CArmy *army, ArmyForecast &forecast, ReachForecast &reach) {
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

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
    int result = 0;
    if (area) for (int i = 0; i < area->armyCount; ++i) result = AddPower(result, ArmyPower(area->GetArmy(i)));
    return result;
}
int Round() { return g_GameManager.currentTurnNumMinusOne; }
bool OffensiveObjective(CCountry *country, CArea *area) {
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
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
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

std::map<int,std::pair<int,int>> airborneCoverage;

void RefreshAirborneThreats(CCountry *country) {
    static std::uint64_t epoch=0;
    static std::set<int> airports;
    static std::vector<std::tuple<CCountry *,bool,float>> previous;
    std::vector<std::tuple<CCountry *,bool,float>> readiness;
    for(CCountry *enemy:g_GameManager.allCountry) {
        if(!enemy||enemy==country)continue;
        CardDef *card=CObjectDef::Instance()->GetCardDef(AIRBORNE_FORCE_CARD,enemy);
        const bool ready=!enemy->defeated&&card&&card->type==AIR_FORCE_TYPE_CARD&&enemy->CanBuyCard(card)&&
            enemy->GetNumAirport()>0&&CanCountryInitiateAttack(enemy,country,IsDiplomacyAiControlled(enemy))&&
            CanCountryOccupyTerritory(enemy,country,IsDiplomacyAiControlled(enemy));
        readiness.emplace_back(enemy,ready,ready?enemy->AirstrikeRadius():0);
    }
    bool changed=epoch!=PlanningEpoch()||readiness!=previous;
    if(!changed)for(int id:PlanningChangedAreas()) {
        CArea *area=g_Scene.GetArea(id);
        if(airports.count(id)||(area&&area->info.constructionType==AIRPORT)){changed=true;break;}
    }
    if(!changed)return;
    epoch=PlanningEpoch();previous=readiness;airports.clear();
    std::map<int,std::pair<int,int>> next;
    for(const auto &entry:readiness)if(std::get<1>(entry)) {
        CCountry *enemy=std::get<0>(entry);
        for(int id:enemy->areaIdList) {
            CArea *airport=g_Scene.GetArea(id);
            if(!airport||!airport->info.enable||airport->country!=enemy||airport->info.constructionType!=AIRPORT)continue;
            airports.insert(id);
            for(int target:PlanningRadiusAreas(id,std::get<2>(entry)))if(g_Scene.GetTwoAreasDistance(id,target)>0) {
                auto inserted=next.emplace(target,std::make_pair(id,-1));
                if(!inserted.second&&inserted.first->second.first!=id)inserted.first->second.second=id;
            }
        }
    }
    for(const auto &entry:airborneCoverage)if(!next.count(entry.first))PlanningContactsChanged(entry.first);
    for(const auto &entry:next) {
        auto old=airborneCoverage.find(entry.first);
        if(old==airborneCoverage.end()||old->second!=entry.second)PlanningContactsChanged(entry.first);
    }
    airborneCoverage.swap(next);
}

bool AirborneThreat(CArea *area,int removedSource=-1) {
    WatchPlanningThreat(area->id);PlanningArea(area->id);
    const auto coverage=airborneCoverage.find(area->id);
    return area->country==planningCountry&&area->info.enable&&!area->info.sea&&
        !area->armyDrafting&&GetAreaUnitCapacity(area->id)>0&&coverage!=airborneCoverage.end()&&
        (coverage->second.first!=removedSource||coverage->second.second>=0);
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
        if(!capturer&&front()<0&&AirborneThreat(area,removedSource)) {
            DefenseForecast result;result.fall=round+1;result.danger=round==0?512:192;
            return result;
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
        if(!threats[id].capture&&!threats[id].nextCapture)continue;
        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        // Proximity to an attractive enemy raises offensive importance, not the
        // value of holding every ordinary tile along the front.
        if(!valuable)continue;
        auto stationed=StationedDefense(area);
        int deadline=AssessDefense(area,{},1).fall;
        if(deadline==0&&threats[id].nextCapture)deadline=AssessDefense(area,{},2).fall;
        if(deadline==0)continue;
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
            const int pressure=deadline==1?ExpectedEnemyPower(country,id):FutureEnemyPower(country,id);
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
int StrategicSiteValue(CArea *area) {
    if(!area||!area->info.enable)return 0;
    const int economic=EconomicAreaValue(area->id),victory=VictoryAreaValue(area);
    if(area->info.areaType==NORMAL&&area->info.constructionType==NO_CONSTRUCTION&&
        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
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
"############], after: r############"bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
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
    RefreshAirborneThreats(country);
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
        if(!threats[id].capture&&!threats[id].nextCapture&&!AirborneThreat(area))continue;
        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        // Proximity to an attractive enemy raises offensive importance, not the
        // value of holding every ordinary tile along the front.
        if(!valuable)continue;
        auto stationed=StationedDefense(area);
        int deadline=AssessDefense(area,{},1).fall;
        if(deadline==0&&threats[id].nextCapture)deadline=AssessDefense(area,{},2).fall;
        if(deadline==0)continue;
        defenseDeadlines[id]=deadline;
        const auto danger=AssessDefense(area,stationed,deadline);
        int required=0;
        if(danger.fall==0) {
            std::vector<CArmy *> release;
            for(const auto &guard:stationed)release.push_back(guard.army);
            std::stable_sort(release.begin(),release.end(),[&](CArmy *a,CArmy *b){
                return UnitStrategicValue(a)+NextTurnMovement(a,area)*80LL>
                       UnitStrategicValue(b)+NextTurnMovement(b,area)*80LL;
            });
            for(CArmy *army:release) {
                auto reduced=stationed;
                reduced.erase(std::remove_if(reduced.begin(),reduced.end(),[&](const DefenseUnit &g){return g.army==army;}),reduced.end());
                if(AssessDefense(area,reduced,deadline).fall==0)stationed=std::move(reduced);
            }
            for(const auto &guard:stationed)required=AddPower(required,ArmyPower(guard.army));
        } else {
            const int pressure=deadline==1?ExpectedEnemyPower(country,id):FutureEnemyPower(country,id);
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
int StrategicSiteValue(CArea *area) {
    if(!area||!area->info.enable)return 0;
    const int economic=EconomicAreaValue(area->id),victory=VictoryAreaValue(area);
    if(area->info.areaType==NORMAL&&area->info.constructionType==NO_CONSTRUCTION&&
        economic==0&&victory==0&&area->GetRealTax()<10&&area->GetIndustry()<5)return 0;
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
    reusePlanning = reuse && visibility.empty();
    country = owner; visible = visibility; built = false;
    contacts.clear(); damageCache.clear(); vacatedContacts.clear();
    std::vector<std::pair<CArmy *,CArea *>> current;
    if (country) for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area && area->country == country) for (int i = 0; i < area->armyCount; ++i)
            current.emplace_back(area->GetArmy(i),area);
    }
    const std::less<CArmy *> less;
    std::stable_sort(current.begin(),current.end(),[&](const std::pair<CArmy *,CArea *> &a,const std::pair<CArmy *,CArea *> &b) {
        return less(a.first,b.first);
    });
    auto previous=positions.begin();
    for(size_t i=0;i<current.size();++i) {
        const auto &entry=current[i];
        // Repeated source entries retain the same last-write rule as map[].
        if(i+1<current.size()&&current[i+1].first==entry.first)continue;
        while(previous!=positions.end()&&less(previous->first,entry.first))previous=positions.erase(previous);
        if(previous!=positions.end()&&previous->first==entry.first) {
            previous->second=entry.second;++previous;
        } else positions.emplace_hint(previous,entry.first,entry.second);
    }
    positions.erase(previous,positions.end());
}

void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
    if (!country) return;
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    static thread_local std::vector<int> remaining;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    remaining.resize(count); visited.resize(count, 0);
    std::vector<int> sources;
    const auto vacatedThreats=vacated&&reusePlanning?EnemyContacts(vacated->id):std::vector<ThreatContact>{};
    if (vacated) {
        for(const auto &entry:vacatedThreats)sources.push_back(entry.source->id);
        const auto affected = contacts.find(vacated->id);
        if (affected != contacts.end()) for (const auto &entry : affected->second)
            sources.push_back(entry.source->id);
        std::sort(sources.begin(), sources.end());
        sources.erase(std::unique(sources.begin(), sources.end()), sources.end());
    } else {
        for (int id = 0; id < count; ++id) if (known(id)) sources.push_back(id);
    }
    for (int id : sources) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) continue;
            if (vacated) {
                const auto affected = contacts.find(vacated->id);
                const bool movementThreat=std::any_of(vacatedThreats.begin(),vacatedThreats.end(),
                    [&](const ThreatContact &entry){return entry.army==army;});
                if (!movementThreat&&(affected == contacts.end() || std::none_of(affected->second.begin(), affected->second.end(),
                    [&](const Contact &entry) { return entry.army == army; }))) continue;
            }
            const auto ability = army->basicAbilities;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
            if (budget <= 0) continue;
            if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
            visited[id] = generation; remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int next : PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
                    if (entry == best.end() || entry->second.movement < left ||
                        (entry->second.movement == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(entry->second.position)))
                        best[next] = {source, position, army, left};
                }
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = CanPlanMoveTo(current, next, index, id);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyArea(owner, target, IsDiplomacyAiControlled(owner)) &&
                            (target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() || army->HasCard(CARRIER) : !army->IsNavy());
                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
                if (vacated && result.find(entry.first) == result.end()) {
                    if (reusePlanning && !contacts.count(entry.first)) for (const auto &contact : EnemyContacts(entry.first))
                        if(!contact.moveOnly)contacts[entry.first].push_back({contact.source, contact.position, contact.army, contact.movement,contact.hp});
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
                auto &list = result[entry.first];
                auto old = std::find_if(list.begin(), list.end(), [&](const Contact &c) { return c.army == army; });
                if (old == list.end()) list.push_back(entry.second); else *old = entry.second;
            }
        }
    }
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        if (!contacts.count(area)) for (const auto &entry : EnemyContacts(area))
            if(!entry.moveOnly)contacts[area].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    const auto source = positions.find(departing);
    if (source != positions.end() && source->second->id != area && source->second->armyCount == 1 &&
        !source->second->armyDrafting && !source->second->armyMovingIn && !source->second->armyMovingToFront) {
        CArea *vacated = source->second;
        if (reusePlanning && !contacts.count(vacated->id)) for (const auto &entry : EnemyContacts(vacated->id))
            if(!entry.moveOnly)contacts[vacated->id].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected = vacatedContacts.emplace(vacated->id, decltype(contacts){}).first;
            Build(vacated, projected->second);
        }
        if (projected->second.find(area) != projected->second.end()) snapshot = &projected->second;
    }
    static const std::vector<Contact> empty;
    const auto found = snapshot->find(area);
    return found == snapshot->end() ? empty : found->second;
}
"############], after: r############"void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
    const bool retain=reuse&&visibility.empty()&&reusePlanning&&country==owner&&damageEpoch==PlanningEpoch();
    reusePlanning = reuse && visibility.empty();
    country = owner; visible = visibility; built = false;
    contacts.clear(); vacatedContacts.clear();
    if(!retain)damageCache.clear();
    damageEpoch=PlanningEpoch();
    ++snapshot;
    std::vector<std::pair<CArmy *,CArea *>> current;
    if (country) for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area && area->country == country) for (int i = 0; i < area->armyCount; ++i)
            current.emplace_back(area->GetArmy(i),area);
    }
    const std::less<CArmy *> less;
    std::stable_sort(current.begin(),current.end(),[&](const std::pair<CArmy *,CArea *> &a,const std::pair<CArmy *,CArea *> &b) {
        return less(a.first,b.first);
    });
    auto previous=positions.begin();
    for(size_t i=0;i<current.size();++i) {
        const auto &entry=current[i];
        // Repeated source entries retain the same last-write rule as map[].
        if(i+1<current.size()&&current[i+1].first==entry.first)continue;
        while(previous!=positions.end()&&less(previous->first,entry.first))previous=positions.erase(previous);
        if(previous!=positions.end()&&previous->first==entry.first) {
            previous->second=entry.second;++previous;
        } else positions.emplace_hint(previous,entry.first,entry.second);
    }
    positions.erase(previous,positions.end());
}

void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
    if (!country) return;
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    static thread_local std::vector<int> remaining;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    remaining.resize(count); visited.resize(count, 0);
    std::vector<int> sources;
    const auto vacatedThreats=vacated&&reusePlanning?EnemyContacts(vacated->id):std::vector<ThreatContact>{};
    if (vacated) {
        for(const auto &entry:vacatedThreats)sources.push_back(entry.source->id);
        const auto affected = contacts.find(vacated->id);
        if (affected != contacts.end()) for (const auto &entry : affected->second)
            sources.push_back(entry.source->id);
        std::sort(sources.begin(), sources.end());
        sources.erase(std::unique(sources.begin(), sources.end()), sources.end());
    } else {
        for (int id = 0; id < count; ++id) if (known(id)) sources.push_back(id);
    }
    for (int id : sources) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) continue;
            if (vacated) {
                const auto affected = contacts.find(vacated->id);
                const bool movementThreat=std::any_of(vacatedThreats.begin(),vacatedThreats.end(),
                    [&](const ThreatContact &entry){return entry.army==army;});
                if (!movementThreat&&(affected == contacts.end() || std::none_of(affected->second.begin(), affected->second.end(),
                    [&](const Contact &entry) { return entry.army == army; }))) continue;
            }
            const auto ability = army->basicAbilities;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
            if (budget <= 0) continue;
            if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
            visited[id] = generation; remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int next : PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
                    if (entry == best.end() || entry->second.movement < left ||
                        (entry->second.movement == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(entry->second.position)))
                        best[next] = {source, position, army, left};
                }
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = CanPlanMoveTo(current, next, index, id);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyArea(owner, target, IsDiplomacyAiControlled(owner)) &&
                            (target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() || army->HasCard(CARRIER) : !army->IsNavy());
                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
                if (vacated && result.find(entry.first) == result.end()) {
                    if (reusePlanning && !contacts.count(entry.first)) for (const auto &contact : EnemyContacts(entry.first))
                        if(!contact.moveOnly)contacts[entry.first].push_back({contact.source, contact.position, contact.army, contact.movement,contact.hp});
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
                auto &list = result[entry.first];
                auto old = std::find_if(list.begin(), list.end(), [&](const Contact &c) { return c.army == army; });
                if (old == list.end()) list.push_back(entry.second); else *old = entry.second;
            }
        }
    }
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        if (!contacts.count(area)) for (const auto &entry : EnemyContacts(area))
            if(!entry.moveOnly)contacts[area].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    const auto source = positions.find(departing);
    if (source != positions.end() && source->second->id != area && source->second->armyCount == 1 &&
        !source->second->armyDrafting && !source->second->armyMovingIn && !source->second->armyMovingToFront) {
        CArea *vacated = source->second;
        if (reusePlanning && !contacts.count(vacated->id)) for (const auto &entry : EnemyContacts(vacated->id))
            if(!entry.moveOnly)contacts[vacated->id].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected = vacatedContacts.emplace(vacated->id, decltype(contacts){}).first;
            Build(vacated, projected->second);
        }
        if (projected->second.find(area) != projected->second.end()) snapshot = &projected->second;
    }
    static const std::vector<Contact> empty;
    const auto found = snapshot->find(area);
    return found == snapshot->end() ? empty : found->second;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    // The same stack/contact simulation also protects wounded valuable units.
    if (!position || !remote || !remote->basicAbilities || remote->hp <= 0) return 0;
    const auto key = std::make_tuple(position, remote, front, departing, eliminated, arriving);
    const auto cached = damageCache.find(key);
    if (cached != damageCache.end()) return cached->second;
    std::vector<CArmy *> stack;
    if (front && front != departing) stack.push_back(front);
    if(arriving&&arriving!=front&&arriving!=departing&&position->GetArmyIdx(arriving)<0)stack.push_back(arriving);
    // A moved unit arrives at the front; merely joining a friendly stack is not protection.
    if (position->GetArmyIdx(remote) < 0 && remote != front && remote != arriving) stack.push_back(remote);
    for (int i = 0; i < position->armyCount; ++i) {
        CArmy *unit = position->GetArmy(i);
        if (unit && unit->hp > 0 && unit != front && unit != departing) stack.push_back(unit);
        if (unit == remote) break;
    }
    auto victim = std::find(stack.begin(), stack.end(), remote);
    if (victim == stack.end()) return 0;
    stack.erase(victim + 1, stack.end());
    std::vector<int> hp;
    for (auto unit : stack) hp.push_back(unit->hp);
    CArmy *moving = arriving&&position->GetArmyIdx(arriving)<0 ? arriving : position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    auto threats = Contacts(position->id, moving ? moving : departing);
    std::map<CArmy *, int> damageOrder;
    for (const auto &enemy : threats) damageOrder[enemy.army] =
        ForecastCombat(enemy.source, enemy.position, enemy.army, position, remote, enemy.hp<0?enemy.army->hp:enemy.hp, remote->hp).damage;
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return damageOrder[a.army] > damageOrder[b.army];
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
        if (enemy.army == eliminated) continue;
        int enemyHp = enemy.hp<0?enemy.army->hp:enemy.hp, movement = enemy.movement;
        while (movement > 0 && enemyHp > 0 && hp.back() > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = ForecastCombat(enemy.source, enemy.position, enemy.army, position,
                                                stack[first], enemyHp, hp[first]);
            const bool killed = forecast.damage >= hp[first];
            hp[first] -= forecast.damage; enemyHp -= forecast.counter;
            const auto ability = enemy.army->basicAbilities;
            if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i) {
                const float water=GetArmyWaterAttackMultiplier(ability,stack[i]->basicAbilities,position)/
                    GetArmyWaterAttackMultiplier(ability,stack[first]->basicAbilities,position);
                const int splash=static_cast<int>(forecast.damage*std::max(0.0f,1.0f-(i-first)/ability->stackSplashFalloff)*water);
                hp[i]-=splash;
                if(stack[i]!=remote&&splash>0&&CanArmyRetreatFrom(position,stack[i]))hp[i]=0;
            }
            if(stack[first]!=remote&&forecast.damage>0&&CanArmyRetreatFrom(position,stack[first]))hp[first]=0;
            const bool freeKill = killed && first + 1 < hp.size() && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if(position->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)movement=0;
            else if (!freeKill) movement -= std::max(1, ability->attackCost);
            if(forecast.counter>0&&CanArmyRetreatFrom(enemy.position,enemy.army))break;
        }
        if (hp.back() <= 0) break;
    }
    const int damage = std::min(remote->hp, std::max(0, remote->hp - hp.back()));
    if (damageCache.size() < 8192) damageCache[key] = damage;
    return damage;
}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    const int damage = Damage(position, remote, front, departing, eliminated, arriving);
    if (!damage) return 0;
    const long long value = UnitStrategicValue(remote);
    return static_cast<int>(std::min(1000000LL, value * damage / std::max(1, remote->GetMaxStrength()) +
        value * damage / std::max(1, remote->hp) + (damage >= remote->hp ? value : 0)));
}

int RangedSafety::DepartureValue(CArea *source, CArmy *army) {
    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}
"############], after: r############"int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    return ForecastDamage(position,remote,front,departing,eliminated,arriving,
                          remote?remote->hp:0,nullptr,-1);
}

int RangedSafety::ForecastDamage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing,
                                CArmy *eliminated, CArmy *arriving, int health, CArmy *weakened, int enemyHealth) {
    if (!position || !remote || !remote->basicAbilities || remote->hp <= 0) return 0;
    if (health <= 0) return 0;
    const auto key = std::make_tuple(position, remote, front, departing, eliminated, arriving, health, weakened, enemyHealth);
    auto cached = damageCache.find(key);
    if (cached != damageCache.end() && (cached->second.snapshot==snapshot||cached->second.reusable) &&
        cached->second.dependency.Valid()) return cached->second.value;
    if(cached==damageCache.end()) {
        if(damageCache.size()>=8192)damageCache.erase(damageCache.begin());
        cached=damageCache.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    PlanningDependency transient;
    PlanningReadScope read(cached==damageCache.end()?transient:cached->second.dependency);
    PlanningArea(position->id);WatchPlanningRules();WatchPlanningThreat(position->id);
    if(reusePlanning) {
        PlanningArea(PlanningArmyArea(remote));
        if(departing)PlanningArea(PlanningArmyArea(departing));
        if(arriving)PlanningArea(PlanningArmyArea(arriving));
    }
    std::vector<CArmy *> stack;
    if (front && front != departing) stack.push_back(front);
    if(arriving&&arriving!=front&&arriving!=departing&&position->GetArmyIdx(arriving)<0)stack.push_back(arriving);
    // A moved unit arrives at the front; merely joining a friendly stack is not protection.
    if (position->GetArmyIdx(remote) < 0 && remote != front && remote != arriving) stack.push_back(remote);
    for (int i = 0; i < position->armyCount; ++i) {
        CArmy *unit = position->GetArmy(i);
        if (unit && unit->country == remote->country && unit->hp > 0 && unit != front && unit != departing) stack.push_back(unit);
        if (unit == remote) break;
    }
    auto victim = std::find(stack.begin(), stack.end(), remote);
    if (victim == stack.end()) return 0;
    stack.erase(victim + 1, stack.end());
    std::vector<int> hp;
    for (auto unit : stack) hp.push_back(unit==remote?health:unit->hp);
    CArmy *moving = arriving&&position->GetArmyIdx(arriving)<0 ? arriving : position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    const auto origin=positions.find(moving?moving:departing);
    const bool opensRoute=origin!=positions.end()&&origin->second!=position&&origin->second->armyCount==1;
    auto threats = Contacts(position->id, moving ? moving : departing);
    std::map<CArmy *, int> damageOrder;
    for (const auto &enemy : threats) damageOrder[enemy.army] =
        ForecastCombat(enemy.source, enemy.position, enemy.army, position, remote, enemy.hp<0?enemy.army->hp:enemy.hp, remote->hp).damage;
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return damageOrder[a.army] > damageOrder[b.army];
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
        if (enemy.army == eliminated) continue;
        int enemyHp = enemy.hp<0?enemy.army->hp:enemy.hp, movement = enemy.movement;
        if (enemy.army == weakened) enemyHp = std::min(enemyHp,enemyHealth);
        while (movement > 0 && enemyHp > 0 && hp.back() > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = ForecastCombat(enemy.source, enemy.position, enemy.army, position,
                                                stack[first], enemyHp, hp[first]);
            const bool killed = forecast.damage >= hp[first];
            hp[first] -= forecast.damage; enemyHp -= forecast.counter;
            const auto ability = enemy.army->basicAbilities;
            if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i) {
                const float water=GetArmyWaterAttackMultiplier(ability,stack[i]->basicAbilities,position)/
                    GetArmyWaterAttackMultiplier(ability,stack[first]->basicAbilities,position);
                const int splash=static_cast<int>(forecast.damage*std::max(0.0f,1.0f-(i-first)/ability->stackSplashFalloff)*water);
                hp[i]-=splash;
                if(stack[i]!=remote&&splash>0&&CanArmyRetreatFrom(position,stack[i]))hp[i]=0;
            }
            if(stack[first]!=remote&&forecast.damage>0&&CanArmyRetreatFrom(position,stack[first]))hp[first]=0;
            const bool freeKill = killed && first + 1 < hp.size() && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if(position->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)movement=0;
            else if (!freeKill) movement -= std::max(1, ability->attackCost);
            if(forecast.counter>0&&CanArmyRetreatFrom(enemy.position,enemy.army))break;
        }
        if (hp.back() <= 0) break;
    }
    const int damage = std::min(health, std::max(0, health - hp.back()));
    if (cached != damageCache.end()) {
        cached->second.value=damage;cached->second.snapshot=snapshot;
        // Vacating a sole blocker opens hypothetical routes which are rebuilt
        // per decision; ordinary contacts have versioned dependency tracking.
        cached->second.reusable=reusePlanning&&!opensRoute;
    }
    return damage;
}

int RangedSafety::AttackDamage(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit,bool coordinatedBreach) {
    const int health=std::max(0,army->hp-hit.counterRisk);
    if(health==0)return army->hp;
    CArmy *defender=target->GetArmy(0);
    const bool removed=coordinatedBreach||CanGuaranteeKill(army,source,defender,target);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
        std::max(1,defender->hp-hit.safeDamage)+CombatRecovery(defender));
    CArmy *screen=BestScreen(source,army,removed?defender:nullptr);
    int damage=ForecastDamage(source,army,screen?screen:army,nullptr,removed?defender:nullptr,
                              nullptr,health,defender,enemyHealth);
    const auto ability=army->basicAbilities;
    if(target->armyCount==1&&hit.killChance>0&&ability->canOccupy&&!ability->UsesAirstrikeAttack()&&
       ability->stackSplashFalloff<=0&&source->info.sea==target->info.sea) {
        // Evaluate the capture branch with the actual survivor, never with the
        // defeated enemy stack as a shield or the attacker's pre-combat health.
        damage=std::max(damage,ForecastDamage(target,army,army,nullptr,defender,army,health,nullptr,-1));
    }
    return static_cast<int>(std::min<long long>(army->hp,hit.counterRisk+static_cast<long long>(damage)));
}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    const int damage = Damage(position, remote, front, departing, eliminated, arriving);
    if (!damage) return 0;
    const long long value = UnitStrategicValue(remote);
    return static_cast<int>(std::min(1000000LL, value * damage / std::max(1, remote->GetMaxStrength()) +
        value * damage / std::max(1, remote->hp) + (damage >= remote->hp ? value : 0)));
}

int RangedSafety::DepartureValue(CArea *source, CArmy *army) {
    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"CArmy *RangedSafety::BestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
    if(!position||position->country!=remote->country)return nullptr;
    CArmy *best=nullptr;int damage=Damage(position,remote,remote,nullptr,eliminated);
    for(int i=0;i<position->armyCount;++i){auto guard=position->GetArmy(i);
        if(!guard||guard==remote||guard->hp<=0||guard->country!=remote->country||IsRemote(guard)||guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        int protectedDamage=Damage(position,remote,guard,nullptr,eliminated);
        if(protectedDamage<damage){damage=protectedDamage;best=guard;}
    }
    return best;
}

CArmy *RangedSafety::FormationScreen(CArea *position, CArmy *incoming) {
    if(!position||position->country!=country)return nullptr;
    auto risk=[&](CArmy *front) {
        long long total=0;
        if(incoming&&position->GetArmyIdx(incoming)<0)
            total+=Risk(position,incoming,front,nullptr,nullptr,incoming);
        for(int i=0;i<position->armyCount;++i) {
            CArmy *unit=position->GetArmy(i);
            if(IsRemote(unit)||NeedsRecovery(unit))total+=Risk(position,unit,front,nullptr,nullptr,incoming);
        }
        return total;
    };
    long long least=risk(incoming);
    CArmy *best=nullptr;
    for(int i=0;i<position->armyCount;++i) {
        CArmy *guard=position->GetArmy(i);
        if(!guard||guard==incoming||guard->hp<=0||guard->country!=country||IsRemote(guard)||
           guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        const long long next=risk(guard);
        if(next<least){least=next;best=guard;}
    }
    return best;
}

int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI executes this exact formation before dispatching another order.
    CArmy *screen=FormationScreen(position,incoming);
    return Damage(position,incoming,screen?screen:incoming,nullptr,nullptr,incoming);
}

int RangedSafety::MoveValue(CArea *source, CArea *target, CArmy *army) {
    int value = 0;
    if (IsRemote(army)) {
        CArmy *screen=FormationScreen(target,army);
        value += Risk(source, army) - Risk(target, army,screen?screen:army);
    }
    if (target->country == country && !IsRemote(army) && !army->IsTransport()) {
        for (int i = 0; i < target->armyCount; ++i) {
            CArmy *remote = target->GetArmy(i);
            if (IsRemote(remote)) value += Risk(target, remote) - Risk(target, remote, army);
        }
    }
    return std::max(-1000000, std::min(1000000, value * 6));
}
"############], after: r############"CArmy *RangedSafety::BestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
    if(!position||position->country!=remote->country)return nullptr;
    CArmy *best=nullptr;int damage=Damage(position,remote,remote,nullptr,eliminated);
    for(int i=0;i<position->armyCount;++i){auto guard=position->GetArmy(i);
        if(!guard||guard==remote||guard->hp<=0||guard->country!=remote->country||IsRemote(guard)||guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        int protectedDamage=Damage(position,remote,guard,nullptr,eliminated);
        if(protectedDamage<damage){damage=protectedDamage;best=guard;}
    }
    return best;
}

CArmy *RangedSafety::FormationScreen(CArea *position, CArmy *incoming) {
    if(!position||position->country!=country)return nullptr;
    auto risk=[&](CArmy *front) {
        long long total=0;
        if(incoming&&position->GetArmyIdx(incoming)<0)
            total+=Risk(position,incoming,front,nullptr,nullptr,incoming);
        for(int i=0;i<position->armyCount;++i) {
            CArmy *unit=position->GetArmy(i);
            total+=Risk(position,unit,front,nullptr,nullptr,incoming);
        }
        return total;
    };
    long long least=risk(incoming);
    CArmy *best=nullptr;
    for(int i=0;i<position->armyCount;++i) {
        CArmy *guard=position->GetArmy(i);
        if(!guard||guard==incoming||guard->hp<=0||guard->country!=country||
           guard->IsTransport()||(guard->HasCard(COMMANDER)&&IsLowHealth(guard,0.4f)))continue;
        const long long next=risk(guard);
        if(next<least){least=next;best=guard;}
    }
    return best;
}

int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI executes this exact formation before dispatching another order.
    CArmy *screen=FormationScreen(position,incoming);
    return Damage(position,incoming,screen?screen:incoming,nullptr,nullptr,incoming);
}

int RangedSafety::MoveValue(CArea *source, CArea *target, CArmy *army) {
    int value = 0;
    if (IsRemote(army)) {
        CArmy *screen=FormationScreen(target,army);
        value += Risk(source, army) - Risk(target, army,screen?screen:army);
    }
    if (target->country == country && !IsRemote(army) && !army->IsTransport()) {
        for (int i = 0; i < target->armyCount; ++i) {
            CArmy *remote = target->GetArmy(i);
            if (IsRemote(remote)) value += Risk(target, remote) - Risk(target, remote, army);
        }
    }
    return std::max(-1000000, std::min(1000000, value * 6));
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r############"#include <vector>

"############], after: r############"#include <vector>
#include "AIPlanningCache.h"

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r############"namespace AIStrategy {
// A read-only, one-decision snapshot. It never creates orders or campaign plans.
"############], after: r############"namespace AIStrategy {
struct CombatForecast;
// A read-only, one-decision snapshot. It never creates orders or campaign plans.
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r############"    int ArrivalDamage(CArea *position, CArmy *incoming);
private:
    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
"############], after: r############"    int ArrivalDamage(CArea *position, CArmy *incoming);
    int AttackDamage(CArea *source, CArmy *army, CArea *target, const CombatForecast &hit, bool coordinatedBreach = false);
private:
    int ForecastDamage(CArea *position, CArmy *army, CArmy *front, CArmy *departing,
                       CArmy *eliminated, CArmy *arriving, int health, CArmy *weakened, int enemyHealth);
    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r############"    bool reusePlanning = false;
    std::vector<unsigned char> visible;
"############], after: r############"    bool reusePlanning = false;
    std::uint64_t damageEpoch = 0;
    std::uint64_t snapshot = 0;
    std::vector<unsigned char> visible;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r############"    std::map<int, std::map<int, std::vector<Contact>>> vacatedContacts;
    std::map<std::tuple<CArea *, CArmy *, CArmy *, CArmy *, CArmy *, CArmy *>, int> damageCache;
};
"############], after: r############"    std::map<int, std::map<int, std::vector<Contact>>> vacatedContacts;
    struct DamageSnapshot { PlanningDependency dependency; int value=0; std::uint64_t snapshot=0; bool reusable=false; };
    std::map<std::tuple<CArea *, CArmy *, CArmy *, CArmy *, CArmy *, CArmy *, int, CArmy *, int>, DamageSnapshot> damageCache;
};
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
        result.strategic = result.strategic || (area->armyCount > 0 && AIStrategy::IsEnemy(country, area)) ||
            AIStrategy::IsCaptureObjective(country, area);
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
        result.strategic = result.strategic || (area->armyCount > 0 && AIStrategy::IsEnemy(country, area)) ||
            AIStrategy::IsCaptureObjective(country, area);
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"bool IsHighValue(const CArmy *army) {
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
"############], after: r############"bool IsHighValue(const CArmy *army) {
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
        IsLowHealth(army, 0.3f);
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"static int ComputeArmyPower(const CArmy *value) {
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

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
"############], after: r############"static int ComputeArmyPower(const CArmy *value) {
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

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
}

bool SustainableAttack(CArmy *army,const CombatForecast &hit,int health) {
    if(hit.damage<=0||health<=0||hit.counter>=health)return false;
    if(hit.counterRisk==0)return true;
    const bool valuable=IsHighValue(army)||IsRemote(army);
    if(valuable&&health*10LL<=army->GetMaxStrength()*3LL)return false;
    return hit.deathChance<=(valuable?0.10:0.20);
}

int AttackInitiative(CArmy *army,const CombatForecast &hit) {
    const int safety=static_cast<int>(std::max(0LL,1024-hit.counterRisk*1024LL/std::max(1,army->hp)));
    const int efficiency=static_cast<int>(std::min(4095LL,hit.damage*1024LL/std::max(1,hit.counter+1)));
    return (hit.counterRisk==0?1000000:0)+safety*4096+efficiency;
}

void CoordinateAttacks(std::vector<AttackCandidate> &attacks,RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-fire-order");
    std::map<int,std::vector<size_t>> targets;
    for(size_t i=0;i<attacks.size();++i) {
        auto &attack=attacks[i];
        if(attack.value<=0||!SustainableAttack(attack.army,attack.hit,attack.army->hp)) {attack.value=0;continue;}
        targets[attack.target->id].push_back(i);
    }
    for(auto &entry:targets) {
        auto &order=entry.second;
        // Count only comrades which can survive the completed first-layer
        // breach. A doomed or unusable supporter cannot authorize the opener.
        order.erase(std::remove_if(order.begin(),order.end(),[&](size_t i) {
            auto &attack=attacks[i];
            const int exposure=safety.AttackDamage(attack.source,attack.army,attack.target,attack.hit,true);
            if(exposure<attack.army->hp||safety.Damage(attack.source,attack.army)>=attack.army->hp)return false;
            attack.value=0;return true;
        }),order.end());
        if(order.empty())continue;
        std::stable_sort(order.begin(),order.end(),[&](size_t a,size_t b) {
            const auto &x=attacks[a],&y=attacks[b];
            const int first=AttackInitiative(x.army,x.hit),second=AttackInitiative(y.army,y.hit);
            if(first!=second)return first>second;
            if(x.value!=y.value)return x.value>y.value;
            return std::make_pair(x.source->id,x.source->GetArmyIdx(x.army))<
                   std::make_pair(y.source->id,y.source->GetArmyIdx(y.army));
        });
        CArea *target=attacks[order.front()].target;
        CArmy *defender=target->GetArmy(0);
        long long damage=0;
        std::map<int,int> guardedDamage;
        for(size_t i:order) {
            const auto &attack=attacks[i];
            if(DefenseDeadline(attack.source->country,attack.source->id)>0)
                guardedDamage[attack.source->id]=std::max(guardedDamage[attack.source->id],attack.hit.safeDamage);
            else damage+=attack.hit.safeDamage;
        }
        for(const auto &guard:guardedDamage)damage+=guard.second;
        const bool breach=damage>=defender->hp;
        bool selected=false;
        for(size_t i:order) {
            auto &attack=attacks[i];
            const auto &hit=attack.hit;
            const int gain=DamageValue(defender,hit.damage),loss=DamageValue(attack.army,hit.counterRisk);
            const bool decisive=breach||hit.killChance>=0.90;
            // A future wave is not permission for this wave to trade away its
            // front. Profitable pressure and every safe ranged shot stay active.
            if(selected||(hit.counterRisk>0&&!decisive&&gain*5LL<loss*6LL)) {attack.value=0;continue;}
            const int exposure=safety.AttackDamage(attack.source,attack.army,target,hit,breach);
            if(exposure>=attack.army->hp&&safety.Damage(attack.source,attack.army)<attack.army->hp) {
                attack.value=0;continue;
            }
            attack.value=std::max(1,attack.value-DamageValue(attack.army,std::max(0,exposure-hit.counterRisk))*2);
            if(breach)attack.value+=240;
            selected=true;
        }
    }
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"int IntrinsicAreaValue(CArea *area) {
    if (!area || !area->info.enable) return 0;
    PlanningArea(area->id);WatchPlanningGoals();
    return static_cast<int>(std::min(8000LL,
        std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+
        EconomicAreaValue(area->id)+VictoryAreaValue(area)));
}

bool HasCaptureValue(CArea *area) {
    if (!area || !area->info.enable) return false;
    // Nearby enemies make a transit cell useful, but do not make empty water worth capturing.
    if (!area->info.sea) return true;
    PlanningArea(area->id); WatchPlanningGoals();
    return area->info.areaType == PORT || IntrinsicAreaValue(area) > 0;
}

bool IsCaptureObjective(CCountry *country, CArea *area) {
    if (!country || !area) return false;
    WatchPlanningTransit(area->id, country);
    return area->armyCount == 0 && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyArea(country, area, IsDiplomacyAiControlled(country)) && HasCaptureValue(area);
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
"############], after: r############"int IntrinsicAreaValue(CArea *area) {
    if (!area || !area->info.enable) return 0;
    PlanningArea(area->id);WatchPlanningGoals();
    return static_cast<int>(std::min(8000LL,
        std::max(0,CActionAssist::Instance()->calcAreaValue(area))*2LL+
        std::max(0,area->GetRealTax())*8LL+std::max(0,area->GetIndustry())*14LL+
        EconomicAreaValue(area->id)+VictoryAreaValue(area)));
}

bool HasCaptureValue(CArea *area) {
    if (!area || !area->info.enable) return false;
    // Nearby enemies make a transit cell useful, but do not make empty water worth capturing.
    if (!area->info.sea) return true;
    PlanningArea(area->id); WatchPlanningGoals();
    return area->info.areaType == PORT || IntrinsicAreaValue(area) > 0;
}

bool IsCaptureObjective(CCountry *country, CArea *area) {
    if (!country || !area) return false;
    WatchPlanningTransit(area->id, country);
    return area->armyCount == 0 && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyArea(country, area, IsDiplomacyAiControlled(country)) && HasCaptureValue(area);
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
    if(ForecastPower(area->country,area->id)<=0)return -1;
    CArmy *screen=rangedSafety.FormationScreen(area);
    return screen?area->GetArmyIdx(screen):0;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value, bool reinforcement) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!reinforcement&&!DefenseAllowsDeparture(source,{army})&&
       (!(GarrisonReserved(army)&&GarrisonTransfer(army,target->id))||
        (source->armyCount<=1&&!HigherPriorityDefense(source,target))))return 0;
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
"############], after: r############"int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value, bool reinforcement) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!reinforcement&&!DefenseAllowsDeparture(source,{army})&&
       (!(GarrisonReserved(army)&&GarrisonTransfer(army,target->id))||
        (source->armyCount<=1&&!HigherPriorityDefense(source,target))))return 0;
    const bool exposed=ExpectedEnemyPower(source->country,target->id)>0||
        (source->armyCount==1&&ForecastPower(source->country,source->id)>0);
    if(exposed&&!IsRemote(army)) {
        const int after=rangedSafety.ArrivalDamage(target,army);
        if(after>=army->hp&&after>=rangedSafety.Damage(source,army))return 0;
        if(NeedsRecovery(army)&&after>0&&after>=rangedSafety.Damage(source,army))return 0;
    }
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
    if (IsCaptureObjective(country, target) && army->basicAbilities->canOccupy)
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
"############], after: r############"static int IntrinsicMoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    CCountry *country = source->country;
    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    const int need = DefenseNeed(country, target->id);
    const int screening=IsRemote(army)||need>0?rangedSafety.MoveValue(source,target,army):0;
    int score = -30 - movementCost * 20 - DepartureRisk(source, army) + screening;
    if (IsCaptureObjective(country, target) && army->basicAbilities->canOccupy)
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
    if(!IsRemote(army)&&target->country==country&&threat<=defenders+ownPower) {
        const int sourceThreat=IncomingPower(country,source);
        if(sourceThreat>AreaPower(source)*2LL)score+=180+std::min(400,sourceThreat-threat);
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    rangedSafety.Reset(country, {}, true);
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    const auto occupied=PlanningOccupiedAreas();
    for (int id : occupied) {
        CArea *area = g_Scene.GetArea(id);
        if (area != nullptr && area->info.enable && area->armyCount > 0 && IsEnemy(country, area))
            g_tacticalEnemies.push_back(id);
    }
    BeginOperations(country);
    std::vector<PlannedAttack> attacks;
    std::map<int, long long> focusedDamage;
    std::map<int, int> safePreparation;
    std::map<int, int> counterRisk;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (source == nullptr || source->country != country || !source->info.enable) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (army == nullptr || !army->active || army->movement <= 0 ||
                army->basicAbilities == nullptr || army->IsTransport()) continue;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            for (int targetId : LegalAttackTargets(source, source, index)) {
                CArea *target = g_Scene.GetArea(targetId);
                BattleEstimate estimate = EstimateBattle(source, army, target);
                if (estimate.damage <= 0) continue;
                attacks.push_back({source, target, army, estimate});
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    focusedDamage[targetId] += estimate.damage;
                if (estimate.counter == 0 && estimate.loss == 0 && estimate.damage > 1)
                    safePreparation[targetId] = std::max(safePreparation[targetId], estimate.damage);
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    counterRisk[targetId] = std::max(counterRisk[targetId], estimate.loss);
            }
        }
    }
    for (const auto &attack : attacks) {
        CArmy *defender = attack.target->GetArmy(0);
        const auto &forecast = attack.estimate;
        int score = AttackValue(attack.source, attack.source, attack.army, attack.target, forecast);
        if (focusedDamage[attack.target->id] >= defender->hp && forecast.damage > 1) score += 180;
        if (forecast.counter == 0 && forecast.loss == 0 && forecast.damage > 1)
            score += std::min(240, counterRisk[attack.target->id] * 2);
        else if (forecast.damage < defender->hp && safePreparation[attack.target->id] > 1)
            score -= std::min(180, forecast.loss * 2);
        score -= HoldValue(attack.source, attack.army);
        score += OperationAttackValue(attack.army, attack.target->id);
        score += CampaignTargetBonus(attack.army, attack.target->id);
        score = ConstrainAttackValue(attack.source, attack.army, attack.target, forecast, score);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
    }
}
"############], after: r############"void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    rangedSafety.Reset(country, {}, true);
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    const auto occupied=PlanningOccupiedAreas();
    for (int id : occupied) {
        CArea *area = g_Scene.GetArea(id);
        if (area != nullptr && area->info.enable && area->armyCount > 0 && IsEnemy(country, area))
            g_tacticalEnemies.push_back(id);
    }
    BeginOperations(country);
    std::vector<PlannedAttack> attacks;
    std::map<int, long long> focusedDamage;
    std::map<int, int> safePreparation;
    std::map<int, int> counterRisk;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (source == nullptr || source->country != country || !source->info.enable) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (army == nullptr || !army->active || army->movement <= 0 ||
                army->basicAbilities == nullptr || army->IsTransport()) continue;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            for (int targetId : LegalAttackTargets(source, source, index)) {
                CArea *target = g_Scene.GetArea(targetId);
                BattleEstimate estimate = EstimateBattle(source, army, target);
                if (estimate.damage <= 0) continue;
                attacks.push_back({source, target, army, estimate});
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    focusedDamage[targetId] += estimate.damage;
                if (estimate.counter == 0 && estimate.loss == 0 && estimate.damage > 1)
                    safePreparation[targetId] = std::max(safePreparation[targetId], estimate.damage);
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    counterRisk[targetId] = std::max(counterRisk[targetId], estimate.loss);
            }
        }
    }
    std::vector<AttackCandidate> choices;
    for (const auto &attack : attacks) {
        CArmy *defender = attack.target->GetArmy(0);
        const auto &forecast = attack.estimate;
        int score = AttackValue(attack.source, attack.source, attack.army, attack.target, forecast);
        if (focusedDamage[attack.target->id] >= defender->hp && forecast.damage > 1) score += 180;
        if (forecast.counter == 0 && forecast.loss == 0 && forecast.damage > 1)
            score += std::min(240, counterRisk[attack.target->id] * 2);
        else if (forecast.damage < defender->hp && safePreparation[attack.target->id] > 1)
            score -= std::min(180, forecast.loss * 2);
        score -= HoldValue(attack.source, attack.army);
        score += OperationAttackValue(attack.army, attack.target->id);
        score += CampaignTargetBonus(attack.army, attack.target->id);
        score = ConstrainAttackValue(attack.source, attack.army, attack.target, forecast, score);
        choices.push_back({attack.source,attack.target,attack.army,forecast,score});
    }
    CoordinateAttacks(choices,rangedSafety);
    for(const auto &attack:choices)g_tacticalAttacks[attack.army].emplace_back(attack.target->id,attack.value);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.h", before: &[r############"};
CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
"############], after: r############"};
class RangedSafety;
RangedSafety &BeginSafetyPlanning(CCountry *country);
struct AttackCandidate {
    CArea *source, *target;
    CArmy *army;
    CombatForecast hit;
    int value;
};
bool SustainableAttack(CArmy *army, const CombatForecast &hit, int health);
int AttackInitiative(CArmy *army, const CombatForecast &hit);
void CoordinateAttacks(std::vector<AttackCandidate> &attacks, RangedSafety &safety);
CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"void LogRemainingMovement(CCountry *country) {
    using namespace AIStrategy;
    int remaining=0,inactive=0,details=0;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||area->country!=country||!area->info.enable)continue;
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||!army->basicAbilities||army->hp<=0||army->movement<=0)continue;
            ++remaining;
            if(!army->active){++inactive;continue;}
            if(details>=16)continue;
            ++details;
            const bool locked=IsConquestScenarioArmyMovementBlocked(army,id);
            const bool recovery=NeedsRecovery(army);
            const int routes=locked?0:static_cast<int>(PlanningReachableMoves(id,index).size());
            int destination=-1,bonus=0;
            const bool assigned=OperationMove(army,destination,bonus);
            WriteNativeLog("AI","remaining movement country=%s round=%d area=%d slot=%d hp=%d maxHp=%d ap=%d locked=%d recovery=%d replenishment=%d reserved=%d departure=%d routes=%d assigned=%d destination=%d",
                country->name,g_GameManager.currentTurnNumMinusOne+1,id,index,army->hp,army->GetMaxStrength(),army->movement,
                locked,recovery,GetAreaRestReplenishment(area,army),GarrisonReserved(army),DefenseAllowsDeparture(area,{army}),
                routes,assigned,destination);
        }
    }
    if(remaining>0)WriteNativeLog("AI","remaining movement summary country=%s round=%d total=%d inactive=%d details=%d reason=no_legal_positive_action",
        country->name,g_GameManager.currentTurnNumMinusOne+1,remaining,inactive,details);
}

struct PreparedMove { int target=-1,value=0; };
PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
    auto compute=[&](bool *reusable) {
        PreparedMove result;
        auto consider=[&](int step,int bonus) {
            if(step<0)return;
            const auto &moves=AIStrategy::PlanningReachableMoves(source->id,index);
            const auto route=std::lower_bound(moves.begin(),moves.end(),std::make_pair(step,0));
            if(route==moves.end()||route->first!=step||route->second<=0)return;
            CArea *target=g_Scene.GetArea(step);
            if(reusable&&AIStrategy::DefenseNeed(source->country,step)>0)*reusable=false;
            const int score=AIStrategy::MoveValue(source,target,army,route->second)+bonus;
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
                    const int damage=safety.ArrivalDamage(target,army);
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
            CArmy *screen=safety.FormationScreen(source);
            if(screen) {
                if(ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            }
            int least=screen?safety.Damage(source,army,screen):before;
            int destination=-1;
            // Arrival screening uses existing residents and is executed before
            // the next local order; never assume a not-yet-arrived escort.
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
                    const int after=safety.ArrivalDamage(target,army);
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

struct PreparedCapture { int target=-1,cost=0,value=0,priority=0; };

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
    struct Candidate { int target,cost,value,pressure,priority; };
    std::vector<Candidate> candidates;
    for(const auto &move:PlanningReachableMoves(source->id,index)) {
        CArea *target=PlanningArea(move.first);
        if(!IsCaptureObjective(source->country,target))continue;
        const int objective=AreaObjectiveValue(source->country,target);
        const int income=static_cast<int>(std::min(500LL,(std::max(0,target->GetRealTax())*2LL+
            std::max(0,target->GetIndustry())*3LL)*3));
        // A real capture competes with immediate damage before either spends
        // this army's movement. Multi-edge costs come from runtime reachability.
        const int value=240+objective*2+income-move.second*20-HoldValue(source,army);
        if(value>0)candidates.push_back({move.first,move.second,value,ExpectedEnemyPower(source->country,move.first),StrategicSiteValue(target)});
    }
    std::stable_sort(candidates.begin(),candidates.end(),[](const Candidate &a,const Candidate &b) {
        if(a.priority!=b.priority)return a.priority>b.priority;
        return a.value!=b.value?a.value>b.value:std::tie(a.cost,a.target)<std::tie(b.cost,b.target);
    });
    int forecasts=0;
    for(const auto &candidate:candidates) {
        if(cached.result.target>=0&&candidate.priority<cached.result.priority)break;
        int value=candidate.value;
        if(candidate.pressure>0||opensThreat) {
            if(forecasts>=8)continue;
            ++forecasts;
            CArea *target=PlanningArea(candidate.target);
            const int damage=safety.Damage(target,army,army);
            if((IsHighValue(army)&&damage>=army->hp)||
               (IsRemote(army)&&damage>0&&damage>=safety.Damage(source,army)))continue;
            value-=CombatDamageValue(army,damage);
        }
        if(value>0&&(cached.result.target<0||candidate.priority>cached.result.priority||value>cached.result.value)) {
            cached.result.target=candidate.target;cached.result.cost=candidate.cost;cached.result.value=value;
            cached.result.priority=candidate.priority;
        }
    }
    return cached.result;
}
"############], after: r############"void LogRemainingMovement(CCountry *country) {
    using namespace AIStrategy;
    int remaining=0,inactive=0,details=0;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||area->country!=country||!area->info.enable)continue;
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||!army->basicAbilities||army->hp<=0||army->movement<=0)continue;
            ++remaining;
            if(!army->active){++inactive;continue;}
            if(details>=16)continue;
            ++details;
            const bool locked=IsConquestScenarioArmyMovementBlocked(army,id);
            const bool recovery=NeedsRecovery(army);
            const int routes=locked?0:static_cast<int>(PlanningReachableMoves(id,index).size());
            int destination=-1,bonus=0;
            const bool assigned=OperationMove(army,destination,bonus);
            WriteNativeLog("AI","remaining movement country=%s round=%d area=%d slot=%d hp=%d maxHp=%d ap=%d locked=%d recovery=%d replenishment=%d reserved=%d departure=%d routes=%d assigned=%d destination=%d",
                country->name,g_GameManager.currentTurnNumMinusOne+1,id,index,army->hp,army->GetMaxStrength(),army->movement,
                locked,recovery,GetAreaRestReplenishment(area,army),GarrisonReserved(army),DefenseAllowsDeparture(area,{army}),
                routes,assigned,destination);
        }
    }
    if(remaining>0)WriteNativeLog("AI","remaining movement summary country=%s round=%d total=%d inactive=%d details=%d reason=no_legal_positive_action",
        country->name,g_GameManager.currentTurnNumMinusOne+1,remaining,inactive,details);
}

struct PreparedMove { int target=-1,value=0; };
PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
    auto compute=[&](bool *reusable) {
        PreparedMove result;
        auto consider=[&](int step,int bonus) {
            if(step<0)return;
            const auto &moves=AIStrategy::PlanningReachableMoves(source->id,index);
            const auto route=std::lower_bound(moves.begin(),moves.end(),std::make_pair(step,0));
            if(route==moves.end()||route->first!=step||route->second<=0)return;
            CArea *target=g_Scene.GetArea(step);
            if(reusable&&AIStrategy::DefenseNeed(source->country,step)>0)*reusable=false;
            const int score=AIStrategy::MoveValue(source,target,army,route->second)+bonus;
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
                    const int damage=safety.ArrivalDamage(target,army);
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
            CArmy *screen=safety.FormationScreen(source);
            if(screen) {
                if(ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            }
            int least=screen?safety.Damage(source,army,screen):before;
            int destination=-1;
            // Arrival screening uses existing residents and is executed before
            // the next local order; never assume a not-yet-arrived escort.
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
                    const int after=safety.ArrivalDamage(target,army);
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

struct PreparedCapture { int target=-1,cost=0,value=0,priority=0; };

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
    struct Candidate { int target,cost,value,pressure,priority; };
    std::vector<Candidate> candidates;
    for(const auto &move:PlanningReachableMoves(source->id,index)) {
        CArea *target=PlanningArea(move.first);
        if(!IsCaptureObjective(source->country,target))continue;
        const int objective=AreaObjectiveValue(source->country,target);
        const int income=static_cast<int>(std::min(500LL,(std::max(0,target->GetRealTax())*2LL+
            std::max(0,target->GetIndustry())*3LL)*3));
        // A real capture competes with immediate damage before either spends
        // this army's movement. Multi-edge costs come from runtime reachability.
        const int value=240+objective*2+income-move.second*20-HoldValue(source,army);
        if(value>0)candidates.push_back({move.first,move.second,value,ExpectedEnemyPower(source->country,move.first),StrategicSiteValue(target)});
    }
    std::stable_sort(candidates.begin(),candidates.end(),[](const Candidate &a,const Candidate &b) {
        if(a.priority!=b.priority)return a.priority>b.priority;
        return a.value!=b.value?a.value>b.value:std::tie(a.cost,a.target)<std::tie(b.cost,b.target);
    });
    int forecasts=0;
    for(const auto &candidate:candidates) {
        if(cached.result.target>=0&&candidate.priority<cached.result.priority)break;
        int value=candidate.value;
        if(candidate.pressure>0||opensThreat) {
            if(forecasts>=8)continue;
            ++forecasts;
            CArea *target=PlanningArea(candidate.target);
            const int damage=safety.ArrivalDamage(target,army);
            if((damage>=army->hp&&damage>=safety.Damage(source,army))||
               (IsRemote(army)&&damage>0&&damage>=safety.Damage(source,army)))continue;
            value-=CombatDamageValue(army,damage);
        }
        if(value>0&&(cached.result.target<0||candidate.priority>cached.result.priority||value>cached.result.value)) {
            cached.result.target=candidate.target;cached.result.cost=candidate.cost;cached.result.value=value;
            cached.result.priority=candidate.priority;
        }
    }
    return cached.result;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"bool ChooseImmediateAssault(CCountry *country,ActionNode &action,AIStrategy::RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-assault");
    using namespace AIStrategy;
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
            if(capture.value>0&&ConstrainMoveValue(source,g_Scene.GetArea(capture.target),army,capture.value)>0) {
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
    // The operation roster owns defense reservations. A second, independent
    // power quota here double-counted scarce relief and vetoed viable captures.
    int best=0;
    int capturePriority=-1;
    int captureUnitValue=INT_MAX;
    for(const auto &capture:captures) {
        long long score=capture.move.value;
        const int unitValue=UnitStrategicValue(capture.army);
        if(score<=0||capture.move.priority<capturePriority||
           (capture.move.priority==capturePriority&&(score<best||(score==best&&unitValue>=captureUnitValue))))continue;
        capturePriority=capture.move.priority;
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
           (remaining<captureOpportunity->second.cost||mayAdvance||retreats)) {
            // Do not spend the only arrival movement on ordinary combat while
            // a more valuable empty site is executable by this same unit.
            if(captureOpportunity->second.priority>0&&
               !(guaranteed&&mayAdvance&&StrategicSiteValue(target)>=captureOpportunity->second.priority)&&
               !(guaranteed&&CapturedThreatRelief(country,target->id)>0))continue;
            score-=captureOpportunity->second.value;
        }
        if(IsRemote(army)) {
            CArmy *eliminated=reliable&&CanGuaranteeKill(army,source,defender,target)?defender:nullptr;
            auto screen=safety.BestScreen(source,army,eliminated);
            const int before=safety.Damage(source,army),after=safety.Damage(source,army,screen?screen:army,nullptr,eliminated);
            if(after>before&&after*4>=army->hp)continue;
            score-=safety.Risk(source,army,screen?screen:army,nullptr,eliminated)*3LL;
        }
        if(capturePriority>0&&!(guaranteed&&mayAdvance&&StrategicSiteValue(target)>=capturePriority)&&
           !(guaranteed&&CapturedThreatRelief(country,target->id)>0))continue;
        if(GarrisonReserved(army)&&(!GarrisonTransfer(army,source->id)||
           ((mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&
            !(guaranteed&&DefenseAllowsDeparture(source,{army},target->id)))))continue;
        if(score<=best)continue;
        best=static_cast<int>(std::min(1000000LL,score));
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::ATTACK_NODE;
        action.startAreaId=source->id;action.targetAreaId=target->id;action.armyIndex=attack.index;action.x1888=0;
    }
    return best>0;
}
"############], after: r############"bool ChooseImmediateAssault(CCountry *country,ActionNode &action,AIStrategy::RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-assault");
    using namespace AIStrategy;
    if(ChooseRecoveryAction(country,safety,action))return true;
    if(ChooseRangedSafetyAction(country,safety,action))return true;
    struct Attack { CArea *source,*target; CArmy *army; int index; CombatForecast hit; };
    std::vector<Attack> attacks;
    struct Capture { CArea *source; CArmy *army; int index; PreparedCapture move; };
    std::vector<Capture> captures;
    std::map<CArmy *,PreparedCapture> captureOpportunities;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||!army->basicAbilities||army->hp<=0||!army->active||army->movement<=0||army->IsTransport()||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const auto capture=BestImmediateCapture(source,army,index,safety);
            if(capture.value>0&&ConstrainMoveValue(source,g_Scene.GetArea(capture.target),army,capture.value)>0) {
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
                if(!SustainableAttack(army,hit,army->hp))continue;
                if(CombatDamageValue(defender,hit.damage)*5<CombatDamageValue(army,hit.counter)*3)continue;
                attacks.push_back({source,target,army,index,hit});
            }
        }
    }
    if(attacks.empty()&&captures.empty())return false;
    // The operation roster owns defense reservations. A second, independent
    // power quota here double-counted scarce relief and vetoed viable captures.
    int best=0;
    int capturePriority=-1;
    int captureUnitValue=INT_MAX;
    for(const auto &capture:captures) {
        long long score=capture.move.value;
        const int unitValue=UnitStrategicValue(capture.army);
        if(score<=0||capture.move.priority<capturePriority||
           (capture.move.priority==capturePriority&&(score<best||(score==best&&unitValue>=captureUnitValue))))continue;
        capturePriority=capture.move.priority;
        best=static_cast<int>(std::min(1000000LL,score));captureUnitValue=unitValue;
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::MOVE_NODE;
        action.startAreaId=capture.source->id;action.targetAreaId=capture.move.target;
        action.armyIndex=capture.index;action.x1888=0;
    }
    std::vector<AttackCandidate> choices;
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
        score+=CampaignTargetBonus(army,target->id);
        if(hit.counter==0&&hit.damage>1)score+=240;
        if(leavingRisk>0&&(mayAdvance||retreats)&&(!reliable||EnemyPowerAfterCapture(country,source->id,target->id)>0))
            score-=static_cast<long long>(safety.DepartureValue(source,army)*(retreats?1.0:hit.killChance));
        const int remaining=CombatMovementAfterAttack(army,target,army->movement,false,true);
        const auto captureOpportunity=captureOpportunities.find(army);
        if(captureOpportunity!=captureOpportunities.end()&&
           (remaining<captureOpportunity->second.cost||mayAdvance||retreats)) {
            // Do not spend the only arrival movement on ordinary combat while
            // a more valuable empty site is executable by this same unit.
            if(captureOpportunity->second.priority>0&&
               !(guaranteed&&mayAdvance&&StrategicSiteValue(target)>=captureOpportunity->second.priority)&&
               !(guaranteed&&CapturedThreatRelief(country,target->id)>0))continue;
            score-=captureOpportunity->second.value;
        }
        if(IsRemote(army)) {
            CArmy *eliminated=reliable&&CanGuaranteeKill(army,source,defender,target)?defender:nullptr;
            auto screen=safety.BestScreen(source,army,eliminated);
            const int before=safety.Damage(source,army),after=safety.Damage(source,army,screen?screen:army,nullptr,eliminated);
            if(after>before&&after*4>=army->hp)continue;
            score-=safety.Risk(source,army,screen?screen:army,nullptr,eliminated)*3LL;
        }
        if(capturePriority>0&&!(guaranteed&&mayAdvance&&StrategicSiteValue(target)>=capturePriority)&&
           !(guaranteed&&CapturedThreatRelief(country,target->id)>0))continue;
        if(GarrisonReserved(army)&&(!GarrisonTransfer(army,source->id)||
           ((mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&
            !(guaranteed&&DefenseAllowsDeparture(source,{army},target->id)))))continue;
        choices.push_back({source,target,army,hit,static_cast<int>(std::max(0LL,std::min(1000000LL,score)))});
    }
    CoordinateAttacks(choices,safety);
    for(const auto &attack:choices) {
        if(attack.value<=best)continue;
        best=attack.value;
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::ATTACK_NODE;
        action.startAreaId=attack.source->id;action.targetAreaId=attack.target->id;
        action.armyIndex=attack.source->GetArmyIdx(attack.army);action.x1888=0;
    }
    return best>0;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"struct ActionNode *CActionAI::setCpuDriverbyId(int countryIndex, int CGameManagerx38) {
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
        AIStrategy::RangedSafety screening;screening.Reset(curCountry,{},true);
        {
            for(int id:curCountry->areaIdList) {
                CArea *area=g_Scene.GetArea(id);
                if(!area||!area->info.enable||area->country!=curCountry||area->armyCount<2||
                   AIStrategy::ForecastPower(curCountry,id)<=0)continue;
                CArmy *screen=screening.FormationScreen(area);
                const int index=screen?area->GetArmyIdx(screen):-1;
                if(index<=0)continue;
                auto &formation=CActionAssist::Instance()->actionNode;
                formation={};formation.cardId=INVALID_CARD;formation.actionType=ActionNode::MOVE_FRONT_NODE;
                formation.startAreaId=formation.targetAreaId=id;formation.armyIndex=index;
                this->action=true;
                return &formation;
            }
        }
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
        if(ChooseImmediateAssault(curCountry,assault,screening)) {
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
        LogRemainingMovement(curCountry);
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
        auto &screening=AIStrategy::BeginSafetyPlanning(curCountry);
        AIStrategy::BeginCampaign(curCountry);
        {
            for(int id:curCountry->areaIdList) {
                CArea *area=g_Scene.GetArea(id);
                if(!area||!area->info.enable||area->country!=curCountry||area->armyCount<2||
                   AIStrategy::ForecastPower(curCountry,id)<=0)continue;
                CArmy *screen=screening.FormationScreen(area);
                const int index=screen?area->GetArmyIdx(screen):-1;
                if(index<=0)continue;
                auto &formation=CActionAssist::Instance()->actionNode;
                formation={};formation.cardId=INVALID_CARD;formation.actionType=ActionNode::MOVE_FRONT_NODE;
                formation.startAreaId=formation.targetAreaId=id;formation.armyIndex=index;
                this->action=true;
                return &formation;
            }
        }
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
        if(ChooseImmediateAssault(curCountry,assault,screening)) {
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
        LogRemainingMovement(curCountry);
        SimulationAuditLocalTurn(curCountry);
        return nullptr;
    }
}
"############ },
];
