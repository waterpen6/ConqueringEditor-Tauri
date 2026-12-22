use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    // Taking allied land must advance toward a reachable enemy, not harvest ally income.
    return flow.distance[target->id]<far&&flow.distance[target->id]<flow.distance[source->id];
}

AIStrategy::PlanningMoveContext::PlanningMoveContext(int armyArea,int armyIndex,bool futureTurn,bool geometryOnly)
    : reader(CurrentPlanningReader()), source(g_Scene.GetArea(armyArea)), future(futureTurn), sourceId(armyArea) {
    if(reader) {
        reader->WatchRules();
        if(future&&geometryOnly)reader->WatchFutureRoute(armyArea,armyIndex);
        else if(future)reader->WatchFutureArmyMovement(armyArea,armyIndex);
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
"######],
        after: r######"    // Taking allied land must advance toward a reachable enemy, not harvest ally income.
    return flow.distance[target->id]<far&&flow.distance[target->id]<flow.distance[source->id];
}

AIStrategy::PlanningMoveContext::PlanningMoveContext(int armyArea,int armyIndex,bool futureTurn,bool geometryOnly)
    : reader(CurrentPlanningReader()), source(g_Scene.GetArea(armyArea)), future(futureTurn), sourceId(armyArea) {
    if(reader) {
        reader->WatchRules();
        if(future&&geometryOnly)reader->WatchFutureRoute(armyArea,armyIndex);
        else if(future)reader->WatchFutureArmyMovement(armyArea,armyIndex);
        else if(armyArea>=0)reader->WatchArmyMovement(armyArea,armyIndex);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"                return a.second.used < b.second.used;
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
"######],
        after: r######"                return a.second.used < b.second.used;
            });
            reachCells -= oldest->second.moves.size(); reachCache.erase(oldest);
        }
        found = reachCache.emplace(std::piecewise_construct, std::forward_as_tuple(army), std::tuple<>()).first;
    }
    Reach &cached = found->second;
    cached.used = ++Cache().clock;
    if (cached.source == area && cached.movement == army->movement && cached.dependency.Valid()) return cached.moves;
    PlanningReadScope scope(cached.dependency);
    WatchPlanningArmyMovement(area,armyIndex);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"            offer(phase, next, budget - entryCost,
                  round==0&&(steps[key]<0||!movement.CanStopAt(steps[key]))?next:steps[key], staging[key]);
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
"######],
        after: r######"            offer(phase, next, budget - entryCost,
                  round==0&&(steps[key]<0||!movement.CanStopAt(steps[key]))?next:steps[key], staging[key]);
        }
    }
    CompactApproachRoute(cached.route,count);
    approachRouteCells+=cached.route.size();
    }
    // Threats and defensive assignments can change without changing movement.
    // Replay the exact per-position winners in their original queue order.
    static MapTimingStats approachScoreTiming;
    ActiveMapTimingScope approachScoreScope("ai-approach-score",approachScoreTiming);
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
"######,
    },
];
