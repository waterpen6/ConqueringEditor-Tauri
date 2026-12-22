use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ArmyTraits.h", before: &[r############"bool CanArmyRetreatFrom(CArea *source, CArmy *army);

"############], after: r############"bool CanArmyRetreatFrom(CArea *source, CArmy *army);
bool AreaCanAcceptArmyKind(CArea *area, bool navy);
bool AreaSupportsArmyKind(CArea *area, CArmy *army);

"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    int skipFrameSteps = 0;
    const auto skipDeadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(12);
    do {
"############], after: r############"    int skipFrameSteps = 0;
    const auto skipDeadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(48);
    do {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapAreaSpatialIndex.h", before: &[r############"        nodes.clear();
        nodes.reserve(entries.size() * 2);
        if (!entries.empty()) BuildNode(0, static_cast<int>(entries.size()));
"############], after: r############"        nodes.clear();
        nodes.reserve(((entries.size() + 7) / 8) * 2);
        if (!entries.empty()) BuildNode(0, static_cast<int>(entries.size()));
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapAreaSpatialIndex.h", before: &[r############"    }
private:
"############], after: r############"    }
    // The caller supplies a conservative bound in the same metric as distance.
    // Equal distances retain the smallest id, independently of tree traversal.
    template <typename BoundDistance, typename Distance>
    int Nearest(float limit, const BoundDistance &boundDistance, const Distance &distance) const {
        int result = -1;
        if (!nodes.empty()) NearestNode(0, limit, result, boundDistance, distance);
        return result;
    }
private:
"############ },
    SourcePatch { path: "app/src/main/cpp/code/MapAreaSpatialIndex.h", before: &[r############"    std::vector<Node> nodes;
    int BuildNode(int begin, int end) {
"############], after: r############"    std::vector<Node> nodes;
    template <typename BoundDistance, typename Distance>
    void NearestNode(int index, float &best, int &result,
                     const BoundDistance &boundDistance, const Distance &distance) const {
        const Node &node = nodes[index];
        if (boundDistance(node.bounds) > best) return;
        if (node.left >= 0) {
            int first = node.left, second = node.right;
            if (boundDistance(nodes[second].bounds) < boundDistance(nodes[first].bounds)) std::swap(first, second);
            NearestNode(first, best, result, boundDistance, distance);
            NearestNode(second, best, result, boundDistance, distance);
            return;
        }
        for (int i = node.begin; i < node.end; ++i) {
            const int id = entries[i].id;
            const float value = distance(id);
            if (value < best || (value == best && result >= 0 && id < result)) {
                best = value; result = id;
            }
        }
    }
    int BuildNode(int begin, int end) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/NativeAdjacency.cpp", before: &[r############"bool ValidArea(const CScene *scene, const int *packed, int id) {
    return packed && packed[0] == scene->areaCount && id >= 0 && id < scene->areaCount;
}

const int *Begin(const int *packed, int id) {
    return packed + packed[0] + 2 + packed[id + 1];
}

const int *End(const int *packed, int id) {
    return packed + packed[0] + 2 + packed[id + 2];
}

Rows Unpack(const CScene *scene) {
    Rows rows(scene->areaCount);
    if (scene->adjoinRaw && scene->adjoinRaw[0] == scene->areaCount) {
        for (int id = 0; id < scene->areaCount; ++id)
            rows[id].assign(Begin(scene->adjoinRaw, id), End(scene->adjoinRaw, id));
    }
    return rows;
}

bool Enabled(const CScene *scene, int id) {
    return id >= 0 && static_cast<size_t>(id) < scene->areaList.size()
        && scene->areaList[id] && scene->areaList[id]->info.enable;
}

int *ActiveRows(const CScene *scene, const Rows &raw) {
    Rows rows(raw.size());
    for (size_t id = 0; id < raw.size(); ++id) {
        if (!Enabled(scene, static_cast<int>(id))) continue;
        for (int neighbor : raw[id]) if (Enabled(scene, neighbor)) rows[id].push_back(neighbor);
    }
    return Pack(rows);
}

Rows incomingRows, incidentRows;
const CScene *directionalOwner = nullptr;
const int *directionalBuffer = nullptr;

void RefreshDirectionalRows(const CScene *scene) {
    incomingRows.assign(std::max(0, scene->areaCount), {});
    incidentRows.assign(incomingRows.size(), {});
    if (scene->adjoin && scene->adjoin[0] == scene->areaCount) {
        for (int from = 0; from < scene->areaCount; ++from) {
            incidentRows[from].insert(incidentRows[from].end(), Begin(scene->adjoin, from), End(scene->adjoin, from));
            for (const int *to = Begin(scene->adjoin, from); to != End(scene->adjoin, from); ++to) {
                incomingRows[*to].push_back(from);
                incidentRows[*to].push_back(from);
            }
        }
        for (auto &row : incidentRows) {
            std::sort(row.begin(), row.end());
            row.erase(std::unique(row.begin(), row.end()), row.end());
        }
    }
    directionalOwner = scene;
    directionalBuffer = scene->adjoin;
}

void Replace(CScene *scene, const Rows &rows) {
    std::unique_ptr<int[]> raw(Pack(rows));
    std::unique_ptr<int[]> active(ActiveRows(scene, rows));
    delete[] scene->adjoinRaw;
    delete[] scene->adjoin;
    scene->adjoinRaw = raw.release();
    scene->adjoin = active.release();
    RefreshDirectionalRows(scene);
    ResetFogOfWarCache();
}

bool Contains(const CScene *scene, const int *packed, int from, int to) {
    return ValidArea(scene, packed, from) && to >= 0 && to < scene->areaCount
        && std::find(Begin(packed, from), End(packed, from), to) != End(packed, from);
}
}

bool ValidateMapAdjacencyAsset(int mapId) {
    char name[64];
    snprintf(name, sizeof(name), "area%d.bin", mapId);
    const char *path = GetPath(name, nullptr);
    ecFile file;
    int count = 0;
    if (!path || !file.Open(path, "rb") || !file.Read(&count, sizeof(count))
        || count <= 0 || count > SHRT_MAX) return false;
    Rows rows;
    return LoadRows(mapId, count, rows);
}

void CScene::NewAdjoin() {
    Replace(this, Rows(std::max(0, areaCount)));
}

void CScene::LoadAdjoin(int mapId) {
    Rows rows;
    if (!LoadRows(mapId, areaCount, rows)) {
        WriteNativeLog("Adjacency", "Rejected invalid adjion%d.bin for %d areas", mapId, areaCount);
        NewAdjoin();
        return;
    }
    Replace(this, rows);
}

void CScene::InitAreas(int mapId, const char *areasEnable) {
    LoadAreaTax(mapId);
    if (areasEnable) LoadAreaEnable(areasEnable);
    std::unique_ptr<int[]> active(ActiveRows(this, Unpack(this)));
    delete[] adjoin;
    adjoin = active.release();
    RefreshDirectionalRows(this);
    ResetFogOfWarCache();
}

void CScene::SaveAdjoin(int mapId) {
    const Rows rows = Unpack(this);
    bool extended = false;
    int total = 0;
    for (const auto &row : rows) {
        extended = extended || row.size() > LegacySlots;
        total += static_cast<int>(row.size());
    }
    std::vector<int> words;
    if (extended) {
        words = {ExtendedMarker, areaCount, total, 0};
        int offset = 0;
        for (const auto &row : rows) {
            offset += static_cast<int>(row.size());
            words.push_back(offset);
        }
        for (const auto &row : rows) words.insert(words.end(), row.begin(), row.end());
    } else {
        words.push_back(areaCount);
        for (const auto &row : rows) {
            words.push_back(static_cast<int>(row.size()));
            words.insert(words.end(), row.begin(), row.end());
            words.insert(words.end(), LegacySlots - row.size(), -1);
        }
    }
    char name[64];
    snprintf(name, sizeof(name), "adjion%d.bin", mapId);
    const char *path = GetPath(name, nullptr);
    ecFile file;
    if (!path || words.size() > UINT32_MAX / sizeof(int) || !file.Open(path, "wb")
        || !file.Write(words.data(), static_cast<unsigned int>(words.size() * sizeof(int))))
        WriteNativeLog("Adjacency", "Failed to save %s", name);
}

void CScene::MakeAdjoin(int left, int right) {
    if (left < 0 || right < 0 || left >= areaCount || right >= areaCount || left == right) return;
    if (IsAdjoin(left, right) && IsAdjoin(right, left)) return;
    Rows rows = Unpack(this);
    if (!IsAdjoin(left, right)) rows[left].push_back(right);
    if (!IsAdjoin(right, left)) rows[right].push_back(left);
    Replace(this, rows);
}

void CScene::DelAdjoin(int left, int right) {
    if (left < 0 || right < 0 || left >= areaCount || right >= areaCount || left == right) return;
    if (!IsAdjoin(left, right) && !IsAdjoin(right, left)) return;
    Rows rows = Unpack(this);
    rows[left].erase(std::remove(rows[left].begin(), rows[left].end(), right), rows[left].end());
    rows[right].erase(std::remove(rows[right].begin(), rows[right].end(), left), rows[right].end());
    Replace(this, rows);
}

bool CScene::IsAdjoin(int left, int right) {
    return Contains(this, adjoinRaw, left, right);
}

bool CScene::CheckAdjacent(int left, int right) {
    return Contains(this, adjoin, left, right);
}
"############], after: r############"bool ValidArea(const CScene *scene, const int *packed, int id) {
    return packed && packed[0] == scene->areaCount && id >= 0 && id < scene->areaCount;
}

const int *Begin(const int *packed, int id) {
    return packed + packed[0] + 2 + packed[id + 1];
}

const int *End(const int *packed, int id) {
    return packed + packed[0] + 2 + packed[id + 2];
}

Rows Unpack(const CScene *scene) {
    Rows rows(scene->areaCount);
    if (scene->adjoinRaw && scene->adjoinRaw[0] == scene->areaCount) {
        for (int id = 0; id < scene->areaCount; ++id)
            rows[id].assign(Begin(scene->adjoinRaw, id), End(scene->adjoinRaw, id));
    }
    return rows;
}

bool Enabled(const CScene *scene, int id) {
    return id >= 0 && static_cast<size_t>(id) < scene->areaList.size()
        && scene->areaList[id] && scene->areaList[id]->info.enable;
}

int *ActiveRows(const CScene *scene, const Rows &raw) {
    Rows rows(raw.size());
    for (size_t id = 0; id < raw.size(); ++id) {
        if (!Enabled(scene, static_cast<int>(id))) continue;
        for (int neighbor : raw[id]) if (Enabled(scene, neighbor)) rows[id].push_back(neighbor);
    }
    return Pack(rows);
}

Rows incomingRows, incidentRows;
const CScene *directionalOwner = nullptr;
const int *directionalBuffer = nullptr;

void RefreshDirectionalRows(const CScene *scene) {
    incomingRows.assign(std::max(0, scene->areaCount), {});
    incidentRows.assign(incomingRows.size(), {});
    if (scene->adjoin && scene->adjoin[0] == scene->areaCount) {
        for (int from = 0; from < scene->areaCount; ++from) {
            incidentRows[from].insert(incidentRows[from].end(), Begin(scene->adjoin, from), End(scene->adjoin, from));
            for (const int *to = Begin(scene->adjoin, from); to != End(scene->adjoin, from); ++to) {
                incomingRows[*to].push_back(from);
                incidentRows[*to].push_back(from);
            }
        }
        for (auto &row : incidentRows) {
            std::sort(row.begin(), row.end());
            row.erase(std::unique(row.begin(), row.end()), row.end());
        }
    }
    directionalOwner = scene;
    directionalBuffer = scene->adjoin;
}

void Replace(CScene *scene, const Rows &rows) {
    std::unique_ptr<int[]> raw(Pack(rows));
    std::unique_ptr<int[]> active(ActiveRows(scene, rows));
    delete[] scene->adjoinRaw;
    delete[] scene->adjoin;
    scene->adjoinRaw = raw.release();
    scene->adjoin = active.release();
    RefreshDirectionalRows(scene);
    ResetFogOfWarCache();
}

bool Contains(const CScene *scene, const int *packed, int from, int to) {
    return ValidArea(scene, packed, from) && to >= 0 && to < scene->areaCount
        && std::find(Begin(packed, from), End(packed, from), to) != End(packed, from);
}
}

bool ValidateMapAdjacencyAsset(int mapId) {
    char name[64];
    snprintf(name, sizeof(name), "area%d.bin", mapId);
    const char *path = GetPath(name, nullptr);
    ecFile file;
    int count = 0;
    if (!path || !file.Open(path, "rb") || !file.Read(&count, sizeof(count))
        || count <= 0 || count > SHRT_MAX) return false;
    Rows rows;
    return LoadRows(mapId, count, rows);
}

void CScene::NewAdjoin() {
    Replace(this, Rows(std::max(0, areaCount)));
}

void CScene::LoadAdjoin(int mapId) {
    Rows rows;
    if (!LoadRows(mapId, areaCount, rows)) {
        WriteNativeLog("Adjacency", "Rejected invalid adjion%d.bin for %d areas", mapId, areaCount);
        NewAdjoin();
        return;
    }
    Replace(this, rows);
}

void CScene::InitAreas(int mapId, const char *areasEnable) {
    LoadAreaTax(mapId);
    if (areasEnable) LoadAreaEnable(areasEnable);
    std::unique_ptr<int[]> active(ActiveRows(this, Unpack(this)));
    delete[] adjoin;
    adjoin = active.release();
    RefreshDirectionalRows(this);
    ResetFogOfWarCache();
}

void CScene::SaveAdjoin(int mapId) {
    const Rows rows = Unpack(this);
    bool extended = false;
    int total = 0;
    for (const auto &row : rows) {
        extended = extended || row.size() > LegacySlots;
        total += static_cast<int>(row.size());
    }
    std::vector<int> words;
    if (extended) {
        words = {ExtendedMarker, areaCount, total, 0};
        int offset = 0;
        for (const auto &row : rows) {
            offset += static_cast<int>(row.size());
            words.push_back(offset);
        }
        for (const auto &row : rows) words.insert(words.end(), row.begin(), row.end());
    } else {
        words.push_back(areaCount);
        for (const auto &row : rows) {
            words.push_back(static_cast<int>(row.size()));
            words.insert(words.end(), row.begin(), row.end());
            words.insert(words.end(), LegacySlots - row.size(), -1);
        }
    }
    char name[64];
    snprintf(name, sizeof(name), "adjion%d.bin", mapId);
    const char *path = GetPath(name, nullptr);
    ecFile file;
    if (!path || words.size() > UINT32_MAX / sizeof(int) || !file.Open(path, "wb")
        || !file.Write(words.data(), static_cast<unsigned int>(words.size() * sizeof(int))))
        WriteNativeLog("Adjacency", "Failed to save %s", name);
}

void CScene::MakeAdjoin(int left, int right) {
    if (left < 0 || right < 0 || left >= areaCount || right >= areaCount || left == right) return;
    if (IsAdjoin(left, right) && IsAdjoin(right, left)) return;
    Rows rows = Unpack(this);
    if (!IsAdjoin(left, right)) rows[left].push_back(right);
    if (!IsAdjoin(right, left)) rows[right].push_back(left);
    Replace(this, rows);
}

void CScene::DelAdjoin(int left, int right) {
    if (left < 0 || right < 0 || left >= areaCount || right >= areaCount || left == right) return;
    if (!IsAdjoin(left, right) && !IsAdjoin(right, left)) return;
    Rows rows = Unpack(this);
    rows[left].erase(std::remove(rows[left].begin(), rows[left].end(), right), rows[left].end());
    rows[right].erase(std::remove(rows[right].begin(), rows[right].end(), left), rows[right].end());
    Replace(this, rows);
}

bool CScene::IsAdjoin(int left, int right) {
    return Contains(this, adjoinRaw, left, right);
}

bool CScene::CheckAdjacent(int left, int right) {
    // Planning movement reuse validates this directed edge once per entry.
    return Contains(this, adjoin, left, right);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/NativeAdjacency.cpp", before: &[r############"int CScene::GetNumAdjacentAreas(int areaId) {
    return ValidArea(this, adjoin, areaId) ? adjoin[areaId + 2] - adjoin[areaId + 1] : 0;
}
"############], after: r############"int CScene::GetNumAdjacentAreas(int areaId) {
    // GetOutgoingAdjacentAreaIDs preserves this validated row and its native order.
    return ValidArea(this, adjoin, areaId) ? adjoin[areaId + 2] - adjoin[areaId + 1] : 0;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/NativeAdjacency.cpp", before: &[r############"int CScene::GetAdjacentAreaID(int areaId, int index) {
    if (index < 0 || index >= GetNumAdjacentAreas(areaId)) return -1;
    return Begin(adjoin, areaId)[index];
}
"############], after: r############"int CScene::GetAdjacentAreaID(int areaId, int index) {
    // AI traversal borrows this same directed row without repeating index checks.
    if (index < 0 || index >= GetNumAdjacentAreas(areaId)) return -1;
    return Begin(adjoin, areaId)[index];
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/NativeAdjacency.cpp", before: &[r############"    return id >= 0 && static_cast<size_t>(id) < areaList.size() ? areaList[id] : nullptr;
}
"############], after: r############"    return id >= 0 && static_cast<size_t>(id) < areaList.size() ? areaList[id] : nullptr;
}

OutgoingAdjacentAreaIDs GetOutgoingAdjacentAreaIDs(const CScene *scene, int areaId) {
    if (!scene || !ValidArea(scene, scene->adjoin, areaId)) return {nullptr,0};
    const int count=scene->adjoin[areaId+2]-scene->adjoin[areaId+1];
    return count>0 ? OutgoingAdjacentAreaIDs{Begin(scene->adjoin,areaId),count} :
        OutgoingAdjacentAreaIDs{nullptr,0};
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/NativeAdjacency.h", before: &[r############"struct CScene;
const std::vector<int>& GetIncomingAdjacentAreaIDs(const CScene *scene, int areaId);
"############], after: r############"struct CScene;
// Borrow only during a synchronous traversal; rebuilding adjacency replaces storage.
struct OutgoingAdjacentAreaIDs {
    const int *data;
    int count;
    const int *begin() const { return data; }
    const int *end() const { return data ? data+count : data; }
};
OutgoingAdjacentAreaIDs GetOutgoingAdjacentAreaIDs(const CScene *scene, int areaId);
const std::vector<int>& GetIncomingAdjacentAreaIDs(const CScene *scene, int areaId);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"#include "../MapPerformance.h"
#include <algorithm>
"############], after: r############"#include "../MapPerformance.h"
#include "../MapAreaSpatialIndex.h"
#include "easytech/WorldWrap.h"
#include <cmath>
#include <limits>
#include <algorithm>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"    bool active = false;
    std::uint64_t used = 0, mobilizeRevision = 0;
    PlanningDependency dependency;
    std::vector<std::pair<int,RoadNode>> nodes;
    std::unordered_map<int,RoadNode> estimates;
"############], after: r############"    bool active = false;
    std::uint64_t used = 0, mobilizeRevision = 0, revision = 0;
    PlanningDependency dependency;
    std::vector<std::pair<int,RoadNode>> nodes;
    MapAreaSpatialIndex positions;
    std::unordered_map<int,RoadNode> estimates;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"std::map<CArmy *, Road> roads;
CCountry *owner = nullptr;
std::uint64_t roadEpoch = 0, roadClock = 0;
struct FrontHint { int area, weight; };
std::vector<FrontHint> frontHints;
"############], after: r############"std::map<CArmy *, Road> roads;
size_t roadCells=0, estimateCells=0;
void EraseRoad(std::map<CArmy *,Road>::iterator entry) {
    roadCells-=entry->second.nodes.size();estimateCells-=entry->second.estimates.size();roads.erase(entry);
}
void ClearRoads() { roads.clear();roadCells=estimateCells=0; }
CCountry *owner = nullptr;
std::string ownerId;
std::uint64_t roadEpoch = 0, roadClock = 0, roadRevision = 0;
struct ArrivalCache {
    struct Row { std::uint64_t revision=0,changed=0; std::vector<int> times; };
    std::map<CArmy *,Row> rows;
    std::vector<std::pair<CArmy *,std::uint64_t>> roads;
    std::vector<int> times;
    std::vector<std::pair<CArmy *,std::uint64_t>> fastest;
    std::vector<std::uint64_t> stamps;
    std::uint64_t generation=1;
};
ArrivalCache goalArrivals[2];
void ClearArrivals() { for(auto &cached:goalArrivals) { cached.rows.clear();cached.roads.clear();cached.times.clear();cached.fastest.clear();cached.stamps.clear();cached.generation=1; } }
struct FrontHint {
    int area, weight;
    bool operator==(const FrontHint &other) const { return area==other.area&&weight==other.weight; }
};
std::vector<FrontHint> frontHints;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"int Strength(CArea *area) { int n = 0; if (area) for (int i=0;i<area->armyCount;++i) n = std::min(10000000, n + ArmyPower(area->GetArmy(i))); return n; }
std::string Identity(CArmy *army) {
    if (const char *id = GetArmyInstanceId(army)) return id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const char *id = GetArmyInstanceId(army); return id ? id : "";
}
bool Hostile(CCountry *country, CArea *area) {
    return area && area->country && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country));
}
Road &Routes(CArmy *army) {
    const int source = PlanningArmyArea(army);
    const int budget=army->basicAbilities?static_cast<int>(std::min(1000000LL,std::max(0,army->basicAbilities->movement)*2LL)):0;
    if(!roads.count(army)&&roads.size()>=512) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        roads.erase(oldest);
    }
    auto &road = roads[army];
    road.used=++roadClock;
    if (road.source == source && road.budget==budget && road.movement==army->movement &&
        road.active==army->active && road.dependency.Valid()) return road;
    PlanningReadScope read(road.dependency);
    WatchPlanningRules();
    road.source = source; road.budget=budget; road.nodes.clear(); road.estimates.clear();
    road.movement=army->movement;road.active=army->active;
    road.mobilizeRevision=0;
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    PlanningArea(source);
    const auto ability = army->basicAbilities;
    static thread_local std::vector<RoadNode> nodes;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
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
        CArea *from = PlanningArea(current);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int i=0;i<g_Scene.GetNumAdjacentAreas(current);++i) {
            int next = g_Scene.GetAdjacentAreaID(current,i);
            CArea *to = PlanningArea(next);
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
    return road;
}
RoadNode RouteTo(CArmy *army,int target) {
    auto &road=Routes(army);
    auto reached=std::lower_bound(road.nodes.begin(),road.nodes.end(),target,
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"    if(road.source<0||target<0)return best;
    const float distance=g_Scene.GetTwoAreasDistance(road.source,target);
    float closest=distance;
    for(const auto &entry:road.nodes) {
        const auto &node=entry.second;
        if(node.step<0)continue;
        const float remaining=g_Scene.GetTwoAreasDistance(entry.first,target);
        if(remaining>=closest)continue;
        closest=remaining;best=node;
        // Outside the search window this is only a direction/ETA estimate.
"############], after: r############"    if(road.source<0||target<0)return best;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"    }
    road.estimates[target]=best;return best;
}
const std::vector<FrontHint> &Fronts() {
    const auto plan=longCampaigns.find(owner->id);
    const int target=plan==longCampaigns.end()?-1:plan->second.target;
    const int destination=plan==longCampaigns.end()?-1:plan->second.destination;
    if(frontTarget==target&&frontDestination==destination&&frontDependency.Valid())return frontHints;
    PlanningReadScope read(frontDependency);WatchPlanningGoals();WatchPlanningBudget();
    frontTarget=target;frontDestination=destination;frontHints.clear();++frontRevision;
    std::set<int> candidates,occupied;
    if(target>=0)candidates.insert(target);
    if(destination>=0)candidates.insert(destination);
    for(const auto &entry:PlanningArmies())occupied.insert(entry.second);
    // Inspect occupied stacks and their border edges, not a whole-map route search.
    for(int id:occupied) {
        CArea *area=PlanningArea(id);if(!area||!area->info.enable)continue;
        if(area->country==owner) {
            for(int n=0;n<g_Scene.GetNumAdjacentAreas(id);++n) {
                CArea *next=PlanningArea(g_Scene.GetAdjacentAreaID(id,n));
                if(next&&next->info.enable&&Hostile(owner,next))candidates.insert(next->id);
            }
        } else if(IsEnemy(owner,area)) {
            for(int n=0;n<g_Scene.GetNumAdjacentAreas(id);++n) {
                CArea *next=PlanningArea(g_Scene.GetAdjacentAreaID(id,n));
                if(next&&next->info.enable&&next->country==owner){candidates.insert(id);break;}
            }
        }
    }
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
    return frontHints;
}
bool MobilizeRear(CArmy *army,int &target,int &bonus) {
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       IsLowHealth(army,0.25f)||OperationAssigned(army))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    // Units already able to engage use their local combat/positioning planner.
    if(!PlanningAttackTargets(owner,army,source).empty())return false;
    const auto &fronts=Fronts();
    auto &road=Routes(army);
    if(road.mobilizeRevision!=frontRevision) {
        road.mobilizeStep=-1;road.mobilizeBonus=0;road.mobilizeRevision=frontRevision;
        std::vector<std::pair<long long,int>> candidates;
        for(const auto &front:fronts) {
            const int distance=std::max(0,static_cast<int>(g_Scene.GetTwoAreasDistance(sourceId,front.area)));
            candidates.emplace_back(front.weight*1024LL/(100+distance),front.area);
        }
        std::stable_sort(candidates.begin(),candidates.end(),[](const std::pair<long long,int> &a,const std::pair<long long,int> &b){return a.first!=b.first?a.first>b.first:a.second<b.second;});
        if(candidates.size()>8)candidates.resize(8);
        long long best=0;
        for(const auto &candidate:candidates) {
            const auto route=RouteTo(army,candidate.second);
            if(route.step<0||!g_Scene.CheckMoveable(sourceId,route.step,source->GetArmyIdx(army)))continue;
            const long long score=candidate.first*1024/(100+route.time);
            if(score<=best)continue;
            best=score;road.mobilizeStep=route.step;
            // Cover the ordinary transit cost so a quiet rear tile does not beat
            // useful redeployment solely because reaching the front takes movement.
            road.mobilizeBonus=360+GetArmyTransitionMovementCost(army,sourceId,route.step)*20+
                std::min(360,ArmyPower(army)/2);
        }
    }
    target=road.mobilizeStep;bonus=road.mobilizeBonus;
    return target>=0;
}
struct Choice { CampaignGoal goal; std::vector<int> targets; int time=Unreachable,target=-1; };
Choice Evaluate(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    Choice result; result.goal=goal; result.targets=CampaignGoalTargets(country,goal);
    if (CampaignGoalDone(country,goal)) return result;
    long long sequential=0,bestPriority=-1; int first=Unreachable,slowest=0;
    for (int target:result.targets) {
        auto current=longCampaigns.find(country->id);
        if(current!=longCampaigns.end()&&current->second.avoidTarget==target&&Round()<current->second.avoidUntil){slowest=Unreachable;continue;}
        int arrival=Unreachable;
        for (CArmy *unit:units) if (unit->basicAbilities->canOccupy || !goal.armies.empty() ||
            (!goal.enemy.empty() && g_GameManager.FindCountry(goal.enemy.c_str())->defeatType==ARMY))
            arrival=std::min(arrival,RouteTo(unit,target).time);
        if (arrival==Unreachable) { slowest=Unreachable; continue; }
        sequential+=arrival; slowest=std::max(slowest,arrival);
        first=std::min(first,arrival);
        const long long priority=(160LL+AreaObjectiveValue(country,g_Scene.GetArea(target)))*1000/(100+arrival);
        if(priority>bestPriority){bestPriority=priority;result.target=target;}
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
void Log(const CampaignState &plan,const char *event) {
"############], after: r############"    }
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
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&
                DefenseAllowsDeparture(area,{army});
            unit.power=unit.eligible?ArmyPower(army):0;
        }
        DirtyCampaignUnits().erase(army);
    }
}
void Log(const CampaignState &plan,const char *event) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"void ResetLongCampaigns() {
    longCampaigns.clear();roads.clear();frontHints.clear();frontDependency.Clear();
    owner=nullptr;roadEpoch=roadClock=frontRevision=0;frontTarget=frontDestination=-1;settled=true;
}
"############], after: r############"void ResetLongCampaigns() {
    longCampaigns.clear();ClearRoads();ClearArrivals();frontHints.clear();frontDependency.Clear();
    ClearCampaignRoster();
    owner=nullptr;ownerId.clear();roadEpoch=roadClock=frontRevision=0;frontTarget=frontDestination=-1;settled=true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"void BeginCampaign(CCountry *country) {
    MAP_TIMING_SCOPE("ai-campaign");
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { roads.clear();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if (!settled && !newRound) return;
    settled=false;
    if(newRound&&plan.stalls>=3) {
        plan.avoidTarget=plan.target;plan.avoidUntil=Round()+2;plan.target=-1;plan.assignments.clear();plan.stalls=0;
        Log(plan,"blocked_target");
    }
    std::map<std::string,CArmy *> live;
    std::vector<CArmy *> units;
    for (const auto &entry:PlanningArmies()) {
        CArmy *army=entry.first; CArea *area=g_Scene.GetArea(entry.second);
        if (!army || army->country!=country || !area || area->country!=country || army->hp<=0 || !army->basicAbilities) continue;
        const char *id=GetArmyInstanceId(army); if(id) {auto inserted=live.emplace(id,army);if(!inserted.second)inserted.first->second=nullptr;}
        if (IsConquestScenarioArmyMovementBlocked(army,area->id) || IsLowHealth(army,0.25f)) continue;
        if (!DefenseAllowsDeparture(area,{army})) continue;
        units.push_back(army);
    }
    units.erase(std::remove_if(units.begin(),units.end(),[&](CArmy *army){const char *id=GetArmyInstanceId(army);return id&&live[id]!=army;}),units.end());
    std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){
        const char *x=GetArmyInstanceId(a),*y=GetArmyInstanceId(b);
        const bool committedA=x&&plan.assignments.count(x),committedB=y&&plan.assignments.count(y);
        if(committedA!=committedB)return committedA;
        if(ArmyPower(a)!=ArmyPower(b))return ArmyPower(a)>ArmyPower(b);
        const int aa=PlanningArmyArea(a),bb=PlanningArmyArea(b);
        return aa!=bb?aa<bb:g_Scene.GetArea(aa)->GetArmyIdx(a)<g_Scene.GetArea(bb)->GetArmyIdx(b);
    });
    if(units.size()>MaxPlanners)units.resize(MaxPlanners);
    for(auto it=roads.begin();it!=roads.end();) {
        if(!PlanningArmies().count(it->first)||it->first->country!=country)it=roads.erase(it);else ++it;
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
    if(plan.stalls==2&&newRound){plan.assignments.clear();++plan.repairs;roads.clear();Log(plan,"repair");}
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

bool CampaignAllows(CArmy *army,int target) {
    if(!owner||army->country!=owner)return true;
    auto p=longCampaigns.find(owner->id);if(p==longCampaigns.end())return true;
    const char *id=GetArmyInstanceId(army);auto order=id?p->second.assignments.find(id):p->second.assignments.end();
    if(order==p->second.assignments.end())return true;
    if(target==order->second.target)return true;
    CArea *area=g_Scene.GetArea(target);
    if(area&&area->country==owner&&DefenseNeed(owner,target)>0)return true;
    // Operations already enforce a two-turn approach and simulate the whole force.
    // The campaign's solo breach estimate must not veto a cooperative local attack.
    // Continuing the strategic target is rewarded by its value-based bonus below.
    return Hostile(owner,area);
}
int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(owner->id);if(p==longCampaigns.end())return 0;
    const char *id=GetArmyInstanceId(army);auto a=id?p->second.assignments.find(id):p->second.assignments.end();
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
    auto p=longCampaigns.find(owner->id);if(p==longCampaigns.end())return false;
    const char *id=GetArmyInstanceId(army);auto a=id?p->second.assignments.find(id):p->second.assignments.end();
    if(a==p->second.assignments.end())return MobilizeRear(army,target,bonus);
    if(a->second.role==CampaignRole::Fire) {
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(a->second.target);
        if(source&&objective&&objective->armyCount>0&&PlanningAttackReach(owner,army,source,objective))return false;
    }
    const auto route=RouteTo(army,a->second.target);target=route.step;
    bonus=std::min(1000,160+AreaObjectiveValue(owner,g_Scene.GetArea(a->second.target))/4);return target>=0;
}
"############], after: r############"void BeginCampaign(CCountry *country) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.h", before: &[r############"#pragma once
#include <map>
"############], after: r############"#pragma once
#include <array>
#include <map>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.h", before: &[r############"bool CampaignAllows(CArmy *army, int target);
int CampaignTargetBonus(CArmy *army, int target);
bool CampaignMove(CArmy *army, int &target, int &bonus);
int CampaignRecruitmentNeed(CCountry *country, int area);
"############], after: r############"bool CampaignAllows(CArmy *army, int target);
bool CampaignAllowsAllAt(int target);
int CampaignTargetBonus(CArmy *army, int target);
bool CampaignMove(CArmy *army, int &target, int &bonus);
std::array<int,4> ReadCampaignMoveInputs(CArmy *army);
void RefreshCampaignMoveInputs(CCountry *country);
int CampaignRecruitmentNeed(CCountry *country, int area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaignGoals.cpp", before: &[r############"namespace {
int Round() { return g_GameManager.currentTurnNumMinusOne + 1; }
"############], after: r############"namespace {
struct CachedCountryTargets {
    PlanningDependency dependency;
    std::vector<int> ids;
    int defeatType=-1;
};
std::map<CCountry *,CachedCountryTargets> countryTargets;
std::uint64_t targetsEpoch=0;
int Round() { return g_GameManager.currentTurnNumMinusOne + 1; }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaignGoals.cpp", before: &[r############"std::vector<int> CampaignGoalTargets(CCountry *country, const CampaignGoal &goal) {
    std::set<int> ids;
    CCountry *enemy = goal.enemy.empty() ? nullptr : g_GameManager.FindCountry(goal.enemy.c_str());
    std::set<int> candidates(goal.areas.begin(),goal.areas.end());
    if(enemy)candidates.insert(enemy->areaIdList.begin(),enemy->areaIdList.end());
    if(!goal.armies.empty())for(const auto &entry:PlanningArmies()) {
        const char *key=GetArmyInstanceId(entry.first);
        if(key&&std::find(goal.armies.begin(),goal.armies.end(),key)!=goal.armies.end())candidates.insert(entry.second);
    }
    for (int id:candidates) {
"############], after: r############"std::vector<int> CampaignGoalTargets(CCountry *country, const CampaignGoal &goal) {
    std::vector<int> ids;
    CCountry *enemy = goal.enemy.empty() ? nullptr : g_GameManager.FindCountry(goal.enemy.c_str());
    if(enemy&&goal.areas.empty()&&goal.armies.empty()) {
        if(targetsEpoch!=PlanningEpoch()) { countryTargets.clear();targetsEpoch=PlanningEpoch(); }
        auto &cached=countryTargets[enemy];
        if(cached.defeatType==enemy->defeatType&&cached.dependency.Valid())return cached.ids;
        PlanningReadScope read(cached.dependency);WatchPlanningGoals();WatchPlanningRules();
        cached.defeatType=enemy->defeatType;cached.ids.clear();
        for(int id:enemy->areaIdList) {
            CArea *area=enemy->defeatType==ARMY?PlanningArea(id):g_Scene.GetArea(id);
            if(!area||!area->info.enable||area->country!=enemy)continue;
            const bool wanted=enemy->defeatType==ARMY?area->armyCount>0:IsDefeatRelevantArea(enemy,area);
            if(wanted&&area->country!=country&&!IsFriendly(country,area)&&
               CanCountryOccupyTerritory(country,area->country,IsDiplomacyAiControlled(country)))cached.ids.push_back(id);
        }
        std::sort(cached.ids.begin(),cached.ids.end());
        cached.ids.erase(std::unique(cached.ids.begin(),cached.ids.end()),cached.ids.end());
        return cached.ids;
    }
    std::vector<int> candidates(goal.areas.begin(),goal.areas.end());
    if(enemy)candidates.insert(candidates.end(),enemy->areaIdList.begin(),enemy->areaIdList.end());
    if(!goal.armies.empty())for(const auto &entry:PlanningArmies()) {
        const char *key=GetArmyInstanceId(entry.first);
        if(key&&std::find(goal.armies.begin(),goal.armies.end(),key)!=goal.armies.end())candidates.push_back(entry.second);
    }
    std::sort(candidates.begin(),candidates.end());
    candidates.erase(std::unique(candidates.begin(),candidates.end()),candidates.end());
    for (int id:candidates) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaignGoals.cpp", before: &[r############"        if (wanted && area->country != country && !IsFriendly(country, area) &&
            CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country))) ids.insert(id);
    }
    return {ids.begin(), ids.end()};
}
"############], after: r############"        if (wanted && area->country != country && !IsFriendly(country, area) &&
            CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country))) ids.push_back(id);
    }
    return ids;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"#include "../NativeAdjacency.h"
