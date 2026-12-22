use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"std::array<int,13> ReadCountryRules(CCountry *owner) {
    std::array<int,13> values{{owner->GetCommanderLevel(),owner->tech,owner->commanderAlive}};
    for(int medal=0;medal<6;++medal)values[medal+3]=owner->GetWarMedalLevel(static_cast<WARMEDAL_ID>(medal));
    values[9]=owner->alliance;values[10]=owner->ai;values[11]=IsDiplomacyAiControlled(owner);
    // Defeated countries never act, even when diplomacy is disabled. Preserve
    // the existing diplomacy-only territory scan instead of adding it per army.
    values[12]=!owner->defeated&&(!IsDiplomacyEnabled()||!owner->IsConquested());
    return values;
}
struct State {
    struct DependencyReadStamp { std::uint64_t generation=1,value=0;std::size_t nextFree=static_cast<std::size_t>(-1); };
    std::uint64_t epoch = 1, worldEpoch = 1, clock = 0;
    std::uint64_t strategicRevision = 0;
    bool reindex = true;
    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    std::vector<std::pair<std::string,int>> resources;
    CCountry *country = nullptr;
    std::vector<std::vector<std::pair<PlanningDependency *,std::size_t>>> observers;
    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
"######],
        after: r######"std::array<int,13> ReadCountryRules(CCountry *owner) {
    std::array<int,13> values{{owner->GetCommanderLevel(),owner->tech,owner->commanderAlive}};
    for(int medal=0;medal<6;++medal)values[medal+3]=owner->GetWarMedalLevel(static_cast<WARMEDAL_ID>(medal));
    values[9]=owner->alliance;values[10]=owner->ai;values[11]=IsDiplomacyAiControlled(owner);
    // Defeated countries never act, even when diplomacy is disabled. Preserve
    // the existing diplomacy-only territory scan instead of adding it per army.
    values[12]=!owner->defeated&&(!IsDiplomacyEnabled()||!owner->IsConquested());
    return values;
}
struct State {
    struct DependencyReadStamp { std::uint64_t generation=1;PlanningDependency *owner=nullptr;std::size_t nextFree=static_cast<std::size_t>(-1); };
    std::uint64_t epoch = 1, worldEpoch = 1, clock = 0;
    std::uint64_t strategicRevision = 0;
    bool reindex = true;
    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    std::vector<std::pair<std::string,int>> resources;
    CCountry *country = nullptr;
    std::vector<std::vector<std::pair<PlanningDependency *,std::size_t>>> observers;
    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        if(changed)changed->insert(army);
        SetArmyIndex(army,id);
        state.stationed[id].push_back(army);
    }
}
}

size_t PlanningKeySlot(int key) {
    return key >= 0 ? static_cast<size_t>(key)*2 : static_cast<size_t>(-static_cast<std::int64_t>(key))*2-1;
}
static std::atomic<unsigned int> activePlanningReaders{0};
struct PlanningReaderKey {
    pthread_key_t value;
    PlanningReaderKey() { if(pthread_key_create(&value,nullptr)!=0)std::abort(); }
    ~PlanningReaderKey() { pthread_key_delete(value); }
};
static pthread_key_t ReaderKey() { static PlanningReaderKey key;return key.value; }
// Android's emulated C++ TLS walks a second per-thread allocation table on every
// hit. A dedicated pthread key preserves isolation with one native TLS lookup.
__attribute__((noinline))
"######],
        after: r######"        if(changed)changed->insert(army);
        SetArmyIndex(army,id);
        state.stationed[id].push_back(army);
    }
}
}

size_t PlanningKeySlot(int key) {
    return key >= 0 ? static_cast<size_t>(key)*2 : static_cast<size_t>(-static_cast<std::int64_t>(key))*2-1;
}
PlanningDependency::PlanningDependency(bool acrossCountries) :
    epochSource(acrossCountries ? &Cache().worldEpoch : &Cache().epoch) {}
