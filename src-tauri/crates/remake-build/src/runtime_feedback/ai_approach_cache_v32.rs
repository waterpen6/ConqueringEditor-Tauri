use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"namespace {
struct TransitProfile {
    CCountry *owner = nullptr, *occupant = nullptr;
    bool enabled = false, sea = false, landSpace = false, navySpace = false, foreignOccupied = false;
    bool operator==(const TransitProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,landSpace,navySpace,foreignOccupied) ==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.landSpace,other.navySpace,other.foreignOccupied);
    }
};
struct TransitWatch { int key = -1; TransitProfile value; };
struct ArmyMovementProfile {
    int source=-1;
    CCountry *owner=nullptr,*country=nullptr;
    ArmyDef *ability=nullptr;
    std::array<int,9> values{};
    float direction=0;
    bool enabled=false,sea=false,active=false,navy=false,sailor=false,transport=false,crossCountry=false;
    bool operator==(const ArmyMovementProfile &other) const {
        return std::tie(source,owner,country,ability,values,direction,enabled,sea,active,navy,sailor,transport,crossCountry)==
               std::tie(other.source,other.owner,other.country,other.ability,other.values,other.direction,other.enabled,other.sea,other.active,other.navy,other.sailor,other.transport,other.crossCountry);
"######],
        after: r######"namespace {
struct TransitProfile {
    CCountry *owner = nullptr, *occupant = nullptr;
    bool enabled = false, sea = false, landSpace = false, navySpace = false, foreignOccupied = false;
    bool operator==(const TransitProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,landSpace,navySpace,foreignOccupied) ==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.landSpace,other.navySpace,other.foreignOccupied);
    }
};
struct TransitWatch { int key = -1; TransitProfile value; };
struct ApproachWatch { int key = -1; unsigned char value = 0; bool current = false; };
unsigned char ReadApproachClass(CArea *area,CCountry *country) {
    if(!area||!area->info.enable||area->info.sea)return 0;
    const bool allied=AreDiplomaticAllies(country,area->country);
    const bool enemy=area->country&&!allied&&CanCountryInitiateAttack(country,area->country,true);
    const bool passable=!area->country||area->country==country||allied||enemy;
    return static_cast<unsigned char>((passable?1:0)|(enemy?2:0));
}
struct ArmyMovementProfile {
    int source=-1;
    CCountry *owner=nullptr,*country=nullptr;
    ArmyDef *ability=nullptr;
    std::array<int,9> values{};
    float direction=0;
    bool enabled=false,sea=false,active=false,navy=false,sailor=false,transport=false,crossCountry=false;
    bool operator==(const ArmyMovementProfile &other) const {
        return std::tie(source,owner,country,ability,values,direction,enabled,sea,active,navy,sailor,transport,crossCountry)==
               std::tie(other.source,other.owner,other.country,other.ability,other.values,other.direction,other.enabled,other.sea,other.active,other.navy,other.sailor,other.transport,other.crossCountry);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    std::uint64_t strategicRevision = 0;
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
"######],
        after: r######"    std::uint64_t strategicRevision = 0;
    bool reindex = true;
    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    std::vector<std::pair<std::string,int>> resources;
    CCountry *country = nullptr;
    std::vector<std::vector<std::pair<PlanningDependency *,std::size_t>>> observers;
    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
    std::map<CCountry *, std::vector<TransitWatch>> transit;
    std::map<CCountry *, std::vector<ApproachWatch>> approaches;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        transitRows=rows.data();transitCountry=country;transitEpoch=state.epoch;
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
"######],
        after: r######"        transitRows=rows.data();transitCountry=country;transitEpoch=state.epoch;
    }
    auto &watch=static_cast<TransitWatch *>(transitRows)[area];
    if (watch.key < 0) {
        watch.key = state.count * 3 + state.nextTransitKey++;
        watch.value = ReadTransitProfile(area, country);
    }
    Watch(watch.key); WatchRules();
}
void WatchPlanningThreat(int area) { if (area >= 0) WatchPlanningKey(area * 3 + 2); }
unsigned char PlanningApproachClass(int area,CCountry *country) {
    auto &state=Cache();
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||state.reindex||!state.pending.empty()||area<0||area>=state.count)
        return ReadApproachClass(PlanningArea(area),country);
    auto &row=state.approaches[country];
    if(row.empty())row.resize(state.count);
    auto &watch=row[area];
    if(watch.key<0) {
        watch.key=state.count*3+state.nextTransitKey++;
    }
    if(!watch.current) {
        watch.value=ReadApproachClass(g_Scene.GetArea(area),country);
        watch.current=true;
    }
    reader->Watch(watch.key);reader->WatchRules();
    return watch.value;
}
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"}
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
"######],
        after: r######"}