#include <algorithm>
"############], after: r############"#include "../NativeAdjacency.h"
#include "../MapPerformance.h"
#include <algorithm>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
    int best = 20;
"############], after: r############"bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    MAP_TIMING_SCOPE("ai-cards");
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
    std::vector<int> candidateAreas;
    bool areasReady=false;
    int best = 20;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICardPlanning.cpp", before: &[r############"        }
        for (int areaId : country->areaIdList) {
            CArea *area = g_Scene.GetArea(areaId);
"############], after: r############"        }
        if(!areasReady) {
            for(int area:country->areaIdList)
                if(!campaignOnly||DefenseNeed(country,area)>0||CampaignRecruitmentNeed(country,area)>0)candidateAreas.push_back(area);
            areasReady=true;
        }
        for (int areaId : candidateAreas) {
            CArea *area = g_Scene.GetArea(areaId);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIGoals.cpp", before: &[r############"#include "../DiplomacySystem.h"
#include <algorithm>
"############], after: r############"#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
#include <algorithm>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIGoals.cpp", before: &[r############"    if (priorities.Valid()) return;
    PlanningReadScope scope(priorities);
    WatchPlanningGoals(); WatchPlanningBudget(); ++priorityRevision;
    areaValues.assign(g_Scene.GetNumAreas(), 0); economicValues.assign(areaValues.size(), 0); armyValues.clear(); attackValues.clear();
"############], after: r############"    if (priorities.Valid()) return;
    MAP_TIMING_SCOPE("ai-victory-priorities");
    PlanningReadScope scope(priorities);
    WatchPlanningGoals(); WatchPlanningBudget();
    const auto previousAreas=areaValues, previousEconomy=economicValues;
    areaValues.assign(g_Scene.GetNumAreas(), 0); economicValues.assign(areaValues.size(), 0); armyValues.clear(); attackValues.clear();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIGoals.cpp", before: &[r############"    }
}
"############], after: r############"    }
    // Unit movement and ordinary captures often leave every strategic site
    // value unchanged. Do not force a full-map objective rebuild in that case.
    if(previousAreas!=areaValues||previousEconomy!=economicValues)++priorityRevision;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"#include <unordered_map>

"############], after: r############"#include <unordered_map>
#include <unordered_set>
#include <deque>

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"    int index = 0, position = -1, staging = -1, step = -1, round = 0, remaining = 0;
};
"############], after: r############"    int index = 0, position = -1, staging = -1, step = -1, round = 0, remaining = 0;
    int pressure = 0;
    bool operator==(const Participant &other) const {
        return std::tie(source,army,index,position,staging,step,round,remaining,pressure)==
               std::tie(other.source,other.army,other.index,other.position,other.staging,other.step,other.round,other.remaining,other.pressure);
    }
};
// Expansion selects one unit. Keep that common result inline when ranking and
// copying cached operations; cooperative assaults retain their complete roster.
class OperationUnits {
    Participant single{};
    std::vector<Participant> multiple;
    bool occupied=false;
public:
    bool empty() const { return !occupied; }
    size_t size() const { return multiple.empty() ? (occupied ? 1 : 0) : multiple.size(); }
    const Participant *begin() const { return multiple.empty() ? &single : multiple.data(); }
    const Participant *end() const { return begin()+size(); }
    const Participant &front() const { return *begin(); }
    const Participant &operator[](size_t index) const { return begin()[index]; }
    void push_back(const Participant &unit) {
        if(!occupied) { single=unit;occupied=true;return; }
        if(multiple.empty()) { multiple.reserve(2);multiple.push_back(single); }
        multiple.push_back(unit);
    }
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"    bool defense = false, deployment = false;
    std::vector<Participant> units;
};
"############], after: r############"    bool defense = false, deployment = false;
    OperationUnits units;
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"CCountry *planningCountry = nullptr;
std::map<CArmy *, Order> orders;
std::map<CArmy *, Order> garrisons;
std::map<int, int> recruitment;
std::map<CArmy *, int> opportunities;
std::map<int, CArmy *> firstStrikes;
"############], after: r############"CCountry *planningCountry = nullptr;
struct OperationArmyState {
    std::uint64_t generation=0;
    Order order;
    int opportunity=0;
    bool assigned=false;
};
std::unordered_map<CArmy *,OperationArmyState> operationArmies;
std::uint64_t operationGeneration=0,operationEpoch=0;
void ResetOperationState() {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"    PlanningDependency routeDependency;
    struct Position { int phase, id, remaining, step, staging; };
    std::vector<Position> route;
    std::unordered_map<int, Participant> attacks, deployments;
    std::uint64_t used = 0;
};
"############], after: r############"    PlanningDependency routeDependency;
    struct Position { int phase, id, remaining, step, staging, uses; };
    std::vector<Position> route;
    std::unordered_map<int, Participant> attacks, deployments;
    std::uint64_t used = 0, revision = 0;
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"std::uint64_t approachEpoch = 0, approachClock = 0;
size_t approachRouteCells = 0;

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

