use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"    if (source >= 0) AssignArmyObjective(army, source, 2);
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
"######],
        after: r######"    if (source >= 0) AssignArmyObjective(army, source, 2);
    const auto id = PlanningArmyIdentity(army); return id ? *id : std::string{};
}
bool Hostile(CCountry *country, CArea *area) {
    return area && area->country && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country));
}
Road &Routes(CArmy *army) {
    const int source = PlanningArmyArea(army);
    const int budget=army->basicAbilities?static_cast<int>(std::min(1000000LL,std::max(0,army->basicAbilities->movement)*2LL)):0;
    auto found=roads.find(army);
    if(found==roads.end()) {
        if(roads.size()>=4096) {
            auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
            EraseRoad(oldest);
        }
        found=roads.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &road = found->second;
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
    WatchPlanningArmyMovement(source,g_Scene.GetArea(source)->GetArmyIdx(army));
    const auto ability = army->basicAbilities;
    const bool navy=army->IsNavy(),transport=army->IsTransport(),carrier=army->HasCard(CARRIER);
    const bool sailor=ability->CanSailWithoutTransport(),aiControlled=IsDiplomacyAiControlled(owner);
    int unitPower=0;
    bool unitPowerReady=false;
    std::vector<int> enemyStrength;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"        int spent,time,current;std::tie(spent,time,current)=queue.top();queue.pop();
        if (nodes[current].time != time||nodes[current].cost!=spent) continue;
        if(spent>=budget)continue;
        CArea *from = g_Scene.GetArea(current); WatchPlanningTransit(current, owner);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || (!to->country && !to->info.sea)) continue;
            if (to->country != owner && !Hostile(owner,to) && !(to->info.sea && to->armyCount==0)&&
                !CanStageOnAlliedArea(g_Scene.GetArea(source),to,army)) continue;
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
"######],
        after: r######"        int spent,time,current;std::tie(spent,time,current)=queue.top();queue.pop();
        if (nodes[current].time != time||nodes[current].cost!=spent) continue;
        if(spent>=budget)continue;
        CArea *from = g_Scene.GetArea(current); WatchPlanningTransit(current, owner);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || (!to->country && !to->info.sea)) continue;
            if (to->country != owner && !Hostile(owner,to) && !(to->info.sea && to->armyCount==0)&&
                !CanStageOnAlliedArea(g_Scene.GetArea(source),to,army)) continue;
            if (navy && !to->info.sea) continue;
            if (!navy && to->info.sea && !carrier && !transport && !sailor) continue;
            int speed = NextTurnMovement(army,from);
            if (!from->info.sea && to->info.sea) speed = std::min(speed,NextTurnMovement(army,to));
            const int cost = GetArmyTransitionMovementCost(army,current,next);
            if (speed <= 0 || cost <= 0 || cost > speed) continue;
            if(spent+cost>budget)continue;
            // Capacity blocks this entrance; depleted movement only delays it
            // until next turn and must not erase a long campaign's route.
            if(current==source&&to->country==owner&&!PlanningCanContainArmy(to,army))continue;
            int available = (100-time%100)*speed/100;
            if (current == source && time == 0) available = std::min(available,army->movement);
            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                PlanningArea(next);
                if (!CanCountryInitiateAttack(owner,to->country,aiControlled)) continue;
                if(!unitPowerReady){unitPower=ArmyPower(army);unitPowerReady=true;}
                if(enemyStrength.empty())enemyStrength.assign(nodes.size(),-1);
                int &strength=enemyStrength[next];
                if(strength<0)strength=Strength(to);
                const int fighting = std::max(1,(strength+unitPower-1)/std::max(1,unitPower));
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)*6>4194304))flows.erase(flows.begin());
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
"######],
        after: r######"        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)*6>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=FrontUnreachable;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();
        board.dependency.Valid();
        flow.distance.assign(count,std::array<FrontLabel,2>{{{far,-1},{far,-1}}});
        flow.next.assign(count,std::array<int,2>{{-1,-1}});
        const bool aiControlled=IsDiplomacyAiControlled(owner);
        std::vector<signed char> transitCache(count,-1),alliedCache(count,-1);
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area)->bool {
            auto &cached=transitCache[area->id];
            if(cached>=0)return cached!=0;
            cached=supports(area)&&(area->country==owner||
                (!area->info.sea&&AreDiplomaticAllies(owner,area->country)&&IsFriendly(owner,area))||
                (area->armyCount==0&&(area->info.sea||
                 (ability->canOccupy&&!IsFriendly(owner,area)&&
                  CanCountryOccupyArea(owner,area,aiControlled)))));
            return cached!=0;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"                   (objective->country||objective->info.sea||AreaObjectiveValue(owner,objective)>=500))
                    seed(enemy,biasOf(objective),enemy);
                continue;
            }
            if(!objective->info.enable||!IsEnemy(owner,objective))continue;
            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(area->country!=owner&&AreDiplomaticAllies(owner,area->country)&&
                   (area->armyCount>0||(!ability->canOccupy&&
                    !CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner)))))return;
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
"######],
        after: r######"                   (objective->country||objective->info.sea||AreaObjectiveValue(owner,objective)>=500))
                    seed(enemy,biasOf(objective),enemy);
                continue;
            }
            if(!objective->info.enable||!IsEnemy(owner,objective))continue;
            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(area->country!=owner&&AreDiplomaticAllies(owner,area->country)&&
                   (area->armyCount>0||(!ability->canOccupy&&
                    !CanCountryOccupyArea(owner,area,aiControlled))))return;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"                    }
                }
            } else for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,enemy))firingSite(id);
        }
        while(!pending.empty()) {
            int distance,id,objective;std::tie(distance,id,objective)=pending.top();pending.pop();
            const FrontLabel label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            CArea *position=g_Scene.GetArea(id);
            const bool alliedTransit=!position->info.sea&&position->country!=owner&&
                AreDiplomaticAllies(owner,position->country)&&IsFriendly(owner,position);
            if(!alliedTransit&&!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,id);
                const int edgeSpeed=area->info.sea?seaSpeed:g_Scene.GetArea(id)->info.sea?std::min(speed,seaSpeed):speed;
                if(cost<=0||edgeSpeed<=0||cost>edgeSpeed)continue;
                const int elapsed=static_cast<int>((cost*100LL+edgeSpeed-1)/edgeSpeed);
                if(distance>far-elapsed)continue;
"######],
        after: r######"                    }
                }
            } else for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,enemy))firingSite(id);
        }
        while(!pending.empty()) {
            int distance,id,objective;std::tie(distance,id,objective)=pending.top();pending.pop();
            const FrontLabel label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            CArea *position=g_Scene.GetArea(id);
            auto &alliedTransit=alliedCache[id];
            if(alliedTransit<0)alliedTransit=!position->info.sea&&position->country!=owner&&
                AreDiplomaticAllies(owner,position->country)&&IsFriendly(owner,position);
            if(!alliedTransit&&!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,id);
                const int edgeSpeed=area->info.sea?seaSpeed:g_Scene.GetArea(id)->info.sea?std::min(speed,seaSpeed):speed;
                if(cost<=0||edgeSpeed<=0||cost>edgeSpeed)continue;
                const int elapsed=static_cast<int>((cost*100LL+edgeSpeed-1)/edgeSpeed);
                if(distance>far-elapsed)continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    else oldestBattle=&battle;
    newestBattle=&battle;
}