static std::atomic<unsigned int> activePlanningReaders{0};
struct PlanningReaderKey {
    pthread_key_t value;
    PlanningReaderKey() { if(pthread_key_create(&value,nullptr)!=0)std::abort(); }
    ~PlanningReaderKey() { pthread_key_delete(value); }
};
static pthread_key_t ReaderKey() { static PlanningReaderKey key;return key.value; }
// Android's emulated C++ TLS walks a second per-thread allocation table on every
// hit. A dedicated pthread key preserves isolation with one native TLS lookup.
__attribute__((noinline))
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"PlanningReadScope *CurrentPlanningReader() {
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
    std::size_t index=dependency.FindKey(key);
    if(index==dependency.keys.size()) {
        if (state.observers.size() <= slot) state.observers.resize(slot+1024);
        auto &observers=state.observers[slot];
        observers.emplace_back(&dependency,index);
        dependency.keys.emplace_back(key,observers.size()-1);
        dependency.IndexKey(index);
    }
    dependency.SwapKeys(dependency.keysRead,index);
    ++dependency.keysRead;
"######],
        after: r######"PlanningReadScope *CurrentPlanningReader() {
    // Most score lookups consume a cache without recording another dependency.
    // Keep TLS isolation; avoid Android's emulated TLS call only with no readers.
    if(activePlanningReaders.load(std::memory_order_relaxed)==0)return nullptr;
    return ThreadPlanningReader();
}
void WatchPlanningKey(int key) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->Watch(key);
}
void PlanningReadScope::WatchNewKey(int key,std::size_t slot) {
    auto &state = Cache();
    std::size_t index=dependency.FindKey(key);
    if(index==dependency.keys.size()) {
        if (state.observers.size() <= slot) state.observers.resize(slot+1024);
        auto &observers=state.observers[slot];
        observers.emplace_back(&dependency,index);
        dependency.keys.emplace_back(key,observers.size()-1);
        dependency.IndexKey(index);
    }
    dependency.SwapKeys(dependency.keysRead,index);
    ++dependency.keysRead;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    valid = false;
    if(invalidated)invalidated(invalidationContext);
    for (const auto &parent : parents)
        if(parent.second<parent.first->childrenRead)parent.first->Invalidate();
}
void PlanningDependency::AttachToReader() const {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (!reader || &reader->dependency == this || !reader->dependency.valid) return;
    auto child = const_cast<PlanningDependency *>(this);
    auto parent = &reader->dependency;
    auto &state=Cache();
    if(child->readerSlot==static_cast<std::size_t>(-1)) {
        if(state.freeDependencyRead!=static_cast<std::size_t>(-1)) {
            child->readerSlot=state.freeDependencyRead;
            state.freeDependencyRead=state.dependencyReads[child->readerSlot].nextFree;
        } else {
            child->readerSlot=state.dependencyReads.size();state.dependencyReads.emplace_back();
        }
    }
    auto &stamp=state.dependencyReads[child->readerSlot];
    if (stamp.value != reader->readId) {
        if(reader->previous)reader->priorChildren->push_back({child->readerSlot,stamp.generation,stamp.value});
        stamp.value = reader->readId;
        parent->ReadChild(child);
    }
    if (!valid || epoch != CurrentEpoch()) parent->Invalidate();
}
void InvalidatePlanningKey(int key) {
    auto &observers = Cache().observers;
    const size_t slot = PlanningKeySlot(key);
    if (slot < observers.size()) for (const auto &observer : observers[slot])
        if(observer.second < observer.first->keysRead)observer.first->Invalidate();
}
PlanningDependency::~PlanningDependency() {
    Clear();
    if(readerSlot!=static_cast<std::size_t>(-1)) {
        auto &state=Cache();auto &stamp=state.dependencyReads[readerSlot];
        ++stamp.generation;stamp.value=0;stamp.nextFree=state.freeDependencyRead;state.freeDependencyRead=readerSlot;
    }
}
void PlanningDependency::BeginRead() {
    Invalidate();
    // Keep reciprocal edges during a reread. Only its observed prefix is active;
    // unchanged subplans reuse links instead of removing/reallocating every edge.
    childrenRead=0;
    if(readerSlot!=static_cast<std::size_t>(-1))Cache().dependencyReads[readerSlot].value=0;
    if(epoch!=CurrentEpoch())TrimKeys(0);
    keysRead=0;
}
std::size_t PlanningDependency::LookupChildSlot(const PlanningDependency *child) const {
    std::size_t slot=((reinterpret_cast<std::uintptr_t>(child)>>4)*2654435761u)&(childLookup.size()-1);
    while(childLookup[slot]&&children[childLookup[slot]-1].first!=child)slot=(slot+1)&(childLookup.size()-1);
    return slot;
}
void PlanningDependency::RebuildChildLookup() {
    if(children.size()<16){childLookup.clear();return;}
"######],
        after: r######"    valid = false;
    if(invalidated)invalidated(invalidationContext);
    for (const auto &parent : parents)
        if(parent.second<parent.first->childrenRead)parent.first->Invalidate();
}
void PlanningDependency::AttachToReader() const {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (!reader || &reader->dependency == this || !reader->dependency.valid) return;
    auto child = const_cast<PlanningDependency *>(this);
    auto parent = &reader->dependency;
    if (child->readerStamp == reader->readId) {
        if (!IsCurrent()) parent->Invalidate();
        return;
    }
    auto &state=Cache();
    if(child->readerSlot==static_cast<std::size_t>(-1)) {
        if(state.freeDependencyRead!=static_cast<std::size_t>(-1)) {
            child->readerSlot=state.freeDependencyRead;
            state.freeDependencyRead=state.dependencyReads[child->readerSlot].nextFree;
        } else {
            child->readerSlot=state.dependencyReads.size();state.dependencyReads.emplace_back();
        }
        state.dependencyReads[child->readerSlot].owner=child;
    }
    auto &stamp=state.dependencyReads[child->readerSlot];
    if(reader->previous)reader->priorChildren->push_back({child->readerSlot,stamp.generation,child->readerStamp});
    child->readerStamp = reader->readId;
    parent->ReadChild(child);
    if (!IsCurrent()) parent->Invalidate();
}
void InvalidatePlanningKey(int key) {
    auto &observers = Cache().observers;
    const size_t slot = PlanningKeySlot(key);
    if (slot < observers.size()) for (const auto &observer : observers[slot])
        if(observer.second < observer.first->keysRead)observer.first->Invalidate();
}
PlanningDependency::~PlanningDependency() {
    Clear();
    if(readerSlot!=static_cast<std::size_t>(-1)) {
        auto &state=Cache();auto &stamp=state.dependencyReads[readerSlot];
        ++stamp.generation;stamp.owner=nullptr;stamp.nextFree=state.freeDependencyRead;state.freeDependencyRead=readerSlot;
    }
}
void PlanningDependency::BeginRead() {
    Invalidate();
    // Keep reciprocal edges during a reread. Only its observed prefix is active;
    // unchanged subplans reuse links instead of removing/reallocating every edge.
    childrenRead=0;
    readerStamp=0;
    if(epoch!=CurrentEpoch())TrimKeys(0);
    keysRead=0;
}
std::size_t PlanningDependency::LookupChildSlot(const PlanningDependency *child) const {
    std::size_t slot=((reinterpret_cast<std::uintptr_t>(child)>>4)*2654435761u)&(childLookup.size()-1);
    while(childLookup[slot]&&children[childLookup[slot]-1].first!=child)slot=(slot+1)&(childLookup.size()-1);
    return slot;
}
void PlanningDependency::RebuildChildLookup() {
    if(children.size()<16){childLookup.clear();return;}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        row.pop_back();
    }
    keys.resize(keep);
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
"######],
        after: r######"        row.pop_back();
    }
    keys.resize(keep);
    if(keep<16)keyLookup.clear();
    else if(keep*8<keyLookup.size())RebuildKeyLookup();
}
void PlanningDependency::Clear() {
    BeginRead();TrimKeys(0);TrimChildren(0);valid=false;
    while(!parents.empty())parents.back().first->RemoveChild(parents.back().second);
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value, bool attachToParent) : dependency(value), previous(CurrentPlanningReader()) {
    static thread_local std::vector<std::pair<std::size_t,std::uint64_t>> stamps;
    static thread_local std::vector<ChildStamp> children;
    priorStamps=&stamps;priorStampBegin=stamps.size();
    activePlanningReaders.fetch_add(1,std::memory_order_relaxed);
    auto &state = Cache();
    readStamps = &state.lastRead;
    readId = ++state.readClock;
    if (!readId) {
        std::fill(state.lastRead.begin(),state.lastRead.end(),0);
        for(auto &stamp:state.dependencyReads)if(stamp.owner)stamp.owner->readerStamp=0;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    // in O(1), without searching other units or allocating a set node per cell.
    auto &stamps = Cache().lastRead;
    for (std::size_t i=priorStampBegin;i<priorStamps->size();++i) {
        const auto &entry=(*priorStamps)[i];stamps[entry.first]=entry.second;
    }
    priorStamps->resize(priorStampBegin);
    auto &reads=Cache().dependencyReads;
    for(std::size_t i=priorChildren->size();i>priorChildBegin;--i) {
        const auto &saved=(*priorChildren)[i-1];auto &stamp=reads[saved.slot];
        // Cache eviction may destroy and reuse the slot inside a nested read.
        if(stamp.generation==saved.generation)stamp.value=saved.previous;
    }
    priorChildren->resize(priorChildBegin);
    // Nested scopes reuse one thread-local stack; release unusually large scratch
    // storage only when the outermost reader has finished restoring every stamp.
    if(!previous&&priorStamps->capacity()>65536)std::vector<std::pair<std::size_t,std::uint64_t>>().swap(*priorStamps);
    if(!previous&&priorChildren->capacity()>65536)std::vector<ChildStamp>().swap(*priorChildren);
    SetThreadPlanningReader(previous);
    activePlanningReaders.fetch_sub(1,std::memory_order_relaxed);
}

"######],
        after: r######"    // in O(1), without searching other units or allocating a set node per cell.
    auto &stamps = Cache().lastRead;
    for (std::size_t i=priorStampBegin;i<priorStamps->size();++i) {
        const auto &entry=(*priorStamps)[i];stamps[entry.first]=entry.second;
    }
    priorStamps->resize(priorStampBegin);
    auto &reads=Cache().dependencyReads;
    for(std::size_t i=priorChildren->size();i>priorChildBegin;--i) {
        const auto &saved=(*priorChildren)[i-1];auto &stamp=reads[saved.slot];
        // Cache eviction may destroy and reuse the slot inside a nested read.
        if(stamp.generation==saved.generation)stamp.owner->readerStamp=saved.previous;
    }
    priorChildren->resize(priorChildBegin);
    // Nested scopes reuse one thread-local stack; release unusually large scratch
    // storage only when the outermost reader has finished restoring every stamp.
    if(!previous&&priorStamps->capacity()>65536)std::vector<std::pair<std::size_t,std::uint64_t>>().swap(*priorStamps);
    if(!previous&&priorChildren->capacity()>65536)std::vector<ChildStamp>().swap(*priorChildren);
    SetThreadPlanningReader(previous);
    activePlanningReaders.fetch_sub(1,std::memory_order_relaxed);
}

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"#include <vector>