void FindApproaches(CArea *source, int index, std::map<int, std::vector<Participant>> &targets,
                    std::map<int, std::vector<Participant>> &deployments) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) return;
    if (IsConquestScenarioArmyMovementBlocked(army, source->id)) {
        if (InitialRequiredDefense(source->country, source->id)>0) {
            Participant unit; unit.source=source; unit.army=army; unit.index=index;
            unit.position=unit.staging=source->id;
            deployments[source->id].push_back(unit);
        }
        return;
    }
    if (approachEpoch != PlanningEpoch()) { approachCache.clear(); approachRouteCells=0; approachEpoch = PlanningEpoch(); }
    if (!approachCache.count(army) && approachCache.size() >= 512) {
        auto oldest = std::min_element(approachCache.begin(), approachCache.end(),
            [](const std::pair<CArmy *const, Approaches> &a, const std::pair<CArmy *const, Approaches> &b) { return a.second.used < b.second.used; });
        approachRouteCells-=oldest->second.route.size();approachCache.erase(oldest);
    }
    auto &cached = approachCache[army]; cached.used = ++approachClock;
    if (cached.dependency.Valid()) {
        for (const auto &entry : cached.attacks) { auto unit = entry.second; unit.index = index; targets[entry.first].push_back(unit); }
        for (const auto &entry : cached.deployments) { auto unit = entry.second; unit.index = index; deployments[entry.first].push_back(unit); }
        return;
    }
    PlanningReadScope scope(cached.dependency);
    MAP_TIMING_SCOPE("ai-approaches");
    PlanningArea(source->id); WatchPlanningRules();
    if(!cached.routeDependency.Valid()) {
    PlanningReadScope routeRead(cached.routeDependency);
    PlanningArea(source->id);WatchPlanningRules();
    approachRouteCells-=cached.route.size();cached.route.clear();
    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> remaining, steps, staging;
    static thread_local std::vector<unsigned int> seen;
    static thread_local unsigned int generation = 0;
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
        CArea *position = g_Scene.GetArea(id);WatchPlanningMovement(id);
        if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
        cached.route.push_back({phase,id,left,steps[key],staging[key]});
        if (round == 0) {
            offer(1, id, NextTurnMovement(army, position), steps[key], id);
            // Keep waiting routes separate: moving now has more arrival movement,
            // but must not erase a route that needs no deployment this turn.
            if(id==source->id)offer(2,id,NextTurnMovement(army,source),-1,id);
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(id); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(id, i);
            if (!CanPlanMoveTo(id, next, index, source->id)) continue;
            CArea *destination = g_Scene.GetArea(next);
            int budget = left;
            if (!position->info.sea && destination->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport())
                budget = std::min(budget, NextTurnMovement(army, destination));
            offer(phase, next, budget - GetArmyTransitionMovementCost(army, id, next),
                  round==0&&steps[key]<0?next:steps[key], staging[key]);
        }
    }
    approachRouteCells+=cached.route.size();
    }
    // Threats and defensive assignments can change without changing movement.
    // Replay every reachable state in the original queue order before scoring.
    std::unordered_map<int, Participant> best, bestDeployment;
    for(const auto &node:cached.route) {
        const int id=node.id,left=node.remaining,round=std::min(node.phase,1);
        CArea *position=PlanningArea(id);
        const bool defensive = position->country == source->country && InitialRequiredDefense(source->country, id) > 0;
        const bool expansion = position->armyCount == 0 && position->country != source->country &&
            !IsFriendly(source->country, position) && army->basicAbilities->canOccupy &&
            CanCountryOccupyTerritory(source->country, position->country, IsDiplomacyAiControlled(source->country));
        if ((defensive && round < DefenseDeadline(source->country, id)) || expansion) {
            const auto found = bestDeployment.find(id);
            if (found == bestDeployment.end() || found->second.round > round ||
                (found->second.round == round && found->second.remaining < left)) {
                Participant unit; unit.source = source; unit.army = army; unit.index = index;
                unit.position = id; unit.staging = round ? node.staging : id; unit.step = node.step;
                unit.round = round; unit.remaining = left; bestDeployment[id] = unit;
            }
        }
        if (left > 0) for (int target : PlanningAttackTargets(source->country, army, position)) {
            auto found = best.find(target);
            const int safety = ExpectedEnemyPower(source->country, id);
            if (found != best.end() && (found->second.round < round ||
                (found->second.round == round && found->second.remaining * 80 -
                 ExpectedEnemyPower(source->country, found->second.position) >= left * 80 - safety))) continue;
            Participant unit;
            unit.source = source; unit.army = army; unit.index = index; unit.position = id;
            unit.staging = round == 0 ? id : node.staging;
            unit.step = node.step; unit.round = round; unit.remaining = left;
            best[target] = unit;
        }
    }
    if(approachRouteCells>262144) {
        approachRouteCells-=cached.route.size();cached.route.clear();cached.routeDependency.Clear();
    }
    for (const auto &entry : best) targets[entry.first].push_back(entry.second);
    for (const auto &entry : bestDeployment) deployments[entry.first].push_back(entry.second);
    if (best.size() + bestDeployment.size() <= 256) {
        cached.attacks = std::move(best); cached.deployments = std::move(bestDeployment);
    } else {
        cached.dependency.Clear(); cached.attacks.clear(); cached.deployments.clear();
    }
}

Operation EvaluateDeployment(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
    Operation result; result.target = target->id; result.deployment = true;
    result.defense = target->country == planningCountry;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) || !CampaignAllows(unit.army, target->id) || (result.defense && unit.army->HasCard(COMMANDER)) ||
            (!result.defense && !unit.army->basicAbilities->canOccupy);
    }), candidates.end());
    auto cost = [&](const Participant &unit) {
        const int mobility = (IsHighValue(unit.army) ? 180 + NextTurnMovement(unit.army, unit.source) * 35 : 0) +
            (IsRemote(unit.army) ? 160 : 0);
        const int departure = unit.source == target ? 0 : DepartureRisk(unit.source, unit.army);
        return (50 + mobility + unit.round * 100 + departure + (unit.source == target ? 0 : 60)) *
            100LL / std::max(1, ArmyPower(unit.army));
    };
    std::map<CArmy *, long long> costs;
    for (const auto &unit : candidates) costs[unit.army] = cost(unit);
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        const auto x = costs[a.army], y = costs[b.army];
        if (x != y) return x < y;
        return std::tie(a.source->id, a.index) < std::tie(b.source->id, b.index);
    });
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
    for (const auto &unit : candidates) {
        if (unit.source != target && arriving >= free) continue;
        result.units.push_back(unit); power += ArmyPower(unit.army);
        result.turns = std::max(result.turns, unit.round + 1);
        if (unit.source != target) {
            ++arriving;
            const int stationed = Strength(unit.source), unitPower = ArmyPower(unit.army);
            const int prior = leaving[unit.source->id];
            const int separate = std::max(0, DefenseLossValue(planningCountry, unit.source, stationed - unitPower) -
                DefenseLossValue(planningCountry, unit.source, stationed));
            const int combined = std::max(0, DefenseLossValue(planningCountry, unit.source, std::max(0, stationed - prior - unitPower)) -
                DefenseLossValue(planningCountry, unit.source, std::max(0, stationed - prior)));
            expense += DepartureRisk(unit.source, unit.army) + std::max(0, combined - separate) + unit.round * 80;
            leaving[unit.source->id] += unitPower;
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

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const std::set<CArmy *> &allocated) {
    MAP_TIMING_SCOPE("ai-coalition");
    Operation result; result.target = target->id;
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        const auto guard=garrisons.find(unit.army);
        bool counterattack=false;
        if(guard!=garrisons.end()&&guard->second.target==unit.source->id) {
            for(int round=0;round<DefenseDeadline(planningCountry,unit.source->id);++round)
                for(const auto &contact:EnemyContacts(unit.source->id,round))counterattack|=contact.source==target;
        }
        return (allocated.count(unit.army)&&!counterattack)||(!counterattack&&!CampaignAllows(unit.army,target->id));
    }), candidates.end());
    if (candidates.empty()) return result;
    std::map<CArmy *, int> fireOrder;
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
        const char *identity = GetArmyInstanceId(unit.army);
        const auto plan = identity ? armyPlans.find(identity) : armyPlans.end();
        if (plan != armyPlans.end() && plan->second.target == target->id) ++continuing;
    }
    if (!result.units.empty() && result.value > 0)
        result.value += std::min(180, result.value * continuing / static_cast<int>(result.units.size()) / 8);
    return result;
}
"############], after: r############"std::uint64_t approachEpoch = 0, approachClock = 0;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"namespace {
bool HasAvailableDraft(CCountry *country, CArea *area, bool navy) {
    for (CARD_ID id : AllCardTab[navy ? 1 : 0]) {
        if (!g_NationInfo.canUseCard[id]) continue;
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (card && country->CheckCardTargetArea(card, area->id)) return true;
    }
    return false;
}

void AddFrontlineRecruitment(CCountry *country) {
    MAP_TIMING_SCOPE("ai-front-recruitment");
    int budgets[2]{};
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(ability)budgets[card->type==NAVY_TYPE_CARD]=std::max(budgets[card->type==NAVY_TYPE_CARD],
            static_cast<int>(std::min(1000000LL,std::max(0,ability->movement)*2LL)));
    }
    // Route unmet frontier demand back to a usable production point, including empty cities.
    for (int id : country->areaIdList) {
        CArea *front = g_Scene.GetArea(id);
        if (!front || !front->info.enable || front->country != country) continue;
        int demand = 0;
        for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n) {
            CArea *target = g_Scene.GetAdjacentArea(id, n);
            if (!target || !target->info.enable || target->info.sea != front->info.sea) continue;
            if (IsEnemy(country, target) || (target->armyCount == 0 && target->country != country &&
                !IsFriendly(country, target) && CanCountryOccupyTerritory(country, target->country, IsDiplomacyAiControlled(country))))
                demand = std::max(demand, std::min(600, Strength(target) * 5 / 4 + 120));
        }
        if (demand == 0) continue;
        int available = std::max(0, Strength(front) - RequiredDefense(country, id));
        for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) {
            CArea *area = g_Scene.GetArea(incoming);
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
            CArea *area = g_Scene.GetArea(node.second);
            const int reserve = node.second == id ? 0 : std::max(0, Strength(area) - RequiredDefense(country, area->id));
            if (reserve >= demand) break;
            if (HasAvailableDraft(country, area, front->info.sea)) {
                recruitment[area->id] = std::max(recruitment[area->id], demand - reserve);
                break;
            }
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, area->id)) {
                CArea *next = g_Scene.GetArea(incoming);
                if (!next || !next->info.enable || next->country != country || next->info.sea != front->info.sea) continue;
                const int cost = node.first + GetAreaTransitionMovementCost(incoming, area->id);
                if(cost>budgets[front->info.sea?1:0])continue;
                auto known = distance.find(incoming);
                if (known != distance.end() && known->second <= cost) continue;
                distance[incoming] = cost; pending.emplace(cost, incoming);
            }
        }
    }
}
"############], after: r############"namespace {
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    planningCountry = country; orders.clear(); garrisons.clear(); recruitment.clear(); opportunities.clear(); firstStrikes.clear();
    std::map<int, std::vector<Participant>> targets;
    std::map<int, std::vector<Participant>> deployments;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (!source || !source->info.enable || source->country != country) continue;
        for (int i = 0; i < source->armyCount; ++i) FindApproaches(source, i, targets, deployments);
    }
    std::vector<Operation> ranked;
    std::map<int,Operation> initialAttacks;
    std::set<CArmy *> allocated;
    // Price the attacks before reserving guards, so a useful assault unit is not
    // treated as free merely because defense happens to run first.
    for(const auto &entry:targets) {
        auto operation=Evaluate(g_Scene.GetArea(entry.first),entry.second,allocated);
        for(const auto &unit:operation.units)opportunities[unit.army]=std::max(opportunities[unit.army],operation.value);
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
            UnitStrategicValue(unit.army)/4+opportunities[unit.army]/6;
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
    // Seed complete weighted rosters before measuring marginal combat benefit:
    // two guards may hold together although neither changes a lone-guard defeat.
    // Release actual surplus, then spend remaining troops on unresolved gaps.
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
    for(const auto &site:sites) {
        RecordDefenseAllocation(site.area,site.guards);
        for(const auto &unit:site.chosen) {
            Order order;order.target=site.area->id;order.step=unit.step;order.turns=unit.round+1;order.defense=true;
            order.bonus=std::min(10000,180+site.weight/site.turns);
            garrisons[unit.army]=order;orders[unit.army]=order;
        }
    }
    for (const auto &entry : deployments) {
        if(g_Scene.GetArea(entry.first)->country==country)continue;
        const auto operation = EvaluateDeployment(g_Scene.GetArea(entry.first), entry.second, allocated);
        if (operation.value > 0) ranked.push_back(operation);
    }
    for (const auto &entry : targets) {
        CArea *target = g_Scene.GetArea(entry.first);
        auto operation = sites.empty() ? std::move(initialAttacks.at(entry.first)) : Evaluate(target, entry.second, allocated);
        if (operation.value > 0) ranked.push_back(std::move(operation));
        else {
            int force = 0; for (const auto &unit : entry.second) force += ArmyPower(unit.army);
            const int need = std::min(600, std::max(0, Strength(target) * 5 / 4 - force));
            for (const auto &unit : entry.second)
                recruitment[unit.source->id] = std::max(recruitment[unit.source->id], need);
        }
    }
    std::stable_sort(ranked.begin(), ranked.end(), [](const Operation &a, const Operation &b) {
        return a.value != b.value ? a.value > b.value : a.target < b.target;
    });
    for (const auto &rank : ranked) {
        for (const auto &unit : rank.units)
            opportunities[unit.army] = std::max(opportunities[unit.army], rank.value);
        const auto &candidates = rank.deployment ? deployments[rank.target] : targets[rank.target];
        const bool changed = std::any_of(candidates.begin(),candidates.end(),[&](const Participant &unit){return allocated.count(unit.army)!=0;});
        const auto operation = !changed ? rank : rank.deployment
            ? EvaluateDeployment(g_Scene.GetArea(rank.target), candidates, allocated)
            : Evaluate(g_Scene.GetArea(rank.target), candidates, allocated);
        if (operation.value <= 0) continue;
        for (const auto &unit : operation.units) {
            Order order; order.target = operation.target; order.step = unit.step;
            order.bonus = std::min(10000, operation.value); order.turns = operation.turns; order.defense = operation.defense;
            garrisons.erase(unit.army);
            orders[unit.army] = order; allocated.insert(unit.army);
            if (!operation.deployment && !firstStrikes.count(order.target) && unit.round == 0 &&
                unit.position == unit.source->id && unit.army->active && unit.army->movement > 0 &&
                g_Scene.CheckAttackable(unit.source->id, order.target, unit.index)) firstStrikes[order.target] = unit.army;
            if (unit.source->id != order.target) AssignArmyObjective(unit.army, order.target, std::max(2, order.turns));
        }
    }
    AddFrontlineRecruitment(country);
}
bool GarrisonReserved(CArmy *army) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(order->second.turns==1||order->second.step>=0);
}
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
"############], after: r############"void BeginOperations(CCountry *country) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"        if(!area||area->country!=country||!next)continue;
        const int slot=area->GetArmyIdx(army);if(!g_Scene.CheckMoveable(from,order.step,slot))continue;
        const int value=ConstrainMoveValue(area,next,army,order.bonus);
"############], after: r############"        if(!area||area->country!=country||!next)continue;
        const int slot=area->GetArmyIdx(army);if(!PlanningCanMove(from,order.step,slot))continue;
        const int value=ConstrainMoveValue(area,next,army,order.bonus);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r############"int OperationAttackValue(CArmy *army, int target) {
    auto found = orders.find(army);
    if (found == orders.end() || found->second.target != target) return 0;
    const auto first = firstStrikes.find(target);
    return first == firstStrikes.end() || first->second == army ? found->second.bonus : found->second.bonus / 5;
}
int AssignedActionCost(CArmy *army, int destination) {
    int step=-1, value=0;
    if (CampaignMove(army, step, value) && destination != step && !CampaignAllows(army, destination)) return 500;
    const auto found = orders.find(army);
    if (found == orders.end() || destination == found->second.step || destination == found->second.target) return 0;
    if(!found->second.defense&&found->second.turns>1&&found->second.step<0)return 0;
    return found->second.defense ? found->second.bonus : found->second.bonus / 3;
}
int UnitBattleOpportunity(CArmy *army) {
    const auto found = opportunities.find(army);
    return found == opportunities.end() ? 0 : found->second;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    auto found = orders.find(army);
    if (found == orders.end() || found->second.step < 0) return false;
    target = found->second.step; value = found->second.bonus; return true;
}
bool OperationAssigned(CArmy *army) {
    if(!army||army->country!=planningCountry)return false;
    const auto found=orders.find(army);
    // A future assault without a move this turn must not immobilize the rear.
    return found!=orders.end()&&(found->second.defense||found->second.turns==1||found->second.step>=0);
}
void CommitOperationAction(CArmy *army, int target, bool attack) {
    auto found = orders.find(army);
    if (found == orders.end() || target != (attack ? found->second.target : found->second.step)) return;
    AssignArmyObjective(army, found->second.target, 2);
}
"############], after: r############"int OperationAttackValue(CArmy *army, int target) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.h", before: &[r############"#pragma once
struct CArmy;
"############], after: r############"#pragma once
#include <array>
struct CArmy;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.h", before: &[r############"bool OperationMove(CArmy *army, int &target, int &value);
bool OperationAssigned(CArmy *army);
"############], after: r############"bool OperationMove(CArmy *army, int &target, int &value);
std::array<int,12> ReadOperationMoveInputs(CArmy *army);
bool OperationAssigned(CArmy *army);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
"############], after: r############"#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../GameplayRulesInternal.h"
#include "../DiplomacySystem.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"#include "../MapAreaSpatialIndex.h"
#include <algorithm>
"############], after: r############"#include "../MapAreaSpatialIndex.h"
#include "../NativeAdjacency.h"
#include <algorithm>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"namespace {
struct State {
    std::uint64_t epoch = 1, clock = 0;
    bool reindex = true;
"############], after: r############"namespace {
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
    }
};
struct ArmyMovementWatch { int key=-1; ArmyMovementProfile value; };
// Movement profiles are independent; unit values keep complete source-area reads.
ArmyMovementProfile ReadArmyMovementProfile(CArmy *army,int id) {
    ArmyMovementProfile result;
    CArea *area=g_Scene.GetArea(id);
    result.source=id;result.owner=area->country;result.country=army->country;result.ability=army->basicAbilities;
    result.values={{army->hp,army->maxHp,army->movement,army->cards,army->level,army->exp,army->morale,army->moraleUpTurn,
                   result.ability?result.ability->movement:0}};
    result.direction=army->direction;result.enabled=area->info.enable;result.sea=area->info.sea;result.active=army->active;
    result.navy=army->IsNavy();result.transport=army->IsTransport();
    result.sailor=result.ability&&result.ability->CanSailWithoutTransport();
    result.crossCountry=result.ability&&result.ability->crossCountry;
    return result;
}
struct ProjectionProfile {
    CCountry *owner=nullptr,*occupant=nullptr;
    bool enabled=false,sea=false,occupied=false,vacatable=false;
    int attackBonus=0;
    bool operator==(const ProjectionProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,occupied,vacatable,attackBonus)==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.occupied,other.vacatable,other.attackBonus);
    }
};
struct ProjectionWatch { int key=-1; ProjectionProfile value; };
ProjectionProfile ReadProjectionProfile(int id) {
    ProjectionProfile result;CArea *area=g_Scene.GetArea(id);
    if(!area)return result;
    result.owner=area->country;result.occupied=area->armyCount>0;
    result.occupant=result.occupied?ResolveDiplomaticAreaTarget(area):nullptr;
    result.enabled=area->info.enable;result.sea=area->info.sea;
    result.vacatable=!area->armyDrafting&&!area->armyMovingIn&&!area->armyMovingToFront&&GetAreaUnitCapacity(id)>0;
    result.attackBonus=GetAreaAttackBonus(area);
    return result;
}
TransitProfile ReadTransitProfile(int id, CCountry *country) {
    TransitProfile result;
    CArea *area = g_Scene.GetArea(id);
    if (!area) return result;
    result.owner = area->country; result.enabled = area->info.enable; result.sea = area->info.sea;
    CCountry *occupant = area->armyCount > 0 ? ResolveDiplomaticAreaTarget(area) : nullptr;
    result.occupant = occupant == country ? nullptr : occupant;
    result.foreignOccupied = area->country != country && area->armyCount > 0;
    result.landSpace = AreaCanAcceptArmyKind(area, false);
    result.navySpace = AreaCanAcceptArmyKind(area, true);
    return result;
}
std::array<int,13> ReadCountryRules(CCountry *owner) {
    std::array<int,13> values{{owner->GetCommanderLevel(),owner->tech,owner->commanderAlive}};
    for(int medal=0;medal<6;++medal)values[medal+3]=owner->GetWarMedalLevel(static_cast<WARMEDAL_ID>(medal));
    values[9]=owner->alliance;values[10]=owner->ai;values[11]=IsDiplomacyAiControlled(owner);
    // Peace-time AI eligibility changes when the last living war opponent falls,
    // rather than after every ordinary territory or army change.
    values[12]=IsDiplomacyEnabled()&&!owner->defeated&&!owner->IsConquested();
    return values;
}
struct State {
    std::uint64_t epoch = 1, clock = 0;
    std::uint64_t strategicRevision = 0;
    bool reindex = true;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    int money = 0, industry = 0, tech = -1;
    CCountry *country = nullptr;
"############], after: r############"    int money = 0, industry = 0, tech = -1;
    std::vector<std::pair<std::string,int>> resources;
    CCountry *country = nullptr;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    std::uint64_t readClock = 0;
    std::vector<std::pair<CCountry *,std::array<int,9>>> countryRules;
    std::set<int> pending;
    std::vector<int> changed;
    std::map<CArmy *, int> armies;
    std::vector<std::vector<CArmy *>> stationed;
"############], after: r############"    std::uint64_t readClock = 0;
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
    // Preserve the ordered roster for planning ties; use a separate lookup index.
    std::unordered_map<CArmy *, int> armyLocations;
    std::unordered_map<int,int> areaArmyCounts;
    std::vector<int> occupiedAreas;
    bool occupiedDirty=true;
    unsigned occupiedEdits=0;
    std::vector<std::vector<CArmy *>> stationed;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"};
State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = new State();
    return *state;
}
"############], after: r############"};
__attribute__((noinline,cold))
State *CreatePlanningState() { return new State(); }
__attribute__((always_inline))
inline State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = CreatePlanningState();
    return *state;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"