void ResetBattleCache() {
    for(size_t i=0;i<battleCount;++i)battleEntries[i].dependency.Clear();
    battleIndex.fill(0);battleCount=0;oldestBattle=newestBattle=nullptr;
}

CachedBattle &ReadBattleCache(const BattleKey &key) {
    const size_t hash=BattleKeyHash{}(key),mask=BattleIndexSize-1;
    size_t position=hash&mask;
    while(battleIndex[position]) {
        auto &entry=battleEntries[battleIndex[position]-1];
        if(entry.hash==hash&&entry.key==key){TouchBattle(entry);return entry;}
        position=(position+1)&mask;
    }
    if(!battleEntries)battleEntries.reset(new CachedBattle[BattleCapacity]);
    CachedBattle *entry;
    if(battleCount<BattleCapacity)entry=&battleEntries[battleCount++];
"######],
        after: r######"    else oldestBattle=&battle;
    newestBattle=&battle;
}

void ResetBattleCache() {
    for(size_t i=0;i<battleCount;++i)battleEntries[i].dependency.Clear();
    battleIndex.fill(0);battleCount=0;oldestBattle=newestBattle=nullptr;
}

CachedBattle &ReadBattleCache(const BattleKey &key) {
    if(newestBattle&&newestBattle->key==key)return *newestBattle;
    const size_t hash=BattleKeyHash{}(key),mask=BattleIndexSize-1;
    size_t position=hash&mask;
    while(battleIndex[position]) {
        auto &entry=battleEntries[battleIndex[position]-1];
        if(entry.hash==hash&&entry.key==key){TouchBattle(entry);return entry;}
        position=(position+1)&mask;
    }
    if(!battleEntries)battleEntries.reset(new CachedBattle[BattleCapacity]);
    CachedBattle *entry;
    if(battleCount<BattleCapacity)entry=&battleEntries[battleCount++];
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    std::vector<int> occupiedAreas;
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
struct Reach {
    PlanningDependency dependency;
"######],
        after: r######"    std::vector<int> occupiedAreas;
    bool occupiedDirty=true;
    unsigned occupiedEdits=0;
    std::vector<std::vector<CArmy *>> stationed;
    MapAreaSpatialIndex spatial;
    bool spatialReady = false;
    std::map<std::pair<int,float>,std::vector<int>> radiusAreas;
    std::map<std::tuple<int,int,int>,std::vector<int>> graphRanges;
    size_t radiusCells = 0, rangeCells = 0;
};
bool CanRetainPlanningIndex(const std::vector<std::pair<CCountry *,std::array<int,13>>> &previous,
                            const std::vector<std::pair<CCountry *,std::array<int,13>>> &next) {
    if(previous.size()!=next.size())return false;
    for(size_t i=0;i<next.size();++i) {
        if(previous[i].first!=next[i].first)return false;
        for(int field:{9,10,12})if(previous[i].second[field]!=next[i].second[field])return false;
    }
    return true;
}
__attribute__((noinline,cold))
State *CreatePlanningState() { return new State(); }
__attribute__((always_inline))
inline State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = CreatePlanningState();
    return *state;
}
struct Reach {
    PlanningDependency dependency;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        if(state.country)for(int id:state.country->areaIdList)PlanningAreaChanged(id);
        if(country)for(int id:country->areaIdList)PlanningAreaChanged(id);
    }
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
        // Transit and enemy reach describe the same live board for every country.
        // Keep their keys stable until the round boundary; mutations still notify
        // the exact observers before the next planner reads them.
        if(state.round!=round) {
            ++state.worldEpoch;
            state.transit.clear();state.projections.clear();state.pressureKeys.clear();state.nextTransitKey=0;
            state.approaches.clear();state.armyMovement.clear();state.futureArmyMovement.clear();state.futureRouteMovement.clear();state.armyCombat.clear();state.armyCombatTraits.clear();state.areaCombat.clear();state.combatStacks.clear();
        }
