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
    // Strategic value rewards taking the site; it is not additional enemy
    // strength. Do not stockpile extra armies simply because a city is valuable.
    if(concentrate)plan.required=std::max(plan.required,Strength(objective)*5/4+
        std::min(Strength(objective)/2,FutureEnemyPower(country,target)/3));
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"int CampaignTargetBonus(CArmy *army,int target) {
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
"############], after: r############"int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return 0;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(a==p->second.assignments.end()||a->second.target!=target)return 0;
    CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(target);
    if(!source||!objective)return 0;
    if(objective->armyCount>0) {
        CArmy *defender=objective->GetArmy(0);
        const auto hit=ForecastCombat(source,source,army,objective,defender,army->hp,defender->hp);
        if(!SustainableAttack(army,hit,army->hp))return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counter>0&&hit.killChance<0.90&&
           UnitStrategicValue(defender)*static_cast<long long>(hit.damage)*army->GetMaxStrength()<
           UnitStrategicValue(army)*static_cast<long long>(hit.counter)*defender->GetMaxStrength())return 0;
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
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
"############], after: r############"void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
    const bool retain=reuse&&visibility.empty()&&reusePlanning&&country==owner&&damageEpoch==PlanningEpoch();
    reusePlanning = reuse && visibility.empty();
    country = owner; visible = visibility; built = false;
    contacts.clear(); vacatedContacts.clear();
    if(!retain)damageCache.clear();
    damageEpoch=PlanningEpoch();
    ++snapshot;
    if(reusePlanning){positions.clear();return;}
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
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

int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    return ForecastDamage(position,remote,front,departing,eliminated,arriving,
                          remote?remote->hp:0,nullptr,-1);
}
"############], after: r############"void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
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