void IndexArea(int id) {
    auto &state = Cache();
    if (id < 0 || id >= state.count) return;
    for (CArmy *army : state.stationed[id]) {
        auto found = state.armies.find(army);
        if (found != state.armies.end() && found->second == id) state.armies.erase(found);
    }
    state.stationed[id].clear();
    CArea *area = g_Scene.GetArea(id);
    if (!area || !area->info.enable) return;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (!army || army->hp <= 0) continue;
        state.armies[army] = id;
        state.stationed[id].push_back(army);
    }
}
"############], after: r############"
void UpdateOccupiedArea(int area,bool occupied) {
    auto &state=Cache();
    if(state.occupiedDirty)return;
    // Large batches sort once on read instead of repeatedly shifting the list.
    if(++state.occupiedEdits>=64) { state.occupiedDirty=true;return; }
    auto position=std::lower_bound(state.occupiedAreas.begin(),state.occupiedAreas.end(),area);
    if(occupied)state.occupiedAreas.insert(position,area);
    else state.occupiedAreas.erase(position);
}
void AddIndexedArea(int area) {
    auto &state=Cache();
    if(state.areaArmyCounts[area]++==0)UpdateOccupiedArea(area,true);
}
void RemoveIndexedArea(int area) {
    auto &state=Cache();
    if(--state.areaArmyCounts.at(area)==0) {
        state.areaArmyCounts.erase(area);
        UpdateOccupiedArea(area,false);
    }
}
void EraseArmyIndex(std::map<CArmy *,int>::iterator entry) {
    auto &state=Cache();
    RemoveIndexedArea(entry->second);
    state.armyLocations.erase(entry->first);state.armies.erase(entry);
}
void SetArmyIndex(CArmy *army,int area) {
    auto &state=Cache();
    auto found=state.armies.find(army);
    if(found==state.armies.end()) {
        AddIndexedArea(area);state.armies.emplace(army,area);
    } else if(found->second!=area) {
        RemoveIndexedArea(found->second);AddIndexedArea(area);found->second=area;
    }
    state.armyLocations[army]=area;
}
const std::vector<int> &OccupiedAreas() {
    auto &state=Cache();
    if(state.occupiedDirty) {
        state.occupiedAreas.clear();state.occupiedAreas.reserve(state.areaArmyCounts.size());
        for(const auto &entry:state.areaArmyCounts)state.occupiedAreas.push_back(entry.first);
        std::sort(state.occupiedAreas.begin(),state.occupiedAreas.end());state.occupiedDirty=false;
    }
    state.occupiedEdits=0;return state.occupiedAreas;
}
void ClearArmyIndex() {
    auto &state=Cache();
    state.armies.clear();state.armyLocations.clear();state.areaArmyCounts.clear();
    state.occupiedAreas.clear();state.occupiedDirty=true;state.occupiedEdits=0;
}

void IndexArea(int id,std::set<CArmy *> *changed=nullptr) {
    auto &state = Cache();
    if (id < 0 || id >= state.count) return;
    for (CArmy *army : state.stationed[id]) {
        if(changed)changed->insert(army);
        auto found = state.armies.find(army);
        if (found != state.armies.end() && found->second == id) {
            EraseArmyIndex(found);
        }
    }
    state.stationed[id].clear();
    CArea *area = g_Scene.GetArea(id);
    if (!area || !area->info.enable) return;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (!army || army->hp <= 0) continue;
        if(changed)changed->insert(army);
        SetArmyIndex(army,id);
        state.stationed[id].push_back(army);
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"}
void WatchPlanningKey(int key) {
    if (!reading) return;
    auto &state = Cache();
    const size_t slot = PlanningKeySlot(key);
    if (state.lastRead.size() <= slot) state.lastRead.resize(slot+1,0);
    if (state.lastRead[slot] == reading->readId) return;
    state.lastRead[slot] = reading->readId;
    if (state.observers.size() <= slot) state.observers.resize(slot+1);
    auto &observers=state.observers[slot];
    auto &dependency=reading->dependency;
    // A nested reader can overwrite lastRead. Keep just one reverse link in
    // that case; ordinary repeated reads stop at the stamp check above.
    for(const auto &observer:observers)if(observer.first==&dependency)return;
    observers.emplace_back(&dependency,dependency.keys.size());
    dependency.keys.emplace_back(key,observers.size()-1);
}
void PlanningDependency::Invalidate() {
    if (!valid) return;
    valid = false;
    for (auto parent : parents) parent->Invalidate();
}
void PlanningDependency::AttachToReader() const {
    if (!reading || &reading->dependency == this) return;
    auto child = const_cast<PlanningDependency *>(this);
    auto parent = &reading->dependency;
    // Keep one edge per cached result instead of copying its entire read set
    // into every caller. A changed leaf still invalidates all transitive callers.
    if (parent->children.insert(child).second) child->parents.insert(parent);
    if (!valid || epoch != Cache().epoch) parent->Invalidate();
}
void InvalidatePlanningKey(int key) {
    auto &observers = Cache().observers;
    const size_t slot = PlanningKeySlot(key);
    if (slot < observers.size()) for (const auto &observer : observers[slot]) observer.first->Invalidate();
}
PlanningDependency::~PlanningDependency() { Clear(); }
void PlanningDependency::Clear() {
    Invalidate();
    for (auto parent : parents) parent->children.erase(this);
    for (auto child : children) child->parents.erase(this);
    parents.clear(); children.clear();
    auto &observers = Cache().observers;
    for (const auto &key : keys) {
        const size_t slot = PlanningKeySlot(key.first);
        if (slot >= observers.size()) continue;
        auto &row=observers[slot];
        // A full epoch reset may have discarded and repopulated this row.
        if(key.second>=row.size()||row[key.second].first!=this)continue;
        const auto moved=row.back();
        row[key.second]=moved;
        moved.first->keys[moved.second].second=key.second;
        row.pop_back();
    }
    keys.clear(); valid = false;
}
bool PlanningDependency::Valid() const {
    if (!valid || epoch != Cache().epoch) return false;
    AttachToReader();
    return true;
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value) : dependency(value), previous(reading) {
    auto &state = Cache();
    readId = ++state.readClock;
    if (!readId) { std::fill(state.lastRead.begin(),state.lastRead.end(),0); readId=++state.readClock; }
    dependency.Clear(); dependency.epoch = Cache().epoch; dependency.valid = true;
    dependency.AttachToReader(); reading = this;
}
PlanningReadScope::~PlanningReadScope() { reading = previous; }

std::uint64_t PlanningEpoch() { return Cache().epoch; }
void WatchPlanningMovement(int area) { if (area >= 0) WatchPlanningKey(area * 3); }
void WatchPlanningThreat(int area) { if (area >= 0) WatchPlanningKey(area * 3 + 2); }
void PlanningThreatChanged(int area) { if (area >= 0) InvalidatePlanningKey(area * 3 + 2); }
void WatchPlanningGoals() { WatchPlanningKey(-1); }
"############], after: r############"}
static std::atomic<unsigned int> activePlanningReaders{0};
// Old Android Clang speculates the emulated TLS lookup across the idle branch
// when this accessor is inlined. Keep the lookup behind the conditional call.
__attribute__((noinline))
static PlanningReadScope *ThreadPlanningReader() { return reading; }
PlanningReadScope *CurrentPlanningReader() {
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
    dependency.TrimKeys(dependency.keysRead);
    if (state.observers.size() <= slot) state.observers.resize(slot+1024);
    auto &observers=state.observers[slot];
    observers.emplace_back(&dependency,dependency.keys.size());
    dependency.keys.emplace_back(key,observers.size()-1);
    ++dependency.keysRead;
}
void PlanningDependency::Invalidate() {
    if (!valid) return;
    valid = false;
    if(invalidated)invalidated(invalidationContext);
    for (const auto &parent : parents) parent.first->Invalidate();
}
void PlanningDependency::AttachToReader() const {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (!reader || &reader->dependency == this || !reader->dependency.valid) return;
    auto child = const_cast<PlanningDependency *>(this);
    auto parent = &reader->dependency;
    // Reciprocal slots avoid allocating hash nodes for every derived read.
    // Nested readers may add another edge; each edge has its own removal slot.
    if (child->readerStamp != reader->readId) {
        child->readerStamp = reader->readId;
        parent->children.emplace_back(child,child->parents.size());
        child->parents.emplace_back(parent,parent->children.size()-1);
    }
    if (!valid || epoch != Cache().epoch) parent->Invalidate();
}
void InvalidatePlanningKey(int key) {
    auto &observers = Cache().observers;
    const size_t slot = PlanningKeySlot(key);
    if (slot < observers.size()) for (const auto &observer : observers[slot])
        if(observer.second < observer.first->keysRead)observer.first->Invalidate();
}
PlanningDependency::~PlanningDependency() { Clear(); }
void PlanningDependency::BeginRead() {
    Invalidate();
    for (const auto &parent : parents) {
        auto &row=parent.first->children;
        const auto moved=row.back();row[parent.second]=moved;
        moved.first->parents[moved.second].second=parent.second;row.pop_back();
    }
    for (const auto &child : children) {
        auto &row=child.first->parents;
        const auto moved=row.back();row[child.second]=moved;
        moved.first->children[moved.second].second=child.second;row.pop_back();
    }
    parents.clear(); children.clear();
    readerStamp=0;
    if(epoch!=Cache().epoch)TrimKeys(0);
    keysRead=0;
}
void PlanningDependency::TrimKeys(std::size_t keep) {
    auto &observers = Cache().observers;
    for (std::size_t i=keep;i<keys.size();++i) {
        const auto &key=keys[i];
        const size_t slot = PlanningKeySlot(key.first);
        if (slot >= observers.size()) continue;
        auto &row=observers[slot];
        // A full epoch reset may have discarded and repopulated this row.
        if(key.second>=row.size()||row[key.second].first!=this)continue;
        const auto moved=row.back();
        row[key.second]=moved;
        moved.first->keys[moved.second].second=key.second;
        row.pop_back();
    }
    keys.resize(keep);
}
void PlanningDependency::Clear() {
    BeginRead();TrimKeys(0);valid=false;
}
bool PlanningDependency::Valid() const {
    if (!valid || epoch != Cache().epoch) return false;
    AttachToReader();
    return true;
}
PlanningReadScope::PlanningReadScope(PlanningDependency &value) : dependency(value), previous(reading) {
    static thread_local std::vector<std::pair<std::size_t,std::uint64_t>> stamps;
    priorStamps=&stamps;priorStampBegin=stamps.size();
    activePlanningReaders.fetch_add(1,std::memory_order_relaxed);
    auto &state = Cache();
    readId = ++state.readClock;
    if (!readId) { std::fill(state.lastRead.begin(),state.lastRead.end(),0); readId=++state.readClock; }
    dependency.BeginRead(); dependency.epoch = Cache().epoch; dependency.valid = true;
    dependency.AttachToReader(); reading = this;
}
PlanningReadScope::~PlanningReadScope() {
    dependency.TrimKeys(dependency.keysRead);
    // Restore the enclosing reader's stamps so its next read still deduplicates
    // in O(1), without searching other units or allocating a set node per cell.
    auto &stamps = Cache().lastRead;
    for (std::size_t i=priorStampBegin;i<priorStamps->size();++i) {
        const auto &entry=(*priorStamps)[i];stamps[entry.first]=entry.second;
    }
    priorStamps->resize(priorStampBegin);
    // Nested scopes reuse one thread-local stack; release unusually large scratch
    // storage only when the outermost reader has finished restoring every stamp.
    if(!previous&&priorStamps->capacity()>65536)std::vector<std::pair<std::size_t,std::uint64_t>>().swap(*priorStamps);
    reading = previous;
    activePlanningReaders.fetch_sub(1,std::memory_order_relaxed);
}

std::uint64_t PlanningEpoch() { return Cache().epoch; }
std::uint64_t PlanningStrategicRevision() { return Cache().strategicRevision; }
void WatchPlanningMovement(int area) { if (area >= 0) WatchPlanningKey(area * 3); }
void WatchPlanningArmyMovement(int area,int armyIndex) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchArmyMovement(area,armyIndex);
}
void PlanningReadScope::WatchArmyMovement(int area,int armyIndex) {
    if(area==movementArea&&armyIndex==movementIndex)return;
    auto &state=Cache();
    CArea *source=g_Scene.GetArea(area);
    CArmy *army=source&&armyIndex>=0&&armyIndex<source->armyCount?source->GetArmy(armyIndex):nullptr;
    if(!army||state.reindex||!state.pending.empty()) { WatchPlanningMovement(area);return; }
    auto &watch=state.armyMovement[army];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadArmyMovementProfile(army,area);}
    Watch(watch.key);WatchRules();
    movementArea=area;movementIndex=armyIndex;
}
void WatchPlanningTransit(int area, CCountry *country) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (reader) reader->WatchTransit(area,country);
}
void PlanningReadScope::WatchTransit(int area, CCountry *country) {
    if (area < 0) return;
    auto &state = Cache();
    if (area >= state.count) return;
    // The fixed-size row survives map insertions. Every clear/count change advances
    // the epoch, so a nested state reset cannot leave this reader with a stale row.
    if(!transitRows||transitCountry!=country||transitEpoch!=state.epoch) {
        auto &rows=state.transit[country];
        if(rows.empty())rows.resize(state.count);
        transitRows=rows.data();transitCountry=country;transitEpoch=state.epoch;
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
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||area<0)return;
    auto &state=Cache();if(area>=state.count)return;
    if(state.projections.empty())state.projections.resize(state.count);
    auto &watch=state.projections[area];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadProjectionProfile(area);}
    reader->Watch(watch.key);reader->WatchRules();
}
void PlanningContactsChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(area * 3 + 2); }
}
void PlanningThreatChanged(int area) {
    PlanningContactsChanged(area);
    const auto &keys=Cache().pressureKeys;
    if(area>=0&&static_cast<size_t>(area)<keys.size()&&keys[area]>=0)InvalidatePlanningKey(keys[area]);
}
void WatchPlanningGoals() { WatchPlanningKey(-1); }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"CArea *PlanningArea(int id) {
    if (id >= 0) { WatchPlanningKey(id * 3); WatchPlanningKey(id * 3 + 1); }
    return g_Scene.GetArea(id);
}
void PlanningAreaChanged(int area, bool movement) {
    if (area < 0) return;
    auto &state = Cache();
    if (state.reindex) return;
    state.pending.insert(area);
    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningRulesChanged() { InvalidatePlanningKey(-3); }
void WatchPlanningRules() { WatchPlanningKey(-3); }
void WatchPlanningObjective(int area) { if (area >= 0) WatchPlanningKey(-4 - area * 3); }
void PlanningObjectiveChanged(int area) { if (area >= 0) InvalidatePlanningKey(-4 - area * 3); }
void WatchPlanningDefense(int area) { if (area >= 0) WatchPlanningKey(-5 - area * 3); }
void PlanningDefenseChanged(int area) { if (area >= 0) InvalidatePlanningKey(-5 - area * 3); }
void WatchPlanningInitialDefense(int area) { if (area >= 0) WatchPlanningKey(-6 - area * 3); }
void PlanningInitialDefenseChanged(int area) { if (area >= 0) InvalidatePlanningKey(-6 - area * 3); }
void PlanningTerritoryChanged() { InvalidatePlanningKey(-1); }
"############], after: r############"CArea *PlanningArea(int id) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    // Every area mutation notifies this key, including movement changes. The
    // movement-only key is needed only by consumers which ignore other changes.
    if (reader && id >= 0) reader->Watch(id * 3 + 1);
    return g_Scene.GetArea(id);
}
PlanningChangeSet::PlanningChangeSet() { Cache().changeSets.push_back(this); }
PlanningChangeSet::~PlanningChangeSet() {
    auto &sets=Cache().changeSets;
    sets.erase(std::remove(sets.begin(),sets.end(),this),sets.end());
}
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
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-5 - area * 3); }
}
void WatchPlanningInitialDefense(int area) { if (area >= 0) WatchPlanningKey(-6 - area * 3); }
void PlanningInitialDefenseChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-6 - area * 3); }
}
void PlanningTerritoryChanged() { InvalidatePlanningKey(-1); }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"int PlanningArmyArea(CArmy *army) {
    auto found = Cache().armies.find(army);
    return found == Cache().armies.end() ? -1 : found->second;
}
"############], after: r############"int PlanningArmyArea(CArmy *army) {
    const auto &locations=Cache().armyLocations;
    auto found = locations.find(army);
    return found == locations.end() ? -1 : found->second;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"void PlanningArmyPlaced(CArmy *army, int area) {
    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningTerritoryChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) state.armies[army] = area;
    PlanningAreaChanged(area);
}
void PlanningArmyRemoved(CArmy *army) {
    PlanningAreaChanged(PlanningArmyArea(army));
    Cache().armies.erase(army);
    auto reach = reachCache.find(army);
    if (reach != reachCache.end()) { reachCells -= reach->second.moves.size(); reachCache.erase(reach); }
    auto route = routes.find(army);
    if (route != routes.end()) {
        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
    }
    PlanningTerritoryChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; state.reindex = true; state.spatialReady = false;
    state.radiusAreas.clear(); state.graphRanges.clear(); state.radiusCells=state.rangeCells=0;
    state.observers.clear(); state.pending.clear(); state.changed.clear();
    reachCache.clear(); reachCells = 0;
    ClearRoutes();
}
void ResetPlanningState() {
    InvalidatePlanningState();
    auto &state = Cache();
    state.country = nullptr; state.count = -1; state.round = -1;
    state.armies.clear(); state.stationed.clear();
}
void BeginPlanningState(CCountry *country) {
    MAP_TIMING_SCOPE("ai-delta");
    auto &state = Cache();
    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
    // National abilities can change after combat or cards. Compare the actual
    // inputs instead of discarding every unit's routes after every such action.
    std::vector<std::pair<CCountry *,std::array<int,9>>> rules;
    rules.reserve(g_GameManager.allCountry.size());
    for (CCountry *owner : g_GameManager.allCountry) {
        std::array<int,9> values{{owner->GetCommanderLevel(),owner->tech,owner->commanderAlive}};
        for (int medal=0;medal<6;++medal) values[medal+3]=owner->GetWarMedalLevel(static_cast<WARMEDAL_ID>(medal));
        rules.emplace_back(owner,values);
    }
    if (rules != state.countryRules) { InvalidatePlanningState(); state.countryRules=std::move(rules); }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        reachCache.clear(); reachCells = 0;
        ClearRoutes();
    }
    state.country = country; state.round = round; state.diplomacy = diplomacy; state.count = count;
    if (state.reindex) {
        state.armies.clear(); state.stationed.assign(count, {});
        for (int id = 0; id < count; ++id) IndexArea(id);
        state.reindex = false;
    }
    state.changed.assign(state.pending.begin(), state.pending.end());
    for (int id : state.changed) IndexArea(id);
    state.pending.clear();
    if (country && (state.money != country->money || state.industry != country->industry || state.tech != country->tech)) {
        InvalidatePlanningKey(-2);
        if (state.tech != country->tech) { ++state.epoch; reachCache.clear(); reachCells = 0; }
        state.money = country->money; state.industry = country->industry; state.tech = country->tech;
    }
}
const std::vector<int> &PlanningChangedAreas() { return Cache().changed; }
const std::map<CArmy *, int> &PlanningArmies() { return Cache().armies; }

