use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"}
PlanningDependency forecastRosterRules;
struct AppliedForecast {
    ArmyForecast *forecast=nullptr;
    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
    std::vector<ContactState> contacts;
    PlanningDependency footprint;
    bool footprintReady=false;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::map<CArmy *, ArmyForecast> breachArmyForecasts;
std::map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
class ChangedThreatAreas {
    std::vector<int> ids;
    std::vector<unsigned char> present;
    bool ordered=true;
public:
    void insert(int id) {
        if(static_cast<size_t>(id)>=present.size())present.resize(id+1,0);
        if(present[id])return;
        present[id]=1;ids.push_back(id);ordered=false;
"######],
        after: r######"}
PlanningDependency forecastRosterRules;
struct AppliedForecast {
    ArmyForecast *forecast=nullptr;
    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
    std::vector<ContactState> contacts;
    PlanningDependency footprint;
    bool footprintReady=false;
};
// These tables are keyed lookups. Evaluation order still comes from the sorted
// pending roster and ordered target/contact vectors below.
std::unordered_map<CArmy *, ReachForecast> reachForecasts;
std::unordered_map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::unordered_map<CArmy *, ArmyForecast> armyForecasts;
std::unordered_map<CArmy *, ArmyForecast> breachArmyForecasts;
std::unordered_map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
class ChangedThreatAreas {
    std::vector<int> ids;
    std::vector<unsigned char> present;
    bool ordered=true;
public:
    void insert(int id) {
        if(static_cast<size_t>(id)>=present.size())present.resize(id+1,0);
        if(present[id])return;
        present[id]=1;ids.push_back(id);ordered=false;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"std::uint64_t reachWorldEpoch = 0;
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
    ChangedThreatAreas changed;
    std::vector<std::vector<ThreatContact>> resolved;
    std::vector<unsigned char> ready;
    void Clear() {
        ordinary=true;values.clear();contacts.clear();armies.clear();owners.clear();
        reach.clear();applied.clear();changed.clear();
        resolved.clear();ready.clear();
    }
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
"######],
        after: r######"std::uint64_t reachWorldEpoch = 0;
unsigned int victoryRevision = 0;
bool ordinaryForecastPass=false;
struct ThreatLayer {
    bool ordinary=true;
    std::vector<Threat> values;
    std::vector<std::vector<ContactState>> contacts;
    std::vector<std::vector<CArmy *>> armies;
    std::vector<std::vector<ForecastOwner>> owners;
    std::map<CArmy *,std::vector<int>> reach;
    std::unordered_map<CArmy *,AppliedForecast> applied;
    ChangedThreatAreas changed;
    std::vector<std::vector<ThreatContact>> resolved;
    std::vector<unsigned char> ready;
    void Clear() {
        ordinary=true;values.clear();contacts.clear();armies.clear();owners.clear();
        reach.clear();applied.clear();changed.clear();
        resolved.clear();ready.clear();
    }
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        auto applied=appliedForecasts.find(army);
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
    const bool geometryOnly=!army->IsTransport()&&!breachSeeds.count(army);
    if(geometryOnly)for(auto &entry:reach.contacts) {
        // Without a breached stack all paths in one wave carry the same HP.
        // Refresh that payload without searching the unchanged movement graph.
        const int hp=entry.first<count?army->hp:std::min(army->GetMaxStrength(),army->hp+CombatRecovery(army));
        entry.second.hp=hp;
        if(entry.second.capturePosition>=0)entry.second.captureHp=hp;
    }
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
"######],
        after: r######"        auto applied=appliedForecasts.find(army);
        if(applied!=appliedForecasts.end()) {
            RemoveForecast(army,applied->second);appliedForecasts.erase(applied);
        }
        auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end())known->second.dependency.Clear();
        auto breached=breachArmyForecasts.find(army);
        if(breached!=breachArmyForecasts.end())breached->second.dependency.Clear();
        return;
    }
    const auto seeds=breachSeeds.find(army);
    const bool breached=seeds!=breachSeeds.end();
    if(!breached) {
        const auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end()&&known->second.appliedRevision[ordinaryForecastPass?1:0]==known->second.revision&&
           known->second.dependency.Valid())return;
    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breached?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = breached?breachReachForecasts[army]:reachForecasts[army];
    const bool transport=army->IsTransport(),navy=army->IsNavy();
    const bool sailor=army->basicAbilities->CanSailWithoutTransport();
    const bool ownerAi=IsDiplomacyAiControlled(owner);
    const int maxHp=army->GetMaxStrength(),recovery=CombatRecovery(army);
    const bool geometryOnly=!transport&&!breached;
    if(geometryOnly)for(auto &entry:reach.contacts) {
        // Without a breached stack all paths in one wave carry the same HP.
        // Refresh that payload without searching the unchanged movement graph.
        const int hp=entry.first<count?army->hp:std::min(maxHp,army->hp+recovery);
        entry.second.hp=hp;
        if(entry.second.capturePosition>=0)entry.second.captureHp=hp;
    }
    std::vector<ContactState> seedsState;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            previous=contact;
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
"######],
        after: r######"            previous=contact;
        }
        else {
            scratch.contactSeen[key]=generation;scratch.contactIndex[key]=static_cast<int>(reach.contacts.size());
            reach.contacts.emplace_back(key,contact);
        }
    };
    auto setCapture=[&](int key,int position,int movement,int hp,int cost) {
        if(!findContact(key))setContact(key,{position,movement,hp,true,true});
        auto &contact=reach.contacts[scratch.contactIndex[key]].second;
        const int previousCost=contact.capturePosition<0||transport?1:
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            affected[key] = generation;
            targetIndex[key]=static_cast<int>(reach.targets.size());
            reach.targets.emplace_back(key,capture);
        } else {
            reach.targets[targetIndex[key]].second |= capture;
        }
    };
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    bool seaMovementReady=false;int seaMovement=0;
    auto nextMovement=[&](CArea *position) {
        if(!army->country||!position->info.sea||army->IsNavy()||army->basicAbilities->CanSailWithoutTransport())
            return TurnMovement(army,position);
        if(!seaMovementReady){seaMovement=TurnMovement(army,position);seaMovementReady=true;}
        return seaMovement;
    };
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
"######],
        after: r######"            affected[key] = generation;
            targetIndex[key]=static_cast<int>(reach.targets.size());
            reach.targets.emplace_back(key,capture);
        } else {
            reach.targets[targetIndex[key]].second |= capture;
        }
    };
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    bool seaMovementReady=false;int seaMovement=0;
    auto nextMovement=[&](CArea *position) {
        if(!army->country||!position->info.sea||navy||sailor)
            return TurnMovement(army,position);
        if(!seaMovementReady){seaMovement=TurnMovement(army,position);seaMovementReady=true;}
        return seaMovement;
    };
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        watchProjection(current);
        const bool transitOnly=current!=source->id&&movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
        if (current != source->id&&!transitOnly) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0&&!transitOnly) {
            const int key = (2 + breached) * count + current, restored = nextMovement(position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(army->GetMaxStrength(),projectedHp+CombatRecovery(army));
                pending.emplace(-1, restored, current, breached);
            }
        }
        if (left <= 0) continue;
        ArmyDef *ability = army->basicAbilities;
        auto canOccupyVacated = [&](CArea *target) {
            if(!target)return false;
            const int id=target->id;
            if(scratch.occupancySeen[id]==generation)return scratch.occupancyAllowed[id]!=0;
            const bool allowed=target->info.enable && ability->canOccupy &&
                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
            scratch.occupancySeen[id]=generation;scratch.occupancyAllowed[id]=allowed;
            return allowed;
        };
        auto &attackRange=scratch.attackRange;attackRange.clear();
        if(!army->IsTransport()&&!transitOnly)FillPlanningAttackRange(owner,army,position,attackRange);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);watchProjection(targetId);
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
                    watchProjection(id);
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
            watchProjection(next);
            const bool vacantCapture = !army->IsTransport() && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                entryBudget=std::min(entryBudget,nextMovement(target));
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
            if (!movement.CanMoveToAdjacent(current,next,entryCost,true)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, nextMovement(target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    std::sort(reach.targets.begin(),reach.targets.end());
"######],
        after: r######"        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        watchProjection(current);
        const bool transitOnly=current!=source->id&&movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
        if (current != source->id&&!transitOnly) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0&&!transitOnly) {
            const int key = (2 + breached) * count + current, restored = nextMovement(position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(maxHp,projectedHp+recovery);
                pending.emplace(-1, restored, current, breached);
            }
        }
        if (left <= 0) continue;
        ArmyDef *ability = army->basicAbilities;
        auto canOccupyVacated = [&](CArea *target) {
            if(!target)return false;
            const int id=target->id;
            if(scratch.occupancySeen[id]==generation)return scratch.occupancyAllowed[id]!=0;
            const bool allowed=target->info.enable && ability->canOccupy &&
                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !navy :
                    navy || army->HasCard(CARRIER) || sailor) &&
                CanCountryOccupyArea(owner,target,ownerAi);
            scratch.occupancySeen[id]=generation;scratch.occupancyAllowed[id]=allowed;
            return allowed;
        };
        auto &attackRange=scratch.attackRange;attackRange.clear();
        if(!transport&&!transitOnly)FillPlanningAttackRange(owner,army,position,attackRange);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);watchProjection(targetId);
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
                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),ownerAi))
                mark(targetId,true);
        }
        if (transport) {
            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (current == source->id && army->hp > maxHp / 2) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    watchProjection(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    // Reserve against landing after the last defender leaves, not only after it has left.
                    if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                        GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, ownerAi))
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
            watchProjection(next);
            const bool vacantCapture = !transport && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !navy && !sailor)
                entryBudget=std::min(entryBudget,nextMovement(target));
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
            if (!movement.CanMoveToAdjacent(current,next,entryCost,true)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !navy && !sailor)
                available = std::min(available, nextMovement(target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    std::sort(reach.targets.begin(),reach.targets.end());
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    const bool rosterChanged=fresh||!forecastRosterRules.Valid();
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
        if(PlanningArmyArea(army)<0)reachForecasts.erase(army);
        breachReachForecasts.erase(army);breachArmyForecasts.erase(army);armyForecasts.erase(army);
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-ordinary");
    RefreshLiveIdentities(fresh);
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        CArea *area=g_Scene.GetArea(live->second);ForecastArmy(country,area,area->GetArmyIdx(army));
    }
    UpdateThreats(count);
    }
    // Resolve a complete first wave at a blocking stack before projecting through it.
    // The surviving attackers carry their spent movement and lost HP into the rear.
    {
    MAP_TIMING_SCOPE("ai-forecast-seeds");
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->country!=country||area->armyCount<=0||!threats[id].capture)continue;
"######],
        after: r######"    const bool rosterChanged=fresh||!forecastRosterRules.Valid();
    if(rosterChanged) {
        PlanningReadScope read(forecastRosterRules);WatchPlanningRules();
        for(const auto &entry:PlanningArmies())pendingForecasts.insert(entry.first);
        for(const auto &entry:armyForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:appliedForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:ordinaryThreats.applied)pendingForecasts.insert(entry.first);
    } else pendingForecasts.insert(PlanningChangedArmies().begin(),PlanningChangedArmies().end());
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    auto incoming=[&](CArmy *army) {
        const int location=PlanningArmyArea(army);
        return location>=0&&IsIncomingEnemy(country,g_Scene.GetArea(location));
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
        if(PlanningArmyArea(army)<0)reachForecasts.erase(army);
        breachReachForecasts.erase(army);breachArmyForecasts.erase(army);armyForecasts.erase(army);
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-ordinary");
    RefreshLiveIdentities(fresh);
    for(CArmy *army:pendingForecasts) {
        const int location=PlanningArmyArea(army);if(location<0)continue;
        CArea *area=g_Scene.GetArea(location);ForecastArmy(country,area,area->GetArmyIdx(army));
    }
    UpdateThreats(count);
    }
    // Resolve a complete first wave at a blocking stack before projecting through it.
    // The surviving attackers carry their spent movement and lost HP into the rear.
    {
    MAP_TIMING_SCOPE("ai-forecast-seeds");
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->country!=country||area->armyCount<=0||!threats[id].capture)continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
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
    UpdateThreats(count,&previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    RefreshCoreDefense(country);
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
"######],
        after: r######"        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
    }
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-breaches");
    pendingForecasts.insert(previousBreaches.begin(),previousBreaches.end());
    for(const auto &entry:breachSeeds)pendingForecasts.insert(entry.first);
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    for(CArmy *army:pendingForecasts) {
        const int location=PlanningArmyArea(army);if(location<0)continue;
        auto source=g_Scene.GetArea(location);
        ForecastArmy(country,source,source->GetArmyIdx(army));
        DirtyForecasts().erase(army);
    }
    ThreatSnapshots previousThreats;
    UpdateThreats(count,&previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    RefreshCoreDefense(country);
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
"######,
    },
];