void PlanningAreaChanged(int area, bool movement) {
    if (area < 0) return;
    auto &state = Cache();
    if (state.reindex) return;
    state.pending.insert(area);
    for(auto changes:state.changeSets)changes->areas.insert(area);
    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningRulesChanged() {
    InvalidatePlanningKey(-3);
    for(auto &entry:Cache().approaches)for(auto &watch:entry.second)watch.current=false;
}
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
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
"######],
        after: r######"        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
    }
    PlanningTerritoryChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; state.reindex = true; state.spatialReady = false;
    state.radiusAreas.clear(); state.graphRanges.clear(); state.radiusCells=state.rangeCells=0;
    state.observers.clear(); state.pending.clear(); state.changed.clear(); state.changedArmies.clear();
    state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
    state.approaches.clear();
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    // inputs instead of discarding every unit's routes after every such action.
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
"######],
        after: r######"    // inputs instead of discarding every unit's routes after every such action.
    std::vector<std::pair<CCountry *,std::array<int,13>>> rules;
    rules.reserve(g_GameManager.allCountry.size());
    for (CCountry *owner : g_GameManager.allCountry) {
        rules.emplace_back(owner,ReadCountryRules(owner));
    }
    if (rules != state.countryRules) { InvalidatePlanningState(); state.countryRules=std::move(rules); }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
        state.approaches.clear();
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
        for(auto &entry:state.approaches) {
            auto &watch=entry.second[id];
            if(watch.key<0)continue;
            const auto value=ReadApproachClass(g_Scene.GetArea(id),entry.first);
            if(watch.value!=value){watch.value=value;InvalidatePlanningKey(watch.key);}
        }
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"void WatchPlanningObjective(int area);
void PlanningObjectiveChanged(int area);
void WatchPlanningDefense(int area);
void PlanningDefenseChanged(int area);
void WatchPlanningInitialDefense(int area);
void PlanningInitialDefenseChanged(int area);
void WatchPlanningMovement(int area);
// Movement-only dependencies do not replace source-area dependencies for unit values.
void WatchPlanningArmyMovement(int area, int armyIndex);
void WatchPlanningTransit(int area, CCountry *country);
void WatchPlanningProjection(int area);
void WatchPlanningThreat(int area);
void WatchPlanningPressure(int area);
void PlanningContactsChanged(int area);
void PlanningThreatChanged(int area);
void WatchPlanningGoals();
void WatchPlanningBudget();
CArea *PlanningArea(int id);
int PlanningArmyArea(CArmy *army);
// Borrow only for the immediate lookup; identity edits/removal retain ownership.
"######],
        after: r######"void WatchPlanningObjective(int area);