"############], after: r############"void PlanningArmyPlaced(CArmy *army, int area) {
    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningTerritoryChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) SetArmyIndex(army,area);
    PlanningAreaChanged(area);
}
void PlanningArmyRemoved(CArmy *army) {
    PlanningAreaChanged(PlanningArmyArea(army));
    const auto movement=Cache().armyMovement.find(army);
    if(movement!=Cache().armyMovement.end()) {
        InvalidatePlanningKey(movement->second.key);Cache().armyMovement.erase(movement);
    }
    const auto indexed=Cache().armies.find(army);
    if(indexed!=Cache().armies.end())EraseArmyIndex(indexed);
    else Cache().armyLocations.erase(army);
    auto reach = reachCache.find(army);
    if (reach != reachCache.end()) { reachCells -= reach->second.moves.size(); reachCache.erase(reach); }
    auto route = routes.find(army);
    if (route != routes.end()) {
        routeCells -= route->second.nodes.size(); routeAges.erase(route->second.age); routes.erase(route);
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
void BeginPlanningState(CCountry *country) {
    MAP_TIMING_SCOPE("ai-delta");
    auto &state = Cache();
    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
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
            }
        }
    }
    // Resolve the new live index first: removed units must never be dereferenced.
    // Changing a different member of a stack does not change this unit's route.
    for(CArmy *army:changedArmies) {
        const auto watched=state.armyMovement.find(army);
        if(watched==state.armyMovement.end())continue;
        const auto live=state.armies.find(army);
        if(live==state.armies.end()) {
            InvalidatePlanningKey(watched->second.key);state.armyMovement.erase(watched);continue;
        }
        const auto value=ReadArmyMovementProfile(army,live->second);
        if(!(watched->second.value==value)) { watched->second.value=value;InvalidatePlanningKey(watched->second.key); }
    }
    state.pending.clear();
    state.changedArmies.assign(changedArmies.begin(),changedArmies.end());
    std::vector<std::pair<std::string,int>> resources;
    if(country)for(const auto &resource:Gameplay::config.resources)
        resources.emplace_back(resource.id,GameplayResourceStock(country,resource.id));
    if (country && (state.money != country->money || state.industry != country->industry || state.tech != country->tech || state.resources != resources)) {
        InvalidatePlanningKey(-2);
        if (state.tech != country->tech) { ++state.epoch; reachCache.clear(); reachCells = 0; }
        state.money = country->money; state.industry = country->industry; state.tech = country->tech;
        state.resources = std::move(resources);
    }
}
const std::vector<int> &PlanningChangedAreas() { return Cache().changed; }
const std::vector<CArmy *> &PlanningChangedArmies() { return Cache().changedArmies; }
const std::map<CArmy *, int> &PlanningArmies() { return Cache().armies; }
const std::vector<int> &PlanningOccupiedAreas() { return OccupiedAreas(); }

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex) {
    static const std::vector<std::pair<int, int>> empty;
    CArea *source = g_Scene.GetArea(area);
    CArmy *army = source ? source->GetArmy(armyIndex) : nullptr;
    if (!army || !army->active || army->movement <= 0) return empty;
    auto found = reachCache.find(army);
    if (found == reachCache.end()) {
        while (!reachCache.empty() && (reachCache.size() >= 512 || reachCells >= 262144)) {
            auto oldest = std::min_element(reachCache.begin(), reachCache.end(), [](const std::pair<CArmy *const, Reach> &a, const std::pair<CArmy *const, Reach> &b) {
                return a.second.used < b.second.used;
            });
            reachCells -= oldest->second.moves.size(); reachCache.erase(oldest);
        }
        found = reachCache.emplace(std::piecewise_construct, std::forward_as_tuple(army), std::tuple<>()).first;
    }
    Reach &cached = found->second;
    cached.used = ++Cache().clock;
    if (cached.source == area && cached.movement == army->movement && cached.dependency.Valid()) return cached.moves;
    PlanningReadScope scope(cached.dependency);
    PlanningArea(area);
    reachCells -= cached.moves.size();
    cached.moves = GetAreaReachableMoves(area, armyIndex);
    reachCells += cached.moves.size();
    cached.source = area; cached.movement = army->movement;
    return cached.moves;
}
"############], after: r############"const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex) {
    // Shared by primary actions, fallback moves and active ranged escape checks.
    static const std::vector<std::pair<int, int>> empty;
    CArea *source = g_Scene.GetArea(area);
    CArmy *army = source ? source->GetArmy(armyIndex) : nullptr;
    if (!army || !army->active || army->movement <= 0) return empty;
    auto found = reachCache.find(army);
    if (found == reachCache.end()) {
        while (!reachCache.empty() && (reachCache.size() >= 4096 || reachCells >= 262144)) {
            auto oldest = std::min_element(reachCache.begin(), reachCache.end(), [](const std::pair<CArmy *const, Reach> &a, const std::pair<CArmy *const, Reach> &b) {
                return a.second.used < b.second.used;
            });
            reachCells -= oldest->second.moves.size(); reachCache.erase(oldest);
        }
        found = reachCache.emplace(std::piecewise_construct, std::forward_as_tuple(army), std::tuple<>()).first;
    }
    Reach &cached = found->second;
    cached.used = ++Cache().clock;
    if (cached.source == area && cached.movement == army->movement && cached.dependency.Valid()) return cached.moves;
    PlanningReadScope scope(cached.dependency);
    PlanningArea(area);
    WatchPlanningRules();
    reachCells -= cached.moves.size();
    cached.moves = GetAreaReachableMoves(area, armyIndex);
    // Runtime search rejects disabled entrances before its movement predicate.
    // Retain those boundary reads as well, so enabling an entrance cannot leave
    // a formerly unreachable target hidden behind a valid cache entry.
    auto watchBoundary=[&](int id,int spent) {
        WatchPlanningTransit(id,source->country);
        if(spent>=army->movement)return;
        for(int next : GetOutgoingAdjacentAreaIDs(&g_Scene,id)) {
            if(GetArmyTransitionMovementCost(army,id,next)<=army->movement-spent)
                WatchPlanningTransit(next,source->country);
        }
    };
    watchBoundary(area,0);
    for(const auto &move:cached.moves)watchBoundary(move.first,move.second);
    reachCells += cached.moves.size();
    cached.source = area; cached.movement = army->movement;
    return cached.moves;
}

bool PlanningCanMove(int source,int target,int armyIndex) {
    // Fallback action generation uses this same positive-cost destination test.
    if(source==target||source<0||source>=g_Scene.GetNumAreas()||armyIndex<0)return false;
    CArea *area=g_Scene.GetArea(source);
    if(!area||armyIndex>=area->armyCount)return false;
    // This is the runtime's complete movement search, with the same edge rules
    // and costs, reused only while its recorded inputs remain valid.
    const auto &moves=PlanningReachableMoves(source,armyIndex);
    const auto found=std::lower_bound(moves.begin(),moves.end(),std::make_pair(target,0));
    return found!=moves.end()&&found->first==target&&found->second>0;
}

bool PlanningCanContainArmy(CArea *area,CArmy *army) {
    auto &state=Cache();
    // Transit snapshots are current after BeginPlanningState. Queries during
    // live mutations and callers outside dependency tracking use the runtime check.
    if(!CurrentPlanningReader()||state.reindex||!state.pending.empty()||area->id<0||area->id>=state.count)
        return area->CanContainArmy(army);
    WatchPlanningTransit(area->id,army?army->country:nullptr);
    if(!AreaSupportsArmyKind(area,army))return false;
    const auto &profile=state.transit.at(army->country)[area->id].value;
    return army->IsNavy()?profile.navySpace:profile.landSpace;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    if (found == routes.end()) {
        while (!routeAges.empty() && (routes.size() >= 512 || routeCells >= 262144)) {
            auto old = routes.find(routeAges.front()); routeCells -= old->second.nodes.size();
"############], after: r############"    if (found == routes.end()) {
        while (!routeAges.empty() && (routes.size() >= 4096 || routeCells >= 262144)) {
            auto old = routes.find(routeAges.front()); routeCells -= old->second.nodes.size();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"    const int count = g_Scene.GetNumAreas();
    static thread_local std::vector<int> costs, first;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    costs.resize(count); first.resize(count); visited.resize(count, 0);
"############], after: r############"    const int count = g_Scene.GetNumAreas();
    struct Scratch {
        std::vector<int> costs,first;
        std::vector<unsigned int> visited;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &costs=scratch.costs,&first=scratch.first;
    auto &visited=scratch.visited;
    auto &generation=scratch.generation;
    costs.resize(count); first.resize(count); visited.resize(count, 0);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp", before: &[r############"        if (current != sourceId && area->armyCount > 0 && area->country != source->country) continue;
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i); WatchPlanningMovement(next);
            if (next < 0 || next >= count) continue;
"############], after: r############"        if (current != sourceId && area->armyCount > 0 && area->country != source->country) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            WatchPlanningMovement(next);
            if (next < 0 || next >= count) continue;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"#include <cstdint>
#include <map>
#include <set>
#include <unordered_set>
"############], after: r############"#include <cstdint>
#include <atomic>
#include <map>
#include <set>
#include <string>
#include <unordered_set>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"    void Clear();
private:
"############], after: r############"    void Clear();
    // Callback context must remain valid through Clear() and destruction.
    void OnInvalidate(void (*callback)(void *),void *context) { invalidated=callback; invalidationContext=context; }
private:
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"    std::vector<std::pair<int,std::size_t>> keys;
    std::unordered_set<PlanningDependency *> parents, children;
    void Invalidate();
"############], after: r############"    std::vector<std::pair<int,std::size_t>> keys;
    std::vector<std::pair<PlanningDependency *,std::size_t>> parents, children;
    std::size_t keysRead=0;
    void BeginRead();
    void TrimKeys(std::size_t keep);
    std::uint64_t readerStamp = 0;
    void Invalidate();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"    bool valid = false;
};
"############], after: r############"    bool valid = false;
    void (*invalidated)(void *) = nullptr;
    void *invalidationContext = nullptr;
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
private:
"############], after: r############"    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
    void Watch(int key);
    // Transit expansion asks for the same rules key at every visited edge.
    void WatchRules() { if(!rulesWatched) { Watch(-3);rulesWatched=true; } }
    void WatchArmyMovement(int area, int armyIndex);
    void WatchTransit(int area, CCountry *country);
private:
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"    std::uint64_t readId;
};
"############], after: r############"    std::uint64_t readId;
    std::vector<std::pair<std::size_t,std::uint64_t>> *priorStamps;
    std::size_t priorStampBegin;
    int movementArea=-1,movementIndex=-1;
    bool rulesWatched=false;
    CCountry *transitCountry=nullptr;
    void *transitRows=nullptr;
    std::uint64_t transitEpoch=0;
};

PlanningReadScope *CurrentPlanningReader();

// Reuse only inside one synchronous search, while units and diplomacy are fixed.
class PlanningMoveContext {
public:
    PlanningMoveContext(int armyArea, int armyIndex, bool futureTurn = true);
    bool CanMoveTo(int from, int target);
    // Reuse the exact cost already read during adjacency expansion. Retain the
    // public adjacency predicate so a customized traversal rule still applies.
    bool CanMoveToAdjacent(int from, int target, int entryCost);
private:
    bool CanEnterAdjacent(int from, int target, int entryCost);
    PlanningReadScope *reader;
    CArea *source;
    CArmy *army = nullptr;
    CCountry *attacker = nullptr;
    bool ready = false, future, navy = false, sailor = false;
    bool diplomacy = false, aiControlled = false, aiTransport = false;
    bool seaBudgetReady = false;
    int budget = 0, seaBudget = 0, sourceId;
};

// Retain changed cells for derived planners which are not queried every action.
class PlanningChangeSet {
public:
    PlanningChangeSet();
    ~PlanningChangeSet();
    PlanningChangeSet(const PlanningChangeSet &)=delete;
    PlanningChangeSet &operator=(const PlanningChangeSet &)=delete;
    const std::set<int> &Areas() const { return areas; }
    void Clear() { areas.clear(); }
private:
    friend void PlanningAreaChanged(int, bool);
    std::set<int> areas;
};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"void WatchPlanningMovement(int area);
void WatchPlanningThreat(int area);
void PlanningThreatChanged(int area);
"############], after: r############"void WatchPlanningMovement(int area);
// Movement-only dependencies do not replace source-area dependencies for unit values.
void WatchPlanningArmyMovement(int area, int armyIndex);
void WatchPlanningTransit(int area, CCountry *country);
void WatchPlanningProjection(int area);
void WatchPlanningThreat(int area);
void WatchPlanningPressure(int area);
void PlanningContactsChanged(int area);
void PlanningThreatChanged(int area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"int PlanningArmyArea(CArmy *army);
std::uint64_t PlanningEpoch();
const std::vector<int> &PlanningChangedAreas();
const std::map<CArmy *, int> &PlanningArmies();
std::vector<int> PlanningRadiusAreas(int position, float radius);
"############], after: r############"int PlanningArmyArea(CArmy *army);
// Borrow only for the immediate lookup; identity edits/removal retain ownership.
const std::string *PlanningArmyIdentity(const CArmy *army);
bool PlanningScopeActive();
std::uint64_t PlanningEpoch();
std::uint64_t PlanningStrategicRevision();
const std::vector<int> &PlanningChangedAreas();
const std::vector<CArmy *> &PlanningChangedArmies();
const std::map<CArmy *, int> &PlanningArmies();
// Sorted unique locations from the same roster; borrow until an index mutation.
const std::vector<int> &PlanningOccupiedAreas();
std::vector<int> PlanningRadiusAreas(int position, float radius);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlanningCache.h", before: &[r############"const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex);
struct RouteNode { int area, cost, first; };
"############], after: r############"const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex);
bool PlanningCanMove(int source, int target, int armyIndex);
bool PlanningCanContainArmy(CArea *area, CArmy *army);
struct RouteNode { int area, cost, first; };
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"CCountry *planningCountry = nullptr;
std::vector<Threat> threats;
"############], after: r############"CCountry *planningCountry = nullptr;
bool objectivesReady=false;
std::vector<Threat> threats;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::map<std::string, CArmy *> liveArmies;
std::map<CArmy *, int> armyAreas;
std::vector<int> pledgedPower;
"############], after: r############"std::map<CArmy *, std::pair<int, int>> routeCandidates;
std::unordered_map<std::string, CArmy *> liveArmies;
std::unordered_map<CArmy *,std::string> liveArmyIdentities;
std::unordered_map<std::string,std::vector<CArmy *>> liveIdentityMembers;

void RefreshLiveIdentity(CArmy *army,bool live) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    const Contact *FindContact(int key) const {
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
struct ArmyForecast {
    PlanningDependency dependency;
    std::vector<Contribution> contributions;
"############], after: r############"    const Contact *FindContact(int key) const {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *, ReachForecast *> activeReaches;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::vector<std::vector<CArmy *>> forecastOwners;
std::set<int> changedThreats;
"############], after: r############"std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::map<CArmy *, ArmyForecast> breachArmyForecasts;
std::map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
std::set<int> changedThreats;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"unsigned int victoryRevision = 0;

"############], after: r############"unsigned int victoryRevision = 0;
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

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"
void RemoveForecast(CArmy *army, ArmyForecast &forecast) {
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,std::less<CArmy *>());
        if(owner!=owners.end()&&*owner==army)owners.erase(owner);
        changedThreats.insert(part.key % g_Scene.GetNumAreas());
    }
    forecast.contributions.clear();
    enemyReach.erase(army);
}
"############], after: r############"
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
        ContactState contact{army,reach.source,-1,0,0,false,false};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
            contact=ContactState{army,reach.source,value.position,value.movement,value.hp,value.occupy,value.moveOnly};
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int TurnMovement(CArmy *army, CArea *area) {
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    if (!army || !army->basicAbilities || army->hp <= 0 ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
    CCountry *owner = army->country ? army->country : source->country;
    if (!owner || !CanCountryInitiateAttack(owner, country, IsDiplomacyAiControlled(owner))) return;
    const int budget = TurnMovement(army, source);
    if (budget <= 0) return;
    const int count = g_Scene.GetNumAreas();
    auto &projection = armyForecasts[army];
    if (projection.dependency.Valid()) return;
    MAP_TIMING_SCOPE("ai-enemy-projection");
    RemoveForecast(army, projection);
    PlanningReadScope projectRead(projection.dependency);
    PlanningArea(source->id);
    WatchPlanningRules();
    auto &reach = ReachFor(army);
    activeReaches[army]=&reach;
    std::vector<ContactState> seedsState;
    const auto seeds=breachSeeds.find(army);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second)
        seedsState.emplace_back(seed.army,seed.source->id,seed.position->id,seed.movement,seed.hp,seed.occupy,seed.moveOnly);
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    PlanningReadScope reachRead(reach.dependency);
    PlanningArea(source->id);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    static thread_local std::vector<int> remaining, health, targetIndex;
    static thread_local std::vector<unsigned int> visited, affected;
    static thread_local unsigned int generation = 0;
    remaining.resize(count * 4); health.resize(count * 4);
    visited.resize(count * 4, 0); affected.resize(count * 2, 0);
    targetIndex.resize(count*2);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0); generation = 1;
    }
    int horizon = 0;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        WatchPlanningMovement(id);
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
            CArea *target=PlanningArea(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=reach.FindContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                reach.SetContact(key,{current,left,projectedHp,occupy,false});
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
                    WatchPlanningMovement(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    // Reserve against landing after the last defender leaves, not only after it has left.
                    if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                        GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                        { mark(id, true); reach.SetContact(horizon*count+id,{current,left,projectedHp,true,true}); }
                }
            }
        } else {
            for(int target:attackRange)mark(target,false);
        }
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(current); ++i) {
            const int next = g_Scene.GetAdjacentAreaID(current, i);
            CArea *target = g_Scene.GetArea(next);
            WatchPlanningMovement(next);
            const bool vacantCapture = !army->IsTransport() && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                entryBudget=std::min(entryBudget,TurnMovement(army,target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= GetArmyTransitionMovementCost(army, current, next)) {
                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                if(!reach.FindContact(key))reach.SetContact(key,{current,entryBudget,projectedHp,true,true});
            }
            if (!CanPlanMoveTo(current, next, index, source->id)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
            const int nextLeft = available - GetArmyTransitionMovementCost(army, current, next);
            const int key = (horizon * 2 + breached) * count + next;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    }
    long long totalWeight[2]{};
    std::unordered_map<int, int> targetWeights;
    for (const auto &entry : reach.targets) {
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
            targetWeights[key] = std::max(20, weight); totalWeight[key / count] += targetWeights[key];
        }
    }
    const int power = ArmyPower(army);
    for (const auto &entry : reach.targets) {
        const int key = entry.first;
        const int id = key % count, round = key / count;
        int likely = 0;
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight[round] > 0) {
            const int weight = targetWeights[key];
            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
        }
        projection.contributions.push_back({key, power, likely, entry.second});
        auto &owners=forecastOwners[key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,std::less<CArmy *>());
        if(owner==owners.end()||*owner!=army)owners.insert(owner,army);
        changedThreats.insert(id);
        if (round == 0) enemyReach[army].push_back(id);
    }
    std::sort(projection.contributions.begin(),projection.contributions.end(),
        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
    const auto reached=enemyReach.find(army);
    if(reached!=enemyReach.end())std::sort(reached->second.begin(),reached->second.end());
}