CArea *RangedSafety::SourceOf(CArmy *army) {
    if(!army)return nullptr;
    if(reusePlanning)return PlanningArea(PlanningArmyArea(army));
    const auto found=positions.find(army);
    return found==positions.end()?nullptr:found->second;
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        if (!contacts.count(area)) for (const auto &entry : EnemyContacts(area))
            if(!entry.moveOnly)contacts[area].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    CArea *source = SourceOf(departing);
    if (source && source->id != area && source->armyCount == 1 &&
        !source->armyDrafting && !source->armyMovingIn && !source->armyMovingToFront) {
        CArea *vacated = source;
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

int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    return ForecastDamage(position,remote,front,departing,eliminated,arriving,
                          remote?remote->hp:0,nullptr,-1);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"int RangedSafety::ForecastDamage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing,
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
"############], after: r############"int RangedSafety::ForecastDamage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing,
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
    CArea *origin=SourceOf(moving?moving:departing);
    const bool opensRoute=origin&&origin!=position&&origin->armyCount==1;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"int RangedSafety::AttackDamage(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit,bool coordinatedBreach) {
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

CArmy *RangedSafety::BestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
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
"############], after: r############"int RangedSafety::AttackDamage(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit,bool coordinatedBreach) {
    const int health=std::max(0,army->hp-hit.counter);
    if(health==0)return army->hp;
    CArmy *defender=target->GetArmy(0);
    const bool removed=coordinatedBreach||CanGuaranteeKill(army,source,defender,target);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
        std::max(1,defender->hp-hit.damage)+CombatRecovery(defender));
    CArmy *screen=BestScreen(source,army,removed?defender:nullptr);
    int damage=ForecastDamage(source,army,screen?screen:army,nullptr,removed?defender:nullptr,
                              nullptr,health,defender,enemyHealth);
    const auto ability=army->basicAbilities;
    if(target->armyCount==1&&hit.killChance>0&&ability->canOccupy&&!ability->UsesAirstrikeAttack()&&
       ability->stackSplashFalloff<=0&&source->info.sea==target->info.sea) {
        // Evaluate the capture branch with the actual survivor, never with the
        // defeated enemy stack as a shield or the attacker's pre-combat health.
        const int capture=ForecastDamage(target,army,army,nullptr,defender,army,health,nullptr,-1);
        const double probability=std::max(0.0,std::min(1.0,hit.killChance));
        damage=static_cast<int>(damage*(1.0-probability)+capture*probability);
    }
    return static_cast<int>(std::min<long long>(army->hp,hit.counter+static_cast<long long>(damage)));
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

CArmy *RangedSafety::BestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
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
"############], after: r############"int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI establishes the final formation before yielding the country turn;
    // outgoing attacks still take their own immediate counterattack normally.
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r############"private:
    int ForecastDamage(CArea *position, CArmy *army, CArmy *front, CArmy *departing,
"############], after: r############"private:
    CArea *SourceOf(CArmy *army);
    int ForecastDamage(CArea *position, CArmy *army, CArmy *front, CArmy *departing,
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

bool CanAffordCardWithReserve(CCountry *country, CardDef *card, bool emergency, CardDef *followup) {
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
    if (followup) {
        const int extraMoney = std::max(0, country->GetCardPrice(followup));
        const int extraIndustry = std::max(0, country->GetCardIndustry(followup));
        if (extraMoney > country->money - price || extraIndustry > country->industry - industry) return false;
        price += extraMoney; industry += extraIndustry;
        std::map<std::string,long long> amounts;
        for (CardDef *purchase : {card, followup})
            for (const auto &cost : GameplayCardResourceCosts(country, purchase, -1)) {
                amounts[cost.resource] += std::max(0, cost.amount);
                if (amounts[cost.resource] > 0 && (!cost.enabled || amounts[cost.resource] > cost.stock)) return false;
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

bool CanAffordCardWithReserve(CCountry *country, CardDef *card, bool emergency, CardDef *followup) {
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
    if (followup) {
        const int extraMoney = std::max(0, country->GetCardPrice(followup));
        const int extraIndustry = std::max(0, country->GetCardIndustry(followup));
        if (extraMoney > country->money - price || extraIndustry > country->industry - industry) return false;
        price += extraMoney; industry += extraIndustry;
        std::map<std::string,long long> amounts;
        for (CardDef *purchase : {card, followup})
            for (const auto &cost : GameplayCardResourceCosts(country, purchase, -1)) {
                amounts[cost.resource] += std::max(0, cost.amount);
                if (amounts[cost.resource] > 0 && (!cost.enabled || amounts[cost.resource] > cost.stock)) return false;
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
    // CoordinateAttacks compares incremental exposure after ordering the volley.
    // Searching every escape route here both duplicates that work and suppresses
    // useful artillery fire merely because a safer tile exists somewhere.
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"bool SustainableAttack(CArmy *army,const CombatForecast &hit,int health) {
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
"############], after: r############"bool SustainableAttack(CArmy *army,const CombatForecast &hit,int health) {
    if(hit.damage<=0||health<=0||hit.counter>=health)return false;
    if(hit.counterRisk==0)return true;
    // Expected direct losses and kill probability govern the exchange; a rare
    // maximum counter-roll must not forbid every healthy assault.
    const bool valuable=IsHighValue(army)||IsRemote(army);
    return hit.deathChance<=(valuable?0.25:0.40);
}

int AttackInitiative(CArmy *army,const CombatForecast &hit) {
    const int safety=static_cast<int>(std::max(0LL,1024-hit.counterRisk*1024LL/std::max(1,army->hp)));
    const int efficiency=static_cast<int>(std::min(4095LL,hit.damage*1024LL/std::max(1,hit.counter+1)));
    return (hit.counterRisk==0?1000000:0)+safety*4096+efficiency;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"void CoordinateAttacks(std::vector<AttackCandidate> &attacks,RangedSafety &safety) {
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
"############], after: r############"void CoordinateAttacks(std::vector<AttackCandidate> &attacks,RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-fire-order");
    std::map<int,std::vector<size_t>> targets;
    for(size_t i=0;i<attacks.size();++i) {
        auto &attack=attacks[i];
        if(attack.value<=0||!SustainableAttack(attack.army,attack.hit,attack.army->hp)) {attack.value=0;continue;}
        targets[attack.target->id].push_back(i);
    }
    for(auto &entry:targets) {
        auto &order=entry.second;
        // All candidates have a legal shot now. Enemy next-turn responses are
        // alternatives, not simultaneous prerequisites for this turn's volley.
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
                guardedDamage[attack.source->id]=std::max(guardedDamage[attack.source->id],attack.hit.damage);
            else damage+=attack.hit.damage;
        }
        for(const auto &guard:guardedDamage)damage+=guard.second;
        const bool breach=damage>=defender->hp;
        bool selected=false;
        for(size_t i:order) {
            auto &attack=attacks[i];
            const auto &hit=attack.hit;
            const int gain=DamageValue(defender,hit.damage),loss=DamageValue(attack.army,hit.counter);
            const bool decisive=breach||hit.killChance>=0.90;
            if(selected||(hit.counter>0&&!decisive&&gain*5LL<loss*4LL)) {attack.value=0;continue;}
            const int exposure=safety.AttackDamage(attack.source,attack.army,target,hit,false);
            const int added=std::max(0,exposure-hit.counter-safety.Damage(attack.source,attack.army));
            const int risk=DamageValue(attack.army,added);
            if(exposure>=attack.army->hp&&!decisive&&gain<=loss+risk) {
                attack.value=0;continue;
            }
            attack.value=std::max(1,attack.value-std::min(attack.value/2,risk));
            if(breach)attack.value+=240;
            selected=true;
        }
    }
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

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value, bool reinforcement) {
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
        const int after=rangedSafety.ArrivalDamage(target,army);
        const int added=std::max(0,after-before);
        const int risk=DamageValue(army,added);
        if(NeedsRecovery(army)&&after>0&&after>=before)return 0;
        // Refuse an unprofitable fatal advance, not every contested firing site.
        // Existing move/operation scores already include force balance and gain.
        if(after>=army->hp&&added>0&&value<=risk)return 0;
        value-=std::min(value/2,risk);
    }
    return value;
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
    for (int id : occupied) {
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
            // Only existing residents can screen at turn end; never assume a
            // not-yet-arrived escort.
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
            const int added=std::max(0,damage-safety.Damage(source,army));
            const int risk=CombatDamageValue(army,added);
            if(damage>=army->hp&&added>0&&value<=risk)continue;
            value-=risk;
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
"############], after: r############"bool ChooseImmediateAssault(CCountry *country,ActionNode &action,AIStrategy::RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-assault");
    using namespace AIStrategy;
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
        // Shared volley selection accounts for exposure once, after direct
        // exchanges are ranked, rather than charging all current danger again.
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
        // Attacks move their own actor to the front. Restore defensive screens
        // at the existing end-of-actions stage instead of undoing each shot.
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

        if(ChooseRecoveryAction(curCountry,screening,CActionAssist::Instance()->actionNode)||ChooseRangedSafetyAction(curCountry,screening,CActionAssist::Instance()->actionNode)) {
            this->action=true;
            return &CActionAssist::Instance()->actionNode;
        }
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
    SourcePatch { path: "app/src/main/cpp/code/basicElements/CCountry.cpp", before: &[r############"            bool NeedBattleAnimation = false;
            if (g_GameSettings.battleAnimation) {
                if (StartArea->country == nullptr || StartArea->country->ai) {
"############], after: r############"            bool NeedBattleAnimation = false;
            if (g_GameSettings.battleAnimation && !g_GameManager.SkipMode && !SimulationIsActive()) {
                if (StartArea->country == nullptr || StartArea->country->ai) {
"############ },
];