void PlanningObjectiveChanged(int area);
void WatchPlanningDefense(int area);
void PlanningDefenseChanged(int area);
void WatchPlanningInitialDefense(int area);
void PlanningInitialDefenseChanged(int area);
void WatchPlanningMovement(int area);
// Movement-only dependencies do not replace source-area dependencies for unit values.
void WatchPlanningArmyMovement(int area, int armyIndex);
void WatchPlanningTransit(int area, CCountry *country);
// Bits 1/2 describe land passability/enemy seeds for allied advance distance fields.
unsigned char PlanningApproachClass(int area, CCountry *country);
void WatchPlanningProjection(int area);
void WatchPlanningThreat(int area);
void WatchPlanningPressure(int area);
void PlanningContactsChanged(int area);
void PlanningThreatChanged(int area);
void WatchPlanningGoals();
void WatchPlanningBudget();
CArea *PlanningArea(int id);
int PlanningArmyArea(CArmy *army);
// Borrow only for the immediate lookup; identity edits/removal retain ownership.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    if(speed<=0||source->id<0||target->id<0||source->id>=count||target->id>=count)return false;
    struct Flow { PlanningDependency dependency; std::vector<int> distance; };
    using Key=std::tuple<CCountry *,bool,int>;
    static std::map<Key,Flow> flows;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){flows.clear();epoch=PlanningEpoch();}
    const bool crossCountry=army->basicAbilities->crossCountry;
    const Key key(country,crossCountry,speed);
    auto found=flows.find(key);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=8||(flows.size()+1)*static_cast<size_t>(count)>1048576))
            flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    auto &flow=found->second;
    const int far=std::numeric_limits<int>::max()/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();
        flow.distance.assign(count,far);
        std::vector<unsigned char> passable(count,0);
        using Node=std::pair<int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        for(int id=0;id<count;++id) {
            WatchPlanningTransit(id,country);
            CArea *area=g_Scene.GetArea(id);
            if(!area||!area->info.enable||area->info.sea)continue;
            const bool enemy=area->country&&!AreDiplomaticAllies(country,area->country)&&
                CanCountryInitiateAttack(country,area->country,true);
            passable[id]=!area->country||area->country==country||AreDiplomaticAllies(country,area->country)||enemy;
            if(enemy){flow.distance[id]=0;pending.emplace(0,id);}
        }
        while(!pending.empty()) {
            const Node node=pending.top();pending.pop();
            if(flow.distance[node.second]!=node.first)continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                if(!passable[incoming])continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,node.second);
                if(cost<=0||cost>speed||node.first>far-cost)continue;
                const int distance=node.first+cost;
                if(distance>=flow.distance[incoming])continue;
"######],
        after: r######"    if(speed<=0||source->id<0||target->id<0||source->id>=count||target->id>=count)return false;
    struct Flow { PlanningDependency dependency; std::vector<int> distance; };
    using Key=std::tuple<CCountry *,bool,int>;
    static std::map<Key,Flow> flows;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){flows.clear();epoch=PlanningEpoch();}
    const bool crossCountry=army->basicAbilities->crossCountry;
    const Key key(country,crossCountry,speed);
    auto found=flows.find(key);
    if(found==flows.end()) {
        // Forecasts query several countries and movement classes in one action.
        // Retain their fields together instead of evicting each other's dependencies.
        while(!flows.empty()&&(flows.size()>=64||(flows.size()+1)*static_cast<size_t>(count)>1048576))
            flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    auto &flow=found->second;
    const int far=std::numeric_limits<int>::max()/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();
        flow.distance.assign(count,far);
        std::vector<unsigned char> passable(count,0);
        using Node=std::pair<int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        for(int id=0;id<count;++id) {
            const auto classification=PlanningApproachClass(id,country);
            passable[id]=(classification&1)!=0;
            if(classification&2){flow.distance[id]=0;pending.emplace(0,id);}
        }
        while(!pending.empty()) {
            const Node node=pending.top();pending.pop();
            if(flow.distance[node.second]!=node.first)continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                if(!passable[incoming])continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,node.second);
                if(cost<=0||cost>speed||node.first>far-cost)continue;
                const int distance=node.first+cost;
                if(distance>=flow.distance[incoming])continue;
"######,
    },
];