void UpdateThreats(int count) {
    for (int id : changedThreats) {
        const Threat previous = threats[id];
        bool contactsChanged = false;
        threats[id] = Threat{}; areaThreatArmies[id].clear();
"############], after: r############"void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    if(!breachSeeds.count(army)) {
        const auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end()&&known->second.appliedRevision[ordinaryForecastPass?1:0]==known->second.revision&&
           known->second.dependency.Valid())return;
    }
    if (!army || !army->basicAbilities || army->hp <= 0 ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return;
    CCountry *owner = army->country ? army->country : source->country;
    if (!owner || !CanCountryInitiateAttack(owner, country, IsDiplomacyAiControlled(owner))) return;
    const int budget = TurnMovement(army, source);
    if (budget <= 0) return;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"            std::vector<ContactState> contacts;
            for (CArmy *army : forecastOwners[key]) {
                const auto &reach = *activeReaches.at(army);
                {
                    const auto entry = reach.FindContact(key);
                    if (entry) {
                        const auto &c = *entry;
                        contacts.emplace_back(army,reach.source,c.position,c.movement,c.hp,c.occupy,c.moveOnly);
                    } else contacts.emplace_back(army,reach.source,-1,0,0,false,false);
                }
                const auto &parts = armyForecasts.find(army)->second.contributions;
                const auto part = std::lower_bound(parts.begin(), parts.end(), key,
                    [](const Contribution &item, int value) { return item.key < value; });
                if (part == parts.end() || part->key != key) continue;
                auto &threat = threats[id];
"############], after: r############"            std::vector<ContactState> contacts;
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part->power);
                strongest = std::max(strongest, part->power);
                likely = AddPower(likely, part->likely); capture |= part->capture;
                if (round == 0) areaThreatArmies[id].push_back(army);
            }
            contactsChanged |= threatContacts[key] != contacts;
            threatContacts[key] = std::move(contacts);
        }
        const auto &next = threats[id];
"############], after: r############"                bool &capture = round ? threat.nextCapture : threat.capture;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"        // movement, health, occupation and ordering inputs in this comparison.
        if (contactsChanged ||
            std::tie(previous.possible,previous.likely,previous.strongest,previous.nextPossible,previous.nextLikely,previous.nextStrongest,previous.capture,previous.nextCapture) !=
            std::tie(next.possible,next.likely,next.strongest,next.nextPossible,next.nextLikely,next.nextStrongest,next.capture,next.nextCapture))
            PlanningThreatChanged(id);
    }
    changedThreats.clear();
}
"############], after: r############"        // movement, health, occupation and ordering inputs in this comparison.
        if (std::tie(previous.possible,previous.likely,previous.strongest,previous.nextPossible,previous.nextLikely,previous.nextStrongest,previous.capture,previous.nextCapture) !=
            std::tie(next.possible,next.likely,next.strongest,next.nextPossible,next.nextLikely,next.nextStrongest,next.capture,next.nextCapture))
            PlanningThreatChanged(id);
        else if(saved.second.contacts!=threatContacts[id]||saved.second.nextContacts!=threatContacts[count+id])
            PlanningContactsChanged(id);
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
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

DefenseForecast AssessDefense(CArea *area,const std::vector<DefenseUnit> &guards,int turns,int removedSource) {
"############], after: r############"DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"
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
"############], after: r############"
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"void ResetCampaignPlans() {
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    armyPlans.clear(); liveArmies.clear(); armyAreas.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); defenseForecastCache.clear();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    activeReaches.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    ResetVictoryPriorities();
}
"############], after: r############"void ResetCampaignPlans() {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; routeCandidates.clear();
    for(const auto &entry:breachSeeds) {
        armyForecasts[entry.first].dependency.Clear();
    }
    breachSeeds.clear();
    liveArmies.clear(); armyAreas.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        activeReaches.clear(); reachForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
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
    for (auto it = armyForecasts.begin(); it != armyForecasts.end();) {
        const auto live = PlanningArmies().find(it->first);
        if (live == PlanningArmies().end() || !IsIncomingEnemy(country, g_Scene.GetArea(live->second))) {
            RemoveForecast(it->first, it->second); activeReaches.erase(it->first); reachForecasts.erase(it->first); breachReachForecasts.erase(it->first); it = armyForecasts.erase(it);
        } else ++it;
    }
    for (const auto &entry : PlanningArmies()) {
        CArmy *army = entry.first; const int id = entry.second;
        CArea *area = g_Scene.GetArea(id);
        armyAreas[army] = id;
        if (const char *identity = GetArmyInstanceId(army)) {
            auto inserted = liveArmies.emplace(identity, army);
            if (!inserted.second) inserted.first->second = nullptr;
        }
        ForecastArmy(country, area, area->GetArmyIdx(army));
    }
    UpdateThreats(count);
    // Resolve a complete first wave at a blocking stack before projecting through it.
    // The surviving attackers carry their spent movement and lost HP into the rear.
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->country!=country||area->armyCount<=0||!threats[id].capture)continue;
        std::vector<ThreatContact> survivors;
        ForecastAssault(area,StationedDefense(area),1,-1,&survivors);
        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
    }
    for(const auto &entry:breachSeeds) {
        auto source=g_Scene.GetArea(PlanningArmyArea(entry.first));
        armyForecasts[entry.first].dependency.Clear();
        ForecastArmy(country,source,source->GetArmyIdx(entry.first));
    }
    UpdateThreats(count);
    for (int id : PlanningChangedAreas()) PlanningThreatChanged(id);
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
    std::vector<int> guardPowers;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);if(!area||area->country!=country||!area->info.enable)continue;
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||army->hp<=0||army->HasCard(COMMANDER)||IsRemote(army)||army->IsTransport())continue;
            guardPowers.push_back(ArmyPower(army));
        }
    }
    std::sort(guardPowers.begin(),guardPowers.end());
    const int ordinary=guardPowers.empty()?120:std::max(1,guardPowers[guardPowers.size()/3]);
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) continue;
        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        // Proximity to an attractive enemy raises offensive importance, not the
        // value of holding every ordinary tile along the front.
        if(!valuable)continue;
        if(!threats[id].capture)continue;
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
            armyAreas[army] == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, armyAreas[army]) ||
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
"############], after: r############"void BeginStrategicPlanning(CCountry *country) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int ForecastPower(CCountry *country, int area) {
    WatchPlanningThreat(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
"############], after: r############"int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (CArmy *army : forecastOwners[horizon*count+area]) {
        const auto &reach=*activeReaches.at(army);
        const auto contact = reach.FindContact(horizon*count+area);
        if (contact) result.push_back({g_Scene.GetArea(reach.source),
            g_Scene.GetArea(contact->position), army, contact->movement,
            contact->hp,contact->occupy,contact->moveOnly});
    }
"############], after: r############"    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (const auto &contact : threatContacts[horizon*count+area]) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back({g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
            std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)});
    }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningThreat(id);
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
    WatchPlanningThreat(id);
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
"############], after: r############"int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    if (country != planningCountry || !area || area->country != country) return 0;
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = g_Scene.GetAdjacentArea(area->id, i);
        if (rear && rear->country == country && rear->armyCount == 0)
            value = std::max(value, 80 + objectiveValues[rear->id] * 2 / 3);
    }
    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
}
"############], after: r############"int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army) {
    const char *identity = GetArmyInstanceId(army);
    auto order = identity ? armyPlans.find(identity) : armyPlans.end();
    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    const int available = DefenseNeed(country, area->id);
    if (area->country == country && !army->HasCard(COMMANDER) && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
                std::max(1, available) + (continuing ? 80 : 0);
    if (continuing && OffensiveObjective(country, area)) return 140;
    auto found = campaignPlans.find(country->id);
    if (found != campaignPlans.end()) for (const auto &plan : found->second)
        if (plan.kind == 1 && plan.area == area->id && OffensiveObjective(country, area)) return 80;
    return 0;
}
"############], after: r############"int StrategicRouteValue(CCountry *country, CArea *area, CArmy *army) {
    const auto identity = PlanningArmyIdentity(army);
    auto order = identity ? armyPlans.find(*identity) : armyPlans.end();
    const bool continuing = order != armyPlans.end() && order->second.target == area->id;
    const int available = DefenseNeed(country, area->id);
    if (area->country == country && !army->HasCard(COMMANDER) && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
                std::max(1, available) + (continuing ? 80 : 0);
    if (continuing && OffensiveObjective(country, area)) return 140;
    auto found = campaignPlans.find(country->id);
    if (found != campaignPlans.end()) for (const auto &plan : found->second)
        if (plan.kind == 1 && plan.area == area->id && OffensiveObjective(country, area)) return 80;
    return 0;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"void AssignArmyObjective(CArmy *army, int targetId, int horizon) {
    CArea *target = g_Scene.GetArea(targetId);
    if (!planningCountry || !target || !army || army->country != planningCountry) return;
    std::string identity;
    if (const char *existing = GetArmyInstanceId(army)) identity = existing;
    else {
        do {
            char generated[65]{};
            ::snprintf(generated, sizeof(generated), "ai:%s:%d:%u", planningCountry->id, Round(), ++nextIdentity);
            identity = generated;
        }
        while (liveArmies.count(identity) || armyPlans.count(identity));
        SetArmyInstanceId(army, identity.c_str());
        liveArmies[identity] = army;
    }
    if (liveArmies[identity] != army) return;
    auto &order = armyPlans[identity];
    if (order.target != target->id) order.created = Round();
    order.country = planningCountry->id; order.target = target->id; order.expires = Round() + horizon;
    if (target->country == planningCountry) return;
    auto &plans = campaignPlans[planningCountry->id];
    for (const auto &plan : plans) if (plan.kind == 1 && plan.area == target->id) return;
    plans.push_back({target->id, 1, Round(), Round() + horizon});
}
"############], after: r############"void AssignArmyObjective(CArmy *army, int targetId, int horizon) {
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.h", before: &[r############"void BeginStrategicPlanning(CCountry *country);
int ForecastPower(CCountry *country, int area);
"############], after: r############"void BeginStrategicPlanning(CCountry *country);
bool ReadPlanningObjective(CCountry *country,int area,int &value);
int ForecastPower(CCountry *country, int area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
    reusePlanning = reuse && visibility.empty();
    country = owner; visible = visibility; built = false;
    contacts.clear(); damageCache.clear(); positions.clear(); vacatedContacts.clear();
    if (country) for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area && area->country == country) for (int i = 0; i < area->armyCount; ++i)
            positions[area->GetArmy(i)] = area;
    }
}
"############], after: r############"void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
std::map<std::pair<CCountry *, bool>, int> g_planningIncome;
std::map<CCountry *, bool> g_planningHoard;
std::unordered_map<const CArmy *, int> g_planningArmyPower, g_planningUnitValue;
std::map<std::tuple<CCountry *, CArea *, unsigned int>, int> g_planningAreaValue;

struct PlanningTargets {
    bool strategic = false;
"############], after: r############"std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
std::map<std::pair<CCountry *, bool>, int> g_planningIncome;
std::map<CCountry *, bool> g_planningHoard;
struct CachedArmyValue { AIStrategy::PlanningDependency dependency; int value=0; };
std::unordered_map<const CArmy *, CachedArmyValue> g_planningArmyPower, g_planningUnitValue;
std::uint64_t g_armyValueEpoch=0;
std::map<std::tuple<CCountry *, CArea *, unsigned int>, int> g_planningAreaValue;

int ReadArmyValue(std::unordered_map<const CArmy *,CachedArmyValue> &values,const CArmy *army,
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"std::string LowerTypeName(const CArmy *army) {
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
    static thread_local std::vector<int> distances;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    static thread_local std::vector<int> pending;
    const size_t count = static_cast<size_t>(g_Scene.GetNumAreas());
    distances.resize(count);
    visited.resize(count, 0);
"############], after: r############"std::string LowerTypeName(const CArmy *army) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"
namespace AIStrategy {
namespace { RangedSafety rangedSafety; }
PlanningScope::PlanningScope() {
    if (g_planningDepth++ == 0) {
        g_planningMaintenance.clear();
        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningArmyPower.clear(); g_planningUnitValue.clear(); g_planningAreaValue.clear();
    }
}

"############], after: r############"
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

"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"        g_planningIncome.clear();
        g_planningHoard.clear();
        g_planningTargets.clear();
        g_planningArmyPower.clear(); g_planningUnitValue.clear(); g_planningAreaValue.clear();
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
"############], after: r############"        g_planningIncome.clear();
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
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"}

bool IsHighValue(const CArmy *army) {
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
"############], after: r############"}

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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"           army->basicAbilities->maxAttack <= 4;
}

bool IsLowHealth(const CArmy *army, float threshold) {
    if (army == nullptr) return false;
    int maxStrength = const_cast<CArmy *>(army)->GetMaxStrength();
    return maxStrength > 0 && static_cast<float>(army->hp) <= maxStrength * threshold;
}
"############], after: r############"           army->basicAbilities->maxAttack <= 4;
}

// Campaign eligibility caches this predicate with the source stack and country rules.
bool IsLowHealth(const CArmy *army, float threshold) {
    if (army == nullptr) return false;
    int maxStrength = const_cast<CArmy *>(army)->GetMaxStrength();
    return maxStrength > 0 && static_cast<float>(army->hp) <= maxStrength * threshold;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = g_Scene.GetArea(adjacentId);
        if (IsIncomingEnemy(country, area)) result += AreaArmyHp(area);
    }
    return result;
"############], after: r############"    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncomingAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = PlanningArea(adjacentId);
        if (IsIncomingEnemy(country, area)) result += AreaArmyHp(area);
    }
    return result;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncidentAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = g_Scene.GetArea(adjacentId);
        if ((g_Scene.CheckAdjacent(areaId, adjacentId) && IsEnemy(country, area)) ||
            (g_Scene.CheckAdjacent(adjacentId, areaId) && IsIncomingEnemy(country, area))) result++;
    }
"############], after: r############"    if (country == nullptr || !IsValidAreaId(areaId)) return 0;
    int result = 0;
    for (int adjacentId : GetIncidentAdjacentAreaIDs(&g_Scene, areaId)) {
        CArea *area = PlanningArea(adjacentId);
        if ((g_Scene.CheckAdjacent(areaId, adjacentId) && IsEnemy(country, area)) ||
            (g_Scene.CheckAdjacent(adjacentId, areaId) && IsIncomingEnemy(country, area))) result++;
    }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"}

bool HasThreatenedRemote(const CCountry *country, const CArea *area) {
    if (country == nullptr || area == nullptr || AdjacentEnemyHp(country, area->id) <= 0) {
        return false;
    }
    CArea *mutableArea = const_cast<CArea *>(area);
    for (int index = 0; index < area->armyCount; index++) {
        CArmy *army = mutableArea->GetArmy(index);
        if (army != nullptr && army->hp > 0 && IsRemote(army)) return true;
    }
    return false;
}

int UnitStrategicValue(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return 0;
    if (g_planningDepth > 0) {
        const auto cached = g_planningUnitValue.find(army);
        if (cached != g_planningUnitValue.end()) return cached->second;
    }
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
    if (g_planningDepth > 0) g_planningUnitValue.emplace(army, result);
    return result;
}

static bool IsEmergencyResourceState(CCountry *country) {
"############], after: r############"}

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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"std::vector<int> g_tacticalEnemies;
std::map<std::pair<CArmy *, int>, int> g_firingPositions;
using BattleKey = std::tuple<CArea *, CArmy *, CArea *, CArea *, CArmy *, int, int, int, int>;
struct CachedBattle {
    PlanningDependency dependency;
    BattleEstimate value;
    std::list<BattleKey>::iterator age;
};
std::map<BattleKey, CachedBattle> battleCache;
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
"############], after: r############"std::vector<int> g_tacticalEnemies;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"int ConstrainAttackValue(CArea *source, CArmy *army, CArea *target,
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
            for (const auto &move : GetAreaReachableMoves(source->id, source->GetArmyIdx(army))) {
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

int ArmyPower(CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0) return 0;
    if (army->IsTransport()) return army->hp / 4;
    if (g_planningDepth > 0) {
        const auto cached = g_planningArmyPower.find(army);
        if (cached != g_planningArmyPower.end()) return cached->second;
    }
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
    if (g_planningDepth > 0) g_planningArmyPower.emplace(army, result);
    return result;
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
"############], after: r############"int ConstrainAttackValue(CArea *source, CArmy *army, CArea *target,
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

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
    const auto ability = army->basicAbilities;
    const bool usesRadius=ability->UsesCombatRadius();
    float radius=0;
    if (usesRadius) {
        radius = army->GetCombatRadius(country);
        if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
        targets = PlanningRadiusAreas(position->id, radius);
    }
    else if (ability->targetingMode == ARMY_TARGET_RANGE)
        targets = PlanningGraphRange(position->id,
                std::max(1, ability->minRange), ability->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        targets.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        CArea *target = PlanningArea(id);
        if (!target || !target->info.enable || target==position) return true;
        if (!usesRadius) return false;
        const float distance = g_Scene.GetTwoAreasDistance(position->id, id);
        return distance <= 0 || distance >= radius;
    }), targets.end());
    return targets;
}

std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    auto targets=PlanningAttackRange(country,army,position);
    targets.erase(std::remove_if(targets.begin(),targets.end(),[&](int id){
        auto target=PlanningArea(id);
        return target->armyCount<=0||!CanCountryInitiateAttack(country,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(country));
    }),targets.end());
    return targets;
}

int AreaObjectiveValue(CCountry *country, CArea *area) {
    if (area == nullptr || !area->info.enable) return 0;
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
"############], after: r############"std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
    const auto ability = army->basicAbilities;
    const bool usesRadius=ability->UsesCombatRadius();
    float radius=0;
    if (usesRadius) {
        radius = army->GetCombatRadius(country);
        if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = country->AirstrikeRadius();
        targets = PlanningRadiusAreas(position->id, radius);
    }
    else if (ability->targetingMode == ARMY_TARGET_RANGE)
        targets = PlanningGraphRange(position->id,
                std::max(1, ability->minRange), ability->maxRange);
    else for (int i = 0; i < g_Scene.GetNumAdjacentAreas(position->id); ++i)
        targets.push_back(g_Scene.GetAdjacentAreaID(position->id, i));
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        WatchPlanningTransit(id, country);
        CArea *target = g_Scene.GetArea(id);
        if (!target || !target->info.enable || target==position) return true;
        if (!usesRadius) return false;
        const float distance = g_Scene.GetTwoAreasDistance(position->id, id);
        return distance <= 0 || distance >= radius;
    }), targets.end());
    return targets;
}

static std::vector<int> ComputePlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    auto targets=PlanningAttackRange(country,army,position);
    targets.erase(std::remove_if(targets.begin(),targets.end(),[&](int id){
        WatchPlanningTransit(id, country);
        auto target=g_Scene.GetArea(id);
        return target->armyCount<=0||!CanCountryInitiateAttack(country,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(country));
    }),targets.end());
    return targets;
}

