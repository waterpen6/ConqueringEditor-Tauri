use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"        std::unordered_map<int,Participant> stationed;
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
    PlanningArmySource(army);WatchPlanningCombatArmy(army);WatchPlanningRules();
    if(!cached.routeDependency.Valid()) {
    MAP_TIMING_SCOPE("ai-approach-route");
"######],
        after: r######"        std::unordered_map<int,Participant> stationed;
        if (InitialRequiredDefense(source->country, source->id)>0) {
            Participant unit; unit.source=source; unit.army=army; unit.index=index;
            unit.position=unit.staging=source->id;
            stationed.emplace(source->id,unit);
        }
        PublishApproach(army,source->id,index,++approachRevision,std::unordered_map<int,Participant>(),stationed);
        return;
    }
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachRouteCells=approachResultCells=0; approachEpoch = PlanningEpoch(); }
    auto known=approachCache.find(army);
    if (known==approachCache.end() && approachCache.size() >= 4096) {
        auto oldest = std::min_element(approachCache.begin(), approachCache.end(),
            [](const std::pair<CArmy *const, Approaches> &a, const std::pair<CArmy *const, Approaches> &b) { return a.second.used < b.second.used; });
        EraseApproach(oldest);
    }
    if(known==approachCache.end())
        known=approachCache.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    auto &cached = known->second; cached.used = ++approachClock;
    cached.dependency.OnInvalidate(ApproachInvalidated,army);
    if (cached.dependency.Valid()) {
        PublishApproach(army,source->id,index,cached.revision,cached.attacks,cached.deployments);
        return;
    }
    PlanningReadScope scope(cached.dependency);
    MAP_TIMING_SCOPE("ai-approaches");
    PlanningArmySource(army);WatchPlanningCombatArmy(army);WatchPlanningRules();
    if(!cached.routeDependency.Valid()) {
    MAP_TIMING_SCOPE("ai-approach-route");
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"        std::vector<unsigned int> seen;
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
        const bool canStop=id==source->id||movement.CanStopAt(id);
        if(canStop)cached.route.push_back({phase,id,left,steps[key],staging[key],3});
        if (round == 0&&canStop) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
            // but must not erase a route that needs no deployment this turn.
            if(id==source->id)offer(2,id,NextTurnMovement(army,source),-1,id);
"######],
        after: r######"        std::vector<unsigned int> seen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &remaining=scratch.remaining,&steps=scratch.steps,&staging=scratch.staging;
    auto &seen=scratch.seen;
    auto &generation=scratch.generation;
    remaining.resize(count * 3); steps.resize(count * 3); staging.resize(count * 3); seen.resize(count * 3, 0);
    if (++generation == 0) { std::fill(seen.begin(), seen.end(), 0); generation = 1; }
    // phase is 0..2; offer rejects negative movement and IDs are nonnegative
    // ints. This preserves the complete (phase,-remaining,id) tuple ordering.
    using Node = std::uint64_t;
    const Node fieldMask=0x7fffffffULL;
    std::priority_queue<Node, std::vector<Node>, std::greater<Node>> pending;
    auto enqueue=[&](int phase,int left,int id) {
        pending.push((Node(phase)<<62)|((fieldMask-Node(left))<<31)|Node(id));
    };
    const int initial = army->active ? std::max(0, army->movement) : 0;
    remaining[source->id] = initial; steps[source->id] = -1; staging[source->id] = source->id; seen[source->id] = generation;
    enqueue(0,initial,source->id);
    auto offer = [&](int round, int next, int left, int step, int stage) {
        const int key = round * count + next;
        if (left < 0 || (seen[key] == generation && remaining[key] >= left)) return;
        remaining[key] = left; steps[key] = step; staging[key] = stage; seen[key] = generation;
        enqueue(round,left,next);
    };
    while (!pending.empty()) {
        const Node node=pending.top();pending.pop();
        const int phase=static_cast<int>(node>>62),id=static_cast<int>(node&fieldMask);
        const int left=static_cast<int>(fieldMask-((node>>31)&fieldMask));
        const int round=std::min(phase,1);
        const int key = phase * count + id;
        if (left != remaining[key]) continue;
        CArea *position = g_Scene.GetArea(id);WatchPlanningTransit(id, source->country);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        const bool canStop=id==source->id||movement.CanStopAt(id);
        if(canStop)cached.route.push_back({phase,id,left,steps[key],staging[key],3});
        if (round == 0&&canStop) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
            // but must not erase a route that needs no deployment this turn.
            if(id==source->id)offer(2,id,NextTurnMovement(army,source),-1,id);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"}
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
    const DefenseKey *key=nullptr;
    CachedDefense *older=nullptr,*newer=nullptr;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;
CachedDefense *oldestDefense=nullptr,*newestDefense=nullptr;
std::uint64_t defenseForecastEpoch=0;

void ClearDefenseForecasts() {
    oldestDefense=newestDefense=nullptr;defenseForecastCache.clear();
}
void TouchDefenseForecast(CachedDefense &entry) {
    if(newestDefense==&entry)return;
    if(entry.older)entry.older->newer=entry.newer;
    else if(oldestDefense==&entry)oldestDefense=entry.newer;
"######],
        after: r######"}
int CombatMovementAfterAttack(CArmy *army, CArea *target, int budget, bool killed, bool defendersRemain) {
    const auto ability=army->basicAbilities;
    if(target->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)return 0;
    if(killed&&defendersRemain&&ability->retainMovementOnKill)return budget;
    return std::max(0,budget-std::max(1,ability->attackCost));
}

namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct DefenseKeyHash {
    size_t operator()(const DefenseKey &key) const {
        size_t hash=0;
        auto add=[&](size_t value){hash^=value+size_t(0x9e3779b9)+(hash<<6)+(hash>>2);};
        add(std::hash<int>{}(std::get<0>(key)));add(std::hash<int>{}(std::get<1>(key)));
        add(std::hash<int>{}(std::get<2>(key)));
        for(const auto &guard:std::get<3>(key)) {
            add(std::hash<CArmy *>{}(std::get<0>(guard)));
            add(std::hash<int>{}(std::get<1>(guard)));add(std::hash<int>{}(std::get<2>(guard)));
        }
        return hash;
    }
};
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
    const DefenseKey *key=nullptr;
    CachedDefense *older=nullptr,*newer=nullptr;
};
// Entries are only queried by complete key. The existing linked LRU owns
// eviction order; hash collisions still compare the full ordered guard roster.
std::unordered_map<DefenseKey,CachedDefense,DefenseKeyHash> defenseForecastCache;
CachedDefense *oldestDefense=nullptr,*newestDefense=nullptr;
std::uint64_t defenseForecastEpoch=0;

void ClearDefenseForecasts() {
    oldestDefense=newestDefense=nullptr;defenseForecastCache.clear();
}
void TouchDefenseForecast(CachedDefense &entry) {
    if(newestDefense==&entry)return;
    if(entry.older)entry.older->newer=entry.newer;
    else if(oldestDefense==&entry)oldestDefense=entry.newer;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    if(index<childrenRead)return;
    if(index==children.size()) {
        children.emplace_back(child,child->parents.size());child->parents.emplace_back(this,index);
        if(childLookup.empty()||children.size()*2>childLookup.size())RebuildChildLookup();
        else childLookup[LookupChildSlot(child)]=index+1;
    }
    SwapChildren(childrenRead,index);++childrenRead;
}
void PlanningDependency::TrimChildren(std::size_t keep) {
    if(keep==children.size())return;
    for(std::size_t i=keep;i<children.size();++i) {
        const auto &child=children[i];auto &row=child.first->parents;
        RemoveChildLookup(child.first);
        const auto moved=row.back();row[child.second]=moved;
        moved.first->children[moved.second].second=child.second;row.pop_back();
    }
    children.resize(keep);
    if(keep<16)childLookup.clear();
    else if(keep*8<childLookup.size())RebuildChildLookup();
}
"######],
        after: r######"    if(index<childrenRead)return;
    if(index==children.size()) {
        children.emplace_back(child,child->parents.size());child->parents.emplace_back(this,index);
        if(childLookup.empty()||children.size()*2>childLookup.size())RebuildChildLookup();
        else childLookup[LookupChildSlot(child)]=index+1;
    }
    SwapChildren(childrenRead,index);++childrenRead;
}
void PlanningDependency::TrimChildren(std::size_t keep) {
    if(keep==children.size())return;
    if(keep<16)childLookup.clear();
    for(std::size_t i=keep;i<children.size();++i) {
        const auto &child=children[i];auto &row=child.first->parents;
        RemoveChildLookup(child.first);
        const auto moved=row.back();row[child.second]=moved;
        moved.first->children[moved.second].second=child.second;row.pop_back();
    }
    children.resize(keep);
    if(keep<16)childLookup.clear();
    else if(keep*8<childLookup.size())RebuildChildLookup();
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        keyLookup[a]=second+1;keyLookup[b]=first+1;
    }
    std::swap(keys[first],keys[second]);
    auto &observers=Cache().observers;
    for(auto index:{first,second}) {
        const auto &key=keys[index];observers[PlanningKeySlot(key.first)][key.second].second=index;
    }
}
void PlanningDependency::TrimKeys(std::size_t keep) {
    if(keep==keys.size())return;
    auto &observers = Cache().observers;
    for (std::size_t i=keep;i<keys.size();++i) {
        const auto &key=keys[i];
        RemoveKeyLookup(key.first);
        const size_t slot = PlanningKeySlot(key.first);
        if (slot >= observers.size()) continue;
        auto &row=observers[slot];
        // A full epoch reset may have discarded and repopulated this row.
        if(key.second>=row.size()||row[key.second].first!=this)continue;
        const auto moved=row.back();
"######],
        after: r######"        keyLookup[a]=second+1;keyLookup[b]=first+1;
    }
    std::swap(keys[first],keys[second]);
    auto &observers=Cache().observers;
    for(auto index:{first,second}) {
        const auto &key=keys[index];observers[PlanningKeySlot(key.first)][key.second].second=index;
    }
}
void PlanningDependency::TrimKeys(std::size_t keep) {
    if(keep==keys.size())return;
    // A small surviving prefix uses linear lookup. Do not repair every probe
    // cluster when the entire index is about to be discarded.
    if(keep<16)keyLookup.clear();
    auto &observers = Cache().observers;
    for (std::size_t i=keep;i<keys.size();++i) {
        const auto &key=keys[i];
        RemoveKeyLookup(key.first);
        const size_t slot = PlanningKeySlot(key.first);
        if (slot >= observers.size()) continue;
        auto &row=observers[slot];
        // A full epoch reset may have discarded and repopulated this row.
        if(key.second>=row.size()||row[key.second].first!=this)continue;
        const auto moved=row.back();
"######,
    },
];