struct CArea;
struct CArmy;
struct CCountry;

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
"######],
        after: r######"#include <vector>

struct CArea;
struct CArmy;
struct CCountry;

namespace AIStrategy {
// Dependencies are attached to derived AI data, never to the engine's binary structs.
class PlanningDependency {
public:
    explicit PlanningDependency(bool acrossCountries = false);
    ~PlanningDependency();
    PlanningDependency(const PlanningDependency &) = delete;
    PlanningDependency &operator=(const PlanningDependency &) = delete;
    bool Valid() const {
        if (!IsCurrent()) return false;
        AttachToReader();
        return true;
    }
    // Internal refresh inputs are not the published output consumed by a caller.
    bool IsCurrent() const { return valid && epoch == CurrentEpoch(); }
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
        before: &[r######"    void RemoveKeyLookup(int key);
    void SwapKeys(std::size_t first,std::size_t second);
    std::size_t LookupChildSlot(const PlanningDependency *child) const;
    void RebuildChildLookup();
    void RemoveChildLookup(const PlanningDependency *child);
    void ReadChild(PlanningDependency *child);
    void SwapChildren(std::size_t first,std::size_t second);
    void TrimChildren(std::size_t keep);
    void RemoveChild(std::size_t index);
    std::size_t readerSlot = static_cast<std::size_t>(-1);
    void Invalidate();
    void AttachToReader() const;
    std::uint64_t epoch = 0;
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
    bool HasArmySpace(int area, CCountry *country, bool navy);
private:
    friend void WatchPlanningKey(int);
    friend class PlanningDependency;
    PlanningDependency &dependency;
    PlanningReadScope *previous;
    std::uint64_t readId;
    std::vector<std::pair<std::size_t,std::uint64_t>> *priorStamps;
    std::size_t priorStampBegin;
    struct ChildStamp { std::size_t slot;std::uint64_t generation,previous; };
    std::vector<ChildStamp> *priorChildren;
    std::size_t priorChildBegin;
    int movementArea=-1,movementIndex=-1;
    int movementMode=0;
    void WatchMovementProfile(int area,int armyIndex,int mode);
    bool rulesWatched=false;
    CCountry *transitCountry=nullptr;
"######],
        after: r######"    void RemoveKeyLookup(int key);
    void SwapKeys(std::size_t first,std::size_t second);
    std::size_t LookupChildSlot(const PlanningDependency *child) const;
    void RebuildChildLookup();
    void RemoveChildLookup(const PlanningDependency *child);
    void ReadChild(PlanningDependency *child);
    void SwapChildren(std::size_t first,std::size_t second);
    void TrimChildren(std::size_t keep);
    void RemoveChild(std::size_t index);
    std::size_t readerSlot = static_cast<std::size_t>(-1);
    std::uint64_t readerStamp = 0;
    void Invalidate();
    void AttachToReader() const;
    std::uint64_t epoch = 0;
    // State owns both counters for the process lifetime, including resets.
    const std::uint64_t *const epochSource;
    std::uint64_t CurrentEpoch() const { return *epochSource; }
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
    void Watch(int key) {
        if (!dependency.valid) return;
        const std::size_t slot = key >= 0 ? static_cast<std::size_t>(key)*2 :
            static_cast<std::size_t>(-static_cast<std::int64_t>(key))*2-1;
        if (slot < readStamps->size() && (*readStamps)[slot] == readId) return;
        if (slot >= readStamps->size()) readStamps->resize(slot+1024,0);
        if (previous) priorStamps->emplace_back(slot,(*readStamps)[slot]);
        (*readStamps)[slot] = readId;
        if (dependency.keysRead < dependency.keys.size() && dependency.keys[dependency.keysRead].first == key) {
            ++dependency.keysRead;
            return;
        }
        WatchNewKey(key,slot);
    }
    // Transit expansion asks for the same rules key at every visited edge.
    void WatchRules() { if(!rulesWatched) { Watch(-3);rulesWatched=true; } }
    void WatchArmyMovement(int area, int armyIndex);
    void WatchFutureArmyMovement(int area, int armyIndex);
    void WatchFutureRoute(int area, int armyIndex);
    void WatchTransit(int area, CCountry *country);
    bool HasArmySpace(int area, CCountry *country, bool navy);
private:
    friend void WatchPlanningKey(int);
    friend class PlanningDependency;
    PlanningDependency &dependency;
    PlanningReadScope *previous;
    std::uint64_t readId;
    // Borrow the vector object, whose address survives nested growth and resets.
    std::vector<std::uint64_t> *readStamps;
    void WatchNewKey(int key,std::size_t slot);
    std::vector<std::pair<std::size_t,std::uint64_t>> *priorStamps;
    std::size_t priorStampBegin;
    struct ChildStamp { std::size_t slot;std::uint64_t generation,previous; };
    std::vector<ChildStamp> *priorChildren;
    std::size_t priorChildBegin;
    int movementArea=-1,movementIndex=-1;
    int movementMode=0;
    void WatchMovementProfile(int area,int armyIndex,int mode);
    bool rulesWatched=false;
    CCountry *transitCountry=nullptr;
"######,
    },
];