"######],
        after: r######"        if(state.country)for(int id:state.country->areaIdList)PlanningAreaChanged(id);
        if(country)for(int id:country->areaIdList)PlanningAreaChanged(id);
    }
    // National abilities can change after combat or cards. Compare the actual
    // inputs instead of discarding every unit's routes after every such action.
    std::vector<std::pair<CCountry *,std::array<int,13>>> rules;
    rules.reserve(g_GameManager.allCountry.size());
    for (CCountry *owner : g_GameManager.allCountry) {
        rules.emplace_back(owner,ReadCountryRules(owner));
    }
    if (rules != state.countryRules) {
        if(!state.reindex&&CanRetainPlanningIndex(state.countryRules,rules)) {
            // National bonuses and temporary delegation invalidate rule consumers.
            // Unit identity and map geometry still come from the same live board.
            ++state.epoch;PlanningRulesChanged();
        } else InvalidatePlanningState();
        state.countryRules=std::move(rules);
    }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        // Transit and enemy reach describe the same live board for every country.
        // Keep their keys stable until the round boundary; mutations still notify
        // the exact observers before the next planner reads them.
        if(state.round!=round) {
            ++state.worldEpoch;
            state.transit.clear();state.projections.clear();state.pressureKeys.clear();state.nextTransitKey=0;
            state.approaches.clear();state.armyMovement.clear();state.futureArmyMovement.clear();state.futureRouteMovement.clear();state.armyCombat.clear();state.armyCombatTraits.clear();state.areaCombat.clear();state.combatStacks.clear();
        }
"######,
    },
];