std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    const auto ability=army->basicAbilities;
    if(g_planningDepth<=0||ability->UsesCombatRadius()||ability->targetingMode==ARMY_TARGET_RANGE||
       g_Scene.GetNumAdjacentAreas(position->id)>256)
        return ComputePlanningAttackTargets(country,army,position);
    struct CachedTargets { PlanningDependency dependency; std::vector<int> ids; };
    struct TargetHash {
        size_t operator()(const std::pair<CCountry *,int> &key) const {
            const size_t pointer=std::hash<CCountry *>{}(key.first);
            return pointer^(std::hash<int>{}(key.second)+0x9e3779b9+(pointer<<6)+(pointer>>2));
        }
    };
    static std::map<std::pair<CCountry *,int>,CachedTargets> targets;
    // Keep the ordered owners and eviction policy; hits only need this index.
    static std::unordered_map<std::pair<CCountry *,int>,CachedTargets *,TargetHash> lookup;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){lookup.clear();targets.clear();cells=0;epoch=PlanningEpoch();}
    const auto key=std::make_pair(country,position->id);
    auto found=lookup.find(key);
    if(found==lookup.end()) {
        if(targets.size()>=32768){cells-=targets.begin()->second.ids.size();lookup.erase(targets.begin()->first);targets.erase(targets.begin());}
        auto entry=targets.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
        found=lookup.emplace(key,&entry->second).first;
    }
    auto &cached=*found->second;
    if(cached.dependency.Valid())return cached.ids;
    PlanningReadScope read(cached.dependency);WatchPlanningRules();
    cells-=cached.ids.size();cached.ids.clear();
    auto result=ComputePlanningAttackTargets(country,army,position);
    if(cells+result.size()>262144){cached.dependency.Clear();return result;}
    cells+=result.size();cached.ids=std::move(result);return cached.ids;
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r############"int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value) {
    if (value <= 0) return value;
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    const int immediate = target->country == source->country ?
        std::max(0, DefenseLossValue(source->country, target, AreaPower(target)) -
            DefenseLossValue(source->country, target, AreaPower(target) + ArmyPower(army))) :
        army->basicAbilities->canOccupy ? AreaObjectiveValue(source->country, target) : 0;
    const int uncovered = DefenseDamageRisk(source,army,0);
    if (AreaObjectiveValue(source->country, source) >= 500 && uncovered > immediate)
        return std::min(value, 0);
    if (uncovered>0 && rangedSafety.DepartureValue(source, army) > immediate + 120) return std::min(value, 0);
    if (IsRemote(army)) {
        auto screen = rangedSafety.BestScreen(target, army);
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.Damage(target, army, screen ? screen : army);
        if (after > 0 && after >= before && (!screen || after * 4 >= army->hp))
            return std::min(value, 0);
    }
    return value;
}

int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    CCountry *country = source->country;
    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    const int need = DefenseNeed(country, target->id);
    const int screening=IsRemote(army)||need>0?rangedSafety.MoveValue(source,target,army):0;
    int score = -30 - movementCost * 20 - DepartureRisk(source, army) + screening;
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += 120 + AreaObjectiveValue(country, target) +
                std::min(500LL, (std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL) * 3);
    if (target->country == country && need > 0 && !army->HasCard(COMMANDER))
        score += std::max(0, DefenseLossValue(country, target, defenders) - DefenseLossValue(country, target, defenders + ownPower));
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
    return score - HoldValue(source, army) - AssignedActionCost(army, target->id);
}

void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    rangedSafety.Reset(country, {}, true);
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
    std::set<int> occupied;
    for (const auto &entry : PlanningArmies()) occupied.insert(entry.second);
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
"############], after: r############"int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value) {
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
        auto screen = rangedSafety.BestScreen(target, army);
        const int before = rangedSafety.Damage(source, army);
        const int after = rangedSafety.Damage(target, army, screen ? screen : army);
        if (after > 0 && after >= before && (!screen || after * 4 >= army->hp))
            return std::min(value, 0);
    }
    return value;
}

static int IntrinsicMoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
    CCountry *country = source->country;
    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    const int need = DefenseNeed(country, target->id);
    const int screening=IsRemote(army)||need>0?rangedSafety.MoveValue(source,target,army):0;
    int score = -30 - movementCost * 20 - DepartureRisk(source, army) + screening;
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += 120 + AreaObjectiveValue(country, target) +
                std::min(500LL, (std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL) * 3);
    if (target->country == country && need > 0 && !army->HasCard(COMMANDER))
        score += std::max(0, DefenseLossValue(country, target, defenders) - DefenseLossValue(country, target, defenders + ownPower));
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

void BeginActionPlanning(CCountry *country) {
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
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"#include <map>
#include "easytech.h"
"############], after: r############"#include <map>
#include <unordered_map>
#include "easytech.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"namespace {

"############], after: r############"namespace {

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
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"    for (int index = 0; index < adjacentCount; index++) {
        CArea *area = g_Scene.GetAdjacentArea(areaId, index);
        if (area != nullptr && AIStrategy::HasThreatenedRemote(country, area)) return true;
"############], after: r############"    for (int index = 0; index < adjacentCount; index++) {
        CArea *area = AIStrategy::PlanningArea(g_Scene.GetAdjacentAreaID(areaId, index));
        if (area != nullptr && AIStrategy::HasThreatenedRemote(country, area)) return true;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r############"
int ArmyActionPriority(const CCountry *country, int areaId, CArmy *army) {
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
"############], after: r############"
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
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    AIStrategy::BeginActionPlanning(country);
    CActionAssist *assist = CActionAssist::Instance();
    int guardSource=-1,guardIndex=-1,guardTarget=-1;
    const int guardValue=AIStrategy::ChooseGarrisonMove(country,guardSource,guardIndex,guardTarget);
    std::vector<std::pair<int, int>> areas;
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || area->country != country || !area->info.enable || !area->IsActive()) continue;
        int priority = INT_MIN;
        for (int i = 0; i < area->armyCount; ++i) {
            CArmy *army = area->GetArmy(i);
            if (army == nullptr || !army->active) continue;
            int value = std::max(0, ArmyActionPriority(country, id, army) / 100);
            for (const auto &attack : AIStrategy::AttackOptions(army)) value = std::max(value, attack.second);
            priority = std::max(priority, value);
        }
        if (priority != INT_MIN) areas.emplace_back(priority, id);
    }
    std::stable_sort(areas.begin(), areas.end(), [](const std::pair<int, int> &a, const std::pair<int, int> &b) {
        return a.first > b.first;
    });
    int restArea = -1, restArmy = -1;
    int bestValue = guardValue;
    ActionNode bestAction{};
    if(guardValue>0) {
        bestAction.cardId=INVALID_CARD;bestAction.actionType=ActionNode::MOVE_NODE;
        bestAction.startAreaId=guardSource;bestAction.targetAreaId=guardTarget;
        bestAction.armyIndex=guardIndex;bestAction.x1888=0;
    }
    // Execute the best legal attack or already evaluated plan before opening a
    // whole-map route search for every idle unit. Every real action replans again.
    for(const auto &entry:areas) {
        CArea *area=g_Scene.GetArea(entry.second);
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||!army->basicAbilities||!army->active||army->movement<=0)continue;
            auto offer=[&](int target,int value,bool attack) {
                if(value<=bestValue)return;
                bestValue=value;bestAction={};bestAction.cardId=INVALID_CARD;
                bestAction.actionType=attack?ActionNode::ATTACK_NODE:ActionNode::MOVE_NODE;
                bestAction.startAreaId=area->id;bestAction.targetAreaId=target;bestAction.armyIndex=index;bestAction.x1888=0;
            };
            for(const auto &attack:AIStrategy::AttackOptions(army))offer(attack.first,attack.second,true);
            auto move=[&](int step,int bonus) {
                if(step<0||!g_Scene.CheckMoveable(area->id,step,index))return;
                CArea *target=g_Scene.GetArea(step);
                const int value=AIStrategy::MoveValue(area,target,army,GetArmyTransitionMovementCost(army,area->id,step))+bonus;
                offer(step,AIStrategy::ConstrainMoveValue(area,target,army,value),false);
            };
            int step=-1,bonus=0;
            if(AIStrategy::OperationMove(army,step,bonus))move(step,bonus);
            if(AIStrategy::CampaignMove(army,step,bonus))move(step,bonus);
        }
    }
    const bool searchRoutes=bestValue<=0;
    for (const auto &entry : areas) {
        if(!searchRoutes)break;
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
    if(searchRoutes) {
        for(auto &entry:areas)priorityOf(entry);
        areas.erase(std::remove_if(areas.begin(),areas.end(),[](const std::pair<int,int> &entry){return entry.first==INT_MIN;}),areas.end());
        std::stable_sort(areas.begin(),areas.end(),[](const std::pair<int,int> &a,const std::pair<int,int> &b){return a.first>b.first;});
    }
    for (const auto &entry : areas) {
        if(!searchRoutes)break;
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
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp", before: &[r############"
static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    AIStrategy::WatchPlanningMovement(StartAreaID);
    AIStrategy::WatchPlanningMovement(TargetAreaID);
    AIStrategy::WatchPlanningMovement(ArmyAreaID);
    if (!g_Scene.CheckAdjacent(StartAreaID, TargetAreaID)) return false;
    CArea *armyArea = g_Scene.GetArea(ArmyAreaID);
    CArea *targetArea = g_Scene.GetArea(TargetAreaID);
    if (armyArea == nullptr || targetArea == nullptr || ArmyIndex < 0 || armyArea->country == nullptr ||
        !armyArea->info.enable || !targetArea->info.enable) {
        return false;
    }

    if (armyArea->armyCount <= ArmyIndex)
        return false;
    CArmy *Army = armyArea->GetArmy(ArmyIndex);
    if (Army == nullptr || Army->basicAbilities == nullptr) {
        return false;
    }
    CCountry *attacker = Army->country != nullptr ? Army->country : armyArea->country;
    CCountry *targetOccupant = ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    if (IsDiplomacyEnabled()) {
        if (targetArea->country != nullptr && targetArea->country != attacker &&
            !CanCountryOccupyTerritory(attacker, targetArea->country,
                                       IsDiplomacyAiControlled(attacker))) {
            return false;
        }
    } else if (armyArea->country->ai && CActionAssist::Instance()->getAlliance(ArmyAreaID, TargetAreaID, ALLY) &&
               !CActionAssist::Instance()->getAlliance(ArmyAreaID, TargetAreaID, SELF) && !targetArea->info.sea) {
        return false;
    }
    int budget = futureTurn ? Army->basicAbilities->movement : Army->movement;
    CArea *pathArea = g_Scene.GetArea(StartAreaID);
    if (futureTurn && pathArea != nullptr && pathArea->info.sea && !Army->IsNavy() &&
        !Army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                attacker != nullptr ? attacker->name : "others");
        budget = transport != nullptr ? transport->movement : 1;
    }
    if (budget < GetArmyTransitionMovementCost(Army, StartAreaID, TargetAreaID))
        return false;

    if ((armyArea->country->ai || (attacker != nullptr && attacker->ai)) &&
        Army->IsTransport() && targetArea->country != attacker) {
        return false;
    }
    return targetArea->CanContainArmy(Army);
}
"############], after: r############"
AIStrategy::PlanningMoveContext::PlanningMoveContext(int armyArea,int armyIndex,bool futureTurn)
    : reader(CurrentPlanningReader()), source(g_Scene.GetArea(armyArea)), future(futureTurn), sourceId(armyArea) {
    if(reader) {
        reader->WatchRules();
        if(future)reader->WatchArmyMovement(armyArea,armyIndex);
        else if(armyArea>=0)reader->Watch(armyArea*3);
    }
    if(!source||!source->country||!source->info.enable||armyIndex<0||armyIndex>=source->armyCount)return;
    army=source->GetArmy(armyIndex);
    if(!army||!army->basicAbilities)return;
    attacker=army->country?army->country:source->country;
    navy=army->IsNavy();sailor=army->basicAbilities->CanSailWithoutTransport();
    aiTransport=(source->country->ai||attacker->ai)&&army->IsTransport();
    diplomacy=IsDiplomacyEnabled();aiControlled=IsDiplomacyAiControlled(attacker);
    budget=future?army->basicAbilities->movement:army->movement;
    ready=true;
}

bool AIStrategy::PlanningMoveContext::CanMoveTo(int from,int target) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,GetArmyTransitionMovementCost(army,from,target));
}

bool AIStrategy::PlanningMoveContext::CanMoveToAdjacent(int from,int target,int entryCost) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,entryCost);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost) {
    if(reader)reader->WatchTransit(target,source->country);
    CArea *targetArea=g_Scene.GetArea(target);
    if(!targetArea||!targetArea->info.enable)return false;
    if(reader) {
        reader->WatchTransit(from,attacker);
        if(attacker!=source->country)reader->WatchTransit(target,attacker);
    }
    CCountry *targetOccupant=ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    if (diplomacy) {
        if (targetArea->country != nullptr && targetArea->country != attacker &&
            !CanCountryOccupyTerritory(attacker, targetArea->country,aiControlled)) {
            return false;
        }
    } else if (source->country->ai && CActionAssist::Instance()->getAlliance(sourceId,target,ALLY) &&
               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea) {
        return false;
    }
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
        if(!seaBudgetReady) {
            ArmyDef *transport=CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,attacker->name);
            seaBudget=transport?transport->movement:1;seaBudgetReady=true;
        }
        available=seaBudget;
    }
    if(available<entryCost)return false;
    if(aiTransport&&targetArea->country!=attacker)return false;
    return future?PlanningCanContainArmy(targetArea,army):targetArea->CanContainArmy(army);
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    AIStrategy::PlanningMoveContext context(ArmyAreaID,ArmyIndex,futureTurn);
    return context.CanMoveTo(StartAreaID,TargetAreaID);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp", before: &[r############"bool CActionAssist::aiCheckMoveable(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, false);
}

bool AIStrategy::CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, true);
}
"############], after: r############"bool CActionAssist::aiCheckMoveable(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    // Runtime path searches share the same predicate through one movement context.
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, false);
}

