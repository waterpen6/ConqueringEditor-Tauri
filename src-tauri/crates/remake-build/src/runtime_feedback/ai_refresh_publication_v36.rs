use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"            AreaCanAcceptArmyKind(area,false),AreaCanAcceptArmyKind(area,true),HasCaptureValue(area));
    };
    const bool fresh=board.epoch!=PlanningEpoch()||board.cells.size()!=static_cast<size_t>(count);
    bool changed=fresh;
    auto refresh=[&](int id) {
        const auto now=cell(id);
        if(board.cells[id]!=now){board.cells[id]=now;changed=true;}
    };
    // A roster notification need not change passability or firing targets.
    // Reconcile its inputs separately from publishing a changed distance field.
    if(fresh||!board.invalidation.Valid()) {
        PlanningReadScope read(board.invalidation);WatchPlanningRules();WatchPlanningGoals();
        board.cells.resize(count);board.epoch=PlanningEpoch();
        for(int id=0;id<count;++id)refresh(id);
    } else for(int id:board.changes.Areas()) {
        refresh(id);
    }
    board.changes.Clear();
    if(changed) {
        // Invalidate every dependent route, including cached negative answers,
        // only when passability or a firing target changes, not on each HP roll.
        PlanningReadScope read(board.dependency);
"######],
        after: r######"            AreaCanAcceptArmyKind(area,false),AreaCanAcceptArmyKind(area,true),HasCaptureValue(area));
    };
    const bool fresh=board.epoch!=PlanningEpoch()||board.cells.size()!=static_cast<size_t>(count);
    bool changed=fresh;
    auto refresh=[&](int id) {
        const auto now=cell(id);
        if(board.cells[id]!=now){board.cells[id]=now;changed=true;}
    };
    // A roster notification need not change passability or firing targets.
    // Reconcile its inputs separately from publishing a changed distance field.
    if(fresh||!board.invalidation.IsCurrent()) {
        PlanningReadScope read(board.invalidation,false);WatchPlanningRules();WatchPlanningGoals();
        board.cells.resize(count);board.epoch=PlanningEpoch();
        for(int id=0;id<count;++id)refresh(id);
    } else for(int id:board.changes.Areas()) {
        refresh(id);
    }
    board.changes.Clear();
    if(changed) {
        // Invalidate every dependent route, including cached negative answers,
        // only when passability or a firing target changes, not on each HP roll.
        PlanningReadScope read(board.dependency);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"    }
    board.dependency.Valid();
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
"######],
        after: r######"    }
    board.dependency.Valid();
    return board;
}
const std::map<int,int> &FrontCandidates() {
    static PlanningChangeSet changes;
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> sources;
    static std::map<int,int> references;
    const bool fresh=epoch!=PlanningEpoch()||!rules.IsCurrent();
    std::set<int> pending;
    if(fresh) {
        sources.clear();references.clear();epoch=PlanningEpoch();frontDependency.Clear();
        PlanningReadScope read(rules,false);WatchPlanningRules();WatchPlanningGoals();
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    keys.resize(keep);
    if(keep<16)keyLookup.clear();
    else if(keep*8<keyLookup.size())RebuildKeyLookup();
}
void PlanningDependency::Clear() {
    BeginRead();TrimKeys(0);TrimChildren(0);valid=false;
    while(!parents.empty())parents.back().first->RemoveChild(parents.back().second);
}
std::uint64_t PlanningDependency::CurrentEpoch() const { return acrossCountries?Cache().worldEpoch:Cache().epoch; }
bool PlanningDependency::Valid() const {
    if (!valid || epoch != CurrentEpoch()) return false;
    AttachToReader();
    return true;
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value) : dependency(value), previous(CurrentPlanningReader()) {
    static thread_local std::vector<std::pair<std::size_t,std::uint64_t>> stamps;
    static thread_local std::vector<ChildStamp> children;
    priorStamps=&stamps;priorStampBegin=stamps.size();
    activePlanningReaders.fetch_add(1,std::memory_order_relaxed);
    auto &state = Cache();
    readId = ++state.readClock;
    if (!readId) {
        std::fill(state.lastRead.begin(),state.lastRead.end(),0);
        for(auto &stamp:state.dependencyReads)stamp.value=0;
        readId=++state.readClock;
    }
    dependency.BeginRead(); dependency.epoch = dependency.CurrentEpoch(); dependency.valid = true;
    dependency.AttachToReader();
    priorChildren=&children;priorChildBegin=children.size();
    SetThreadPlanningReader(this);
}
PlanningReadScope::~PlanningReadScope() {
    dependency.TrimKeys(dependency.keysRead);
    dependency.TrimChildren(dependency.childrenRead);
    // Restore the enclosing reader's stamps so its next read still deduplicates
    // in O(1), without searching other units or allocating a set node per cell.
    auto &stamps = Cache().lastRead;
    for (std::size_t i=priorStampBegin;i<priorStamps->size();++i) {
"######],
        after: r######"    keys.resize(keep);
    if(keep<16)keyLookup.clear();
    else if(keep*8<keyLookup.size())RebuildKeyLookup();
}
void PlanningDependency::Clear() {
    BeginRead();TrimKeys(0);TrimChildren(0);valid=false;
    while(!parents.empty())parents.back().first->RemoveChild(parents.back().second);
}
std::uint64_t PlanningDependency::CurrentEpoch() const { return acrossCountries?Cache().worldEpoch:Cache().epoch; }
bool PlanningDependency::Valid() const {
    if (!IsCurrent()) return false;
    AttachToReader();
    return true;
}
bool PlanningDependency::IsCurrent() const { return valid && epoch == CurrentEpoch(); }
PlanningReadScope::PlanningReadScope(PlanningDependency &value, bool attachToParent) : dependency(value), previous(CurrentPlanningReader()) {
    static thread_local std::vector<std::pair<std::size_t,std::uint64_t>> stamps;
    static thread_local std::vector<ChildStamp> children;
    priorStamps=&stamps;priorStampBegin=stamps.size();
    activePlanningReaders.fetch_add(1,std::memory_order_relaxed);
    auto &state = Cache();
    readId = ++state.readClock;
    if (!readId) {
        std::fill(state.lastRead.begin(),state.lastRead.end(),0);
        for(auto &stamp:state.dependencyReads)stamp.value=0;
        readId=++state.readClock;
    }
    dependency.BeginRead(); dependency.epoch = dependency.CurrentEpoch(); dependency.valid = true;
    if(attachToParent)dependency.AttachToReader();
    priorChildren=&children;priorChildBegin=children.size();
    SetThreadPlanningReader(this);
}
PlanningReadScope::~PlanningReadScope() {
    dependency.TrimKeys(dependency.keysRead);
    dependency.TrimChildren(dependency.childrenRead);
    // Restore the enclosing reader's stamps so its next read still deduplicates
    // in O(1), without searching other units or allocating a set node per cell.
    auto &stamps = Cache().lastRead;
    for (std::size_t i=priorStampBegin;i<priorStamps->size();++i) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"
namespace AIStrategy {
// Dependencies are attached to derived AI data, never to the engine's binary structs.
class PlanningDependency {
public:
    explicit PlanningDependency(bool acrossCountries = false) : acrossCountries(acrossCountries) {}
    ~PlanningDependency();
    PlanningDependency(const PlanningDependency &) = delete;
    PlanningDependency &operator=(const PlanningDependency &) = delete;
    bool Valid() const;
    void Clear();
    // Callback context must remain valid through Clear() and destruction.
    void OnInvalidate(void (*callback)(void *),void *context) { invalidated=callback; invalidationContext=context; }
private:
    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::vector<std::pair<int,std::size_t>> keys;
    std::vector<std::size_t> keyLookup;
    std::vector<std::pair<PlanningDependency *,std::size_t>> parents, children;
"######],
        after: r######"
namespace AIStrategy {
// Dependencies are attached to derived AI data, never to the engine's binary structs.
class PlanningDependency {
public:
    explicit PlanningDependency(bool acrossCountries = false) : acrossCountries(acrossCountries) {}
    ~PlanningDependency();
    PlanningDependency(const PlanningDependency &) = delete;
    PlanningDependency &operator=(const PlanningDependency &) = delete;
    bool Valid() const;
    // Internal refresh inputs are not the published output consumed by a caller.
    bool IsCurrent() const;
    void Clear();
    // Callback context must remain valid through Clear() and destruction.
    void OnInvalidate(void (*callback)(void *),void *context) { invalidated=callback; invalidationContext=context; }
private:
    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::vector<std::pair<int,std::size_t>> keys;
    std::vector<std::size_t> keyLookup;
    std::vector<std::pair<PlanningDependency *,std::size_t>> parents, children;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"    std::uint64_t epoch = 0;
    const bool acrossCountries;
    std::uint64_t CurrentEpoch() const;
    bool valid = false;
    void (*invalidated)(void *) = nullptr;
    void *invalidationContext = nullptr;
};

class PlanningReadScope {
public:
    explicit PlanningReadScope(PlanningDependency &dependency);
    ~PlanningReadScope();
    PlanningReadScope(const PlanningReadScope &) = delete;
    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
    void Watch(int key);
    // Transit expansion asks for the same rules key at every visited edge.
    void WatchRules() { if(!rulesWatched) { Watch(-3);rulesWatched=true; } }
    void WatchArmyMovement(int area, int armyIndex);
    void WatchFutureArmyMovement(int area, int armyIndex);
    void WatchFutureRoute(int area, int armyIndex);
    void WatchTransit(int area, CCountry *country);
"######],
        after: r######"    std::uint64_t epoch = 0;
    const bool acrossCountries;
    std::uint64_t CurrentEpoch() const;
    bool valid = false;
    void (*invalidated)(void *) = nullptr;
    void *invalidationContext = nullptr;
};

class PlanningReadScope {
public:
    explicit PlanningReadScope(PlanningDependency &dependency, bool attachToParent = true);
    ~PlanningReadScope();
    PlanningReadScope(const PlanningReadScope &) = delete;
    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
    void Watch(int key);
    // Transit expansion asks for the same rules key at every visited edge.
    void WatchRules() { if(!rulesWatched) { Watch(-3);rulesWatched=true; } }
    void WatchArmyMovement(int area, int armyIndex);
    void WatchFutureArmyMovement(int area, int armyIndex);
    void WatchFutureRoute(int area, int armyIndex);
    void WatchTransit(int area, CCountry *country);
"######,
    },
];
