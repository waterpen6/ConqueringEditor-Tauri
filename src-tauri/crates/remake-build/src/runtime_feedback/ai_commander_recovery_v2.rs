use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"
// Campaign eligibility caches this predicate with the source stack and country rules.
bool IsLowHealth(const CArmy *army, float threshold) {
    if (army == nullptr) return false;
    int maxStrength = const_cast<CArmy *>(army)->GetMaxStrength();
    return maxStrength > 0 && static_cast<float>(army->hp) <= maxStrength * threshold;
}

bool NeedsRecovery(const CArmy *army) {
    return army && army->hp > 0 && (IsHighValue(army) || IsRemote(army)) &&
        IsLowHealth(army, const_cast<CArmy *>(army)->HasCard(COMMANDER) ? 0.6f : 0.3f);
}

bool IsLandCombat(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);

    return mutableArmy != nullptr && !mutableArmy->IsNavy() &&
           !mutableArmy->IsAirForce() && !mutableArmy->IsTransport();
}

static int MinimumRawDamage(const CArmy *army, const CArea *armyArea) {
"######],
        after: r######"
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int missing=std::max(0,army->GetMaxStrength()-army->hp-CombatRecovery(army));
            auto replenishment=[&](CArea *area,int cost) {
                return cost<army->movement?std::min(missing,GetAreaRestReplenishment(area,army)):0;
            };
            const int before=safety.Damage(source,army);
            int least=before,recovery=replenishment(source,0),destination=id,bestCost=0;
            const bool commander=army->HasCard(COMMANDER);
            const auto *supply=commander?&CommanderRecoveryDistances(source,army,index):nullptr;
            int remaining=supply?(*supply)[id]:INT_MAX;
            CArmy *screen=safety.BestScreen(source,army);
            if(screen&&ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            if(screen) {
                const int protectedDamage=safety.Damage(source,army,screen);
                if(protectedDamage<least)least=protectedDamage;
                else screen=nullptr;
            }
            if(DefenseAllowsDeparture(source,{army})) {
                struct Retreat { int area,cost,recovery,distance; long long pressure; };
                std::vector<Retreat> candidates;
"######],
        after: r######"               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int missing=std::max(0,army->GetMaxStrength()-army->hp-CombatRecovery(army));
            auto replenishment=[&](CArea *area,int cost) {
                return cost<army->movement?std::min(missing,GetAreaRestReplenishment(area,army)):0;
            };
            const int before=safety.Damage(source,army);
            int least=before,recovery=replenishment(source,0),destination=id,bestCost=0;
            const bool commander=army->HasCard(COMMANDER);
            const auto *supply=commander?&CommanderRecoveryDistances(source,army,index):nullptr;
            int remaining=supply?(*supply)[id]:INT_MAX;
            int supplyCost=remaining;
            CArmy *screen=safety.BestScreen(source,army);
            if(screen&&ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            if(screen) {
                const int protectedDamage=safety.Damage(source,army,screen);
                if(protectedDamage<least)least=protectedDamage;
                else screen=nullptr;
            }
            if(DefenseAllowsDeparture(source,{army})) {
                struct Retreat { int area,cost,recovery,distance; long long pressure; };
                std::vector<Retreat> candidates;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(target->id,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({target->id,move.second,restored,distance,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Retreat &a,const Retreat &b) {
                    if(a.pressure!=b.pressure)return a.pressure<b.pressure;
                    if(a.recovery!=b.recovery)return a.recovery>b.recovery;
                    return std::tie(a.cost,a.area)<std::tie(b.cost,b.area);
                });
                // Commanders compare every legal escape, with exact cached
                // combat forecasts; a longer city route may beat nearby rest.
                const size_t count=commander?candidates.size():std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    const auto &candidate=candidates[i];
                    CArea *target=g_Scene.GetArea(candidate.area);
                    const int damage=safety.ArrivalDamage(target,army);
                    const bool betterRecovery=candidate.distance<remaining||
                        (candidate.distance==remaining&&(candidate.recovery>recovery||
                         (candidate.recovery==recovery&&candidate.cost<bestCost)));
                    if(damage>least||(damage==least&&!betterRecovery))continue;
                    least=damage;recovery=candidate.recovery;remaining=candidate.distance;
                    bestCost=candidate.cost;destination=target->id;screen=nullptr;
                }
            }
            // Trapped troops may still fight their way out instead of waiting
            // for a lethal attack that their available recovery cannot offset.
            if(destination==id&&!screen&&(recovery<=0||least>=army->hp||least>recovery+CombatRecovery(army)))continue;
            if(commander&&destination==id&&!screen&&army->basicAbilities->adjacentSplashPercent<=0&&
               (!GarrisonReserved(army)||GarrisonTransfer(army,id))) {
                int shot=-1,best=0;
                for(int targetId:PlanningAttackTargets(country,army,source)) {
"######],
        after: r######"                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(target->id,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({target->id,move.second,restored,distance,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Retreat &a,const Retreat &b) {
                    if(a.pressure!=b.pressure)return a.pressure<b.pressure;
                    if(a.recovery!=b.recovery)return a.recovery>b.recovery;
                    return std::tie(a.cost,a.area)<std::tie(b.cost,b.area);
                });
                // Compare the full route cost, not only the distance left after
                // moving; a farther city must not win just because it heals more.
                const size_t count=commander?candidates.size():std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    const auto &candidate=candidates[i];
                    CArea *target=g_Scene.GetArea(candidate.area);
                    const int damage=safety.ArrivalDamage(target,army);
                    const int total=candidate.distance>INT_MAX-candidate.cost?INT_MAX:candidate.cost+candidate.distance;
                    const bool betterRecovery=total<supplyCost||
                        (total==supplyCost&&(candidate.distance<remaining||
                         (candidate.distance==remaining&&(candidate.recovery>recovery||
                          (candidate.recovery==recovery&&candidate.cost<bestCost)))));
                    if(damage>least||(damage==least&&!betterRecovery))continue;
                    least=damage;recovery=candidate.recovery;remaining=candidate.distance;supplyCost=total;
                    bestCost=candidate.cost;destination=target->id;screen=nullptr;
                }
            }
            // Trapped troops may still fight their way out instead of waiting
            // for a lethal attack that their available recovery cannot offset.
            if(destination==id&&!screen&&(recovery<=0||least>=army->hp||least>recovery+CombatRecovery(army)))continue;
            if(commander&&destination==id&&!screen&&army->basicAbilities->adjacentSplashPercent<=0&&
               (!GarrisonReserved(army)||GarrisonTransfer(army,id))) {
                int shot=-1,best=0;
                for(int targetId:PlanningAttackTargets(country,army,source)) {
"######,
    },
];