bool AIStrategy::CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, true);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp", before: &[r############"void CActionAssist::actionToNextArea(int mode, int areaId, int armyIndex, int) {
    CArea *source = g_Scene.GetArea(areaId);
    if (source == nullptr || armyIndex < 0 || armyIndex >= source->armyCount) return;
    CArmy *army = source != nullptr ? source->GetArmy(armyIndex) : nullptr;
    if (source == nullptr || source->country == nullptr || army == nullptr ||
        army->basicAbilities == nullptr || !source->info.enable || !army->active) return;
    CCountry *country = source->country;
    auto add = [&](int target, int value, bool attack) {
        if(!attack&&target!=areaId)value=AIStrategy::ConstrainMoveValue(source,g_Scene.GetArea(target),army,value);
        this->targetNode.actionToNextAreaArmyIndex = armyIndex;
        this->targetNode.actionToNextAreaTargetId = target;
        this->targetNode.targetValue = value;
        CArea *area = g_Scene.GetArea(target);
        this->targetNode.targetIsPlayer = area != nullptr && area->country != nullptr && !area->country->ai;
        if (attack) AIStrategy::MarkAttackCandidate(areaId, target, armyIndex);
        this->actionToNextAreaTargetIdList.push_back(this->targetNode);
    };
    if (mode == 0x1000) {
        add(areaId, 0, false);
        return;
    }
    if (IsConquestScenarioArmyMovementBlocked(army, areaId)) return;
    if (army->movement <= 0) return;
    if (mode == 0x3000) {
        for (const auto &option : AIStrategy::AttackOptions(army)) add(option.first, option.second, true);
        if (army->IsTransport()) {
            for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
                if (!g_Scene.CheckAttackable(areaId, id, armyIndex)) continue;
                CArea *target = g_Scene.GetArea(id);
                if (!AIStrategy::HasSufficientAirborneSupport(
                        AIStrategy::FriendlyLandSupportHp(country, id, 2),
                        AIStrategy::EnemySupportHp(country, id, 1))) continue;
                add(id, AIStrategy::MoveValue(source, target, army, 1), true);
            }
        }
        return;
    }
    if (mode == 0x2000) {
        int campaignStep = -1, campaignValue = 0;
        if (AIStrategy::CampaignMove(army, campaignStep, campaignValue) &&
            g_Scene.CheckMoveable(areaId, campaignStep, armyIndex)) {
            const int cost = GetArmyTransitionMovementCost(army, areaId, campaignStep);
            add(campaignStep, AIStrategy::MoveValue(source, g_Scene.GetArea(campaignStep), army, cost) + campaignValue, false);
        }
        int operationStep = -1, operationValue = 0;
        if (AIStrategy::OperationMove(army, operationStep, operationValue) &&
            g_Scene.CheckMoveable(areaId, operationStep, armyIndex)) {
            const int cost = GetArmyTransitionMovementCost(army, areaId, operationStep);
            add(operationStep, AIStrategy::MoveValue(source, g_Scene.GetArea(operationStep), army, cost) + operationValue, false);
        }
        const auto &reachable = AIStrategy::PlanningReachableMoves(areaId, armyIndex);
        for (const auto &move : reachable) {
            const int id = move.first, cost = move.second;
            CArea *target = g_Scene.GetArea(id);
            int score = AIStrategy::MoveValue(source, target, army, cost);
            if (army->movement > cost)
                score += AIStrategy::FiringPositionValue(source, target, armyIndex);
            add(id, score, false);
        }
        return;
    }
    if (mode == 0x4000) {
        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
        CArea *target = g_Scene.GetArea(next);
        const int cost = GetArmyTransitionMovementCost(army, areaId, next);
        int value = AIStrategy::MoveValue(source, target, army, cost);
        value += 80 + std::min(360, this->targetNodeType * 40);
        value += AIStrategy::StrategicMoveValue(army, next);
        add(next, value, false);
    }
}
"############], after: r############"void CActionAssist::actionToNextArea(int mode, int areaId, int armyIndex, int) {
    CArea *source = g_Scene.GetArea(areaId);
    if (source == nullptr || armyIndex < 0 || armyIndex >= source->armyCount) return;
    CArmy *army = source != nullptr ? source->GetArmy(armyIndex) : nullptr;
    if (source == nullptr || source->country == nullptr || army == nullptr ||
        army->basicAbilities == nullptr || !source->info.enable || !army->active) return;
    CCountry *country = source->country;
    auto add = [&](int target, int value, bool attack) {
        if(!attack&&target!=areaId)value=AIStrategy::ConstrainMoveValue(source,g_Scene.GetArea(target),army,value);
        this->targetNode.actionToNextAreaArmyIndex = armyIndex;
        this->targetNode.actionToNextAreaTargetId = target;
        this->targetNode.targetValue = value;
        CArea *area = g_Scene.GetArea(target);
        this->targetNode.targetIsPlayer = area != nullptr && area->country != nullptr && !area->country->ai;
        if (attack) AIStrategy::MarkAttackCandidate(areaId, target, armyIndex);
        this->actionToNextAreaTargetIdList.push_back(this->targetNode);
    };
    if (mode == 0x1000) {
        add(areaId, 0, false);
        return;
    }
    if (IsConquestScenarioArmyMovementBlocked(army, areaId)) return;
    if (army->movement <= 0) return;
    auto canMove = [&](int target) {
        return AIStrategy::PlanningScopeActive() ? AIStrategy::PlanningCanMove(areaId,target,armyIndex) :
            g_Scene.CheckMoveable(areaId,target,armyIndex);
    };
    if (mode == 0x3000) {
        for (const auto &option : AIStrategy::AttackOptions(army)) add(option.first, option.second, true);
        if (army->IsTransport()) {
            for (int id = 0; id < g_Scene.GetNumAreas(); ++id) {
                if (!g_Scene.CheckAttackable(areaId, id, armyIndex)) continue;
                CArea *target = g_Scene.GetArea(id);
                if (!AIStrategy::HasSufficientAirborneSupport(
                        AIStrategy::FriendlyLandSupportHp(country, id, 2),
                        AIStrategy::EnemySupportHp(country, id, 1))) continue;
                add(id, AIStrategy::MoveValue(source, target, army, 1), true);
            }
        }
        return;
    }
    if (mode == 0x2000) {
        int campaignStep = -1, campaignValue = 0;
        if (AIStrategy::CampaignMove(army, campaignStep, campaignValue) &&
            canMove(campaignStep)) {
            const int cost = GetArmyTransitionMovementCost(army, areaId, campaignStep);
            add(campaignStep, AIStrategy::MoveValue(source, g_Scene.GetArea(campaignStep), army, cost) + campaignValue, false);
        }
        int operationStep = -1, operationValue = 0;
        if (AIStrategy::OperationMove(army, operationStep, operationValue) &&
            canMove(operationStep)) {
            const int cost = GetArmyTransitionMovementCost(army, areaId, operationStep);
            add(operationStep, AIStrategy::MoveValue(source, g_Scene.GetArea(operationStep), army, cost) + operationValue, false);
        }
        const auto &reachable = AIStrategy::PlanningReachableMoves(areaId, armyIndex);
        for (const auto &move : reachable) {
            const int id = move.first, cost = move.second;
            CArea *target = g_Scene.GetArea(id);
            int score = AIStrategy::MoveValue(source, target, army, cost);
            if (army->movement > cost)
                score += AIStrategy::FiringPositionValue(source, target, armyIndex);
            add(id, score, false);
        }
        return;
    }
    if (mode == 0x4000) {
        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !canMove(next)) return;
        CArea *target = g_Scene.GetArea(next);
        const int cost = GetArmyTransitionMovementCost(army, areaId, next);
        int value = AIStrategy::MoveValue(source, target, army, cost);
        value += 80 + std::min(360, this->targetNodeType * 40);
        value += AIStrategy::StrategicMoveValue(army, next);
        add(next, value, false);
    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp", before: &[r############"bool CArea::CanContainArmy(CArmy *armyIn) {
    if (armyIn == nullptr || !this->info.enable) return false;
    if (!AreaHasUnitSpace(this) || this->armyMovingIn != nullptr) return false;

    if (!this->info.sea && armyIn->IsNavy()) return false;

    if (this->info.sea && !armyIn->IsNavy() && !armyIn->HasCard(CARRIER) &&
        !(armyIn->basicAbilities != nullptr && armyIn->basicAbilities->CanSailWithoutTransport())) return false;
    int i, TroopCount = 0, NavyCount = 0;
    for (i = 0; i < this->armyCount; i++) {
        CArmy *army = this->GetArmy(i);
        if (army == nullptr) {
            continue;
        }
        if (army->IsNavy()) {
            NavyCount++;
        } else {
            TroopCount++;
        }
    }

    CArmy *pending[] = {this->armyDrafting, this->armyMovingToFront};
    for (int p = 0; p < 2; ++p) {
        if (pending[p] == nullptr) continue;
        bool counted = p > 0 && pending[p] == pending[0];
        for (int j = 0; j < this->armyCount; ++j) counted |= this->army[j] == pending[p];
        if (counted) continue;
        if (pending[p]->IsNavy()) ++NavyCount;
        else ++TroopCount;
    }
    if (armyIn->IsNavy())
        NavyCount++;
    else
        TroopCount++;

    if (NavyCount > AREA_NAVY_LIMIT)
        return false;
    if (NavyCount == AREA_NAVY_LIMIT && TroopCount > 0)
        return false;
    if (TroopCount > AREA_TROOP_LIMIT)
        return false;
    return true;
}
"############], after: r############"bool CArea::CanContainArmy(CArmy *armyIn) {
    return AreaSupportsArmyKind(this,armyIn)&&AreaCanAcceptArmyKind(this,armyIn->IsNavy());
}

bool AreaSupportsArmyKind(CArea *area,CArmy *armyIn) {
    if (armyIn == nullptr || !area->info.enable) return false;

    if (!area->info.sea && armyIn->IsNavy()) return false;

    if (area->info.sea && !armyIn->IsNavy() && !armyIn->HasCard(CARRIER) &&
        !(armyIn->basicAbilities != nullptr && armyIn->basicAbilities->CanSailWithoutTransport())) return false;
    return true;
}

bool AreaCanAcceptArmyKind(CArea *area, bool navy) {
    if (!AreaHasUnitSpace(area) || area->armyMovingIn != nullptr) return false;
    int i, TroopCount = 0, NavyCount = 0;
    for (i = 0; i < area->armyCount; i++) {
        CArmy *army = area->GetArmy(i);
        if (army == nullptr) {
            continue;
        }
        if (army->IsNavy()) {
            NavyCount++;
        } else {
            TroopCount++;
        }
    }

    CArmy *pending[] = {area->armyDrafting, area->armyMovingToFront};
    for (int p = 0; p < 2; ++p) {
        if (pending[p] == nullptr) continue;
        bool counted = p > 0 && pending[p] == pending[0];
        for (int j = 0; j < area->armyCount; ++j) counted |= area->army[j] == pending[p];
        if (counted) continue;
        if (pending[p]->IsNavy()) ++NavyCount;
        else ++TroopCount;
    }
    if (navy)
        NavyCount++;
    else
        TroopCount++;

    if (NavyCount > AREA_NAVY_LIMIT)
        return false;
    if (NavyCount == AREA_NAVY_LIMIT && TroopCount > 0)
        return false;
    if (TroopCount > AREA_TROOP_LIMIT)
        return false;
    return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/CArmy.cpp", before: &[r############"static std::string NormalizeArmyInstanceId(const char *instanceId) {
    if (instanceId == nullptr) return {};
    const std::string value(instanceId);
    if (value.empty() || value.size() > 64) return {};
    for (unsigned char byte: value) {
        if (byte < 0x21u || byte > 0x7eu) return {};
    }
    return value;
}
"############], after: r############"static std::string NormalizeArmyInstanceId(const char *instanceId) {
    // Planning lookups borrow the full identifier; it has no embedded NUL bytes.
    if (instanceId == nullptr) return {};
    const std::string value(instanceId);
    if (value.empty() || value.size() > 64) return {};
    for (unsigned char byte: value) {
        if (byte < 0x21u || byte > 0x7eu) return {};
    }
    return value;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/CArmy.cpp", before: &[r############"void SetArmyInstanceId(CArmy *army, const char *instanceId) {
    if (army == nullptr) return;
    std::string normalized = NormalizeArmyInstanceId(instanceId);
    if (normalized.empty()) g_instanceArmyIds.erase(army);
    else g_instanceArmyIds[army] = std::move(normalized);
}
"############], after: r############"void SetArmyInstanceId(CArmy *army, const char *instanceId) {
    if (army == nullptr) return;
    std::string normalized = NormalizeArmyInstanceId(instanceId);
    if (normalized.empty()) g_instanceArmyIds.erase(army);
    else g_instanceArmyIds[army] = std::move(normalized);
    AIStrategy::PlanningArmyChanged(army);
}

const std::string *AIStrategy::PlanningArmyIdentity(const CArmy *army) {
    auto found = g_instanceArmyIds.find(army);
    return found == g_instanceArmyIds.end() ? nullptr : &found->second;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/CArmy.cpp", before: &[r############"const char *GetArmyInstanceId(const CArmy *army) {
    auto found = g_instanceArmyIds.find(army);
    return found == g_instanceArmyIds.end() ? nullptr : found->second.c_str();
}
"############], after: r############"const char *GetArmyInstanceId(const CArmy *army) {
    const auto identity = AIStrategy::PlanningArmyIdentity(army);
    return identity ? identity->c_str() : nullptr;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/CArmy.cpp", before: &[r############"void CArmy::Init(ArmyDef *armyDef, CCountry *country_in) {
    FixedArmyMaintenanceOverrides().erase(this);
    g_instanceArmyOverrideMasks.erase(this);
    g_instanceArmyDisplayNames.erase(this);
    g_instanceArmyIds.erase(this);
    if (armyDef == nullptr) {
        this->basicAbilities = nullptr;
        this->country = country_in;
        this->hp = 0;
        this->maxHp = 0;
        this->cards = 0;
        this->level = 0;
        this->movement = 0;
        this->exp = 0;
        this->morale = MORALE_NORMAL;
        this->moraleUpTurn = 0;
        this->direction = 1.0;
        this->active = false;
        return;
    }
    this->basicAbilities = armyDef;
    this->country = country_in;
    this->hp = armyDef->hp;;
    this->maxHp = armyDef->hp;
    this->cards = 0;
    this->level = 0;
    this->movement = armyDef->movement;
    this->exp = 0;
    this->morale = MORALE_NORMAL;
    this->moraleUpTurn = 0;
    this->direction = 1.0;
    this->active = false;
    this->ResetMaxStrength(false);
    SimulationOnUnitSpawned(this);
}
"############], after: r############"void CArmy::Init(ArmyDef *armyDef, CCountry *country_in) {
    FixedArmyMaintenanceOverrides().erase(this);
    g_instanceArmyOverrideMasks.erase(this);
    g_instanceArmyDisplayNames.erase(this);
    SetArmyInstanceId(this,nullptr);
    if (armyDef == nullptr) {
        this->basicAbilities = nullptr;
        this->country = country_in;
        this->hp = 0;
        this->maxHp = 0;
        this->cards = 0;
        this->level = 0;
        this->movement = 0;
        this->exp = 0;
        this->morale = MORALE_NORMAL;
        this->moraleUpTurn = 0;
        this->direction = 1.0;
        this->active = false;
        return;
    }
    this->basicAbilities = armyDef;
    this->country = country_in;
    this->hp = armyDef->hp;;
    this->maxHp = armyDef->hp;
    this->cards = 0;
    this->level = 0;
    this->movement = armyDef->movement;
    this->exp = 0;
    this->morale = MORALE_NORMAL;
    this->moraleUpTurn = 0;
    this->direction = 1.0;
    this->active = false;
    this->ResetMaxStrength(false);
    SimulationOnUnitSpawned(this);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"#include "../LlmCommander.h"
#include "../../simulation/SimulationRuntime.h"
"############], after: r############"#include "../LlmCommander.h"
#include "../GameplayRules.h"
#include "../../simulation/SimulationRuntime.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"#include "../AreaMovementCost.h"
#include <functional>
"############], after: r############"#include "../AreaMovementCost.h"
#include "../ai/AIPlanningCache.h"
#include <functional>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"static bool CanContinueMoveThrough(CArea *startArea, CArea *nextArea, CArmy *army) {
    if (startArea == nullptr || nextArea == nullptr || army == nullptr ||
        !startArea->info.enable || !nextArea->info.enable)
        return false;
    if (nextArea->armyCount > 0 && nextArea->country != startArea->country)
        return false;
    if (nextArea->info.sea)
        return army->IsNavy() || (army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport());
    return nextArea->country == startArea->country || nextArea->armyCount <= 0;
}

static bool CanMoveFromPathNode(CArea *startArea, CArea *currentArea, CArea *nextArea, CArmy *army,
                                int armyIndex, int startAreaId) {
    if (startArea == nullptr || currentArea == nullptr || nextArea == nullptr || army == nullptr ||
        !startArea->info.enable || !currentArea->info.enable || !nextArea->info.enable)
        return false;
    if (currentArea->id != startAreaId && nextArea->info.sea && !army->IsNavy() &&
        !(army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport()))
        return false;
    return CActionAssist::Instance()->aiCheckMoveable(currentArea->id, nextArea->id, armyIndex,
                                                      startAreaId);
}
"############], after: r############"static bool CanContinueMoveThrough(CArea *startArea, CArea *nextArea, CArmy *army) {
    if (startArea == nullptr || nextArea == nullptr || army == nullptr ||
        !startArea->info.enable || !nextArea->info.enable)
        return false;
    if (nextArea->armyCount > 0 && nextArea->country != startArea->country)
        return false;
    if (nextArea->info.sea)
        return army->IsNavy() || (army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport());
    return nextArea->country == startArea->country || nextArea->armyCount <= 0;
}

static bool CanMoveFromPathNode(CArea *startArea, CArea *currentArea, CArea *nextArea, CArmy *army,
                                int startAreaId, AIStrategy::PlanningMoveContext &movement) {
    if (startArea == nullptr || currentArea == nullptr || nextArea == nullptr || army == nullptr ||
        !startArea->info.enable || !currentArea->info.enable || !nextArea->info.enable)
        return false;
    if (currentArea->id != startAreaId && nextArea->info.sea && !army->IsNavy() &&
        !(army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport()))
        return false;
    return movement.CanMoveTo(currentArea->id, nextArea->id);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"static const MoveSearchWorkspace &SearchMoveDistances(CScene *scene, int startAreaId, int armyIndex) {
    static thread_local MoveSearchWorkspace search;
    search.areaCount = 0;
    search.reached.clear();
    if (scene == nullptr) return search;
    const int areaCount = scene->GetNumAreas();
    if (startAreaId < 0 || startAreaId >= areaCount) return search;
    CArea *startArea = scene->GetArea(startAreaId);
    if (startArea == nullptr || !startArea->info.enable || armyIndex < 0 || startArea->armyCount <= armyIndex)
        return search;
    CArmy *army = startArea->GetArmy(armyIndex);
    if (army == nullptr || army->movement <= 0) return search;
    search.areaCount = areaCount;
    search.distances.resize(areaCount);
    search.previous.resize(areaCount);
    search.visited.resize(areaCount, 0);
    if (++search.generation == 0) {
        std::fill(search.visited.begin(), search.visited.end(), 0);
        search.generation = 1;
    }
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    search.distances[startAreaId] = 0;
    search.previous[startAreaId] = -1;
    search.visited[startAreaId] = search.generation;
    search.reached.push_back(startAreaId);
    pending.push({0, startAreaId});
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != search.Distance(current) || cost >= army->movement) continue;
        CArea *currentArea = scene->GetArea(current);
        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            const int entryCost = GetArmyTransitionMovementCost(army, current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (search.Distance(next) >= 0 && search.Distance(next) <= nextCost) continue;
            CArea *nextArea = scene->GetArea(next);
            if (!CanMoveFromPathNode(startArea, currentArea, nextArea, army, armyIndex, startAreaId)) continue;
            if (search.visited[next] != search.generation) search.reached.push_back(next);
            search.visited[next] = search.generation;
            search.distances[next] = nextCost;
            search.previous[next] = current;
            if (CanContinueMoveThrough(startArea, nextArea, army)) pending.push({nextCost, next});
        }
    }
    return search;
}

static std::vector<int> GetMoveDistancesFrom(CScene *scene, int startAreaId, int armyIndex) {
    const auto &search = SearchMoveDistances(scene, startAreaId, armyIndex);
    std::vector<int> distances(search.areaCount, -1);
    for (int id : search.reached) distances[id] = search.distances[id];
    return distances;
}

std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex) {
    return GetMoveDistancesFrom(&g_Scene, startAreaId, armyIndex);
}

std::vector<std::pair<int, int>> GetAreaReachableMoves(int startAreaId, int armyIndex) {
    const auto &search = SearchMoveDistances(&g_Scene, startAreaId, armyIndex);
    std::vector<std::pair<int, int>> moves;
    moves.reserve(search.reached.size());
    for (int id : search.reached) {
        if (search.distances[id] > 0) moves.emplace_back(id, search.distances[id]);
    }
    std::sort(moves.begin(), moves.end());
    return moves;
}
"############], after: r############"static const MoveSearchWorkspace &SearchMoveDistances(CScene *scene, int startAreaId, int armyIndex) {
    // Planning movement reuse retains this complete search and entrance rules.
    static thread_local MoveSearchWorkspace search;
    search.areaCount = 0;
    search.reached.clear();
    if (scene == nullptr) return search;
    const int areaCount = scene->GetNumAreas();
    if (startAreaId < 0 || startAreaId >= areaCount) return search;
    CArea *startArea = scene->GetArea(startAreaId);
    if (startArea == nullptr || !startArea->info.enable || armyIndex < 0 || startArea->armyCount <= armyIndex)
        return search;
    CArmy *army = startArea->GetArmy(armyIndex);
    if (army == nullptr || army->movement <= 0) return search;
    // Source attributes stay fixed throughout this synchronous search.
    AIStrategy::PlanningMoveContext movement(startAreaId, armyIndex, false);
    search.areaCount = areaCount;
    search.distances.resize(areaCount);
    search.previous.resize(areaCount);
    search.visited.resize(areaCount, 0);
    if (++search.generation == 0) {
        std::fill(search.visited.begin(), search.visited.end(), 0);
        search.generation = 1;
    }
    typedef std::pair<int, int> CostNode;
    std::priority_queue<CostNode, std::vector<CostNode>, std::greater<CostNode>> pending;
    search.distances[startAreaId] = 0;
    search.previous[startAreaId] = -1;
    search.visited[startAreaId] = search.generation;
    search.reached.push_back(startAreaId);
    pending.push({0, startAreaId});
    while (!pending.empty()) {
        const CostNode node = pending.top();
        pending.pop();
        const int cost = node.first, current = node.second;
        if (cost != search.Distance(current) || cost >= army->movement) continue;
        CArea *currentArea = scene->GetArea(current);
        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            const int entryCost = GetArmyTransitionMovementCost(army, current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (search.Distance(next) >= 0 && search.Distance(next) <= nextCost) continue;
            CArea *nextArea = scene->GetArea(next);
            if (!CanMoveFromPathNode(startArea, currentArea, nextArea, army, startAreaId, movement)) continue;
            if (search.visited[next] != search.generation) search.reached.push_back(next);
            search.visited[next] = search.generation;
            search.distances[next] = nextCost;
            search.previous[next] = current;
            if (CanContinueMoveThrough(startArea, nextArea, army)) pending.push({nextCost, next});
        }
    }
    return search;
}

static std::vector<int> GetMoveDistancesFrom(CScene *scene, int startAreaId, int armyIndex) {
    const auto &search = SearchMoveDistances(scene, startAreaId, armyIndex);
    std::vector<int> distances(search.areaCount, -1);
    for (int id : search.reached) distances[id] = search.distances[id];
    return distances;
}

std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex) {
    return GetMoveDistancesFrom(&g_Scene, startAreaId, armyIndex);
}

std::vector<std::pair<int, int>> GetAreaReachableMoves(int startAreaId, int armyIndex) {
    const auto &search = SearchMoveDistances(&g_Scene, startAreaId, armyIndex);
    std::vector<std::pair<int, int>> moves;
    moves.reserve(search.reached.size());
    for (int id : search.reached) {
        if (search.distances[id] > 0) moves.emplace_back(id, search.distances[id]);
    }
    std::sort(moves.begin(), moves.end());
    return moves;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"int CScene::GetTwoAreasDistanceSquare(int areaId1, int areaId2) {
    CArea *area1 = this->GetArea(areaId1);
    CArea *area2 = this->GetArea(areaId2);
    if (area1 == nullptr || area2 == nullptr)
        return 0;
    float xDistance = WorldWrap::Delta(
            (float)area1->info.armyPos[0],
            (float)area2->info.armyPos[0],
            this->camera.mapSize[0]);
    float yDistance = (float)(area2->info.armyPos[1] - area1->info.armyPos[1]);
    return (int)(xDistance * xDistance + yDistance * yDistance);
}
"############], after: r############"int CScene::GetTwoAreasDistanceSquare(int areaId1, int areaId2) {
    // Campaign evaluation reuses this pure coordinate query within one calculation.
    CArea *area1 = this->GetArea(areaId1);
    CArea *area2 = this->GetArea(areaId2);
    if (area1 == nullptr || area2 == nullptr)
        return 0;
    float xDistance = WorldWrap::Delta(
            (float)area1->info.armyPos[0],
            (float)area2->info.armyPos[0],
            this->camera.mapSize[0]);
    float yDistance = (float)(area2->info.armyPos[1] - area1->info.armyPos[1]);
    return (int)(xDistance * xDistance + yDistance * yDistance);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"float CScene::GetTwoAreasDistance(int areaId1, int areaId2) {
    return sqrtf((float)this->GetTwoAreasDistanceSquare(areaId1, areaId2));
}
"############], after: r############"float CScene::GetTwoAreasDistance(int areaId1, int areaId2) {
    // Preserve the squared-distance integer truncation before taking the root.
    return sqrtf((float)this->GetTwoAreasDistanceSquare(areaId1, areaId2));
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"bool CScene::CheckMoveable(int StartAreaID, int TargetAreaID, int ArmyIndex) {
    return this->GetMoveDistance(StartAreaID, TargetAreaID, ArmyIndex) > 0;
}

int CScene::GetMoveDistance(int startAreaId, int targetAreaId, int armyIndex) {
    if (startAreaId == targetAreaId) return 0;
    return SearchMoveDistances(this, startAreaId, armyIndex).Distance(targetAreaId);
}
"############], after: r############"bool CScene::CheckMoveable(int StartAreaID, int TargetAreaID, int ArmyIndex) {
    // Planning movement reuse must preserve this positive-distance predicate.
    return this->GetMoveDistance(StartAreaID, TargetAreaID, ArmyIndex) > 0;
}

int CScene::GetMoveDistance(int startAreaId, int targetAreaId, int armyIndex) {
    if (startAreaId == targetAreaId) return 0;
    return SearchMoveDistances(this, startAreaId, armyIndex).Distance(targetAreaId);
}
"############ },
];
